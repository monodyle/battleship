//! Acceptance tests for the learning benchmark: opponents with habits, and
//! series of games played with and without the memory.

use battleship::arena::play_solo;
use battleship::engine::{Cell, Fleet, SIZE};
use battleship::learnbench::{decide, mean_se, play_series, play_series_against, run};
use battleship::learner::LearnConfig;
use battleship::opponent::{Opponent, KINDS, SWITCH_AT};
use battleship::strategy::{Knowledge, Mixing};
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::collections::HashSet;

fn edge_cells(fleet: &Fleet) -> u32 {
    Cell::all()
        .filter(|c| fleet.occupied() & c.bit() != 0)
        .filter(|c| c.row() == 0 || c.col() == 0 || c.row() == SIZE - 1 || c.col() == SIZE - 1)
        .count() as u32
}

/// The mean number of ship cells on the border over `n` layouts of one opponent.
fn mean_edge(kind: &str, games: std::ops::Range<usize>) -> f64 {
    let opponent = Opponent::new(kind, 1).unwrap();
    let mut rng = StdRng::seed_from_u64(2);
    let n = 400;
    let total: u32 = (0..n).map(|i| edge_cells(&opponent.place(games.start + i % games.len(), &mut rng))).sum();
    total as f64 / n as f64
}

#[test]
fn every_opponent_places_legal_fleets_and_shoots_legal_games() {
    for kind in KINDS {
        let opponent = Opponent::new(kind.name, 9).unwrap();
        let mut rng = StdRng::seed_from_u64(3);
        for game in 0..60 {
            let fleet = opponent.place(game, &mut rng);
            assert_eq!(Fleet::new(fleet.placements()), Ok(fleet.clone()), "{}", kind.name);
            let record = play_solo(opponent.shooter(game as u64).as_mut(), fleet);
            assert_eq!(record.illegal, 0, "{}", kind.name);
        }
    }
    assert!(Opponent::new("nobody", 1).is_none());
}

/// The mean number of ship cells in the inner 6x6 square over 400 layouts.
fn mean_inner(kind: &str, games: std::ops::Range<usize>) -> f64 {
    let opponent = Opponent::new(kind, 1).unwrap();
    let mut rng = StdRng::seed_from_u64(2);
    let inner = |fleet: &Fleet| {
        Cell::all()
            .filter(|c| fleet.occupied() & c.bit() != 0)
            .filter(|c| (2..8).contains(&c.row()) && (2..8).contains(&c.col()))
            .count() as u32
    };
    let n = 400;
    let total: u32 = (0..n).map(|i| inner(&opponent.place(games.start + i % games.len(), &mut rng))).sum();
    total as f64 / n as f64
}

#[test]
fn the_placing_habits_show_in_the_layouts() {
    // A uniform layout has about 5.2 of its 17 cells on the border and
    // about 7.4 in the inner 6x6 square.
    let (border, inner) = (mean_edge("none", 0..20), mean_inner("none", 0..20));
    assert!((border - 5.2).abs() < 0.4, "{border}");
    assert!((inner - 7.4).abs() < 0.5, "{inner}");
    assert!(mean_edge("edges", 0..20) > border + 2.0);
    // "Centre" means near the middle, not only off the border.
    assert!(mean_inner("centre", 0..20) > inner + 2.5, "{}", mean_inner("centre", 0..20));
    assert!(mean_edge("centre", 0..20) < border - 2.0);
    // The habit changer: border first, middle after the switch.
    assert!(mean_edge("switcher", 0..SWITCH_AT) > border + 2.0);
    assert!(mean_inner("switcher", SWITCH_AT..SWITCH_AT + 20) > inner + 2.5);
}

#[test]
fn favourites_are_three_layouts_and_a_corner_is_one_quarter() {
    let opponent = Opponent::new("favourites", 4).unwrap();
    let mut rng = StdRng::seed_from_u64(5);
    let seen: HashSet<Fleet> = (0..200).map(|g| opponent.place(g, &mut rng)).collect();
    assert_eq!(seen.len(), 3);
    // Another person has other favourites.
    let other = Opponent::new("favourites", 5).unwrap();
    assert!(!seen.contains(&other.place(0, &mut rng)));

    let opponent = Opponent::new("corner", 4).unwrap();
    let mut quarters = [0u32; 4];
    for g in 0..300 {
        let fleet = opponent.place(g, &mut rng);
        for c in Cell::all().filter(|c| fleet.occupied() & c.bit() != 0) {
            quarters[2 * usize::from(c.row() >= SIZE / 2) + usize::from(c.col() >= SIZE / 2)] += 1;
        }
    }
    let total: u32 = quarters.iter().sum();
    let most = *quarters.iter().max().unwrap();
    // A quarter holds 25% of the cells of uniform layouts; the favourite one far more.
    assert!(most as f64 / total as f64 > 0.38, "{quarters:?}");
}

#[test]
fn a_scanner_searches_in_the_same_order_in_every_game() {
    let first_shots = |kind: &str, personality: u64, seed: u64| -> Vec<Cell> {
        let opponent = Opponent::new(kind, personality).unwrap();
        let mut shooter = opponent.shooter(seed);
        let mut knowledge = Knowledge::new();
        (0..10)
            .map(|_| {
                let cell = shooter.next_shot(&knowledge);
                knowledge.record(cell, battleship::engine::Outcome::Miss).unwrap();
                cell
            })
            .collect()
    };
    assert_eq!(first_shots("scanner", 1, 10), first_shots("scanner", 1, 11));
    assert_ne!(first_shots("scanner", 1, 10), first_shots("scanner", 2, 10));
    assert_eq!(first_shots("density", 1, 10), first_shots("density", 2, 11));
    assert_ne!(first_shots("none", 1, 10), first_shots("none", 1, 11));
}

#[test]
fn an_opponent_without_habits_has_no_favourite_cells() {
    // Over many games every cell is about equally often among the first 10
    // search shots, also across the two colours of the board.
    let opponent = Opponent::new("none", 1).unwrap();
    let mut early = [0u32; 100];
    let games = 4000;
    for seed in 0..games {
        let mut shooter = opponent.shooter(seed);
        let mut knowledge = Knowledge::new();
        for _ in 0..10 {
            let cell = shooter.next_shot(&knowledge);
            knowledge.record(cell, battleship::engine::Outcome::Miss).unwrap();
            early[cell.index()] += 1;
        }
    }
    // Each cell expects 400 of the 40,000 early shots, with a deviation of about 20.
    for cell in Cell::all() {
        let n = early[cell.index()];
        assert!((300..500).contains(&n), "{cell}: {n}");
    }
    let even: u32 = Cell::all().filter(|c| (c.row() + c.col()) % 2 == 0).map(|c| early[c.index()]).sum();
    assert!((19_000..21_000).contains(&even), "{even}");
}

#[test]
fn the_memory_recovers_the_order_of_a_scanner_from_real_games() {
    use battleship::arena::play_solo_traced;
    use battleship::memory::search_order;
    // The search shots that the memory sees must follow the plan of the
    // scanner, whatever fleet it shot at. In particular the shots around a
    // ship that is already sunk must not show up as search shots.
    let opponent = Opponent::new("scanner", 6).unwrap();
    let place_in_plan = |cell: Cell| opponent.search_plan().iter().position(|c| *c == cell).unwrap();
    let mut rng = StdRng::seed_from_u64(8);
    for game in 0..200 {
        let (_, shots) = play_solo_traced(opponent.shooter(game).as_mut(), Fleet::random(&mut rng));
        let order = search_order(&shots);
        let mut searched: Vec<(f64, Cell)> = shots.iter().filter_map(|(cell, _)| order[cell.index()].map(|r| (r, *cell))).collect();
        searched.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap());
        let places: Vec<usize> = searched.iter().map(|(_, cell)| place_in_plan(*cell)).collect();
        assert!(places.windows(2).all(|w| w[0] < w[1]), "game {game}: the search shots leave the plan: {places:?}");
        assert!(!places.is_empty());
    }
}

#[test]
fn a_game_is_decided_by_the_shot_counts() {
    // (bot needs, opponent needs, bot first) -> (bot wins, opponent shots seen)
    assert_eq!(decide(40, 50, true), (true, 39));
    assert_eq!(decide(40, 50, false), (true, 40));
    assert_eq!(decide(50, 40, true), (false, 40));
    assert_eq!(decide(50, 40, false), (false, 40));
    // Equal counts: the side that moves first finishes first.
    assert_eq!(decide(40, 40, true), (true, 39));
    assert_eq!(decide(40, 40, false), (false, 40));
}

#[test]
fn a_series_repeats_exactly_and_both_arms_meet_the_same_opponent() {
    let off = play_series("edges", 7, 3, 12, LearnConfig::OFF).unwrap();
    assert_eq!(off, play_series("edges", 7, 3, 12, LearnConfig::OFF).unwrap());
    assert_ne!(off, play_series("edges", 7, 4, 12, LearnConfig::OFF).unwrap());
    assert_eq!((off.bot_shots.len(), off.opponent_shots.len(), off.wins.len()), (12, 12, 12));
    assert!(off.bot_shots.iter().all(|s| (17..=100).contains(s)));
    assert!(off.wins.iter().all(|w| *w == 0.0 || *w == 1.0));
    // The first game is the same with and without the memory: it is empty.
    let on = play_series("edges", 7, 3, 12, LearnConfig::ON).unwrap();
    assert_eq!((on.bot_shots[0], on.opponent_shots[0]), (off.bot_shots[0], off.opponent_shots[0]));
    // Both arms meet the same layouts of the opponent in every game.
    assert_eq!(on.opponent_layouts, off.opponent_layouts);
    assert_eq!(off.opponent_layouts.len(), 12);
    // Two kinds of opponent do not share their seeds.
    let other = play_series("corner", 7, 3, 12, LearnConfig::OFF).unwrap();
    assert_ne!(other.opponent_layouts[0], off.opponent_layouts[0]);
    assert!(play_series("nobody", 7, 3, 12, LearnConfig::OFF).is_none());
}

#[test]
fn the_benchmark_does_not_depend_on_the_thread_count() {
    let a = run("favourites", 7, 6, 8, LearnConfig::ON, 1).unwrap();
    let b = run("favourites", 7, 6, 8, LearnConfig::ON, 3).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.len(), 6);
    assert_eq!(run("learner", 7, 4, 30, LearnConfig::ON, 1), run("learner", 7, 4, 30, LearnConfig::ON, 3));
    // A memory that is switched off gains nothing, exactly.
    let same = run("favourites", 7, 6, 8, LearnConfig::OFF, 2).unwrap();
    assert!(same.iter().all(|(off, on)| off == on));
    let (mean, se) = mean_se(&[1.0, 2.0, 3.0]);
    assert!((mean - 2.0).abs() < 1e-12 && (se - (1.0f64 / 3.0).sqrt()).abs() < 1e-12);
}

#[test]
fn the_loose_searcher_keeps_to_its_order_only_roughly() {
    let opponent = Opponent::new("loose", 3).unwrap();
    let plan = opponent.search_plan();
    let place = |cell: Cell| plan.iter().position(|c| *c == cell).unwrap() as f64;
    let mut orders = Vec::new();
    for seed in 0..50 {
        // All misses: the shots are the search order of this game.
        let mut shooter = opponent.shooter(seed);
        let mut knowledge = Knowledge::new();
        let mut order = Vec::new();
        for _ in 0..40 {
            let cell = shooter.next_shot(&knowledge);
            knowledge.record(cell, battleship::engine::Outcome::Miss).unwrap();
            order.push(cell);
        }
        // No cell is more than 30 places from its place in the plan.
        for (i, cell) in order.iter().enumerate() {
            assert!((place(*cell) - i as f64).abs() <= 30.0, "{cell} at {i}, planned at {}", place(*cell));
        }
        orders.push(order);
    }
    // The order is not the same in every game.
    assert!(orders.iter().any(|o| o != &orders[0]));
}

#[test]
fn an_opponent_that_learns_beats_a_bot_that_does_not() {
    // The learning opponent is the bot's own learner on the other side. A
    // bot that ignores its memory loses most games against it, and a bot
    // that learns too plays about level. This holds for the shooter without
    // random choices: the default one gives the opponent little to learn, see
    // `a_learning_opponent_gains_less_from_the_mixed_shooter`.
    let mixing = Mixing::parse("fixed").unwrap();
    let (fixed_off, fixed_on) = (LearnConfig { mixing, ..LearnConfig::OFF }, LearnConfig { mixing, ..LearnConfig::ON });
    let (mut off_wins, mut on_wins, mut games) = (0.0, 0.0, 0.0);
    for series in 0..12 {
        let off = play_series_against("learner", 5, series, 40, fixed_off, fixed_on).unwrap();
        let on = play_series_against("learner", 5, series, 40, fixed_on, fixed_on).unwrap();
        off_wins += off.wins[20..].iter().sum::<f64>();
        on_wins += on.wins[20..].iter().sum::<f64>();
        games += 20.0;
        // The opponent's layouts are legal fleets of 17 cells.
        assert!(off.opponent_layouts.iter().all(|m| m.count_ones() == 17));
        // Neither side fired an illegal shot, with or without weights.
        assert_eq!((off.illegal_shots, on.illegal_shots), (0, 0));
    }
    assert!(off_wins / games < 0.42, "{}", off_wins / games);
    assert!(on_wins / games > off_wins / games + 0.10, "{} against {}", on_wins / games, off_wins / games);
    // The same series again gives the same games.
    assert_eq!(play_series("learner", 5, 0, 40, LearnConfig::ON), play_series("learner", 5, 0, 40, LearnConfig::ON));
}
