use super::board::Cell;
use super::fleet::{Fleet, ShipKind, FLEET};
use std::fmt;

/// What the shooter hears after a shot.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub enum Outcome {
    Miss,
    /// A ship was hit and is still afloat. The shooter does not hear which.
    Hit,
    /// The last cell of this ship was hit.
    Sunk(ShipKind),
}

impl Outcome {
    /// True for a hit and for a sunk ship.
    pub fn is_hit(self) -> bool {
        !matches!(self, Outcome::Miss)
    }
}

impl fmt::Display for Outcome {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Outcome::Miss => write!(f, "miss"),
            Outcome::Hit => write!(f, "hit"),
            Outcome::Sunk(k) => write!(f, "sunk {k}"),
        }
    }
}

/// Why a shot was refused. A refused shot changes nothing.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ShotError {
    /// The cell was shot before.
    AlreadyShot,
    /// Every ship is sunk already.
    GameOver,
}

impl fmt::Display for ShotError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ShotError::AlreadyShot => write!(f, "that cell was shot before"),
            ShotError::GameOver => write!(f, "the game is over"),
        }
    }
}

/// A fleet under fire. It keeps the fleet hidden: the only way to learn
/// about it is to fire, and the history holds what the shooter heard.
///
/// It cannot be cloned, its debug text leaves the fleet out, and it gives
/// the fleet back only when the game is over. So a shot cannot be tried on
/// a copy, and the fleet cannot be printed or taken out early.
pub struct TargetBoard {
    fleet: Fleet,
    shot: u128,
    afloat: [u8; 5],
    history: Vec<(Cell, Outcome)>,
}

impl TargetBoard {
    pub fn new(fleet: Fleet) -> TargetBoard {
        TargetBoard {
            fleet,
            shot: 0,
            afloat: FLEET.map(|k| k.len() as u8),
            history: Vec::new(),
        }
    }

    /// Fires at a cell and says what the shooter hears.
    pub fn fire(&mut self, cell: Cell) -> Result<Outcome, ShotError> {
        if self.all_sunk() {
            return Err(ShotError::GameOver);
        }
        if self.shot & cell.bit() != 0 {
            return Err(ShotError::AlreadyShot);
        }
        self.shot |= cell.bit();
        let outcome = match self.fleet.ship_at(cell) {
            None => Outcome::Miss,
            Some(kind) => {
                let left = &mut self.afloat[kind.index()];
                *left -= 1;
                if *left == 0 {
                    Outcome::Sunk(kind)
                } else {
                    Outcome::Hit
                }
            }
        };
        self.history.push((cell, outcome));
        Ok(outcome)
    }

    /// True when every ship is sunk.
    pub fn all_sunk(&self) -> bool {
        self.afloat.iter().all(|&n| n == 0)
    }

    /// The shots so far, in order, with what the shooter heard.
    pub fn history(&self) -> &[(Cell, Outcome)] {
        &self.history
    }

    pub fn shots_fired(&self) -> usize {
        self.history.len()
    }

    /// Gives the fleet back when every ship is sunk. Before that it gives
    /// the board back unchanged.
    pub fn reveal(self) -> Result<Fleet, TargetBoard> {
        if self.all_sunk() {
            Ok(self.fleet)
        } else {
            Err(self)
        }
    }
}

impl fmt::Debug for TargetBoard {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TargetBoard").field("history", &self.history).finish_non_exhaustive()
    }
}
