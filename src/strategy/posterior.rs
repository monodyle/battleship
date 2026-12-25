use super::{Density, Knowledge, Shooter};
use crate::engine::layout::placements;
use crate::engine::{Cell, Outcome, ShipKind, CELLS, FLEET, SIZE};
use std::sync::OnceLock;

/// Up to this many steps a position is counted in full. One step is a few
/// nanoseconds.
const EXACT_STEPS: f64 = 400_000.0;

/// How many layouts are drawn when a full count takes too many steps.
const SAMPLES: usize = 2_000;

/// When the shares come from sampling, shares this close count as equal, so
/// that the rule for ties decides and not the noise. Without it the noise
/// picks among the four equal cells in the middle of the empty board.
const SAMPLING_TIE: f64 = 0.005;

/// Shoots the open cell that holds a ship in the largest share of the full
/// layouts that agree with every answer.
///
/// A full layout places all five ships: no two overlap, none lies on a miss,
/// every hit is covered, a sunk ship lies on hits with its sinking cell as
/// the last one hit, and a ship afloat has at least one cell that is not hit.
///
/// It first settles which ships cover the hits, in every possible way. Each
/// way is a [`Cover`]. The ships that are left over lie anywhere on open
/// cells. When the count over all covers is cheap, it is done in full and the
/// shares are exact. Otherwise it draws layouts, each with the same chance.
/// Every drawn layout then stands for more than itself: for each ship, all
/// the places it could take while the other four stay put share its count.
/// That is far less noisy than counting the drawn layouts alone.
///
/// The draws are seeded from the position, so the same position always gives
/// the same shot. If no layout fits the answers, `density` picks the shot.
pub struct Posterior {
    weights: Option<Weights>,
    fallback: Density,
    exact_steps: f64,
    samples: usize,
}

/// A weight for each placement of each ship. A layout counts with the product
/// of the weights of its five placements.
type Weights = [Vec<f64>; 5];

/// The layouts that fit a position, summed up.
struct Shares {
    /// For each cell, the weight of the layouts that have a ship there.
    cells: [f64; CELLS],
    /// The weight of all layouts, in the same unit.
    total: f64,
    /// True for a full count, false for an estimate from draws.
    exact: bool,
}

/// True when at least one layout of the five ships agrees with every answer.
/// When it is false, one of the answers must be wrong.
pub fn some_layout_fits(knowledge: &Knowledge) -> bool {
    fn place(position: &Position, open_hits: u128, left: Ships, options: &Options) -> bool {
        match next_step(position, open_hits, left, options) {
            Step::Dead => false,
            Step::Covered if left.is_empty() => true,
            Step::Covered => {
                // Most cramped ship first.
                let ship = left.iter().min_by_key(|&s| options[s].len()).expect("a ship is left");
                options[ship].iter().any(|p| {
                    let (_, options) = put(position.tables, open_hits, options, ship, p);
                    place(position, 0, left.without(ship), &options)
                })
            }
            Step::Cover(cell) => left.iter().any(|ship| {
                options[ship].and(&position.tables.through[ship][cell]).iter().any(|p| {
                    let (open_hits, options) = put(position.tables, open_hits, options, ship, p);
                    place(position, open_hits, left.without(ship), &options)
                })
            }),
        }
    }
    let position = Position::new(knowledge);
    place(&position, position.hits, Ships::ALL, &position.options)
}

impl Posterior {
    pub fn new() -> Posterior {
        Posterior {
            weights: None,
            fallback: Density::new(),
            exact_steps: EXACT_STEPS,
            samples: SAMPLES,
        }
    }

    /// Every layout counts with the product of the weights of its five
    /// placements. `weights` has one list per ship in `FLEET` order, and each
    /// list has the order of `placements(SIZE, SIZE, ship.len())`. A weight
    /// must be finite and not negative. All weights 1 is the same as `new`.
    /// If every fitting layout has weight 0, `density` picks the shot.
    pub fn with_weights(weights: [Vec<f64>; 5]) -> Posterior {
        for (list, masks) in weights.iter().zip(&tables().masks) {
            assert_eq!(list.len(), masks.len(), "one weight per placement");
            assert!(list.iter().all(|w| w.is_finite() && *w >= 0.0), "a weight is negative or not finite");
        }
        Posterior { weights: Some(weights), ..Posterior::new() }
    }

    /// For each cell, the share of the fitting layouts that have a ship
    /// there. `None` when no layout fits the answers.
    pub fn chances(&self, knowledge: &Knowledge) -> Option<[f64; CELLS]> {
        let shares = self.shares(knowledge)?;
        let hits = knowledge.hit_mask();
        // Draws leave out the sunk ships, so do not read the hit cells there.
        Some(std::array::from_fn(|c| if hits >> c & 1 == 1 { 1.0 } else { shares.cells[c] / shares.total }))
    }

    fn shares(&self, knowledge: &Knowledge) -> Option<Shares> {
        let mut position = Position::new(knowledge);
        if let Some(weights) = &self.weights {
            position.drop_weightless(weights);
        }
        let mut count = Count {
            tables: position.tables,
            weights: self.weights.as_ref(),
            sums: [[0.0; Bits::SIZE]; 5],
            total: 0.0,
        };
        let mut covers = Vec::new();
        let nothing_placed = Cover { weight: 1.0, ..Cover::default() };
        count.find_covers(&position, position.hits, Ships::ALL, &position.options, nothing_placed, &mut covers);
        let exact = covers.iter().map(|c| c.steps).sum::<f64>() <= self.exact_steps
            || !(count.draw(&position, &covers, self.samples)
                // Weights packed into a small area make most draws overlap,
                // although a full count is still long.
                || self.weights.is_some() && count.draw_in_order(&position, &covers, self.samples));
        if exact {
            for cover in &covers {
                let total = count.free_ships(cover.left, &cover.options(&position), cover.weight);
                count.add_cover(cover, total);
            }
        }
        if count.total <= 0.0 {
            return None;
        }
        let mut cells = [0.0; CELLS];
        for (sums, masks) in count.sums.iter().zip(&position.tables.masks) {
            for (&sum, &mask) in sums.iter().zip(masks) {
                if sum > 0.0 {
                    for_each_bit(mask, |cell| cells[cell] += sum);
                }
            }
        }
        Some(Shares { cells, total: count.total, exact })
    }
}

impl Shooter for Posterior {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        let Some(shares) = self.shares(knowledge) else {
            return self.fallback.next_shot(knowledge);
        };
        let best = knowledge.open_cells().map(|c| shares.cells[c.index()]).fold(0.0, f64::max);
        // A full count adds whole numbers, so equal shares are exactly equal.
        // Weights are not whole, and there the last digits may differ.
        let slack = match (shares.exact, &self.weights) {
            (true, None) => 0.0,
            (true, Some(_)) => 1e-9,
            (false, _) => SAMPLING_TIE,
        };
        let limit = best - slack * shares.total;
        // Ties go to the cells where row + column is odd, then to the first
        // cell: the rule of `density`.
        let mut tied = knowledge.open_cells().filter(|c| shares.cells[c.index()] >= limit);
        let first = tied.next().expect("a cell is open while a ship is afloat");
        let odd = |c: &Cell| (c.row() + c.col()) % 2 == 1;
        if odd(&first) { first } else { tied.find(odd).unwrap_or(first) }
    }
}

/// A set of placements of one ship, by their index in the list of the ship.
#[derive(Copy, Clone, Default)]
struct Bits([u64; 3]);

impl Bits {
    /// The most placements a ship can have here. The destroyer has 180.
    const SIZE: usize = 192;

    fn insert(&mut self, i: usize) {
        self.0[i / 64] |= 1 << (i % 64);
    }

    #[inline(always)]
    fn and(&self, other: &Bits) -> Bits {
        Bits([self.0[0] & other.0[0], self.0[1] & other.0[1], self.0[2] & other.0[2]])
    }

    #[inline(always)]
    fn len(&self) -> u32 {
        self.0[0].count_ones() + self.0[1].count_ones() + self.0[2].count_ones()
    }

    fn is_empty(&self) -> bool {
        self.0 == [0; 3]
    }

    #[inline(always)]
    fn for_each(&self, mut f: impl FnMut(usize)) {
        for (i, mut word) in self.0.into_iter().enumerate() {
            while word != 0 {
                f(i * 64 + word.trailing_zeros() as usize);
                word &= word - 1;
            }
        }
    }

    fn filter(&self, keep: impl Fn(usize) -> bool) -> Bits {
        let mut kept = Bits::default();
        self.for_each(|p| {
            if keep(p) {
                kept.insert(p);
            }
        });
        kept
    }

    fn iter(self) -> impl Iterator<Item = usize> {
        self.0.into_iter().enumerate().flat_map(|(i, mut word)| {
            std::iter::from_fn(move || {
                let bit = (word != 0).then(|| i * 64 + word.trailing_zeros() as usize);
                word &= word.wrapping_sub(1);
                bit
            })
        })
    }
}

/// For each ship, the placements it can still take.
type Options = [Bits; 5];

/// A set of ships, by their index in `FLEET`.
#[derive(Copy, Clone, Default, PartialEq)]
struct Ships(u8);

impl Ships {
    const ALL: Ships = Ships(0b11111);

    fn without(self, ship: usize) -> Ships {
        Ships(self.0 & !(1 << ship))
    }

    fn contains(self, ship: usize) -> bool {
        self.0 >> ship & 1 == 1
    }

    fn is_empty(self) -> bool {
        self.0 == 0
    }

    fn iter(self) -> impl Iterator<Item = usize> {
        (0..5).filter(move |&s| self.contains(s))
    }
}

/// Facts about the empty board, the same for every position.
struct Tables {
    /// Every placement, by ship.
    masks: [Vec<u128>; 5],
    /// `apart[s][p][t]`: the placements of ship `t` that do not overlap
    /// placement `p` of ship `s`.
    apart: [Vec<Options>; 5],
    /// `through[s][c]`: the placements of ship `s` that cover cell `c`.
    through: [Vec<Bits>; 5],
}

fn tables() -> &'static Tables {
    static TABLES: OnceLock<Tables> = OnceLock::new();
    TABLES.get_or_init(|| {
        let masks = FLEET.map(|kind| placements(SIZE, SIZE, kind.len()));
        let select = |ship: usize, keep: &dyn Fn(u128) -> bool| {
            let mut bits = Bits::default();
            for (i, &mask) in masks[ship].iter().enumerate() {
                if keep(mask) {
                    bits.insert(i);
                }
            }
            bits
        };
        let ships = [0, 1, 2, 3, 4];
        let apart = ships.map(|s| masks[s].iter().map(|&m| ships.map(|t| select(t, &|o| o & m == 0))).collect());
        let through = ships.map(|s| (0..CELLS).map(|c| select(s, &|o| o >> c & 1 == 1)).collect());
        Tables { masks, apart, through }
    })
}

/// What the answers say about each ship on its own.
struct Position {
    tables: &'static Tables,
    hits: u128,
    options: Options,
    afloat: Ships,
    /// Starts the draws. Equal positions have equal seeds.
    seed: u64,
}

impl Position {
    fn new(knowledge: &Knowledge) -> Position {
        let tables = tables();
        let (hits, misses) = (knowledge.hit_mask(), knowledge.miss_mask());
        let sinking_cells = FLEET
            .iter()
            .filter_map(|&kind| knowledge.sunk_at(kind))
            .fold(0, |mask, cell| mask | cell.bit());
        let mut options = Options::default();
        let mut fill = |kind: ShipKind, keep: &dyn Fn(u128) -> bool| {
            for (i, &mask) in tables.masks[kind.index()].iter().enumerate() {
                if keep(mask) {
                    options[kind.index()].insert(i);
                }
            }
        };
        let mut afloat = Ships::default();
        for kind in knowledge.afloat() {
            afloat.0 |= 1 << kind.index();
            fill(kind, &|mask| mask & (misses | sinking_cells) == 0 && mask & !hits != 0);
        }
        // The shot that sinks a ship is the last one on it.
        let mut hits_before = 0u128;
        for &(cell, outcome) in knowledge.history() {
            if let Outcome::Sunk(kind) = outcome {
                let allowed = (hits_before & !sinking_cells) | cell.bit();
                fill(kind, &|mask| mask & cell.bit() != 0 && mask & !allowed == 0);
            }
            if outcome.is_hit() {
                hits_before |= cell.bit();
            }
        }
        // The options say all that matters about the answers, with the hits.
        let words = options.iter().flat_map(|bits| bits.0).chain([hits as u64, (hits >> 64) as u64]);
        let seed = words.fold(0, |seed, word| Draws(seed ^ word).next());
        Position { tables, hits, options, afloat, seed }
    }

    /// Takes out the placements of weight 0. No layout with one of them counts.
    fn drop_weightless(&mut self, weights: &Weights) {
        for (bits, weights) in self.options.iter_mut().zip(weights) {
            *bits = bits.filter(|p| weights[p] > 0.0);
        }
    }
}

/// What to do next while ships are put on the open hits.
enum Step {
    /// Nothing fits.
    Dead,
    /// Every hit is covered.
    Covered,
    /// Try every ship on this hit.
    Cover(usize),
}

/// Finds the open hit with the fewest ways to cover it.
fn next_step(position: &Position, open_hits: u128, left: Ships, options: &Options) -> Step {
    if left.iter().any(|s| options[s].is_empty()) {
        return Step::Dead;
    }
    if open_hits == 0 {
        return Step::Covered;
    }
    let (mut fewest, mut cell) = (u32::MAX, 0);
    for_each_bit(open_hits, |c| {
        let ways = left.iter().map(|s| options[s].and(&position.tables.through[s][c]).len()).sum();
        if ways < fewest {
            (fewest, cell) = (ways, c);
        }
    });
    if fewest == 0 { Step::Dead } else { Step::Cover(cell) }
}

/// Puts a ship down: the hits that stay open, and what the others can still do.
fn put(tables: &Tables, open_hits: u128, options: &Options, ship: usize, p: usize) -> (u128, Options) {
    let apart = &tables.apart[ship][p];
    let mut rest = *options;
    for (bits, apart) in rest.iter_mut().zip(apart) {
        *bits = bits.and(apart);
    }
    (open_hits & !tables.masks[ship][p], rest)
}

/// One way to cover every hit with some of the ships.
#[derive(Copy, Clone, Default)]
struct Cover {
    /// The placement of each ship that is not in `left`.
    at: [u8; 5],
    /// The ships that cover no hit.
    left: Ships,
    /// The product of the weights of the placements in `at`.
    weight: f64,
    /// About how long the full count of the ships in `left` takes.
    steps: f64,
}

impl Cover {
    /// The options of the ships that are left.
    fn options(&self, position: &Position) -> Options {
        let mut options = position.options;
        for ship in (0..5).filter(|&s| !self.left.contains(s)) {
            options = put(position.tables, 0, &options, ship, self.at[ship] as usize).1;
        }
        options
    }
}

/// A full layout: one mask per ship, in `FLEET` order.
pub(super) type Layout = [u128; 5];

/// Up to this many combinations are gone through one by one.
const LIST_STEPS: f64 = 50_000.0;

/// Layouts that agree with every answer: all of them, and true, when there
/// are at most `most`. Otherwise `most` random ones, each with the same
/// chance, seeded from the position, and false. The list is empty when no
/// layout fits, or when random tries found almost none. Another `salt` draws
/// other layouts.
pub(super) fn fitting_layouts(knowledge: &Knowledge, most: usize, salt: u64) -> (Vec<Layout>, bool) {
    fn covers(position: &Position, open_hits: u128, left: Ships, options: &Options, at: [u8; 5], out: &mut Vec<Cover>) {
        match next_step(position, open_hits, left, options) {
            Step::Dead => {}
            Step::Covered => out.push(Cover { at, left, ..Cover::default() }),
            Step::Cover(cell) => {
                for ship in left.iter() {
                    options[ship].and(&position.tables.through[ship][cell]).for_each(|p| {
                        let (open_hits, options) = put(position.tables, open_hits, options, ship, p);
                        let mut at = at;
                        at[ship] = p as u8;
                        covers(position, open_hits, left.without(ship), &options, at, out);
                    });
                }
            }
        }
    }
    fn list(tables: &Tables, left: Ships, options: &Options, at: [u8; 5], out: &mut Vec<[u8; 5]>) {
        let Some(ship) = left.iter().next() else {
            out.push(at);
            return;
        };
        options[ship].for_each(|p| {
            let mut at = at;
            at[ship] = p as u8;
            list(tables, left.without(ship), &put(tables, 0, options, ship, p).1, at, out);
        });
    }
    let position = Position::new(knowledge);
    let tables = position.tables;
    let mut found = Vec::new();
    covers(&position, position.hits, Ships::ALL, &position.options, [0; 5], &mut found);
    // The ships that a cover leaves over touch no hit.
    let places: [Vec<u8>; 5] = std::array::from_fn(|ship| {
        let clear = |&p: &usize| tables.masks[ship][p] & position.hits == 0;
        position.options[ship].iter().filter(clear).map(|p| p as u8).collect()
    });
    let mut mass = 0.0;
    let sums: Vec<f64> = found
        .iter()
        .map(|c| {
            mass += c.left.iter().map(|s| places[s].len() as f64).product::<f64>();
            mass
        })
        .collect();
    let mut draws = Draws(Draws(position.seed ^ salt).next());
    let mut layouts: Vec<[u8; 5]> = Vec::new();
    let mut all = false;
    if mass <= LIST_STEPS {
        for cover in &found {
            list(tables, cover.left, &cover.options(&position), cover.at, &mut layouts);
        }
        all = layouts.len() <= most;
        // Random ones to the front.
        for i in 0..if all { 0 } else { most } {
            let j = i + (draws.unit() * (layouts.len() - i) as f64) as usize;
            layouts.swap(i, j);
        }
        layouts.truncate(most);
    } else {
        // As in `Count::draw`: a cover by its size, a place for each ship
        // that is left, and kept if no two ships overlap.
        'draw: for _ in 0..most * 50 {
            if layouts.len() == most {
                break;
            }
            let u = draws.unit() * mass;
            let cover = &found[sums.partition_point(|&s| s <= u).min(found.len() - 1)];
            let mut at = cover.at;
            let mut used = 0u128;
            for ship in 0..5 {
                if cover.left.contains(ship) {
                    at[ship] = places[ship][(draws.unit() * places[ship].len() as f64) as usize];
                }
                let mask = tables.masks[ship][at[ship] as usize];
                if used & mask != 0 {
                    continue 'draw;
                }
                used |= mask;
            }
            layouts.push(at);
        }
        if layouts.len() < most / 10 {
            layouts.clear();
        }
    }
    let masks = |at: [u8; 5]| std::array::from_fn(|ship| tables.masks[ship][at[ship] as usize]);
    (layouts.into_iter().map(masks).collect(), all)
}

/// Sums up layouts.
struct Count<'a> {
    tables: &'static Tables,
    weights: Option<&'a Weights>,
    /// The weight of the layouts that hold each placement, by ship.
    sums: [[f64; Bits::SIZE]; 5],
    total: f64,
}

impl Count<'_> {
    fn weight(&self, ship: usize, p: usize) -> f64 {
        self.weights.map_or(1.0, |w| w[ship][p])
    }

    /// The summed weight of these placements.
    #[inline(always)]
    fn mass(&self, ship: usize, bits: &Bits) -> f64 {
        match self.weights {
            None => f64::from(bits.len()),
            Some(weights) => {
                let mut mass = 0.0;
                bits.for_each(|p| mass += weights[ship][p]);
                mass
            }
        }
    }

    /// Finds every way to cover the hits. Those that leave at most one ship
    /// over are counted at once, the others go to `covers`.
    fn find_covers(
        &mut self,
        position: &Position,
        open_hits: u128,
        left: Ships,
        options: &Options,
        cover: Cover,
        covers: &mut Vec<Cover>,
    ) {
        let cell = match next_step(position, open_hits, left, options) {
            Step::Dead => return,
            Step::Cover(cell) => cell,
            Step::Covered => {
                let mut sizes = [0.0; 5];
                let mut n = 0;
                for ship in left.iter() {
                    sizes[n] = f64::from(options[ship].len());
                    n += 1;
                }
                let sizes = &mut sizes[..n];
                sizes.sort_by(f64::total_cmp);
                let steps = match sizes {
                    [outer @ .., a, b] => outer.iter().product::<f64>() * (*a + *b),
                    _ => 0.0,
                };
                // Adding up weights one by one is slower than counting bits.
                let steps = if self.weights.is_some() { steps * 10.0 } else { steps };
                let cover = Cover { left, steps, ..cover };
                if n <= 1 {
                    let total = self.free_ships(left, options, cover.weight);
                    self.add_cover(&cover, total);
                } else {
                    covers.push(cover);
                }
                return;
            }
        };
        for ship in left.iter() {
            let ways = options[ship].and(&position.tables.through[ship][cell]);
            ways.for_each(|p| {
                let (open_hits, options) = put(position.tables, open_hits, options, ship, p);
                let mut cover = cover;
                cover.at[ship] = p as u8;
                cover.weight *= self.weight(ship, p);
                self.find_covers(position, open_hits, left.without(ship), &options, cover, covers);
            });
        }
    }

    /// Adds the layouts of a cover: `total` is their weight.
    fn add_cover(&mut self, cover: &Cover, total: f64) {
        self.total += total;
        for ship in (0..5).filter(|&s| !cover.left.contains(s)) {
            self.sums[ship][cover.at[ship] as usize] += total;
        }
    }

    /// Counts every way to place the ships in `left`, and adds each to the
    /// sums of its placements. Returns the weight of all ways, times `scale`.
    fn free_ships(&mut self, left: Ships, options: &Options, scale: f64) -> f64 {
        let mut ships = [0; 5];
        let mut n = 0;
        for ship in left.iter() {
            ships[n] = ship;
            n += 1;
        }
        let ships = &mut ships[..n];
        ships.sort_by_key(|&s| options[s].len());
        self.free_ships_in_order(ships, options, scale)
    }

    fn free_ships_in_order(&mut self, ships: &[usize], options: &Options, scale: f64) -> f64 {
        let tables = self.tables;
        match *ships {
            [] => scale,
            [a] => {
                options[a].for_each(|p| self.sums[a][p] += scale * self.weight(a, p));
                scale * self.mass(a, &options[a])
            }
            [a, b] => {
                let mut total = 0.0;
                options[a].for_each(|p| {
                    let ways = self.weight(a, p) * self.mass(b, &options[b].and(&tables.apart[a][p][b]));
                    self.sums[a][p] += scale * ways;
                    total += ways;
                });
                options[b].for_each(|p| {
                    let ways = self.weight(b, p) * self.mass(a, &options[a].and(&tables.apart[b][p][a]));
                    self.sums[b][p] += scale * ways;
                });
                scale * total
            }
            [first, ref rest @ ..] => {
                let mut total = 0.0;
                options[first].for_each(|p| {
                    let apart = &tables.apart[first][p];
                    let mut inner = Options::default();
                    for &ship in rest {
                        inner[ship] = options[ship].and(&apart[ship]);
                    }
                    let ways = self.free_ships_in_order(rest, &inner, scale * self.weight(first, p));
                    self.sums[first][p] += ways;
                    total += ways;
                });
                total
            }
        }
    }

    /// Estimates the layouts of these covers from `samples` drawn layouts.
    /// Returns false, and adds nothing, when almost no draw is a layout. Then
    /// few layouts exist, and a full count is quick.
    fn draw(&mut self, position: &Position, covers: &[Cover], samples: usize) -> bool {
        let tables = self.tables;
        // A draw picks a cover, then a place for each ship that is left,
        // without a look at the others. It is kept if no two ships overlap.
        // The chance of a cover is its weight times the summed weights of the
        // places of its free ships, so all kept layouts have the right chance.
        let mut places: [Vec<(usize, f64)>; 5] = Default::default();
        for (ship, places) in places.iter_mut().enumerate() {
            let mut sum = 0.0;
            position.options[ship].for_each(|p| {
                if tables.masks[ship][p] & position.hits == 0 {
                    sum += self.weight(ship, p);
                    places.push((p, sum));
                }
            });
        }
        let sum_of = |list: &[(usize, f64)]| list.last().map_or(0.0, |l| l.1);
        let mut mass = 0.0;
        let cover_sums: Vec<f64> = covers
            .iter()
            .map(|c| {
                mass += c.left.iter().map(|s| sum_of(&places[s])).product::<f64>() * c.weight;
                mass
            })
            .collect();
        if mass <= 0.0 {
            return false;
        }

        let mut draws = Draws(position.seed);
        let mut sums = [[0.0; Bits::SIZE]; 5];
        let (mut tries, mut kept) = (0usize, 0usize);
        'draw: while kept < samples {
            if tries >= samples * 50 {
                return false;
            }
            tries += 1;
            let at = draws.unit() * mass;
            let cover = &covers[cover_sums.partition_point(|&s| s <= at).min(covers.len() - 1)];
            let mut at = cover.at;
            let mut used = 0u128;
            for ship in 0..5 {
                if cover.left.contains(ship) {
                    let list = &places[ship];
                    let u = draws.unit();
                    let i = match self.weights {
                        None => (u * list.len() as f64) as usize,
                        Some(_) => list.partition_point(|l| l.1 <= u * sum_of(list)),
                    };
                    at[ship] = list[i.min(list.len() - 1)].0 as u8;
                }
                let mask = tables.masks[ship][at[ship] as usize];
                if used & mask != 0 {
                    continue 'draw;
                }
                used |= mask;
            }
            kept += 1;
            self.spread(position, &at, 1.0, &mut sums);
        }
        // Scale the draws to the weight of the layouts they stand for, so
        // that they add up with the covers that were counted in full.
        let per_draw = mass / tries as f64;
        self.total += per_draw * kept as f64;
        for (all, drawn) in self.sums.iter_mut().zip(&sums) {
            for (all, drawn) in all.iter_mut().zip(drawn) {
                *all += per_draw * drawn;
            }
        }
        true
    }

    /// Spreads a drawn layout that counts `scale` over the places each ship
    /// could take while the others stay. The ship must still cover the same
    /// hits. Sunk ships lie on hits only, so they do not matter to an open cell.
    fn spread(&self, position: &Position, at: &[u8; 5], scale: f64, sums: &mut [[f64; Bits::SIZE]; 5]) {
        let tables = self.tables;
        for ship in position.afloat.iter() {
            let mut bits = position.options[ship];
            for other in (0..5).filter(|&o| o != ship) {
                bits = bits.and(&tables.apart[other][at[other] as usize][ship]);
            }
            for_each_bit(tables.masks[ship][at[ship] as usize] & position.hits, |c| {
                bits = bits.and(&tables.through[ship][c]);
            });
            let share = scale / self.mass(ship, &bits);
            match self.weights {
                None => bits.for_each(|p| sums[ship][p] += share),
                Some(w) => bits.for_each(|p| sums[ship][p] += share * w[ship][p]),
            }
        }
    }

    /// Like `draw`, for positions where nearly every draw of `draw` overlaps.
    /// Each ship is drawn from the places that the ships before it leave
    /// open. That favours some layouts, so each draw counts with a factor
    /// that corrects it. It takes `samples` tries, whatever the weights are.
    /// Returns false, and adds nothing, when no try gives a layout.
    fn draw_in_order(&mut self, position: &Position, covers: &[Cover], samples: usize) -> bool {
        let tables = self.tables;
        // The ships left over by a cover touch no hit.
        let mut clear = position.options;
        for (ship, bits) in clear.iter_mut().enumerate() {
            *bits = bits.filter(|p| tables.masks[ship][p] & position.hits == 0);
        }
        let full: [f64; 5] = std::array::from_fn(|ship| self.mass(ship, &clear[ship]));
        let mut mass = 0.0;
        let cover_sums: Vec<f64> = covers
            .iter()
            .map(|c| {
                mass += c.left.iter().map(|s| full[s]).product::<f64>() * c.weight;
                mass
            })
            .collect();
        if mass <= 0.0 {
            return false;
        }
        let mut draws = Draws(position.seed);
        let mut sums = [[0.0; Bits::SIZE]; 5];
        let mut total = 0.0;
        'draw: for _ in 0..samples {
            let u = draws.unit() * mass;
            let cover = &covers[cover_sums.partition_point(|&s| s <= u).min(covers.len() - 1)];
            let mut at = cover.at;
            let mut options = clear;
            for ship in (0..5).filter(|&s| !cover.left.contains(s)) {
                options = put(tables, 0, &options, ship, at[ship] as usize).1;
            }
            let mut factor = 1.0;
            for ship in cover.left.iter() {
                let left = self.mass(ship, &options[ship]);
                let mut u = draws.unit() * left;
                let mut pick = None;
                for p in options[ship].iter() {
                    pick = Some(p);
                    u -= self.weight(ship, p);
                    if u < 0.0 {
                        break;
                    }
                }
                let Some(p) = pick else { continue 'draw };
                factor *= left / full[ship];
                at[ship] = p as u8;
                options = put(tables, 0, &options, ship, p).1;
            }
            total += factor;
            self.spread(position, &at, factor, &mut sums);
        }
        if total <= 0.0 {
            return false;
        }
        let per_draw = mass / samples as f64;
        self.total += per_draw * total;
        for (all, drawn) in self.sums.iter_mut().zip(&sums) {
            for (all, drawn) in all.iter_mut().zip(drawn) {
                *all += per_draw * drawn;
            }
        }
        true
    }
}

/// A small random number generator (SplitMix64).
struct Draws(u64);

impl Draws {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// A number from 0 up to, not including, 1.
    fn unit(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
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

    fn knowledge(history: &[(&str, Outcome)]) -> Knowledge {
        let history: Vec<_> = history.iter().map(|&(at, o)| (Cell::parse(at).unwrap(), o)).collect();
        Knowledge::from_history(&history).unwrap()
    }

    #[test]
    fn draws_agree_with_the_full_count() {
        use Outcome::{Hit, Miss, Sunk};
        let sunk = [("E5", Hit), ("F5", Hit), ("G5", Sunk(ShipKind::Cruiser)), ("C2", Miss), ("H8", Miss)];
        let mut two_open = sunk.to_vec();
        two_open.extend([("B7", Hit), ("I3", Hit)]);
        let uneven = |list: &Vec<u128>| (0..list.len()).map(|i| (i % 7) as f64).collect();
        for history in [&two_open[..], &two_open[3..]] {
            for weights in [None, Some(tables().masks.each_ref().map(uneven))] {
                let position = knowledge(history);
                let full = Posterior { weights: weights.clone(), exact_steps: f64::INFINITY, ..Posterior::new() };
                let drawn = Posterior { weights, exact_steps: -1.0, samples: 20_000, ..Posterior::new() };
                let (a, b) = (full.chances(&position).unwrap(), drawn.chances(&position).unwrap());
                for (a, b) in a.iter().zip(&b) {
                    assert!((a - b).abs() < 0.015, "{a} against {b}");
                }
            }
        }
    }

    fn shares(layouts: &[Layout]) -> [f64; CELLS] {
        let mut cells = [0.0; CELLS];
        for layout in layouts {
            let all = layout.iter().fold(0, |a, m| a | m);
            (0..CELLS).filter(|&c| all >> c & 1 == 1).for_each(|c| cells[c] += 1.0 / layouts.len() as f64);
        }
        cells
    }

    #[test]
    fn the_list_of_fitting_layouts_is_whole_late_and_even_when_drawn() {
        use Outcome::{Hit, Miss, Sunk};
        // Many layouts fit: the drawn ones have the shares of the full count.
        let early = knowledge(&[
            ("E5", Hit), ("F5", Hit), ("G5", Sunk(ShipKind::Cruiser)), ("C2", Miss), ("H8", Miss), ("B7", Hit),
            ("I3", Hit),
        ]);
        let full = Posterior { exact_steps: f64::INFINITY, ..Posterior::new() };
        let expected = full.chances(&early).unwrap();
        let (drawn, whole) = fitting_layouts(&early, 20_000, 3);
        assert!(!whole);
        assert_eq!(drawn.len(), 20_000);
        for (a, b) in expected.iter().zip(&shares(&drawn)) {
            assert!((a - b).abs() < 0.015, "{a} against {b}");
        }
        // Few layouts fit: the list is whole, each layout fits, none comes
        // twice, and the shares are those of the full count.
        let mut history = vec![
            ("A1", Hit), ("B1", Hit), ("C1", Hit), ("D1", Hit), ("E1", Sunk(ShipKind::Carrier)),
            ("A3", Hit), ("B3", Hit), ("C3", Hit), ("D3", Sunk(ShipKind::Battleship)),
            ("A5", Hit), ("B5", Hit), ("C5", Sunk(ShipKind::Cruiser)),
        ];
        // Misses on the whole right half and on row 2.
        let misses: Vec<String> = (1..=10)
            .flat_map(|row| "FGHIJ".chars().map(move |col| format!("{col}{row}")))
            .chain("ABCDE".chars().map(|col| format!("{col}2")))
            .collect();
        history.extend(misses.iter().map(|at| (at.as_str(), Miss)));
        for extra in [&[][..], &[("A7", Hit)], &[("A7", Hit), ("B9", Hit), ("D8", Miss)]] {
            let late = knowledge(&[&history[..], extra].concat());
            let (list, whole) = fitting_layouts(&late, 2_048, 1);
            assert!(whole && !list.is_empty(), "{} layouts", list.len());
            let mut sorted = list.clone();
            sorted.sort();
            sorted.dedup();
            assert_eq!(sorted.len(), list.len(), "a layout comes twice");
            let expected = full.chances(&late).unwrap();
            let found = shares(&list);
            for cell in late.open_cells() {
                let (a, b) = (expected[cell.index()], found[cell.index()]);
                assert!((a - b).abs() < 1e-9, "{cell:?}: {a} against {b}");
            }
        }
    }

    /// Weights that sit almost only in the 5 x 5 corner at A1.
    fn packed(rest: f64) -> Weights {
        let corner = (0..5).fold(0u128, |mask, row| mask | 0b11111 << (row * SIZE));
        tables().masks.each_ref().map(|masks| masks.iter().map(|m| if m & !corner == 0 { 1.0 } else { rest }).collect())
    }

    #[test]
    fn drawing_in_order_agrees_with_the_full_count() {
        use Outcome::{Hit, Miss, Sunk};
        // With two ships sunk, three ships share the corner.
        let history = [
            ("I9", Hit), ("J9", Sunk(ShipKind::Destroyer)), ("H7", Hit), ("I7", Hit), ("J7", Sunk(ShipKind::Cruiser)),
            ("C2", Miss),
        ];
        for history in [&history[..], &[&history[..], &[("B4", Hit)]].concat()] {
            let position = knowledge(history);
            let mut weights = packed(1e-3);
            // The two sunk ships lie outside the corner.
            for list in &mut weights[2..] {
                list.iter_mut().for_each(|w| *w = w.max(0.5));
            }
            let full = Posterior { weights: Some(weights.clone()), exact_steps: f64::INFINITY, ..Posterior::new() };
            let expected = full.chances(&position).unwrap();

            let place = Position::new(&position);
            let mut count = Count { tables: place.tables, weights: Some(&weights), sums: [[0.0; Bits::SIZE]; 5], total: 0.0 };
            let mut covers = Vec::new();
            let start = Cover { weight: 1.0, ..Cover::default() };
            count.find_covers(&place, place.hits, Ships::ALL, &place.options, start, &mut covers);
            assert!(count.draw_in_order(&place, &covers, 40_000));
            let mut cells = [0.0; CELLS];
            for (sums, masks) in count.sums.iter().zip(&place.tables.masks) {
                for (&sum, &mask) in sums.iter().zip(masks) {
                    for_each_bit(mask, |cell| cells[cell] += sum / count.total);
                }
            }
            for cell in position.open_cells() {
                let (a, b) = (expected[cell.index()], cells[cell.index()]);
                assert!((a - b).abs() < 0.015, "{cell}: {a} against {b}");
            }
        }
    }

    #[test]
    fn zero_and_packed_weights_are_quick_on_an_empty_board() {
        // Most draws overlap in the small corner. That must not start a full
        // count of the empty board, which is far too long.
        let mut one_place = packed(0.0);
        for list in &mut one_place {
            let last = list.iter().rposition(|w| *w > 0.0).unwrap();
            list.iter_mut().enumerate().for_each(|(i, w)| *w = f64::from(u8::from(i == last)));
        }
        let half = tables().masks.each_ref().map(|m| (0..m.len()).map(|i| (i % 2) as f64).collect());
        let none = tables().masks.each_ref().map(|m| vec![0.0; m.len()]);
        let limit = if cfg!(debug_assertions) { 3000 } else { 100 };
        for (name, weights) in [
            ("packed, the rest 0", packed(0.0)),
            ("packed, the rest 1e-3", packed(1e-3)),
            ("packed, the rest 1e-9", packed(1e-9)),
            ("one place per ship", one_place),
            ("every second place 0", half),
            ("all 0", none),
        ] {
            let mut shooter = Posterior::with_weights(weights);
            let start = std::time::Instant::now();
            let cell = shooter.next_shot(&Knowledge::new());
            let time = start.elapsed();
            println!("{name}: {cell} after {time:?}");
            assert!(time.as_millis() < limit, "{name}: {time:?}");
            assert!(!name.starts_with("packed") || cell.row() < 5 && cell.col() < 5, "{name}: {cell}");
        }
    }
}
