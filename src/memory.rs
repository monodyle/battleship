//! What the bot remembers about one opponent between games: where the
//! opponent puts ships, and where the opponent shoots first.
//!
//! The memory holds counts only. It is saved as a small text file, one file
//! per opponent, so that a person can read and delete it.

use crate::engine::{Cell, Fleet, Orientation, Outcome, Placement, ShipKind, CELLS, FLEET};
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
    /// For each cell, the sum of its places in the opponent's search order
    /// (see [`search_order`]) over the games that say something about it.
    search_rank: [f64; CELLS],
    /// For each cell, the number of those games.
    search_seen: [f64; CELLS],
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
            search_seen: [0.0; CELLS],
        }
    }
}

/// The place of each cell in the search of the opponent, from 1, or `None`
/// where the game says nothing about it.
///
/// Only search shots count. A shot next to an open hit follows a ship that
/// was found, so it says where the bot's ships were, not where the opponent
/// likes to look: such a cell gets `None`. Once every hit belongs to a sunk
/// ship the opponent is searching again, so the hits are forgotten.
/// Cells that were never shot were searched later than all search shots;
/// they share the mean of the places that are left.
pub fn search_order(shots: &[(Cell, Outcome)]) -> [Option<f64>; CELLS] {
    let mut rank = [None; CELLS];
    let mut shot = 0u128;
    let mut open_hits = 0u128;
    let (mut hit_count, mut sunk_cells) = (0usize, 0usize);
    let mut next = 1.0;
    for &(cell, outcome) in shots {
        shot |= cell.bit();
        let follows_a_hit = cell.neighbors().any(|n| open_hits & n.bit() != 0);
        if !follows_a_hit {
            rank[cell.index()] = Some(next);
            next += 1.0;
        }
        if outcome.is_hit() {
            open_hits |= cell.bit();
            hit_count += 1;
        }
        if let Outcome::Sunk(kind) = outcome {
            sunk_cells += kind.len();
            if hit_count == sunk_cells {
                open_hits = 0;
            }
        }
    }
    let unshot = CELLS - shot.count_ones() as usize;
    if unshot > 0 {
        // The places next, next + 1, ..., one for each unshot cell.
        let rest = next + (unshot as f64 - 1.0) / 2.0;
        for cell in Cell::all().filter(|c| shot & c.bit() == 0) {
            rank[cell.index()] = Some(rest);
        }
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
        self.fade_layouts(keep);
        self.fade_shots(keep);
    }

    /// Fades what is known of the opponent's layouts only.
    pub fn fade_layouts(&mut self, keep: f64) {
        let keep = keep.clamp(0.0, 1.0);
        self.layouts *= keep;
        self.full_layouts *= keep;
        self.ship_cells.iter_mut().for_each(|c| *c *= keep);
        for map in &mut self.spots {
            map.values_mut().for_each(|c| *c *= keep);
            map.retain(|_, c| *c > 1e-6);
        }
    }

    /// Fades what is known of the opponent's shots only.
    pub fn fade_shots(&mut self, keep: f64) {
        let keep = keep.clamp(0.0, 1.0);
        self.shot_games *= keep;
        self.search_rank.iter_mut().for_each(|c| *c *= keep);
        self.search_seen.iter_mut().for_each(|c| *c *= keep);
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
    ///
    /// Such layouts are a biased sample: they are known only from games the
    /// bot won, and layouts that are hard for the bot are won less often.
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
        for (i, rank) in search_order(shots).into_iter().enumerate() {
            if let Some(rank) = rank {
                self.search_rank[i] += rank;
                self.search_seen[i] += 1.0;
            }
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
    /// when no game says anything about it.
    pub fn mean_search_rank(&self, cell: Cell) -> Option<f64> {
        let seen = self.search_seen[cell.index()];
        (seen > 0.0).then(|| self.search_rank[cell.index()] / seen)
    }

    /// The number of games that say something about the place of this cell
    /// in the search of the opponent (a weighted count).
    pub fn search_games(&self, cell: Cell) -> f64 {
        self.search_seen[cell.index()]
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
        writeln!(out, "search_seen {}", row(&self.search_seen)).unwrap();
        out
    }

    /// Reads a memory from text. Says which line is wrong.
    ///
    /// Every fixed line must be there exactly once, each spot must fit on
    /// the board, and the counts must agree with each other. A file that was
    /// cut off or edited badly is refused and not silently repaired.
    pub fn from_text(text: &str) -> Result<Memory, String> {
        let mut lines = text.lines();
        if lines.next() != Some("battleship memory 1") {
            return Err("not a battleship memory file (version 1)".to_string());
        }
        let mut memory = Memory::new();
        let start = |line: &str| line.chars().take(20).collect::<String>();
        let number = |word: &str, line: &str| -> Result<f64, String> {
            match word.parse::<f64>() {
                Ok(v) if v.is_finite() && v >= 0.0 => Ok(v),
                _ => Err(format!("bad number {word:?} in the line starting {:?}", start(line))),
            }
        };
        let row = |words: &[&str], line: &str| -> Result<[f64; CELLS], String> {
            if words.len() != CELLS {
                return Err(format!("expected {CELLS} numbers in the line starting {:?}", start(line)));
            }
            let mut out = [0.0; CELLS];
            for (slot, word) in out.iter_mut().zip(words) {
                *slot = number(word, line)?;
            }
            Ok(out)
        };
        const FIXED: [&str; 6] = ["layouts", "ship_cells", "full_layouts", "shot_games", "search_rank", "search_seen"];
        let mut seen = [false; 6];
        for line in lines.filter(|l| !l.trim().is_empty()) {
            let words: Vec<&str> = line.split_whitespace().collect();
            if let Some(i) = FIXED.iter().position(|name| *name == words[0]) {
                if std::mem::replace(&mut seen[i], true) {
                    return Err(format!("the line {:?} is there twice", words[0]));
                }
            }
            match words[..] {
                ["layouts", v] => memory.layouts = number(v, line)?,
                ["full_layouts", v] => memory.full_layouts = number(v, line)?,
                ["shot_games", v] => memory.shot_games = number(v, line)?,
                ["ship_cells", ref rest @ ..] => memory.ship_cells = row(rest, line)?,
                ["search_rank", ref rest @ ..] => memory.search_rank = row(rest, line)?,
                ["search_seen", ref rest @ ..] => memory.search_seen = row(rest, line)?,
                ["spot", kind, cell, dir, count] => {
                    let kind = FLEET.into_iter().find(|k| k.name() == kind).ok_or(format!("bad ship in {line:?}"))?;
                    let origin = Cell::parse(cell).ok_or(format!("bad cell in {line:?}"))?;
                    let orientation = match dir {
                        "h" => Orientation::Horizontal,
                        "v" => Orientation::Vertical,
                        _ => return Err(format!("bad direction in {line:?}")),
                    };
                    if (Placement { kind, origin, orientation }).mask().is_none() {
                        return Err(format!("the ship leaves the board in {line:?}"));
                    }
                    let count = number(count, line)?;
                    if memory.spots[kind.index()].insert((origin, orientation), count).is_some() {
                        return Err(format!("the spot is there twice: {line:?}"));
                    }
                }
                _ => return Err(format!("unknown line starting {:?}", start(line))),
            }
        }
        if let Some(i) = seen.iter().position(|s| !s) {
            return Err(format!("the line {:?} is missing", FIXED[i]));
        }
        // The counts must agree: 17 ship cells per layout, one spot of each
        // ship per full layout.
        let close = |a: f64, b: f64| (a - b).abs() <= 1e-6 * (1.0 + a.abs().max(b.abs()));
        if !close(memory.ship_cells.iter().sum(), 17.0 * memory.layouts) {
            return Err("ship_cells does not add up to 17 cells per layout".to_string());
        }
        for kind in FLEET {
            if !close(memory.spots[kind.index()].values().sum(), memory.full_layouts) {
                return Err(format!("the spots of the {kind} do not add up to full_layouts"));
            }
        }
        if memory.full_layouts > memory.layouts + 1e-6 {
            return Err("full_layouts is larger than layouts".to_string());
        }
        Ok(memory)
    }

    /// The file of an opponent in a folder. Capital and small letters are
    /// the same opponent. Letters a-z, digits, `-` and `_` stay; every other
    /// byte is written as `%XX`. So two names never share a file, and a name
    /// cannot leave the folder.
    pub fn path_for(dir: &Path, opponent: &str) -> Result<std::path::PathBuf, String> {
        let mut name = String::new();
        for byte in opponent.trim().to_lowercase().bytes() {
            if byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-' || byte == b'_' {
                name.push(byte as char);
            } else {
                write!(name, "%{byte:02X}").unwrap();
            }
        }
        if name.is_empty() || name.len() > 120 {
            return Err("the name of the opponent is empty or too long".to_string());
        }
        Ok(dir.join(format!("{name}.txt")))
    }

    /// One line for a person: what is remembered.
    pub fn summary(&self) -> String {
        // Old games fade, so the counts are not whole numbers.
        let n = |x: f64| if x.fract() == 0.0 { format!("{x}") } else { format!("{x:.1}") };
        let faded = [self.layouts, self.full_layouts, self.shot_games].iter().any(|x| x.fract() != 0.0);
        format!(
            "{} layouts ({} ship by ship) and the shots of {} games{}",
            n(self.layouts),
            n(self.full_layouts),
            n(self.shot_games),
            if faded { " (older games count less)" } else { "" }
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

    /// Checks that a memory can be saved at this path, before a game is
    /// played for it: creates the folder and writes a small test file.
    pub fn check_writable(path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let probe = path.with_extension(format!("probe{}", std::process::id()));
        std::fs::write(&probe, b"").map_err(fail)?;
        std::fs::remove_file(&probe).map_err(fail)
    }

    /// Saves the memory. It writes a new file and renames it, so that a
    /// crash does not leave half a file.
    pub fn save(&self, path: &Path) -> Result<(), String> {
        let fail = |e: std::io::Error| format!("{}: {e}", path.display());
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            std::fs::create_dir_all(dir).map_err(fail)?;
        }
        let tmp = path.with_extension(format!("tmp{}", std::process::id()));
        std::fs::write(&tmp, self.to_text()).map_err(fail)?;
        std::fs::rename(&tmp, path).map_err(fail)
    }
}
