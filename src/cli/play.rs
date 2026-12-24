use super::Args;
use crate::bot::{Bot, Placer, UniformPlacer};
use crate::engine::{Fleet, TargetBoard};
use crate::memory::Memory;
use crate::strategy::{by_name, DEFAULT};
use crate::habits::placement_weights;
use crate::ui::play::{learning_bot, parse_fleet, read_fleet, run_loop, Game, Human};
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
    let place = args.take_flag("place")?;
    let bot_first = args.take_flag("bot-first")?;
    let no_boards = args.take_flag("no-boards")?;
    let opponent = args.take_text("opponent")?;
    let memory_dir = args.take_text("memory-dir")?.unwrap_or_else(|| "battleship-memory".to_string());
    args.finish()?;
    if u8::from(paper) + u8::from(place) + u8::from(fleet_text.is_some()) > 1 {
        return Err("use only one of --paper, --place and --fleet".to_string());
    }
    // The memory of this opponent, if the person gave a name.
    let memory_file = match &opponent {
        Some(name) => Some(Memory::path_for(Path::new(&memory_dir), name)?),
        None => None,
    };
    let mut rng = StdRng::seed_from_u64(seed);
    // The remembered layouts are about fleets the person laid out. A fleet
    // that the program draws now has nothing to do with them. The
    // remembered search of the person counts in every game.
    let persons_fleet = paper || place || fleet_text.is_some();
    // Read a typed fleet now, so that a slip in it shows before the game.
    let typed = match &fleet_text {
        Some(text) => Some(parse_fleet(text)?),
        None => None,
    };
    let bot = match (&opponent, &memory_file, &strategy) {
        // The bot learns only when it plays its own strategy.
        (Some(name), Some(path), None) => {
            // Find out now, not after the game, if the memory cannot be saved.
            Memory::check_writable(path)?;
            let memory = Memory::load(path)?;
            println!("Opponent {name}: I remember {}.", memory.summary());
            if !persons_fleet {
                println!("The program draws your fleet at random this time, so I shoot as against a stranger.");
                println!("Give your own fleet with --place, --fleet or --paper, and I will use what I remember of your ships.");
            } else if placement_weights(&memory).is_some() {
                println!("I see a habit in where you put your ships, and I will shoot there first.");
            } else if memory.layouts() > 0.0 {
                println!("I see no clear habit in your ships yet, so I shoot as against a stranger.");
            }
            if crate::hiding::has_pattern(&memory) {
                println!("I see a habit in where you shoot first, and I placed my ships with that in mind.");
            }
            learning_bot(&memory, persons_fleet, &mut rng)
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
    // The person lays the fleet out on the screen. Every option was checked
    // before this, so the work is not thrown away for a slip elsewhere.
    let placed = if place {
        match read_fleet(std::io::stdin().lock(), std::io::stdout()).map_err(|e| e.to_string())? {
            Some(fleet) => Some(fleet),
            None => return Ok(()),
        }
    } else {
        None
    };
    let human = if paper {
        Human::OnPaper
    } else {
        let (fleet, chosen) = match (placed, typed) {
            (Some(fleet), _) | (None, Some(fleet)) => (fleet, true),
            (None, None) => (Fleet::random(&mut rng), false),
        };
        Human::OnScreen { board: TargetBoard::new(fleet.clone()), fleet, chosen }
    };
    let (mut game, opening) = Game::new(bot, human, bot_first);
    game.set_hint_seed(rng.next_u64());
    game.set_show_boards(!no_boards);
    let stdin = std::io::stdin();
    let game = run_loop(game, &opening, stdin.lock(), std::io::stdout()).map_err(|e| e.to_string())?;
    if let Some(path) = &memory_file {
        // Load again just before saving, so that a game played meanwhile in
        // another window is not lost.
        let mut memory = Memory::load(path)?;
        if game.remember(&mut memory) {
            memory.save(path)?;
            println!("Saved to {}: {}.", path.display(), memory.summary());
            if game.fleet_is_unknown() {
                if let Some(fleet) = ask_for_the_fleet(&game)? {
                    // The prompt may have waited long: load again.
                    let mut memory = Memory::load(path)?;
                    game.remember_paper_fleet(&mut memory, &fleet)?;
                    memory.save(path)?;
                    println!("Saved to {}: {}.", path.display(), memory.summary());
                }
            }
        } else {
            println!("The game did not end, so nothing was remembered.");
        }
    }
    Ok(())
}

/// After a paper game the person won, the bot has not seen the whole fleet.
/// The person may type it in, so that the bot learns from its losses too.
/// Returns a fleet that fits every answer of the game, or `None`.
fn ask_for_the_fleet(game: &Game) -> Result<Option<Fleet>, String> {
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
        // Try it on a scratch memory first.
        let checked = parse_fleet(line.trim())
            .and_then(|fleet| game.remember_paper_fleet(&mut Memory::new(), &fleet).map(|()| fleet));
        match checked {
            Ok(fleet) => {
                println!("Thank you. I will remember this fleet.");
                return Ok(Some(fleet));
            }
            Err(problem) => println!("! {problem}"),
        }
    }
    println!("No fleet was added.");
    Ok(None)
}
