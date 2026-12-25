//! The learning bot: it keeps a [`Memory`] of one opponent and uses it to
//! shoot and to place its ships.

use crate::engine::{Cell, Fleet, Outcome};
use crate::habits::{placement_weights_with, CHANGE};
use crate::hiding::{self, Hiding};
use crate::memory::Memory;
use crate::strategy::{Density, Mixing, Shooter};
use rand::RngCore;

/// What the bot does with its memory.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct LearnConfig {
    /// Use the remembered layouts of the opponent when shooting.
    pub use_layouts: bool,
    /// Use the remembered search of the opponent when placing ships.
    pub use_shots: bool,
    /// How a layout is chosen from the remembered search.
    pub hiding: Hiding,
    /// How much of the old counts is kept when a new game is recorded
    /// (1 = never forget).
    pub keep: f64,
    /// The chance per game that the opponent changes the placing habit
    /// (0 = old layouts lose their say only by `keep`).
    pub change: f64,
    /// The random choices of the shooter, with and without a memory.
    pub mixing: Mixing,
}

impl LearnConfig {
    /// A bot that records but does not use what it recorded.
    pub const OFF: LearnConfig = LearnConfig { use_layouts: false, use_shots: false, hiding: Hiding::DEFAULT, keep: 1.0, change: 0.0, mixing: Mixing::DEFAULT };
    /// The settings the bot plays with. It forgets 2% per game: after a change
    /// of habits the old layouts then lose their say sooner.
    pub const ON: LearnConfig = LearnConfig { use_layouts: true, use_shots: true, hiding: Hiding::DEFAULT, keep: 0.98, change: CHANGE, mixing: Mixing::DEFAULT };
}

pub struct Learner {
    pub memory: Memory,
    pub config: LearnConfig,
}

impl Learner {
    pub fn new(memory: Memory, config: LearnConfig) -> Learner {
        Learner { memory, config }
    }

    /// The shooter for the next game against this opponent.
    pub fn shooter(&self, seed: u64) -> Box<dyn Shooter> {
        if self.config.use_layouts {
            if let Some(weights) = placement_weights_with(&self.memory, self.config.change) {
                return Box::new(Density::with_weights(weights).mixed(self.config.mixing, seed));
            }
        }
        Box::new(Density::new().mixed(self.config.mixing, seed))
    }

    /// The bot's layout for the next game against this opponent.
    pub fn place(&self, rng: &mut dyn RngCore) -> Fleet {
        if self.config.use_shots {
            hiding::place(&self.memory, self.config.hiding, rng)
        } else {
            Fleet::random(rng)
        }
    }

    /// Records a finished game: the layout of the opponent, shown at the
    /// end, and the shots the opponent fired at the bot.
    pub fn observe(&mut self, opponent_fleet: &Fleet, opponent_shots: &[(Cell, Outcome)]) {
        self.memory.fade(self.config.keep);
        self.memory.record_layout(opponent_fleet);
        self.memory.record_shots(opponent_shots);
    }
}
