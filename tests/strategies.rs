//! Acceptance tests for the strategy interface, the simple strategies, and
//! the guards: every shot is legal, and no strategy sees the hidden board.

use battleship::arena::{play_match, play_solo, play_solo_traced, Player};
use battleship::bench::{self, paired_difference, strength, win_rate, SeedSet};
use battleship::engine::{Cell, Fleet, Orientation, Outcome, Placement, ShipKind, TargetBoard, FLEET};
use battleship::engine::layout::placements;
use battleship::strategy::{
    by_name, shots_saved, some_layout_fits, Knowledge, KnowledgeError, Playout, PlayoutSettings, Posterior, Shooter,
    STRATEGIES,
};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn c(s: &str) -> Cell {
    Cell::parse(s).unwrap()
}

fn fleet(seed: u64) -> Fleet {
    Fleet::random(&mut StdRng::seed_from_u64(seed))
}

#[test]
fn every_strategy_plays_legal_games_to_the_end() {
    for entry in STRATEGIES {
        for seed in 0..200 {
            let mut shooter = (entry.build)(seed);
            let record = play_solo(shooter.as_mut(), fleet(1000 + seed));
            assert_eq!(record.illegal, 0, "{} made an illegal shot, seed {seed}", entry.name);
            assert!((17..=100).contains(&record.shots), "{}: {} shots", entry.name, record.shots);
            assert_eq!(record.move_times.len(), record.shots);
        }
    }
}

/// A fleet like `base`, with the destroyer moved to another free place.
fn move_destroyer(base: &Fleet, seed: u64) -> Fleet {
    let mut rng = StdRng::seed_from_u64(seed);
    loop {
        let other = Fleet::random(&mut rng);
        let mut ships = base.placements().to_vec();
        ships[ShipKind::Destroyer.index()] = other.placements()[ShipKind::Destroyer.index()];
        if let Ok(fleet) = Fleet::new(&ships) {
            if fleet != *base {
                return fleet;
            }
        }
    }
}

#[test]
fn a_strategy_decides_from_the_answers_alone() {
    // Two fleets differ only in the place of the destroyer, so they give the
    // same answers for a long time. As long as the answers are equal, a
    // strategy with the same seed must shoot the same cells: it has nothing
    // else to go on. A strategy that got at the fleet would shoot the
    // destroyer early in one game and not in the other.
    for entry in STRATEGIES {
        let mut compared = 0;
        for seed in 0..100 {
            let base = fleet(seed);
            let (_, a) = play_solo_traced((entry.build)(seed).as_mut(), base.clone());
            let (_, b) = play_solo_traced((entry.build)(seed).as_mut(), move_destroyer(&base, seed));
            for i in 0..a.len().min(b.len()) {
                assert_eq!(a[i].0, b[i].0, "{} seed {seed}: shot {i} differs", entry.name);
                compared += 1;
                if a[i].1 != b[i].1 {
                    break;
                }
            }
        }
        // The check must reach deep into the games to mean anything.
        assert!(compared > 100 * 15, "{}: only {compared} shots compared", entry.name);
    }
}

#[test]
fn strategy_code_does_not_touch_the_hidden_side() {
    // The types that hold or make hidden fleets must not appear in the
    // source of any strategy. A strategy that names one of them could build
    // the board of a benchmark game from its seed.
    let banned = [
        "Fleet", "TargetBoard", "SeedSet", "crate::bench", "crate::arena", "bench::", "arena::",
        "sample_uniform", "sample_sequential",
    ];
    let mut files = 0;
    let mut dirs = vec![std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src/strategy")];
    while let Some(dir) = dirs.pop() {
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            for word in banned {
                assert!(!text.contains(word), "{} mentions {word}", path.display());
            }
            files += 1;
        }
    }
    // The module that turns a memory into weights decides shots too.
    let habits = std::fs::read_to_string(std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("src/habits.rs")).unwrap();
    for word in banned {
        assert!(!habits.contains(word), "src/habits.rs mentions {word}");
    }
    assert!(files >= 4);
}

#[test]
fn the_seed_of_a_strategy_differs_by_game_set_and_name() {
    use std::collections::HashSet;
    let mut seen = HashSet::new();
    for game in 0..1000 {
        for set in [SeedSet::A, SeedSet::B] {
            for name in ["random", "hunt", "hunt-parity"] {
                let seed = bench::strategy_seed(set, game, name);
                assert!(seen.insert(seed));
                assert_ne!(seed, set.seed(game));
            }
        }
    }
}

#[test]
fn a_strategy_can_start_from_any_position() {
    // The battle helper passes a position that the strategy did not see grow.
    let mut knowledge = Knowledge::new();
    knowledge.record(c("E5"), Outcome::Miss).unwrap();
    knowledge.record(c("C3"), Outcome::Hit).unwrap();
    for entry in STRATEGIES {
        let shot = (entry.build)(1).next_shot(&knowledge);
        assert!(!knowledge.is_shot(shot), "{}", entry.name);
    }
}

#[test]
fn random_shooting_needs_about_95_shots() {
    // The last of 17 ship cells among 100 is at place 17 * 101 / 18 = 95.39 on average.
    let run = bench::run("random", SeedSet::A, 4000, 2).unwrap();
    let s = strength(&run.shots);
    assert!((s.mean - 95.39).abs() < 0.4, "mean {}", s.mean);
}

#[test]
fn hunt_and_target_is_much_better_than_random() {
    let random = bench::run("random", SeedSet::A, 1000, 2).unwrap();
    let hunt = bench::run("hunt", SeedSet::A, 1000, 2).unwrap();
    let parity = bench::run("hunt-parity", SeedSet::A, 1000, 2).unwrap();
    assert!(strength(&hunt.shots).mean < 75.0);
    assert!(strength(&parity.shots).mean < strength(&hunt.shots).mean);
    assert!(win_rate(&hunt.shots, &random.shots).0 > 0.9);
}

#[test]
fn hunt_and_target_shoots_next_to_a_fresh_hit() {
    let mut knowledge = Knowledge::new();
    knowledge.record(c("A1"), Outcome::Miss).unwrap();
    knowledge.record(c("E5"), Outcome::Hit).unwrap();
    for seed in 0..20 {
        let shot = by_name("hunt", seed).unwrap().next_shot(&knowledge);
        assert!(c("E5").neighbors().any(|n| n == shot), "{shot} is not next to E5");
    }
}

#[test]
fn parity_hunting_stays_on_even_cells() {
    let mut knowledge = Knowledge::new();
    for seed in 0..30 {
        let shot = by_name("hunt-parity", seed).unwrap().next_shot(&knowledge);
        assert_eq!((shot.row() + shot.col()) % 2, 0);
        if seed < 5 {
            knowledge.record(shot, Outcome::Miss).ok();
        }
    }
}

/// The next shot of `density` after these answers.
fn density_shot(history: &[(&str, Outcome)]) -> Cell {
    let history: Vec<(Cell, Outcome)> = history.iter().map(|&(at, outcome)| (c(at), outcome)).collect();
    let knowledge = Knowledge::from_history(&history).unwrap();
    by_name("density", 0).unwrap().next_shot(&knowledge)
}

#[test]
fn density_is_much_better_than_parity_hunting() {
    let parity = bench::run("hunt-parity", SeedSet::A, 1000, 2).unwrap();
    let density = bench::run("density", SeedSet::A, 1000, 2).unwrap();
    let (mean, se) = paired_difference(&parity.shots, &density.shots);
    assert!(mean + 5.0 * se < -10.0, "{mean} +- {se}");
}

#[test]
fn density_starts_in_the_middle_and_finishes_a_found_ship() {
    let first = density_shot(&[]);
    assert!((4..=5).contains(&first.row()) && (4..=5).contains(&first.col()), "{first}");
    let next = density_shot(&[("B2", Outcome::Hit)]);
    assert!(c("B2").neighbors().any(|n| n == next), "{next}");
    // Two hits in a line: go on along the line.
    let next = density_shot(&[("E5", Outcome::Hit), ("F5", Outcome::Hit)]);
    assert!([c("D5"), c("G5")].contains(&next), "{next}");
}

#[test]
fn density_leaves_a_sunk_ship_alone() {
    let ship = [("E5", Outcome::Hit), ("F5", Outcome::Hit), ("G5", Outcome::Sunk(ShipKind::Cruiser))];
    let next = density_shot(&ship);
    assert!(ship.iter().all(|(at, _)| c(at).neighbors().all(|n| n != next)), "{next}");
}

#[test]
fn density_finds_the_hits_that_a_sunk_ship_leaves_open() {
    // The destroyer is F5-G5, so E5 belongs to another ship.
    let sunk = Outcome::Sunk(ShipKind::Destroyer);
    let next = density_shot(&[("E5", Outcome::Hit), ("F5", Outcome::Hit), ("G5", sunk)]);
    assert!([c("D5"), c("E4"), c("E6")].contains(&next), "{next}");
    // F5 was hit after the destroyer sank at E5, so the destroyer is D5-E5.
    let next = density_shot(&[("D5", Outcome::Hit), ("E5", sunk), ("F5", Outcome::Hit)]);
    assert!([c("G5"), c("F4"), c("F6")].contains(&next), "{next}");
    // The mirror case: F5 was hit before the destroyer sank at E5, and D5
    // after. The destroyer is E5-F5, so D5 is open. Without the rule "a sunk
    // ship lies on cells hit before its sinking shot" this would be unclear.
    let next = density_shot(&[("F5", Outcome::Hit), ("E5", sunk), ("D5", Outcome::Hit)]);
    assert!([c("C5"), c("D4"), c("D6")].contains(&next), "{next}");
    // Unclear: the destroyer is D5-E5 or E4-E5. The other hit is still open.
    let next = density_shot(&[("D5", Outcome::Hit), ("E4", Outcome::Hit), ("E5", sunk)]);
    assert!(["D5", "E4"].iter().any(|at| c(at).neighbors().any(|n| n == next)), "{next}");
}

/// The share of the layouts that cover each cell, by plain nested loops over
/// all placements. Each layout replays the whole history. For late positions.
fn brute_force_chances(k: &Knowledge, weights: &[Vec<f64>; 5]) -> Option<[f64; 100]> {
    struct Search<'a> {
        k: &'a Knowledge,
        lists: Vec<Vec<(u128, f64)>>,
        ships: Vec<u128>,
        total: f64,
        cells: [f64; 100],
    }
    impl Search<'_> {
        fn agrees(&self) -> bool {
            let mut shot = 0u128;
            self.k.history().iter().all(|&(cell, outcome)| {
                shot |= cell.bit();
                outcome
                    == match self.ships.iter().position(|m| m & cell.bit() != 0) {
                        None => Outcome::Miss,
                        Some(s) if self.ships[s] & !shot == 0 => Outcome::Sunk(FLEET[s]),
                        Some(_) => Outcome::Hit,
                    }
            })
        }
        fn go(&mut self, used: u128, weight: f64) {
            if self.ships.len() == 5 {
                if self.agrees() {
                    self.total += weight;
                    (0..100).filter(|c| used >> c & 1 == 1).for_each(|c| self.cells[c] += weight);
                }
                return;
            }
            for (mask, w) in self.lists[self.ships.len()].clone() {
                if mask & used == 0 {
                    self.ships.push(mask);
                    self.go(used | mask, weight * w);
                    self.ships.pop();
                }
            }
        }
    }
    let list = |kind: ShipKind| {
        let all = placements(10, 10, kind.len()).into_iter().zip(weights[kind.index()].iter().copied());
        all.filter(|(m, _)| m & k.miss_mask() == 0 && (!k.is_sunk(kind) || m & !k.hit_mask() == 0)).collect()
    };
    let mut search = Search { k, lists: FLEET.map(list).to_vec(), ships: Vec::new(), total: 0.0, cells: [0.0; 100] };
    if search.lists.iter().map(|l| l.len() as f64).product::<f64>() > 3e4 {
        return None;
    }
    search.go(0, 1.0);
    Some(search.cells.map(|c| c / search.total))
}

#[test]
fn posterior_counts_the_same_layouts_as_brute_force() {
    let ones = FLEET.map(|kind| vec![1.0; placements(10, 10, kind.len()).len()]);
    let uneven = FLEET.map(|kind| (0..placements(10, 10, kind.len()).len()).map(|i| 1.0 + (i % 5) as f64).collect());
    let mut checked = 0;
    for seed in 0..60 {
        let (_, history) = play_solo_traced(by_name("hunt", seed).unwrap().as_mut(), fleet(seed));
        for weights in [&ones, &uneven] {
            let posterior = Posterior::with_weights(weights.clone());
            for n in (0..history.len()).step_by(3) {
                let k = Knowledge::from_history(&history[..n]).unwrap();
                let Some(expected) = brute_force_chances(&k, weights) else { continue };
                let chances = posterior.chances(&k).unwrap();
                for (a, b) in chances.iter().zip(&expected) {
                    assert!((a - b).abs() < 1e-9, "seed {seed}, {n} shots: {a} against {b}");
                }
                if weights == &ones {
                    assert_eq!(Posterior::new().chances(&k).unwrap(), chances);
                }
                checked += 1;
            }
        }
    }
    assert!(checked > 200, "only {checked} positions checked");
}

#[test]
fn posterior_knows_the_empty_board() {
    // From 20 million random layouts (`battleship heatmap`): a corner holds a
    // ship in 8.00% of them, a cell in the middle in 21.36%.
    let chances = Posterior::new().chances(&Knowledge::new()).unwrap();
    assert!((chances[c("A1").index()] - 0.0800).abs() < 0.006, "{}", chances[c("A1").index()]);
    assert!((chances[c("E5").index()] - 0.2136).abs() < 0.006, "{}", chances[c("E5").index()]);
    assert!((chances.iter().sum::<f64>() - 17.0).abs() < 1e-6);
}

#[test]
fn some_layout_fits_every_real_position() {
    for seed in 0..100 {
        let (_, history) = play_solo_traced(by_name("hunt", seed).unwrap().as_mut(), fleet(seed));
        for n in 0..=history.len() {
            assert!(some_layout_fits(&Knowledge::from_history(&history[..n]).unwrap()), "seed {seed}, {n} shots");
        }
    }
}

#[test]
fn a_mistyped_answer_is_noticed_and_still_gets_a_legal_shot() {
    // A hit with a miss on every side cannot be a ship.
    let mut history = vec![(c("E5"), Outcome::Hit)];
    history.extend(c("E5").neighbors().map(|n| (n, Outcome::Miss)));
    let k = Knowledge::from_history(&history).unwrap();
    assert!(!some_layout_fits(&k));
    assert_eq!(Posterior::new().chances(&k), None);
    for entry in STRATEGIES {
        assert!(!k.is_shot((entry.build)(1).next_shot(&k)), "{}", entry.name);
    }
    // Random answers, as long as the knowledge takes them.
    use rand::Rng;
    let mut rng = StdRng::seed_from_u64(7);
    let (mut fit, mut unfit) = (0, 0);
    let mut shooter = Posterior::new();
    for _ in 0..150 {
        let mut k = Knowledge::new();
        let hit_chance = rng.gen_range(0.05..0.6);
        for _ in 0..rng.gen_range(1..90) {
            let cell = Cell::all().nth(rng.gen_range(0..100)).unwrap();
            let outcome = match rng.gen_bool(hit_chance) {
                false => Outcome::Miss,
                true if rng.gen_bool(0.5) => Outcome::Hit,
                true => Outcome::Sunk(FLEET[rng.gen_range(0..5)]),
            };
            k.record(cell, outcome).ok();
        }
        assert!(!k.is_shot(shooter.next_shot(&k)));
        assert_eq!(some_layout_fits(&k), shooter.chances(&k).is_some());
        if some_layout_fits(&k) { fit += 1 } else { unfit += 1 }
    }
    assert!(fit > 20 && unfit > 20, "{fit} fit, {unfit} do not");
}

/// A strategy that breaks the rules: it always shoots A1.
struct Stubborn;
impl Shooter for Stubborn {
    fn next_shot(&mut self, _: &Knowledge) -> Cell {
        Cell::parse("A1").unwrap()
    }
}

#[test]
fn the_arena_counts_illegal_shots() {
    let record = play_solo(&mut Stubborn, fleet(5));
    assert!(record.illegal > 0);
    assert_eq!(record.illegal, record.shots - 1);
}

#[test]
fn the_benchmark_repeats_exactly_and_does_not_depend_on_threads() {
    for entry in STRATEGIES {
        let a = bench::run(entry.name, SeedSet::A, 300, 1).unwrap();
        let b = bench::run(entry.name, SeedSet::A, 300, 3).unwrap();
        assert_eq!(a.shots, b.shots, "{}", entry.name);
        assert_eq!(a.illegal, 0);
    }
    // The two seed sets hold different boards.
    assert_ne!(SeedSet::A.fleet(0), SeedSet::B.fleet(0));
    assert_eq!(SeedSet::A.fleet(7), SeedSet::A.fleet(7));
}

#[test]
fn a_full_game_agrees_with_the_shot_counts() {
    // `first` shoots at `layout_b`, `second` at `layout_a`. The one who needs
    // fewer shots wins, and the first player wins when both need the same.
    for seed in 0..300u64 {
        let (layout_a, layout_b) = (fleet(seed), fleet(seed + 1000));
        let solo_a = play_solo(by_name("hunt", seed).unwrap().as_mut(), layout_b.clone()).shots;
        let solo_b = play_solo(by_name("hunt-parity", seed).unwrap().as_mut(), layout_a.clone()).shots;
        let game = play_match(
            by_name("hunt", seed).unwrap().as_mut(),
            layout_a,
            by_name("hunt-parity", seed).unwrap().as_mut(),
            layout_b,
        );
        let expected = if solo_a <= solo_b { Player::First } else { Player::Second };
        assert_eq!(game.winner, expected, "seed {seed}: {solo_a} against {solo_b} shots");
        // The game stops at once: the loser has not finished.
        match game.winner {
            Player::First => assert_eq!((game.first.shots, game.second.shots), (solo_a, solo_a - 1)),
            Player::Second => assert_eq!((game.first.shots, game.second.shots), (solo_b, solo_b)),
        }
    }
}

#[test]
fn the_win_rate_of_the_benchmark_agrees_with_played_games() {
    // Play the pairing of `win_rate` shot by shot, each pair in both orders.
    let n = 200;
    let (hunt, parity) = ("hunt", "hunt-parity");
    let a = bench::run(hunt, SeedSet::A, n, 2).unwrap();
    let b = bench::run(parity, SeedSet::A, n, 2).unwrap();
    let mut points = 0.0;
    for i in 0..n {
        let j = (i + 1) % n;
        let shooter = |name: &str, game: usize| by_name(name, bench::strategy_seed(SeedSet::A, game, name)).unwrap();
        // `hunt` shoots at fleet i, `hunt-parity` at fleet j.
        let (target_of_a, target_of_b) = (SeedSet::A.fleet(i), SeedSet::A.fleet(j));
        let first = play_match(shooter(hunt, i).as_mut(), target_of_b.clone(), shooter(parity, j).as_mut(), target_of_a.clone());
        let second = play_match(shooter(parity, j).as_mut(), target_of_a, shooter(hunt, i).as_mut(), target_of_b);
        points += 0.5 * f64::from(first.winner == Player::First);
        points += 0.5 * f64::from(second.winner == Player::Second);
    }
    let (rate, se) = win_rate(&a.shots, &b.shots);
    assert!((rate - points / n as f64).abs() < 1e-9, "{rate} against {}", points / n as f64);
    assert!(se > 0.0 && se < 0.05);
}

#[test]
fn statistics_are_right_on_a_small_example() {
    let s = strength(&[20, 30, 40, 50, 60]);
    assert_eq!((s.mean, s.median, s.p95, s.max), (40.0, 40.0, 60.0, 60));
    assert_eq!(s.worst5_mean, 60.0);
    let twenty: Vec<usize> = (1..=20).collect();
    let s = strength(&twenty);
    assert_eq!((s.median, s.p95, s.worst5_mean), (10.0, 19.0, 20.0));
    assert_eq!(win_rate(&[10, 20, 30, 40], &[20, 20, 20, 20]).0, (1.0 + 0.5) / 4.0);
    // Each player has its own fleet: game i of the first against game i + 1 of the second.
    assert_eq!(win_rate(&[10, 30], &[20, 5]).0, 0.0);
    assert_eq!(win_rate(&[10, 30], &[30, 20]).0, 0.75);
    let (mean, se) = paired_difference(&[10, 20, 30], &[12, 22, 32]);
    assert_eq!((mean, se), (2.0, 0.0));
}

#[test]
fn knowledge_refuses_answers_that_cannot_be_true() {
    let mut k = Knowledge::new();
    k.record(c("A1"), Outcome::Hit).unwrap();
    assert_eq!(k.record(c("A1"), Outcome::Miss), Err(KnowledgeError::AlreadyShot(c("A1"))));
    // A destroyer sunk at C3 needs a hit next to C3.
    assert_eq!(k.record(c("C3"), Outcome::Sunk(ShipKind::Destroyer)), Err(KnowledgeError::Impossible));
    k.record(c("B1"), Outcome::Sunk(ShipKind::Destroyer)).unwrap();
    assert_eq!(
        k.record(c("C1"), Outcome::Sunk(ShipKind::Destroyer)),
        Err(KnowledgeError::AlreadySunk(ShipKind::Destroyer))
    );
    // A refused answer changes nothing, and undo takes the last shot back.
    assert_eq!(k.shots_fired(), 2);
    assert_eq!(k.undo(), Some((c("B1"), Outcome::Sunk(ShipKind::Destroyer))));
    assert!(!k.is_sunk(ShipKind::Destroyer) && !k.is_shot(c("B1")) && k.hit_count() == 1);
}

#[test]
fn knowledge_accepts_every_real_game_and_refuses_too_many_hits() {
    for seed in 0..200 {
        let layout = fleet(seed);
        let (_, history) = play_solo_traced(by_name("hunt", seed).unwrap().as_mut(), layout);
        let k = Knowledge::from_history(&history).unwrap();
        assert!(k.all_sunk());
        assert_eq!(k.hit_count(), 17);
        assert_eq!(k.hit_mask() | k.miss_mask(), k.shot_mask());
    }
    // 16 plain hits cannot be followed by a 17th plain hit: one ship must sink.
    use Orientation::Horizontal as H;
    let rows = ["A1", "A2", "A3", "A4", "A5"];
    let kinds = [ShipKind::Carrier, ShipKind::Battleship, ShipKind::Cruiser, ShipKind::Submarine, ShipKind::Destroyer];
    let ships: Vec<Placement> = kinds
        .iter()
        .zip(rows)
        .map(|(&kind, at)| Placement { kind, origin: c(at), orientation: H })
        .collect();
    let layout = Fleet::new(&ships).unwrap();
    let mut board = TargetBoard::new(layout.clone());
    let mut k = Knowledge::new();
    let occupied = layout.occupied();
    let cells: Vec<Cell> = Cell::all().filter(|x| occupied & x.bit() != 0).collect();
    for &cell in &cells[..16] {
        let outcome = board.fire(cell).unwrap();
        k.record(cell, outcome).unwrap();
    }
    assert_eq!(k.record(cells[16], Outcome::Hit), Err(KnowledgeError::Impossible));
    assert_eq!(k.record(cells[16], board.fire(cells[16]).unwrap()), Ok(()));
    // After the last ship sank there is no 18th hit.
    assert_eq!(k.record(c("J10"), Outcome::Hit), Err(KnowledgeError::GameOver));

    // Two sunk ships need five hits. Three are not enough.
    let mut k = Knowledge::new();
    k.record(c("A1"), Outcome::Hit).unwrap();
    k.record(c("B1"), Outcome::Sunk(ShipKind::Destroyer)).unwrap();
    assert_eq!(k.record(c("C1"), Outcome::Sunk(ShipKind::Cruiser)), Err(KnowledgeError::Impossible));
}

#[test]
fn playout_never_loses_to_density_when_it_knows_every_layout() {
    // Late in a game all fitting layouts are played, so the choice cannot be
    // worse than the one of `density` when `density` plays on. The same
    // position gives the same shot.
    let settings = PlayoutSettings::parse("when=exact:from=0").unwrap();
    let (mut other, mut saved) = (0, 0.0);
    for seed in 0..40 {
        let (_, history) = play_solo_traced(&mut Playout::new(settings), fleet(seed));
        for n in 0..history.len() {
            let k = Knowledge::from_history(&history[..n]).unwrap();
            assert_eq!(Playout::new(settings).next_shot(&k), history[n].0, "seed {seed}, shot {n}");
            let plain = by_name("density", 0).unwrap().next_shot(&k);
            if plain != history[n].0 {
                let (mean, se) = shots_saved(&k, plain, history[n].0, 60_000, seed);
                assert_eq!(se, 0.0, "not every layout was played");
                assert!(mean > 0.0, "seed {seed}, shot {n}: {mean}");
                other += 1;
                saved += mean;
            }
        }
    }
    println!("{other} other cells, {saved:.2} shots saved in 40 games");
    assert!(other > 5);
}

#[test]
fn posterior_opens_on_an_odd_cell_in_the_middle() {
    // On an empty board the shares are drawn, so the cells near the middle
    // tie within the tie width. The tie rule takes one with an odd
    // row + column. The same position always gives the same shot.
    let mut shooter = battleship::strategy::by_name("posterior", 1).unwrap();
    let first = shooter.next_shot(&Knowledge::new());
    assert_eq!((first.row() + first.col()) % 2, 1, "{first}");
    assert!((3..7).contains(&first.row()) && (3..7).contains(&first.col()), "{first}");
    assert_eq!(first, battleship::strategy::by_name("posterior", 2).unwrap().next_shot(&Knowledge::new()));
}
