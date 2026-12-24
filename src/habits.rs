//! Where this opponent is likely to put each ship: a weight for every
//! placement, made from the counts in a [`Memory`].
//!
//! Few games are remembered, and a ship has 120 to 180 places, so the counts
//! alone say little. Two simple models of a person read them:
//!
//! - A taste for parts of the board. A smooth map gives every cell a value,
//!   and a placement is `exp(sum of its cells)` times as likely as without a
//!   taste. The map has 24 numbers. A prior holds them near 0, so that a few
//!   games move them a little and many games move them freely.
//! - Favourite places. The opponent repeats a place used before with chance
//!   `n / (n + alpha)` after `n` games, and else follows the taste. How much
//!   to believe in repeats comes from the repeats seen so far: opponents
//!   without favourites almost never put five ships on old places.
//!
//! People change. Before the taste is read, the last layouts are compared
//! with the older ones, see `current`. If two tastes explain them better than
//! one, only the layouts since the change count for the taste.

use crate::engine::layout::placements;
use crate::engine::{Cell, Orientation, CELLS, FLEET, SIZE};
use crate::memory::{Memory, Spot};
use std::f64::consts::PI;
use std::sync::OnceLock;

/// Waves along each side of the board: 0 to 4 half waves.
const WAVES: usize = 5;
/// The numbers of the map: every pair of waves but the flat one.
const TERMS: usize = WAVES * WAVES - 1;

/// The first belief that an opponent has a taste, and how strong it may be:
/// the spread of the numbers of the map.
const TASTE: f64 = 0.5;
const TASTES: [f64; 3] = [0.05, 0.1, 0.2];
/// Below this belief in a habit the bot shoots as without a memory. Weights
/// that only say "perhaps" cost shots: they break the even pattern of the
/// search for nothing. The limit is below the first belief, so the bot leans
/// weakly to the layouts of the first games, until they speak against a habit.
const HABIT: f64 = 0.35;
/// The repeating opponents that are thought possible: a small `alpha`
/// repeats often. The first belief in each is `REPEATER`.
const ALPHAS: [f64; 3] = [1.0, 4.0, 16.0];
const REPEATER: f64 = 0.02;

/// The chance that the opponent changes the taste after a game, before any
/// layout is seen. A higher chance finds a change sooner, and more often sees
/// one where there is none: that forgets layouts that were still good.
pub const CHANGE: f64 = 0.05;

/// The broad waves, as numbers of terms: together at most 4 of rows squared
/// plus columns squared. A change of habit must show within a few games, and
/// a few games can only tell broad maps apart: each number more that is
/// fitted costs evidence.
const BROAD: [usize; 5] = [0, 1, 4, 5, 9];
type Broad = [f64; BROAD.len()];
/// The size of a taste in the test for a change.
const CHANGE_TASTE: f64 = 0.15;

type Terms = [f64; TERMS];

/// Remembered layouts for the taste: how many, and how often each cell held
/// a ship.
struct Seen {
    games: f64,
    cells: [f64; CELLS],
}

/// One placement: its spot in the memory and its terms, summed over its cells.
struct Place {
    spot: Spot,
    terms: Terms,
    /// The chance of this place for an opponent without habits.
    plain: f64,
}

struct Tables {
    /// The terms of each cell.
    cells: [Terms; CELLS],
    /// Every placement by ship, in the order of `placements`.
    places: [Vec<Place>; 5],
    /// The broad terms of a whole layout without habits: their mean, and how
    /// they vary together (ship by ship).
    mean: Broad,
    spread: [Broad; BROAD.len()],
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let wave = |k: usize, x: usize| (PI * k as f64 * (x as f64 + 0.5) / SIZE as f64).cos();
        let mut cells = [[0.0; TERMS]; CELLS];
        for cell in Cell::all() {
            for (t, term) in cells[cell.index()].iter_mut().enumerate() {
                *term = wave((t + 1) / WAVES, cell.row()) * wave((t + 1) % WAVES, cell.col());
            }
        }
        let masks = FLEET.map(|kind| placements(SIZE, SIZE, kind.len()));
        // Ships of a uniform layout keep out of each other's way, so places
        // that leave the others more room are a little more likely. Taking
        // the other ships one by one is close enough.
        let room = |ship: usize, mask: u128| -> f64 {
            let others = (0..5).filter(|&other| other != ship);
            others.map(|o| masks[o].iter().filter(|m| **m & mask == 0).count() as f64 / masks[o].len() as f64).product()
        };
        let places: [Vec<Place>; 5] = FLEET.map(|kind| {
            let ship = kind.index();
            let all: f64 = masks[ship].iter().map(|&mask| room(ship, mask)).sum();
            masks[ship]
                .iter()
                .map(|&mask| {
                    let covered: Vec<Cell> = Cell::all().filter(|c| mask & c.bit() != 0).collect();
                    let level = covered[0].row() == covered[1].row();
                    let mut terms = [0.0; TERMS];
                    for cell in &covered {
                        add(&mut terms, &cells[cell.index()], 1.0);
                    }
                    let orientation = if level { Orientation::Horizontal } else { Orientation::Vertical };
                    Place { spot: (covered[0], orientation), terms, plain: room(ship, mask) / all }
                })
                .collect()
        });
        let mut mean = [0.0; BROAD.len()];
        let mut spread = [[0.0; BROAD.len()]; BROAD.len()];
        for places in &places {
            let mut ship = [0.0; BROAD.len()];
            places.iter().for_each(|place| add(&mut ship, &broad(&place.terms), place.plain));
            for place in places {
                let mut off = broad(&place.terms);
                add(&mut off, &ship, -1.0);
                for (row, o) in spread.iter_mut().zip(off) {
                    add(row, &off, place.plain * o);
                }
            }
            add(&mut mean, &ship, 1.0);
        }
        Tables { cells, places, mean, spread }
    })
}

/// The broad ones among the terms.
fn broad(terms: &Terms) -> Broad {
    BROAD.map(|t| terms[t])
}

fn add<const N: usize>(to: &mut [f64; N], terms: &[f64; N], times: f64) {
    for (to, term) in to.iter_mut().zip(terms) {
        *to += times * term;
    }
}

fn dot<const N: usize>(a: &[f64; N], b: &[f64; N]) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// For each ship in `FLEET` order, a weight for each placement, in the order
/// of `placements(SIZE, SIZE, ship.len())`: how much more often than an
/// opponent without habits this one puts the ship there. All weights are
/// above 0. `None` when the memory shows no habit, or is empty.
pub fn placement_weights(memory: &Memory) -> Option<[Vec<f64>; 5]> {
    placement_weights_with(memory, CHANGE)
}

/// The same, for an opponent who changes the taste after a game with chance
/// `change`. With 0 all remembered layouts count for the taste.
pub fn placement_weights_with(memory: &Memory, change: f64) -> Option<[Vec<f64>; 5]> {
    if memory.layouts() <= 0.0 {
        return None;
    }
    let (mut chances, mut habit) = taste_chances(&current(memory, change));
    if memory.full_layouts() > 0.0 {
        habit = habit.max(add_favourites(memory, &mut chances));
    }
    // A habit that is not a number counts as no habit.
    if !(habit >= HABIT) {
        return None;
    }
    for (chances, places) in chances.iter_mut().zip(&tables().places) {
        for (chance, place) in chances.iter_mut().zip(places) {
            *chance /= place.plain;
        }
    }
    Some(chances)
}

/// The chance of each placement for one map, and the summed
/// logarithms of what each ship was divided by to make its chances add up to 1.
fn map_chances(map: &Terms) -> ([Vec<f64>; 5], f64) {
    let mut logs = 0.0;
    let chances = tables().places.each_ref().map(|places| {
        let mut list: Vec<f64> = places.iter().map(|place| place.plain * dot(map, &place.terms).exp()).collect();
        let sum: f64 = list.iter().sum();
        list.iter_mut().for_each(|chance| *chance /= sum);
        logs += sum.ln();
        list
    });
    (chances, logs)
}

/// The chance of each placement for the taste that the memory shows, and the
/// belief that there is a taste at all.
///
/// It fits one map for each size of taste in `TASTES`. How well each explains
/// the memory, against no taste, says how much its chances count.
fn taste_chances(seen: &Seen) -> ([Vec<f64>; 5], f64) {
    let mut fits = vec![((1.0 - TASTE).ln(), map_chances(&[0.0; TERMS]).0)];
    let mut map = [0.0; TERMS];
    for size in TASTES {
        let evidence = fit(seen, size, &mut map);
        fits.push((evidence + (TASTE / TASTES.len() as f64).ln(), map_chances(&map).0));
    }
    let top = fits.iter().fold(f64::NEG_INFINITY, |top, f| top.max(f.0));
    let sum: f64 = fits.iter().map(|f| (f.0 - top).exp()).sum();
    let mut chances = tables().places.each_ref().map(|places| vec![0.0; places.len()]);
    for (log, fitted) in &fits {
        let share = (log - top).exp() / sum;
        for (to, from) in chances.iter_mut().flatten().zip(fitted.iter().flatten()) {
            *to += share * from;
        }
    }
    (chances, 1.0 - (fits[0].0 - top).exp() / sum)
}

/// How many of the remembered layouts count for the taste (a weighted count),
/// when the opponent changes it after a game with chance `change`.
pub fn trusted_games(memory: &Memory, change: f64) -> f64 {
    current(memory, change).games
}

/// The remembered layouts that speak for the taste of today.
///
/// For every number of last games it asks: did the taste change just before
/// them? The answer weighs how well two tastes, one before and one after,
/// explain the layouts, against one taste for all. As long as one taste is
/// the better story, all layouts count. Counting the old ones a little less
/// at every doubt would cost too much against steady opponents. Once a change
/// is the better story, a layout counts by the belief that it came after it.
///
/// Favourite places are not part of this: a favourite that was not used for
/// some games is still a favourite, and a new one is no change of habit.
fn current(memory: &Memory, change: f64) -> Seen {
    let mut all = Seen { games: memory.layouts(), cells: [0.0; CELLS] };
    let mut older = [0.0; BROAD.len()];
    for cell in Cell::all() {
        all.cells[cell.index()] = memory.ship_count(cell);
        add(&mut older, &broad(&tables().cells[cell.index()]), memory.ship_count(cell));
    }
    if change <= 0.0 || memory.recent().is_empty() {
        return all;
    }
    // Fading is for the taste itself. Whether it changed is judged on whole
    // games: each layout of the window counts 1.
    let layouts: Vec<Broad> = memory
        .recent()
        .iter()
        .map(|game| {
            let mut terms = [0.0; BROAD.len()];
            Cell::all().filter(|c| game.cells & c.bit() != 0).for_each(|c| add(&mut terms, &broad(&tables().cells[c.index()]), 1.0));
            terms
        })
        .collect();
    let mut before = all.games;
    for (game, terms) in memory.recent().iter().zip(&layouts) {
        add(&mut older, terms, 1.0 - game.weight);
        before += 1.0 - game.weight;
    }
    let one = taste_evidence(&older, before);
    // How much better a change is than no change, as a logarithm: just before
    // the last game, before the last two, and so on.
    let (mut newer, mut games) = ([0.0; BROAD.len()], 0.0);
    let mut stories = Vec::new();
    for terms in layouts.iter().rev() {
        add(&mut newer, terms, 1.0);
        add(&mut older, terms, -1.0);
        games += 1.0;
        before -= 1.0;
        // Without a game before it there is nothing to change from.
        if before < 1e-6 {
            break;
        }
        stories.push((change / (1.0 - change)).ln() + taste_evidence(&newer, games) + taste_evidence(&older, before) - one);
    }
    let top = stories.iter().fold(f64::NEG_INFINITY, |top, s| top.max(*s));
    let sum: f64 = stories.iter().map(|s| (s - top).exp()).sum();
    // No change is the better story, or there is no story of a change.
    if !(top + sum.ln() > 0.0) {
        return all;
    }
    let mut seen = Seen { games: 0.0, cells: [0.0; CELLS] };
    // The belief that the change came just before this game or an earlier one.
    let mut belief = 1.0;
    for (game, story) in memory.recent().iter().rev().zip(&stories) {
        seen.games += belief * game.weight;
        for cell in Cell::all().filter(|c| game.cells & c.bit() != 0) {
            seen.cells[cell.index()] += belief * game.weight;
        }
        belief = (belief - (story - top).exp() / sum).max(0.0);
    }
    seen
}

/// The logarithm of how much better a broad taste explains some layouts than
/// no taste does. `seen` is the sum of their broad terms. It takes the first
/// Newton step of `fit` as the answer, which needs no loop over the placements.
fn taste_evidence(seen: &Broad, games: f64) -> f64 {
    let tables = tables();
    let mut slope = *seen;
    add(&mut slope, &tables.mean, -games);
    let pull = broad(&pull(CHANGE_TASTE));
    let mut bend = tables.spread;
    for (t, row) in bend.iter_mut().enumerate() {
        row.iter_mut().for_each(|b| *b *= games);
        row[t] += pull[t];
    }
    factor(&mut bend);
    let step = solve(&bend, slope);
    let room: f64 = (0..BROAD.len()).map(|t| 0.5 * pull[t].ln() - bend[t][t].ln()).sum();
    0.5 * dot(&slope, &step) + room
}

/// How strongly the prior pulls each number of the map to 0, for a taste of
/// this size. Fine waves get a stronger pull than broad ones.
fn pull(size: f64) -> Terms {
    std::array::from_fn(|t| {
        let (rows, cols) = ((t + 1) / WAVES, (t + 1) % WAVES);
        (rows * rows + cols * cols) as f64 / 4.0 / (size * size)
    })
}

/// Moves `map` to the most likely map for the remembered ship cells, by
/// Newton's method. Each step moves to where the remembered layouts, the
/// expected ones, and the pull to 0 balance. Returns the logarithm of how
/// much better than no taste a taste of this size explains the memory
/// (Laplace's method).
fn fit(layouts: &Seen, size: f64, map: &mut Terms) -> f64 {
    let tables = tables();
    let games = layouts.games;
    let mut seen = [0.0; TERMS];
    for cell in Cell::all() {
        add(&mut seen, &tables.cells[cell.index()], layouts.cells[cell.index()]);
    }
    let pull = pull(size);
    let mut evidence = 0.0;
    for _ in 0..20 {
        let mut slope: Terms = std::array::from_fn(|t| seen[t] - pull[t] * map[t]);
        let mut bend = [[0.0; TERMS]; TERMS];
        for t in 0..TERMS {
            bend[t][t] = pull[t];
        }
        let (chances, logs) = map_chances(map);
        for (places, chances) in tables.places.iter().zip(&chances) {
            let mut mean = [0.0; TERMS];
            for (place, chance) in places.iter().zip(chances) {
                add(&mut mean, &place.terms, *chance);
            }
            add(&mut slope, &mean, -games);
            for (place, chance) in places.iter().zip(chances) {
                let mut off = place.terms;
                add(&mut off, &mean, -1.0);
                for t in 0..TERMS {
                    let times = games * chance * off[t];
                    for u in 0..=t {
                        bend[t][u] += times * off[u];
                    }
                }
            }
        }
        factor(&mut bend);
        evidence = dot(&seen, map) - games * logs;
        for t in 0..TERMS {
            evidence += 0.5 * pull[t].ln() - bend[t][t].ln() - 0.5 * pull[t] * map[t] * map[t];
        }
        let mut step = solve(&bend, slope);
        // Far from the answer a full step can overshoot.
        let longest = step.iter().fold(0.0f64, |m, s| m.max(s.abs()));
        if longest > 0.5 {
            step.iter_mut().for_each(|s| *s *= 0.5 / longest);
        }
        add(map, &step, 1.0);
        if longest < 0.01 {
            break;
        }
    }
    evidence
}

/// Cholesky's method: writes the symmetric positive `a` as `l` times its
/// mirror image, and leaves `l` in the lower half. Only that half is read.
fn factor<const N: usize>(a: &mut [[f64; N]; N]) {
    for i in 0..N {
        for j in 0..=i {
            let sum = a[i][j] - (0..j).map(|k| a[i][k] * a[j][k]).sum::<f64>();
            a[i][j] = if i == j { sum.sqrt() } else { sum / a[j][j] };
        }
    }
}

/// Solves `a x = b` for an `a` that went through `factor`.
fn solve<const N: usize>(l: &[[f64; N]; N], mut b: [f64; N]) -> [f64; N] {
    for i in 0..N {
        b[i] = (b[i] - (0..i).map(|k| l[i][k] * b[k]).sum::<f64>()) / l[i][i];
    }
    for i in (0..N).rev() {
        b[i] = (b[i] - (i + 1..N).map(|k| l[k][i] * b[k]).sum::<f64>()) / l[i][i];
    }
    b
}

/// Moves chance to the places used before, as far as the repeats seen so far
/// speak for an opponent with favourites. Returns the belief in one.
fn add_favourites(memory: &Memory, chances: &mut [Vec<f64>; 5]) -> f64 {
    let games = memory.full_layouts();
    let counts = FLEET.map(|kind| -> Vec<f64> {
        tables().places[kind.index()].iter().map(|place| memory.spot_count(kind, place.spot)).collect()
    });
    // How well each repeater explains the counts, against the taste alone.
    let evidence = ALPHAS.map(|alpha| {
        let mut log = REPEATER.ln();
        for (counts, chances) in counts.iter().zip(chances.iter()) {
            log += ln_gamma(alpha) - ln_gamma(alpha + games);
            for (&count, &chance) in counts.iter().zip(chances).filter(|(count, _)| **count > 0.0) {
                log += ln_gamma(alpha * chance + count) - ln_gamma(alpha * chance) - count * chance.ln();
            }
        }
        log
    });
    let taste_only = (1.0 - REPEATER * ALPHAS.len() as f64).ln();
    let top = evidence.iter().fold(taste_only, |top, e| top.max(*e));
    let sum = (taste_only - top).exp() + evidence.iter().map(|e| (e - top).exp()).sum::<f64>();
    // The next place is a new one with this chance, and each remembered
    // game adds `per_count` to its places.
    let mut new = (taste_only - top).exp() / sum;
    let mut per_count = 0.0;
    for (alpha, e) in ALPHAS.iter().zip(evidence) {
        let share = (e - top).exp() / sum;
        new += share * alpha / (alpha + games);
        per_count += share / (alpha + games);
    }
    for (counts, chances) in counts.iter().zip(chances.iter_mut()) {
        for (count, chance) in counts.iter().zip(chances) {
            *chance = new * *chance + per_count * count;
        }
    }
    1.0 - (taste_only - top).exp() / sum
}

/// The logarithm of the gamma function, for `x > 0`.
fn ln_gamma(mut x: f64) -> f64 {
    // Stirling's series is exact enough from 8 up.
    let mut shift = 0.0;
    while x < 8.0 {
        shift += x.ln();
        x += 1.0;
    }
    let y = 1.0 / (x * x);
    (x - 0.5) * x.ln() - x + 0.5 * (2.0 * PI).ln() + (1.0 / 12.0 - y * (1.0 / 360.0 - y / 1260.0)) / x - shift
}
