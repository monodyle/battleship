use super::board::{Cell, SIZE};
use super::layout;
use rand::Rng;
use std::fmt;

/// The five ships of the standard fleet.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum ShipKind {
    Carrier,
    Battleship,
    Cruiser,
    Submarine,
    Destroyer,
}

/// The fleet every player places, largest ship first.
pub const FLEET: [ShipKind; 5] = [
    ShipKind::Carrier,
    ShipKind::Battleship,
    ShipKind::Cruiser,
    ShipKind::Submarine,
    ShipKind::Destroyer,
];

impl ShipKind {
    pub fn len(self) -> usize {
        match self {
            ShipKind::Carrier => 5,
            ShipKind::Battleship => 4,
            ShipKind::Cruiser | ShipKind::Submarine => 3,
            ShipKind::Destroyer => 2,
        }
    }

    /// Position of this ship in [`FLEET`].
    pub fn index(self) -> usize {
        self as usize
    }

    pub fn name(self) -> &'static str {
        match self {
            ShipKind::Carrier => "carrier",
            ShipKind::Battleship => "battleship",
            ShipKind::Cruiser => "cruiser",
            ShipKind::Submarine => "submarine",
            ShipKind::Destroyer => "destroyer",
        }
    }

    /// Reads a ship name, or a unique start of one, like `car` or `d`.
    pub fn parse(text: &str) -> Option<ShipKind> {
        let text = text.trim().to_ascii_lowercase();
        if text.is_empty() {
            return None;
        }
        let mut found = FLEET.iter().filter(|k| k.name().starts_with(&text));
        let first = found.next()?;
        if found.next().is_some() {
            return None;
        }
        Some(*first)
    }
}

impl fmt::Display for ShipKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub enum Orientation {
    /// The ship runs to the right of its origin.
    Horizontal,
    /// The ship runs down from its origin.
    Vertical,
}

/// One ship on the board: its kind, its top-left cell, and its direction.
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug)]
pub struct Placement {
    pub kind: ShipKind,
    pub origin: Cell,
    pub orientation: Orientation,
}

impl Placement {
    /// The cells of the ship, or `None` if it leaves the board.
    pub fn cells(&self) -> Option<Vec<Cell>> {
        let (row, col) = (self.origin.row(), self.origin.col());
        (0..self.kind.len())
            .map(|i| match self.orientation {
                Orientation::Horizontal => Cell::new(row, col + i),
                Orientation::Vertical => Cell::new(row + i, col),
            })
            .collect()
    }

    /// The cells of the ship as a board mask, or `None` if it leaves the board.
    pub fn mask(&self) -> Option<u128> {
        Some(self.cells()?.iter().fold(0, |m, c| m | c.bit()))
    }
}

/// Why a set of placements is not a legal fleet.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum FleetError {
    /// The placements are not exactly one of each ship.
    WrongShips,
    /// A ship leaves the board.
    OutOfBounds(ShipKind),
    /// Two ships share a cell.
    Overlap(ShipKind, ShipKind),
}

impl fmt::Display for FleetError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FleetError::WrongShips => write!(f, "a fleet is one of each of the five ships"),
            FleetError::OutOfBounds(k) => write!(f, "the {k} leaves the board"),
            FleetError::Overlap(a, b) => write!(f, "the {a} and the {b} overlap"),
        }
    }
}

/// A legal layout of the five ships. Ships may touch but not overlap.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
pub struct Fleet {
    placements: [Placement; 5],
    masks: [u128; 5],
}

impl Fleet {
    /// Checks the placements and builds the fleet. The order does not matter.
    pub fn new(placements: &[Placement]) -> Result<Fleet, FleetError> {
        if placements.len() != FLEET.len() {
            return Err(FleetError::WrongShips);
        }
        let mut slots: [Option<Placement>; 5] = [None; 5];
        for p in placements {
            if slots[p.kind.index()].replace(*p).is_some() {
                return Err(FleetError::WrongShips);
            }
        }
        let placements = slots.map(|p| p.expect("five different kinds fill five slots"));
        let mut masks = [0u128; 5];
        for (i, p) in placements.iter().enumerate() {
            masks[i] = p.mask().ok_or(FleetError::OutOfBounds(p.kind))?;
            for j in 0..i {
                if masks[i] & masks[j] != 0 {
                    return Err(FleetError::Overlap(placements[j].kind, p.kind));
                }
            }
        }
        Ok(Fleet { placements, masks })
    }

    /// A random fleet. Every legal layout has the same chance.
    pub fn random<R: Rng + ?Sized>(rng: &mut R) -> Fleet {
        let lengths: Vec<usize> = FLEET.iter().map(|k| k.len()).collect();
        let masks = layout::sample_uniform(SIZE, SIZE, &lengths, rng);
        Fleet::from_masks(&masks)
    }

    /// Builds a fleet from one mask per ship, in [`FLEET`] order.
    /// The masks must come from [`layout`] on the standard board.
    pub(crate) fn from_masks(masks: &[u128]) -> Fleet {
        let placements: Vec<Placement> = FLEET
            .iter()
            .zip(masks)
            .map(|(&kind, &mask)| {
                let first = mask.trailing_zeros() as usize;
                let origin = Cell::from_index(first).expect("mask inside the board");
                let orientation = if mask & (mask >> 1) != 0 {
                    Orientation::Horizontal
                } else {
                    Orientation::Vertical
                };
                Placement { kind, origin, orientation }
            })
            .collect();
        Fleet::new(&placements).expect("layout masks form a legal fleet")
    }

    /// The ships, in [`FLEET`] order.
    pub fn placements(&self) -> &[Placement; 5] {
        &self.placements
    }

    /// The cells of one ship as a board mask.
    pub fn mask(&self, kind: ShipKind) -> u128 {
        self.masks[kind.index()]
    }

    /// All cells that hold a ship.
    pub fn occupied(&self) -> u128 {
        self.masks.iter().fold(0, |a, m| a | m)
    }

    /// The ship on this cell, if any.
    pub fn ship_at(&self, cell: Cell) -> Option<ShipKind> {
        FLEET.into_iter().find(|k| self.masks[k.index()] & cell.bit() != 0)
    }
}
