//! The result file of an analysis: `analysis/<game id>.json` in the data directory, next to
//! `games/`, never inside it. Reading is strict, as for the save and the archive: the file is
//! untrusted, so size, fields, version, ranges and every move are checked against the game it
//! claims to belong to, and a bad file is set aside once as `.damaged`, never deleted, never a
//! panic. Writing is atomic: a temporary file, `fsync`, rename, `fsync` of the directory.

use std::fs::{self, File as FsFile};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use shakmaty::uci::UciMove;
use shakmaty::{Chess, Position as _};

use super::uci::{Score, MAX_CP, MAX_MATE, MAX_PV};
use super::{DEPTH, MOVETIME_MS};
use crate::archive::Entry;
use crate::game::is_game_id;
use crate::save::{create_data_dir, write_synced};

#[cfg(test)]
mod tests;

/// The folder inside the data directory.
pub const ANALYSIS_DIR: &str = "analysis";
/// The largest file read or written.
pub const MAX_BYTES: usize = 256 * 1024;
const VERSION: u32 = 1;
/// The longest engine name kept.
const MAX_ENGINE_CHARS: usize = 64;
/// The longest `movetimeMs` accepted.
const MAX_MOVETIME_MS: u32 = 600_000;
const EXT: &str = ".json";
const TMP_EXT: &str = ".json.tmp";
const DAMAGED_EXT: &str = ".damaged";
/// The most directory entries looked at when the folder is cleaned.
const MAX_ENTRIES: usize = 200;

/// Why a position has no search.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Over {
    /// The side to move is checkmated.
    Mate,
    Stalemate,
    /// A draw by insufficient material.
    Draw,
}

impl Over {
    /// The game-over state of `pos`, if it is one (decided by the rules alone).
    pub fn of(pos: &Chess) -> Option<Over> {
        if pos.is_checkmate() {
            Some(Over::Mate)
        } else if pos.is_stalemate() {
            Some(Over::Stalemate)
        } else if pos.is_insufficient_material() {
            Some(Over::Draw)
        } else {
            None
        }
    }
}

/// The evaluation of one position, from its side to move: exactly one of `cp`, `mate`, `over`.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Position {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub cp: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mate: Option<i32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub over: Option<Over>,
    /// The engine's best move in UCI.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub best: Option<String>,
    /// The first moves of the engine's line, all legal, the first one is `best`.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pv: Vec<String>,
}

impl Position {
    /// A searched position.
    pub fn scored(score: Score, best: &str, pv: &[String]) -> Position {
        let (cp, mate) = match score {
            Score::Cp(v) => (Some(v), None),
            Score::Mate(v) => (None, Some(v)),
        };
        Position {
            cp,
            mate,
            over: None,
            best: Some(best.to_string()),
            pv: pv.iter().take(MAX_PV).cloned().collect(),
        }
    }

    /// A position that is over: no search.
    pub fn over(over: Over) -> Position {
        Position {
            cp: None,
            mate: None,
            over: Some(over),
            best: None,
            pv: Vec::new(),
        }
    }

    /// The score from the side to move. A checkmated side has `Mate(0)` (win probability 0),
    /// the other game-over positions `Cp(0)`. `None` for a position that holds neither.
    pub fn score(&self) -> Option<Score> {
        match (self.cp, self.mate, self.over) {
            (Some(v), None, None) => Some(Score::Cp(v)),
            (None, Some(v), None) => Some(Score::Mate(v)),
            (None, None, Some(Over::Mate)) => Some(Score::Mate(0)),
            (None, None, Some(_)) => Some(Score::Cp(0)),
            _ => None,
        }
    }
}

/// The file of an analysis.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct AnalysisFile {
    pub version: u32,
    pub id: String,
    pub plies: u32,
    #[serde(rename = "movesFnv")]
    pub moves_fnv: String,
    /// The engine's `id name`, cut to 64 characters.
    pub engine: String,
    pub depth: u32,
    #[serde(rename = "movetimeMs")]
    pub movetime_ms: u32,
    /// `positions[i]` is the evaluation of the position after `i` plies.
    pub positions: Vec<Position>,
}

impl AnalysisFile {
    /// An empty result for `entry`, made with the settings of this version of the app.
    pub fn new(entry: &Entry, engine: &str) -> AnalysisFile {
        AnalysisFile {
            version: VERSION,
            id: entry.id.clone(),
            plies: entry.moves.len().min(u32::MAX as usize) as u32,
            moves_fnv: digest(entry),
            engine: engine
                .chars()
                .filter(|c| (' '..='~').contains(c))
                .take(MAX_ENGINE_CHARS)
                .collect(),
            depth: DEPTH,
            movetime_ms: MOVETIME_MS,
            positions: Vec::new(),
        }
    }

    /// Every position of the game has its evaluation.
    pub fn is_complete(&self) -> bool {
        self.positions.len() == self.plies as usize + 1
    }
}

/// FNV-1a, 64 bit, of the start position and the moves joined by spaces, as 16 hex characters.
pub fn digest(entry: &Entry) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for b in bytes {
            hash ^= u64::from(*b);
            hash = hash.wrapping_mul(0x0100_0000_01b3);
        }
    };
    feed(entry.start_fen.as_bytes());
    for m in &entry.moves {
        feed(b" ");
        feed(m.as_bytes());
    }
    format!("{hash:016x}")
}

/// Why a file is not good.
#[derive(Debug, PartialEq, Eq)]
pub enum Damage {
    Oversized,
    /// Not JSON, truncated, or not the expected fields.
    Syntax,
    Version,
    /// The id inside is not the id of the game.
    Id,
    /// A text that is too long or not printable ASCII.
    Text,
    /// More positions than the game has, or a position that holds not exactly one evaluation.
    Positions,
    /// A number out of range.
    Range,
    /// A move that is malformed or not legal, or `over` that does not fit the position.
    BadMove,
}

/// What reading a file for a game found.
#[derive(Debug, PartialEq, Eq)]
pub enum Decoded {
    Good(AnalysisFile),
    /// The file is fine but is of another game state or of other settings: it marks nothing and
    /// is replaced by the next analysis.
    Stale,
}

#[derive(Deserialize)]
struct VersionOnly {
    version: serde_json::Value,
}

/// The bytes of `file`. Fails when it would be too large to read back.
pub fn encode(file: &AnalysisFile) -> io::Result<Vec<u8>> {
    let bytes = serde_json::to_vec(file).map_err(io::Error::other)?;
    if bytes.len() > MAX_BYTES {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "analysis too large",
        ));
    }
    Ok(bytes)
}

/// Read a file as the analysis of `entry`. Strict: any problem is a [`Damage`]; nothing panics.
pub fn decode(bytes: &[u8], entry: &Entry) -> Result<Decoded, Damage> {
    if bytes.len() > MAX_BYTES {
        return Err(Damage::Oversized);
    }
    let v: VersionOnly = serde_json::from_slice(bytes).map_err(|_| Damage::Syntax)?;
    if v.version != VERSION {
        return Err(Damage::Version);
    }
    let file: AnalysisFile = serde_json::from_slice(bytes).map_err(|_| Damage::Syntax)?;
    if file.id != entry.id {
        return Err(Damage::Id);
    }
    if file.engine.chars().count() > MAX_ENGINE_CHARS
        || !file.engine.chars().all(|c| (' '..='~').contains(&c))
        || file.moves_fnv.len() != 16
        || !file
            .moves_fnv
            .bytes()
            .all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
    {
        return Err(Damage::Text);
    }
    if file.depth == 0 || file.depth > 127 || file.movetime_ms > MAX_MOVETIME_MS {
        return Err(Damage::Range);
    }
    if file.moves_fnv != digest(entry)
        || file.plies as usize != entry.moves.len()
        || file.depth != DEPTH
        || file.movetime_ms != MOVETIME_MS
    {
        return Ok(Decoded::Stale);
    }
    if file.positions.len() > entry.moves.len() + 1 {
        return Err(Damage::Positions);
    }
    let game = entry.positions().map_err(|_| Damage::BadMove)?;
    for (pos, played) in file.positions.iter().zip(&game) {
        check_position(pos, played)?;
    }
    Ok(Decoded::Good(file))
}

fn check_position(pos: &Position, played: &Chess) -> Result<(), Damage> {
    let score = pos.score().ok_or(Damage::Positions)?;
    match score {
        Score::Cp(v) if pos.over.is_none() && v.abs() > MAX_CP => return Err(Damage::Range),
        Score::Mate(v) if pos.over.is_none() && (v == 0 || v.abs() > MAX_MATE) => {
            return Err(Damage::Range)
        }
        _ => {}
    }
    if let Some(over) = pos.over {
        // Over means the rules say so, and then there is no move.
        if Over::of(played) != Some(over) || pos.best.is_some() || !pos.pv.is_empty() {
            return Err(Damage::BadMove);
        }
        return Ok(());
    }
    let best = pos.best.as_deref().ok_or(Damage::BadMove)?;
    if pos.pv.len() > MAX_PV || pos.pv.first().is_some_and(|m| m != best) {
        return Err(Damage::BadMove);
    }
    let mut at = played.clone();
    let single = [best.to_string()];
    let line: &[String] = if pos.pv.is_empty() { &single } else { &pos.pv };
    // `best` is the first move of the line; the line is replayed move by move.
    for m in line {
        let uci: UciMove = m.parse().map_err(|_| Damage::BadMove)?;
        let mv = uci.to_move(&at).map_err(|_| Damage::BadMove)?;
        at = at.play(mv).map_err(|_| Damage::BadMove)?;
    }
    Ok(())
}

fn analysis_dir(dir: &Path) -> PathBuf {
    dir.join(ANALYSIS_DIR)
}

fn path_of(dir: &Path, id: &str) -> PathBuf {
    analysis_dir(dir).join(format!("{id}{EXT}"))
}

/// What the folder holds for a game.
#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    /// No file, or one that could not be used (a damaged one was set aside).
    Absent,
    /// A good file of another state of the game or of other settings: not used.
    Stale,
    Good(AnalysisFile),
}

/// The analysis of `entry`, read again from its file. The file is only touched to set a damaged
/// one aside (renamed to `<id>.json.damaged` once; an existing one is not overwritten).
pub fn load(dir: &Path, entry: &Entry) -> Loaded {
    if !is_game_id(&entry.id) {
        return Loaded::Absent;
    }
    let path = path_of(dir, &entry.id);
    match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() => {}
        _ => return Loaded::Absent,
    }
    let Ok(file) = FsFile::open(&path) else {
        return Loaded::Absent;
    };
    let mut bytes = Vec::new();
    if file
        .take(MAX_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Loaded::Absent;
    }
    match decode(&bytes, entry) {
        Ok(Decoded::Good(f)) => Loaded::Good(f),
        Ok(Decoded::Stale) => Loaded::Stale,
        Err(_) => {
            set_aside(&path);
            Loaded::Absent
        }
    }
}

fn set_aside(path: &Path) {
    let mut target = path.as_os_str().to_owned();
    target.push(DAMAGED_EXT);
    let target = PathBuf::from(target);
    if fs::symlink_metadata(&target).is_err() {
        let _ = fs::rename(path, &target);
    }
}

/// Write the file: `analysis/` is created when needed, then `<id>.json.tmp` is written and
/// synced, renamed to `<id>.json`, and the directory is synced. On an error the temporary file
/// is removed again (as far as that works) and the old `<id>.json`, if any, is as it was.
pub fn write(dir: &Path, file: &AnalysisFile) -> io::Result<()> {
    if !is_game_id(&file.id) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad game id"));
    }
    let bytes = encode(file)?;
    create_data_dir(dir)?;
    let folder = analysis_dir(dir);
    create_data_dir(&folder)?;
    let tmp = folder.join(format!("{}{TMP_EXT}", file.id));
    let target = path_of(dir, &file.id);
    let done = write_synced(&tmp, &bytes)
        .and_then(|()| fs::rename(&tmp, &target))
        .and_then(|()| FsFile::open(&folder)?.sync_all());
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

/// Delete the `<id>.json.tmp` files a crash left behind. They are never loaded. Anything that
/// is not a plain file with such a name is left alone.
pub fn remove_leftovers(dir: &Path) {
    let Ok(read) = fs::read_dir(analysis_dir(dir)) else {
        return;
    };
    for item in read.take(MAX_ENTRIES).flatten() {
        let name = item.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_suffix(TMP_EXT)) else {
            continue;
        };
        if is_game_id(id) && item.file_type().is_ok_and(|t| t.is_file()) {
            let _ = fs::remove_file(item.path());
        }
    }
}

/// Remove the result files of games that are not in the archive: the regular files named
/// `<16 hex>.json` in `analysis/` for which `is_archived(id)` is false, at most 200 directory
/// entries looked at. Anything else is left alone: a directory, a link, a wrong name, a
/// `.damaged` file. Returns how many were removed. A failing removal is ignored.
///
/// The caller passes the ids of the archive as it is **listed**; it must not call this when the
/// archive could not be read (`archive::Listing::unreadable`), or every result would look like an
/// orphan.
pub fn remove_orphans(dir: &Path, is_archived: impl Fn(&str) -> bool) -> usize {
    let Ok(read) = fs::read_dir(analysis_dir(dir)) else {
        return 0;
    };
    let mut removed = 0;
    for item in read.take(MAX_ENTRIES).flatten() {
        let name = item.file_name();
        let Some(id) = name.to_str().and_then(|n| n.strip_suffix(EXT)) else {
            continue;
        };
        let plain = fs::symlink_metadata(item.path()).is_ok_and(|m| m.is_file());
        if is_game_id(id) && plain && !is_archived(id) && fs::remove_file(item.path()).is_ok() {
            removed += 1;
        }
    }
    removed
}

/// What to do at start and after the archive's pruning: delete the leftovers of a crash and the
/// results of games that left the archive.
pub fn clean(dir: &Path, is_archived: impl Fn(&str) -> bool) -> usize {
    remove_leftovers(dir);
    remove_orphans(dir, is_archived)
}

/// Write the result and say whether it worked. A failure is reported on stderr (the kind of the
/// error only) and changes nothing else: the old file stays, the caller keeps its result in
/// memory and shows the notice (`The analysis could not be saved.`), and nothing outside
/// `analysis/` is ever written, so the saved game and the archive are never touched.
pub fn write_reported(dir: &Path, file: &AnalysisFile) -> bool {
    match write(dir, file) {
        Ok(()) => true,
        Err(e) => {
            eprintln!("paperchess: saving the analysis failed: {}", e.kind());
            false
        }
    }
}
