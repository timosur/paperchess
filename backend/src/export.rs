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

pub mod files;
pub mod pdf;
pub mod pieces;

#[cfg(test)]
mod check;
#[cfg(test)]
mod tests;
