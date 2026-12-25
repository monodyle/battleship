use super::Args;
use crate::arena::{play_solo, play_solo_traced};
use crate::bench::{strategy_seed, SeedSet};
use crate::hiding::{pattern, Hiding};
use crate::learnbench::{mean_se, play_series_against};
use crate::learner::{LearnConfig, Learner};
use crate::memory::Memory;
use crate::strategy::{Density, Mixing};
use std::io::Write as _;

const GAMES: usize = 50;

/// Compares rules for the random choices of the shooter with the fixed
/// shooter, from the same seeds: the cost on uniform layouts, and the shots
/// saved against an opponent that learns.
///
/// The opponent of the benchmark uses what it remembers of our search only
/// after a test for a pattern. So a rule can win by hiding the order, or only
/// by staying under the limit of this test. To tell the two apart, the last
/// columns take the test away, and then let the opponent choose from 100
/// layouts instead of 20.
pub fn run_command(mut args: Args) -> Result<(), String> {
    let list = args.take_text("rules")?.unwrap_or_else(|| "ties,default".to_string());
    let games: usize = args.take("games", 40_000)?;
    let series: usize = args.take("series", 60)?;
    let set_name = args.take_text("set")?.unwrap_or_else(|| "A".to_string());
    let set = SeedSet::parse(&set_name).ok_or("--set must be A or B")?;
    let learn_seed = if set == SeedSet::A { super::learn::SET_A } else { super::learn::SET_B };
    let cores = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let threads: usize = args.take("threads", cores)?.max(1);
    args.finish()?;
    if games < 2 || series < 2 {
        return Err("--games and --series must be at least 2".to_string());
    }
    let read = |text: &str| Mixing::parse(text).ok_or(format!("cannot read the rule {text:?}"));
    let rules = list.split(',').map(|text| Ok((text, read(text)?))).collect::<Result<Vec<_>, String>>()?;

    let solo = |mixing| {
        parallel(games, threads, |g| {
            let mut shooter = Density::new().mixed(mixing, strategy_seed(set, g, "density-mixed"));
            play_solo(&mut shooter, set.fleet(g)).shots as f64
        })
    };
    // The mean shots of our bot in each series. Both sides shoot by the rule.
    let against = |mixing, draws, gate| {
        let on = LearnConfig { mixing, ..LearnConfig::ON };
        let rival = LearnConfig { hiding: Hiding { draws, gate, ..Hiding::DEFAULT }, ..on };
        parallel(series, threads, |s| {
            let result = play_series_against("learner", learn_seed, s, GAMES, on, rival).expect("a known opponent");
            result.bot_shots.iter().sum::<usize>() as f64 / GAMES as f64
        })
    };
    let rivals = [(Hiding::DEFAULT.draws, Hiding::DEFAULT.gate), (20, 0.0), (100, 0.0)];

    println!("Random choices of the shooter, seed set {set_name}: {games} uniform layouts, {series} series of {GAMES} games");
    println!("Shots of our bot +- standard error over series, and in brackets the shots saved against `fixed`");
    println!("+- standard error of the difference, series by series.\n");
    println!(
        "{:<28} {:>16} {:>30} {:>30} {:>30} {:>9}",
        "rule", "uniform: cost", "learner", "no test for a pattern", "no test, 100 layouts", "over gate"
    );
    let fixed = read("fixed")?;
    let (fixed_solo, fixed_series) = (solo(fixed), rivals.map(|(draws, gate)| against(fixed, draws, gate)));
    for (text, mixing) in std::iter::once(("fixed", fixed)).chain(rules) {
        let (cost, se) = mean_se(&minus(&solo(mixing), &fixed_solo));
        print!("{text:<28} {cost:>+8.3} +-{se:<5.3}");
        for ((draws, gate), fixed) in rivals.iter().zip(&fixed_series) {
            let shots = against(mixing, *draws, *gate);
            let ((mean, se), (saved, saved_se)) = (mean_se(&shots), mean_se(&minus(fixed, &shots)));
            print!("  {mean:>6.2} +-{se:.2} ({saved:>+5.2} +-{saved_se:.2})");
            std::io::stdout().flush().ok();
        }
        // How often the search shows a pattern within a series, to an
        // opponent who sees every shot of every game.
        let over = parallel(series, threads, |s| {
            let mut watcher = Learner::new(Memory::new(), LearnConfig::ON);
            (0..GAMES).any(|g| {
                let game = s * GAMES + g;
                let mut shooter = Density::new().mixed(mixing, strategy_seed(set, game, "watched"));
                let fleet = set.fleet(game);
                let (_, shots) = play_solo_traced(&mut shooter, fleet.clone());
                watcher.observe(&fleet, &shots);
                pattern(&watcher.memory) >= Hiding::DEFAULT.gate
            })
        });
        println!("  {:>6.1}%", 100.0 * over.iter().filter(|o| **o).count() as f64 / series as f64);
    }
    println!("\nOver gate: series in which the shots of 50 games show a pattern, by the test of `hiding`.");
    Ok(())
}

fn minus(a: &[f64], b: &[f64]) -> Vec<f64> {
    a.iter().zip(b).map(|(a, b)| a - b).collect()
}

/// Runs `job` for 0..n on some threads and returns the results in order.
fn parallel<T: Send>(n: usize, threads: usize, job: impl Fn(usize) -> T + Sync) -> Vec<T> {
    let mut out: Vec<(usize, T)> = std::thread::scope(|scope| {
        let job = &job;
        let handles: Vec<_> = (0..threads)
            .map(|t| scope.spawn(move || (t..n).step_by(threads).map(|i| (i, job(i))).collect::<Vec<_>>()))
            .collect();
        handles.into_iter().flat_map(|h| h.join().expect("a thread panicked")).collect()
    });
    out.sort_by_key(|(i, _)| *i);
    out.into_iter().map(|(_, v)| v).collect()
}
