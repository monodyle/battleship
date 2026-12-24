//! Battleship: a game engine, shooting strategies, and tools around them.
//!
//! The parts are kept apart so that each can change alone:
//! - [`engine`] knows the rules and holds the hidden boards.
//! - [`cli`] reads the command line and prints.

pub mod cli;
pub mod engine;
