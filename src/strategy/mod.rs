//! Shooting strategies.
//!
//! A strategy is a [`Shooter`]. It gets a [`Knowledge`] and returns the next
//! cell to shoot. The knowledge holds only what a real player has heard:
//! the shots so far and the answer to each. A strategy never gets the fleet.

mod density;
mod hunt_target;
mod knowledge;
mod posterior;
mod random;

pub use density::Density;
pub use hunt_target::HuntTarget;
pub use knowledge::{Knowledge, KnowledgeError};
pub use posterior::{some_layout_fits, Posterior};
pub use random::RandomShooter;

use crate::engine::Cell;

/// A shooting strategy.
pub trait Shooter {
    /// The next cell to shoot. It must be a cell that was not shot before.
    ///
    /// The caller may pass any position, also one this shooter has not seen
    /// grow shot by shot, so a shooter must not rely on being called once per
    /// shot of one game.
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell;
}

/// One entry of the list of strategies.
pub struct Entry {
    pub name: &'static str,
    pub about: &'static str,
    /// Builds the strategy. The seed fixes its random choices.
    pub build: fn(seed: u64) -> Box<dyn Shooter>,
}

/// Every strategy, by name. The benchmark and the user interface read this.
pub const STRATEGIES: &[Entry] = &[
    Entry {
        name: "random",
        about: "a random cell that was not shot before",
        build: |seed| Box::new(RandomShooter::new(seed)),
    },
    Entry {
        name: "hunt",
        about: "random shots, then the cells around each hit",
        build: |seed| Box::new(HuntTarget::new(seed, false)),
    },
    Entry {
        name: "hunt-parity",
        about: "like hunt, but hunts on every second cell only",
        build: |seed| Box::new(HuntTarget::new(seed, true)),
    },
    Entry {
        name: "density",
        about: "the cell that the most placements of the ships afloat cover",
        build: |_| Box::new(Density::new()),
    },
    Entry {
        name: "posterior",
        about: "the cell that holds a ship in the most full layouts that fit",
        build: |_| Box::new(Posterior::new()),
    },
];

/// The strongest strategy that meets the speed target. The battle helper uses it.
pub const DEFAULT: &str = "density";

/// Builds the strategy with this name.
pub fn by_name(name: &str, seed: u64) -> Option<Box<dyn Shooter>> {
    STRATEGIES.iter().find(|e| e.name == name).map(|e| (e.build)(seed))
}
