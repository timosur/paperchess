//! Offline analysis of an archived game (change `game-analysis`): the engine's `info` lines are
//! read strictly ([`uci`]), moves are classified by the drop in win probability ([`score`]), the
//! numbers are turned into short texts ([`marks`]) and the result is kept in a file of its own
//! ([`store`]). Everything here is pure or touches only `analysis/` in the data directory; no
//! engine, no network.

pub mod marks;
pub mod run;
pub mod score;
pub mod store;
pub mod uci;

/// The search depth of one position.
pub const DEPTH: u32 = 12;
/// The most time for one position, in milliseconds.
pub const MOVETIME_MS: u32 = 2000;
/// The result is written after this many new positions.
pub const SAVE_EVERY: usize = 10;
