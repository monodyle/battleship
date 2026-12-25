//! Placing the bot's ships with a memory of the opponent's search.

use battleship::arena::{play_solo, play_solo_traced};
use battleship::engine::{Cell, Fleet, Outcome, CELLS};
use battleship::hiding::{pattern, Hiding, Score};
use battleship::learnbench::{decide, mean_se, play_series};
use battleship::learner::{LearnConfig, Learner};
use battleship::memory::Memory;
use battleship::opponent::{Opponent, KINDS};
use battleship::strategy::{Knowledge, Mixing, Shooter};
use rand::rngs::StdRng;
use rand::seq::SliceRandom;
use rand::{Rng, SeedableRng};

const SHOTS_ONLY: LearnConfig = LearnConfig { use_layouts: false, ..LearnConfig::ON };

/// A learner after `games` games against this opponent, as in the benchmark:
/// it sees the shots until the game is decided. Calls `each` after every game.
fn after(kind: &str, personality: u64, games: usize, config: LearnConfig, mut each: impl FnMut(usize, &Learner)) -> Learner {
    let opponent = Opponent::new(kind, personality).unwrap();
    let mut rng = StdRng::seed_from_u64(personality);
    let mut learner = Learner::new(Memory::new(), config);
    for game in 0..games {
        let theirs = opponent.place(game, &mut rng);
        let ours = learner.place(&mut rng);
        let (bot, _) = play_solo_traced(learner.shooter(1).as_mut(), theirs.clone());
        let (opp, shots) = play_solo_traced(opponent.shooter(personality * 1000 + game as u64).as_mut(), ours);
        let (_, seen) = decide(bot.shots, opp.shots, game % 2 == 0);
        learner.observe(&theirs, &shots[..seen]);
        each(game + 1, &learner);
    }
    learner
}

/// A player without a habit that the benchmark does not have: a new random
/// order in every game, either over the whole board or always with the same
/// colour first. Shoots around open hits.
struct Noise {
    order: Vec<Cell>,
}

impl Noise {
    fn new(same_colour_first: bool, rng: &mut StdRng) -> Noise {
        let mut order: Vec<Cell> = Cell::all().collect();
        order.shuffle(rng);
        if same_colour_first {
            order.sort_by_key(|c| (c.row() + c.col()) % 2);
        }
        Noise { order }
    }
}

impl Shooter for Noise {
    fn next_shot(&mut self, knowledge: &Knowledge) -> Cell {
        let hits: Vec<Cell> = knowledge.history().iter().filter(|(_, o)| o.is_hit()).map(|(c, _)| *c).collect();
        let sunk = knowledge.history().iter().rev().take(1).any(|(_, o)| matches!(o, Outcome::Sunk(_)));
        let near = hits.last().filter(|_| !sunk).and_then(|c| c.neighbors().find(|n| !knowledge.is_shot(*n)));
        near.or_else(|| self.order.iter().copied().find(|c| !knowledge.is_shot(*c))).unwrap()
    }
}

/// The highest `pattern` in 50 games against a [`Noise`] player. With
/// `whole_games` the bot sees every shot up to the last one.
fn highest_noise(seed: u64, same_colour_first: bool, whole_games: bool, keep: f64) -> f64 {
    let mut rng = StdRng::seed_from_u64(seed);
    let mut memory = Memory::new();
    let mut highest = 0.0f64;
    for _ in 0..50 {
        let mut shooter = Noise::new(same_colour_first, &mut rng);
        let (_, shots) = play_solo_traced(&mut shooter, Fleet::random(&mut rng));
        let seen = if whole_games { shots.len() } else { shots.len().min(rng.gen_range(30..=58)) };
        memory.fade(keep);
        memory.record_shots(&shots[..seen]);
        highest = highest.max(pattern(&memory));
    }
    highest
}

/// `cargo test --release --test placement noise_numbers -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn noise_numbers() {
    for same_colour_first in [false, true] {
        for whole_games in [false, true] {
            for keep in [0.98, 1.0] {
                let mut v = parallel(1000, |p| highest_noise(p as u64, same_colour_first, whole_games, keep));
                v.sort_by(f64::total_cmp);
                let over = |gate: f64| v.iter().filter(|x| **x >= gate).count();
                println!(
                    "same colour first {same_colour_first:<5} whole games {whole_games:<5} keep {keep}: highest of 50 games: median {:.0} p99 {:.0} max {:.0}; series over 400: {}, 500: {}, 600: {}, 700: {} of 1000",
                    v[500], v[990], v[999], over(400.0), over(500.0), over(600.0), over(700.0)
                );
            }
        }
    }
}

/// How much of the gain is the memory of this opponent, and how much is a
/// kind of layout that is hard for everybody: the same placement with the
/// memory of another opponent.
/// `cargo test --release --test placement memory_or_shape -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn memory_or_shape() {
    for (kind, other) in [("scanner", "scanner"), ("density", "scanner"), ("none", "scanner"), ("none", "density")] {
        let rows = parallel(800, |p| {
            let p = p as u64;
            let own = after(kind, p, 30, SHOTS_ONLY, |_, _| ());
            let wrong = after(other, p + 5000, 30, SHOTS_ONLY, |_, _| ());
            let plain = Learner::new(Memory::new(), SHOTS_ONLY);
            let opponent = Opponent::new(kind, p).unwrap();
            [&plain, &wrong, &own].map(|learner| {
                let mut rng = StdRng::seed_from_u64(p + 31_000);
                (0..25).map(|g| play_solo(opponent.shooter(p * 100 + g).as_mut(), learner.place(&mut rng)).shots as f64).sum::<f64>() / 25.0
            })
        });
        let gain = |i: usize| mean_se(&rows.iter().map(|r| r[i] - r[0]).collect::<Vec<_>>());
        let ((wrong, wrong_se), (own, own_se)) = (gain(1), gain(2));
        println!("{kind:<8} gain with its own memory {own:+.2} +-{own_se:.2}, with the memory of another {other} {wrong:+.2} +-{wrong_se:.2}");
    }
}

/// Runs `job` for 0..n on 4 threads and returns the results in order.
fn parallel<T: Send>(n: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut out: Vec<(usize, T)> = std::thread::scope(|scope| {
        let job = &job;
        let handles: Vec<_> =
            (0..4).map(|t| scope.spawn(move || (t..n).step_by(4).map(|i| (i, job(i))).collect::<Vec<_>>())).collect();
        handles.into_iter().flat_map(|h| h.join().unwrap()).collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, v)| v).collect()
}

#[test]
fn every_placed_fleet_is_legal() {
    for kind in KINDS {
        for personality in 0..4 {
            let learner = after(kind.name, personality, 40, LearnConfig::ON, |_, _| ());
            let mut rng = StdRng::seed_from_u64(personality);
            for _ in 0..100 {
                let fleet = learner.place(&mut rng);
                assert_eq!(Fleet::new(fleet.placements()), Ok(fleet.clone()), "{}", kind.name);
                assert_eq!(fleet.occupied().count_ones(), 17);
            }
        }
    }
}

/// The test `against_a_scanner_the_ships_lie_late_in_its_order` over 400
/// scanners, with the fixed and with the default shooter.
/// `cargo test --release --test placement scanner_numbers -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn scanner_numbers() {
    for text in ["fixed", "default"] {
        let config = LearnConfig { mixing: Mixing::parse(text).unwrap(), ..LearnConfig::ON };
        let rows = parallel(400, |p| {
            let personality = p as u64;
            let opponent = Opponent::new("scanner", personality).unwrap();
            let mut seen = 0.0;
            let learner = after("scanner", personality, 30, config, |_, l| seen = pattern(&l.memory));
            let met = |fleet: &Fleet| -> usize {
                let at = |mask: u128| opponent.search_plan().iter().position(|c| mask & c.bit() != 0).unwrap();
                fleet.placements().iter().map(|p| at(p.mask().unwrap())).sum()
            };
            let mut rng = StdRng::seed_from_u64(personality);
            let (mut a, mut b) = (0, 0);
            for _ in 0..200 {
                a += met(&learner.place(&mut rng));
                b += met(&Fleet::random(&mut rng));
            }
            ((a as f64 - b as f64) / 1000.0, seen)
        });
        let gains: Vec<f64> = rows.iter().map(|r| r.0).collect();
        let (m, se) = mean_se(&gains);
        println!("{text}: ships met later by: first 20 scanners {:.3}, all 400 {m:.3} +-{se:.3}, min {:.2}, pattern {:.0}", mean_se(&gains[..20]).0, gains.iter().fold(9.0f64, |a, b| a.min(*b)), mean_se(&rows.iter().map(|r| r.1).collect::<Vec<_>>()).0);
    }
}

/// Asserts that this learner places like a bot without a memory, and leaves
/// the random numbers at the same point.
fn assert_places_as_before(learner: &Learner) {
    for seed in 0..100 {
        let (mut a, mut b) = (StdRng::seed_from_u64(seed), StdRng::seed_from_u64(seed));
        assert_eq!(learner.place(&mut a), Fleet::random(&mut b));
        assert_eq!(a.gen::<u64>(), b.gen::<u64>());
    }
}

#[test]
fn an_empty_or_unused_memory_places_as_before() {
    assert_places_as_before(&Learner::new(Memory::new(), LearnConfig::ON));
    let mut learner = after("scanner", 1, 40, LearnConfig::ON, |_, _| ());
    let mut rng = StdRng::seed_from_u64(1);
    let mut plain = StdRng::seed_from_u64(1);
    assert_ne!(learner.place(&mut rng), Fleet::random(&mut plain), "a clear habit is used");
    learner.config.use_shots = false;
    assert_places_as_before(&learner);
}

#[test]
fn a_search_without_a_pattern_places_as_before() {
    for kind in ["none", "edges", "switcher"] {
        for personality in 0..20 {
            after(kind, personality, 50, LearnConfig::ON, |games, learner| {
                assert!(pattern(&learner.memory) < Hiding::DEFAULT.gate, "{kind} {personality} after {games} games");
            });
        }
        assert_places_as_before(&after(kind, 1, 50, LearnConfig::ON, |_, _| ()));
    }
}

#[test]
fn against_a_scanner_the_ships_lie_late_in_its_order() {
    let mut gains = Vec::new();
    for personality in 0..20 {
        let opponent = Opponent::new("scanner", personality).unwrap();
        let learner = after("scanner", personality, 30, LearnConfig::ON, |_, _| ());
        // The place in the real order at which the scanner meets each ship.
        let met = |fleet: &Fleet| -> Vec<usize> {
            let at = |mask: u128| opponent.search_plan().iter().position(|c| mask & c.bit() != 0).unwrap();
            fleet.placements().iter().map(|p| at(p.mask().unwrap())).collect()
        };
        let mut rng = StdRng::seed_from_u64(personality);
        let (mut learned, mut uniform) = (0, 0);
        for _ in 0..200 {
            learned += met(&learner.place(&mut rng)).iter().sum::<usize>();
            uniform += met(&Fleet::random(&mut rng)).iter().sum::<usize>();
        }
        let (learned, uniform) = (learned as f64 / 1000.0, uniform as f64 / 1000.0);
        // Every single scanner meets the ships later.
        assert!(learned > uniform + 2.0, "personality {personality}: met at {learned}, uniform {uniform}");
        gains.push(learned - uniform);
    }
    gains.sort_by(f64::total_cmp);
    println!("ships met later by {gains:.1?} places");
    // Over 400 scanners the mean is 3.97 +-0.03; 20 scanners scatter around it.
    assert!(mean_se(&gains).0 > 3.5, "{gains:?}");
}

#[test]
fn the_bot_does_not_hide_in_the_same_cells_every_game() {
    for kind in ["scanner", "density"] {
        for personality in 0..5 {
            let share = highest_share(&after(kind, personality, 50, LearnConfig::ON, |_, _| ()), 500);
            assert!(share < 60.0, "{kind} {personality}: one cell holds a ship in {share}% of the layouts");
        }
    }
}

/// `cargo test --release --test placement speed_of_placing -- --ignored --nocapture --test-threads 1`
#[test]
#[ignore = "a measurement; run it alone on an idle machine"]
fn speed_of_placing() {
    let mut times = Vec::new();
    for kind in KINDS {
        for personality in 0..20 {
            let mut rng = StdRng::seed_from_u64(personality);
            after(kind.name, personality, 50, LearnConfig::ON, |_, learner| {
                for _ in 0..5 {
                    let start = std::time::Instant::now();
                    std::hint::black_box(learner.place(&mut rng));
                    times.push((start.elapsed(), pattern(&learner.memory) >= Hiding::DEFAULT.gate));
                }
            });
        }
    }
    times.sort();
    let used = times.iter().filter(|(_, used)| *used).count();
    let max = times[times.len() - 1].0;
    println!("{} layouts, {used} with the memory: median {:.1?} p95 {:.1?} max {max:.1?}", times.len(), times[times.len() / 2].0, times[times.len() * 95 / 100].0);
    assert!(max < std::time::Duration::from_millis(100));
}

/// `cargo test --release --test placement pattern_numbers -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn pattern_numbers() {
    for kind in ["none", "edges", "scanner", "density"] {
        let runs = parallel(400, |p| {
            let mut numbers = Vec::new();
            after(kind, p as u64, 50, SHOTS_ONLY, |_, l| numbers.push(pattern(&l.memory)));
            numbers
        });
        for n in [1, 2, 3, 4, 5, 6, 8, 10, 15, 25, 50] {
            let mut v: Vec<f64> = runs.iter().map(|r| r[n - 1]).collect();
            v.sort_by(f64::total_cmp);
            println!("{kind:<8} games {n:>2}: min {:>6.0} median {:>6.0} p99 {:>6.0} max {:>6.0}", v[0], v[200], v[396], v[399]);
        }
    }
}

/// The highest share of layouts in which one cell holds a ship, in percent,
/// over `n` layouts for one memory. Uniform layouts give about 22 to 24: the
/// true share is 21, and the highest of 100 counts is a little above it.
fn highest_share(learner: &Learner, n: u32) -> f64 {
    let mut rng = StdRng::seed_from_u64(77);
    let mut count = [0u32; CELLS];
    for _ in 0..n {
        let fleet = learner.place(&mut rng);
        Cell::all().filter(|c| fleet.occupied() & c.bit() != 0).for_each(|c| count[c.index()] += 1);
    }
    100.0 * *count.iter().max().unwrap() as f64 / n as f64
}

/// Shots that a learning opponent needs who has seen 50 layouts of the bot
/// and shoots with the bot's own weighted shooter. Uniform layouts give about
/// 44.3. This is how much the placement gives away.
fn mirror_shots(learner: &Learner, seed: u64) -> f64 {
    let mut rng = StdRng::seed_from_u64(7800 + seed);
    let mut mirror = Learner::new(Memory::new(), LearnConfig::ON);
    (0..50).for_each(|_| mirror.memory.record_layout(&learner.place(&mut rng)));
    (0..100).map(|_| play_solo(mirror.shooter(1).as_mut(), learner.place(&mut rng)).shots as f64).sum::<f64>() / 100.0
}

/// Compares settings on the seeds of set A of `battleship learn`.
fn compare(series: usize, kinds: &[&str], variants: &[(&str, Hiding, f64)]) {
    const SET_A: u64 = 0x1EA2_A000;
    for kind in kinds {
        let off = parallel(series, |s| play_series(kind, SET_A, s, 50, LearnConfig::OFF).unwrap());
        for &(name, hiding, keep) in variants {
            let config = LearnConfig { hiding, keep, ..SHOTS_ONLY };
            let on = parallel(series, |s| play_series(kind, SET_A, s, 50, config).unwrap());
            let gain = |from: usize| {
                let mean = |v: &[usize]| v[from..].iter().sum::<usize>() as f64 / (50 - from) as f64;
                let gains: Vec<f64> =
                    off.iter().zip(&on).map(|(a, b)| mean(&b.opponent_shots) - mean(&a.opponent_shots)).collect();
                mean_se(&gains)
            };
            let wins = |v: &[f64]| 100.0 * v.iter().sum::<f64>() / v.len() as f64;
            let win_gains: Vec<f64> = off.iter().zip(&on).map(|(a, b)| wins(&b.wins) - wins(&a.wins)).collect();
            let shares = parallel(24, |p| highest_share(&after(kind, p as u64, 50, config, |_, _| ()), 500));
            let mirror = parallel(24, |p| mirror_shots(&after(kind, p as u64, 50, config, |_, _| ()), p as u64));
            let ((all, all_se), (late, late_se), (win, win_se)) = (gain(0), gain(25), mean_se(&win_gains));
            println!(
                "{kind:<8} {name:<22} gain {all:>+6.2} +-{all_se:.2}  games 26-50 {late:>+6.2} +-{late_se:.2}  wins {win:>+5.1} +-{win_se:.1}  highest share: mean {:.0}% max {:.0}%  mirror {:.1}",
                mean_se(&shares).0,
                shares.iter().fold(0.0f64, |m, s| m.max(*s)),
                mean_se(&mirror).0,
            );
        }
    }
}

/// `cargo test --release --test placement compare_scores -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn compare_scores() {
    let of = |name, score, draws| (name, Hiding { draws, score, jitter: 0.0, gate: 700.0 }, 0.98);
    let variants = [
        of("cells 5", Score::Cells, 5),
        of("cells 20", Score::Cells, 20),
        of("cells 100", Score::Cells, 100),
        of("ships 5", Score::Ships, 5),
        of("ships 20", Score::Ships, 20),
        of("ships 100", Score::Ships, 100),
        of("last 5", Score::Last, 5),
        of("last 20", Score::Last, 20),
        of("last 100", Score::Last, 100),
        of("replay 5", Score::Replay, 5),
        of("replay 20", Score::Replay, 20),
        of("replay 100", Score::Replay, 100),
    ];
    compare(100, &["scanner", "density"], &variants);
}

/// `cargo test --release --test placement compare_jitter -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn compare_jitter() {
    let of = |name, draws, jitter| (name, Hiding { draws, jitter, score: Score::ReplayAny, gate: 700.0 }, 0.98);
    let variants = [
        of("draws 1 (uniform)", 1, 0.0),
        of("draws 5 jitter 0", 5, 0.0),
        of("draws 10 jitter 0", 10, 0.0),
        of("draws 20 jitter 0", 20, 0.0),
        of("draws 20 jitter 3", 20, 3.0),
        of("draws 20 jitter 5", 20, 5.0),
        of("draws 20 jitter 10", 20, 10.0),
        of("draws 50 jitter 3", 50, 3.0),
        of("draws 50 jitter 5", 50, 5.0),
        of("draws 50 jitter 10", 50, 10.0),
        of("draws 200 jitter 5", 200, 5.0),
        of("draws 200 jitter 10", 200, 10.0),
        of("draws 200 jitter 20", 200, 20.0),
    ];
    compare(100, &["scanner", "density"], &variants);
}

/// `cargo test --release --test placement compare_keep_and_gate -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn compare_keep_and_gate() {
    let of = |name, keep, gate| (name, Hiding { gate, ..Hiding::DEFAULT }, keep);
    let variants = [
        of("keep 1.00 gate 700", 1.0, 700.0),
        of("keep 0.98 gate 700", 0.98, 700.0),
        of("keep 0.95 gate 700", 0.95, 700.0),
        of("keep 0.90 gate 700", 0.90, 700.0),
        of("keep 0.98 gate 0", 0.98, 0.0),
        of("keep 0.98 gate 400", 0.98, 400.0),
        of("keep 0.98 gate 500", 0.98, 500.0),
        of("keep 0.98 gate 1000", 0.98, 1000.0),
    ];
    compare(200, &["scanner", "density", "none"], &variants);
}

/// Where the shots against `density` come from: layouts after 50 games
/// against it, and uniform layouts, shot at by `density` and by `none`.
/// `cargo test --release --test placement why_density -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn why_density() {
    let learned = after("density", 1, 50, SHOTS_ONLY, |_, _| ());
    let plain = Learner::new(Memory::new(), SHOTS_ONLY);
    for (name, learner) in [("uniform", &plain), ("learned", &learned)] {
        for shooter in ["density", "none"] {
            let rows = parallel(4000, |i| {
                let fleet = learner.place(&mut StdRng::seed_from_u64(9000 + i as u64));
                let opponent = Opponent::new(shooter, 1).unwrap();
                let (record, shots) = play_solo_traced(opponent.shooter(i as u64).as_mut(), fleet.clone());
                let met: Vec<usize> = fleet
                    .placements()
                    .iter()
                    .map(|p| 1 + shots.iter().position(|(c, _)| p.mask().unwrap() & c.bit() != 0).unwrap())
                    .collect();
                let border = |c: &Cell| c.row() == 0 || c.col() == 0 || c.row() == 9 || c.col() == 9;
                let on_border = Cell::all().filter(|c| fleet.occupied() & c.bit() != 0).filter(border).count();
                let last = *met.iter().max().unwrap();
                let last_ship = met.iter().position(|m| *m == last).unwrap();
                [
                    record.shots as f64,
                    *met.iter().min().unwrap() as f64,
                    last as f64,
                    on_border as f64,
                    f64::from(last_ship == 4),
                ]
            });
            let mean = |i: usize| mean_se(&rows.iter().map(|r| r[i]).collect::<Vec<_>>());
            let ((shots, se), first, last) = (mean(0), mean(1).0, mean(2).0);
            println!(
                "{name} layouts, {shooter:<8} shots {shots:.2} +-{se:.2}  first ship met at {first:.1}  last ship met at {last:.1}  border cells {:.1}  destroyer met last {:.0}%",
                mean(3).0,
                100.0 * mean(4).0
            );
        }
    }
}

/// Does the gain rest on knowing how the opponent follows a hit?
/// `cargo test --release --test placement compare_following -- --ignored --nocapture`
#[test]
#[ignore = "a measurement"]
fn compare_following() {
    let of = |name, score| (name, Hiding { score, ..Hiding::DEFAULT }, 0.98);
    let variants = [of("replay", Score::Replay), of("replay-any", Score::ReplayAny), of("ships", Score::Ships), of("cells", Score::Cells)];
    compare(400, &["scanner", "density"], &variants);
}
