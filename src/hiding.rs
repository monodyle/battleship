//! Places the bot's ships where one opponent searches late.
//!
//! The memory holds the mean place of each cell in the search of the
//! opponent. If the search has a pattern, the bot draws several uniform
//! layouts and keeps the one that this opponent should need most shots for.
//! If it has no pattern, there is nothing to use, and the bot places as a bot
//! without a memory does.

use crate::engine::layout::{placements, sample_uniform_from};
use crate::engine::{Cell, Fleet, CELLS, FLEET, SIZE};
use crate::memory::Memory;
use rand::{Rng, RngCore};

/// How a drawn layout is judged. Higher is better for the bot.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub enum Score {
    /// The mean place of the 17 ship cells in the search.
    Cells,
    /// The place at which the search meets a ship, as a mean over the ships.
    Ships,
    /// The place at which the search meets the last ship.
    Last,
    /// The shots of a player who searches in the remembered order and
    /// shoots at a random cell around the open hits after each hit. It
    /// assumes nothing about how this opponent follows a hit.
    ReplayAny,
    /// The same, but the player goes around the newest hit first, in a fixed
    /// order. The simulated searchers do exactly that, and the memory does not
    /// say so: this is knowledge a player would not have. For comparison only.
    Replay,
}

impl Score {
    pub fn by_name(name: &str) -> Option<Score> {
        Some(match name {
            "cells" => Score::Cells,
            "ships" => Score::Ships,
            "last" => Score::Last,
            "replay" => Score::Replay,
            "replay-any" => Score::ReplayAny,
            _ => return None,
        })
    }
}

/// The settings of the placement.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Hiding {
    /// How many uniform layouts to choose from. More draws lean harder on
    /// the memory, and make the bot easier to predict.
    pub draws: usize,
    pub score: Score,
    /// The remembered places are shifted at random by up to this many places,
    /// anew in every game, so that the bot does not always pick the same cells.
    pub jitter: f64,
    /// The [`pattern`] from which on the search counts as a habit.
    pub gate: f64,
}

impl Hiding {
    /// The gate: random players without any habit stayed under 700 in 1,000
    /// series of 50 games with `keep` 0.98 (`noise_numbers` in `tests/placement.rs`). A scanner
    /// passes it after about 5 games.
    pub const DEFAULT: Hiding = Hiding { draws: 20, score: Score::ReplayAny, jitter: 3.0, gate: 700.0 };
}

/// Games that a cell needs before its own mean place counts as much as the
/// mean place of the whole board.
const PRIOR_GAMES: f64 = 1.0;

/// How strongly the places of the cells differ, over all games together.
///
/// This is the mean square between cells of an analysis of variance: for each
/// cell, the squared distance of its mean place from the mean of its colour,
/// times the games it was seen in, over the degrees of freedom. When every
/// game has a new order, the means draw together as fast as the games add up,
/// and the number stays near the variance within one game, whatever the
/// number of games. With a fixed order it grows with every game.
///
/// The two colours of the board (as on a chess board) are compared only
/// within themselves. Every ship covers both, so an opponent who only prefers
/// one colour leaves nothing to hide behind.
pub fn pattern(memory: &Memory) -> f64 {
    let mut square = 0.0;
    let mut freedom = 0.0;
    for colour in 0..2 {
        let cells: Vec<(f64, f64)> = Cell::all()
            .filter(|c| (c.row() + c.col()) % 2 == colour)
            .filter_map(|c| Some((memory.search_games(c), memory.mean_search_rank(c)?)))
            .collect();
        let games: f64 = cells.iter().map(|(n, _)| n).sum();
        if cells.len() < 2 || games <= 0.0 {
            continue;
        }
        let mean = cells.iter().map(|(n, rank)| n * rank).sum::<f64>() / games;
        square += cells.iter().map(|(n, rank)| n * (rank - mean).powi(2)).sum::<f64>();
        freedom += cells.len() as f64 - 1.0;
    }
    if freedom > 0.0 {
        square / freedom
    } else {
        0.0
    }
}

/// The remembered place of each cell in the search. Cells seen in few games
/// are pulled to the mean of the board; a cell never seen gets that mean.
fn places(memory: &Memory) -> [f64; CELLS] {
    let seen: Vec<(f64, f64)> =
        Cell::all().filter_map(|c| Some((memory.search_games(c), memory.mean_search_rank(c)?))).collect();
    let games: f64 = seen.iter().map(|(n, _)| n).sum();
    let mean = seen.iter().map(|(n, rank)| n * rank).sum::<f64>() / games.max(f64::MIN_POSITIVE);
    let mut out = [mean; CELLS];
    for cell in Cell::all() {
        if let Some(rank) = memory.mean_search_rank(cell) {
            let n = memory.search_games(cell);
            out[cell.index()] = (n * rank + PRIOR_GAMES * mean) / (n + PRIOR_GAMES);
        }
    }
    out
}

/// True when the remembered search has a pattern that the default settings act on.
pub fn has_pattern(memory: &Memory) -> bool {
    pattern(memory) >= Hiding::DEFAULT.gate
}

/// A layout for the next game against this opponent. Always legal.
pub fn place(memory: &Memory, hiding: Hiding, rng: &mut dyn RngCore) -> Fleet {
    // A pattern that is not a number counts as no pattern.
    if hiding.draws < 2 || !(pattern(memory) >= hiding.gate) {
        return Fleet::random(rng);
    }
    let mut places = places(memory);
    if hiding.jitter > 0.0 {
        places.iter_mut().for_each(|p| *p += rng.gen_range(-hiding.jitter..=hiding.jitter));
    }
    // The replay needs an order; cells with the same place go in random order.
    let mut order: Vec<(f64, u32, Cell)> = Cell::all().map(|c| (places[c.index()], rng.gen(), c)).collect();
    order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
    let order: Vec<Cell> = order.into_iter().map(|(_, _, c)| c).collect();

    let options = FLEET.map(|kind| placements(SIZE, SIZE, kind.len()));
    let mut best: Option<(f64, Vec<u128>)> = None;
    for _ in 0..hiding.draws {
        let ships = sample_uniform_from(&options, rng);
        let value = match hiding.score {
            Score::Cells => ships.iter().flat_map(|&s| cells_of(s)).map(|c| places[c.index()]).sum::<f64>(),
            Score::Ships => ships.iter().map(|&s| met_at(s, &places)).sum::<f64>(),
            Score::Last => ships.iter().map(|&s| met_at(s, &places)).fold(0.0, f64::max),
            Score::Replay => replay(&ships, &order, None) as f64,
            Score::ReplayAny => replay(&ships, &order, Some(&mut *rng)) as f64,
        };
        if best.as_ref().map_or(true, |(most, _)| value > *most) {
            best = Some((value, ships));
        }
    }
    Fleet::from_masks(&best.expect("at least one draw").1)
}

fn cells_of(mask: u128) -> impl Iterator<Item = Cell> {
    Cell::all().filter(move |c| mask & c.bit() != 0)
}

/// The place in the search at which a ship is met: its earliest cell.
fn met_at(ship: u128, places: &[f64; CELLS]) -> f64 {
    cells_of(ship).map(|c| places[c.index()]).fold(f64::INFINITY, f64::min)
}

/// Shots to sink the layout for a player who searches in this order and
/// shoots around each hit until every ship that was hit is sunk. With `any`,
/// the shots around the hits are drawn at random.
fn replay(ships: &[u128], order: &[Cell], mut any: Option<&mut dyn RngCore>) -> usize {
    let occupied = ships.iter().fold(0, |all, ship| all | ship);
    let mut shot = 0u128;
    let mut open: Vec<Cell> = Vec::new();
    let mut search = order.iter();
    while occupied & !shot != 0 {
        let mut around = open.iter().rev().flat_map(|c| c.neighbors()).filter(|c| shot & c.bit() == 0);
        let near = match any.as_mut() {
            None => around.next(),
            Some(rng) => {
                let cells: Vec<Cell> = around.collect();
                (!cells.is_empty()).then(|| cells[rng.gen_range(0..cells.len())])
            }
        };
        let Some(cell) = near.or_else(|| search.by_ref().copied().find(|c| shot & c.bit() == 0)) else {
            break;
        };
        shot |= cell.bit();
        if occupied & cell.bit() != 0 {
            open.push(cell);
            let whole = |ship: &u128| ship & shot == 0 || ship & !shot == 0;
            if ships.iter().all(whole) {
                open.clear();
            }
        }
    }
    shot.count_ones() as usize
}
