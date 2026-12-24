use super::Args;
use crate::bench::{self, paired_difference, speed, strength, win_rate, Run, SeedSet, PHASES};
use crate::strategy::STRATEGIES;
use std::fmt::Write as _;
use std::time::Instant;

pub fn run(mut args: Args) -> Result<(), String> {
    let games: usize = args.take("games", 10_000)?;
    let set_name = args.take_text("set")?.unwrap_or_else(|| "A".to_string());
    let set = SeedSet::parse(&set_name).ok_or("--set must be A or B")?;
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let threads: usize = args.take("threads", cores)?;
    let names: Vec<String> = match args.take_text("strategies")? {
        Some(list) => list.split(',').map(|s| s.trim().to_string()).collect(),
        None => STRATEGIES.iter().map(|e| e.name.to_string()).collect(),
    };
    let dump = args.take_text("dump")?;
    args.finish()?;
    if games == 0 {
        return Err("--games must be at least 1".to_string());
    }
    for name in &names {
        if !STRATEGIES.iter().any(|e| e.name == name) {
            let known: Vec<&str> = STRATEGIES.iter().map(|e| e.name).collect();
            return Err(format!("unknown strategy {name:?}; known: {}", known.join(", ")));
        }
    }

    println!("Benchmark: {games} games, seed set {set_name}, {threads} threads");
    println!("Every strategy shoots at the same {games} hidden fleets.\n");
    let mut runs: Vec<Run> = Vec::new();
    for name in &names {
        let start = Instant::now();
        let run = bench::run(name, set, games, threads).expect("the name was checked");
        eprintln!("{name}: {:.1} s", start.elapsed().as_secs_f64());
        runs.push(run);
    }
    print!("{}", report(&runs));

    if let Some(path) = dump {
        let mut text = format!("game,{}\n", names.join(","));
        for game in 0..games {
            let row: Vec<String> = runs.iter().map(|r| r.shots[game].to_string()).collect();
            writeln!(text, "{game},{}", row.join(",")).unwrap();
        }
        std::fs::write(&path, text).map_err(|e| format!("{path}: {e}"))?;
        println!("\nShots of each game written to {path}");
    }
    let illegal: usize = runs.iter().map(|r| r.illegal).sum();
    if illegal > 0 {
        return Err(format!("{illegal} illegal shots: the guard failed"));
    }
    Ok(())
}

/// The tables of the benchmark as text.
pub fn report(runs: &[Run]) -> String {
    let mut out = String::new();
    let width = runs.iter().map(|r| r.name.len()).max().unwrap_or(8).max(8);

    writeln!(out, "Strength: shots to sink the whole fleet (lower is better)").unwrap();
    writeln!(
        out,
        "{:<width$} {:>7} {:>7} {:>6} {:>7} {:>6} {:>9} {:>5} {:>8}",
        "strategy", "games", "mean", "+-se", "median", "p95", "worst 5%", "max", "illegal"
    )
    .unwrap();
    for run in runs {
        let s = strength(&run.shots);
        writeln!(
            out,
            "{:<width$} {:>7} {:>7.2} {:>6.2} {:>7} {:>6} {:>9.2} {:>5} {:>8}",
            run.name, s.games, s.mean, s.se, s.median, s.p95, s.worst5_mean, s.max, run.illegal
        )
        .unwrap();
    }
    writeln!(out, "  p95: at least 95% of the games took this many shots or fewer. worst 5%: mean of the slowest 5% of the games.").unwrap();

    if runs.len() > 1 {
        let base = &runs[0];
        writeln!(out, "\nSame boards, game by game, against {}: mean difference in shots", base.name)
            .unwrap();
        for run in &runs[1..] {
            let (mean, se) = paired_difference(&base.shots, &run.shots);
            let z = if se > 0.0 { mean / se } else { 0.0 };
            writeln!(out, "{:<width$} {:>+8.3} +-{:.3} (z = {:+.1})", run.name, mean, se, z).unwrap();
        }

        writeln!(out, "\nWin rate in full games (row against column, own random fleet each, first move in turn)")
            .unwrap();
        write!(out, "{:<width$}", "").unwrap();
        for run in runs {
            write!(out, " {:>width$}", run.name).unwrap();
        }
        writeln!(out).unwrap();
        for a in runs {
            write!(out, "{:<width$}", a.name).unwrap();
            for b in runs {
                if a.name == b.name {
                    write!(out, " {:>width$}", "-").unwrap();
                } else {
                    let rate = 100.0 * win_rate(&a.shots, &b.shots).0;
                    write!(out, " {:>w$.1}%", rate, w = width - 1).unwrap();
                }
            }
            writeln!(out).unwrap();
        }
        let worst_se = 100.0 * (0.25 / runs[0].shots.len() as f64).sqrt();
        writeln!(out, "  standard error of a win rate: at most {worst_se:.1} points").unwrap();
    }

    writeln!(out, "\nSpeed: time for one move in milliseconds (target: p95 under 100 in every phase)")
        .unwrap();
    write!(out, "{:<width$}", "strategy").unwrap();
    for (phase, _, _) in PHASES {
        write!(out, " | {:<26}", phase).unwrap();
    }
    writeln!(out).unwrap();
    write!(out, "{:<width$}", "").unwrap();
    for _ in PHASES {
        write!(out, " | {:>8} {:>8} {:>8}", "median", "p95", "max").unwrap();
    }
    writeln!(out).unwrap();
    for run in runs {
        write!(out, "{:<width$}", run.name).unwrap();
        for times in &run.move_times {
            match speed(times) {
                Some((p50, p95, max)) => write!(out, " | {p50:>8.4} {p95:>8.4} {max:>8.4}").unwrap(),
                None => write!(out, " | {:>8} {:>8} {:>8}", "-", "-", "-").unwrap(),
            }
        }
        writeln!(out).unwrap();
    }
    out
}
