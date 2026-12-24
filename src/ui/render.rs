use crate::engine::{Cell, Outcome, FLEET, SIZE};
use crate::strategy::Knowledge;

/// The board a player shoots at, as text: `.` open, `o` miss, `X` hit,
/// `#` the shot that sank a ship, `*` the marked cell.
pub fn target_board(knowledge: &Knowledge, mark: Option<Cell>) -> String {
    let mut symbols = [b'.'; SIZE * SIZE];
    for &(cell, outcome) in knowledge.history() {
        symbols[cell.index()] = match outcome {
            Outcome::Miss => b'o',
            Outcome::Hit => b'X',
            Outcome::Sunk(_) => b'#',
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
