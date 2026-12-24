//! The command line: reads the arguments, runs a command, prints the result.

mod args;
mod heatmap;

pub use args::Args;

const USAGE: &str = "\
Usage: battleship <command> [options]

Commands:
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
