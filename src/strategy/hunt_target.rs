use super::{Knowledge, Shooter};
use crate::engine::Cell;
use rand::rngs::StdRng;
use rand::seq::IteratorRandom;
use rand::SeedableRng;

/// Hunt, then target: random shots until one hits, then the cells around
/// each hit, newest hit first, until none is left.
///
/// This is the simple method from Nick Berry's article: it does not use the
/// "sunk" answers and does not know what a ship looks like. With `parity`
/// the hunt shoots only cells where row + column is even, because every
/// ship covers at least one of them.
pub struct HuntTarget {
    rng: StdRng,
    parity: bool,
}

impl HuntTarget {
    pub fn new(seed: u64, parity: bool) -> HuntTarget {
        HuntTarget { rng: StdRng::seed_from_u64(seed), parity }
    }
}

impl Shooter for HuntTarget {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        // Target: an open cell next to a hit, the newest hit first. This is
        // read from the history each time, so any position can be passed in.
        let target = knowledge
            .history()
            .iter()
            .rev()
            .filter(|(_, outcome)| outcome.is_hit())
            .flat_map(|(cell, _)| cell.neighbors())
            .find(|n| !knowledge.is_shot(*n));
        if let Some(cell) = target {
            return cell;
        }
        // Hunt.
        if self.parity {
            let even = knowledge.open_cells().filter(|c| (c.row() + c.col()) % 2 == 0);
            if let Some(cell) = even.choose(&mut self.rng) {
                return cell;
            }
        }
        knowledge.open_cells().choose(&mut self.rng).expect("a cell is open while a ship is afloat")
    }
}
