//! Simulated opponents with habits. They exist to measure what the bot
//! learns: an opponent who always hides ships on the edges, or who always
//! searches in the same order, can be learned; one without habits cannot.

use crate::engine::{Cell, Fleet, CELLS, SIZE};
use crate::engine::Outcome;
use crate::strategy::{by_name, Knowledge, Shooter};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, RngCore, SeedableRng};

/// How an opponent chooses a layout.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PlaceHabit {
    /// No habit: every legal layout has the same chance.
    Uniform,
    /// Tends to the border of the board.
    Edges,
    /// Tends to the middle of the board.
    Centre,
    /// Tends to one quarter of the board. Which one is personal.
    Corner,
    /// Has three favourite layouts and picks one of them.
    Favourites,
}

/// How an opponent searches for ships.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ShootHabit {
    /// No habit: a new random search order in every game, on every second
    /// cell first (which half is random too), then around each hit.
    Random,
    /// Searches the cells in the same personal order in every game, then
    /// around each hit.
    FixedOrder,
    /// Has a personal search order and keeps to it loosely: in each game
    /// random noise of up to 15 places is added to the place of each cell,
    /// so a cell can move up to 29 places.
    LooseOrder,
    /// The `density` strategy. It has no random choice, so its search order
    /// is the same in every game until the first hit.
    Density,
}

/// A kind of opponent, by name.
#[derive(Copy, Clone, Debug)]
pub struct Kind {
    pub name: &'static str,
    pub about: &'static str,
    pub place: PlaceHabit,
    /// The placing habit after the switch, for an opponent who changes habits.
    pub place_later: Option<PlaceHabit>,
    pub shoot: ShootHabit,
    /// True for an opponent that is the learning bot itself: it remembers
    /// the bot's layouts and shots, and places and shoots by them. The
    /// benchmark then ignores `place` and `shoot`.
    pub learns: bool,
}

/// The game of a series at which a habit changer switches (counted from 0).
pub const SWITCH_AT: usize = 25;

/// The largest noise on the place of a cell in the order of the `loose` opponent.
pub const LOOSE: f64 = 15.0;

pub const KINDS: &[Kind] = &[
    Kind { name: "none", about: "no habits: uniform layouts, a new random search in every game", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::Random, learns: false },
    Kind { name: "edges", about: "tends to put ships on the border (the best of 6 random layouts)", place: PlaceHabit::Edges, place_later: None, shoot: ShootHabit::Random, learns: false },
    Kind { name: "centre", about: "tends to put ships near the middle (the best of 6 random layouts)", place: PlaceHabit::Centre, place_later: None, shoot: ShootHabit::Random, learns: false },
    Kind { name: "corner", about: "tends to put ships in one quarter of the board (the best of 6)", place: PlaceHabit::Corner, place_later: None, shoot: ShootHabit::Random, learns: false },
    Kind { name: "favourites", about: "always one of three favourite layouts", place: PlaceHabit::Favourites, place_later: None, shoot: ShootHabit::Random, learns: false },
    Kind { name: "scanner", about: "uniform layouts, the same search order in every game", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::FixedOrder, learns: false },
    Kind { name: "density", about: "uniform layouts, shoots with the density strategy", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::Density, learns: false },
    Kind { name: "switcher", about: "tends to the border for 25 games, then to the middle", place: PlaceHabit::Edges, place_later: Some(PlaceHabit::Centre), shoot: ShootHabit::Random, learns: false },
    Kind { name: "loose", about: "uniform layouts, a personal search order kept loosely (noise of up to 15 places per cell)", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::LooseOrder, learns: false },
    Kind { name: "learner", about: "the learning bot itself: it remembers the bot's layouts and shots and uses them", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::Density, learns: true },
];

/// One opponent: a kind and a personality. The personality fixes the
/// favourite layouts, the favourite quarter, and the search order.
pub struct Opponent {
    pub kind: Kind,
    favourites: Vec<Fleet>,
    quarter: (bool, bool),
    order: Vec<Cell>,
}

/// How many uniform layouts an opponent draws to pick the one that fits the
/// habit best. More draws make the habit stronger.
const DRAWS: usize = 6;

impl Opponent {
    pub fn new(kind_name: &str, personality: u64) -> Option<Opponent> {
        let kind = *KINDS.iter().find(|k| k.name == kind_name)?;
        let mut rng = StdRng::seed_from_u64(personality ^ 0x0bb0_7e47);
        let favourites = (0..3).map(|_| Fleet::random(&mut rng)).collect();
        let quarter = (rng.gen(), rng.gen());
        let order = random_search_order(&mut rng);
        Some(Opponent { kind, favourites, quarter, order })
    }

    fn habit_at(&self, game: usize) -> PlaceHabit {
        match self.kind.place_later {
            Some(later) if game >= SWITCH_AT => later,
            _ => self.kind.place,
        }
    }

    /// The layout of this opponent in game `game` of a series.
    pub fn place(&self, game: usize, rng: &mut dyn RngCore) -> Fleet {
        let score = |fleet: &Fleet, habit: PlaceHabit| -> i32 {
            Cell::all()
                .filter(|c| fleet.occupied() & c.bit() != 0)
                .map(|c| {
                    let on_edge = c.row() == 0 || c.col() == 0 || c.row() == SIZE - 1 || c.col() == SIZE - 1;
                    let in_quarter = (c.row() < SIZE / 2) == self.quarter.0 && (c.col() < SIZE / 2) == self.quarter.1;
                    // Twice the distance from the middle of the board, by rows plus columns.
                    let from_middle = (2 * c.row() as i32 - 9).abs() + (2 * c.col() as i32 - 9).abs();
                    match habit {
                        PlaceHabit::Edges => i32::from(on_edge),
                        PlaceHabit::Centre => -from_middle,
                        PlaceHabit::Corner => i32::from(in_quarter),
                        PlaceHabit::Uniform | PlaceHabit::Favourites => 0,
                    }
                })
                .sum()
        };
        match self.habit_at(game) {
            PlaceHabit::Uniform => Fleet::random(rng),
            PlaceHabit::Favourites => self.favourites[rng.gen_range(0..self.favourites.len())].clone(),
            habit => (0..DRAWS)
                .map(|_| Fleet::random(rng))
                .max_by_key(|fleet| score(fleet, habit))
                .expect("at least one draw"),
        }
    }

    /// The personal search order. `scanner` follows it exactly, `loose` roughly.
    pub fn search_plan(&self) -> &[Cell] {
        &self.order
    }

    /// The shooter of this opponent for one game.
    pub fn shooter(&self, seed: u64) -> Box<dyn Shooter> {
        match self.kind.shoot {
            ShootHabit::Random => {
                Box::new(Searcher { order: random_search_order(&mut StdRng::seed_from_u64(seed)) })
            }
            ShootHabit::Density => by_name("density", seed).expect("a known strategy"),
            ShootHabit::FixedOrder => Box::new(Searcher { order: self.order.clone() }),
            ShootHabit::LooseOrder => {
                let mut rng = StdRng::seed_from_u64(seed);
                let mut places: Vec<(f64, Cell)> = self
                    .order
                    .iter()
                    .enumerate()
                    .map(|(place, cell)| (place as f64 + rng.gen_range(-LOOSE..=LOOSE), *cell))
                    .collect();
                places.sort_by(|a, b| a.0.partial_cmp(&b.0).expect("a place is a number"));
                Box::new(Searcher { order: places.into_iter().map(|(_, cell)| cell).collect() })
            }
        }
    }
}

/// A search order as a careful player would use: every second cell first,
/// then the rest, each half in random order. Which half comes first is
/// random too, so that the order has no pattern over many draws.
fn random_search_order(rng: &mut StdRng) -> Vec<Cell> {
    let first: usize = rng.gen_range(0..2);
    let mut half = |parity: usize| -> Vec<Cell> {
        let mut cells: Vec<Cell> = Cell::all().filter(|c| (c.row() + c.col()) % 2 == parity).collect();
        cells.shuffle(rng);
        cells
    };
    let mut order = half(first);
    order.extend(half(1 - first));
    order
}

/// Searches the cells in a given order, and shoots around each open hit
/// first. When every hit belongs to a sunk ship, it goes back to the search
/// and leaves the sunk ships alone.
struct Searcher {
    order: Vec<Cell>,
}

impl Shooter for Searcher {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        // The hits since the last moment when all hits were on sunk ships.
        let mut open_hits: Vec<Cell> = Vec::new();
        let (mut hits, mut sunk_cells) = (0, 0);
        for &(cell, outcome) in knowledge.history() {
            if outcome.is_hit() {
                open_hits.push(cell);
                hits += 1;
            }
            if let Outcome::Sunk(kind) = outcome {
                sunk_cells += kind.len();
                if hits == sunk_cells {
                    open_hits.clear();
                }
            }
        }
        let target = open_hits.iter().rev().flat_map(|cell| cell.neighbors()).find(|n| !knowledge.is_shot(*n));
        target
            .or_else(|| self.order.iter().copied().find(|c| !knowledge.is_shot(*c)))
            .expect("a cell is open while a ship is afloat")
    }
}

const _: () = assert!(CELLS == 100);
