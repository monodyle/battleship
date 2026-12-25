//! The random choices of the default shooter: a new order in every game, the
//! same order for the same seed. The measurements are in `battleship mixing`.

use battleship::arena::{play_solo, play_solo_traced};
use battleship::bench::{self, SeedSet};
use battleship::engine::{Cell, Fleet, Outcome, FLEET, SIZE};
use battleship::learnbench::run;
use battleship::learner::LearnConfig;
use battleship::strategy::{by_name, Density, Knowledge, Mixing, Rule, Shooter, DEFAULT, STRATEGIES};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::collections::HashSet;

fn default(seed: u64) -> Box<dyn Shooter> {
    by_name(DEFAULT, seed).unwrap()
}

fn fleet(seed: u64) -> Fleet {
    Fleet::random(&mut StdRng::seed_from_u64(seed))
}

/// Uneven weights: ships of this opponent lean to the first rows.
fn weights() -> [Vec<f64>; 5] {
    FLEET.map(|kind| {
        let n = 2 * SIZE * (SIZE + 1 - kind.len());
        (0..n).map(|i| 1.5 - i as f64 / n as f64).collect()
    })
}

/// The first `n` shots when every shot misses.
fn opening(shooter: &mut dyn Shooter, n: usize) -> Vec<Cell> {
    let mut knowledge = Knowledge::new();
    (0..n)
        .map(|_| {
            let cell = shooter.next_shot(&knowledge);
            knowledge.record(cell, Outcome::Miss).unwrap();
            cell
        })
        .collect()
}

#[test]
fn the_default_is_the_mixed_shooter_and_the_old_one_stays() {
    assert_eq!(DEFAULT, "density-mixed");
    assert!(STRATEGIES.iter().any(|e| e.name == "density"));
    for seed in 0..50 {
        let mixed = play_solo_traced(&mut Density::new().mixed(Mixing::DEFAULT, seed), fleet(seed)).1;
        assert_eq!(play_solo_traced(default(seed).as_mut(), fleet(seed)).1, mixed);
        // `density` has no random choice, and the rule `Fixed` is the same shooter.
        let old = play_solo_traced(by_name("density", seed).unwrap().as_mut(), fleet(seed)).1;
        assert_eq!(play_solo_traced(by_name("density", seed + 1).unwrap().as_mut(), fleet(seed)).1, old);
        let fixed = Mixing::parse("fixed").unwrap();
        assert_eq!(play_solo_traced(&mut Density::new().mixed(fixed, seed), fleet(seed)).1, old);
    }
}

#[test]
fn other_seeds_give_other_openings_and_one_seed_repeats() {
    for weighted in [false, true] {
        let shooter = |seed| {
            let plain = if weighted { Density::with_weights(weights()) } else { Density::new() };
            plain.mixed(Mixing::DEFAULT, seed)
        };
        let openings: HashSet<Vec<Cell>> = (0..200).map(|seed| opening(&mut shooter(seed), 5)).collect();
        assert!(openings.len() > 190, "weighted {weighted}: {} openings of 200", openings.len());
        for seed in 0..50 {
            let game = play_solo_traced(&mut shooter(seed), fleet(seed)).1;
            assert_eq!(play_solo_traced(&mut shooter(seed), fleet(seed)).1, game);
            // A shooter that did not see the game grow takes the same shot.
            for n in (0..game.len()).step_by(7) {
                let knowledge = Knowledge::from_history(&game[..n]).unwrap();
                assert_eq!(shooter(seed).next_shot(&knowledge), game[n].0, "seed {seed}, shot {n}");
            }
        }
    }
}

#[test]
fn the_first_shots_spread_over_many_cells() {
    let seeds = 4000;
    let mut first = [0u32; 100];
    let mut early = [0u32; 100];
    for seed in 0..seeds {
        let shots = opening(default(seed).as_mut(), 10);
        first[shots[0].index()] += 1;
        shots.iter().for_each(|cell| early[cell.index()] += 1);
    }
    let share = |counts: &[u32; 100]| *counts.iter().max().unwrap() as f64 / seeds as f64;
    let used = |counts: &[u32; 100]| counts.iter().filter(|n| **n > 0).count();
    println!("first shot: {} cells, at most {:.1}%", used(&first), 100.0 * share(&first));
    println!("first 10 shots: {} cells, at most {:.1}%", used(&early), 100.0 * share(&early));
    assert!(share(&first) < 0.08, "{first:?}");
    assert!(used(&first) >= 20, "{first:?}");
    // The fixed shooter takes the same 10 cells in every game: a share of 100%.
    assert!(share(&early) < 0.40, "{early:?}");
    assert!(used(&early) >= 50, "{early:?}");
}

#[test]
fn every_rule_shoots_legal_cells() {
    let rules = [
        "default", "fixed", "ties", "share:0.2:0.2", "colour:0.1:0.3", "wavecolour:0.2:0.2:hunt", "noise:0.3:0.1",
        "wave:0.3:0.3:all:0.5:0.5", "share:1:1",
    ];
    for text in rules {
        let mixing = Mixing::parse(text).unwrap();
        for seed in 0..60 {
            assert_eq!(play_solo(&mut Density::new().mixed(mixing, seed), fleet(seed)).illegal, 0, "{text}");
            let mut weighted = Density::with_weights(weights()).mixed(mixing, seed);
            assert_eq!(play_solo(&mut weighted, fleet(seed)).illegal, 0, "{text}");
        }
    }
    for text in ["", "best", "noise:x", "noise:2:0", "noise:0.1:0.1:later", "noise:0:0:all:-1", "noise:0:0:all:NaN", "ties:0:0:all:0:0:0"] {
        assert_eq!(Mixing::parse(text), None, "{text}");
    }
}

#[test]
fn a_found_ship_is_finished_before_the_search_goes_on() {
    // With an open hit only equal scores are mixed, so every seed goes on
    // next to the hit, or along the line of two hits.
    let cell = |text| Cell::parse(text).unwrap();
    let one = Knowledge::from_history(&[(cell("E5"), Outcome::Hit)]).unwrap();
    let two = Knowledge::from_history(&[(cell("E5"), Outcome::Hit), (cell("F5"), Outcome::Hit)]).unwrap();
    for seed in 0..200 {
        let next = default(seed).next_shot(&one);
        assert!(cell("E5").neighbors().any(|n| n == next), "{next}");
        let next = default(seed).next_shot(&two);
        assert!([cell("D5"), cell("G5")].contains(&next), "{next}");
    }
}

#[test]
fn the_random_choices_cost_little_on_uniform_layouts() {
    let old = bench::run("density", SeedSet::A, 10_000, 2).unwrap();
    let new = bench::run(DEFAULT, SeedSet::A, 10_000, 2).unwrap();
    let (mean, se) = bench::paired_difference(&old.shots, &new.shots);
    // With 10,000 games the error is about 0.11, so this catches only a
    // cost above about 0.5 shots. The guard of 0.2 shots is checked with
    // `bench --games 400000`, see the checkpoint of research turn 005.
    assert!(mean < 0.2 + 3.0 * se, "{mean} +- {se}");
}

#[test]
fn a_learning_opponent_gains_less_from_the_mixed_shooter() {
    let shots = |mixing: Mixing| {
        let config = LearnConfig { mixing, ..LearnConfig::ON };
        let pairs = run("learner", 5, 24, 50, config, 2).unwrap();
        pairs.iter().map(|(_, on)| on.bot_shots.iter().sum::<usize>()).sum::<usize>() as f64 / (24.0 * 50.0)
    };
    let fixed = Mixing { rule: Rule::Fixed, border: 0.0, ..Mixing::DEFAULT };
    let (old, new) = (shots(fixed), shots(Mixing::DEFAULT));
    assert!(new < old - 2.5, "{new} against {old}");
}
