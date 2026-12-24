use super::Args;
use crate::bot::{Bot, Placer, UniformPlacer};
use crate::engine::{Fleet, TargetBoard};
use crate::strategy::{by_name, DEFAULT};
use crate::ui::play::{parse_fleet, run_loop, Game, Human};
use rand::rngs::StdRng;
use rand::{RngCore, SeedableRng};

pub fn run(mut args: Args) -> Result<(), String> {
    let name = args.take_text("strategy")?.unwrap_or_else(|| DEFAULT.to_string());
    let seed: u64 = match args.take_text("seed")? {
        Some(text) => text.parse().map_err(|_| format!("--seed: cannot read {text:?}"))?,
        None => rand::thread_rng().next_u64(),
    };
    let fleet_text = args.take_text("fleet")?;
    let paper = args.take_flag("paper")?;
    let bot_first = args.take_flag("bot-first")?;
    args.finish()?;
    if paper && fleet_text.is_some() {
        return Err("--paper and --fleet do not go together".to_string());
    }

    let mut rng = StdRng::seed_from_u64(seed);
    let shooter = by_name(&name, rng.next_u64()).ok_or(format!("unknown strategy {name:?}"))?;
    let bot = Bot::new(shooter, UniformPlacer.place(&mut rng));
    let human = if paper {
        Human::OnPaper
    } else {
        let fleet = match fleet_text {
            Some(text) => parse_fleet(&text)?,
            None => Fleet::random(&mut rng),
        };
        Human::OnScreen { board: TargetBoard::new(fleet.clone()), fleet }
    };
    let (game, opening) = Game::new(bot, human, bot_first);
    let stdin = std::io::stdin();
    run_loop(game, &opening, stdin.lock(), std::io::stdout()).map_err(|e| e.to_string())?;
    Ok(())
}
