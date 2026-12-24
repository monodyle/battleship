//! The learning benchmark: series of games against opponents with habits.
//!
//! Each series is played twice from the same seeds, once by a bot that does
//! not use its memory and once by a bot that does. The opponent's layouts
//! and random choices are the same in both, so the difference is what the
//! memory is worth. The exception is the opponent `learner`: it reacts to
//! what our bot did in earlier games, so its layouts differ between the arms.

use crate::arena::play_solo_traced;
use crate::learner::{LearnConfig, Learner};
use crate::memory::Memory;
use crate::opponent::Opponent;
use rand::rngs::StdRng;
use rand::SeedableRng;

/// The result of one arm of one series.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SeriesResult {
    /// Shots the bot needed to sink the opponent's fleet, by game.
    pub bot_shots: Vec<usize>,
    /// Shots the opponent needed to sink the bot's fleet, by game.
    pub opponent_shots: Vec<usize>,
    /// 1 for a win of the bot, 0 for a loss, by game.
    pub wins: Vec<f64>,
    /// The ship cells of the opponent's layout, by game. Both arms of a
    /// series must meet the same layouts, unless the opponent learns: its
    /// layouts then depend on how our bot shot before.
    pub opponent_layouts: Vec<u128>,
    /// Illegal shots of both sides over the whole series. Must be 0.
    pub illegal_shots: usize,
}

fn seed(base: u64, series: usize, game: usize, role: u64) -> u64 {
    // A plain mix; the parts only need to differ.
    let mut x = base ^ (series as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (game as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ role.wrapping_mul(0x1656_67B1_9E37_79F9);
    x ^= x >> 31;
    x = x.wrapping_mul(0xD6E8_FEB8_6659_FD93);
    x ^ (x >> 32)
}

/// Decides a full game from the shots each side needs to sink the other
/// fleet. Returns whether the bot wins, and how many shots the opponent
/// fired before the game ended: the opponent stops when the bot has won.
pub fn decide(bot_needs: usize, opponent_needs: usize, bot_first: bool) -> (bool, usize) {
    let bot_wins = if bot_first { bot_needs <= opponent_needs } else { bot_needs < opponent_needs };
    let seen = match (bot_wins, bot_first) {
        (true, true) => bot_needs - 1,
        (true, false) => bot_needs,
        (false, _) => opponent_needs,
    };
    (bot_wins, seen)
}

/// Plays one series of `games` games against a new opponent of this kind.
pub fn play_series(kind: &str, base_seed: u64, series: usize, games: usize, config: LearnConfig) -> Option<SeriesResult> {
    play_series_against(kind, base_seed, series, games, config, LearnConfig::ON)
}

/// The same, with other settings for the opponent that learns.
pub fn play_series_against(kind: &str, base_seed: u64, series: usize, games: usize, config: LearnConfig, rival: LearnConfig) -> Option<SeriesResult> {
    // Each kind of opponent gets seeds of its own, so that the rows of the
    // benchmark are independent of each other.
    let base_seed = kind.bytes().fold(base_seed, |h, b| (h ^ b as u64).wrapping_mul(0x0100_0000_01b3));
    let opponent = Opponent::new(kind, seed(base_seed, series, 0, 1))?;
    let mut learner = Learner::new(Memory::new(), config);
    // An opponent that learns is the learning bot on the other side. It
    // learns in both arms, so the arms differ only in what our bot does.
    let mut rival = opponent.kind.learns.then(|| Learner::new(Memory::new(), rival));
    let mut result = SeriesResult::default();
    for game in 0..games {
        let mut opponent_rng = StdRng::seed_from_u64(seed(base_seed, series, game, 2));
        let opponent_fleet = match &rival {
            Some(rival) => rival.place(&mut opponent_rng),
            None => opponent.place(game, &mut opponent_rng),
        };
        let bot_fleet = learner.place(&mut StdRng::seed_from_u64(seed(base_seed, series, game, 3)));
        let mut bot_shooter = learner.shooter(seed(base_seed, series, game, 4));
        let mut opponent_shooter = match &rival {
            Some(rival) => rival.shooter(seed(base_seed, series, game, 5)),
            None => opponent.shooter(seed(base_seed, series, game, 5)),
        };
        // The two sides do not react to each other's shots, so each can
        // shoot to the end on its own. The game is decided by the counts.
        let (bot, bot_trace) = play_solo_traced(bot_shooter.as_mut(), opponent_fleet.clone());
        let (opp, opp_trace) = play_solo_traced(opponent_shooter.as_mut(), bot_fleet.clone());
        let bot_first = game % 2 == 0;
        let (bot_wins, seen) = decide(bot.shots, opp.shots, bot_first);
        learner.observe(&opponent_fleet, &opp_trace[..seen]);
        if let Some(rival) = &mut rival {
            // The same rule from the other side: what the rival saw of our shots.
            let (_, rival_saw) = decide(opp.shots, bot.shots, !bot_first);
            rival.observe(&bot_fleet, &bot_trace[..rival_saw]);
        }
        result.illegal_shots += bot.illegal + opp.illegal;
        result.bot_shots.push(bot.shots);
        result.opponent_shots.push(opp.shots);
        result.wins.push(f64::from(bot_wins));
        result.opponent_layouts.push(opponent_fleet.occupied());
    }
    Some(result)
}

/// Both arms of many series, on `threads` threads: `(without, with)` per series.
/// The rule for the random choices of the shooter (`with.mixing`) holds for
/// both arms and for the opponent that learns: all of them are the same bot.
pub fn run(kind: &str, base_seed: u64, series: usize, games: usize, with: LearnConfig, threads: usize) -> Option<Vec<(SeriesResult, SeriesResult)>> {
    let off = LearnConfig { mixing: with.mixing, ..LearnConfig::OFF };
    let arms = run_arms(kind, base_seed, series, games, [off, with], threads)?;
    Some(arms.into_iter().map(|[off, on]| (off, on)).collect())
}

/// Any number of arms of many series, from the same seeds. The opponent that
/// learns is the same in all arms: it has the settings the bot plays with,
/// and the rule for the random choices of the last arm.
pub fn run_arms<const N: usize>(kind: &str, base_seed: u64, series: usize, games: usize, arms: [LearnConfig; N], threads: usize) -> Option<Vec<[SeriesResult; N]>> {
    Opponent::new(kind, 0)?;
    let with = arms[N - 1];
    let rival = LearnConfig { mixing: with.mixing, ..LearnConfig::ON };
    let threads = threads.clamp(1, series.max(1));
    let mut out: Vec<Option<[SeriesResult; N]>> = vec![None; series];
    std::thread::scope(|scope| {
        let handles: Vec<_> = (0..threads)
            .map(|t| {
                scope.spawn(move || {
                    (t..series)
                        .step_by(threads)
                        .map(|s| {
                            (s, arms.map(|arm| play_series_against(kind, base_seed, s, games, arm, rival).expect("known kind")))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        for handle in handles {
            for (s, results) in handle.join().expect("a benchmark thread panicked") {
                out[s] = Some(results);
            }
        }
    });
    Some(out.into_iter().map(|p| p.expect("every series was played")).collect())
}

/// Mean and standard error over series of a per-series number.
pub fn mean_se(values: &[f64]) -> (f64, f64) {
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let var = values.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0).max(1.0);
    (mean, (var / n).sqrt())
}
