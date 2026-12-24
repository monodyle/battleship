use crate::engine::layout::placements;
use crate::engine::{Cell, Outcome, FLEET, SIZE};
use crate::strategy::Knowledge;

/// The cells that surely belong to a sunk ship. A sunk ship lies on its
/// sinking cell and on cells that were hit before that shot. The cells that
/// all such places share are sure.
pub fn sunk_cells(knowledge: &Knowledge) -> u128 {
    // For each sunk ship: its length, its sinking cell, the hits up to that shot.
    let mut ships: Vec<(usize, u128, u128)> = Vec::new();
    let mut hits_so_far = 0u128;
    for &(cell, outcome) in knowledge.history() {
        if outcome.is_hit() {
            hits_so_far |= cell.bit();
        }
        if let Outcome::Sunk(kind) = outcome {
            ships.push((kind.len(), cell.bit(), hits_so_far));
        }
    }
    // What is sure of each ship. It starts with the sinking cell.
    let mut sure: Vec<u128> = ships.iter().map(|s| s.1).collect();
    // A place settled for one ship can settle another, so repeat until nothing changes.
    loop {
        let mut changed = false;
        for (i, &(len, sinking, hits)) in ships.iter().enumerate() {
            let others = sure.iter().enumerate().filter(|(j, _)| *j != i).fold(0u128, |m, (_, s)| m | s);
            let shared = placements(SIZE, SIZE, len)
                .into_iter()
                .filter(|mask| mask & sinking != 0 && mask & !hits == 0 && mask & others == 0)
                .fold(u128::MAX, |all, mask| all & mask);
            // No place at all means the answers do not fit; keep what is known.
            if shared != u128::MAX && sure[i] | shared != sure[i] {
                sure[i] |= shared;
                changed = true;
            }
        }
        if !changed {
            return sure.iter().fold(0, |m, s| m | s);
        }
    }
}

/// The board a player shoots at, as text: `.` open, `o` miss, `X` hit on a
/// ship that is afloat or not clear yet, `#` a cell of a sunk ship, `*` the
/// marked cell.
pub fn target_board(knowledge: &Knowledge, mark: Option<Cell>) -> String {
    let mut symbols = [b'.'; SIZE * SIZE];
    let sunk = sunk_cells(knowledge);
    for &(cell, outcome) in knowledge.history() {
        symbols[cell.index()] = match outcome {
            Outcome::Miss => b'o',
            _ if sunk & cell.bit() != 0 => b'#',
            _ => b'X',
        };
    }
    if let Some(cell) = mark {
        symbols[cell.index()] = b'*';
    }
    grid(&symbols)
}

/// A grid of one symbol per cell, with column letters and row numbers.
pub fn grid(symbols: &[u8; SIZE * SIZE]) -> String {
    let mut out = String::from("   ");
    for col in 0..SIZE {
        out.push(' ');
        out.push((b'A' + col as u8) as char);
    }
    out.push('\n');
    for row in 0..SIZE {
        out.push_str(&format!("{:>3}", row + 1));
        for col in 0..SIZE {
            out.push(' ');
            out.push(symbols[row * SIZE + col] as char);
        }
        out.push('\n');
    }
    out
}

/// One line on which ships are sunk and which are afloat.
pub fn fleet_status(knowledge: &Knowledge) -> String {
    let list = |sunk: bool| {
        let names: Vec<String> = FLEET
            .iter()
            .filter(|k| knowledge.is_sunk(**k) == sunk)
            .map(|k| format!("{} ({})", k.name(), k.len()))
            .collect();
        if names.is_empty() {
            "none".to_string()
        } else {
            names.join(", ")
        }
    };
    format!("Sunk: {}. Afloat: {}.", list(true), list(false))
}
