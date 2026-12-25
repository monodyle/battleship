//! The battle helper. A person plays a real game somewhere else, enters the
//! answer to each shot here, and gets the next best shot.

use super::render::{fleet_status, target_board};
use crate::engine::{Cell, Outcome, ShipKind, FLEET};
use crate::strategy::{some_layout_fits, Knowledge, Posterior, Shooter};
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
  c   show the hit chance of every open cell, in percent
  n   new game                  ?   this help          q   quit
The default strategy suggests one of the good shots, in another order in each
game, so that an opponent cannot learn where you look first.
Now and then another cell has a slightly higher hit chance.
Early in a game the chances are estimates and can be off by about 1 point.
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
    /// Makes the shooter of the next game, for `n`. Without it the same
    /// shooter plays on.
    renew: Option<Box<dyn FnMut() -> Box<dyn Shooter>>>,
    /// Counts the fleets that fit the answers, for the hit chances.
    judge: Posterior,
    /// The chance of a ship in each cell. `None` when no fleet fits the
    /// answers, or when the game is over.
    chances: Option<[f64; 100]>,
    /// How long the helper took for the current suggestion and its chances.
    pub last_think: Duration,
}

impl Session {
    pub fn new(shooter: Box<dyn Shooter>) -> Session {
        Session::from_knowledge(shooter, Knowledge::new())
    }

    fn from_knowledge(shooter: Box<dyn Shooter>, knowledge: Knowledge) -> Session {
        let mut session = Session {
            shooter,
            knowledge,
            suggestion: None,
            renew: None,
            judge: Posterior::new(),
            chances: None,
            last_think: Duration::ZERO,
        };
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
        Ok(Session::from_knowledge(shooter, knowledge))
    }

    /// Sets how the shooter of a new game is made. `n` then starts with a
    /// new shooter, which can search in another order.
    pub fn renew_with(&mut self, make: impl FnMut() -> Box<dyn Shooter> + 'static) {
        self.renew = Some(Box::new(make));
    }

    pub fn knowledge(&self) -> &Knowledge {
        &self.knowledge
    }

    /// The shot the helper suggests now, or `None` when every ship is sunk.
    pub fn suggestion(&self) -> Option<Cell> {
        self.suggestion
    }

    /// False when no fleet fits the answers: one of them must be wrong.
    pub fn answers_fit(&self) -> bool {
        if self.knowledge.all_sunk() {
            some_layout_fits(&self.knowledge)
        } else {
            self.chances.is_some()
        }
    }

    /// When no fleet fits the answers: the cells where another answer
    /// (miss, hit, or sunk with any ship) lets some fleet fit again. If one
    /// answer was a slip, it is at one of these cells. Empty when the
    /// answers fit, or when no single change repairs the board.
    pub fn suspects(&self) -> Vec<Cell> {
        if self.answers_fit() {
            return Vec::new();
        }
        let mut history = self.knowledge.history().to_vec();
        let others = [Outcome::Miss, Outcome::Hit].into_iter().chain(FLEET.into_iter().map(Outcome::Sunk));
        let mut found = Vec::new();
        for at in 0..history.len() {
            let (cell, given) = history[at];
            let repairs = others.clone().filter(|o| *o != given).any(|other| {
                history[at] = (cell, other);
                Knowledge::from_history(&history).is_ok_and(|k| some_layout_fits(&k))
            });
            history[at] = (cell, given);
            if repairs {
                found.push(cell);
            }
        }
        found
    }

    /// The chance of a hit at an open cell, from 0 to 1. `None` when no
    /// fleet fits the answers or the game is over.
    pub fn hit_chance(&self, cell: Cell) -> Option<f64> {
        self.chances.map(|chances| chances[cell.index()])
    }

    /// The open cells with the highest hit chance, best first, without the
    /// suggested cell.
    pub fn alternatives(&self, count: usize) -> Vec<(Cell, f64)> {
        let Some(chances) = self.chances else { return Vec::new() };
        let mut cells: Vec<(Cell, f64)> = self
            .knowledge
            .open_cells()
            .filter(|cell| Some(*cell) != self.suggestion)
            .map(|cell| (cell, chances[cell.index()]))
            .filter(|(_, chance)| *chance > 0.0)
            .collect();
        cells.sort_by(|a, b| b.1.partial_cmp(&a.1).expect("a chance is a number").then(a.0.index().cmp(&b.0.index())));
        cells.truncate(count);
        cells
    }

    fn think(&mut self) {
        self.chances = None;
        self.suggestion = if self.knowledge.all_sunk() {
            None
        } else {
            let start = Instant::now();
            let (cell, chances) = advise(self.shooter.as_mut(), &self.judge, &self.knowledge);
            self.chances = chances;
            self.last_think = start.elapsed();
            Some(cell)
        };
    }

    /// The hit chance of every open cell in percent, as a board.
    pub fn chance_board(&self) -> String {
        let Some(chances) = self.chances else {
            return "No hit chances: no fleet fits the answers, or the game is over.".to_string();
        };
        let mut out = String::from("    ");
        for col in 0..10u8 {
            out.push_str(&format!("{:>4}", (b'A' + col) as char));
        }
        out.push('\n');
        for row in 0..10 {
            out.push_str(&format!("{:>4}", row + 1));
            for col in 0..10 {
                let cell = Cell::new(row, col).expect("on the board");
                if self.knowledge.is_shot(cell) {
                    out.push_str("   -");
                } else {
                    out.push_str(&format!("{:>4.0}", chances[cell.index()] * 100.0));
                }
            }
            out.push('\n');
        }
        out.push_str("Chance of a hit in percent. - marks a cell that was shot.\n");
        out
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
            "c" | "chances" => return Reply::Info(self.chance_board()),
            "n" | "new" => {
                self.knowledge = Knowledge::new();
                if let Some(make) = &mut self.renew {
                    self.shooter = make();
                }
                return self.after_change();
            }
            "u" | "undo" => {
                return match self.knowledge.undo() {
                    Some((cell, outcome)) => {
                        // The cell taken back is the open shot again, so
                        // that a bare answer corrects that shot.
                        self.suggestion = Some(cell);
                        let start = Instant::now();
                        self.chances = self.judge.chances(&self.knowledge);
                        self.last_think = start.elapsed();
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
            "{}{}\n. open   o miss   X hit   # sunk ship   * suggested shot\n",
            target_board(&self.knowledge, self.suggestion),
            fleet_status(&self.knowledge)
        )
    }
}

/// The advice for a position: the cell to shoot, and the chance of a ship in
/// each cell (`None` when no fleet fits the answers). The strategy picks the
/// cell. If it picks one that no fitting fleet uses, the most likely cell is
/// the better advice and takes its place. Call it only while a ship is afloat.
pub fn advise(shooter: &mut dyn Shooter, judge: &Posterior, knowledge: &Knowledge) -> (Cell, Option<[f64; 100]>) {
    let mut cell = shooter.next_shot(knowledge);
    let chances = judge.chances(knowledge);
    if let Some(chances) = chances {
        if chances[cell.index()] <= 0.0 {
            let best = knowledge.open_cells().max_by(|a, b| {
                chances[a.index()].partial_cmp(&chances[b.index()]).expect("a chance is a number").then(b.index().cmp(&a.index()))
            });
            cell = best.unwrap_or(cell);
        }
    }
    (cell, chances)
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
                if !session.answers_fit() {
                    writeln!(output, "! No fleet fits these answers, so one of them must be wrong. u takes back the last one.")?;
                    suspects_line(session, &mut output)?;
                }
                writeln!(output, "All five ships are sunk after {shots} shots. n starts a new game, q quits.")?;
            }
            Reply::Info(text) => writeln!(output, "{}", text.trim_end())?,
            Reply::Problem(text) => writeln!(output, "! {text}")?,
            Reply::Quit => return Ok(()),
        }
        prompt(session, &mut output)?;
    }
}

/// Says where a single other answer would make the board fit again.
fn suspects_line(session: &Session, output: &mut impl Write) -> std::io::Result<()> {
    let suspects: Vec<String> = session.suspects().iter().map(|c| c.to_string()).collect();
    if !suspects.is_empty() {
        writeln!(output, "! I checked: another answer at one of these cells makes the board fit: {}.", suspects.join(", "))?;
    }
    Ok(())
}

fn prompt(session: &Session, output: &mut impl Write) -> std::io::Result<()> {
    let Some(cell) = session.suggestion() else {
        write!(output, "> ")?;
        return output.flush();
    };
    let think = session.last_think.as_secs_f64() * 1e3;
    match session.hit_chance(cell) {
        Some(chance) => {
            writeln!(output, "Next shot: {cell}   hit chance {:.0}%   (found in {think:.1} ms)", chance * 100.0)?;
            let others: Vec<String> =
                session.alternatives(3).iter().map(|(c, p)| format!("{c} {:.0}%", p * 100.0)).collect();
            if !others.is_empty() {
                writeln!(output, "Other cells by hit chance: {}. c shows all.", others.join(", "))?;
            }
        }
        None => {
            writeln!(output, "! No fleet fits these answers, so one of them must be wrong.")?;
            suspects_line(session, output)?;
            writeln!(output, "! b shows the board. u takes back the last answer; repeat it to go further back.")?;
            writeln!(output, "Next shot, as a guess: {cell}   (found in {think:.1} ms)")?;
        }
    }
    write!(output, "{cell}> ")?;
    output.flush()
}
