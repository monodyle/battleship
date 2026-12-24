//! Battleship: a game engine, shooting strategies, and tools around them.
//!
//! The parts are kept apart so that each can change alone:
//! - [`engine`] knows the rules and holds the hidden boards.
//! - [`strategy`] holds the shooting strategies. They see only the answers.
//! - [`arena`] lets strategies shoot at hidden fleets.
//! - [`bot`] plays one side of a full game.
//! - [`memory`] remembers an opponent between games.
//! - [`bench`] measures strategies on fixed boards.
//! - [`ui`] is the terminal interface: the battle helper and the game.
//! - [`cli`] reads the command line and prints.

pub mod arena;
pub mod bench;
pub mod bot;
pub mod cli;
pub mod engine;
pub mod memory;
pub mod strategy;
pub mod ui;
