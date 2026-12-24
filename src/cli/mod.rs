//! The command line: reads the arguments, runs a command, prints the result.

mod args;
mod assist;
mod bench;
mod heatmap;
mod learn;
mod mixing;
mod play;
mod playout;

pub use args::Args;

const USAGE: &str = "\
Usage: battleship <command> [options]

Commands:
  assist    Battle helper: enter the answer to each shot, get the next shot
            --strategy NAME (default: density-mixed)  --seed N
            --shots E5:m,D4:h,D5:s:destroyer (start from these shots)
            --once (print the next shot and stop; the seed is then 1 if not given,
                    so that calls for one game belong together)
  play      Play a full game against the bot
            --fleet carrier:A1:h,battleship:B3:v,cruiser:D5:h,submarine:F7:v,destroyer:J1:v
                    (your ships: first cell, then h = to the right or v = down;
                     default: a random fleet)
            --place (lay your ships out on the screen, one after another)
            --paper (keep your fleet on paper and answer the bot's shots yourself)
            --bot-first  --strategy NAME  --seed N
            --no-boards (do not show the boards after each exchange of shots; b shows them)
            --opponent NAME (remember this opponent: layouts and shots are
                    saved after each finished game, and the bot uses them
                    in the next game against the same name)
            --memory-dir DIR (default: battleship-memory)
  bench     Play many games from fixed seeds and print strength and speed
            --games N (default 10000)  --set A|B (default A)
            --strategies a,b,c (default all; the first is the reference)
            --threads N (default all cores)  --dump FILE (shots per game, CSV)
  learn     Series of games against opponents with habits: what the memory is worth
            --series N (default 200)  --games N per series (default 50)  --set A|B
            --opponents a,b,c (default all)  --threads N
            --keep X (share of old counts kept per game, default 0.98)
            --change X (chance per game that the opponent changes the placing habit, default 0.05)
            --blocks N (also print the gain in bot shots per N games)
            --versus-change X (also compare with another --change; 0 = as before turn 007)
            --no-layouts / --no-shots (switch one use of the memory off)
            --draws N  --score cells|ships|last|replay|replay-any  --jitter X  --gate X
                    (how the bot places its ships, see src/hiding.rs)
            --mixing RULE (random choices of the bot's shooter, also when it is the
                    opponent `learner`; `fixed` = the shooter before turn 005)
  mixing    Compare rules for the random choices of the shooter
            --rules RULE,RULE,... (default ties,default)  with RULE = default, or name:first:last:hunt|all:border:map
                    (names: fixed ties share colour wavecolour noise wave, see src/strategy/mixing.rs)
            --games N (default 40000)  --series N (default 60)  --set A|B  --threads N
  playout   Compare settings of the strategy `playout` with `density`
            --settings S,S,... with S = default, or changes to it like top=4:margin=2:when=hunt
                    (names: top hit exact layouts first drop keep margin from work when=all|hunt|finish|exact,
                     see src/strategy/playout.rs)
            --games N (default 300)  --skip N (start at game N)  --judge N (layouts per judged move, default 1000)
            --set A|B  --threads N
  opponents   List the simulated opponents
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
        "play" => play::run(args),
        "learn" => learn::run_command(args),
        "mixing" => mixing::run_command(args),
        "playout" => playout::run(args),
        "opponents" => {
            for k in crate::opponent::KINDS {
                println!("{:<11} {}", k.name, k.about);
            }
            args.finish()
        }
        "strategies" => {
            for e in crate::strategy::STRATEGIES {
                println!("{:<14} {}", e.name, e.about);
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
