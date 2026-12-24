use super::Args;
use crate::hiding::Score;
use crate::learnbench::{mean_se, run_arms, SeriesResult};
use crate::learner::LearnConfig;
use crate::strategy::Mixing;
use crate::opponent::{KINDS, SWITCH_AT};

/// The seeds of the two sets.
pub const SET_A: u64 = 0x1EA2_A000;
pub const SET_B: u64 = 0x1EA2_B000;

pub fn run_command(mut args: Args) -> Result<(), String> {
    let series: usize = args.take("series", 200)?;
    let games: usize = args.take("games", 50)?;
    let set = args.take_text("set")?.unwrap_or_else(|| "A".to_string());
    let base_seed: u64 = match set.as_str() {
        "A" | "a" => SET_A,
        "B" | "b" => SET_B,
        _ => return Err("--set must be A or B".to_string()),
    };
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let threads: usize = args.take("threads", cores)?;
    let names: Vec<String> = match args.take_text("opponents")? {
        Some(list) => list.split(',').map(|s| s.trim().to_string()).collect(),
        None => KINDS.iter().map(|k| k.name.to_string()).collect(),
    };
    let mut with = LearnConfig::ON;
    with.keep = args.take("keep", with.keep)?;
    with.change = args.take("change", with.change)?;
    let versus: Option<f64> = args.take_text("versus-change")?.map(|v| v.parse().map_err(|_| format!("--versus-change: cannot read {v:?}"))).transpose()?;
    let block: usize = args.take("blocks", 0)?;
    if args.take_flag("no-layouts")? {
        with.use_layouts = false;
    }
    if args.take_flag("no-shots")? {
        with.use_shots = false;
    }
    with.hiding.draws = args.take("draws", with.hiding.draws)?;
    with.hiding.gate = args.take("gate", with.hiding.gate)?;
    with.hiding.jitter = args.take("jitter", with.hiding.jitter)?;
    if let Some(name) = args.take_text("score")? {
        with.hiding.score = Score::by_name(&name).ok_or("--score must be cells, ships, last, replay or replay-any")?;
    }
    if let Some(text) = args.take_text("mixing")? {
        with.mixing = Mixing::parse(&text).ok_or(format!("--mixing: cannot read the rule {text:?}"))?;
    }
    args.finish()?;
    if with.hiding.draws == 0 || !with.hiding.gate.is_finite() || !(0.0..=100.0).contains(&with.hiding.jitter) {
        return Err("--draws must be at least 1, --gate a finite number, and --jitter from 0 to 100".to_string());
    }
    if !(0.0..=1.0).contains(&with.keep) {
        return Err("--keep must be a number from 0 to 1".to_string());
    }
    if !(0.0..=0.5).contains(&with.change) || versus.is_some_and(|c| !(0.0..=0.5).contains(&c)) {
        return Err("--change and --versus-change must be numbers from 0 to 0.5".to_string());
    }
    if names.iter().any(|n| n == "switcher") && games <= SWITCH_AT {
        return Err(format!("the switcher changes habits after {SWITCH_AT} games: use --games above {SWITCH_AT} or leave it out"));
    }
    if series < 2 || games < 2 {
        return Err("--series and --games must be at least 2".to_string());
    }
    for name in &names {
        if !KINDS.iter().any(|k| k.name == name) {
            let known: Vec<&str> = KINDS.iter().map(|k| k.name).collect();
            return Err(format!("unknown opponent {name:?}; known: {}", known.join(", ")));
        }
    }

    println!("Learning benchmark: {series} series of {games} games per opponent, seed set {set}");
    println!("Each series is played twice from the same seeds: without and with the memory.");
    println!("Gain = without - with for shots of the bot (positive: the bot sinks the fleet sooner),");
    println!("       with - without for shots of the opponent and for the win rate.\n");
    println!(
        "{:<11} {:>21} {:>17} | {:>21} {:>17} | {:>19} {:>14}",
        "opponent", "bot shots: no -> yes", "gain +-se", "opp shots: no -> yes", "gain +-se", "wins: no -> yes", "gain +-se"
    );
    let mut rows = Vec::new();
    for name in &names {
        let off = LearnConfig { mixing: with.mixing, ..LearnConfig::OFF };
        let mut before = Vec::new();
        let pairs: Vec<(SeriesResult, SeriesResult)> = match versus {
            None => run_arms(name, base_seed, series, games, [off, with], threads).expect("the name was checked").into_iter().map(|[a, b]| (a, b)).collect(),
            Some(change) => {
                let old = LearnConfig { change, ..with };
                let arms = run_arms(name, base_seed, series, games, [off, old, with], threads).expect("the name was checked");
                arms.into_iter().map(|[a, old, b]| { before.push((a.clone(), old)); (a, b) }).collect()
            }
        };
        let row = summary(&pairs, 0, games);
        println!("{:<11} {}", name, row);
        rows.push((name.clone(), pairs, before));
    }
    let half = games / 2;
    println!("\nSecond half of each series only (games {} to {games}), where the memory is fuller.", half + 1);
    if names.iter().any(|n| n == "switcher") {
        println!("The switcher changes habits after game {SWITCH_AT}: from then on the memory holds the old habit.");
    }
    for (name, pairs, _) in &rows {
        println!("{:<11} {}", name, summary(pairs, half, games));
    }
    let blocks: Vec<(usize, usize)> = if block == 0 { Vec::new() } else { (0..games).step_by(block).map(|from| (from, (from + block).min(games))).collect() };
    if let Some(change) = versus {
        println!("\nGain in bot shots: before (--change {change}) -> after (--change {}).", with.change);
        println!("The difference is taken series by series (same seeds); its error is over the series.");
        for (name, pairs, before) in &rows {
            for &(from, to) in [(0, games), (half, games)].iter().chain(&blocks) {
                let (was, is) = (gains(before, from, to), gains(pairs, from, to));
                let (diff, se) = mean_se(&is.iter().zip(&was).map(|(a, b)| a - b).collect::<Vec<_>>());
                let z = if se > 0.0 { diff / se } else { 0.0 };
                println!(
                    "{:<11} games {:>3} to {:>3} {:>+8.3} -> {:>+8.3}  difference {:>+7.3} +-{:<6.3} z {:>+6.1}",
                    name, from + 1, to, mean_se(&was).0 + 0.0, mean_se(&is).0 + 0.0, diff + 0.0, se, z + 0.0
                );
            }
        }
    } else if block > 0 {
        println!("\nGain in bot shots in blocks of {block} games.");
        for (name, pairs, _) in &rows {
            for &(from, to) in &blocks {
                let (gain, se) = mean_se(&gains(pairs, from, to));
                println!("{:<11} games {:>3} to {:>3} {:>+8.2} +-{:<6.2}", name, from + 1, to, gain + 0.0, se);
            }
        }
    }
    Ok(())
}

/// The gain in bot shots per game over some games, for each series.
fn gains(pairs: &[(SeriesResult, SeriesResult)], from: usize, to: usize) -> Vec<f64> {
    let sum = |r: &SeriesResult| r.bot_shots[from..to].iter().sum::<usize>() as f64;
    pairs.iter().map(|(off, on)| (sum(off) - sum(on)) / (to - from) as f64).collect()
}

fn summary(pairs: &[(SeriesResult, SeriesResult)], from: usize, to: usize) -> String {
    let mean = |v: &[usize]| v[from..to].iter().sum::<usize>() as f64 / (to - from) as f64;
    let meanf = |v: &[f64]| v[from..to].iter().sum::<f64>() / (to - from) as f64;
    let col = |off: Vec<f64>, on: Vec<f64>, sign: f64| {
        let gains: Vec<f64> = off.iter().zip(&on).map(|(a, b)| sign * (b - a)).collect();
        // `+ 0.0` turns a negative zero into zero, so that no gain prints as 0.00.
        let (gain, se) = mean_se(&gains);
        (mean_se(&off).0, mean_se(&on).0, (gain + 0.0, se))
    };
    let (b0, b1, (bg, bse)) = col(
        pairs.iter().map(|p| mean(&p.0.bot_shots)).collect(),
        pairs.iter().map(|p| mean(&p.1.bot_shots)).collect(),
        -1.0,
    );
    let (o0, o1, (og, ose)) = col(
        pairs.iter().map(|p| mean(&p.0.opponent_shots)).collect(),
        pairs.iter().map(|p| mean(&p.1.opponent_shots)).collect(),
        1.0,
    );
    let (w0, w1, (wg, wse)) = col(
        pairs.iter().map(|p| 100.0 * meanf(&p.0.wins)).collect(),
        pairs.iter().map(|p| 100.0 * meanf(&p.1.wins)).collect(),
        1.0,
    );
    format!(
        "{:>9.2} -> {:>8.2} {:>+8.2} +-{:<6.2} | {:>9.2} -> {:>8.2} {:>+8.2} +-{:<6.2} | {:>7.1}% -> {:>6.1}% {:>+6.1} +-{:<5.1}",
        b0, b1, bg, bse, o0, o1, og, ose, w0, w1, wg, wse
    )
}
