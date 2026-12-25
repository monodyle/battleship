use std::fmt;

/// Width and height of the board.
pub const SIZE: usize = 10;
/// Number of cells on the board.
pub const CELLS: usize = SIZE * SIZE;

/// One cell of the board. Always inside the board.
///
/// Written as a column letter and a row number, like `A1` (top left) or
/// `J10` (bottom right).
#[derive(Copy, Clone, PartialEq, Eq, Hash, Debug, PartialOrd, Ord)]
pub struct Cell(u8);

impl Cell {
    /// The cell at a zero-based row and column, or `None` outside the board.
    pub fn new(row: usize, col: usize) -> Option<Cell> {
        if row < SIZE && col < SIZE {
            Some(Cell((row * SIZE + col) as u8))
        } else {
            None
        }
    }

    /// The cell with this index (`row * 10 + col`), or `None` if it is too large.
    pub fn from_index(index: usize) -> Option<Cell> {
        if index < CELLS {
            Some(Cell(index as u8))
        } else {
            None
        }
    }

    pub fn index(self) -> usize {
        self.0 as usize
    }

    pub fn row(self) -> usize {
        self.0 as usize / SIZE
    }

    pub fn col(self) -> usize {
        self.0 as usize % SIZE
    }

    /// The bit of this cell in a `u128` board mask.
    pub fn bit(self) -> u128 {
        1u128 << self.0
    }

    /// The cells that share an edge with this one.
    pub fn neighbors(self) -> impl Iterator<Item = Cell> {
        let (r, c) = (self.row() as isize, self.col() as isize);
        [(-1, 0), (1, 0), (0, -1), (0, 1)]
            .into_iter()
            .filter_map(move |(dr, dc)| {
                let (nr, nc) = (r + dr, c + dc);
                if nr < 0 || nc < 0 {
                    None
                } else {
                    Cell::new(nr as usize, nc as usize)
                }
            })
    }

    /// Every cell of the board, row by row.
    pub fn all() -> impl Iterator<Item = Cell> {
        (0..CELLS as u8).map(Cell)
    }

    /// Reads a cell like `B7` or `j10`. Spaces around it are ignored.
    pub fn parse(text: &str) -> Option<Cell> {
        let text = text.trim();
        let mut chars = text.chars();
        let letter = chars.next()?.to_ascii_uppercase();
        if !letter.is_ascii_uppercase() {
            return None;
        }
        let col = (letter as u8 - b'A') as usize;
        let digits = chars.as_str();
        if digits.is_empty() || digits.len() > 2 || !digits.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        let row: usize = digits.parse().ok()?;
        if row == 0 {
            return None;
        }
        Cell::new(row - 1, col)
    }
}

impl fmt::Display for Cell {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}{}", (b'A' + self.col() as u8) as char, self.row() + 1)
    }
}
