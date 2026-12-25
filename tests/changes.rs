//! Tests for opponents who change their placing habit.

use battleship::engine::layout::placements;
use battleship::engine::{Fleet, SIZE};
use battleship::habits::{placement_weights_with, trusted_games, CHANGE};
use battleship::memory::{Memory, RECENT};
use battleship::opponent::Opponent;
use rand::rngs::StdRng;
use rand::SeedableRng;

/// How much better the weights foretell this layout than no weights do, as a
/// logarithm summed over the ships.
fn log_score(memory: &Memory, change: f64, next: &Fleet) -> f64 {
    let Some(weights) = placement_weights_with(memory, change) else { return 0.0 };
    next.placements()
        .iter()
        .map(|p| {
            let masks = placements(SIZE, SIZE, p.kind.len());
            let at = masks.iter().position(|m| Some(*m) == p.mask()).expect("a legal place");
            weights[p.kind.index()][at].ln()
        })
        .sum()
}

/// Series of 25 games with one habit and then 25 with another, without
/// shooting: a quick look at what the weights know, with far less noise than
/// the shots. `cargo test --release --test changes -- --ignored --nocapture`.
/// Change 0 is the memory without a test for a change.
#[test]
#[ignore = "a measurement"]
fn log_scores_around_a_change() {
    let changes = [0.0, CHANGE];
    let series = 40;
    let pairs = [
        ("edges", "centre"),
        ("centre", "edges"),
        ("corner", "edges"),
        ("edges", "none"),
        ("none", "edges"),
        ("edges", "edges"),
        ("centre", "centre"),
        ("corner", "corner"),
        ("favourites", "favourites"),
        ("none", "none"),
    ];
    println!("mean log score by the first game of each block, then the games trusted after games 25, 28, 30, 35, 50");
    println!("{:<22} change | {}", "habits", [1, 6, 11, 16, 21, 26, 31, 36, 41, 46].map(|g| format!("{g:>7}")).join(""));
    for (first, later) in pairs {
        for &change in &changes {
            let one = |s: u64| {
                let mut rng = StdRng::seed_from_u64(77_000 + s);
                let (a, b) = (Opponent::new(first, s).unwrap(), Opponent::new(later, s).unwrap());
                let mut memory = Memory::new();
                let (mut scores, mut trusted) = ([0.0; 10], [0.0; 51]);
                for game in 0..50 {
                    let fleet = if game < 25 { a.place(0, &mut rng) } else { b.place(0, &mut rng) };
                    scores[game / 5] += log_score(&memory, change, &fleet) / 5.0;
                    memory.fade(0.98);
                    memory.record_layout(&fleet);
                    trusted[game + 1] = trusted_games(&memory, change);
                }
                (scores, trusted)
            };
            let one = &one;
            let results: Vec<([f64; 10], [f64; 51])> = std::thread::scope(|scope| {
                let threads: Vec<_> = (0..4).map(|t| scope.spawn(move || (t..series).step_by(4).map(one).collect::<Vec<_>>())).collect();
                threads.into_iter().flat_map(|t| t.join().unwrap()).collect()
            });
            let mean = |of: &dyn Fn(&([f64; 10], [f64; 51])) -> f64| results.iter().map(of).sum::<f64>() / series as f64;
            let scores: String = (0..10).map(|i| format!("{:>+7.2}", mean(&|r| r.0[i]))).collect();
            let trusted: String = [25, 28, 30, 35, 50].map(|g| format!("{:>6.1}", mean(&|r| r.1[g]))).join("");
            println!("{:<22} {change:<6} | {scores} | {trusted}", format!("{first} {later}"));
        }
    }
}

/// A memory of 25 games with the first habit and `later` games with the
/// second, faded as in play.
fn changed_memory(first: &str, second: &str, personality: u64, later: usize) -> Memory {
    let mut rng = StdRng::seed_from_u64(personality);
    let (a, b) = (Opponent::new(first, personality).unwrap(), Opponent::new(second, personality).unwrap());
    let mut memory = Memory::new();
    for game in 0..25 + later {
        memory.fade(0.98);
        memory.record_layout(&if game < 25 { &a } else { &b }.place(0, &mut rng));
    }
    memory
}

#[test]
fn a_change_of_habit_is_seen_and_a_steady_habit_is_not_forgotten() {
    let series = 40;
    let forgets = |first: &str, second: &str| {
        let forgot = |p: &u64| {
            let memory = changed_memory(first, second, *p, 15);
            trusted_games(&memory, CHANGE) < 0.8 * memory.layouts()
        };
        (0..series).filter(forgot).count()
    };
    for (first, second) in [("edges", "centre"), ("centre", "edges")] {
        assert!(forgets(first, second) >= 30, "{first} to {second}: {}", forgets(first, second));
    }
    for kind in ["none", "edges", "centre", "corner"] {
        assert!(forgets(kind, kind) <= 4, "{kind}: {}", forgets(kind, kind));
    }
    // After the change the weights fit the new habit better than all layouts do.
    let opponent = Opponent::new("centre", 0).unwrap();
    let mut rng = StdRng::seed_from_u64(99);
    let (mut with, mut without) = (0.0, 0.0);
    for p in 0..series {
        let memory = changed_memory("edges", "centre", p, 15);
        for _ in 0..5 {
            let next = opponent.place(0, &mut rng);
            with += log_score(&memory, CHANGE, &next);
            without += log_score(&memory, 0.0, &next);
        }
    }
    assert!(with > without + 0.1 * 5.0 * series as f64, "{with} {without}");
}

/// The memory as version 1 of the format wrote it.
fn version_1(memory: &Memory) -> String {
    let text = memory.to_text().replacen("battleship memory 2", "battleship memory 1", 1);
    text.lines().filter(|l| !l.starts_with("recent")).map(|l| format!("{l}\n")).collect()
}

#[test]
fn without_a_test_for_a_change_or_without_single_layouts_every_layout_counts() {
    let memory = changed_memory("edges", "centre", 1, 25);
    assert_eq!(trusted_games(&memory, 0.0), memory.layouts());
    // A version 1 file holds no single layouts: it is read as before.
    let old = Memory::from_text(&version_1(&memory)).unwrap();
    assert!(old.recent().is_empty());
    assert_eq!(trusted_games(&old, CHANGE), old.layouts());
    assert_eq!(placement_weights_with(&old, CHANGE), placement_weights_with(&memory, 0.0));
    // One layout is no change of habit, and an empty memory is no error.
    let mut one = Memory::new();
    assert_eq!(trusted_games(&one, CHANGE), 0.0);
    one.record_layout(&Fleet::random(&mut StdRng::seed_from_u64(1)));
    assert_eq!(trusted_games(&one, CHANGE), 1.0);
}

#[test]
fn an_old_memory_goes_on_with_new_games() {
    // An old file of an opponent on the border, who then moves to the middle.
    let mut memory = Memory::from_text(&version_1(&changed_memory("edges", "edges", 3, 0))).unwrap();
    let opponent = Opponent::new("centre", 3).unwrap();
    let mut rng = StdRng::seed_from_u64(3);
    for _ in 0..25 {
        memory.fade(0.98);
        memory.record_layout(&opponent.place(0, &mut rng));
        assert_eq!(Memory::from_text(&memory.to_text()).unwrap(), memory);
    }
    assert_eq!(memory.recent().len(), 25);
    // The old counts have no say any more, and they are still in the file.
    let new: f64 = memory.recent().iter().map(|g| g.weight).sum();
    assert!(trusted_games(&memory, CHANGE) <= new + 1e-6, "{} of {}", trusted_games(&memory, CHANGE), memory.layouts());
    assert!(memory.layouts() > new + 5.0);
}

#[test]
fn the_window_of_single_layouts_has_an_end() {
    let memory = changed_memory("edges", "centre", 2, 200);
    assert_eq!(memory.recent().len(), RECENT);
    assert!(memory.layouts() > memory.recent().iter().map(|g| g.weight).sum::<f64>());
    assert_eq!(Memory::from_text(&memory.to_text()).unwrap(), memory);
    assert!(placement_weights_with(&memory, CHANGE).is_some());
}

/// The time to make the weights with a full window, the slowest case:
/// `cargo test --release --test changes speed -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement; run it alone on an idle machine"]
fn speed_with_a_full_window() {
    let mut times = Vec::new();
    for (first, second) in [("none", "none"), ("edges", "centre"), ("corner", "edges"), ("favourites", "favourites")] {
        for personality in 0..50 {
            let memory = changed_memory(first, second, personality, 100);
            for _ in 0..5 {
                let start = std::time::Instant::now();
                std::hint::black_box(placement_weights_with(&memory, CHANGE));
                times.push(start.elapsed());
            }
        }
    }
    times.sort();
    let (p95, max) = (times[times.len() * 95 / 100], times[times.len() - 1]);
    println!("weights from {RECENT} single layouts: n {}  p95 {p95:.1?}  max {max:.1?}", times.len());
    assert!(max < std::time::Duration::from_millis(100));
}
