use crate::engine::{Cell, Outcome, ShipKind, CELLS, FLEET};
use std::fmt;

/// What a player knows about the board they shoot at: each shot and its answer.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Knowledge {
    history: Vec<(Cell, Outcome)>,
    shot: u128,
    hits: u128,
    sunk: [Option<Cell>; 5],
}

/// Why an answer cannot be added to the knowledge.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum KnowledgeError {
    AlreadyShot(Cell),
    AlreadySunk(ShipKind),
    /// Every ship is sunk already.
    GameOver,
    /// More hits than the ships can take, or a sunk ship that does not fit
    /// in the hits around the shot.
    Impossible,
}

impl fmt::Display for KnowledgeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            KnowledgeError::AlreadyShot(c) => write!(f, "{c} was shot before"),
            KnowledgeError::AlreadySunk(k) => write!(f, "the {k} was sunk before"),
            KnowledgeError::GameOver => write!(f, "every ship is sunk already"),
            KnowledgeError::Impossible => write!(f, "that answer does not fit the earlier answers"),
        }
    }
}

impl Knowledge {
    pub fn new() -> Knowledge {
        Knowledge::default()
    }

    /// Adds a shot and its answer. A refused answer changes nothing.
    ///
    /// The check is cheap and catches plain slips: a cell shot twice, a ship
    /// sunk twice, a sunk ship without enough hits in a line, too many hits.
    /// It does not prove that some layout fits all answers. That needs a
    /// search over layouts.
    pub fn record(&mut self, cell: Cell, outcome: Outcome) -> Result<(), KnowledgeError> {
        if self.all_sunk() {
            return Err(KnowledgeError::GameOver);
        }
        if self.is_shot(cell) {
            return Err(KnowledgeError::AlreadyShot(cell));
        }
        if outcome == Outcome::Miss {
            // The ship cells not hit yet must still fit in the open cells.
            let open_after = CELLS - self.shots_fired() - 1;
            if open_after < 17 - self.hit_count() {
                return Err(KnowledgeError::Impossible);
            }
        }
        if let Outcome::Sunk(kind) = outcome {
            if self.sunk[kind.index()].is_some() {
                return Err(KnowledgeError::AlreadySunk(kind));
            }
            // The ship lies in a straight line of hits through this cell.
            if self.longest_hit_line(cell) < kind.len() {
                return Err(KnowledgeError::Impossible);
            }
        }
        if outcome.is_hit() {
            // Count the cells after this answer. Each ship afloat keeps at
            // least one cell that is not hit, and a sunk ship has all cells hit.
            let sunk_now = |k: &ShipKind| self.is_sunk(*k) || outcome == Outcome::Sunk(*k);
            let sunk_cells: usize = FLEET.iter().filter(|k| sunk_now(k)).map(|k| k.len()).sum();
            let afloat_ships = FLEET.iter().filter(|k| !sunk_now(k)).count();
            let hits = self.hit_count() + 1;
            if hits < sunk_cells || hits - sunk_cells > 17 - sunk_cells - afloat_ships {
                return Err(KnowledgeError::Impossible);
            }
        }
        self.history.push((cell, outcome));
        self.shot |= cell.bit();
        if outcome.is_hit() {
            self.hits |= cell.bit();
        }
        if let Outcome::Sunk(kind) = outcome {
            self.sunk[kind.index()] = Some(cell);
        }
        Ok(())
    }

    /// Builds the knowledge from a list of shots and answers.
    pub fn from_history(history: &[(Cell, Outcome)]) -> Result<Knowledge, KnowledgeError> {
        let mut k = Knowledge::new();
        for &(cell, outcome) in history {
            k.record(cell, outcome)?;
        }
        Ok(k)
    }

    /// Removes the last shot and returns it.
    pub fn undo(&mut self) -> Option<(Cell, Outcome)> {
        let (cell, outcome) = self.history.pop()?;
        self.shot &= !cell.bit();
        self.hits &= !cell.bit();
        if let Outcome::Sunk(kind) = outcome {
            self.sunk[kind.index()] = None;
        }
        Some((cell, outcome))
    }

    /// The shots so far, in order.
    pub fn history(&self) -> &[(Cell, Outcome)] {
        &self.history
    }

    pub fn shots_fired(&self) -> usize {
        self.history.len()
    }

    pub fn is_shot(&self, cell: Cell) -> bool {
        self.shot & cell.bit() != 0
    }

    /// Mask of all cells shot so far.
    pub fn shot_mask(&self) -> u128 {
        self.shot
    }

    /// Mask of the shots that hit, the sinking shots too.
    pub fn hit_mask(&self) -> u128 {
        self.hits
    }

    /// Mask of the shots that missed.
    pub fn miss_mask(&self) -> u128 {
        self.shot & !self.hits
    }

    pub fn hit_count(&self) -> usize {
        self.hits.count_ones() as usize
    }

    pub fn is_sunk(&self, kind: ShipKind) -> bool {
        self.sunk[kind.index()].is_some()
    }

    /// The cell of the shot that sank this ship.
    pub fn sunk_at(&self, kind: ShipKind) -> Option<Cell> {
        self.sunk[kind.index()]
    }

    /// The ships not yet sunk.
    pub fn afloat(&self) -> impl Iterator<Item = ShipKind> + '_ {
        FLEET.into_iter().filter(|k| !self.is_sunk(*k))
    }

    /// True when every ship is sunk.
    pub fn all_sunk(&self) -> bool {
        self.sunk.iter().all(|s| s.is_some())
    }

    /// The cells not shot yet.
    pub fn open_cells(&self) -> impl Iterator<Item = Cell> + '_ {
        Cell::all().filter(|c| !self.is_shot(*c))
    }

    /// The longest straight run of hits through `cell`, counting `cell` itself.
    fn longest_hit_line(&self, cell: Cell) -> usize {
        let run = |dr: isize, dc: isize| {
            let (mut r, mut c, mut n) = (cell.row() as isize + dr, cell.col() as isize + dc, 0);
            while r >= 0 && c >= 0 {
                match Cell::new(r as usize, c as usize) {
                    Some(next) if self.hits & next.bit() != 0 => n += 1,
                    _ => break,
                }
                r += dr;
                c += dc;
            }
            n
        };
        (1 + run(0, -1) + run(0, 1)).max(1 + run(-1, 0) + run(1, 0))
    }
}
