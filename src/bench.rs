//! The benchmark: many games from fixed seeds, the same boards for every
//! strategy, and the numbers that say how strong and how fast each one is.

use crate::arena::play_solo;
use crate::engine::Fleet;
use crate::strategy::STRATEGIES;
use rand::rngs::StdRng;
use rand::SeedableRng;
use std::time::Duration;

/// A fixed list of boards. Changes are chosen on `A` and confirmed on `B`.
#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum SeedSet {
    A,
    B,
}

impl SeedSet {
    pub fn parse(text: &str) -> Option<SeedSet> {
        match text {
            "A" | "a" => Some(SeedSet::A),
            "B" | "b" => Some(SeedSet::B),
            _ => None,
        }
    }

    /// The seed of game `i` of this set.
    pub fn seed(self, game: usize) -> u64 {
        let base: u64 = match self {
            SeedSet::A => 0xA000_0000_0000,
            SeedSet::B => 0xB000_0000_0000,
        };
        base + game as u64
    }

    /// The hidden fleet of game `i`. Every strategy meets the same fleets.
    pub fn fleet(self, game: usize) -> Fleet {
        Fleet::random(&mut StdRng::seed_from_u64(self.seed(game)))
    }
}

/// The phases of a game, by shot number, for the speed numbers.
pub const PHASES: [(&str, usize, usize); 3] =
    [("shots 1-15", 1, 15), ("shots 16-40", 16, 40), ("shots 41+", 41, usize::MAX)];

/// The games of one strategy on one seed set.
#[derive(Clone, Debug)]
pub struct Run {
    pub name: String,
    /// Shots to sink the fleet, by game.
    pub shots: Vec<usize>,
    /// Shots that were not legal, over all games. Must be 0.
    pub illegal: usize,
    /// The time of every move, by phase.
    pub move_times: [Vec<Duration>; 3],
}

/// Plays `games` games of the set with one strategy, on `threads` threads.
pub fn run(name: &str, set: SeedSet, games: usize, threads: usize) -> Option<Run> {
    let entry = STRATEGIES.iter().find(|e| e.name == name)?;
    let threads = threads.clamp(1, games.max(1));
    let parts: Vec<Run> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    let mut part = Run {
                        name: name.to_string(),
                        shots: Vec::new(),
                        illegal: 0,
                        move_times: Default::default(),
                    };
                    // Thread t plays games t, t + threads, t + 2 * threads, ...
                    for game in (t..games).step_by(threads) {
                        // The strategy gets its own seed, not the seed of the board.
                        let mut shooter = (entry.build)(set.seed(game) ^ 0x5eed_5eed);
                        let record = play_solo(shooter.as_mut(), set.fleet(game));
                        part.shots.push(record.shots);
                        part.illegal += record.illegal;
                        for (i, time) in record.move_times.iter().enumerate() {
                            let phase = PHASES.iter().position(|p| i + 1 <= p.2).unwrap();
                            part.move_times[phase].push(*time);
                        }
                    }
                    part
                })
            })
            .collect();
        handles.into_iter().map(|h| h.join().expect("a benchmark thread panicked")).collect()
    });
    // Put the games back in order.
    let mut out = Run {
        name: name.to_string(),
        shots: vec![0; games],
        illegal: 0,
        move_times: Default::default(),
    };
    for (t, part) in parts.into_iter().enumerate() {
        for (k, shots) in part.shots.into_iter().enumerate() {
            out.shots[t + k * threads] = shots;
        }
        out.illegal += part.illegal;
        for (all, some) in out.move_times.iter_mut().zip(part.move_times) {
            all.extend(some);
        }
    }
    Some(out)
}

/// Summary numbers of a list of shot counts.
#[derive(Copy, Clone, Debug, PartialEq)]
pub struct Strength {
    pub games: usize,
    pub mean: f64,
    /// Standard error of the mean.
    pub se: f64,
    pub median: f64,
    /// The 95th percentile: 5% of the games took this many shots or more.
    pub p95: f64,
    /// The mean of the worst 5% of the games.
    pub worst5_mean: f64,
    pub max: usize,
}

pub fn strength(shots: &[usize]) -> Strength {
    let n = shots.len();
    assert!(n > 0, "no games");
    let mut sorted = shots.to_vec();
    sorted.sort_unstable();
    let mean = sorted.iter().sum::<usize>() as f64 / n as f64;
    let var = sorted.iter().map(|&s| (s as f64 - mean).powi(2)).sum::<f64>() / (n.max(2) - 1) as f64;
    let worst = &sorted[n - (n / 20).max(1)..];
    Strength {
        games: n,
        mean,
        se: (var / n as f64).sqrt(),
        median: percentile(&sorted, 0.5) as f64,
        p95: percentile(&sorted, 0.95) as f64,
        worst5_mean: worst.iter().sum::<usize>() as f64 / worst.len() as f64,
        max: sorted[n - 1],
    }
}

/// The `q` quantile of a sorted list, by the nearest-rank method.
pub fn percentile<T: Copy>(sorted: &[T], q: f64) -> T {
    let rank = ((q * sorted.len() as f64).ceil() as usize).clamp(1, sorted.len());
    sorted[rank - 1]
}

/// Game by game difference `b - a` on the same boards: mean and standard error.
/// A negative mean says that `b` needs fewer shots.
pub fn paired_difference(a: &[usize], b: &[usize]) -> (f64, f64) {
    assert_eq!(a.len(), b.len());
    let n = a.len() as f64;
    let diffs: Vec<f64> = a.iter().zip(b).map(|(&x, &y)| y as f64 - x as f64).collect();
    let mean = diffs.iter().sum::<f64>() / n;
    let var = diffs.iter().map(|d| (d - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, (var / n).sqrt())
}

/// The share of full games that `a` wins against `b` when both shoot at the
/// same layout in each game and take the first move in turn.
///
/// The shooters do not react to each other, so the full game is decided by
/// the two shot counts: fewer shots wins, and on equal counts the player who
/// moved first wins. `arena::play_match` plays it out shot by shot, and a
/// test checks that both agree.
pub fn win_rate(a: &[usize], b: &[usize]) -> f64 {
    assert_eq!(a.len(), b.len());
    let points: f64 = a
        .iter()
        .zip(b)
        .map(|(x, y)| match x.cmp(y) {
            std::cmp::Ordering::Less => 1.0,
            std::cmp::Ordering::Equal => 0.5,
            std::cmp::Ordering::Greater => 0.0,
        })
        .sum();
    points / a.len() as f64
}

/// Time of one move in milliseconds: median, 95th percentile, and slowest.
pub fn speed(times: &[Duration]) -> Option<(f64, f64, f64)> {
    if times.is_empty() {
        return None;
    }
    let mut ms: Vec<f64> = times.iter().map(|t| t.as_secs_f64() * 1e3).collect();
    ms.sort_by(|a, b| a.partial_cmp(b).unwrap());
    Some((percentile(&ms, 0.5), percentile(&ms, 0.95), ms[ms.len() - 1]))
}
