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
fn the_file_name_of_an_opponent_stays_in_the_folder() {
    let dir = std::path::Path::new("mem");
    assert_eq!(Memory::path_for(dir, "Anna").unwrap(), dir.join("anna.txt"));
    assert_eq!(Memory::path_for(dir, " uncle bob ").unwrap(), dir.join("uncle_bob.txt"));
    assert_eq!(Memory::path_for(dir, "../../etc/passwd").unwrap(), dir.join("______etc_passwd.txt"));
    assert!(Memory::path_for(dir, "").is_err());
    assert!(Memory::path_for(dir, &"x".repeat(65)).is_err());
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
    assert_eq!(order[c("E5").index()], 1.0);
    assert_eq!(order[c("C3").index()], 2.0);
    assert_eq!(order[c("H8").index()], 3.0);
    // The other 97 cells share the mean of the places 4 to 100.
    for cell in [c("C4"), c("D3"), c("E3"), c("A1")] {
        assert_eq!(order[cell.index()], 52.0);
    }
    // The places add up to 1 + 2 + ... + 100 whatever the shots were.
    assert_eq!(order.iter().sum::<f64>(), 5050.0);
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
    assert!(Memory::from_text(&good.replace("layouts 0", "layouts minus")).unwrap_err().contains("bad number"));
    assert!(Memory::from_text(&good.replace("layouts 0", "layouts -1")).unwrap_err().contains("bad number"));
    assert!(Memory::from_text(&format!("{good}spot boat A1 h 1\n")).unwrap_err().contains("bad ship"));
    assert!(Memory::from_text(&format!("{good}surprise 1\n")).unwrap_err().contains("unknown line"));
    assert!(Memory::from_text(&good.replace("ship_cells 0 ", "ship_cells ")).unwrap_err().contains("expected 100"));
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
    std::fs::write(&path, "garbage").unwrap();
    assert!(Memory::load(&path).unwrap_err().contains("anna.txt"));
    std::fs::remove_dir_all(&dir).unwrap();
}
