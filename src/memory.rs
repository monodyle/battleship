//! What the bot remembers about one opponent between games: where the
//! opponent puts ships, and where the opponent shoots first.
//!
//! The memory holds counts only. It is saved as a small text file, one file
//! per opponent, so that a person can read and delete it.

use crate::engine::{Cell, Fleet, Orientation, Outcome, ShipKind, CELLS, FLEET};
use std::collections::BTreeMap;
use std::fmt::Write as _;
use std::path::Path;

/// One way to put a ship: its first cell and its direction.
pub type Spot = (Cell, Orientation);

#[derive(Clone, Debug, PartialEq)]
pub struct Memory {
    /// Games after which the ship cells of the opponent were known. With
    /// forgetting this is a weighted count, so it is not a whole number.
    layouts: f64,
    /// How often each cell held a ship.
    ship_cells: [f64; CELLS],
    /// Games after which the whole layout was known, ship by ship.
    full_layouts: f64,
    /// How often each ship lay at each spot, in those games.
    spots: [BTreeMap<Spot, f64>; 5],
    /// Games in which the shots of the opponent were seen.
    shot_games: f64,
    /// For each cell, the sum over those games of the place of the cell in
    /// the opponent's search order (see [`search_order`]).
    search_rank: [f64; CELLS],
}

impl Default for Memory {
    fn default() -> Memory {
        Memory {
            layouts: 0.0,
            ship_cells: [0.0; CELLS],
            full_layouts: 0.0,
            spots: Default::default(),
            shot_games: 0.0,
            search_rank: [0.0; CELLS],
        }
    }
}

/// The place of each cell in the search of the opponent, from 1.
///
/// Only search shots count: a shot next to an earlier hit follows a ship
/// that was found, so it says where our ships were, not where the opponent
/// likes to look. Cells that were not searched share the mean of the places
/// that are left.
pub fn search_order(shots: &[(Cell, Outcome)]) -> [f64; CELLS] {
    let mut rank = [0.0; CELLS];
    let mut hits = 0u128;
    let mut searched = 0u128;
    let mut next = 1.0;
    for &(cell, outcome) in shots {
        let follows_a_hit = cell.neighbors().any(|n| hits & n.bit() != 0);
        if !follows_a_hit {
            rank[cell.index()] = next;
            searched |= cell.bit();
            next += 1.0;
        }
        if outcome.is_hit() {
            hits |= cell.bit();
        }
    }
    let rest = (next + CELLS as f64) / 2.0;
    for cell in Cell::all().filter(|c| searched & c.bit() == 0) {
        rank[cell.index()] = rest;
    }
    rank
}

impl Memory {
    pub fn new() -> Memory {
        Memory::default()
    }

    /// Makes old games count less: every count is multiplied by `keep`
    /// (between 0 and 1). Call it before recording a new game.
    pub fn fade(&mut self, keep: f64) {
        let keep = keep.clamp(0.0, 1.0);
        self.layouts *= keep;
        self.full_layouts *= keep;
        self.shot_games *= keep;
        self.ship_cells.iter_mut().for_each(|c| *c *= keep);
        self.search_rank.iter_mut().for_each(|c| *c *= keep);
        for map in &mut self.spots {
            map.values_mut().for_each(|c| *c *= keep);
            map.retain(|_, c| *c > 1e-6);
        }
    }

    /// Records the layout of the opponent, shown at the end of a game.
    pub fn record_layout(&mut self, fleet: &Fleet) {
        self.record_ship_cells(fleet.occupied());
        self.full_layouts += 1.0;
        for p in fleet.placements() {
            *self.spots[p.kind.index()].entry((p.origin, p.orientation)).or_insert(0.0) += 1.0;
        }
    }

    /// Records the 17 ship cells of the opponent when only they are known:
    /// the bot sank the fleet, but nobody showed which ship lay where.
    /// A mask without exactly 17 cells is not a whole fleet and is ignored.
    pub fn record_ship_cells(&mut self, cells: u128) {
        if cells.count_ones() != 17 {
            return;
        }
        self.layouts += 1.0;
        for cell in Cell::all().filter(|c| cells & c.bit() != 0) {
            self.ship_cells[cell.index()] += 1.0;
        }
    }

    /// Records the shots of the opponent in one game, in order.
    pub fn record_shots(&mut self, shots: &[(Cell, Outcome)]) {
        if shots.is_empty() {
            return;
        }
        self.shot_games += 1.0;
        let order = search_order(shots);
        for (sum, rank) in self.search_rank.iter_mut().zip(order) {
            *sum += rank;
        }
    }

    /// Games after which the ship cells of the opponent were known (a weighted count).
    pub fn layouts(&self) -> f64 {
        self.layouts
    }

    /// Games after which the whole layout was known, ship by ship.
    pub fn full_layouts(&self) -> f64 {
        self.full_layouts
    }

    /// Games in which the shots of the opponent were seen (a weighted count).
    pub fn shot_games(&self) -> f64 {
        self.shot_games
    }

    /// How often this cell held a ship.
    pub fn ship_count(&self, cell: Cell) -> f64 {
        self.ship_cells[cell.index()]
    }

    /// How often this ship lay at this spot.
    pub fn spot_count(&self, kind: ShipKind, spot: Spot) -> f64 {
        self.spots[kind.index()].get(&spot).copied().unwrap_or(0.0)
    }

    /// The mean place of this cell in the search of the opponent, or `None`
    /// before the first game.
    pub fn mean_search_rank(&self, cell: Cell) -> Option<f64> {
        (self.shot_games > 0.0).then(|| self.search_rank[cell.index()] / self.shot_games)
    }

    /// The memory as text.
    pub fn to_text(&self) -> String {
        let mut out = String::from("battleship memory 1\n");
        let row = |values: &[f64]| values.iter().map(|v| format!("{v}")).collect::<Vec<_>>().join(" ");
        writeln!(out, "layouts {}", self.layouts).unwrap();
        writeln!(out, "ship_cells {}", row(&self.ship_cells)).unwrap();
        writeln!(out, "full_layouts {}", self.full_layouts).unwrap();
        for kind in FLEET {
            for (&(cell, orientation), count) in &self.spots[kind.index()] {
                let dir = if orientation == Orientation::Horizontal { 'h' } else { 'v' };
                writeln!(out, "spot {kind} {cell} {dir} {count}").unwrap();
            }
        }
        writeln!(out, "shot_games {}", self.shot_games).unwrap();
        writeln!(out, "search_rank {}", row(&self.search_rank)).unwrap();
        out
    }

    /// Reads a memory from text. Says which line is wrong.
    pub fn from_text(text: &str) -> Result<Memory, String> {
        let mut lines = text.lines();
        if lines.next() != Some("battleship memory 1") {
            return Err("not a battleship memory file (version 1)".to_string());
        }
        let mut memory = Memory::new();
        let number = |word: &str, line: &str| -> Result<f64, String> {
            match word.parse::<f64>() {
                Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
                _ => Err(format!("bad number {word:?} in line {line:?}")),
            }
        };
        let row = |words: &[&str], line: &str| -> Result<[f64; CELLS], String> {
            if words.len() != CELLS {
                return Err(format!("expected {CELLS} numbers in line starting {:?}", &line[..line.len().min(20)]));
            }
            let mut out = [0.0; CELLS];
            for (slot, word) in out.iter_mut().zip(words) {
                *slot = number(word, line)?;
            }
            Ok(out)
        };
        for line in lines.filter(|l| !l.trim().is_empty()) {
            let words: Vec<&str> = line.split_whitespace().collect();
            match words[..] {
                ["layouts", v] => memory.layouts = number(v, line)?,
                ["full_layouts", v] => memory.full_layouts = number(v, line)?,
                ["shot_games", v] => memory.shot_games = number(v, line)?,
                ["ship_cells", ref rest @ ..] => memory.ship_cells = row(rest, line)?,
                ["search_rank", ref rest @ ..] => memory.search_rank = row(rest, line)?,
                ["spot", kind, cell, dir, count] => {
                    let kind = FLEET.into_iter().find(|k| k.name() == kind).ok_or(format!("bad ship in {line:?}"))?;
                    let cell = Cell::parse(cell).ok_or(format!("bad cell in {line:?}"))?;
                    let orientation = match dir {
                        "h" => Orientation::Horizontal,
                        "v" => Orientation::Vertical,
                        _ => return Err(format!("bad direction in {line:?}")),
                    };
                    memory.spots[kind.index()].insert((cell, orientation), number(count, line)?);
                }
                _ => return Err(format!("unknown line {line:?}")),
            }
        }
        Ok(memory)
    }

    /// The file of an opponent in a folder. The name is reduced to letters,
    /// digits, `-` and `_`, so that it cannot leave the folder.
    pub fn path_for(dir: &Path, opponent: &str) -> Result<std::path::PathBuf, String> {
        let name: String = opponent
            .trim()
            .chars()
            .map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c.to_ascii_lowercase() } else { '_' })
            .collect();
        if name.is_empty() || name.len() > 64 {
            return Err("the name of the opponent must have 1 to 64 characters".to_string());
        }
        Ok(dir.join(format!("{name}.txt")))
    }

    /// One line for a person: what is remembered.
    pub fn summary(&self) -> String {
        format!(
            "{} layouts ({} ship by ship) and the shots of {} games",
            self.layouts, self.full_layouts, self.shot_games
        )
    }

    /// Loads the memory of an opponent. A missing file is an empty memory.
    pub fn load(path: &Path) -> Result<Memory, String> {
        match std::fs::read_to_string(path) {
            Ok(text) => Memory::from_text(&text).map_err(|e| format!("{}: {e}", path.display())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Memory::new()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    }

    /// Saves the memory. It writes a new file and renames it, so that a
    /// crash does not leave half a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let tmp = path.with_extension("tmp");
        std::fs::write(&tmp, self.to_text()).map_err(fail)?;
        std::fs::rename(&tmp, path).map_err(fail)
    }
}
