//! Export: a game, a position or a puzzle as PDF, a game as PGN, written into the `export/`
//! folder of the data directory. The PDF is written by hand: no dependency, base-14 fonts, the
//! cburnett piece paths as constants. Everything here is offline and never touches the saved
//! game, the engine or a connected board.
//!
//! Writing is atomic ([`files`]): the bytes are built in memory, written to a temporary file,
//! synced, renamed, and the folder is synced. A crash leaves at worst a `.tmp` file, which the
//! next export removes. Nothing is ever written outside `export/` of the data directory: the
//! folder is a parameter (a temporary one in tests) and the file names are built here from
//! fixed parts, so no outside text reaches a path.

pub mod board;
pub mod document;
pub mod files;
pub mod pdf;
pub mod pgn;
pub mod pieces;

#[cfg(test)]
pub(crate) mod check;
#[cfg(test)]
mod testdata;
#[cfg(test)]
mod tests;

/// How a game ended, as the documents need it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    WhiteWins,
    BlackWins,
    Draw,
    InProgress,
}

impl Outcome {
    /// The PGN result token.
    pub fn token(self) -> &'static str {
        match self {
            Outcome::WhiteWins => "1-0",
            Outcome::BlackWins => "0-1",
            Outcome::Draw => "1/2-1/2",
            Outcome::InProgress => "*",
        }
    }
}

/// Everything a game document needs, as plain data: the controller fills it from the game
/// (section 4); this module never reads the game itself.
#[derive(Debug, Clone)]
pub struct GameData {
    /// The start position as FEN, `None` for the standard one.
    pub start_fen: Option<String>,
    /// The moves in SAN, in order.
    pub sans: Vec<String>,
    pub outcome: Outcome,
    /// `Checkmate`, `Resignation`, … for the PGN `Termination` tag.
    pub termination: Option<String>,
    pub white: String,
    pub black: String,
    /// UTC year, month, day.
    pub date: (i64, u32, u32),
    /// The result line of the document, from the same text as the screen's status
    /// (`Checkmate — Stockfish wins.`).
    pub status_text: String,
    /// The side shown at the bottom of the board.
    pub bottom: shakmaty::Color,
}

/// One page of marked mistakes of an analysed game (`game-analysis`): the position before the
/// move, the move played and the better one, as the viewer worked them out.
#[derive(Debug, Clone)]
pub struct MistakePage {
    /// The move number as written: 12 for the 23rd and the 24th half-move.
    pub number: usize,
    /// The user plays Black (the move is written `12…`).
    pub black: bool,
    /// `Inaccuracy`, `Mistake` or `Blunder`, and its symbol (`?!`, `?`, `??`).
    pub class: String,
    pub symbol: String,
    pub san: String,
    pub best_san: String,
    pub eval_before: String,
    pub eval_after: String,
    /// The two moves in UCI, for the arrows.
    pub played_uci: String,
    pub best_uci: String,
    /// The position before the move.
    pub fen: String,
    /// What the move cost, in points of win probability (the order of the pages).
    pub drop: f64,
}

/// A puzzle as the document takes it: the position with the user to move, where it comes from,
/// and the solution in SAN.
#[derive(Debug, Clone)]
pub struct PuzzleData {
    pub fen: String,
    pub source: String,
    pub solution: Vec<String>,
    pub bottom: shakmaty::Color,
}
