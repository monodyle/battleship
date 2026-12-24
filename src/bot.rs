//! A bot that plays a full game: it places its ships, shoots, and answers
//! the shots of the opponent.

use crate::engine::{Cell, Fleet, Outcome, ShotError, TargetBoard};
use crate::strategy::{Knowledge, KnowledgeError, Shooter};
use rand::Rng;

/// Chooses where the bot puts its ships.
pub trait Placer {
    fn place(&mut self, rng: &mut dyn rand::RngCore) -> Fleet;
}

/// Every legal layout with the same chance. An opponent cannot learn a
/// habit from it, because it has none.
pub struct UniformPlacer;

impl Placer for UniformPlacer {
    fn place(&mut self, rng: &mut dyn rand::RngCore) -> Fleet {
        Fleet::random(rng)
    }
}

/// One side of a game, played by a strategy.
pub struct Bot {
    shooter: Box<dyn Shooter>,
    /// The bot's own ships, under the fire of the opponent.
    own: TargetBoard,
    own_fleet: Fleet,
    /// What the bot knows about the opponent's board.
    knowledge: Knowledge,
    pending: Option<Cell>,
    illegal: usize,
}

impl Bot {
    /// A bot with this shooting strategy and this fleet.
    pub fn new(shooter: Box<dyn Shooter>, fleet: Fleet) -> Bot {
        Bot {
            shooter,
            own: TargetBoard::new(fleet.clone()),
            own_fleet: fleet,
            knowledge: Knowledge::new(),
            pending: None,
            illegal: 0,
        }
    }

    /// A bot that places its ships with `placer`.
    pub fn with_placer<R: Rng>(shooter: Box<dyn Shooter>, placer: &mut dyn Placer, rng: &mut R) -> Bot {
        Bot::new(shooter, placer.place(rng))
    }

    /// The bot's next shot. It stays the same until the answer is given
    /// with [`Bot::hear`].
    pub fn next_shot(&mut self) -> Cell {
        if let Some(cell) = self.pending {
            return cell;
        }
        let mut cell = self.shooter.next_shot(&self.knowledge);
        if self.knowledge.is_shot(cell) {
            // A strategy must not do this. Count it and stay legal.
            self.illegal += 1;
            cell = self.knowledge.open_cells().next().expect("an open cell");
        }
        self.pending = Some(cell);
        cell
    }

    /// Tells the bot the answer to its shot at `cell`.
    pub fn hear(&mut self, cell: Cell, outcome: Outcome) -> Result<(), KnowledgeError> {
        self.knowledge.record(cell, outcome)?;
        self.pending = None;
        Ok(())
    }

    /// Takes back the last answer, to correct a slip. The shot it belonged
    /// to is the bot's open shot again, and waits for a new answer.
    pub fn unhear(&mut self) -> Option<(Cell, Outcome)> {
        let (cell, outcome) = self.knowledge.undo()?;
        self.pending = Some(cell);
        Some((cell, outcome))
    }

    /// Shots the strategy asked for that were not legal. Must be 0.
    pub fn illegal_shots(&self) -> usize {
        self.illegal
    }

    /// The opponent shoots at the bot. Returns the bot's answer.
    pub fn answer(&mut self, cell: Cell) -> Result<Outcome, ShotError> {
        self.own.fire(cell)
    }

    /// True when the bot has sunk every ship of the opponent.
    pub fn has_won(&self) -> bool {
        self.knowledge.all_sunk()
    }

    /// True when every ship of the bot is sunk.
    pub fn has_lost(&self) -> bool {
        self.own.all_sunk()
    }

    /// What the bot knows about the opponent's board.
    pub fn knowledge(&self) -> &Knowledge {
        &self.knowledge
    }

    /// The shots of the opponent at the bot, with the bot's answers.
    pub fn incoming(&self) -> &[(Cell, Outcome)] {
        self.own.history()
    }

    /// The bot's own fleet, once the game is over. `None` before that, so
    /// that nothing can show it early.
    pub fn fleet(&self) -> Option<&Fleet> {
        (self.has_won() || self.has_lost()).then_some(&self.own_fleet)
    }
}

/// Lets two bots play each other. Returns true if `first` wins.
pub fn play(first: &mut Bot, second: &mut Bot) -> bool {
    fn shoot(shooter: &mut Bot, target: &mut Bot) -> bool {
        let cell = shooter.next_shot();
        let outcome = target.answer(cell).expect("a bot shoots legal cells");
        shooter.hear(cell, outcome).expect("the answer of a bot fits");
        shooter.has_won()
    }
    loop {
        if shoot(first, second) {
            return true;
        }
        if shoot(second, first) {
            return false;
        }
    }
}
