//! The battle helper. A person plays a real game somewhere else, enters the
//! answer to each shot here, and gets the next best shot.

use super::render::{fleet_status, target_board};
use crate::engine::{Cell, Outcome, ShipKind};
use crate::strategy::{Knowledge, Shooter};
use std::io::{BufRead, Write};
use std::time::{Duration, Instant};

pub const HELP: &str = "\
Enter the answer to the suggested shot:
  m                miss
  h                hit
  s <ship>         sunk, with the ship: carrier, battleship, cruiser, submarine, destroyer
                   (a short form works: s d, s car, s b, s cr, s sub)
If you shot another cell, put it first:  C7 m   C7 h   C7 s destroyer
Other commands:
  u   undo the last answer      b   show the board
  n   new game                  ?   this help          q   quit
";

/// What the helper says after one line of input.
#[derive(Debug, PartialEq)]
pub enum Reply {
    /// The answer was recorded; here is the next shot.
    Next(Cell),
    /// The answer was recorded and every ship is sunk.
    Won { shots: usize },
    /// Nothing changed; a text for the person.
    Info(String),
    /// The input was not understood or does not fit. Nothing changed.
    Problem(String),
    Quit,
}

/// The state of one helped game.
pub struct Session {
    shooter: Box<dyn Shooter>,
    knowledge: Knowledge,
    suggestion: Option<Cell>,
    /// How long the strategy took for the current suggestion.
    pub last_think: Duration,
}

impl Session {
    pub fn new(shooter: Box<dyn Shooter>) -> Session {
        let mut session =
            Session { shooter, knowledge: Knowledge::new(), suggestion: None, last_think: Duration::ZERO };
        session.think();
        session
    }

    /// Starts from a list of earlier shots, like `E5:m,D4:h,D5:s:destroyer`.
    pub fn with_shots(shooter: Box<dyn Shooter>, shots: &str) -> Result<Session, String> {
        let mut knowledge = Knowledge::new();
        for item in shots.split(',').map(str::trim).filter(|s| !s.is_empty()) {
            let mut parts = item.splitn(2, ':');
            let cell = parts.next().and_then(Cell::parse).ok_or(format!("{item:?}: no cell"))?;
            let answer = parts.next().ok_or(format!("{item:?}: no answer"))?.replace(':', " ");
            let outcome = parse_outcome(&answer).map_err(|e| format!("{item:?}: {e}"))?;
            knowledge.record(cell, outcome).map_err(|e| format!("{item:?}: {e}"))?;
        }
        let mut session = Session { shooter, knowledge, suggestion: None, last_think: Duration::ZERO };
        session.think();
        Ok(session)
    }

    pub fn knowledge(&self) -> &Knowledge {
        &self.knowledge
    }

    /// The shot the helper suggests now, or `None` when every ship is sunk.
    pub fn suggestion(&self) -> Option<Cell> {
        self.suggestion
    }

    fn think(&mut self) {
        self.suggestion = if self.knowledge.all_sunk() {
            None
        } else {
            let start = Instant::now();
            let cell = self.shooter.next_shot(&self.knowledge);
            self.last_think = start.elapsed();
            Some(cell)
        };
    }

    fn after_change(&mut self) -> Reply {
        self.think();
        match self.suggestion {
            Some(cell) => Reply::Next(cell),
            None => Reply::Won { shots: self.knowledge.shots_fired() },
        }
    }

    /// Handles one line of input.
    pub fn handle(&mut self, line: &str) -> Reply {
        let line = line.trim();
        let lower = line.to_ascii_lowercase();
        match lower.as_str() {
            "" => return Reply::Problem("Enter m, h, or s <ship>. ? shows all commands.".to_string()),
            "q" | "quit" | "exit" => return Reply::Quit,
            "?" | "help" => return Reply::Info(HELP.to_string()),
            "b" | "board" => return Reply::Info(self.board()),
            "n" | "new" => {
                self.knowledge = Knowledge::new();
                return self.after_change();
            }
            "u" | "undo" => {
                return match self.knowledge.undo() {
                    Some((cell, outcome)) => {
                        // The cell taken back is the open shot again, so
                        // that a bare answer corrects that shot.
                        self.suggestion = Some(cell);
                        Reply::Info(format!("Took back {cell}: {outcome}. What was the answer at {cell}?"))
                    }
                    None => Reply::Problem("There is nothing to undo.".to_string()),
                };
            }
            _ => {}
        }
        // An answer, with or without a cell in front.
        let (first, rest) = match lower.split_once(char::is_whitespace) {
            Some((first, rest)) => (first, rest.trim()),
            None => (lower.as_str(), ""),
        };
        if self.knowledge.all_sunk() {
            return Reply::Problem("The game is over. n starts a new game.".to_string());
        }
        let (cell, answer) = match Cell::parse(first) {
            // `h` alone is the answer "hit", not a cell: a cell needs a number.
            Some(cell) => (cell, rest.to_string()),
            None => match self.suggestion {
                Some(cell) => (cell, lower.clone()),
                None => return Reply::Problem("No cell is open.".to_string()),
            },
        };
        if answer.is_empty() {
            return Reply::Problem(format!("What was the answer at {cell}? Enter {cell} m, {cell} h, or {cell} s <ship>."));
        }
        let outcome = match parse_outcome(&answer) {
            Ok(outcome) => outcome,
            Err(message) => return Reply::Problem(message),
        };
        match self.knowledge.record(cell, outcome) {
            Ok(()) => self.after_change(),
            Err(error) => Reply::Problem(format!("{cell} {outcome}: {error}. Nothing was recorded.")),
        }
    }

    /// The board and the fleet status as text.
    pub fn board(&self) -> String {
        format!(
            "{}{}\n. open   o miss   X hit   # sinking shot   * suggested shot\n",
            target_board(&self.knowledge, self.suggestion),
            fleet_status(&self.knowledge)
        )
    }
}

/// Reads an answer: `m`, `h`, or `s <ship>`.
pub fn parse_outcome(text: &str) -> Result<Outcome, String> {
    let text = text.to_ascii_lowercase();
    let mut words = text.split_whitespace();
    let kind = words.next().unwrap_or("");
    let ship = words.next();
    if words.next().is_some() {
        return Err(format!("Too many words in {text:?}."));
    }
    match (kind, ship) {
        ("m" | "miss", None) => Ok(Outcome::Miss),
        ("h" | "hit", None) => Ok(Outcome::Hit),
        ("s" | "sunk", Some(name)) => ShipKind::parse(name).map(Outcome::Sunk).ok_or(format!(
            "Which ship is {name:?}? Use carrier, battleship, cruiser, submarine, or destroyer."
        )),
        ("s" | "sunk", None) => {
            Err("Which ship was sunk? For example: s destroyer".to_string())
        }
        _ => Err(format!("I did not understand {text:?}. Enter m, h, or s <ship>. ? shows all commands.")),
    }
}

/// Runs the helper on a stream of lines until `q` or the end of the input.
pub fn run_loop(
    session: &mut Session,
    mut input: impl BufRead,
    mut output: impl Write,
) -> std::io::Result<()> {
    writeln!(output, "Battle helper. Enter the answer to each shot. ? shows the commands.\n")?;
    write!(output, "{}", session.board())?;
    prompt(session, &mut output)?;
    let mut bytes = Vec::new();
    loop {
        bytes.clear();
        if input.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(());
        }
        // Bytes that are not text become a line the helper does not understand.
        match session.handle(&String::from_utf8_lossy(&bytes)) {
            Reply::Next(_) => {
                write!(output, "\n{}", session.board())?;
            }
            Reply::Won { shots } => {
                write!(output, "\n{}", session.board())?;
                writeln!(output, "All five ships are sunk after {shots} shots. n starts a new game, q quits.")?;
            }
            Reply::Info(text) => writeln!(output, "{}", text.trim_end())?,
            Reply::Problem(text) => writeln!(output, "! {text}")?,
            Reply::Quit => return Ok(()),
        }
        prompt(session, &mut output)?;
    }
}

fn prompt(session: &Session, output: &mut impl Write) -> std::io::Result<()> {
    match session.suggestion() {
        Some(cell) => write!(
            output,
            "Next shot: {cell}   (found in {:.1} ms)\n{cell}> ",
            session.last_think.as_secs_f64() * 1e3
        )?,
        None => write!(output, "> ")?,
    }
    output.flush()
}
