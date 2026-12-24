//! A full game in the terminal: a person against the bot.
//!
//! The person's fleet is either kept by the program, which then answers the
//! bot's shots itself, or kept on paper, and the person answers each shot.

use super::assist::parse_outcome;
use super::render::{fleet_status, grid, target_board};
use crate::bot::Bot;
use crate::engine::{Cell, Fleet, Orientation, Outcome, Placement, ShipKind, TargetBoard, FLEET, SIZE};
use crate::learner::{LearnConfig, Learner};
use crate::memory::Memory;
use rand::RngCore;
use std::io::{BufRead, Write};

pub const HELP: &str = "\
Enter a cell to shoot, like E5.
When the bot shoots and your fleet is on paper, answer m (miss), h (hit),
or s <ship> (sunk: carrier, battleship, cruiser, submarine, destroyer).
Both boards are shown after each exchange of shots (not with --no-boards).
Other commands:  b  show the boards with the list of ships    ?  this help    q  quit
                 hint  the cell the battle helper would shoot, with its hit chance
                 u  take back your last answer to a shot of the bot (fleet on paper)
";

/// The bot for a game against an opponent it remembers. It places its
/// fleet where this opponent searched late in earlier games. If
/// `persons_fleet` is true, it also shoots first where this opponent put
/// ships before; a fleet that the program draws has nothing to do with
/// those. With an empty memory it plays as the default bot.
pub fn learning_bot(memory: &Memory, persons_fleet: bool, rng: &mut dyn RngCore) -> Bot {
    let config = LearnConfig { use_layouts: persons_fleet, ..LearnConfig::ON };
    let learner = Learner::new(memory.clone(), config);
    let shooter = learner.shooter(rng.next_u64());
    let fleet = learner.place(rng);
    Bot::new(shooter, fleet)
}

/// Where the person's fleet is.
pub enum Human {
    /// The program holds the fleet and answers the bot's shots. `chosen`
    /// says whether the person laid the fleet out; if the program drew it
    /// at random, it says nothing about the person.
    OnScreen { board: TargetBoard, fleet: Fleet, chosen: bool },
    /// The person holds the fleet and answers the bot's shots.
    OnPaper,
}

#[derive(Copy, Clone, PartialEq, Eq, Debug)]
pub enum Turn {
    /// The person enters a shot.
    HumanShoots,
    /// The bot has shot at this cell and waits for the answer.
    BotWaits(Cell),
    Over { human_won: bool },
}

pub struct Game {
    bot: Bot,
    human: Human,
    turn: Turn,
    /// After an undo: the bot was waiting for an answer to a later shot, so
    /// it shoots again once the corrected answer is in.
    bot_owes_a_shot: bool,
    /// The seed of the hints in this game. It has nothing to do with the
    /// bot's fleet.
    hint_seed: u64,
    /// Show both boards after each exchange of shots.
    show_boards: bool,
}

impl Game {
    /// Starts a game. The text shows the boards and, if the bot moves
    /// first, its first shot.
    pub fn new(bot: Bot, human: Human, bot_first: bool) -> (Game, String) {
        let mut game = Game { bot, human, turn: Turn::HumanShoots, bot_owes_a_shot: false, hint_seed: 0, show_boards: false };
        let mut text = game.boards();
        if bot_first {
            game.bot_shoots(&mut text);
        }
        (game, text)
    }

    /// Sets the seed of the hints, so that they search in another order in
    /// each game.
    pub fn set_hint_seed(&mut self, seed: u64) {
        self.hint_seed = seed;
    }

    /// With `true`, both boards follow each exchange of shots, side by side.
    pub fn set_show_boards(&mut self, show: bool) {
        self.show_boards = show;
    }

    pub fn turn(&self) -> Turn {
        self.turn
    }

    pub fn bot(&self) -> &Bot {
        &self.bot
    }

    /// Handles one line of input and returns the text to show.
    /// `None` means the person quit.
    pub fn handle(&mut self, line: &str) -> Option<String> {
        let line = line.trim().to_ascii_lowercase();
        let mut text = String::new();
        match line.as_str() {
            "q" | "quit" | "exit" => return None,
            "?" | "help" => return Some(HELP.to_string()),
            "b" | "board" | "boards" => return Some(self.boards()),
            "u" | "undo" => return Some(self.undo()),
            "hint" => return Some(self.hint()),
            _ => {}
        }
        let shots_before = self.bot.incoming().len() + self.bot.knowledge().history().len();
        match self.turn {
            Turn::Over { .. } => text.push_str("The game is over. q quits.\n"),
            Turn::HumanShoots => match Cell::parse(&line) {
                None if looks_like_a_cell(&line) => text.push_str(&format!(
                    "! {} is not on the board. The columns are A to J, the rows 1 to 10.\n",
                    line.to_ascii_uppercase()
                )),
                None => text.push_str("! Enter a cell to shoot, like E5. ? shows all commands.\n"),
                Some(cell) => match self.bot.answer(cell) {
                    Err(error) => text.push_str(&format!("! {cell}: {error}.\n")),
                    Ok(outcome) => {
                        text.push_str(&match outcome {
                            Outcome::Miss => format!("You shoot {cell}: miss.\n"),
                            Outcome::Hit => format!("You shoot {cell}: hit!\n"),
                            Outcome::Sunk(kind) => format!("You shoot {cell}: hit. You sank my {kind}!\n"),
                        });
                        if self.bot.has_lost() {
                            self.turn = Turn::Over { human_won: true };
                            text.push_str(&self.ending());
                        } else {
                            self.bot_shoots(&mut text);
                        }
                    }
                },
            },
            Turn::BotWaits(cell) => match parse_outcome(&line) {
                Err(_) if Cell::parse(&line).is_some() => {
                    text.push_str(&format!("! First answer my shot at {cell}: m, h, or s <ship>.\n"))
                }
                Err(message) => text.push_str(&format!("! {message}\n")),
                Ok(outcome) => self.bot_hears(cell, outcome, &mut text),
            },
        }
        // An exchange is complete when a shot was taken and the bot does
        // not wait for an answer.
        let shots = self.bot.incoming().len() + self.bot.knowledge().history().len();
        if self.show_boards && shots != shots_before && !matches!(self.turn, Turn::BotWaits(_)) {
            text.push_str(&self.boards_side_by_side());
        }
        Some(text)
    }

    /// The bot takes its shot. With the fleet on screen the answer comes at
    /// once; with the fleet on paper the game waits for the person.
    fn bot_shoots(&mut self, text: &mut String) {
        let cell = self.bot.next_shot();
        match &mut self.human {
            Human::OnPaper => {
                text.push_str(&format!("I shoot {cell}. What is the answer? (m, h, s <ship>)\n"));
                self.turn = Turn::BotWaits(cell);
            }
            Human::OnScreen { board, .. } => {
                let outcome = board.fire(cell).expect("the bot shoots legal cells");
                self.bot_hears(cell, outcome, text);
            }
        }
    }

    fn bot_hears(&mut self, cell: Cell, outcome: Outcome, text: &mut String) {
        if let Err(error) = self.bot.hear(cell, outcome) {
            text.push_str(&format!(
                "! {cell} {outcome}: {error}. Check your board and answer again. If an earlier answer was wrong, u takes back the last one.\n"
            ));
            self.turn = Turn::BotWaits(cell);
            return;
        }
        if matches!(self.human, Human::OnScreen { .. }) {
            text.push_str(&match outcome {
                Outcome::Miss => format!("I shoot {cell}: miss.\n"),
                Outcome::Hit => format!("I shoot {cell}: hit!\n"),
                Outcome::Sunk(kind) => format!("I shoot {cell}: hit. I sank your {kind}!\n"),
            });
        }
        if self.bot.has_won() {
            self.turn = Turn::Over { human_won: false };
            text.push_str(&self.ending());
        } else if std::mem::take(&mut self.bot_owes_a_shot) {
            self.bot_shoots(text);
        } else {
            self.turn = Turn::HumanShoots;
        }
    }

    /// Writes what this game showed about the person into a memory: the
    /// person's shots, and the person's layout as far as it is known.
    /// Returns false while the game is not over.
    pub fn remember(&self, memory: &mut crate::memory::Memory) -> bool {
        if !matches!(self.turn, Turn::Over { .. }) {
            return false;
        }
        // Old games count a little less with each new one, as in the
        // learner. Each part fades only when a game adds to it.
        let keep = LearnConfig::ON.keep;
        memory.fade_shots(keep);
        memory.record_shots(self.bot.incoming());
        match &self.human {
            Human::OnScreen { fleet, chosen: true, .. } => {
                memory.fade_layouts(keep);
                memory.record_layout(fleet);
            }
            // A fleet the program drew is not a habit of the person.
            Human::OnScreen { chosen: false, .. } => {}
            // On paper the bot knows the ship cells only if it sank them all.
            Human::OnPaper if self.bot.has_won() => {
                memory.fade_layouts(keep);
                memory.record_ship_cells(self.bot.knowledge().hit_mask());
            }
            Human::OnPaper => {}
        }
        true
    }

    /// True when the person won a game on paper: the bot then did not see
    /// the whole fleet, and the person can type it in.
    pub fn fleet_is_unknown(&self) -> bool {
        self.on_paper() && self.turn == Turn::Over { human_won: true }
    }

    /// After a paper game the person won: remembers the fleet the person
    /// types in. It must agree with every answer of the game.
    pub fn remember_paper_fleet(&self, memory: &mut Memory, fleet: &Fleet) -> Result<(), String> {
        if !self.fleet_is_unknown() {
            return Err("The fleet is only asked for after a game on paper that you won.".to_string());
        }
        // Replay the game on this fleet: every answer must come out the same.
        let mut board = TargetBoard::new(fleet.clone());
        for &(cell, said) in self.bot.knowledge().history() {
            let truth = board.fire(cell).map_err(|e| format!("{cell}: {e}"))?;
            if truth != said {
                return Err(format!(
                    "This fleet does not fit the game: at {cell} you answered \"{said}\", and this fleet gives \"{truth}\"."
                ));
            }
        }
        memory.fade_layouts(LearnConfig::ON.keep);
        memory.record_layout(fleet);
        Ok(())
    }

    /// True when the person answers the bot's shots by hand.
    pub fn on_paper(&self) -> bool {
        matches!(self.human, Human::OnPaper)
    }

    /// Takes back the person's last answer to a shot of the bot. Only with
    /// the fleet on paper: on screen the program answers, and it makes no slips.
    fn undo(&mut self) -> String {
        if !self.on_paper() {
            return "! There is nothing to take back: the program answers the bot's shots.\n".to_string();
        }
        if self.turn == (Turn::Over { human_won: true }) {
            return "The game is over. q quits.\n".to_string();
        }
        // If the bot waits for an answer, its open shot has no answer yet:
        // the answer to take back belongs to the shot before, and the open
        // shot is asked again afterwards.
        let was_waiting = matches!(self.turn, Turn::BotWaits(_));
        match self.bot.unhear() {
            None => "! There is no answer to take back.\n".to_string(),
            Some((cell, outcome)) => {
                self.bot_owes_a_shot = was_waiting || self.bot_owes_a_shot;
                self.turn = Turn::BotWaits(cell);
                format!("Took back {cell}: {outcome}. I shot {cell}. What is the answer? (m, h, s <ship>)\n")
            }
        }
    }

    fn ending(&self) -> String {
        let human_won = self.turn == Turn::Over { human_won: true };
        let shots = if human_won { self.bot.incoming().len() } else { self.bot.knowledge().shots_fired() };
        let who = if human_won { "You win" } else { "I win" };
        let fleet = self.bot.fleet().expect("the game is over");
        format!("\n{who} after {shots} shots. My fleet was:\n{}", fleet_board(fleet, self.bot.incoming()))
    }

    /// What the battle helper would shoot now, from the person's own shots.
    /// It knows what the person knows and nothing else.
    fn hint(&self) -> String {
        if self.turn != Turn::HumanShoots {
            return "! A hint is for your own shot. First finish this step.\n".to_string();
        }
        let mut known = crate::strategy::Knowledge::new();
        for &(cell, outcome) in self.bot.incoming() {
            known.record(cell, outcome).expect("the answers of the bot fit");
        }
        // The same advice as the battle helper gives: the default strategy
        // with the seed of this game.
        let mut shooter = crate::strategy::by_name(crate::strategy::DEFAULT, self.hint_seed).expect("the default exists");
        let (cell, chances) = super::assist::advise(shooter.as_mut(), &crate::strategy::Posterior::new(), &known);
        match chances {
            Some(chances) => format!("Hint: {cell}, hit chance {:.0}%.\n", chances[cell.index()] * 100.0),
            None => format!("Hint: {cell}.\n"),
        }
    }

    /// What the person knows of the bot's fleet.
    fn persons_knowledge(&self) -> crate::strategy::Knowledge {
        let mut mine = crate::strategy::Knowledge::new();
        for &(cell, outcome) in self.bot.incoming() {
            mine.record(cell, outcome).expect("the answers of the bot fit");
        }
        mine
    }

    /// The board the bot shoots at: with the ships when they are on screen.
    fn persons_board(&self) -> String {
        match &self.human {
            Human::OnScreen { fleet, board, .. } => fleet_board(fleet, board.history()),
            Human::OnPaper => target_board(self.bot.knowledge(), None),
        }
    }

    /// Both boards next to each other, with one line per fleet on the ships
    /// that are sunk. Short enough to follow every exchange of shots.
    pub fn boards_side_by_side(&self) -> String {
        const GAP: &str = "      ";
        let mine = self.persons_knowledge();
        let (left, right) = (target_board(&mine, None), self.persons_board());
        let mut text = format!("\nYour shots at my fleet:{GAP}My shots at your fleet:\n");
        for (a, b) in left.lines().zip(right.lines()) {
            text.push_str(&format!("{a}{GAP}{b}\n"));
        }
        let sunk = |k: &crate::strategy::Knowledge| {
            let names: Vec<&str> = FLEET.iter().filter(|kind| k.is_sunk(**kind)).map(|kind| kind.name()).collect();
            if names.is_empty() {
                "none".to_string()
            } else {
                names.join(", ")
            }
        };
        text.push_str(&format!("You sank: {}. I sank: {}.\n", sunk(&mine), sunk(self.bot.knowledge())));
        text
    }

    /// Both boards as text.
    pub fn boards(&self) -> String {
        let mut text = String::from("Your shots at my fleet:\n");
        let mine = self.persons_knowledge();
        text.push_str(&target_board(&mine, None));
        text.push_str(&fleet_status(&mine));
        text.push_str("\n\nMy shots at your fleet:\n");
        text.push_str(&self.persons_board());
        text.push_str(&fleet_status(self.bot.knowledge()));
        text.push_str("\n. open   o miss   X hit   # sunk ship   letters: your ships\n");
        text
    }
}

/// True for input like `Z9` or `A11`: one letter and a number, so the
/// person meant a cell.
fn looks_like_a_cell(line: &str) -> bool {
    let mut chars = line.chars();
    let letter = chars.next().is_some_and(|c| c.is_ascii_alphabetic());
    let digits = chars.as_str();
    letter && !digits.is_empty() && digits.len() <= 3 && digits.chars().all(|c| c.is_ascii_digit())
}

/// A fleet with the shots at it: ship cells as letters, `X` where hit, `o` for misses.
pub fn fleet_board(fleet: &Fleet, shots: &[(Cell, Outcome)]) -> String {
    let mut symbols = [b'.'; SIZE * SIZE];
    for kind in FLEET {
        let letter = match kind {
            ShipKind::Carrier => b'C',
            ShipKind::Battleship => b'B',
            ShipKind::Cruiser => b'R',
            ShipKind::Submarine => b'S',
            ShipKind::Destroyer => b'D',
        };
        for cell in Cell::all().filter(|c| fleet.mask(kind) & c.bit() != 0) {
            symbols[cell.index()] = letter;
        }
    }
    for &(cell, outcome) in shots {
        symbols[cell.index()] = if outcome.is_hit() { b'X' } else { b'o' };
    }
    grid(&symbols)
}

/// Reads a fleet like `carrier:A1:h, battleship:B3:v, cruiser:D5:h, submarine:F7:v, destroyer:J1:v`.
/// Each ship has its first cell and a direction: `h` runs right, `v` runs down.
pub fn parse_fleet(text: &str) -> Result<Fleet, String> {
    let mut ships = Vec::new();
    for item in text.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let parts: Vec<&str> = item.split(':').map(str::trim).collect();
        let [name, cell, dir] = parts[..] else {
            return Err(format!("{item:?}: write a ship as name:cell:h or name:cell:v"));
        };
        let kind = ShipKind::parse(name).ok_or(format!("{item:?}: unknown ship {name:?}"))?;
        let origin = Cell::parse(cell).ok_or(format!("{item:?}: unknown cell {cell:?}"))?;
        let orientation = match dir.to_ascii_lowercase().as_str() {
            "h" => Orientation::Horizontal,
            "v" => Orientation::Vertical,
            _ => return Err(format!("{item:?}: the direction is h (right) or v (down)")),
        };
        ships.push(Placement { kind, origin, orientation });
    }
    Fleet::new(&ships).map_err(|e| e.to_string())
}

/// Asks for the five ships one after another and shows the board as it
/// fills. Returns `None` when the input ends or the person quits.
pub fn read_fleet(mut input: impl BufRead, mut output: impl Write) -> std::io::Result<Option<Fleet>> {
    writeln!(output, "Place your five ships. For each one enter its first cell and a direction:")?;
    writeln!(output, "h runs to the right, v runs down. Example: A1 h. Ships may touch. q quits.")?;
    let mut ships: Vec<Placement> = Vec::new();
    let mut taken = 0u128;
    let mut bytes = Vec::new();
    while ships.len() < FLEET.len() {
        let kind = FLEET[ships.len()];
        write!(output, "{} ({} cells)> ", kind.name(), kind.len())?;
        output.flush()?;
        bytes.clear();
        if input.read_until(b'\n', &mut bytes)? == 0 {
            return Ok(None);
        }
        let line = String::from_utf8_lossy(&bytes).trim().to_ascii_lowercase();
        if matches!(line.as_str(), "q" | "quit" | "exit") {
            return Ok(None);
        }
        let mut words = line.split(|c: char| c.is_whitespace() || c == ':').filter(|w| !w.is_empty());
        let (cell, dir, rest) = (words.next().and_then(Cell::parse), words.next(), words.next());
        let orientation = match dir {
            Some("h") => Some(Orientation::Horizontal),
            Some("v") => Some(Orientation::Vertical),
            _ => None,
        };
        let (Some(origin), Some(orientation), None) = (cell, orientation, rest) else {
            writeln!(output, "! Enter a cell and h or v, like A1 h.")?;
            continue;
        };
        let ship = Placement { kind, origin, orientation };
        let Some(mask) = ship.mask() else {
            writeln!(output, "! The {kind} leaves the board there.")?;
            continue;
        };
        if mask & taken != 0 {
            writeln!(output, "! The {kind} would lie on another ship there.")?;
            continue;
        }
        taken |= mask;
        ships.push(ship);
        if ships.len() == FLEET.len() {
            let fleet = Fleet::new(&ships).expect("each ship was checked");
            write!(output, "{}", fleet_board(&fleet, &[]))?;
            return Ok(Some(fleet));
        }
        // Show the ships placed so far.
        let mut symbols = [b'.'; SIZE * SIZE];
        for cell in Cell::all().filter(|c| taken & c.bit() != 0) {
            symbols[cell.index()] = b'#';
        }
        write!(output, "{}", grid(&symbols))?;
    }
    unreachable!("the loop returns when the fleet is full")
}

/// Runs a game on a stream of lines until it ends, `q`, or the end of the input.
/// `opening` is the text from [`Game::new`].
pub fn run_loop(
    mut game: Game,
    opening: &str,
    mut input: impl BufRead,
    mut output: impl Write,
) -> std::io::Result<Game> {
    writeln!(output, "Battleship against the bot. Enter a cell to shoot, like E5. ? shows the commands.\n")?;
    write!(output, "{opening}")?;
    let mut bytes = Vec::new();
    loop {
        match game.turn() {
            Turn::Over { human_won: false } if game.on_paper() => {
                // The last answer ended the game. If it was a slip, it can
                // still be taken back.
                write!(output, "u takes back your last answer; anything else ends the game> ")?;
                output.flush()?;
            }
            Turn::Over { .. } => break,
            _ => prompt(&game, &mut output)?,
        }
        bytes.clear();
        if input.read_until(b'\n', &mut bytes)? == 0 {
            break;
        }
        // Bytes that are not text become a line the game does not understand.
        let line = String::from_utf8_lossy(&bytes);
        let over = matches!(game.turn(), Turn::Over { .. });
        if over && !matches!(line.trim().to_ascii_lowercase().as_str(), "u" | "undo") {
            break;
        }
        match game.handle(&line) {
            None => break,
            Some(text) => write!(output, "{text}")?,
        }
    }
    Ok(game)
}

fn prompt(game: &Game, output: &mut impl Write) -> std::io::Result<()> {
    match game.turn() {
        Turn::HumanShoots => write!(output, "Your shot> ")?,
        Turn::BotWaits(cell) => write!(output, "Answer for {cell}> ")?,
        Turn::Over { .. } => {}
    }
    output.flush()
}
