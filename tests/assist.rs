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
    // Both cells of the sunk destroyer are marked, not only the sinking shot.
    assert!(rows[2].starts_with("  2 . # #"), "{}", rows[2]);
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

#[test]
fn a_hit_of_an_unclear_ship_stays_a_plain_hit() {
    use battleship::ui::render::sunk_cells;
    // B2, C2, D2 are hits, then C2's neighbour E2 sinks the destroyer: it
    // lies on D2-E2, the only place through E2 on earlier hits. B2 and C2
    // stay open hits.
    let mut s = session();
    for line in ["B2 h", "C2 h", "D2 h", "E2 s destroyer"] {
        assert!(matches!(s.handle(line), Reply::Next(_)), "{line}");
    }
    let cell = |name: &str| battleship::engine::Cell::parse(name).unwrap().bit();
    assert_eq!(sunk_cells(s.knowledge()), cell("D2") | cell("E2"));
    // A cruiser sunk at the crossing of two lines of hits is not clear:
    // only the sinking cell is sure.
    let mut s = session();
    for line in ["E4 h", "E6 h", "D5 h", "F5 h", "E5 s cruiser"] {
        assert!(matches!(s.handle(line), Reply::Next(_)), "{line}");
    }
    assert_eq!(sunk_cells(s.knowledge()), cell("E5"));
    let Reply::Info(board) = s.handle("b") else { panic!() };
    assert_eq!(board.lines().nth(5).unwrap(), "  5 . . . X # X . . . .");
    // Two places are left for this cruiser, C5-E5 and D5-F5. D5 is in both.
    let mut s = session();
    for line in ["C5 h", "D5 h", "F5 h", "E5 s cruiser"] {
        assert!(matches!(s.handle(line), Reply::Next(_)), "{line}");
    }
    assert_eq!(sunk_cells(s.knowledge()), cell("D5") | cell("E5"));
}

#[test]
fn the_helper_gives_the_hit_chance_and_other_cells() {
    let mut s = session();
    let first = s.suggestion().unwrap();
    // On an empty board a middle cell holds a ship in about 21% of the fleets.
    let chance = s.hit_chance(first).unwrap();
    assert!((0.17..0.25).contains(&chance), "{chance}");
    let others = s.alternatives(3);
    assert_eq!(others.len(), 3);
    assert!(others.iter().all(|(cell, _)| *cell != first));
    assert!(others.windows(2).all(|w| w[0].1 >= w[1].1));
    // After a hit the cells next to it are far more likely.
    s.handle("h");
    let next = s.suggestion().unwrap();
    assert!(s.hit_chance(next).unwrap() > 0.3);
    let Reply::Info(board) = s.handle("c") else { panic!() };
    assert_eq!(board.lines().count(), 12);
    assert_eq!(board.matches("   -").count(), 1);
}

#[test]
fn the_helper_says_when_no_fleet_fits_the_answers() {
    // A hit at A1 with misses at B1 and A2: no ship can lie on A1.
    let mut s = session();
    s.handle("A1 h");
    assert!(s.answers_fit());
    s.handle("B1 m");
    assert!(s.answers_fit());
    // The answer is recorded all the same: the wrong one may be older.
    assert!(matches!(s.handle("A2 m"), Reply::Next(_)));
    assert!(!s.answers_fit());
    assert!(s.suggestion().is_some());
    assert!(s.hit_chance(s.suggestion().unwrap()).is_none());
    // Taking the answer back repairs it, at once.
    s.handle("u");
    assert!(s.answers_fit());
    assert_eq!(s.suggestion().unwrap().to_string(), "A2");
    assert!(s.hit_chance(s.suggestion().unwrap()).unwrap() > 0.99);
    s.handle("A2 h");
    assert!(s.answers_fit());

    let mut out = Vec::new();
    let mut s = session();
    run_loop(&mut s, "A1 h\nB1 m\nA2 m\nq\n".as_bytes(), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("No fleet fits these answers"), "{text}");
}

#[test]
fn the_helper_never_suggests_a_cell_that_no_fleet_can_use() {
    // Only the carrier is afloat, A1 is an open hit, and the misses leave
    // A1-E1 as its only place. `density` alone answers a cell elsewhere.
    let shots = "J10:h,I10:s:destroyer,J8:h,I8:h,H8:s:cruiser,J6:h,I6:h,H6:s:submarine,J4:h,I4:h,H4:h,G4:s:battleship,A1:h,A2:m";
    let s = Session::with_shots(by_name("density", 1).unwrap(), shots).unwrap();
    let cell = s.suggestion().unwrap();
    assert_eq!(cell.to_string().chars().last(), Some('1'), "{cell}");
    assert!(cell.row() == 0 && (1..5).contains(&cell.col()), "{cell}");
    assert!((s.hit_chance(cell).unwrap() - 1.0).abs() < 1e-9);
}

#[test]
fn undo_brings_the_old_chances_back() {
    let mut s = session();
    let first = s.suggestion().unwrap();
    let before = s.hit_chance(first).unwrap();
    for answer in ["m", "h"] {
        s.handle(answer);
        s.handle("u");
        assert_eq!(s.suggestion(), Some(first));
        assert_eq!(s.hit_chance(first), Some(before), "after {answer} and undo");
    }
}

#[test]
fn a_win_that_no_fleet_fits_is_reported() {
    // The destroyer is sunk on A1-B1. Later the carrier is said to be sunk
    // at E1 with hits on C1 and D1 only: it would need A1 and B1 too. The
    // stray hits on G9 and H9 belong to no ship. The count of hits is right,
    // so only the search for a fleet can see the fault.
    let shots = "A1:h,B1:s:destroyer,G9:h,H9:h,A3:h,B3:h,C3:s:cruiser,A5:h,B5:h,C5:s:submarine,A7:h,B7:h,C7:h,D7:s:battleship,C1:h,D1:h";
    let mut s = Session::with_shots(by_name(DEFAULT, 1).unwrap(), shots).unwrap();
    assert!(matches!(s.handle("E1 s carrier"), Reply::Won { .. }));
    assert!(!s.answers_fit());
    // Undoing the last shot of a clean game gives no warning.
    let mut s = session();
    let mut board = TargetBoard::new(Fleet::random(&mut StdRng::seed_from_u64(4)));
    while let Some(cell) = s.suggestion() {
        let answer = match board.fire(cell).unwrap() {
            Outcome::Miss => "m".to_string(),
            Outcome::Hit => "h".to_string(),
            Outcome::Sunk(kind) => format!("s {}", kind.name()),
        };
        s.handle(&answer);
    }
    assert!(s.answers_fit());
    s.handle("u");
    assert!(s.answers_fit());
}

#[test]
fn a_new_game_can_start_with_a_new_shooter() {
    // Without a maker, `n` keeps the shooter: the same opening again.
    let mut s = Session::new(by_name(DEFAULT, 5).unwrap());
    let first = s.suggestion().unwrap();
    s.handle("m");
    assert_eq!(s.handle("n"), Reply::Next(first));
    // With a maker, each new game gets the next shooter.
    let mut seed = 5u64;
    let mut s = Session::new(by_name(DEFAULT, 5).unwrap());
    s.renew_with(move || {
        seed += 1;
        by_name(DEFAULT, seed).unwrap()
    });
    let mut openings = std::collections::HashSet::new();
    openings.insert(s.suggestion().unwrap());
    for _ in 0..12 {
        let Reply::Next(cell) = s.handle("n") else { panic!() };
        openings.insert(cell);
    }
    assert!(openings.len() > 3, "{openings:?}");
}

fn suspects_after(lines: &[&str]) -> Vec<String> {
    let mut s = session();
    for line in lines {
        s.handle(line);
    }
    assert!(!s.answers_fit(), "{lines:?} still fit");
    s.suspects().iter().map(|c| c.to_string()).collect()
}

#[test]
fn the_helper_names_the_cells_where_another_answer_repairs_the_board() {
    // A hit at A1 with misses at B1 and A2: no ship can lie on A1. Any one
    // of the three answers may be the slip; the far misses cannot be.
    let mut s = session();
    for line in ["J10 m", "A1 h", "H7 m", "B1 m"] {
        s.handle(line);
    }
    assert!(s.suspects().is_empty(), "the answers still fit");
    assert_eq!(suspects_after(&["J10 m", "A1 h", "H7 m", "B1 m", "A2 m"]), ["A1", "B1", "A2"]);

    // A false miss before a sinking: the destroyer lay on A1-A2, and A1 was
    // answered "miss". Taking an answer away would not find it; another
    // answer at A1 does.
    let names = suspects_after(&["J10 h", "A1 m", "B2 h", "A2 s destroyer", "B3 h", "B4 h", "B5 s battleship"]);
    assert!(names.contains(&"A1".to_string()), "{names:?}");
    // A cell where no other answer can be true is not named: with A2 a
    // plain hit, A1 cannot be anything else.
    let names = suspects_after(&["A1 h", "A2 h", "B1 m", "B2 m", "A3 m"]);
    assert!(!names.contains(&"A1".to_string()) && !names.is_empty(), "{names:?}");

    let mut out = Vec::new();
    let mut s = session();
    run_loop(&mut s, "J10 m\nA1 h\nH7 m\nB1 m\nA2 m\nq\n".as_bytes(), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    assert!(text.contains("another answer at one of these cells makes the board fit: A1, B1, A2"), "{text}");

    // A game that was "won" with answers no fleet fits names them too.
    let won = "A1 h\nB1 h\nC1 h\nD1 h\nE1 s carrier\nA3 h\nB3 h\nC3 h\nD3 s battleship\nA5 h\nB5 h\nC5 s cruiser\n\
               J10 h\nA9 h\nB9 h\nB10 s destroyer\nC9 s submarine\nq\n";
    let mut out = Vec::new();
    let mut s = session();
    run_loop(&mut s, won.as_bytes(), &mut out).unwrap();
    let text = String::from_utf8(out).unwrap();
    let line = text.lines().find(|l| l.contains("another answer at one of these cells")).expect(&text);
    assert!(line.contains("B10"), "{line}");

    // Two slips: no single answer repairs the board, so none is named.
    let mut s = session();
    for line in ["A1 h", "B1 m", "A2 m", "J10 h", "I10 m", "J9 m"] {
        s.handle(line);
    }
    assert!(!s.answers_fit());
    assert!(s.suspects().is_empty());
}
