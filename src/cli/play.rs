use super::Args;
use crate::bot::{Bot, Placer, UniformPlacer};
use crate::engine::{Fleet, TargetBoard};
use crate::memory::Memory;
use crate::strategy::{by_name, DEFAULT};
use crate::ui::play::{parse_fleet, run_loop, Game, Human};
use rand::rngs::StdRng;
use rand::{RngCore, SeedableRng};
use std::path::Path;

pub fn run(mut args: Args) -> Result<(), String> {
    let name = args.take_text("strategy")?.unwrap_or_else(|| DEFAULT.to_string());
    let seed: u64 = match args.take_text("seed")? {
        Some(text) => text.parse().map_err(|_| format!("--seed: cannot read {text:?}"))?,
        None => rand::thread_rng().next_u64(),
    };
    let fleet_text = args.take_text("fleet")?;
    let paper = args.take_flag("paper")?;
    let bot_first = args.take_flag("bot-first")?;
    let opponent = args.take_text("opponent")?;
    let memory_dir = args.take_text("memory-dir")?.unwrap_or_else(|| "battleship-memory".to_string());
    args.finish()?;
    if paper && fleet_text.is_some() {
        return Err("--paper and --fleet do not go together".to_string());
    }

    // The memory of this opponent, if the person gave a name.
    let memory_file = match &opponent {
        Some(name) => Some(Memory::path_for(Path::new(&memory_dir), name)?),
        None => None,
    };
    if let (Some(name), Some(path)) = (&opponent, &memory_file) {
        // Find out now, not after the game, if the memory cannot be saved.
        Memory::check_writable(path)?;
        println!("Opponent {name}: I remember {}.", Memory::load(path)?.summary());
    }

    let mut rng = StdRng::seed_from_u64(seed);
    let shooter = by_name(&name, rng.next_u64()).ok_or(format!("unknown strategy {name:?}"))?;
    let bot = Bot::new(shooter, UniformPlacer.place(&mut rng));
    let human = if paper {
        Human::OnPaper
    } else {
        let (fleet, chosen) = match fleet_text {
            Some(text) => (parse_fleet(&text)?, true),
            None => (Fleet::random(&mut rng), false),
        };
        Human::OnScreen { board: TargetBoard::new(fleet.clone()), fleet, chosen }
    };
    let (game, opening) = Game::new(bot, human, bot_first);
    let stdin = std::io::stdin();
    let game = run_loop(game, &opening, stdin.lock(), std::io::stdout()).map_err(|e| e.to_string())?;
    if let Some(path) = &memory_file {
        // Load again just before saving, so that a game played meanwhile in
        // another window is not lost.
        let mut memory = Memory::load(path)?;
        if game.remember(&mut memory) {
            memory.save(path)?;
            println!("Saved to {}: {}.", path.display(), memory.summary());
        } else {
            println!("The game did not end, so nothing was remembered.");
        }
    }
    Ok(())
}
