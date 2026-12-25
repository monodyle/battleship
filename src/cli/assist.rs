use super::Args;
use crate::strategy::{by_name, DEFAULT};
use crate::ui::assist::{run_loop, Session};

pub fn run(mut args: Args) -> Result<(), String> {
    let name = args.take_text("strategy")?.unwrap_or_else(|| DEFAULT.to_string());
    let seed = args.take_text("seed")?;
    let shots = args.take_text("shots")?.unwrap_or_default();
    let once = args.take_flag("once")?;
    args.finish()?;
    // A new order of shots in every game, unless a seed is given. With
    // `--once` each shot is a call of its own, and the calls for one game
    // must share a seed.
    let fixed = seed.is_some() || once;
    let seed: u64 = match seed {
        Some(text) => text.parse().map_err(|_| format!("--seed: cannot read {text:?}"))?,
        None if once => 1,
        None => rand::random(),
    };
    let shooter = by_name(&name, seed).ok_or(format!("unknown strategy {name:?}"))?;
    let mut session = Session::with_shots(shooter, &shots)?;
    if !fixed {
        // `n` starts a game with a new seed.
        let name = name.clone();
        session.renew_with(move || by_name(&name, rand::random()).expect("the name was checked"));
    }
    if once {
        match session.suggestion() {
            Some(cell) => {
                if !session.answers_fit() {
                    eprintln!("No fleet fits these answers, so one of them must be wrong. The shot is a guess.");
                }
                println!("{cell}")
            }
            None => println!("All five ships are sunk."),
        }
        return Ok(());
    }
    let stdin = std::io::stdin();
    run_loop(&mut session, stdin.lock(), std::io::stdout()).map_err(|e| e.to_string())
}
