use super::Args;
use crate::bot::{Bot, Placer, UniformPlacer};
use crate::engine::{Fleet, TargetBoard};
use crate::memory::Memory;
use crate::strategy::{by_name, DEFAULT};
use crate::habits::placement_weights;
use crate::ui::play::{learning_bot, parse_fleet, run_loop, Game, Human};
use std::io::{BufRead, Write};
use rand::rngs::StdRng;
use rand::{RngCore, SeedableRng};
use std::path::Path;

pub fn run(mut args: Args) -> Result<(), String> {
    let strategy = args.take_text("strategy")?;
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
    let mut rng = StdRng::seed_from_u64(seed);
    let bot = match (&opponent, &memory_file, &strategy) {
        // The bot learns only when it plays its own strategy.
        (Some(name), Some(path), None) => {
            // Find out now, not after the game, if the memory cannot be saved.
            Memory::check_writable(path)?;
            let memory = Memory::load(path)?;
            println!("Opponent {name}: I remember {}.", memory.summary());
            if placement_weights(&memory).is_some() {
                println!("I see a habit in where you put your ships, and I will shoot there first.");
            } else if memory.layouts() > 0.0 {
                println!("I see no clear habit in your ships yet, so I shoot as against a stranger.");
            }
            learning_bot(&memory, &mut rng)
        }
        _ => {
            if let (Some(name), Some(path)) = (&opponent, &memory_file) {
                Memory::check_writable(path)?;
                println!("Opponent {name}: I remember {}.", Memory::load(path)?.summary());
                println!("With --strategy the bot records the game and does not use what it remembers.");
            }
            let name = strategy.clone().unwrap_or_else(|| DEFAULT.to_string());
            let shooter = by_name(&name, rng.next_u64()).ok_or(format!("unknown strategy {name:?}"))?;
            Bot::new(shooter, UniformPlacer.place(&mut rng))
        }
    };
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
            if game.fleet_is_unknown() {
                ask_for_the_fleet(&game, &mut memory)?;
            }
            memory.save(path)?;
            println!("Saved to {}: {}.", path.display(), memory.summary());
        } else {
            println!("The game did not end, so nothing was remembered.");
        }
    }
    Ok(())
}

/// After a paper game the person won, the bot has not seen the whole fleet.
/// The person may type it in, so that the bot learns from its losses too.
fn ask_for_the_fleet(game: &Game, memory: &mut Memory) -> Result<(), String> {
    println!("You won, so I did not see your whole fleet. Type it in and I will remember it.");
    println!("Like this: carrier:A1:h,battleship:B3:v,cruiser:D5:h,submarine:F7:v,destroyer:J1:v");
    for _ in 0..3 {
        print!("Your fleet (Enter to skip)> ");
        std::io::stdout().flush().map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        let read = std::io::stdin().lock().read_until(b'\n', &mut bytes).map_err(|e| e.to_string())?;
        let line = String::from_utf8_lossy(&bytes);
        if read == 0 || line.trim().is_empty() {
            break;
        }
        match parse_fleet(line.trim()).and_then(|fleet| game.remember_paper_fleet(memory, &fleet)) {
            Ok(()) => {
                println!("Thank you. I will remember this fleet.");
                return Ok(());
            }
            Err(problem) => println!("! {problem}"),
        }
    }
    println!("No fleet was added.");
    Ok(())
}
