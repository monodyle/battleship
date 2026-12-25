use super::{Knowledge, Shooter};
use crate::engine::Cell;
use rand::rngs::StdRng;
use rand::seq::IteratorRandom;
use rand::SeedableRng;

/// Shoots a random cell that was not shot before.
pub struct RandomShooter {
    rng: StdRng,
}

impl RandomShooter {
    pub fn new(seed: u64) -> RandomShooter {
        RandomShooter { rng: StdRng::seed_from_u64(seed) }
    }
}

impl Shooter for RandomShooter {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        knowledge.open_cells().choose(&mut self.rng).expect("a cell is open while a ship is afloat")
    }
}
