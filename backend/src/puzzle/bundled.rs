//! The bundled puzzle file: a strict, lazy reader of `puzzles/bundled.tsv` (`design.md`
//! decision 3). The file is untrusted: it is read once at the first need (not at start), at
//! most [`MAX_FILE_BYTES`], lines at most [`MAX_LINE_BYTES`], at most [`MAX_LINES`] lines,
//! ASCII only, and a first line `#paperchess-puzzles 1 <count> <yyyy-mm-dd>`. A line that does
//! not parse is skipped and counted; more than one line in twenty bad, a bad first line or an
//! unreadable file makes the source unavailable ([`LoadError`]). Nothing panics.
//!
//! A [`Row`] keeps the file's convention: the FEN is the position **before** the opponent's
//! first move and `moves[0]` is that move. The full validation of `design.md` decision 2 runs
//! when a puzzle is **chosen** ([`Row::puzzle`]), not for all of them at start.

use std::path::PathBuf;

use crate::puzzle::model::{parse_move_strict, Puzzle, Theme, MAX_MOVES};

/// At most this many bytes are read (the committed file is about 360 KB).
pub const MAX_FILE_BYTES: u64 = 2 * 1024 * 1024;
/// At most this many bytes of one line.
pub const MAX_LINE_BYTES: usize = 512;
/// At most this many lines (header plus puzzles).
pub const MAX_LINES: usize = 20_000;

/// The environment variable that names the file; otherwise it is found like the engine, in
/// `puzzles/` next to `backend/` of the package folder.
pub const ENV_VAR: &str = "PAPERCHESS_PUZZLES";

/// Why the bundled source is unavailable. The screen shows one text for all of these:
/// `The puzzle file could not be read.`
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// The file does not exist or cannot be read.
    Unreadable,
    /// The file is larger than [`MAX_FILE_BYTES`].
    TooBig,
    /// The first line does not match `#paperchess-puzzles 1 <count> <date>`, or its count does
    /// not match the lines.
    BadHeader,
    /// A line was longer than [`MAX_LINE_BYTES`], or a byte above 127 was seen.
    BadLine,
    /// More than [`MAX_LINES`] lines.
    TooManyLines,
    /// More than one line in twenty is bad.
    TooManyBadLines,
}

/// One line of the file, shape-checked but not yet position-checked.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Row {
    pub id: String,
    /// The position **before** the opponent's first move.
    pub fen: String,
    /// UCI, space-separated in the file; `moves[0]` is the opponent's.
    pub moves: Vec<String>,
    pub rating: u16,
    pub themes: Vec<Theme>,
}

impl Row {
    /// The puzzle in the normal form: the opponent's first move is played and the rest is the
    /// solution, all validated (`design.md` decision 2). `Err` means the puzzle fails and is
    /// skipped when chosen; another matching puzzle is chosen instead.
    pub fn puzzle(&self) -> Result<Puzzle, &'static str> {
        Puzzle::from_db_moves(
            self.id.clone(),
            &self.fen,
            &self.moves,
            self.rating,
            self.themes.clone(),
        )
    }
}

/// The bundled puzzles, loaded once.
#[derive(Debug, Clone)]
pub struct Bundled {
    /// The rows, in file order.
    pub rows: Vec<Row>,
    /// The date of the database download, from the header (`yyyy-mm-dd`).
    pub date: String,
    /// Lines that were skipped because they did not parse.
    pub skipped: usize,
}

impl Bundled {
    /// Load the file at `path`. A `Err` makes the source unavailable.
    pub fn load(path: &std::path::Path) -> Result<Bundled, LoadError> {
        let meta = std::fs::metadata(path).map_err(|_| LoadError::Unreadable)?;
        if !meta.is_file() {
            return Err(LoadError::Unreadable);
        }
        if meta.len() > MAX_FILE_BYTES {
            return Err(LoadError::TooBig);
        }
        let bytes = std::fs::read(path).map_err(|_| LoadError::Unreadable)?;
        Self::from_bytes(&bytes)
    }

    /// The same, from bytes already in memory (the tests).
    pub fn from_bytes(bytes: &[u8]) -> Result<Bundled, LoadError> {
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(LoadError::TooBig);
        }
        if bytes.iter().any(|b| *b > 127) {
            return Err(LoadError::BadLine);
        }
        let text = std::str::from_utf8(bytes).map_err(|_| LoadError::BadLine)?;
        let mut lines = text.lines();
        let header = lines.next().ok_or(LoadError::BadHeader)?;
        if header.len() > MAX_LINE_BYTES {
            return Err(LoadError::BadLine);
        }
        let (count, date) = parse_header(header).ok_or(LoadError::BadHeader)?;
        let mut rows = Vec::new();
        let mut skipped = 0;
        let mut total = 0;
        for line in lines {
            total += 1;
            if total > MAX_LINES {
                return Err(LoadError::TooManyLines);
            }
            if line.len() > MAX_LINE_BYTES {
                return Err(LoadError::BadLine);
            }
            match parse_line(line) {
                Some(row) => rows.push(row),
                None => skipped += 1,
            }
        }
        // Judged at the end: one bad line near the top is not "more than one in twenty".
        if skipped * 20 > total {
            return Err(LoadError::TooManyBadLines);
        }
        if count != rows.len() + skipped {
            // The header's count does not match the lines: the file was damaged or truncated.
            return Err(LoadError::BadHeader);
        }
        Ok(Bundled {
            rows,
            date,
            skipped,
        })
    }
}

/// The header `#paperchess-puzzles 1 <count> <yyyy-mm-dd>`; `None` for anything else.
fn parse_header(header: &str) -> Option<(usize, String)> {
    let mut parts = header.split(' ');
    if parts.next()? != "#paperchess-puzzles" {
        return None;
    }
    if parts.next()? != "1" {
        return None;
    }
    let count: usize = parts.next()?.parse().ok()?;
    let date = parts.next()?;
    if parts.next().is_some() || !valid_date(date) {
        return None;
    }
    Some((count, date.to_string()))
}

/// `yyyy-mm-dd` with digit ranges only; the date is shown, never computed from.
pub fn valid_date(date: &str) -> bool {
    let b = date.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b[..4].iter().all(u8::is_ascii_digit)
        && b[5..7].iter().all(u8::is_ascii_digit)
        && b[8..10].iter().all(u8::is_ascii_digit)
}

/// One line of the file: `id`, `fen`, `moves`, `rating`, `themes` — exactly five
/// tab-separated fields. `None` for a line that does not parse.
fn parse_line(line: &str) -> Option<Row> {
    let mut parts = line.split('\t');
    let id = parts.next()?;
    let fen = parts.next()?;
    let moves = parts.next()?;
    let rating = parts.next()?;
    let themes = parts.next()?;
    if parts.next().is_some() {
        return None;
    }
    if id.is_empty() || id.len() > 12 || !id.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return None;
    }
    let rating: u16 = rating.parse().ok()?;
    if rating > 4000 {
        return None;
    }
    if fen.is_empty() || fen.len() > 128 {
        return None;
    }
    let move_list: Vec<&str> = moves.split(' ').filter(|m| !m.is_empty()).collect();
    if move_list.is_empty() || move_list.len() > MAX_MOVES {
        return None;
    }
    for m in &move_list {
        parse_move_strict(m)?;
    }
    let mut theme_list: Vec<Theme> = Vec::new();
    for code in themes.split(' ').filter(|t| !t.is_empty()) {
        match Theme::from_code(code) {
            Some(t) if !theme_list.contains(&t) => theme_list.push(t),
            // An unknown theme makes the line bad: the file is ours, only these codes exist.
            _ => return None,
        }
    }
    if theme_list.is_empty() {
        return None;
    }
    Some(Row {
        id: id.to_string(),
        fen: fen.to_string(),
        moves: move_list.into_iter().map(str::to_string).collect(),
        rating,
        themes: theme_list,
    })
}

/// Where the file is: `PAPERCHESS_PUZZLES`, otherwise `puzzles/bundled.tsv` next to the
/// backend's folder, like the engine at `../stockfish/stockfish` (`controller.rs`).
pub fn default_path() -> PathBuf {
    std::env::var_os(ENV_VAR)
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .ok()
                .and_then(|exe| packaged_file(exe.parent()?))
                .unwrap_or_else(|| PathBuf::from("puzzles/bundled.tsv"))
        })
}

/// The package's puzzle file for a backend binary in `backend_dir`, when it is there.
fn packaged_file(backend_dir: &std::path::Path) -> Option<PathBuf> {
    let file = backend_dir.parent()?.join("puzzles").join("bundled.tsv");
    file.is_file().then_some(file)
}

#[cfg(test)]
mod tests;
