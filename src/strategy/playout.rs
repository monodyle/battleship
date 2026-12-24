//! Tries the best few cells in playouts: the rest of the game is played out
//! with `density` on layouts that fit the answers, and the cell with the
//! fewest shots to the end is taken.

use super::posterior::{fitting_layouts, Layout};
use super::{Density, Knowledge, Shooter};
use crate::engine::layout::placements;
use crate::engine::{Cell, Outcome, ShipKind, CELLS, FLEET, SIZE};
use std::sync::OnceLock;

/// The settings of [`Playout`].
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct PlayoutSettings {
    /// How many cells are tried, the best by the `density` score.
    pub top: usize,
    /// How many more are tried, the best by the share of the drawn layouts.
    pub hit: usize,
    /// How many cells are tried when all fitting layouts are played.
    pub exact: usize,
    /// The most layouts per move.
    pub layouts: usize,
    /// After this many layouts, and each time the number has doubled, the
    /// cells that are clearly worse than the best one are dropped.
    pub first: usize,
    /// Dropped: worse than the best by more than this many standard errors.
    pub drop: f64,
    /// The same limit for the cell of `density`. A low limit would let the
    /// luck of the first layouts pass by the margin.
    pub keep: f64,
    /// Another cell than the one of `density` must be better by more than
    /// this many standard errors of the paired difference.
    pub margin: f64,
    /// Use playouts while no hit is open.
    pub hunting: bool,
    /// Use playouts while a hit is open.
    pub finishing: bool,
    /// Use playouts from this many shots fired on, `density` before.
    pub from: usize,
    /// Use playouts only when all fitting layouts are played.
    pub only_exact: bool,
    /// No new layouts after this much work in one move, in thousands of shots.
    pub work: usize,
}

impl PlayoutSettings {
    pub const DEFAULT: PlayoutSettings = PlayoutSettings {
        top: 6,
        hit: 2,
        exact: 16,
        layouts: 2048,
        first: 256,
        drop: 1.5,
        keep: 3.5,
        margin: 1.5,
        hunting: true,
        finishing: true,
        from: 10,
        only_exact: false,
        work: 400,
    };

    /// Reads changes to the default, like `top=4:margin=2:when=hunt`.
    /// `default` changes nothing.
    pub fn parse(text: &str) -> Option<PlayoutSettings> {
        let mut s = PlayoutSettings::DEFAULT;
        for part in text.split(':').filter(|p| *p != "default") {
            let (key, value) = part.split_once('=')?;
            let whole = || value.parse::<usize>().ok();
            let number = || value.parse::<f64>().ok().filter(|x| x.is_finite() && *x >= 0.0);
            match key {
                "top" => s.top = whole()?.max(1),
                "hit" => s.hit = whole()?,
                "exact" => s.exact = whole()?.max(1),
                "layouts" => s.layouts = whole()?.clamp(1, 60_000),
                "first" => s.first = whole()?.max(2),
                "drop" => s.drop = number()?,
                "keep" => s.keep = number()?,
                "margin" => s.margin = number()?,
                "from" => s.from = whole()?,
                "work" => s.work = whole()?,
                "when" => {
                    (s.hunting, s.finishing, s.only_exact) = match value {
                        "all" => (true, true, false),
                        "hunt" => (true, false, false),
                        "finish" => (false, true, false),
                        "exact" => (true, true, true),
                        _ => return None,
                    }
                }
                _ => return None,
            }
        }
        Some(s)
    }
}

/// Shoots the cell from which `density` needs the fewest shots to the end of
/// the game, on average over layouts that fit the answers.
///
/// The candidates are the best cells by the `density` score, and a few by
/// their share of the layouts. All are tried on the same layouts, so their
/// luck is shared. When few layouts fit, all of them are played and the means
/// are exact. Otherwise the choice of `density` stays unless another cell is
/// better by a margin.
///
/// The layouts are drawn with a seed made from the position, and the work is
/// limited by a count of shots, not by the clock. So the same position always
/// gives the same shot. If no layout fits the answers, `density` picks.
pub struct Playout {
    settings: PlayoutSettings,
    density: Density,
}

impl Playout {
    pub fn new(settings: PlayoutSettings) -> Playout {
        Playout { settings, density: Density::new() }
    }
}

impl Default for Playout {
    fn default() -> Playout {
        Playout::new(PlayoutSettings::DEFAULT)
    }
}

/// The shots to the end of the game that shooting `b` saves against shooting
/// `a`, when `density` plays on: mean and standard error over at most
/// `layouts` layouts. They are not the layouts that [`Playout`] draws, so
/// this is a fair judge of its choices. Each `salt` draws other layouts.
pub fn shots_saved(knowledge: &Knowledge, a: Cell, b: Cell, layouts: usize, salt: u64) -> (f64, f64) {
    let (layouts, all) = fitting_layouts(knowledge, layouts.clamp(1, 60_000), !salt);
    if a == b || layouts.is_empty() {
        return (0.0, 0.0);
    }
    let mut table = Table::new(knowledge, &layouts);
    table.play(b, 0..layouts.len());
    let with_b = table.shots.clone();
    table.play(a, 0..layouts.len());
    let (mean, se) = difference(&with_b, &table.shots);
    (mean, if all { 0.0 } else { se })
}

impl Shooter for Playout {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        let s = self.settings;
        let scores = self.density.scores(knowledge);
        let mut cells: Vec<Cell> = knowledge.open_cells().collect();
        // The order of `density`: score, then odd cells, then the first.
        let odd = |c: &Cell| (c.row() + c.col()) % 2;
        cells.sort_by(|a, b| {
            let by_score = scores[b.index()].total_cmp(&scores[a.index()]);
            by_score.then(odd(b).cmp(&odd(a))).then(a.index().cmp(&b.index()))
        });
        let base = cells[0];
        let sunk: usize = FLEET.iter().filter(|k| knowledge.is_sunk(**k)).map(|k| k.len()).sum();
        let hunting = knowledge.hit_count() == sunk;
        if cells.len() == 1 || knowledge.shots_fired() < s.from || !(if hunting { s.hunting } else { s.finishing }) {
            return base;
        }
        let (layouts, all) = fitting_layouts(knowledge, s.layouts, 0);
        if layouts.is_empty() || (s.only_exact && !all) {
            return base;
        }

        let mut share = [0u32; CELLS];
        for layout in &layouts {
            for_each_bit(layout.iter().fold(0, |a, m| a | m) & !knowledge.shot_mask(), |c| share[c] += 1);
        }
        let mut by_share = cells.clone();
        by_share.retain(|c| share[c.index()] > 0);
        by_share.sort_by_key(|c| std::cmp::Reverse(share[c.index()]));
        let (top, hit) = if all { (1, s.exact) } else { (s.top, s.hit) };
        let mut tried: Vec<Cell> = cells.iter().copied().take(top).collect();
        for cell in by_share.into_iter().take(hit) {
            if !tried.contains(&cell) {
                tried.push(cell);
            }
        }
        if tried.len() == 1 {
            return base;
        }

        // `shots[i]`: the shots to the end from cell `i`, for each layout.
        let mut table = Table::new(knowledge, &layouts);
        let mut alive: Vec<usize> = (0..tried.len()).collect();
        let mut shots: Vec<Vec<u16>> = vec![Vec::with_capacity(layouts.len()); tried.len()];
        let mut done = 0;
        let mut goal = if all { layouts.len() } else { s.first };
        let mut best;
        loop {
            let end = goal.min(layouts.len());
            for &i in &alive {
                table.play(tried[i], done..end);
                shots[i].extend_from_slice(&table.shots[done..end]);
            }
            done = end;
            best = alive[0];
            for &i in &alive[1..] {
                if total(&shots[i]) < total(&shots[best]) {
                    best = i;
                }
            }
            if done == layouts.len() || table.work >= s.work * 1000 {
                break;
            }
            alive.retain(|&i| {
                let (mean, se) = difference(&shots[best], &shots[i]);
                let limit = if i == 0 { s.keep } else { s.drop };
                i == best || mean <= limit * se
            });
            if alive.len() == 1 {
                break;
            }
            goal = done * 2;
        }
        if best == 0 {
            return base;
        }
        if !all && alive.contains(&0) {
            let (mean, se) = difference(&shots[0], &shots[best]);
            if mean >= -s.margin * se {
                return base;
            }
        }
        tried[best]
    }
}

fn total(shots: &[u16]) -> u64 {
    shots.iter().map(|&s| u64::from(s)).sum()
}

/// The mean of `b - a`, layout by layout, and its standard error.
fn difference(a: &[u16], b: &[u16]) -> (f64, f64) {
    let n = a.len() as f64;
    let (mut sum, mut squares) = (0i64, 0i64);
    for (&a, &b) in a.iter().zip(b) {
        let d = i64::from(b) - i64::from(a);
        sum += d;
        squares += d * d;
    }
    let mean = sum as f64 / n;
    let var = (squares as f64 / n - mean * mean).max(0.0) * n / (n - 1.0).max(1.0);
    (mean, (var / n).sqrt())
}

/// A placement with its cells as a walk over the board.
#[derive(Copy, Clone)]
struct Place {
    mask: u128,
    start: u8,
    stride: u8,
}

struct Places {
    /// By ship length.
    all: [Vec<Place>; 6],
    /// `through[len][cell]`: the placements over a cell.
    through: [Vec<Vec<Place>>; 6],
}

fn places() -> &'static Places {
    static PLACES: OnceLock<Places> = OnceLock::new();
    PLACES.get_or_init(|| {
        let all: [Vec<Place>; 6] = std::array::from_fn(|len| {
            if len < 2 {
                return Vec::new();
            }
            let place = |mask: u128| Place {
                mask,
                start: mask.trailing_zeros() as u8,
                stride: if mask & (mask >> 1) != 0 { 1 } else { SIZE as u8 },
            };
            placements(SIZE, SIZE, len).into_iter().map(place).collect()
        });
        let through = std::array::from_fn(|len| {
            let over = |c: usize| all[len].iter().copied().filter(|p| p.mask >> c & 1 == 1).collect();
            (0..CELLS).map(over).collect()
        });
        Places { all, through }
    })
}

/// The weight of a placement by the number of open hits it crosses, times 2.
const WEIGHTS: [f32; 6] = [2.0, 12.0, 72.0, 432.0, 2592.0, 15552.0];

/// The scores of `density` in a playout, kept up to date shot by shot.
///
/// A key is twice the score, plus 1 on odd cells, so the largest key is the
/// choice of `density`. The first of equal keys wins, as there. Keys are whole
/// numbers far below 2^24, so `f32` is exact. Cells already shot are at minus
/// infinity.
#[derive(Clone)]
struct Scores {
    keys: [f32; 104],
    shot: u128,
    /// Hits that belong to no sunk ship.
    open: u128,
    /// Misses and sunk ships.
    blocked: u128,
    /// How many ships of each length are afloat.
    afloat: [u8; 6],
}

impl Scores {
    fn new() -> Scores {
        let mut scores = Scores {
            keys: [f32::NEG_INFINITY; 104],
            shot: 0,
            open: 0,
            blocked: 0,
            afloat: [0, 0, 1, 2, 1, 1],
        };
        for cell in Cell::all() {
            scores.keys[cell.index()] = ((cell.row() + cell.col()) % 2) as f32;
        }
        for len in 2..=5 {
            for place in &places().all[len] {
                scores.add(len, place, 2.0 * f32::from(scores.afloat[len]));
            }
        }
        scores
    }

    #[inline(always)]
    fn add(&mut self, len: usize, place: &Place, value: f32) {
        let mut cell = place.start as usize;
        for _ in 0..len {
            self.keys[cell] += value;
            cell += place.stride as usize;
        }
    }

    /// Changes the weight of every placement over the cell by this factor.
    #[inline(always)]
    fn scale(&mut self, cell: usize, factor: f32) {
        let places = places();
        for len in 2..=5 {
            if self.afloat[len] == 0 {
                continue;
            }
            let change = f32::from(self.afloat[len]) * (factor - 1.0);
            for place in &places.through[len][cell] {
                if place.mask & self.blocked == 0 {
                    self.add(len, place, change * WEIGHTS[(place.mask & self.open).count_ones() as usize]);
                }
            }
        }
    }

    fn best(&self) -> usize {
        let mut top = [f32::NEG_INFINITY; 8];
        for chunk in self.keys.chunks_exact(8) {
            for (top, &key) in top.iter_mut().zip(chunk) {
                *top = if key > *top { key } else { *top };
            }
        }
        let top = top.into_iter().fold(f32::NEG_INFINITY, |a, b| if b > a { b } else { a });
        self.keys.iter().position(|&k| k == top).expect("the largest key is in the list")
    }

    /// Adds an answer. Returns false when a sunk ship can lie in more than one
    /// way: `density` then shares its cells out, which this type cannot do.
    #[inline]
    fn record(&mut self, cell: usize, answer: u8) -> bool {
        let bit = 1u128 << cell;
        self.shot |= bit;
        match answer {
            MISS => {
                self.scale(cell, 0.0);
                self.blocked |= bit;
            }
            HIT => {
                self.scale(cell, WEIGHTS[1] / WEIGHTS[0]);
                self.open |= bit;
            }
            sunk => {
                let len = FLEET[(sunk - SUNK) as usize].len();
                let allowed = self.open | bit;
                let mut fits = places().through[len][cell].iter().filter(|p| p.mask & !allowed == 0);
                let (Some(ship), None) = (fits.next(), fits.next()) else { return false };
                for place in &places().all[len] {
                    if place.mask & self.blocked == 0 {
                        self.add(len, place, -WEIGHTS[(place.mask & self.open).count_ones() as usize]);
                    }
                }
                self.afloat[len] -= 1;
                for_each_bit(ship.mask, |c| {
                    self.scale(c, 0.0);
                    self.blocked |= 1 << c;
                    self.open &= !(1 << c);
                });
            }
        }
        self.keys[cell] = f32::NEG_INFINITY;
        true
    }
}

/// Answers as small numbers. `SUNK + i` is the ship `FLEET[i]`.
const MISS: u8 = 0;
const HIT: u8 = 1;
const SUNK: u8 = 2;

fn code(outcome: Outcome) -> u8 {
    match outcome {
        Outcome::Miss => MISS,
        Outcome::Hit => HIT,
        Outcome::Sunk(kind) => SUNK + kind.index() as u8,
    }
}

fn outcome(code: u8) -> Outcome {
    match code {
        MISS => Outcome::Miss,
        HIT => Outcome::Hit,
        sunk => Outcome::Sunk(ship(sunk)),
    }
}

fn ship(code: u8) -> ShipKind {
    FLEET[(code - SUNK) as usize]
}

#[inline(always)]
fn answer(layout: &Layout, shot: u128, cell: usize) -> u8 {
    for (i, &mask) in layout.iter().enumerate() {
        if mask >> cell & 1 == 1 {
            return if mask & !(shot | 1 << cell) == 0 { SUNK + i as u8 } else { HIT };
        }
    }
    MISS
}

/// Plays layouts to the end with `density`.
///
/// Layouts that gave the same answers so far are in the same position, so
/// `density` chooses once for all of them.
struct Table<'a> {
    layouts: &'a [Layout],
    /// `None` when the cells of a sunk ship are unclear at the start.
    start: Option<Scores>,
    path: Vec<(Cell, Outcome)>,
    given: usize,
    density: Density,
    /// Shots to the end, the first one counted, by layout.
    shots: Vec<u16>,
    codes: Vec<u8>,
    /// Shots chosen so far. A slow one counts as 20.
    work: usize,
}

impl<'a> Table<'a> {
    fn new(knowledge: &Knowledge, layouts: &'a [Layout]) -> Table<'a> {
        let mut scores = Scores::new();
        let clear = knowledge.history().iter().all(|&(cell, outcome)| scores.record(cell.index(), code(outcome)));
        Table {
            layouts,
            start: clear.then_some(scores),
            path: knowledge.history().to_vec(),
            given: knowledge.shots_fired(),
            density: Density::new(),
            shots: vec![0; layouts.len()],
            codes: vec![0; layouts.len()],
            work: 0,
        }
    }

    /// Shoots `first`, then plays on with `density`. Fills `shots[range]`.
    fn play(&mut self, first: Cell, range: std::ops::Range<usize>) {
        let mut group: Vec<u16> = range.map(|i| i as u16).collect();
        self.go(self.start.clone(), first.index(), &mut group);
        debug_assert_eq!(self.path.len(), self.given);
    }

    /// Shoots `cell` at the layouts of the group, and plays on.
    /// Without scores the real `density` chooses from the path.
    fn go(&mut self, mut scores: Option<Scores>, mut cell: usize, group: &mut [u16]) {
        let depth = self.path.len();
        loop {
            self.work += if scores.is_some() { 1 } else { 20 };
            let shot = match &scores {
                Some(scores) => scores.shot,
                None => self.path.iter().fold(0, |mask, (cell, _)| mask | cell.bit()),
            };
            let mut seen = 0u8;
            for &i in group.iter() {
                let code = answer(&self.layouts[i as usize], shot, cell);
                self.codes[i as usize] = code;
                seen |= 1 << code;
            }
            let at = Cell::from_index(cell).expect("a cell of the board");
            if seen.is_power_of_two() {
                let code = seen.trailing_zeros() as u8;
                self.path.push((at, outcome(code)));
                match self.next(&mut scores, cell, code) {
                    Some(next) => cell = next,
                    None => {
                        self.finish(group);
                        break;
                    }
                }
                continue;
            }
            let mut rest = group;
            for code in 0..SUNK + 5 {
                if seen >> code & 1 == 0 {
                    continue;
                }
                let mut n = 0;
                for i in 0..rest.len() {
                    if self.codes[rest[i] as usize] == code {
                        rest.swap(i, n);
                        n += 1;
                    }
                }
                let (part, others) = rest.split_at_mut(n);
                rest = others;
                self.path.push((at, outcome(code)));
                let mut scores = scores.clone();
                match self.next(&mut scores, cell, code) {
                    Some(next) => self.go(scores, next, part),
                    None => self.finish(part),
                }
                self.path.pop();
            }
            break;
        }
        self.path.truncate(depth);
    }

    /// Adds the answer, the last one of the path, and returns the next shot.
    /// `None` when the fleet is sunk.
    fn next(&mut self, scores: &mut Option<Scores>, cell: usize, code: u8) -> Option<usize> {
        if code >= SUNK && self.path.iter().filter(|(_, o)| matches!(o, Outcome::Sunk(_))).count() == 5 {
            return None;
        }
        if scores.as_mut().is_some_and(|s| !s.record(cell, code)) {
            *scores = None;
        }
        Some(match scores {
            Some(scores) => scores.best(),
            None => {
                let knowledge = Knowledge::from_history(&self.path).expect("answers of a real layout");
                self.density.next_shot(&knowledge).index()
            }
        })
    }

    fn finish(&mut self, group: &[u16]) {
        for &i in group {
            self.shots[i as usize] = (self.path.len() - self.given) as u16;
        }
    }
}

/// Calls `f` with the index of each cell in the mask.
fn for_each_bit(mut mask: u128, mut f: impl FnMut(usize)) {
    while mask != 0 {
        f(mask.trailing_zeros() as usize);
        mask &= mask - 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plays one layout with the real `density`, without any shortcut.
    fn plain(knowledge: &Knowledge, first: Cell, layout: &Layout) -> u16 {
        let mut knowledge = knowledge.clone();
        let mut density = Density::new();
        let mut cell = first;
        let mut shots = 0;
        loop {
            let code = answer(layout, knowledge.shot_mask(), cell.index());
            knowledge.record(cell, outcome(code)).unwrap();
            shots += 1;
            if knowledge.all_sunk() {
                return shots;
            }
            cell = density.next_shot(&knowledge);
        }
    }

    fn check(knowledge: &Knowledge, layouts: &[Layout]) {
        let mut table = Table::new(knowledge, layouts);
        for first in knowledge.open_cells().step_by(17) {
            table.play(first, 0..layouts.len());
            for (layout, &shots) in layouts.iter().zip(&table.shots) {
                assert_eq!(shots, plain(knowledge, first, layout), "{first} after {:?}", knowledge.history());
            }
        }
    }

    #[test]
    fn fast_playouts_are_games_of_density() {
        // Positions along games with odd shots, so that they are messy.
        let (starts, _) = fitting_layouts(&Knowledge::new(), 40, 0);
        for (i, layout) in starts.iter().enumerate() {
            let mut knowledge = Knowledge::new();
            let mut density = Density::new();
            while !knowledge.all_sunk() {
                if knowledge.shots_fired() % 8 == i % 8 {
                    let (layouts, _) = fitting_layouts(&knowledge, 30, 0);
                    assert!(!layouts.is_empty());
                    check(&knowledge, &layouts);
                }
                let mut cell = density.next_shot(&knowledge);
                if (knowledge.shots_fired() + i) % 3 == 0 {
                    cell = knowledge.open_cells().nth((knowledge.shots_fired() * 7 + i) % 30 % (100 - knowledge.shots_fired())).unwrap();
                }
                let code = answer(layout, knowledge.shot_mask(), cell.index());
                knowledge.record(cell, outcome(code)).unwrap();
            }
        }
    }

    #[test]
    fn playouts_also_run_when_a_sunk_ship_is_unclear() {
        // The destroyer is D5-E5 or E4-E5.
        let at = |s: &str| Cell::parse(s).unwrap();
        let history =
            [(at("D5"), Outcome::Hit), (at("E4"), Outcome::Hit), (at("E5"), Outcome::Sunk(ShipKind::Destroyer))];
        let knowledge = Knowledge::from_history(&history).unwrap();
        let (layouts, _) = fitting_layouts(&knowledge, 60, 0);
        assert!(Table::new(&knowledge, &layouts).start.is_none());
        check(&knowledge, &layouts);
        assert!(!knowledge.is_shot(Playout::default().next_shot(&knowledge)));
    }
}
