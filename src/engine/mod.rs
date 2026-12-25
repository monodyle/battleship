//! The rules of the game.
//!
//! Rules used here: a 10x10 board, five ships (5, 4, 3, 3, 2) that lie in a
//! straight line and may touch but not overlap, one shot per turn, and the
//! shooter hears "miss", "hit", or "sunk" with the name of the ship.

mod board;
mod fleet;
mod game;
pub mod layout;

pub use board::{Cell, CELLS, SIZE};
pub use fleet::{Fleet, FleetError, Orientation, Placement, ShipKind, FLEET};
pub use game::{Outcome, ShotError, TargetBoard};
