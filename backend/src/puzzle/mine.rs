//! The puzzles made from the user's mistakes (`design.md` decision 5): the file
//! `puzzles/mine.json`, read strictly and written atomically. The puzzles are copies: removing
//! the game or its analysis removes nothing here. Everything read is untrusted: a bad entry is
//! skipped, a bad file is renamed to `mine.json.damaged` and the list starts empty, and nothing
//! panics.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::puzzle::model::{resolve, start_position};
use crate::puzzle::progress::write_atomic;
use shakmaty::Position;

/// The file is at most this big, read and written.
pub const MAX_FILE_BYTES: u64 = 128 * 1024;
/// At most this many puzzles are kept.
pub const MAX_PUZZLES: usize = 200;
/// At most this many processed games are remembered.
pub const MAX_PROCESSED: usize = 100;
/// The longest line of a puzzle.
pub const MAX_LINE: usize = 8;
/// The longest previous move in SAN.
pub const MAX_SAN: usize = 8;

/// One puzzle from a mistake: the position before it, the best move (the solution) and the
/// move that was played.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct MinePuzzle {
    /// FNV-1a of `fen + " " + best`, 16 hex characters.
    pub id: String,
    pub fen: String,
    pub best: String,
    pub played: String,
    /// The move before the mistake in SAN, when the mistake was not the first move.
    pub last_san: Option<String>,
    /// The best line, at most [`MAX_LINE`] moves, the first is `best`.
    pub line: Vec<String>,
    pub game_id: String,
    pub ply: u32,
}

/// A game that has been turned into puzzles (none, one or more), with the digest of its moves.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Processed {
    pub game_id: String,
    pub fnv: String,
}

/// The id of a puzzle: FNV-1a 64 bit of `fen`, a space and `best`, as 16 hex characters.
pub fn puzzle_id(fen: &str, best: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in fen.bytes().chain(std::iter::once(b' ')).chain(best.bytes()) {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn is_hex16(s: &str) -> bool {
    s.len() == 16 && s.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

impl MinePuzzle {
    /// Is everything in order: the id, a legal position with at least two moves, a legal best
    /// and played move (different), a legal line that starts with the best move, a short plain
    /// previous move, the game id.
    pub fn is_valid(&self) -> bool {
        if self.id != puzzle_id(&self.fen, &self.best)
            || !is_hex16(&self.game_id)
            || self.best == self.played
            || self.line.is_empty()
            || self.line.len() > MAX_LINE
            || self.line[0] != self.best
            || self.ply > 10_000
        {
            return false;
        }
        if let Some(san) = &self.last_san {
            if san.is_empty()
                || san.len() > MAX_SAN
                || !san.bytes().all(|b| (0x21..0x7f).contains(&b))
            {
                return false;
            }
        }
        let Some(mut pos) = start_position(&self.fen) else {
            return false;
        };
        if pos.legal_moves().len() < 2 || resolve(&pos, &self.played).is_none() {
            return false;
        }
        for m in &self.line {
            let Some(mv) = resolve(&pos, m) else {
                return false;
            };
            let Ok(next) = pos.play(mv) else {
                return false;
            };
            pos = next;
        }
        true
    }
}

#[derive(Serialize)]
struct Out<'a> {
    version: u32,
    puzzles: &'a [MinePuzzle],
    processed: &'a [Processed],
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct In {
    version: u32,
    puzzles: Vec<Value>,
    processed: Vec<Value>,
}

/// The list of the puzzles from mistakes, as read from its file.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct Mine {
    path: PathBuf,
    /// The oldest first.
    pub puzzles: Vec<MinePuzzle>,
    pub processed: Vec<Processed>,
    /// The file could not be read and was set aside (`mine.json.damaged`).
    pub damaged: bool,
}

/// `<data dir>/puzzles/mine.json`.
pub fn default_path(data_dir: &Path) -> PathBuf {
    data_dir.join("puzzles").join("mine.json")
}

impl Mine {
    /// Read the file at `path`. No file is an empty list; a file that is too big, not JSON, of
    /// another version or with an unknown field is renamed to `<name>.damaged` and the list is
    /// empty and `damaged`. A bad entry in a good file is skipped.
    pub fn load(path: &Path) -> Mine {
        let mut mine = Mine {
            path: path.to_path_buf(),
            ..Mine::default()
        };
        let Ok(meta) = std::fs::symlink_metadata(path) else {
            return mine;
        };
        match read(path, &meta) {
            Some((puzzles, processed)) => {
                mine.puzzles = puzzles;
                mine.processed = processed;
            }
            None => {
                mine.damaged = true;
                set_aside(path);
            }
        }
        mine
    }

    pub fn is_processed(&self, game_id: &str, fnv: &str) -> bool {
        self.processed
            .iter()
            .any(|p| p.game_id == game_id && p.fnv == fnv)
    }

    /// Remember that the game with this digest has been turned into puzzles. A game that was
    /// processed with another digest is replaced; the oldest entry goes when there are too many.
    pub fn mark_processed(&mut self, game_id: &str, fnv: &str) {
        self.processed.retain(|p| p.game_id != game_id);
        self.processed.push(Processed {
            game_id: game_id.to_string(),
            fnv: fnv.to_string(),
        });
        while self.processed.len() > MAX_PROCESSED {
            self.processed.remove(0);
        }
    }

    /// Store a puzzle. `false` (nothing changed) for one that is not valid or whose id is there
    /// already. At [`MAX_PUZZLES`] the oldest solved puzzle goes first (`solved` says which),
    /// else the oldest.
    pub fn add(&mut self, puzzle: MinePuzzle, solved: &dyn Fn(&str) -> bool) -> bool {
        if !puzzle.is_valid() || self.puzzles.iter().any(|p| p.id == puzzle.id) {
            return false;
        }
        while self.puzzles.len() >= MAX_PUZZLES {
            let at = self.puzzles.iter().position(|p| solved(&p.id)).unwrap_or(0);
            self.puzzles.remove(at);
        }
        self.puzzles.push(puzzle);
        true
    }

    /// Write the file: temp file, `fsync`, rename, `fsync` of the directory.
    pub fn save(&self) -> std::io::Result<()> {
        let bytes = serde_json::to_vec(&Out {
            version: 1,
            puzzles: &self.puzzles,
            processed: &self.processed,
        })
        .map_err(std::io::Error::other)?;
        if bytes.len() as u64 > MAX_FILE_BYTES {
            return Err(std::io::Error::other("the puzzle list is too big"));
        }
        write_atomic(&self.path, &bytes)
    }
}

/// The good entries of the file, or `None` when the file as a whole is bad.
fn read(path: &Path, meta: &std::fs::Metadata) -> Option<(Vec<MinePuzzle>, Vec<Processed>)> {
    if !meta.is_file() || meta.len() > MAX_FILE_BYTES {
        return None;
    }
    let bytes = std::fs::read(path).ok()?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return None;
    }
    let file: In = serde_json::from_slice(&bytes).ok()?;
    if file.version != 1 {
        return None;
    }
    let mut puzzles: Vec<MinePuzzle> = Vec::new();
    for value in file.puzzles.into_iter().take(MAX_PUZZLES * 2) {
        if puzzles.len() >= MAX_PUZZLES {
            break;
        }
        let Ok(p) = serde_json::from_value::<MinePuzzle>(value) else {
            continue;
        };
        if p.is_valid() && !puzzles.iter().any(|q| q.id == p.id) {
            puzzles.push(p);
        }
    }
    let mut processed: Vec<Processed> = Vec::new();
    for value in file.processed.into_iter().take(MAX_PROCESSED * 2) {
        let Ok(p) = serde_json::from_value::<Processed>(value) else {
            continue;
        };
        if is_hex16(&p.game_id)
            && is_hex16(&p.fnv)
            && !processed.iter().any(|q| q.game_id == p.game_id)
        {
            processed.push(p);
        }
    }
    processed.truncate(MAX_PROCESSED);
    Some((puzzles, processed))
}

/// Rename a bad file to `<name>.damaged` (an older one of that name is replaced); when that
/// fails the file is removed, so the next start does not meet it again.
fn set_aside(path: &Path) {
    let mut name = path.as_os_str().to_os_string();
    name.push(".damaged");
    let target = PathBuf::from(name);
    if std::fs::rename(path, &target).is_err() {
        let _ = std::fs::remove_file(path);
    }
}

#[cfg(test)]
mod tests;
