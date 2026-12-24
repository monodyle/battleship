//! The command line: reads the arguments, runs a command, prints the result.

mod args;
mod assist;
mod bench;
mod heatmap;

pub use args::Args;

const USAGE: &str = "\
Usage: battleship <command> [options]

Commands:
  assist    Battle helper: enter the answer to each shot, get the next shot
            --strategy NAME (default: the strongest)  --seed N
            --shots E5:m,D4:h,D5:s:destroyer (start from these shots)
            --once (print the next shot and stop)
  bench     Play many games from fixed seeds and print strength and speed
            --games N (default 10000)  --set A|B (default A)
            --strategies a,b,c (default all; the first is the reference)
            --threads N (default all cores)  --dump FILE (shots per game, CSV)
  strategies  List the strategies
  heatmap   How often each cell holds a ship in a random layout
            --samples N (default 1000000)  --seed N (default 1)
            --method uniform|sequential|both (default both)
  help      Show this text
";

/// Runs the command line and returns the exit code.
pub fn run(raw: &[String]) -> i32 {
    let Some((command, rest)) = raw.split_first() else {
        print!("{USAGE}");
        return 2;
    };
    let result = Args::parse(rest).and_then(|args| match command.as_str() {
        "heatmap" => heatmap::run(args),
        "bench" => bench::run(args),
        "assist" => assist::run(args),
        "strategies" => {
            for e in crate::strategy::STRATEGIES {
                println!("{:<12} {}", e.name, e.about);
            }
            args.finish()
        }
        "help" | "--help" | "-h" => {
            print!("{USAGE}");
            Ok(())
        }
        other => Err(format!("unknown command {other:?}")),
    });
    match result {
        Ok(()) => 0,
        Err(message) => {
            eprintln!("error: {message}\n\n{USAGE}");
            2
        }
    }
}
