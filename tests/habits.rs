//! Acceptance tests for shooting with a memory of the opponent's layouts.

use battleship::arena::{play_solo, play_solo_traced};
use battleship::engine::{Cell, Fleet, FLEET, SIZE};
use battleship::habits::placement_weights;
use battleship::learner::{LearnConfig, Learner};
use battleship::memory::Memory;
use battleship::opponent::{Opponent, KINDS};
use battleship::strategy::{by_name, Density, Mixing, Posterior, DEFAULT};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::time::{Duration, Instant};

/// A memory of `games` games against this opponent.
fn memory_of(kind: &str, personality: u64, games: usize) -> Memory {
    let opponent = Opponent::new(kind, personality).unwrap();
    let mut rng = StdRng::seed_from_u64(personality);
    let mut memory = Memory::new();
    for game in 0..games {
        memory.record_layout(&opponent.place(game, &mut rng));
    }
    memory
}

fn fleets(n: u64) -> impl Iterator<Item = Fleet> {
    (0..n).map(|seed| Fleet::random(&mut StdRng::seed_from_u64(1000 + seed)))
}

#[test]
fn the_learner_is_legal_against_every_opponent() {
    for kind in KINDS {
        for personality in 0..3 {
            let opponent = Opponent::new(kind.name, personality).unwrap();
            let mut learner = Learner::new(Memory::new(), LearnConfig::ON);
            let mut rng = StdRng::seed_from_u64(personality);
            for game in 0..40 {
                let fleet = opponent.place(game, &mut rng);
                let record = play_solo(learner.shooter(game as u64).as_mut(), fleet.clone());
                assert_eq!(record.illegal, 0, "{} game {game}", kind.name);
                learner.observe(&fleet, &[]);
            }
        }
    }
}

#[test]
fn both_weighted_shooters_are_legal_when_the_habit_is_wrong() {
    // Learned from one opponent, used against uniform layouts.
    for kind in ["edges", "favourites"] {
        let weights = placement_weights(&memory_of(kind, 1, 50)).expect("a clear habit");
        for fleet in fleets(20) {
            assert_eq!(play_solo(&mut Density::with_weights(weights.clone()), fleet).illegal, 0);
        }
        for fleet in fleets(2) {
            assert_eq!(play_solo(&mut Posterior::with_weights(weights.clone()), fleet).illegal, 0);
        }
    }
}

#[test]
fn without_games_or_when_switched_off_the_bot_shoots_as_before() {
    assert!(placement_weights(&Memory::new()).is_none());
    let full = memory_of("favourites", 1, 30);
    let off = LearnConfig { use_layouts: false, ..LearnConfig::ON };
    for fleet in fleets(50) {
        let plain = play_solo_traced(by_name(DEFAULT, 1).unwrap().as_mut(), fleet.clone()).1;
        for learner in [Learner::new(Memory::new(), LearnConfig::ON), Learner::new(full.clone(), off)] {
            assert_eq!(play_solo_traced(learner.shooter(1).as_mut(), fleet.clone()).1, plain);
        }
        // Equal weights are no weights.
        let ones = FLEET.map(|kind| vec![1.0; 2 * SIZE * (SIZE + 1 - kind.len())]);
        assert_eq!(play_solo_traced(&mut Density::with_weights(ones).mixed(Mixing::DEFAULT, 1), fleet).1, plain);
    }
}

#[test]
fn a_layout_seen_many_times_is_found_fast() {
    let (mut plain, mut learned) = (0, 0);
    for fleet in fleets(50) {
        let mut memory = Memory::new();
        (0..10).for_each(|_| memory.record_layout(&fleet));
        let shooter = |memory| Learner::new(memory, LearnConfig::ON).shooter(1);
        plain += play_solo(shooter(Memory::new()).as_mut(), fleet.clone()).shots;
        learned += play_solo(shooter(memory).as_mut(), fleet).shots;
    }
    // The fleet has 17 cells, so 17 shots is the least.
    assert!(learned <= 50 * 20, "{learned}");
    assert!(plain >= 50 * 38, "{plain}");
}

#[test]
fn a_habit_is_seen_and_no_habit_is_not_made_up() {
    let shows_habit = |kind: &str, games| (0..40).filter(|&p| placement_weights(&memory_of(kind, p, games)).is_some()).count();
    for games in [20, 50] {
        assert!(shows_habit("none", games) <= 4, "{games} games: {}", shows_habit("none", games));
    }
    // One game may start a guess, but only a weak one. The highest weight is
    // the spot of the ship in that game. A sure favourite gets about 50.
    for personality in 0..40 {
        for list in placement_weights(&memory_of("none", personality, 1)).into_iter().flatten() {
            let most = list.iter().fold(0.0f64, |m, w| m.max(*w));
            let least = list.iter().fold(f64::MAX, |m, w| m.min(*w));
            assert!(least > 0.4 && most < 8.0, "{least} to {most}");
        }
    }
    assert_eq!(shows_habit("favourites", 8), 40);
    for kind in ["edges", "centre", "corner"] {
        assert!(shows_habit(kind, 50) >= 30, "{kind}: {}", shows_habit(kind, 50));
    }
}

#[test]
fn the_weights_lean_to_where_the_ships_were() {
    // The mean weight of the places on the border, and of those in the inner 6x6.
    let means = |kind: &str| {
        let weights = placement_weights(&memory_of(kind, 2, 200)).expect("a clear habit");
        let (mut border, mut inner) = (Vec::new(), Vec::new());
        for (list, ship) in weights.iter().zip(FLEET) {
            let masks = battleship::engine::layout::placements(SIZE, SIZE, ship.len());
            for (weight, mask) in list.iter().zip(masks) {
                assert!(weight.is_finite() && *weight > 0.0);
                let within = |low: usize, high: usize| {
                    Cell::all().filter(|c| mask & c.bit() != 0).all(|c| (low..high).contains(&c.row()) && (low..high).contains(&c.col()))
                };
                if within(2, 8) {
                    inner.push(*weight);
                } else if !within(1, 9) {
                    border.push(*weight);
                }
            }
        }
        let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
        (mean(&border), mean(&inner))
    };
    let (border, inner) = means("edges");
    assert!(border > 1.3 * inner, "{border} {inner}");
    let (border, inner) = means("centre");
    assert!(inner > 1.3 * border, "{border} {inner}");
}

/// Speed of the learner, one thread: `cargo test --release --test habits -- --ignored --nocapture`.
/// Reading the memory happens once, before the first shot of a game.
#[test]
#[ignore = "a measurement; run it alone on an idle machine"]
fn speed_of_the_learner() {
    let mut phases: [Vec<Duration>; 3] = Default::default();
    let mut reading = Vec::new();
    let mut weighted = 0;
    for kind in KINDS {
        for personality in 0..20 {
            let opponent = Opponent::new(kind.name, personality).unwrap();
            let mut rng = StdRng::seed_from_u64(personality);
            let mut learner = Learner::new(Memory::new(), LearnConfig::ON);
            for game in 0..50 {
                let fleet = opponent.place(game, &mut rng);
                let has_weights = placement_weights(&learner.memory).is_some();
                let start = Instant::now();
                let mut shooter = learner.shooter(1);
                reading.push(start.elapsed());
                let record = play_solo(shooter.as_mut(), fleet.clone());
                assert_eq!(record.illegal, 0);
                learner.observe(&fleet, &[]);
                if has_weights {
                    weighted += 1;
                    for (i, time) in record.move_times.into_iter().enumerate() {
                        phases[if i < 15 { 0 } else if i < 40 { 1 } else { 2 }].push(time);
                    }
                }
            }
        }
    }
    println!("{weighted} games with weights");
    let [early, middle, late] = phases;
    for (name, mut times) in [("reading the memory", reading), ("shots 1-15", early), ("shots 16-40", middle), ("shots 41+", late)] {
        times.sort();
        let (p95, max) = (times[times.len() * 95 / 100], times[times.len() - 1]);
        println!("{name:<20} n {:>7}  p95 {p95:>10.1?}  max {max:>10.1?}", times.len());
        assert!(p95 < Duration::from_millis(100), "{name}");
    }
}
