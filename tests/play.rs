//! Acceptance tests for the bot in a full game: it places its ships,
//! shoots, and answers the shots of the opponent.

use battleship::arena::{play_match, Player};
use battleship::bot::{self, Bot, Placer, UniformPlacer};
use battleship::engine::{Cell, Fleet, Outcome, ShipKind, ShotError, TargetBoard};
use battleship::strategy::{by_name, DEFAULT};
use battleship::ui::play::{fleet_board, parse_fleet, run_loop, Game, Human, Turn};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn fleet(seed: u64) -> Fleet {
    Fleet::random(&mut StdRng::seed_from_u64(seed))
}

fn bot(seed: u64) -> Bot {
    Bot::new(by_name(DEFAULT, seed).unwrap(), fleet(seed))
}

const STACKED: &str = "carrier:A1:h, battleship:A2:h, cruiser:A3:h, submarine:A4:h, destroyer:A5:h";

#[test]
fn the_bot_places_a_legal_fleet() {
    let mut rng = StdRng::seed_from_u64(1);
    for _ in 0..100 {
        let fleet = UniformPlacer.place(&mut rng);
        assert_eq!(Fleet::new(fleet.placements()), Ok(fleet));
    }
}

#[test]
fn the_bot_answers_shots_at_its_fleet() {
    let mut bot = Bot::new(by_name(DEFAULT, 1).unwrap(), parse_fleet(STACKED).unwrap());
    let c = |s| Cell::parse(s).unwrap();
    assert_eq!(bot.answer(c("J10")), Ok(Outcome::Miss));
    assert_eq!(bot.answer(c("A5")), Ok(Outcome::Hit));
    assert_eq!(bot.answer(c("B5")), Ok(Outcome::Sunk(ShipKind::Destroyer)));
    assert_eq!(bot.answer(c("B5")), Err(ShotError::AlreadyShot));
    assert_eq!(bot.incoming().len(), 3);
    assert!(!bot.has_lost());
}

#[test]
fn the_bot_keeps_its_shot_until_it_hears_the_answer() {
    let mut bot = bot(2);
    let shot = bot.next_shot();
    assert_eq!(bot.next_shot(), shot);
    bot.hear(shot, Outcome::Miss).unwrap();
    assert_ne!(bot.next_shot(), shot);
    assert_eq!(bot.knowledge().history(), [(shot, Outcome::Miss)]);
}

#[test]
fn two_bots_play_a_full_legal_game() {
    for seed in 0..100u64 {
        let (fleet_a, fleet_b) = (fleet(seed), fleet(seed + 500));
        let mut a = Bot::new(by_name("hunt", seed).unwrap(), fleet_a.clone());
        let mut b = Bot::new(by_name("hunt-parity", seed).unwrap(), fleet_b.clone());
        let a_wins = bot::play(&mut a, &mut b);
        // Exactly one side has lost, and the winner sank all 17 cells.
        assert_eq!((a.has_won(), b.has_lost()), (a_wins, a_wins));
        assert_eq!((b.has_won(), a.has_lost()), (!a_wins, !a_wins));
        assert_eq!((a.illegal_shots(), b.illegal_shots()), (0, 0));
        let winner = if a_wins { &a } else { &b };
        assert_eq!(winner.knowledge().hit_count(), 17);
        // The same game through the arena has the same winner.
        let again = play_match(
            by_name("hunt", seed).unwrap().as_mut(),
            fleet_a,
            by_name("hunt-parity", seed).unwrap().as_mut(),
            fleet_b,
        );
        assert_eq!(again.winner == Player::First, a_wins, "seed {seed}");
        assert_eq!((again.first.illegal, again.second.illegal), (0, 0));
    }
}

#[test]
fn a_fleet_is_read_from_text() {
    let fleet = parse_fleet(STACKED).unwrap();
    assert_eq!(fleet.occupied().count_ones(), 17);
    assert!(parse_fleet("carrier:A1:h").unwrap_err().contains("one of each"));
    assert!(parse_fleet(&STACKED.replace("A5:h", "A1:v")).unwrap_err().contains("overlap"));
    assert!(parse_fleet(&STACKED.replace("carrier:A1", "carrier:H1")).unwrap_err().contains("leaves the board"));
    assert!(parse_fleet(&STACKED.replace("A5:h", "A5:x")).is_err());
    assert!(parse_fleet(&STACKED.replace("destroyer", "boat")).is_err());
    let board = fleet_board(&fleet, &[(Cell::parse("A1").unwrap(), Outcome::Hit), (Cell::parse("J1").unwrap(), Outcome::Miss)]);
    assert!(board.lines().nth(1).unwrap().starts_with("  1 X C C C C . . . . o"), "{board}");
    assert!(board.lines().nth(5).unwrap().starts_with("  5 D D ."), "{board}");
}

/// The cells of a fleet, to shoot it down in order.
fn cells_of(fleet: &Fleet) -> Vec<Cell> {
    Cell::all().filter(|c| fleet.occupied() & c.bit() != 0).collect()
}

#[test]
fn a_person_can_win_on_screen() {
    let bot = bot(3);
    // The bot does not show its fleet during the game.
    assert!(bot.fleet().is_none());
    let targets = cells_of(&fleet(3));
    let human_fleet = fleet(99);
    let human = Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet, chosen: true };
    let (mut game, opening) = Game::new(bot, human, false);
    // The opening shows the boards; the bot has not shot.
    assert!(opening.contains("Your shots at my fleet") && !opening.contains("I shoot"), "{opening}");
    let mut text = String::new();
    for (i, cell) in targets.iter().enumerate() {
        assert_eq!(game.turn(), Turn::HumanShoots);
        text = game.handle(&cell.to_string()).unwrap();
        assert!(text.starts_with(&format!("You shoot {cell}: hit")), "{text}");
        if i + 1 < targets.len() {
            // The bot shot back at once, because the fleet is on screen.
            assert!(text.contains("I shoot "), "{text}");
        }
    }
    assert_eq!(game.turn(), Turn::Over { human_won: true });
    assert!(text.contains("You win after 17 shots"), "{text}");
    assert!(text.contains("My fleet was"), "{text}");
    assert_eq!(game.bot().knowledge().shots_fired(), 16);
    assert_eq!(game.bot().fleet(), Some(&fleet(3)));
}

#[test]
fn bad_input_in_a_game_changes_nothing() {
    let (mut game, _) = Game::new(bot(4), Human::OnPaper, false);
    for bad in ["", "banana", "K1", "m"] {
        assert!(game.handle(bad).unwrap().starts_with('!'), "{bad:?}");
        assert_eq!(game.turn(), Turn::HumanShoots);
    }
    assert_eq!(game.bot().incoming().len(), 0);
    game.handle("A1").unwrap();
    let Turn::BotWaits(cell) = game.turn() else { panic!() };
    // Now the bot waits for an answer; a cell is not an answer.
    assert!(game.handle("B2").unwrap().contains(&format!("First answer my shot at {cell}")));
    assert!(game.handle("s").unwrap().starts_with('!'));
    assert_eq!(game.turn(), Turn::BotWaits(cell));
    game.handle("m").unwrap();
    assert_eq!(game.turn(), Turn::HumanShoots);
    // The same cell twice is refused.
    assert!(game.handle("A1").unwrap().contains("shot before"));
    assert!(game.handle("q").is_none());
}

#[test]
fn the_bot_can_win_against_a_fleet_on_paper() {
    // The person keeps the fleet on paper and answers each shot of the bot.
    let paper = fleet(7);
    let mut referee = TargetBoard::new(paper);
    let the_bot = bot(5);
    // The person shoots only water, so the bot must win.
    let water: Vec<Cell> = Cell::all().filter(|c| fleet(5).occupied() & c.bit() == 0).collect();
    let mut next_human_shot = water.into_iter();
    let (mut game, opening) = Game::new(the_bot, Human::OnPaper, true);
    // The boards in the opening come before the first shot and are empty.
    let shot_at = opening.find("I shoot ").expect("the bot shoots first");
    let rows = opening[..shot_at].lines().filter(|l| l.trim_start().starts_with(|ch: char| ch.is_ascii_digit()));
    assert!(rows.clone().count() == 20 && rows.flat_map(|l| l.split_whitespace().skip(1)).all(|s| s == "."), "{opening}");
    loop {
        match game.turn() {
            Turn::BotWaits(cell) => {
                let answer = match referee.fire(cell).unwrap() {
                    Outcome::Miss => "m".to_string(),
                    Outcome::Hit => "h".to_string(),
                    Outcome::Sunk(kind) => format!("s {kind}"),
                };
                game.handle(&answer).unwrap();
            }
            Turn::HumanShoots => {
                game.handle(&next_human_shot.next().unwrap().to_string()).unwrap();
            }
            Turn::Over { human_won } => {
                assert!(!human_won);
                break;
            }
        }
    }
    assert!(referee.all_sunk());
}

#[test]
fn a_wrong_answer_on_paper_is_caught_when_it_cannot_be_true() {
    let (mut game, _) = Game::new(bot(6), Human::OnPaper, true);
    let Turn::BotWaits(cell) = game.turn() else { panic!() };
    // The first shot cannot sink a ship.
    let text = game.handle("s destroyer").unwrap();
    assert!(text.starts_with('!') && text.contains("does not fit"), "{text}");
    assert_eq!(game.turn(), Turn::BotWaits(cell));
}

#[test]
fn the_loop_plays_from_a_stream_of_lines() {
    let human_fleet = fleet(11);
    let human = Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet, chosen: true };
    let (game, opening) = Game::new(bot(8), human, false);
    let mut out = Vec::new();
    let game = run_loop(game, &opening, &b"A1\nwhat\n\xff\nb\nA2\r\nq\nA3\n"[..], &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.matches("You shoot ").count(), 2, "{text}");
    assert_eq!(text.matches("I shoot ").count(), 2, "{text}");
    assert_eq!(game.bot().incoming().len(), 2);
    assert!(text.contains("Your shots at my fleet"));
}

/// Answers the bot's shots truthfully from a hidden fleet, as a person would.
fn truthful(referee: &mut TargetBoard, cell: Cell) -> String {
    match referee.fire(cell).unwrap() {
        Outcome::Miss => "m".to_string(),
        Outcome::Hit => "h".to_string(),
        Outcome::Sunk(kind) => format!("s {kind}"),
    }
}

#[test]
fn a_slip_on_paper_can_be_taken_back_one_turn_later() {
    // The person answers the bot's first shot wrongly, shoots, sees the
    // bot's next shot, and only then notices the slip.
    let mut referee = TargetBoard::new(fleet(7));
    let (mut game, _) = Game::new(bot(5), Human::OnPaper, true);
    let Turn::BotWaits(first) = game.turn() else { panic!() };
    let truth = truthful(&mut referee, first);
    let slip = if truth == "m" { "h" } else { "m" };
    game.handle(slip).unwrap();
    assert_eq!(game.turn(), Turn::HumanShoots);
    game.handle("A1").unwrap();
    let Turn::BotWaits(second) = game.turn() else { panic!() };
    assert_ne!(first, second);

    let text = game.handle("u").unwrap();
    assert!(text.contains(&format!("Took back {first}")), "{text}");
    assert_eq!(game.turn(), Turn::BotWaits(first));
    assert_eq!(game.bot().knowledge().shots_fired(), 0);
    // The corrected answer goes to the first shot. Then the bot shoots
    // again, because the person has had their turn already.
    game.handle(&truth).unwrap();
    assert_eq!(game.bot().knowledge().shots_fired(), 1);
    assert_eq!(game.bot().knowledge().history()[0].0, first);
    assert!(matches!(game.turn(), Turn::BotWaits(_)), "{:?}", game.turn());
    assert_eq!(game.bot().incoming().len(), 1);

    // From here the game runs to the right end: the person shoots water.
    let water: Vec<Cell> = Cell::all().filter(|c| fleet(5).occupied() & c.bit() == 0 && c.index() != 0).collect();
    let mut water = water.into_iter();
    loop {
        match game.turn() {
            Turn::BotWaits(cell) => {
                let answer = truthful(&mut referee, cell);
                game.handle(&answer).unwrap();
            }
            Turn::HumanShoots => {
                game.handle(&water.next().unwrap().to_string()).unwrap();
            }
            Turn::Over { human_won } => {
                assert!(!human_won);
                break;
            }
        }
    }
    assert!(referee.all_sunk());
    // The bot never shot more than one cell ahead of the person.
    let (bot_shots, human_shots) = (game.bot().knowledge().shots_fired(), game.bot().incoming().len());
    assert!(bot_shots == human_shots || bot_shots == human_shots + 1, "{bot_shots} against {human_shots}");
}

#[test]
fn undo_on_the_persons_turn_asks_the_same_shot_again() {
    let (mut game, _) = Game::new(bot(5), Human::OnPaper, true);
    let Turn::BotWaits(first) = game.turn() else { panic!() };
    game.handle("m").unwrap();
    assert_eq!(game.turn(), Turn::HumanShoots);
    game.handle("u").unwrap();
    assert_eq!(game.turn(), Turn::BotWaits(first));
    game.handle("h").unwrap();
    // The person still has their turn: no extra shot for the bot.
    assert_eq!(game.turn(), Turn::HumanShoots);
    assert_eq!(game.bot().knowledge().history(), [(first, Outcome::Hit)]);
    // Nothing more to take back after one more undo.
    game.handle("u").unwrap();
    assert!(game.handle("u").unwrap().starts_with('!'));
    // On screen there is nothing to take back.
    let human_fleet = fleet(11);
    let human = Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet, chosen: true };
    let (mut game, _) = Game::new(bot(8), human, false);
    game.handle("A1").unwrap();
    assert!(game.handle("u").unwrap().starts_with('!'));
}

#[test]
fn a_mistaken_last_answer_on_paper_can_be_taken_back_in_the_loop() {
    // Script a whole paper game in which the person shoots water, then add a
    // wrong "sunk" at the end... simpler: the first sinking answer cannot end
    // the game, so check the loop on a real ending: after the bot wins, `u`
    // reopens the game and a new final answer ends it again.
    let mut referee = TargetBoard::new(fleet(7));
    let (mut probe, _) = Game::new(bot(5), Human::OnPaper, true);
    let water: Vec<Cell> = Cell::all().filter(|c| fleet(5).occupied() & c.bit() == 0).collect();
    let mut water = water.into_iter();
    let mut lines = Vec::new();
    loop {
        let line = match probe.turn() {
            Turn::BotWaits(cell) => truthful(&mut referee, cell),
            Turn::HumanShoots => water.next().unwrap().to_string(),
            Turn::Over { .. } => break,
        };
        probe.handle(&line).unwrap();
        lines.push(line);
    }
    let last = lines.last().unwrap().clone();
    assert!(last.starts_with("s "));
    // Replay through the loop, take the last answer back, and give it again.
    let script = format!("{}\nu\n{last}\n\n", lines.join("\n"));
    let (game, opening) = Game::new(bot(5), Human::OnPaper, true);
    let mut out = Vec::new();
    let game = run_loop(game, &opening, script.as_bytes(), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert_eq!(text.matches("I win after").count(), 2, "{text}");
    assert_eq!(text.matches("Took back").count(), 1);
    assert_eq!(game.turn(), Turn::Over { human_won: false });
}

#[test]
fn a_finished_game_is_remembered() {
    use battleship::memory::Memory;
    // On screen: the person's layout is known ship by ship.
    let human_fleet = fleet(99);
    let human = Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet.clone(), chosen: true };
    let (mut game, _) = Game::new(bot(3), human, false);
    let mut memory = Memory::new();
    assert!(!game.remember(&mut memory), "an open game is not remembered");
    assert_eq!(memory, Memory::new());
    let targets = cells_of(&fleet(3));
    for cell in &targets {
        game.handle(&cell.to_string()).unwrap();
    }
    assert!(game.remember(&mut memory));
    assert_eq!((memory.layouts(), memory.full_layouts(), memory.shot_games()), (1.0, 1.0, 1.0));
    for cell in Cell::all() {
        assert_eq!(memory.ship_count(cell) == 1.0, human_fleet.occupied() & cell.bit() != 0);
    }
    // The window of single layouts holds the game, ship by ship.
    assert_eq!(memory.recent().len(), 1);
    assert_eq!(memory.recent()[0].cells, human_fleet.occupied());
    assert!(memory.recent()[0].spots.is_some());
    // The person searched A1 first... the first target cell has place 1.
    assert_eq!(memory.mean_search_rank(targets[0]), Some(1.0));

    // A fleet that the program drew at random is not the person's habit:
    // the shots are remembered, the layout is not.
    let human = Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet.clone(), chosen: false };
    let (mut game, _) = Game::new(bot(3), human, false);
    for cell in &targets {
        game.handle(&cell.to_string()).unwrap();
    }
    let mut memory = Memory::new();
    assert!(game.remember(&mut memory));
    assert_eq!((memory.layouts(), memory.full_layouts(), memory.shot_games()), (0.0, 0.0, 1.0));
    assert!(memory.recent().is_empty(), "a drawn fleet does not enter the window");

    // On paper, after a win of the bot: the 17 cells are known, the ships are not.
    let mut referee = TargetBoard::new(fleet(7));
    let (mut game, _) = Game::new(bot(5), Human::OnPaper, true);
    let water: Vec<Cell> = Cell::all().filter(|c| fleet(5).occupied() & c.bit() == 0).collect();
    let mut water = water.into_iter();
    loop {
        match game.turn() {
            Turn::BotWaits(cell) => {
                let answer = truthful(&mut referee, cell);
                game.handle(&answer).unwrap();
            }
            Turn::HumanShoots => {
                game.handle(&water.next().unwrap().to_string()).unwrap();
            }
            Turn::Over { .. } => break,
        }
    }
    let mut memory = Memory::new();
    assert!(game.remember(&mut memory));
    assert_eq!((memory.layouts(), memory.full_layouts(), memory.shot_games()), (1.0, 0.0, 1.0));
    // In the window: the cells, and no ship spots.
    assert_eq!(memory.recent().len(), 1);
    assert_eq!(memory.recent()[0].cells, fleet(7).occupied());
    assert!(memory.recent()[0].spots.is_none());
    for cell in Cell::all() {
        assert_eq!(memory.ship_count(cell) == 1.0, fleet(7).occupied() & cell.bit() != 0);
    }
}

/// Shots a bot needs to sink a fleet, playing through the bot interface.
fn shots_to_sink(bot: &mut Bot, target: &Fleet) -> usize {
    let mut board = TargetBoard::new(target.clone());
    while !board.all_sunk() {
        let cell = bot.next_shot();
        let outcome = board.fire(cell).unwrap();
        bot.hear(cell, outcome).unwrap();
    }
    board.shots_fired()
}

#[test]
fn the_bot_of_a_game_uses_what_it_remembers_of_the_opponent() {
    use battleship::memory::Memory;
    use battleship::ui::play::learning_bot;
    // With nothing remembered it plays as the default bot with the same seed.
    let mut plain = bot(rand::RngCore::next_u64(&mut StdRng::seed_from_u64(1)));
    let mut fresh = learning_bot(&Memory::new(), true, &mut StdRng::seed_from_u64(1));
    assert_eq!(fresh.next_shot(), plain.next_shot());
    // A person who laid the same fleet in 20 games is found much sooner.
    let favourite = fleet(42);
    let mut memory = Memory::new();
    for _ in 0..20 {
        memory.record_layout(&favourite);
    }
    let needs_plain = shots_to_sink(&mut bot(1), &favourite);
    let needs_learned = shots_to_sink(&mut learning_bot(&memory, true, &mut StdRng::seed_from_u64(1)), &favourite);
    assert!(needs_learned <= 25 && needs_learned + 10 <= needs_plain, "{needs_learned} against {needs_plain}");
    // When the person plays other fleets this time, the bot still plays
    // legal games, and the false lead costs it a bounded number of shots.
    let (mut with_memory, mut without) = (0, 0);
    for seed in 43..63 {
        let other = fleet(seed);
        let mut learned = learning_bot(&memory, true, &mut StdRng::seed_from_u64(1));
        with_memory += shots_to_sink(&mut learned, &other);
        assert_eq!(learned.illegal_shots(), 0);
        without += shots_to_sink(&mut bot(1), &other);
    }
    assert!(with_memory <= without + 20 * 15, "{with_memory} against {without}");
}

#[test]
fn after_a_win_on_paper_the_person_can_type_the_fleet_in() {
    use battleship::memory::Memory;
    let human_fleet = fleet(7);
    let mut referee = TargetBoard::new(human_fleet.clone());
    let (mut game, _) = Game::new(bot(5), Human::OnPaper, false);
    let mut memory = Memory::new();
    assert!(game.remember_paper_fleet(&mut memory, &human_fleet).is_err(), "the game is not over");
    // The person shoots the bot's ships one cell after another and wins.
    let mut targets = cells_of(&fleet(5)).into_iter();
    loop {
        match game.turn() {
            Turn::BotWaits(cell) => {
                let answer = truthful(&mut referee, cell);
                game.handle(&answer).unwrap();
            }
            Turn::HumanShoots => {
                game.handle(&targets.next().unwrap().to_string()).unwrap();
            }
            Turn::Over { human_won } => {
                assert!(human_won);
                break;
            }
        }
    }
    assert!(game.fleet_is_unknown());
    assert!(game.remember(&mut memory));
    assert_eq!((memory.layouts(), memory.shot_games()), (0.0, 1.0));
    // A fleet that does not fit the answers of the game is refused.
    let wrong = (8..60).map(fleet).find(|f| game.remember_paper_fleet(&mut memory.clone(), f).is_err()).unwrap();
    let problem = game.remember_paper_fleet(&mut memory, &wrong).unwrap_err();
    assert!(problem.contains("does not fit the game"), "{problem}");
    assert_eq!(memory.layouts(), 0.0);
    assert!(memory.recent().is_empty(), "a refused fleet does not enter the window");
    // The true fleet is remembered, ship by ship.
    game.remember_paper_fleet(&mut memory, &human_fleet).unwrap();
    assert_eq!((memory.layouts(), memory.full_layouts()), (1.0, 1.0));
    assert_eq!(memory.recent().len(), 1);
    assert_eq!(memory.recent()[0].cells, human_fleet.occupied());
    assert!(memory.recent()[0].spots.is_some());
}

/// A paper game that the person wins at once, after the bot's shots got the
/// given answers. The bot's fleet is `fleet(5)`.
fn lost_paper_game(answers: &[&str]) -> Game {
    let (mut game, _) = Game::new(bot(5), Human::OnPaper, true);
    let mut answers = answers.iter();
    let mut targets = cells_of(&fleet(5)).into_iter();
    loop {
        match game.turn() {
            Turn::BotWaits(_) => {
                game.handle(answers.next().copied().unwrap_or("m")).unwrap();
            }
            Turn::HumanShoots => {
                game.handle(&targets.next().unwrap().to_string()).unwrap();
            }
            Turn::Over { human_won } => {
                assert!(human_won);
                return game;
            }
        }
    }
}

#[test]
fn a_typed_fleet_must_give_the_same_answers_as_the_game() {
    use battleship::memory::Memory;
    // The bot's first two shots, found by a dry run with misses only.
    let dry = lost_paper_game(&[]);
    let shots: Vec<Cell> = dry.bot().knowledge().history().iter().map(|(c, _)| *c).collect();
    let (first, second) = (shots[0], shots[1]);
    assert_ne!(first, second);
    // In the real game the person answers "hit" to the first shot and
    // "miss" to all others.
    let game = lost_paper_game(&["h"]);
    let history = game.bot().knowledge().history().to_vec();
    assert_eq!(history[0], (first, Outcome::Hit));
    let shot = |cell: Cell| history.iter().any(|(c, _)| *c == cell);
    // A fleet with a ship on the first cell and on no other shot cell fits.
    // Search the random fleets for one, and for the faults.
    let mut fits = None;
    let mut miss_on_ship = None;
    let mut hit_on_water = None;
    for seed in 0..20_000 {
        let f = fleet(seed);
        let on = |cell: Cell| f.occupied() & cell.bit() != 0;
        let others_clear = history[1..].iter().all(|(c, _)| !on(*c));
        if on(first) && others_clear && fits.is_none() {
            fits = Some(f);
        } else if on(first) && !others_clear && miss_on_ship.is_none() {
            miss_on_ship = Some(f);
        } else if !on(first) && hit_on_water.is_none() {
            hit_on_water = Some(f);
        }
    }
    let _ = shot;
    let mut memory = Memory::new();
    assert!(game.remember_paper_fleet(&mut memory, &hit_on_water.unwrap()).is_err());
    assert!(game.remember_paper_fleet(&mut memory, &miss_on_ship.unwrap()).is_err());
    assert_eq!(memory.layouts(), 0.0);
    if let Some(f) = fits {
        game.remember_paper_fleet(&mut memory, &f).unwrap();
        assert_eq!(memory.layouts(), 1.0);
    }
}

#[test]
fn a_typed_fleet_is_replayed_ship_by_ship() {
    use battleship::memory::Memory;
    // The person says "hit" twice for two cells next to each other and never
    // "sunk". A typed fleet with the destroyer on exactly these two cells
    // would have given "sunk destroyer" at the second, so it is refused.
    let dry = lost_paper_game(&["h"]);
    let history = dry.bot().knowledge().history().to_vec();
    let (first, second) = (history[0].0, history[1].0);
    assert!(first.neighbors().any(|n| n == second), "the bot shoots next to its hit");
    let game = lost_paper_game(&["h", "h"]);
    let history = game.bot().knowledge().history().to_vec();
    // Search the random fleets for one with the destroyer on exactly these
    // two cells and no other ship on a cell that was shot.
    let pair = first.bit() | second.bit();
    let shot_mask = history.iter().fold(0u128, |m, (c, _)| m | c.bit());
    let typed = (0..400_000)
        .map(fleet)
        .find(|f| f.mask(ShipKind::Destroyer) == pair && f.occupied() & shot_mask == pair)
        .expect("some random fleet has the destroyer there");
    let mut memory = Memory::new();
    let problem = game.remember_paper_fleet(&mut memory, &typed).unwrap_err();
    assert!(problem.contains("sunk"), "{problem}");
    assert_eq!(memory.layouts(), 0.0);
}

#[test]
fn each_part_of_the_memory_fades_only_when_a_game_adds_to_it() {
    use battleship::memory::Memory;
    let human_fleet = fleet(99);
    let mut start = Memory::new();
    start.record_layout(&fleet(98));
    start.record_shots(&[(Cell::parse("A1").unwrap(), Outcome::Miss)]);
    let play = |chosen: bool, finish: bool| {
        let human = Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet.clone(), chosen };
        let (mut game, _) = Game::new(bot(3), human, false);
        let targets = cells_of(&fleet(3));
        let count = if finish { targets.len() } else { 3 };
        for cell in &targets[..count] {
            game.handle(&cell.to_string()).unwrap();
        }
        let mut memory = start.clone();
        let done = game.remember(&mut memory);
        (done, memory)
    };
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    // The person's own fleet: both parts fade once and grow by one game.
    let (done, memory) = play(true, true);
    assert!(done && close(memory.layouts(), 1.98) && close(memory.shot_games(), 1.98), "{}", memory.summary());
    // A fleet the program drew: the layouts neither fade nor grow.
    let (done, memory) = play(false, true);
    assert!(done && close(memory.layouts(), 1.0) && close(memory.shot_games(), 1.98), "{}", memory.summary());
    // An open game changes nothing.
    let (done, memory) = play(true, false);
    assert!(!done);
    assert_eq!(memory, start);
}

#[test]
fn the_bot_of_a_game_places_by_the_remembered_search() {
    use battleship::memory::Memory;
    use battleship::ui::play::learning_bot;
    // A person who always searches row by row from the top left. The games
    // are recorded as pure search: all misses.
    let order: Vec<(Cell, Outcome)> = Cell::all().map(|c| (c, Outcome::Miss)).take(60).collect();
    let mut memory = Memory::new();
    for _ in 0..20 {
        memory.record_shots(&order);
    }
    // How many ship cells of the bot lie in the first five rows, which this
    // person searches first. The fleet is read through the bot's answers.
    let early_cells = |memory: &Memory, persons_fleet: bool| -> usize {
        (0..40u64)
            .map(|seed| {
                let mut bot = learning_bot(memory, persons_fleet, &mut StdRng::seed_from_u64(seed));
                // Sink the bot's fleet; then it shows it.
                for cell in Cell::all() {
                    let _ = bot.answer(cell);
                }
                let fleet = bot.fleet().expect("the fleet is sunk").clone();
                Cell::all().filter(|c| c.row() < 5 && fleet.occupied() & c.bit() != 0).count()
            })
            .sum()
    };
    let uniform = early_cells(&Memory::new(), true);
    let hidden = early_cells(&memory, true);
    // Uniform fleets have half of their 17 cells there: about 340 of 680.
    assert!((280..400).contains(&uniform), "{uniform}");
    assert!(hidden + 40 < uniform, "{hidden} against {uniform}");
    // The search habit counts also when the program draws the person's fleet.
    assert_eq!(early_cells(&memory, false), hidden);
    // With an empty memory the fleet is the one the default placer draws.
    let mut fresh = learning_bot(&Memory::new(), true, &mut StdRng::seed_from_u64(7));
    let mut rng = StdRng::seed_from_u64(7);
    let _shooter_seed = rand::RngCore::next_u64(&mut rng);
    let expected = UniformPlacer.place(&mut rng);
    // Sink the bot's fleet; then it shows it.
    for cell in Cell::all() {
        let _ = fresh.answer(cell);
    }
    assert_eq!(fresh.fleet(), Some(&expected));
}

#[test]
fn a_person_can_lay_the_fleet_out_step_by_step() {
    use battleship::ui::play::read_fleet;
    // Slips are refused with a reason, and the same ship is asked again.
    let input = "A1 h\nA1 v\nJ1 h\nzz\nB2 h\nc3 V\nD4:h\nH10 h\n";
    let mut out = Vec::new();
    let fleet = read_fleet(input.as_bytes(), &mut out).unwrap().unwrap();
    let expected = parse_fleet("carrier:A1:h,battleship:B2:h,cruiser:C3:v,submarine:D4:h,destroyer:H10:h").unwrap();
    assert_eq!(fleet, expected);
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("would lie on another ship"), "{text}");
    assert!(text.contains("leaves the board"), "{text}");
    assert!(text.contains("Enter a cell and h or v"), "{text}");
    // Quitting or the end of the input gives no fleet.
    assert_eq!(read_fleet("A1 h\nq\n".as_bytes(), Vec::new()).unwrap(), None);
    assert_eq!(read_fleet("A1 h\n".as_bytes(), Vec::new()).unwrap(), None);
}

#[test]
fn a_hint_uses_only_what_the_person_knows() {
    let human = || Human::OnScreen { board: TargetBoard::new(fleet(9)), fleet: fleet(9), chosen: false };
    let (mut game, _) = Game::new(bot(3), human(), false);
    let text = game.handle("hint").unwrap();
    // On an empty board the hint is the opening of the default strategy
    // with the seed of the hints (0 unless it is set).
    let opening = by_name(DEFAULT, 0).unwrap().next_shot(&battleship::strategy::Knowledge::new());
    assert!(text.starts_with(&format!("Hint: {opening}, hit chance ")), "{text}");
    // Another seed gives another search: over a few seeds the openings differ.
    let openings: std::collections::HashSet<String> = (1..12u64)
        .map(|seed| {
            let (mut game, _) = Game::new(bot(3), human(), false);
            game.set_hint_seed(seed);
            game.handle("hint").unwrap()
        })
        .collect();
    assert!(openings.len() > 3, "{openings:?}");
    assert_eq!(game.turn(), Turn::HumanShoots);
    assert!(game.bot().incoming().is_empty(), "a hint is not a shot");
    // After a hit the hint is a cell next to it.
    let target = cells_of(&fleet(3))[0];
    game.handle(&target.to_string()).unwrap();
    let text = game.handle("hint").unwrap();
    let cell = Cell::parse(text.trim_start_matches("Hint: ").split(',').next().unwrap()).unwrap();
    assert!(target.neighbors().any(|n| n == cell), "{text}");
    // On paper, while the bot waits for an answer, there is no hint.
    let (mut game, _) = Game::new(bot(3), Human::OnPaper, true);
    assert!(game.handle("hint").unwrap().starts_with('!'));

    // Two bots with different fleets that both have water on the same ten
    // cells give the same answers there, so the hints must be the same.
    let water: Vec<Cell> = Cell::all().filter(|c| (fleet(3).occupied() | fleet(4).occupied()) & c.bit() == 0).take(10).collect();
    assert_ne!(fleet(3), fleet(4));
    let (mut one, _) = Game::new(bot(3), human(), false);
    let (mut two, _) = Game::new(bot(4), human(), false);
    for cell in water {
        one.handle(&cell.to_string()).unwrap();
        two.handle(&cell.to_string()).unwrap();
        assert_eq!(one.handle("hint"), two.handle("hint"));
    }
}

#[test]
fn a_hint_is_never_a_cell_that_no_fleet_can_use() {
    // The person has sunk four ships of the bot and hit the carrier at A1,
    // with a miss at A2: the carrier lies on A1-E1. `density` alone would
    // pick a cell elsewhere.
    let bot_fleet = parse_fleet("carrier:A1:h,battleship:G4:h,cruiser:H8:h,submarine:H6:h,destroyer:I10:h").unwrap();
    let human = Human::OnScreen { board: TargetBoard::new(fleet(9)), fleet: fleet(9), chosen: false };
    let (mut game, _) = Game::new(Bot::new(by_name(DEFAULT, 1).unwrap(), bot_fleet), human, false);
    for cell in ["J10", "I10", "J8", "I8", "H8", "J6", "I6", "H6", "J4", "I4", "H4", "G4", "A1", "A2"] {
        game.handle(cell).unwrap();
    }
    assert_eq!(game.turn(), Turn::HumanShoots, "the game goes on");
    let text = game.handle("hint").unwrap();
    assert!(text.contains("hit chance 100%"), "{text}");
    let cell = Cell::parse(text.trim_start_matches("Hint: ").split(',').next().unwrap()).unwrap();
    assert!(cell.row() == 0 && (1..5).contains(&cell.col()), "{text}");
}

#[test]
fn a_cell_off_the_board_gets_its_own_message() {
    let human_fleet = fleet(99);
    let human = Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet, chosen: true };
    let (mut game, _) = Game::new(bot(3), human, false);
    for typo in ["Z9", "K1", "A0", "A11", "j12", "E55"] {
        let text = game.handle(typo).unwrap();
        assert!(text.contains(&format!("{} is not on the board", typo.to_uppercase())), "{typo}: {text}");
        assert!(text.contains("A to J") && text.contains("1 to 10"), "{text}");
    }
    // Anything else keeps the general message.
    for other in ["hello", "5E", "", "E 5 5"] {
        let text = game.handle(other).unwrap();
        assert!(!text.contains("not on the board") && text.contains("Enter a cell to shoot"), "{other}: {text}");
    }
    assert_eq!(game.turn(), Turn::HumanShoots);
    assert!(game.bot().incoming().is_empty());
}

#[test]
fn the_boards_follow_each_exchange_when_asked() {
    let human_fleet = fleet(99);
    let on_screen = || Human::OnScreen { board: TargetBoard::new(human_fleet.clone()), fleet: human_fleet.clone(), chosen: true };
    let miss = Cell::all().find(|c| fleet(3).occupied() & c.bit() == 0).unwrap().to_string();
    // Not asked: the answer is short, as before.
    let (mut game, _) = Game::new(bot(3), on_screen(), false);
    let text = game.handle(&miss).unwrap();
    assert!(!text.contains("my fleet"), "{text}");
    // Asked: both boards follow, side by side, so that they fit on a screen.
    let (mut game, _) = Game::new(bot(3), on_screen(), false);
    game.set_show_boards(true);
    let text = game.handle(&miss).unwrap();
    let head = text.lines().find(|l| l.contains("Your shots at my fleet")).expect(&text);
    assert!(head.contains("My shots at your fleet"), "the boards are not side by side: {text}");
    assert!(text.lines().count() <= 18, "{} lines", text.lines().count());
    // Each row shows the two boards: the person's miss and the bot's shot.
    let rows: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit())).collect();
    assert_eq!(rows.len(), 10, "{text}");
    assert_eq!(rows.iter().map(|r| r.matches('o').count() + r.matches('X').count()).sum::<usize>(), 2, "{text}");
    assert!(rows.iter().all(|r| r.chars().count() == rows[0].chars().count()));
    // Input that changes nothing shows no boards.
    for line in [miss.as_str(), "Z9", "hello", "hint"] {
        assert!(!game.handle(line).unwrap().contains("my fleet"), "{line}");
    }

    // On paper the exchange ends with the person's answer.
    let (mut game, _) = Game::new(bot(5), Human::OnPaper, false);
    game.set_show_boards(true);
    let miss = Cell::all().find(|c| fleet(5).occupied() & c.bit() == 0).unwrap().to_string();
    let text = game.handle(&miss).unwrap();
    assert!(matches!(game.turn(), Turn::BotWaits(_)));
    assert!(!text.contains("my fleet"), "the bot still waits: {text}");
    let text = game.handle("m").unwrap();
    assert!(text.contains("Your shots at my fleet") && text.contains("My shots at your fleet"), "{text}");
    // No letters of ships on a paper board.
    let rows: Vec<&str> = text.lines().filter(|l| l.trim_start().starts_with(|c: char| c.is_ascii_digit())).collect();
    assert!(rows.iter().all(|r| !r.contains(|c: char| "CBRSD".contains(c))), "{text}");
}
