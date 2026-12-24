use super::Args;
use crate::strategy::{by_name, DEFAULT};
use crate::ui::assist::{run_loop, Session};

pub fn run(mut args: Args) -> Result<(), String> {
    let name = args.take_text("strategy")?.unwrap_or_else(|| DEFAULT.to_string());
    let seed: u64 = args.take("seed", 1)?;
    let shots = args.take_text("shots")?.unwrap_or_default();
    let once = args.take_flag("once")?;
    args.finish()?;
    let shooter = by_name(&name, seed).ok_or(format!("unknown strategy {name:?}"))?;
    let mut session = Session::with_shots(shooter, &shots)?;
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
