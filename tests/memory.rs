//! Acceptance tests for the memory of an opponent.

use battleship::engine::{Cell, Fleet, Orientation, Outcome, ShipKind};
use battleship::memory::{search_order, Memory};
use battleship::ui::play::parse_fleet;
use rand::rngs::StdRng;
use rand::SeedableRng;

fn c(s: &str) -> Cell {
    Cell::parse(s).unwrap()
}

const STACKED: &str = "carrier:A1:h, battleship:A2:h, cruiser:A3:h, submarine:A4:h, destroyer:A5:h";

#[test]
fn it_counts_where_the_opponent_puts_ships() {
    let mut memory = Memory::new();
    let fleet = parse_fleet(STACKED).unwrap();
    memory.record_layout(&fleet);
    memory.record_layout(&fleet);
    memory.record_layout(&parse_fleet(&STACKED.replace("destroyer:A5:h", "destroyer:I10:h")).unwrap());
    assert_eq!(memory.layouts(), 3.0);
    assert_eq!(memory.ship_count(c("A1")), 3.0);
    assert_eq!(memory.ship_count(c("A5")), 2.0);
    assert_eq!(memory.ship_count(c("J10")), 1.0);
    assert_eq!(memory.ship_count(c("E5")), 0.0);
    assert_eq!(memory.spot_count(ShipKind::Destroyer, (c("A5"), Orientation::Horizontal)), 2.0);
    assert_eq!(memory.spot_count(ShipKind::Destroyer, (c("I10"), Orientation::Horizontal)), 1.0);
    assert_eq!(memory.spot_count(ShipKind::Destroyer, (c("A5"), Orientation::Vertical)), 0.0);
    assert_eq!(memory.spot_count(ShipKind::Carrier, (c("A1"), Orientation::Horizontal)), 3.0);
}

#[test]
fn ship_cells_alone_can_be_recorded() {
    // After a win on paper the bot knows the 17 cells, not the ships.
    let fleet = parse_fleet(STACKED).unwrap();
    let mut memory = Memory::new();
    memory.record_ship_cells(fleet.occupied());
    memory.record_ship_cells(c("A1").bit() | c("A2").bit()); // not a fleet: ignored
    memory.record_layout(&fleet);
    assert_eq!((memory.layouts(), memory.full_layouts()), (2.0, 1.0));
    assert_eq!(memory.ship_count(c("A1")), 2.0);
    assert_eq!(memory.spot_count(ShipKind::Carrier, (c("A1"), Orientation::Horizontal)), 1.0);
    assert_eq!(Memory::from_text(&memory.to_text()).unwrap(), memory);
}

#[test]
fn every_opponent_has_a_file_of_its_own_inside_the_folder() {
    let dir = std::path::Path::new("mem");
    let file = |name: &str| Memory::path_for(dir, name).unwrap();
    assert_eq!(file("Anna"), dir.join("anna.txt"));
    assert_eq!(file(" ANNA "), file("anna"));
    // Names that differ get different files, also with other alphabets.
    let names = ["uncle bob", "uncle_bob", "\u{410}\u{43d}\u{43d}\u{430}", "\u{41e}\u{43b}\u{435}\u{433}", "a/b", "a.b", "a%2fb"];
    let files: std::collections::HashSet<_> = names.iter().map(|n| file(n)).collect();
    assert_eq!(files.len(), names.len());
    // No name leaves the folder.
    for name in ["../../etc/passwd", "..", "/abs", "a\\b", "x\0y"] {
        let path = file(name);
        assert_eq!(path.parent(), Some(dir), "{name:?}");
        let text = path.file_name().unwrap().to_str().unwrap().to_string();
        assert!(!text.contains("..") && !text.contains('/') && !text.contains('\\'), "{text}");
    }
    assert!(Memory::path_for(dir, "").is_err());
    assert!(Memory::path_for(dir, &"x".repeat(200)).is_err());
}

#[test]
fn the_search_order_leaves_out_shots_that_follow_a_hit() {
    let shots = [
        (c("E5"), Outcome::Miss),
        (c("C3"), Outcome::Hit),
        (c("C4"), Outcome::Miss), // next to the hit: not a search shot
        (c("D3"), Outcome::Hit),  // next to the hit
        (c("E3"), Outcome::Miss), // next to the second hit
        (c("H8"), Outcome::Miss),
    ];
    let order = search_order(&shots);
    assert_eq!(order[c("E5").index()], Some(1.0));
    assert_eq!(order[c("C3").index()], Some(2.0));
    assert_eq!(order[c("H8").index()], Some(3.0));
    // Shots that follow a hit say nothing about the search.
    for cell in [c("C4"), c("D3"), c("E3")] {
        assert_eq!(order[cell.index()], None);
    }
    // The 94 cells never shot share the mean of the places 4 to 97.
    assert_eq!(order[c("A1").index()], Some(50.5));
    assert_eq!(order.iter().flatten().count(), 97);
}

#[test]
fn after_a_ship_is_sunk_the_search_goes_on() {
    let sunk = Outcome::Sunk(ShipKind::Destroyer);
    let shots = [
        (c("C3"), Outcome::Hit),
        (c("C4"), sunk),
        (c("C5"), Outcome::Miss), // next to a sunk ship: a search shot again
        (c("H8"), Outcome::Hit),
        (c("B3"), Outcome::Miss), // next to the sunk ship, while H8 is open: still search
        (c("H9"), Outcome::Miss), // next to the open hit: not search
    ];
    let order = search_order(&shots);
    assert_eq!(order[c("C3").index()], Some(1.0));
    assert_eq!(order[c("C4").index()], None);
    assert_eq!(order[c("C5").index()], Some(2.0));
    assert_eq!(order[c("H8").index()], Some(3.0));
    assert_eq!(order[c("B3").index()], Some(4.0));
    assert_eq!(order[c("H9").index()], None);
}

#[test]
fn the_search_order_of_a_scanner_does_not_depend_on_the_fleet_it_shoots_at() {
    // An opponent who scans A1, B1, C1, ... row by row, and shoots around
    // each hit first. Whatever fleet it meets, no cell may look "late"
    // just because a ship lay next to it.
    let mut memory = Memory::new();
    for seed in 0..40 {
        let fleet = Fleet::random(&mut StdRng::seed_from_u64(seed));
        let mut board = battleship::engine::TargetBoard::new(fleet);
        let mut shots: Vec<(Cell, Outcome)> = Vec::new();
        let mut shot = 0u128;
        // Stop after 30 shots, as a game that the bot won would.
        while shots.len() < 30 && !board.all_sunk() {
            let follow = shots
                .iter()
                .rev()
                .filter(|(_, o)| o.is_hit())
                .flat_map(|(cell, _)| cell.neighbors())
                .find(|n| shot & n.bit() == 0);
            let cell = follow.or_else(|| Cell::all().find(|x| shot & x.bit() == 0)).unwrap();
            shot |= cell.bit();
            shots.push((cell, board.fire(cell).unwrap()));
        }
        memory.record_shots(&shots);
    }
    // The first row is scanned first in every game. Each of its cells is a
    // search shot in most games, and its mean place is early.
    for col in 0..10 {
        let cell = Cell::new(0, col).unwrap();
        let rank = memory.mean_search_rank(cell).unwrap();
        assert!(rank < 25.0, "{cell}: mean place {rank}");
        assert!(memory.search_games(cell) >= 10.0, "{cell}");
    }
    // The last row is never reached in 30 shots: late in every game.
    assert!(memory.mean_search_rank(c("E10")).unwrap() > 40.0);
}

#[test]
fn it_remembers_where_the_opponent_shoots_first() {
    let mut memory = Memory::new();
    assert_eq!(memory.mean_search_rank(c("A1")), None);
    memory.record_shots(&[(c("A1"), Outcome::Miss), (c("B2"), Outcome::Miss)]);
    memory.record_shots(&[(c("B2"), Outcome::Miss), (c("A1"), Outcome::Miss)]);
    memory.record_shots(&[]); // a game without shots is not counted
    assert_eq!(memory.shot_games(), 2.0);
    assert_eq!(memory.mean_search_rank(c("A1")), Some(1.5));
    assert_eq!(memory.mean_search_rank(c("B2")), Some(1.5));
    assert_eq!(memory.mean_search_rank(c("J10")), Some(51.5));
    // A cell that was only ever shot after a hit has no place.
    let mut memory = Memory::new();
    memory.record_shots(&[(c("A1"), Outcome::Hit), (c("A2"), Outcome::Miss)]);
    assert_eq!(memory.mean_search_rank(c("A2")), None);
    assert_eq!(memory.search_games(c("A2")), 0.0);
    assert_eq!(memory.search_games(c("A1")), 1.0);
}

#[test]
fn fading_makes_old_games_count_less() {
    let mut memory = Memory::new();
    let fleet = parse_fleet(STACKED).unwrap();
    memory.record_layout(&fleet);
    memory.fade(0.5);
    memory.record_layout(&fleet);
    assert_eq!(memory.layouts(), 1.5);
    assert_eq!(memory.ship_count(c("A1")), 1.5);
    assert_eq!(memory.spot_count(ShipKind::Carrier, (c("A1"), Orientation::Horizontal)), 1.5);
}

#[test]
fn the_text_form_keeps_everything() {
    let mut memory = Memory::new();
    let mut rng = StdRng::seed_from_u64(4);
    for i in 0..30 {
        if i % 7 == 0 {
            memory.fade(0.9);
        }
        memory.record_layout(&Fleet::random(&mut rng));
        memory.record_shots(&[(c("A1"), Outcome::Miss), (c("J10"), Outcome::Hit), (c("E5"), Outcome::Miss)]);
    }
    let text = memory.to_text();
    assert_eq!(Memory::from_text(&text).unwrap(), memory);
    assert_eq!(Memory::from_text(&Memory::new().to_text()).unwrap(), Memory::new());
}

#[test]
fn a_broken_file_is_refused_with_a_reason() {
    assert!(Memory::from_text("").is_err());
    assert!(Memory::from_text("something else").is_err());
    let good = Memory::new().to_text();
    let bad = |text: String| Memory::from_text(&text).unwrap_err();
    assert!(bad(good.replace("layouts 0", "layouts minus")).contains("bad number"));
    assert!(bad(good.replace("layouts 0", "layouts -1")).contains("bad number"));
    assert!(bad(format!("{good}spot boat A1 h 1\n")).contains("bad ship"));
    assert!(bad(format!("{good}surprise 1\n")).contains("unknown line"));
    assert!(bad(good.replace("ship_cells 0 ", "ship_cells ")).contains("expected 100"));
    // A line cut in the middle of a letter is named, not a crash.
    assert!(bad(good.replace("ship_cells 0 0 0 0 0", "ship_cells 00000000\u{e9} 1")).contains("ship_cells"));
    // A file that was cut off, or that has a line twice.
    assert!(bad("battleship memory 1\nlayouts 0\n".to_string()).contains("missing"));
    assert!(bad(format!("{good}layouts 0\n")).contains("twice"));
    // Counts that do not agree with each other.
    assert!(bad(good.replace("\nlayouts 0", "\nlayouts 9")).contains("17 cells per layout"));
    assert!(bad(format!("{good}spot carrier A1 h 1\n")).contains("do not add up"));
    // A spot off the board.
    let mut memory = Memory::new();
    memory.record_layout(&parse_fleet(STACKED).unwrap());
    let text = memory.to_text();
    assert!(text.contains("spot carrier A1 h 1"));
    assert!(bad(text.replace("spot carrier A1 h 1", "spot carrier J10 h 1")).contains("leaves the board"));
    assert!(bad(text.replace("spot carrier A1 h 1", "spot carrier A1 h 0.5\nspot carrier A1 h 0.5")).contains("twice"));
}

#[test]
fn it_is_saved_to_a_file_and_loaded_again() {
    let dir = std::env::temp_dir().join(format!("battleship-memory-test-{}", std::process::id()));
    let path = dir.join("sub").join("anna.txt");
    // A missing file is an empty memory.
    assert_eq!(Memory::load(&path).unwrap(), Memory::new());
    let mut memory = Memory::new();
    memory.record_layout(&parse_fleet(STACKED).unwrap());
    memory.record_shots(&[(c("A1"), Outcome::Miss)]);
    memory.save(&path).unwrap();
    assert_eq!(Memory::load(&path).unwrap(), memory);
    // Saving again replaces the file.
    memory.record_layout(&parse_fleet(STACKED).unwrap());
    memory.save(&path).unwrap();
    assert_eq!(Memory::load(&path).unwrap().layouts(), 2.0);
    // No temporary file is left behind.
    let left: Vec<_> = std::fs::read_dir(path.parent().unwrap()).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, [std::ffi::OsString::from("anna.txt")]);
    Memory::check_writable(&path).unwrap();
    assert!(Memory::check_writable(&path.join("below-a-file").join("x.txt")).is_err());
    std::fs::write(&path, "garbage").unwrap();
    assert!(Memory::load(&path).unwrap_err().contains("anna.txt"));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_summary_is_short_after_fading() {
    let mut memory = Memory::new();
    assert_eq!(memory.summary(), "0 layouts (0 ship by ship) and the shots of 0 games");
    let fleet = Fleet::random(&mut StdRng::seed_from_u64(1));
    for _ in 0..3 {
        memory.fade(0.98);
        memory.record_layout(&fleet);
    }
    assert_eq!(memory.summary(), "2.9 layouts (2.9 ship by ship) and the shots of 0 games (older games count less)");
}

#[test]
fn a_version_1_file_still_loads() {
    // Written out by hand, as the program before turn 007 saved one game.
    let row = |cells: &str, value: &str| {
        let words: Vec<&str> = Cell::all().map(|x| if cells.split(' ').any(|name| c(name) == x) { value } else { "0" }).collect();
        words.join(" ")
    };
    let lines = [
        "battleship memory 1".to_string(),
        "layouts 0.98".to_string(),
        format!("ship_cells {}", row("A1 B1 C1 D1 E1 A2 B2 C2 D2 A3 B3 C3 A4 B4 C4 A5 B5", "0.98")),
        "full_layouts 0.98".to_string(),
        "spot carrier A1 h 0.98".to_string(),
        "spot battleship A2 h 0.98".to_string(),
        "spot cruiser A3 h 0.98".to_string(),
        "spot submarine A4 h 0.98".to_string(),
        "spot destroyer A5 h 0.98".to_string(),
        "shot_games 1".to_string(),
        format!("search_rank {}", row("J10", "1")),
        format!("search_seen {}", row("J10", "1")),
    ];
    let text = lines.join("\n") + "\n";
    let mut memory = Memory::from_text(&text).unwrap();
    assert_eq!((memory.layouts(), memory.full_layouts(), memory.shot_games()), (0.98, 0.98, 1.0));
    assert_eq!(memory.spot_count(ShipKind::Cruiser, (c("A3"), Orientation::Horizontal)), 0.98);
    assert_eq!(memory.mean_search_rank(c("J10")), Some(1.0));
    assert!(memory.recent().is_empty());
    // It is saved as version 2, and new games add single layouts.
    memory.record_layout(&parse_fleet(STACKED).unwrap());
    assert!(memory.to_text().starts_with("battleship memory 2\n"));
    assert_eq!(memory.recent().len(), 1);
    assert_eq!(Memory::from_text(&memory.to_text()).unwrap(), memory);
    // Version 1 never had single layouts.
    assert!(Memory::from_text(&format!("{text}recent 0.5 A1:h A2:h A3:h A4:h A5:h\n")).is_err());
}

#[test]
fn single_layouts_that_do_not_fit_are_refused() {
    let fleet = parse_fleet(STACKED).unwrap();
    let mut memory = Memory::new();
    memory.record_layout(&fleet);
    memory.record_ship_cells(fleet.occupied());
    let text = memory.to_text();
    let bad = |from: &str, to: &str| {
        assert!(text.contains(from), "{from:?} in {text}");
        Memory::from_text(&text.replace(from, to)).unwrap_err()
    };
    assert!(bad("recent 1 A1:h", "recent 1 J10:h").contains("leaves the board"));
    assert!(bad("recent 1 A1:h", "recent 1 A1:x").contains("bad direction"));
    assert!(bad("recent 1 A1:h", "recent 1 A1").contains("bad ship"));
    assert!(bad("recent 1 A1:h", "recent -1 A1:h").contains("bad number"));
    assert!(bad("recent 1 A1:h", "recent 9 A1:h").contains("not part of the counts"));
    assert!(bad("recent 1 A1:h", "recent 1 F1:h").contains("not part of the counts"));
    assert!(bad("recent 1 A1:h", "recent 1 A2:h").contains("17 cells"));
    assert!(bad("recent_cells 1 A1 ", "recent_cells 1 ").contains("17 cells"));
    assert!(bad("recent 1 A1:h A2:h", "recent 1 A1:h").contains("unknown line"));
}
