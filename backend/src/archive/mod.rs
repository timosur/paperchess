//! The archive: every game that was played, one JSON file each in `games/` of the data
//! directory (`games/<id>.json`, `id` = the game's id, see `save`).
//!
//! Writing is atomic: a temporary file, `fsync`, rename, `fsync` of the directory; `games/` is
//! created on the first write. Reading is strict, as for the save: a file is untrusted, so it is
//! checked completely (size, fields, version, legal start position, legal moves, a result that
//! fits the last position) and a bad one is skipped, never deleted, never a panic. No network,
//! no new dependency.

use std::fs::{self, File};
use std::io::{self, Read};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Position};

use crate::engine::{maia_level, Opponent, Strength};
use crate::game::{is_game_id, Game, Status, MAX_PLIES};
use crate::save::{create_data_dir, write_synced, MAX_SAVE_BYTES};

#[cfg(test)]
mod tests;

/// The folder inside the data directory.
pub const GAMES_DIR: &str = "games";
/// The most games kept.
pub const MAX_GAMES: usize = 50;
/// The most directory entries looked at when the folder is read.
pub const MAX_ENTRIES: usize = 200;
/// The longest `startFen` accepted.
const MAX_FEN_BYTES: usize = 100;
const VERSION: u32 = 1;
const EXT: &str = ".json";
const TMP_EXT: &str = ".json.tmp";
const DAMAGED_EXT: &str = ".damaged";

/// Who played the other side.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Source {
    Stockfish,
    Maia,
}

impl Source {
    fn of(o: Opponent) -> Source {
        match o {
            Opponent::Stockfish => Source::Stockfish,
            Opponent::Maia => Source::Maia,
        }
    }

    /// The name the screens show.
    pub fn name(self) -> &'static str {
        match self {
            Source::Stockfish => crate::texts::STOCKFISH,
            Source::Maia => crate::texts::MAIA,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Colour {
    White,
    Black,
}

impl Colour {
    fn of(c: Color) -> Colour {
        match c {
            Color::White => Colour::White,
            Color::Black => Colour::Black,
        }
    }

    pub fn color(self) -> Color {
        match self {
            Colour::White => Color::White,
            Colour::Black => Color::Black,
        }
    }
}

/// The result, absolute (not relative to the user).
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum GameResult {
    White,
    Black,
    Draw,
    Unfinished,
}

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "kebab-case")]
pub enum Reason {
    Checkmate,
    Stalemate,
    Repetition,
    FiftyMove,
    Insufficient,
    /// A game that reached the move limit of the app (`game::MAX_PLIES`).
    MoveLimit,
    Resigned,
    /// A game left behind by a new game.
    Left,
}

/// One archived game, as the file holds it.
#[derive(Serialize, Deserialize, Debug, Clone, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct Entry {
    pub version: u32,
    pub id: String,
    pub source: Source,
    pub colour: Colour,
    /// `Strength::number`: 1320 to 3190, or 20 for `Max`; for `Maia` a shipped level.
    pub strength: u16,
    #[serde(rename = "startFen")]
    pub start_fen: String,
    /// UCI, castling as the king's two-square move.
    pub moves: Vec<String>,
    pub result: GameResult,
    pub reason: Reason,
    /// Unix seconds.
    #[serde(rename = "endedAt")]
    pub ended_at: u64,
}

/// What the list needs of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Summary {
    pub id: String,
    pub source: Source,
    pub colour: Colour,
    pub strength: u16,
    pub result: GameResult,
    pub reason: Reason,
    pub plies: usize,
    pub ended_at: u64,
}

/// Why a file is not a good entry.
#[derive(Debug, PartialEq, Eq)]
pub enum Damage {
    Oversized,
    /// Not JSON, truncated, or not the expected fields.
    Syntax,
    Version,
    Id,
    Strength,
    TooLong,
    /// The start position is not a legal position.
    BadStart,
    /// A move that is malformed or not legal.
    BadMove,
    /// The result or reason does not fit the moves.
    Inconsistent,
}

impl Entry {
    /// The entry of `game` as it stands: its result from its status, or `Unfinished` when it is
    /// in progress. `None` for a game in progress with no move: nothing to keep.
    pub fn from_game(game: &Game, ended_at: u64) -> Option<Entry> {
        let user = game.user();
        let (result, reason) = match game.status() {
            Status::Playing if game.uci_moves().is_empty() => return None,
            Status::Playing => (GameResult::Unfinished, Reason::Left),
            Status::Checkmate { winner } => (win(winner), Reason::Checkmate),
            Status::Stalemate => (GameResult::Draw, Reason::Stalemate),
            Status::ThreefoldRepetition => (GameResult::Draw, Reason::Repetition),
            Status::FiftyMoveRule => (GameResult::Draw, Reason::FiftyMove),
            Status::InsufficientMaterial => (GameResult::Draw, Reason::Insufficient),
            Status::MoveLimit => (GameResult::Draw, Reason::MoveLimit),
            Status::Resigned => (win(!user), Reason::Resigned),
        };
        Some(Entry {
            version: VERSION,
            id: game.id().to_string(),
            source: Source::of(game.opponent()),
            colour: Colour::of(user),
            strength: game.strength(),
            start_fen: game.start_fen(),
            moves: game.uci_moves().iter().map(|m| m.to_string()).collect(),
            result,
            reason,
            ended_at,
        })
    }

    pub fn summary(&self) -> Summary {
        Summary {
            id: self.id.clone(),
            source: self.source,
            colour: self.colour,
            strength: self.strength,
            result: self.result,
            reason: self.reason,
            plies: self.moves.len(),
            ended_at: self.ended_at,
        }
    }

    /// The positions of the game: `[0]` is the start, `[i]` the position after `i` plies. The
    /// moves were checked when the entry was read, so this only fails for an entry that was not.
    pub fn positions(&self) -> Result<Vec<Chess>, Damage> {
        let start: Chess = self
            .start_fen
            .parse::<Fen>()
            .map_err(|_| Damage::BadStart)?
            .into_position(CastlingMode::Standard)
            .map_err(|_| Damage::BadStart)?;
        let mut out = Vec::with_capacity(self.moves.len() + 1);
        out.push(start);
        for m in &self.moves {
            let uci: UciMove = m.parse().map_err(|_| Damage::BadMove)?;
            let pos = &out[out.len() - 1];
            let mv = uci.to_move(pos).map_err(|_| Damage::BadMove)?;
            let next = pos.clone().play(mv).map_err(|_| Damage::BadMove)?;
            out.push(next);
        }
        Ok(out)
    }
}

fn win(c: Color) -> GameResult {
    match c {
        Color::White => GameResult::White,
        Color::Black => GameResult::Black,
    }
}

/// The bytes of the file of `entry`.
pub fn encode(entry: &Entry) -> io::Result<Vec<u8>> {
    serde_json::to_vec(entry).map_err(io::Error::other)
}

#[derive(Deserialize)]
struct VersionOnly {
    version: serde_json::Value,
}

/// Read an entry from the bytes of a file. Strict: any problem is a [`Damage`]; nothing panics.
pub fn decode(bytes: &[u8]) -> Result<Entry, Damage> {
    if bytes.len() > MAX_SAVE_BYTES {
        return Err(Damage::Oversized);
    }
    let v: VersionOnly = serde_json::from_slice(bytes).map_err(|_| Damage::Syntax)?;
    if v.version != VERSION {
        return Err(Damage::Version);
    }
    let entry: Entry = serde_json::from_slice(bytes).map_err(|_| Damage::Syntax)?;
    if !is_game_id(&entry.id) {
        return Err(Damage::Id);
    }
    // For Maia the number is a level; one that is not shipped maps to the nearest shipped one,
    // ties to the higher, as in the save file.
    let entry = Entry {
        strength: match entry.source {
            Source::Stockfish => {
                Strength::from_number(entry.strength).ok_or(Damage::Strength)?;
                entry.strength
            }
            Source::Maia => maia_level(entry.strength),
        },
        ..entry
    };
    if entry.moves.len() > MAX_PLIES {
        return Err(Damage::TooLong);
    }
    if entry.start_fen.len() > MAX_FEN_BYTES {
        return Err(Damage::BadStart);
    }
    let positions = entry.positions()?;
    check_result(&entry, &positions)?;
    Ok(entry)
}

/// The result and the reason have to fit the moves.
fn check_result(entry: &Entry, positions: &[Chess]) -> Result<(), Damage> {
    let last = &positions[positions.len() - 1];
    let ok = match entry.reason {
        Reason::Checkmate => last.is_checkmate() && entry.result == win(!last.turn()),
        Reason::Stalemate => last.is_stalemate() && entry.result == GameResult::Draw,
        Reason::Insufficient => last.is_insufficient_material() && entry.result == GameResult::Draw,
        Reason::FiftyMove => last.halfmoves() >= 100 && entry.result == GameResult::Draw,
        Reason::Repetition => repeated(positions) && entry.result == GameResult::Draw,
        Reason::MoveLimit => !entry.moves.is_empty() && entry.result == GameResult::Draw,
        Reason::Resigned => matches!(entry.result, GameResult::White | GameResult::Black),
        Reason::Left => entry.result == GameResult::Unfinished,
    };
    // `unfinished` goes with `left` only (the check above covers both directions).
    if ok && (entry.result == GameResult::Unfinished) == (entry.reason == Reason::Left) {
        Ok(())
    } else {
        Err(Damage::Inconsistent)
    }
}

/// The last position has occurred three times.
fn repeated(positions: &[Chess]) -> bool {
    let hash = |p: &Chess| u64::from(p.zobrist_hash::<Zobrist64>(EnPassantMode::Legal));
    let last = hash(&positions[positions.len() - 1]);
    positions.iter().filter(|p| hash(p) == last).count() >= 3
}

fn games_dir(dir: &Path) -> PathBuf {
    dir.join(GAMES_DIR)
}

/// Write the file of `entry`: `games/` is created when needed, then `<id>.json.tmp` is written
/// and synced, renamed to `<id>.json`, and the directory is synced. An entry of the same game
/// replaces the old file. On an error the temporary file is removed again (as far as that works)
/// and no partial `<id>.json` exists.
pub fn write(dir: &Path, entry: &Entry) -> io::Result<()> {
    if !is_game_id(&entry.id) {
        return Err(io::Error::new(io::ErrorKind::InvalidInput, "bad game id"));
    }
    let bytes = encode(entry)?;
    // Never write what could not be read back.
    decode(&bytes).map_err(|d| io::Error::new(io::ErrorKind::InvalidInput, format!("{d:?}")))?;
    create_data_dir(dir)?;
    let games = games_dir(dir);
    create_data_dir(&games)?;
    let tmp = games.join(format!("{}{TMP_EXT}", entry.id));
    let target = games.join(format!("{}{EXT}", entry.id));
    let done = write_synced(&tmp, &bytes)
        .and_then(|()| fs::rename(&tmp, &target))
        .and_then(|()| File::open(&games)?.sync_all());
    if done.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    done
}

/// Write the entry, then remove the oldest games beyond [`MAX_GAMES`]. A failing removal is
/// ignored; the entry just written is never removed.
pub fn store(dir: &Path, entry: &Entry) -> io::Result<()> {
    write(dir, entry)?;
    prune(dir, &entry.id);
    Ok(())
}

/// What reading `games/` found.
#[derive(Debug, Default)]
pub struct Listing {
    /// Newest first: `endedAt` descending, then id descending.
    pub games: Vec<Summary>,
    /// `games/` exists and could not be read.
    pub unreadable: bool,
}

fn file_id(name: &str) -> Option<&str> {
    let id = name.strip_suffix(EXT)?;
    is_game_id(id).then_some(id)
}

enum Slot {
    Good(Entry),
    Damaged,
    /// Could not be read; not looked at again, never touched.
    Unreadable,
}

fn read_entry(path: &Path, id: &str) -> Slot {
    let Ok(file) = File::open(path) else {
        return Slot::Unreadable;
    };
    let mut bytes = Vec::new();
    if file
        .take(MAX_SAVE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Slot::Unreadable;
    }
    match decode(&bytes) {
        // The name and the content have to agree.
        Ok(entry) if entry.id == id => Slot::Good(entry),
        _ => Slot::Damaged,
    }
}

/// Read the entries in `games/`: the regular files named `<16 hex>.json`, at most
/// [`MAX_ENTRIES`] directory entries. A damaged file is renamed to `<name>.damaged` (once: an
/// existing one is not overwritten) and not listed; an unreadable one is left as it is.
pub fn read_all(dir: &Path) -> (Vec<Entry>, bool) {
    let games = games_dir(dir);
    let read = match fs::read_dir(&games) {
        Ok(r) => r,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return (Vec::new(), false),
        Err(_) => return (Vec::new(), true),
    };
    // The names are collected first: renaming a damaged file while reading the folder could show
    // the same file twice.
    let items: Vec<_> = read.take(MAX_ENTRIES).flatten().collect();
    let mut out = Vec::new();
    for item in items {
        let name = item.file_name();
        let Some(id) = name.to_str().and_then(file_id) else {
            continue;
        };
        let path = item.path();
        // A link, a directory or anything else that is not a plain file is not read.
        match fs::symlink_metadata(&path) {
            Ok(m) if m.is_file() => {}
            _ => continue,
        }
        match read_entry(&path, id) {
            Slot::Good(entry) => out.push(entry),
            Slot::Unreadable => {}
            Slot::Damaged => set_aside(&path),
        }
    }
    (out, false)
}

fn set_aside(path: &Path) {
    let mut target = path.as_os_str().to_owned();
    target.push(DAMAGED_EXT);
    let target = PathBuf::from(target);
    if fs::symlink_metadata(&target).is_err() {
        let _ = fs::rename(path, &target);
    }
}

fn newest_first(a: &Summary, b: &Summary) -> std::cmp::Ordering {
    (b.ended_at, &b.id).cmp(&(a.ended_at, &a.id))
}

/// The list of summaries, newest first.
pub fn list(dir: &Path) -> Listing {
    let (entries, unreadable) = read_all(dir);
    let mut games: Vec<Summary> = entries.iter().map(Entry::summary).collect();
    games.sort_by(newest_first);
    Listing { games, unreadable }
}

/// One game, read again from its file (strictly). `None` for an id that is not valid, a file
/// that is not there or one that is not a good entry; the file is not touched.
pub fn load(dir: &Path, id: &str) -> Option<Entry> {
    if !is_game_id(id) {
        return None;
    }
    let path = games_dir(dir).join(format!("{id}{EXT}"));
    match fs::symlink_metadata(&path) {
        Ok(m) if m.is_file() => {}
        _ => return None,
    }
    match read_entry(&path, id) {
        Slot::Good(entry) => Some(entry),
        _ => None,
    }
}

/// Every game of the archive, newest first (`endedAt` descending, then id descending), as full
/// entries: the one public way for later changes (`game-analysis`, `local-puzzles`) to read all
/// games, next to [`load`] for one. The guarantees are those of design decision 9: each game has
/// a replayable move list from a legal start position (`Entry::positions` does not fail), the
/// user's colour, the strength, a result and a reason that fit the last position, `endedAt` and
/// `source`. A file that is damaged, too large, of an unknown version or not named like a game
/// is not yielded (a damaged one is set aside as `.damaged`, never deleted); at most
/// [`MAX_ENTRIES`] files are looked at; nothing panics. Games come from the files only: no save,
/// engine or network is needed.
pub fn games(dir: &Path) -> impl Iterator<Item = Entry> {
    let (mut entries, _) = read_all(dir);
    entries.sort_by(|a, b| (b.ended_at, &b.id).cmp(&(a.ended_at, &a.id)));
    entries.into_iter()
}

/// Delete the `<id>.json.tmp` files a crash left behind. They are never loaded.
pub fn remove_leftovers(dir: &Path) {
    let Ok(read) = fs::read_dir(games_dir(dir)) else {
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

/// Remove the oldest valid games beyond [`MAX_GAMES`], never `keep`. Failures are ignored.
fn prune(dir: &Path, keep: &str) {
    let listing = list(dir);
    let excess = listing.games.len().saturating_sub(MAX_GAMES);
    // The list is newest first, so the oldest are at the end.
    for s in listing
        .games
        .iter()
        .rev()
        .filter(|s| s.id != keep)
        .take(excess)
    {
        let _ = fs::remove_file(games_dir(dir).join(format!("{}{EXT}", s.id)));
    }
}
