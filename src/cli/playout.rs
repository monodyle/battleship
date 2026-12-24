use super::Args;
use crate::arena::play_solo_traced;
use crate::bench::{paired_difference, speed, SeedSet, PHASES};
use crate::engine::{Cell, Outcome, FLEET};
use crate::strategy::{shots_saved, Density, Knowledge, Playout, PlayoutSettings, Shooter};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Instant;

/// What is counted by phase: hunting (no hit open) or finishing, and the
/// shot number as in the benchmark.
const PARTS: usize = 2 * PHASES.len();

/// The moves of one game against the choices of `density`.
#[derive(Copy, Clone, Default)]
struct Judged {
    moves: [usize; PARTS],
    /// Moves where `density` picks another cell in the same position.
    other: [usize; PARTS],
    /// Shots saved by these moves, by fresh playouts.
    saved: [f64; PARTS],
}

/// Compares settings of the playouts with `density` on the same fleets.
///
/// The difference of the shot counts is noisy. The column "judged" says the
/// same with far less noise: the gain of a shooter over `density` is the sum
/// over its moves of what each saves when `density` plays on (the policy
/// difference lemma). Each term is estimated on fresh layouts, not on those
/// that the shooter used for its choice.
pub fn run(mut args: Args) -> Result<(), String> {
    let list = args.take_text("settings")?.unwrap_or_else(|| "default".to_string());
    let games: usize = args.take("games", 300)?;
    let skip: usize = args.take("skip", 0)?;
    let judge: usize = args.take("judge", 1_000)?;
    let set_name = args.take_text("set")?.unwrap_or_else(|| "A".to_string());
    let set = SeedSet::parse(&set_name).ok_or("--set must be A or B")?;
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let threads: usize = args.take("threads", cores)?.max(1);
    args.finish()?;
    if games < 2 {
        return Err("--games must be at least 2".to_string());
    }
    let read = |text: &str| PlayoutSettings::parse(text).ok_or(format!("cannot read the settings {text:?}"));
    let settings = list.split(',').map(|t| Ok((t, read(t)?))).collect::<Result<Vec<_>, String>>()?;

    let density: Vec<usize> =
        (skip..skip + games).map(|g| play_solo_traced(&mut Density::new(), set.fleet(g)).0.shots).collect();
    println!("Playouts against density, seed set {set_name}, games {skip} to {}", skip + games - 1);
    println!("Shots against density: below 0 is better. Judged on {judge} fresh layouts per move with another cell.");
    for (text, settings) in settings {
        let start = Instant::now();
        let next = AtomicUsize::new(0);
        let mut results: Vec<_> = std::thread::scope(|scope| {
            let work = || {
                let mut out = Vec::new();
                loop {
                    let g = next.fetch_add(1, Ordering::Relaxed);
                    if g >= games {
                        return out;
                    }
                    let (record, trace) = play_solo_traced(&mut Playout::new(settings), set.fleet(skip + g));
                    out.push((g, record, judged(&trace, judge, g as u64)));
                }
            };
            let handles: Vec<_> = (0..threads).map(|_| scope.spawn(work)).collect();
            handles.into_iter().flat_map(|h| h.join().expect("a thread panicked")).collect()
        });
        results.sort_by_key(|r| r.0);
        let shots: Vec<usize> = results.iter().map(|r| r.1.shots).collect();
        let illegal: usize = results.iter().map(|r| r.1.illegal).sum();
        let (mean, se) = paired_difference(&density, &shots);
        let times: Vec<_> = results.iter().flat_map(|r| r.1.move_times.iter().copied()).collect();
        let (_, p95, max) = speed(&times).expect("moves");
        let ms = times.iter().map(|t| t.as_secs_f64()).sum::<f64>() * 1e3 / times.len() as f64;
        let saved: Vec<f64> = results.iter().map(|r| r.2.saved.iter().sum()).collect();
        let (judged_mean, judged_se) = mean_se(&saved);
        println!(
            "\n{text}\n  played {mean:+.3} +-{se:.3}   judged {:+.3} +-{judged_se:.3}   ms per move: mean {ms:.2}, p95 {p95:.1}, max {max:.1}   {:.0} s   illegal {illegal}",
            -judged_mean,
            start.elapsed().as_secs_f64()
        );
        for (kind, name) in ["hunting", "finishing"].into_iter().enumerate() {
            print!("  {name:<9}");
            for (phase, (label, _, _)) in PHASES.iter().enumerate() {
                let part = kind * PHASES.len() + phase;
                let sum = |f: &dyn Fn(&Judged) -> f64| results.iter().map(|r| f(&r.2)).sum::<f64>();
                let moves = sum(&|j| j.moves[part] as f64);
                let other = sum(&|j| j.other[part] as f64);
                let saved = sum(&|j| j.saved[part]) / games as f64;
                print!(" | {label}: {:.1}% other, {:+.3}", 100.0 * other / moves.max(1.0), -saved);
            }
            println!();
        }
    }
    Ok(())
}

fn mean_se(x: &[f64]) -> (f64, f64) {
    let n = x.len() as f64;
    let mean = x.iter().sum::<f64>() / n;
    let var = x.iter().map(|x| (x - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (mean, (var / n).sqrt())
}

fn judged(trace: &[(Cell, Outcome)], layouts: usize, game: u64) -> Judged {
    let mut out = Judged::default();
    let mut density = Density::new();
    let mut knowledge = Knowledge::new();
    for (i, &(cell, outcome)) in trace.iter().enumerate() {
        let sunk: usize = FLEET.iter().filter(|k| knowledge.is_sunk(**k)).map(|k| k.len()).sum();
        let finishing = usize::from(knowledge.hit_count() != sunk);
        let phase = PHASES.iter().position(|p| i < p.2).expect("the last phase has no end");
        let part = finishing * PHASES.len() + phase;
        out.moves[part] += 1;
        let plain = density.next_shot(&knowledge);
        if plain != cell {
            out.other[part] += 1;
            out.saved[part] += shots_saved(&knowledge, plain, cell, layouts, game).0;
        }
        knowledge.record(cell, outcome).expect("a real game");
    }
    out
}
