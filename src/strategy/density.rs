use super::mixing::{Mixing, Tastes};
use super::{Knowledge, Shooter};
use crate::engine::layout::placements;
use crate::engine::{Cell, Outcome, CELLS, FLEET, SIZE};

/// How much heavier a placement gets for each open hit it crosses. An open
/// hit is a hit that does not belong to a sunk ship. Weights from 5 to 8 are
/// equally strong. 3 leaves found ships too early, and 20 is a little worse.
const HIT_WEIGHT: f64 = 6.0;

/// Shoots the cell that the most ship placements cover.
///
/// For each ship afloat it goes through every placement that avoids the
/// misses and the sunk ships, and adds the weight of the placement to its
/// open cells. This is the probability density method of Nick Berry's
/// article. The ships are counted one by one, so it does not notice that two
/// ships cannot share a cell.
///
/// Without [`Density::mixed`] it makes no random choices: the same position
/// gives the same shot.
pub struct Density {
    /// Every placement on the empty board, by ship, in `FLEET` order.
    placements: [Vec<u128>; 5],
    /// How likely each placement is before the first shot, against the
    /// average place of the ship. `None` counts them all the same.
    weights: Option<[Vec<f64>; 5]>,
    /// The random choices of this game. `None` always takes the best cell.
    tastes: Option<Tastes>,
}

impl Density {
    pub fn new() -> Density {
        Density { placements: FLEET.map(|kind| placements(SIZE, SIZE, kind.len())), weights: None, tastes: None }
    }

    /// Each placement of a ship afloat counts with its weight. `weights` has
    /// one list per ship in `FLEET` order, and each list has the order of
    /// `placements(SIZE, SIZE, ship.len())`. A weight must be finite and not
    /// negative. All weights 1 is the same as `new`.
    pub fn with_weights(weights: [Vec<f64>; 5]) -> Density {
        let plain = Density::new();
        for (list, masks) in weights.iter().zip(&plain.placements) {
            assert_eq!(list.len(), masks.len(), "one weight per placement");
            assert!(list.iter().all(|w| w.is_finite() && *w >= 0.0), "a weight is negative or not finite");
        }
        Density { weights: Some(weights), ..plain }
    }

    /// The same shooter with random choices among good cells. The seed fixes
    /// them for a whole game: the same seed and position give the same shot.
    pub fn mixed(self, mixing: Mixing, seed: u64) -> Density {
        Density { tastes: Some(Tastes::new(mixing, seed)), ..self }
    }

    /// For each sunk ship, the placements that fit its "sunk" answer.
    ///
    /// The shot that sinks a ship is the last one on it. So the ship lies on
    /// that cell and on cells that were hit before it, and it holds no cell
    /// where another ship sank.
    fn sunk_candidates(&self, knowledge: &Knowledge) -> Vec<Vec<u128>> {
        let sinking_cells = FLEET
            .iter()
            .filter_map(|&kind| knowledge.sunk_at(kind))
            .fold(0, |mask, cell| mask | cell.bit());
        let mut candidates: Vec<Vec<u128>> = Vec::new();
        let mut hits = 0u128;
        for &(cell, outcome) in knowledge.history() {
            if let Outcome::Sunk(kind) = outcome {
                let allowed = (hits & !sinking_cells) | cell.bit();
                let fits = |mask: &u128| mask & cell.bit() != 0 && mask & !allowed == 0;
                candidates.push(self.placements[kind.index()].iter().copied().filter(fits).collect());
            }
            if outcome.is_hit() {
                hits |= cell.bit();
            }
        }
        // A cell that one sunk ship surely covers is closed to the others.
        // Each round can settle another ship, so repeat until nothing changes.
        loop {
            let mut changed = false;
            for i in 0..candidates.len() {
                let sure = candidates[i].iter().fold(u128::MAX, |common, mask| common & mask);
                for j in (0..candidates.len()).filter(|&j| j != i) {
                    // Never empty a list, also when the answers contradict each other.
                    if candidates[j].iter().any(|mask| mask & sure == 0) {
                        let before = candidates[j].len();
                        candidates[j].retain(|mask| mask & sure == 0);
                        changed |= candidates[j].len() != before;
                    }
                }
            }
            if !changed {
                return candidates;
            }
        }
    }

    /// For each hit cell, the chance that the hit is open: 0 when a sunk ship
    /// surely covers the cell, 1 when none can, and in unclear cases the share
    /// of the candidates that leave the cell free.
    fn open_chance(&self, knowledge: &Knowledge) -> [f64; CELLS] {
        let mut chance = [1.0; CELLS];
        for list in self.sunk_candidates(knowledge) {
            let mut covered = [0usize; CELLS];
            for &mask in &list {
                for_each_bit(mask, |i| covered[i] += 1);
            }
            for (chance, covered) in chance.iter_mut().zip(covered) {
                if covered > 0 {
                    *chance *= (list.len() - covered) as f64 / list.len() as f64;
                }
            }
        }
        chance
    }

    /// The summed weight of the placements over each open cell.
    pub(super) fn scores(&self, knowledge: &Knowledge) -> [f64; CELLS] {
        let open_chance = self.open_chance(knowledge);
        let hits = knowledge.hit_mask();
        let mut scores = [0.0; CELLS];
        for kind in knowledge.afloat() {
            for (p, &mask) in self.placements[kind.index()].iter().enumerate() {
                if mask & knowledge.miss_mask() != 0 {
                    continue;
                }
                let mut weight = self.weights.as_ref().map_or(1.0, |w| w[kind.index()][p]);
                for_each_bit(mask & hits, |i| weight *= HIT_WEIGHT * open_chance[i]);
                if weight > 0.0 {
                    for_each_bit(mask & !hits, |i| scores[i] += weight);
                }
            }
        }
        scores
    }
}

impl Shooter for Density {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        let scores = self.scores(knowledge);
        if let Some(tastes) = &self.tastes {
            return tastes.choose(knowledge, &scores);
        }
        // Ties go to the cells where row + column is odd, then to the first
        // cell. On average this is as good as preferring the centre, and the
        // slowest games are about one shot shorter.
        let key = |cell: Cell| (scores[cell.index()], (cell.row() + cell.col()) % 2);
        knowledge
            .open_cells()
            .reduce(|best, cell| if key(cell) > key(best) { cell } else { best })
            .expect("a cell is open while a ship is afloat")
    }
}

/// Calls `f` with the index of each cell in the mask.
fn for_each_bit(mut mask: u128, mut f: impl FnMut(usize)) {
    while mask != 0 {
        f(mask.trailing_zeros() as usize);
        mask &= mask - 1;
    }
}
