//! Acceptance tests for the rules of the game.

use battleship::engine::{
    Cell, Fleet, FleetError, Orientation, Outcome, Placement, ShipKind, ShotError, TargetBoard,
    FLEET,
};
use rand::rngs::StdRng;
use rand::SeedableRng;

fn place(kind: ShipKind, at: &str, orientation: Orientation) -> Placement {
    Placement { kind, origin: Cell::parse(at).unwrap(), orientation }
}

/// Carrier A1-E1, battleship A2-D2, cruiser A3-C3, submarine A4-C4, destroyer A5-B5.
fn stacked() -> Fleet {
    use Orientation::Horizontal as H;
    Fleet::new(&[
        place(ShipKind::Carrier, "A1", H),
        place(ShipKind::Battleship, "A2", H),
        place(ShipKind::Cruiser, "A3", H),
        place(ShipKind::Submarine, "A4", H),
        place(ShipKind::Destroyer, "A5", H),
    ])
    .unwrap()
}

fn c(s: &str) -> Cell {
    Cell::parse(s).unwrap()
}

#[test]
fn cells_parse_and_print() {
    assert_eq!(c("A1").index(), 0);
    assert_eq!(c("J10").index(), 99);
    assert_eq!(c(" b7 "), Cell::new(6, 1).unwrap());
    assert_eq!(c("B7").to_string(), "B7");
    assert_eq!(c("j10").to_string(), "J10");
    for bad in ["", "A", "7", "K1", "A0", "A11", "AA", "A1x", "A-1", "é1"] {
        assert_eq!(Cell::parse(bad), None, "{bad:?}");
    }
    for cell in Cell::all() {
        assert_eq!(Cell::parse(&cell.to_string()), Some(cell));
    }
}

#[test]
fn the_fleet_is_5_4_3_3_2() {
    let lens: Vec<usize> = FLEET.iter().map(|k| k.len()).collect();
    assert_eq!(lens, [5, 4, 3, 3, 2]);
}

#[test]
fn ships_may_touch() {
    // `stacked` has every ship against the next one.
    assert_eq!(stacked().occupied().count_ones(), 17);
}

#[test]
fn ships_may_not_overlap() {
    use Orientation::{Horizontal as H, Vertical as V};
    let err = Fleet::new(&[
        place(ShipKind::Carrier, "A1", H),
        place(ShipKind::Battleship, "C1", V),
        place(ShipKind::Cruiser, "A3", H),
        place(ShipKind::Submarine, "A4", H),
        place(ShipKind::Destroyer, "A5", H),
    ])
    .unwrap_err();
    assert_eq!(err, FleetError::Overlap(ShipKind::Carrier, ShipKind::Battleship));
}

#[test]
fn ships_must_stay_on_the_board() {
    use Orientation::{Horizontal as H, Vertical as V};
    let mut ships = vec![
        place(ShipKind::Carrier, "G1", H),
        place(ShipKind::Battleship, "A2", H),
        place(ShipKind::Cruiser, "A3", H),
        place(ShipKind::Submarine, "A4", H),
        place(ShipKind::Destroyer, "A5", H),
    ];
    assert_eq!(Fleet::new(&ships).unwrap_err(), FleetError::OutOfBounds(ShipKind::Carrier));
    ships[0] = place(ShipKind::Carrier, "F1", H); // F..J fits exactly
    assert!(Fleet::new(&ships).is_ok());
    ships[4] = place(ShipKind::Destroyer, "J10", V);
    assert_eq!(Fleet::new(&ships).unwrap_err(), FleetError::OutOfBounds(ShipKind::Destroyer));
}

#[test]
fn a_fleet_is_one_of_each_ship() {
    use Orientation::Horizontal as H;
    let four = [
        place(ShipKind::Carrier, "A1", H),
        place(ShipKind::Battleship, "A2", H),
        place(ShipKind::Cruiser, "A3", H),
        place(ShipKind::Submarine, "A4", H),
    ];
    assert_eq!(Fleet::new(&four).unwrap_err(), FleetError::WrongShips);
    let twice = [four[0], four[1], four[2], four[3], place(ShipKind::Cruiser, "A6", H)];
    assert_eq!(Fleet::new(&twice).unwrap_err(), FleetError::WrongShips);
}

#[test]
fn a_shot_is_a_miss_a_hit_or_a_sunk_ship() {
    let mut board = TargetBoard::new(stacked());
    assert_eq!(board.fire(c("J10")), Ok(Outcome::Miss));
    assert_eq!(board.fire(c("A5")), Ok(Outcome::Hit));
    assert_eq!(board.fire(c("B5")), Ok(Outcome::Sunk(ShipKind::Destroyer)));
    // The two ships of length 3 are told apart by name.
    for cell in ["A3", "B3"] {
        assert_eq!(board.fire(c(cell)), Ok(Outcome::Hit));
    }
    assert_eq!(board.fire(c("C3")), Ok(Outcome::Sunk(ShipKind::Cruiser)));
    assert_eq!(board.shots_fired(), 6);
    assert_eq!(board.history()[2], (c("B5"), Outcome::Sunk(ShipKind::Destroyer)));
}

#[test]
fn a_hit_does_not_name_the_ship() {
    // The shooter learns the ship only when it sinks.
    let mut board = TargetBoard::new(stacked());
    assert_eq!(board.fire(c("A1")), Ok(Outcome::Hit));
    assert_eq!(board.fire(c("A2")), Ok(Outcome::Hit));
}

#[test]
fn a_cell_can_be_shot_once() {
    let mut board = TargetBoard::new(stacked());
    board.fire(c("A1")).unwrap();
    board.fire(c("J10")).unwrap();
    assert_eq!(board.fire(c("A1")), Err(ShotError::AlreadyShot));
    assert_eq!(board.fire(c("J10")), Err(ShotError::AlreadyShot));
    // A refused shot changes nothing: the carrier still needs four more hits.
    assert_eq!(board.shots_fired(), 2);
    for cell in ["B1", "C1", "D1"] {
        assert_eq!(board.fire(c(cell)), Ok(Outcome::Hit));
    }
    assert_eq!(board.fire(c("E1")), Ok(Outcome::Sunk(ShipKind::Carrier)));
}

#[test]
fn the_board_keeps_the_fleet_hidden_until_the_game_is_over() {
    let mut board = TargetBoard::new(stacked());
    board.fire(c("A1")).unwrap();
    // The debug text shows the shots, not the fleet.
    let text = format!("{board:?}");
    assert!(text.contains("history"), "{text}");
    assert!(!text.contains("fleet") && !text.contains("Battleship"), "{text}");
    // The fleet does not come out while a ship is afloat.
    let mut board = board.reveal().unwrap_err();
    let occupied = stacked().occupied();
    let a1 = c("A1");
    for cell in Cell::all().filter(|x| occupied & x.bit() != 0 && *x != a1) {
        board.fire(cell).unwrap();
    }
    assert_eq!(board.reveal().unwrap(), stacked());
}

#[test]
fn the_game_ends_when_all_17_ship_cells_are_hit() {
    let fleet = stacked();
    let occupied = fleet.occupied();
    let mut board = TargetBoard::new(fleet);
    let mut sunk = Vec::new();
    for cell in Cell::all().filter(|c| occupied & c.bit() != 0) {
        assert!(!board.all_sunk());
        if let Outcome::Sunk(kind) = board.fire(cell).unwrap() {
            sunk.push(kind);
        }
    }
    assert!(board.all_sunk());
    assert_eq!(board.shots_fired(), 17);
    sunk.sort();
    assert_eq!(sunk, FLEET);
    assert_eq!(board.fire(c("J10")), Err(ShotError::GameOver));
}

#[test]
fn random_fleets_are_legal_and_repeat_with_the_seed() {
    for seed in 0..500 {
        let fleet = Fleet::random(&mut StdRng::seed_from_u64(seed));
        assert_eq!(fleet.occupied().count_ones(), 17);
        // The checked constructor accepts what the sampler made.
        assert_eq!(Fleet::new(fleet.placements()), Ok(fleet.clone()));
        assert_eq!(fleet, Fleet::random(&mut StdRng::seed_from_u64(seed)));
    }
    let a = Fleet::random(&mut StdRng::seed_from_u64(1));
    let b = Fleet::random(&mut StdRng::seed_from_u64(2));
    assert_ne!(a, b);
}

#[test]
fn random_fleets_give_every_layout_the_same_chance() {
    // Uniform layouts hold a ship on a centre cell 21.36% of the time and on
    // a corner 8.00% (heatmap, 20 million layouts). One-by-one placement
    // gives 22.35% and 7.43%, so a tolerance of 0.2 point tells them apart.
    let mut rng = StdRng::seed_from_u64(11);
    let n = 1_000_000;
    let (mut centre, mut corner) = (0u32, 0u32);
    let cells = |names: [&str; 4]| names.iter().fold(0u128, |m, s| m | c(s).bit());
    let (centre_mask, corner_mask) =
        (cells(["E5", "F5", "E6", "F6"]), cells(["A1", "J1", "A10", "J10"]));
    for _ in 0..n {
        let occupied = Fleet::random(&mut rng).occupied();
        centre += (occupied & centre_mask).count_ones();
        corner += (occupied & corner_mask).count_ones();
    }
    let (centre, corner) = (centre as f64 / (4 * n) as f64, corner as f64 / (4 * n) as f64);
    assert!((centre - 0.2136).abs() < 0.002, "centre share {centre}");
    assert!((corner - 0.0800).abs() < 0.002, "corner share {corner}");
}

#[test]
fn ship_names_parse() {
    assert_eq!(ShipKind::parse("carrier"), Some(ShipKind::Carrier));
    assert_eq!(ShipKind::parse("D"), Some(ShipKind::Destroyer));
    assert_eq!(ShipKind::parse("sub"), Some(ShipKind::Submarine));
    assert_eq!(ShipKind::parse("c"), None); // carrier or cruiser
    assert_eq!(ShipKind::parse(""), None);
}
