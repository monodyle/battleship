//! Simulated opponents with habits. They exist to measure what the bot
//! learns: an opponent who always hides ships on the edges, or who always
//! searches in the same order, can be learned; one without habits cannot.

use crate::engine::{Cell, Fleet, CELLS, SIZE};
use crate::strategy::{by_name, Knowledge, Shooter};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, RngCore, SeedableRng};

/// How an opponent chooses a layout.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum PlaceHabit {
    /// No habit: every legal layout has the same chance.
    Uniform,
    /// Likes the border of the board.
    Edges,
    /// Likes the middle of the board.
    Centre,
    /// Likes one quarter of the board. Which one is personal.
    Corner,
    /// Has three favourite layouts and picks one of them.
    Favourites,
}

/// How an opponent searches for ships.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum ShootHabit {
    /// No habit: random search on every second cell, then around each hit.
    Random,
    /// Searches the cells in the same personal order in every game, then
    /// around each hit.
    FixedOrder,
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
}

/// The game of a series at which a habit changer switches (counted from 0).
pub const SWITCH_AT: usize = 25;

pub const KINDS: &[Kind] = &[
    Kind { name: "none", about: "no habits: uniform layouts, random search", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::Random },
    Kind { name: "edges", about: "ships on the border of the board", place: PlaceHabit::Edges, place_later: None, shoot: ShootHabit::Random },
    Kind { name: "centre", about: "ships in the middle of the board", place: PlaceHabit::Centre, place_later: None, shoot: ShootHabit::Random },
    Kind { name: "corner", about: "ships in one quarter of the board", place: PlaceHabit::Corner, place_later: None, shoot: ShootHabit::Random },
    Kind { name: "favourites", about: "one of three favourite layouts", place: PlaceHabit::Favourites, place_later: None, shoot: ShootHabit::Random },
    Kind { name: "scanner", about: "uniform layouts, the same search order in every game", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::FixedOrder },
    Kind { name: "density", about: "uniform layouts, shoots with the density strategy", place: PlaceHabit::Uniform, place_later: None, shoot: ShootHabit::Density },
    Kind { name: "switcher", about: "ships on the border for 25 games, then in the middle", place: PlaceHabit::Edges, place_later: Some(PlaceHabit::Centre), shoot: ShootHabit::Random },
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
        // The personal search order: every second cell first, as a careful
        // player would, each half in a personal order.
        let mut even: Vec<Cell> = Cell::all().filter(|c| (c.row() + c.col()) % 2 == 0).collect();
        let mut odd: Vec<Cell> = Cell::all().filter(|c| (c.row() + c.col()) % 2 == 1).collect();
        even.shuffle(&mut rng);
        odd.shuffle(&mut rng);
        even.extend(odd);
        Some(Opponent { kind, favourites, quarter, order: even })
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
                    match habit {
                        PlaceHabit::Edges => i32::from(on_edge),
                        PlaceHabit::Centre => -i32::from(on_edge),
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

    /// The shooter of this opponent for one game.
    pub fn shooter(&self, seed: u64) -> Box<dyn Shooter> {
        match self.kind.shoot {
            ShootHabit::Random => by_name("hunt-parity", seed).expect("a known strategy"),
            ShootHabit::Density => by_name("density", seed).expect("a known strategy"),
            ShootHabit::FixedOrder => Box::new(FixedOrder { order: self.order.clone() }),
        }
    }
}

/// Searches the cells in a fixed order, and shoots around each hit first.
struct FixedOrder {
    order: Vec<Cell>,
}

impl Shooter for FixedOrder {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        let target = knowledge
            .history()
            .iter()
            .rev()
            .filter(|(_, outcome)| outcome.is_hit())
            .flat_map(|(cell, _)| cell.neighbors())
            .find(|n| !knowledge.is_shot(*n));
        target
            .or_else(|| self.order.iter().copied().find(|c| !knowledge.is_shot(*c)))
            .expect("a cell is open while a ship is afloat")
    }
}

const _: () = assert!(CELLS == 100);
