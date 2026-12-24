//! Random choices among good cells, so that an opponent who remembers the
//! shots cannot learn the order of the search.
//!
//! The seed fixes the choices for a whole game: a number for each cell, the
//! colour of the board (as on a chess board) that goes first, and how much the
//! border is worth. So the same seed and position give the same shot.

use super::Knowledge;
use crate::engine::{Cell, CELLS, FLEET, SIZE};
use rand::rngs::StdRng;
use rand::{Rng, SeedableRng};
use std::f64::consts::PI;

/// How a cell is picked from the scores. The bot plays with `Colour`. The
/// others are kept to re-run the comparison (`battleship mixing`).
#[derive(Copy, Clone, Debug, PartialEq)]
pub enum Rule {
    /// The best cell, and always the same one of equal cells: no random choice.
    Fixed,
    /// The best cell. A random turn or mirror image of the board settles ties.
    Ties,
    /// Any cell with at least `1 - size` of the best score, by the random numbers.
    Share,
    /// The same, but the cells of one colour go first. Every ship covers both
    /// colours, so keeping to one wastes fewer shots.
    Colour,
    /// Like `Colour`, by a smooth random map.
    WaveColour,
    /// Each score loses a random part, up to `size`.
    Noise,
    /// Like `Noise`, by a smooth random map.
    Wave,
}

/// The settings of the random choices.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Mixing {
    pub rule: Rule,
    /// How far below the best score a cell may be, at the first shot.
    pub first: f64,
    /// The same from shot 50 on. In between it changes evenly.
    pub last: f64,
    /// With an open hit, mix only equal scores.
    pub hunting_only: bool,
    /// While no hit is open, a corner cell scores up to this much more (as a
    /// share), and the cells between middle and corner a part of it. How much
    /// is drawn for each game. The plain scores leave the border for last in
    /// every game, and an opponent can hide there.
    pub border: f64,
    /// While no hit is open, a smooth random map adds up to this share.
    pub map: f64,
}

impl Mixing {
    /// The settings the bot plays with.
    pub const DEFAULT: Mixing =
        Mixing { rule: Rule::Colour, first: 0.1, last: 0.1, hunting_only: true, border: 0.6, map: 0.0 };

    /// Reads `rule:first:last:hunt|all:border:map`. Parts left out at the end
    /// are 0 (and `all`). `default` stands for the settings of the bot.
    pub fn parse(text: &str) -> Option<Mixing> {
        if text == "default" {
            return Some(Mixing::DEFAULT);
        }
        let parts: Vec<&str> = text.split(':').collect();
        let rule = match parts[0] {
            "fixed" => Rule::Fixed,
            "ties" => Rule::Ties,
            "share" => Rule::Share,
            "colour" => Rule::Colour,
            "wavecolour" => Rule::WaveColour,
            "noise" => Rule::Noise,
            "wave" => Rule::Wave,
            _ => return None,
        };
        let number = |i: usize| match parts.get(i) {
            None => Some(0.0),
            Some(text) => text.parse::<f64>().ok().filter(|n| (0.0..=10.0).contains(n)),
        };
        let hunting_only = match parts.get(3) {
            None | Some(&"all") => false,
            Some(&"hunt") => true,
            _ => return None,
        };
        let mixing = Mixing { rule, first: number(1)?, last: number(2)?, hunting_only, border: number(4)?, map: number(5)? };
        (mixing.first <= 1.0 && mixing.last <= 1.0 && parts.len() <= 6).then_some(mixing)
    }
}

/// The random choices of one game.
pub struct Tastes {
    mixing: Mixing,
    /// Which of two good cells goes first, from 0 to 1.
    likes: [f64; CELLS],
    colour: usize,
    /// Mirror the rows, mirror the columns, swap rows and columns.
    turn: (bool, bool, bool),
    /// What the score of each cell is multiplied with while no hit is open.
    lean: [f64; CELLS],
}

impl Tastes {
    pub fn new(mixing: Mixing, seed: u64) -> Tastes {
        let mut rng = StdRng::seed_from_u64(seed);
        let smooth = smooth_map(&mut rng);
        let likes = match mixing.rule {
            Rule::Wave | Rule::WaveColour => smooth,
            _ => std::array::from_fn(|_| rng.gen()),
        };
        let border = mixing.border * rng.gen::<f64>();
        let mut lean = [1.0; CELLS];
        for cell in Cell::all() {
            // Twice the distance from the middle: 2 for a middle cell, 18 for a corner.
            let off = |x: usize| (2.0 * x as f64 - 9.0).abs();
            let outward = (off(cell.row()) + off(cell.col()) - 2.0) / 16.0;
            lean[cell.index()] += border * outward + mixing.map * smooth[cell.index()];
        }
        Tastes { mixing, likes, colour: rng.gen_range(0..2), turn: rng.gen(), lean }
    }

    /// The next shot, from the score of each cell. Always an open cell.
    pub fn choose(&self, knowledge: &Knowledge, scores: &[f64; CELLS]) -> Cell {
        let Mixing { rule, first, last, hunting_only, .. } = self.mixing;
        let sunk: usize = FLEET.iter().filter(|kind| knowledge.is_sunk(**kind)).map(|kind| kind.len()).sum();
        let hunting = knowledge.hit_mask().count_ones() as usize == sunk;
        let score = |cell: Cell| scores[cell.index()] * if hunting { self.lean[cell.index()] } else { 1.0 };
        let size = match hunting_only && !hunting {
            true => 0.0,
            false => first + (last - first) * (knowledge.shots_fired() as f64 / 50.0).min(1.0),
        };
        let best = knowledge.open_cells().map(score).fold(0.0, f64::max);
        // The last factor lets equal scores tie when the sums were rounded.
        let good = best * (1.0 - size) * (1.0 - 1e-12);
        // Higher is better: the first number, then the second.
        let key = |cell: Cell| {
            let (score, like) = (score(cell), self.likes[cell.index()]);
            let colour = |odd: usize| f64::from(u8::from((cell.row() + cell.col()) % 2 == odd));
            match rule {
                Rule::Fixed => (score, colour(1)),
                Rule::Ties => (score, self.turned(cell)),
                Rule::Share if score >= good => (f64::INFINITY, like),
                Rule::Colour | Rule::WaveColour if score >= good => (f64::INFINITY, 2.0 * colour(self.colour) + like),
                Rule::Share | Rule::Colour | Rule::WaveColour => (score, 0.0),
                Rule::Noise | Rule::Wave => (score * (1.0 - size * like), 2.0 * colour(self.colour) + like),
            }
        };
        knowledge
            .open_cells()
            .reduce(|best, cell| if key(cell) > key(best) { cell } else { best })
            .expect("a cell is open while a ship is afloat")
    }

    /// The tie rule of the fixed shooter on the turned board: cells where row
    /// + column is odd first, then the first cell.
    fn turned(&self, cell: Cell) -> f64 {
        let flip = |x: usize, mirror: bool| if mirror { SIZE - 1 - x } else { x };
        let (row, col) = (flip(cell.row(), self.turn.0), flip(cell.col(), self.turn.1));
        let (row, col) = if self.turn.2 { (col, row) } else { (row, col) };
        ((row + col) % 2) as f64 - (row * SIZE + col) as f64 / 1000.0
    }
}

/// A random map without sharp steps, from 0 to 1: a sum of slow waves.
fn smooth_map(rng: &mut StdRng) -> [f64; CELLS] {
    let mut parts = [[0.0; 4]; 4];
    parts.iter_mut().flatten().for_each(|part| *part = rng.gen_range(-1.0..1.0));
    let wave = |k: usize, x: usize| (PI * k as f64 * (x as f64 + 0.5) / SIZE as f64).cos();
    let mut map = [0.0; CELLS];
    for cell in Cell::all() {
        for (i, row) in parts.iter().enumerate() {
            for (j, part) in row.iter().enumerate().filter(|(j, _)| i + j > 0) {
                map[cell.index()] += part * wave(i, cell.row()) * wave(j, cell.col());
            }
        }
    }
    let low = map.iter().fold(f64::MAX, |m, v| m.min(*v));
    let high = map.iter().fold(f64::MIN, |m, v| m.max(*v));
    map.map(|v| (v - low) / (high - low))
}
