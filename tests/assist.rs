//! Acceptance tests for the battle helper: a person enters each answer and
//! gets the next shot.

use battleship::engine::{Cell, Fleet, Outcome, ShipKind, TargetBoard};
use battleship::strategy::{by_name, DEFAULT, STRATEGIES};
use battleship::ui::assist::{parse_outcome, run_loop, Reply, Session};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn c(s: &str) -> Cell {
    Cell::parse(s).unwrap()
}

fn session() -> Session {
    Session::new(by_name(DEFAULT, 1).unwrap())
}

#[test]
fn the_default_strategy_exists() {
    assert!(STRATEGIES.iter().any(|e| e.name == DEFAULT));
}

#[test]
fn it_suggests_a_shot_at_once_and_after_each_answer() {
    let mut s = session();
    let first = s.suggestion().unwrap();
    let Reply::Next(second) = s.handle("m") else { panic!("no next shot") };
    assert_ne!(first, second);
    assert_eq!(s.knowledge().history(), [(first, Outcome::Miss)]);
    assert_eq!(s.suggestion(), Some(second));
    let Reply::Next(third) = s.handle("hit") else { panic!("no next shot") };
    assert!(!s.knowledge().is_shot(third));
    assert_eq!(s.knowledge().history()[1], (second, Outcome::Hit));
}

#[test]
fn answers_have_short_and_long_forms() {
    assert_eq!(parse_outcome("m"), Ok(Outcome::Miss));
    assert_eq!(parse_outcome("miss"), Ok(Outcome::Miss));
    assert_eq!(parse_outcome("h"), Ok(Outcome::Hit));
    assert_eq!(parse_outcome("s destroyer"), Ok(Outcome::Sunk(ShipKind::Destroyer)));
    assert_eq!(parse_outcome("sunk car"), Ok(Outcome::Sunk(ShipKind::Carrier)));
    assert_eq!(parse_outcome("s sub"), Ok(Outcome::Sunk(ShipKind::Submarine)));
    assert!(parse_outcome("s").unwrap_err().contains("Which ship"));
    assert!(parse_outcome("s c").unwrap_err().contains("Which ship")); // carrier or cruiser
    assert!(parse_outcome("x").is_err());
    assert!(parse_outcome("m m m").is_err());
}

#[test]
fn the_person_may_shoot_another_cell() {
    let mut s = session();
    assert!(matches!(s.handle("C7 h"), Reply::Next(_)));
    assert!(matches!(s.handle("c8 s destroyer"), Reply::Next(_)));
    assert_eq!(
        s.knowledge().history(),
        [(c("C7"), Outcome::Hit), (c("C8"), Outcome::Sunk(ShipKind::Destroyer))]
    );
    // A cell without an answer is asked for, and nothing changes.
    assert!(matches!(s.handle("D1"), Reply::Problem(_)));
    assert_eq!(s.knowledge().shots_fired(), 2);
}

#[test]
fn wrong_input_changes_nothing_and_says_why() {
    let mut s = session();
    let before = s.suggestion();
    for bad in ["", "banana", "Z9 m", "A11 h", "s", "s boat", "h h"] {
        let Reply::Problem(text) = s.handle(bad) else { panic!("{bad:?} was accepted") };
        assert!(!text.is_empty());
    }
    assert_eq!(s.knowledge().shots_fired(), 0);
    assert_eq!(s.suggestion(), before);
    // The same cell twice.
    s.handle("A1 m");
    let Reply::Problem(text) = s.handle("A1 h") else { panic!() };
    assert!(text.contains("shot before"), "{text}");
    // A sunk ship with no hit next to it.
    let Reply::Problem(text) = s.handle("J10 s destroyer") else { panic!() };
    assert!(text.contains("does not fit"), "{text}");
    assert_eq!(s.knowledge().shots_fired(), 1);
}

#[test]
fn undo_takes_back_the_last_answer_and_asks_for_that_cell_again() {
    // Also with a strategy that chooses at random: the corrected answer must
    // land on the cell that was shot, not on a new suggestion.
    for name in [DEFAULT, "hunt", "random"] {
        let mut s = Session::new(by_name(name, 3).unwrap());
        let first = s.suggestion().unwrap();
        s.handle("m");
        assert!(matches!(s.handle("u"), Reply::Info(_)));
        assert_eq!(s.knowledge().shots_fired(), 0);
        assert_eq!(s.suggestion(), Some(first), "{name}");
        s.handle("h");
        assert_eq!(s.knowledge().history(), [(first, Outcome::Hit)], "{name}");
        // The same for a shot the person chose.
        s.handle("C7 m");
        s.handle("u");
        assert_eq!(s.suggestion(), Some(c("C7")));
        s.handle("h");
        assert_eq!(s.knowledge().history()[1], (c("C7"), Outcome::Hit), "{name}");
    }
    let mut s = session();
    assert!(matches!(s.handle("undo"), Reply::Problem(_)));
}

#[test]
fn a_board_of_misses_is_refused_before_it_is_full() {
    // 83 misses leave exactly the 17 cells of the fleet. One more cannot be.
    let mut s = session();
    let mut misses = 0;
    for cell in Cell::all() {
        match s.handle(&format!("{cell} m")) {
            Reply::Next(_) => misses += 1,
            Reply::Problem(text) => {
                assert!(text.contains("does not fit"), "{text}");
                break;
            }
            other => panic!("{other:?}"),
        }
    }
    assert_eq!(misses, 83);
    assert!(s.suggestion().is_some());
}

#[test]
fn a_finished_game_takes_no_more_answers() {
    let mut board = TargetBoard::new(Fleet::random(&mut StdRng::seed_from_u64(5)));
    let mut s = session();
    let mut log = Vec::new();
    while let Some(cell) = s.suggestion() {
        let outcome = board.fire(cell).unwrap();
        let text = match outcome {
            Outcome::Sunk(kind) => format!("s:{kind}"),
            Outcome::Hit => "h".to_string(),
            Outcome::Miss => "m".to_string(),
        };
        log.push(format!("{cell}:{text}"));
        s.handle(&text.replace(':', " "));
    }
    let shots = s.knowledge().shots_fired();
    let open = Cell::all().find(|c| !s.knowledge().is_shot(*c)).unwrap();
    for line in ["m".to_string(), format!("{open} m"), format!("{open} h")] {
        let Reply::Problem(text) = s.handle(&line) else { panic!("{line:?} was accepted") };
        assert!(text.contains("over"), "{text}");
    }
    assert_eq!(s.knowledge().shots_fired(), shots);
    // The same through a list of shots.
    let list = log.join(",");
    assert!(Session::with_shots(by_name(DEFAULT, 1).unwrap(), &list).is_ok());
    assert!(Session::with_shots(by_name(DEFAULT, 1).unwrap(), &format!("{list},{open}:m")).is_err());
}

#[test]
fn the_board_shows_every_answer_and_the_suggestion() {
    let mut s = session();
    s.handle("A1 m");
    s.handle("B2 h");
    s.handle("C2 s destroyer");
    let Reply::Info(board) = s.handle("b") else { panic!() };
    let rows: Vec<&str> = board.lines().collect();
    assert_eq!(rows[0].trim(), "A B C D E F G H I J");
    assert!(rows[1].starts_with("  1 o"), "{}", rows[1]);
    assert!(rows[2].starts_with("  2 . X #"), "{}", rows[2]);
    assert_eq!(board.matches('*').count(), 2); // the suggested cell and the legend
    assert!(board.contains("Sunk: destroyer (2)."));
    assert!(board.contains("Afloat: carrier (5), battleship (4), cruiser (3), submarine (3)."));
}

#[test]
fn a_whole_game_can_be_played_through_the_helper() {
    // The helper suggests, a hidden board answers, as a person would.
    for seed in 0..20 {
        let mut board = TargetBoard::new(Fleet::random(&mut StdRng::seed_from_u64(seed)));
        let mut s = Session::new(by_name(DEFAULT, seed).unwrap());
        let mut reply = Reply::Next(s.suggestion().unwrap());
        while let Reply::Next(cell) = reply {
            let line = match board.fire(cell).unwrap() {
                Outcome::Miss => "m".to_string(),
                Outcome::Hit => "h".to_string(),
                Outcome::Sunk(kind) => format!("s {kind}"),
            };
            reply = s.handle(&line);
        }
        assert_eq!(reply, Reply::Won { shots: board.shots_fired() });
        assert!(board.all_sunk());
        assert_eq!(s.suggestion(), None);
        assert!(matches!(s.handle("m"), Reply::Problem(_)));
        assert!(matches!(s.handle("n"), Reply::Next(_)));
        assert_eq!(s.knowledge().shots_fired(), 0);
    }
}

#[test]
fn a_game_can_start_from_a_list_of_shots() {
    let s = Session::with_shots(by_name(DEFAULT, 1).unwrap(), "E5:m, D4:h, D5:s:destroyer").unwrap();
    assert_eq!(s.knowledge().shots_fired(), 3);
    assert!(s.knowledge().is_sunk(ShipKind::Destroyer));
    assert!(s.suggestion().is_some());
    // Capital letters are fine, as in the prompt.
    let s = Session::with_shots(by_name(DEFAULT, 1).unwrap(), "e5:M,D4:H,D5:S:Destroyer").unwrap();
    assert!(s.knowledge().is_sunk(ShipKind::Destroyer));
    assert!(Session::with_shots(by_name(DEFAULT, 1).unwrap(), "E5").is_err());
    assert!(Session::with_shots(by_name(DEFAULT, 1).unwrap(), "E5:m,E5:h").is_err());
}

#[test]
fn the_loop_reads_lines_and_prints_the_next_shot() {
    let mut s = session();
    let first = s.suggestion().unwrap();
    let mut out = Vec::new();
    run_loop(&mut s, "m\nbanana\nq\nh\n".as_bytes(), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains(&format!("Next shot: {first}")), "{text}");
    assert!(text.contains("! I did not understand"), "{text}");
    assert_eq!(text.matches("Next shot:").count(), 3);
    // `q` stops the loop: the `h` after it is not read.
    assert_eq!(s.knowledge().shots_fired(), 1);

    // Bytes that are not text do not end the session.
    let mut s = session();
    let mut out = Vec::new();
    run_loop(&mut s, &b"\xff\xfe\nm\r\nh\n"[..], &mut out).unwrap();
    assert_eq!(s.knowledge().shots_fired(), 2);
}
