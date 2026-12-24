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
fn undo_takes_back_the_last_answer() {
    let mut s = session();
    s.handle("h");
    s.handle("m");
    assert!(matches!(s.handle("u"), Reply::Info(_)));
    assert_eq!(s.knowledge().shots_fired(), 1);
    // The helper suggests again for the position before the answer.
    assert!(!s.knowledge().is_shot(s.suggestion().unwrap()));
    assert!(matches!(s.handle("u"), Reply::Info(_)));
    assert!(matches!(s.handle("undo"), Reply::Problem(_)));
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
}
