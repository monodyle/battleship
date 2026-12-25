//! Runs strategies against hidden fleets. The arena is the only place where
//! a strategy and a fleet meet, and it passes only the answers on.

use crate::engine::{Cell, Fleet, Outcome, TargetBoard};
use crate::strategy::{Knowledge, Shooter};
use std::time::{Duration, Instant};

/// One side's shooting in a game.
#[derive(Clone, Debug, Default)]
pub struct ShootingRecord {
    /// Shots fired, the corrected ones included.
    pub shots: usize,
    /// Shots the strategy asked for that were not legal. Each was replaced
    /// by the first open cell so that the game could go on.
    pub illegal: usize,
    /// The time the strategy took for each shot.
    pub move_times: Vec<Duration>,
}

/// A shooter with the board it shoots at and what it knows about it.
struct Side<'a> {
    shooter: &'a mut dyn Shooter,
    board: TargetBoard,
    knowledge: Knowledge,
    record: ShootingRecord,
}

impl<'a> Side<'a> {
    fn new(shooter: &'a mut dyn Shooter, target: Fleet) -> Side<'a> {
        Side {
            shooter,
            board: TargetBoard::new(target),
            knowledge: Knowledge::new(),
            record: ShootingRecord::default(),
        }
    }

    /// Takes one shot. Returns true when the target fleet is sunk.
    fn shoot(&mut self) -> bool {
        let start = Instant::now();
        let asked = self.shooter.next_shot(&self.knowledge);
        self.record.move_times.push(start.elapsed());
        let (cell, outcome) = match self.board.fire(asked) {
            Ok(outcome) => (asked, outcome),
            Err(_) => {
                self.record.illegal += 1;
                let cell = self.knowledge.open_cells().next().expect("an open cell");
                (cell, self.board.fire(cell).expect("an open cell can be shot"))
            }
        };
        self.record.shots += 1;
        self.knowledge.record(cell, outcome).expect("the engine gives answers that fit");
        self.board.all_sunk()
    }
}

/// Lets a strategy shoot at a fleet until it is sunk.
pub fn play_solo(shooter: &mut dyn Shooter, target: Fleet) -> ShootingRecord {
    let mut side = Side::new(shooter, target);
    while !side.shoot() {}
    side.record
}

/// The same, and also returns each shot with its answer.
pub fn play_solo_traced(
    shooter: &mut dyn Shooter,
    target: Fleet,
) -> (ShootingRecord, Vec<(Cell, Outcome)>) {
    let mut side = Side::new(shooter, target);
    while !side.shoot() {}
    (side.record, side.knowledge.history().to_vec())
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Player {
    First,
    Second,
}

/// The result of a full game.
#[derive(Clone, Debug)]
pub struct MatchRecord {
    pub winner: Player,
    pub first: ShootingRecord,
    pub second: ShootingRecord,
}

/// Plays a full game. The players shoot in turn, one shot each, and the game
/// ends at once when a fleet is sunk. `first` shoots first, at `second_fleet`.
pub fn play_match(
    first: &mut dyn Shooter,
    first_fleet: Fleet,
    second: &mut dyn Shooter,
    second_fleet: Fleet,
) -> MatchRecord {
    let mut a = Side::new(first, second_fleet);
    let mut b = Side::new(second, first_fleet);
    let winner = loop {
        if a.shoot() {
            break Player::First;
        }
        if b.shoot() {
            break Player::Second;
        }
    };
    MatchRecord { winner, first: a.record, second: b.record }
}
