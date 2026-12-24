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

type Terms = [f64; TERMS];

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
        let places = FLEET.map(|kind| {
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
        Tables { cells, places }
    })
}

fn add(to: &mut Terms, terms: &Terms, times: f64) {
    for (to, term) in to.iter_mut().zip(terms) {
        *to += times * term;
    }
}

fn dot(a: &Terms, b: &Terms) -> f64 {
    a.iter().zip(b).map(|(a, b)| a * b).sum()
}

/// For each ship in `FLEET` order, a weight for each placement, in the order
/// of `placements(SIZE, SIZE, ship.len())`: how much more often than an
/// opponent without habits this one puts the ship there. All weights are
/// above 0. `None` when the memory shows no habit, or is empty.
pub fn placement_weights(memory: &Memory) -> Option<[Vec<f64>; 5]> {
    if memory.layouts() <= 0.0 {
        return None;
    }
    let (mut chances, mut habit) = taste_chances(memory);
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
fn taste_chances(memory: &Memory) -> ([Vec<f64>; 5], f64) {
    let mut fits = vec![((1.0 - TASTE).ln(), map_chances(&[0.0; TERMS]).0)];
    let mut map = [0.0; TERMS];
    for size in TASTES {
        let evidence = fit(memory, size, &mut map);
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

/// Moves `map` to the most likely map for the remembered ship cells, by
/// Newton's method. Each step moves to where the remembered layouts, the
/// expected ones, and the pull to 0 balance. Returns the logarithm of how
/// much better than no taste a taste of this size explains the memory
/// (Laplace's method).
fn fit(memory: &Memory, size: f64, map: &mut Terms) -> f64 {
    let tables = tables();
    let games = memory.layouts();
    let mut seen = [0.0; TERMS];
    for cell in Cell::all() {
        add(&mut seen, &tables.cells[cell.index()], memory.ship_count(cell));
    }
    // Fine waves get a stronger pull than broad ones.
    let pull: Terms = std::array::from_fn(|t| {
        let (rows, cols) = ((t + 1) / WAVES, (t + 1) % WAVES);
        (rows * rows + cols * cols) as f64 / 4.0 / (size * size)
    });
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
fn factor(a: &mut [Terms; TERMS]) {
    for i in 0..TERMS {
        for j in 0..=i {
            let sum = a[i][j] - (0..j).map(|k| a[i][k] * a[j][k]).sum::<f64>();
            a[i][j] = if i == j { sum.sqrt() } else { sum / a[j][j] };
        }
    }
}

/// Solves `a x = b` for an `a` that went through `factor`.
fn solve(l: &[Terms; TERMS], mut b: Terms) -> Terms {
    for i in 0..TERMS {
        b[i] = (b[i] - (0..i).map(|k| l[i][k] * b[k]).sum::<f64>()) / l[i][i];
    }
    for i in (0..TERMS).rev() {
        b[i] = (b[i] - (i + 1..TERMS).map(|k| l[k][i] * b[k]).sum::<f64>()) / l[i][i];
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
