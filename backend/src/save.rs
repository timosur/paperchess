//! The saved game: one JSON file in the data directory, written atomically after every move,
//! with the previous save kept as a backup. Reading is strict: the file is untrusted (it may
//! be truncated, garbage, oversized, from another version, or hold illegal moves), so a bad
//! file is "damaged", never a panic, and loading falls back to the backup or a new game.
//!
//! No network and no account: this module only uses `std::fs`. The directory is a parameter
//! (a temporary one in tests); the default is outside the AppLoad package folder, so updating
//! the package keeps the game.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use serde::{Deserialize, Serialize};
use shakmaty::Color;

use crate::engine::{maia_level, Opponent, Strength};
use crate::game::{Game, RestoreError, Status};

/// Where the tablet keeps the game: outside `/home/root/xovi/exthome/appload/<name>/`, which an
/// update replaces.
pub const DEFAULT_DATA_DIR: &str = "/home/root/.local/share/paperchess/";
/// The largest save file read; anything bigger is damaged. A full game of 1,000 plies is about
/// 6 KB.
pub const MAX_SAVE_BYTES: usize = 64 * 1024;
/// The status line after a fallback to the previous save.
pub const MSG_PREVIOUS: &str = crate::texts::SAVE_DAMAGED_PREVIOUS;
/// The status line after a fallback to a new game.
pub const MSG_NEW: &str = crate::texts::SAVE_DAMAGED_NEW;

const VERSION: u32 = 1;
const SAVE: &str = "save";
const PREV: &str = "save.prev";
/// The temporary file of a save. The name is fixed: one left by a crash is overwritten by the
/// next save and never loaded.
const TMP: &str = "save.tmp";
/// A `save` that was found damaged, kept for a person to look at (one slot).
const DAMAGED: &str = "save.damaged";

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum ColourName {
    White,
    Black,
}

/// The opponent kind as the save file holds it (`"stockfish"` / `"maia"`). Absent in older
/// files: Stockfish.
#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq, Default)]
#[serde(rename_all = "lowercase")]
enum OpponentName {
    #[default]
    Stockfish,
    Maia,
}

impl OpponentName {
    fn of(o: Opponent) -> OpponentName {
        match o {
            Opponent::Stockfish => OpponentName::Stockfish,
            Opponent::Maia => OpponentName::Maia,
        }
    }

    fn to_opponent(self) -> Opponent {
        match self {
            OpponentName::Stockfish => Opponent::Stockfish,
            OpponentName::Maia => Opponent::Maia,
        }
    }
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveFile {
    version: u32,
    colour: ColourName,
    strength: u16,
    /// The opponent kind. Absent in older files: `"stockfish"`.
    #[serde(default)]
    opponent: OpponentName,
    #[serde(rename = "startFen")]
    start_fen: String,
    moves: Vec<String>,
    /// The game was resigned (resigning is not a move). Absent in older files: not resigned.
    #[serde(default)]
    resigned: bool,
    /// The id of the game. Absent in older files: the game gets one when it is loaded and the
    /// next save holds it.
    #[serde(default, rename = "gameId")]
    game_id: Option<String>,
}

/// Only the version, read first so that a file of another version is rejected for that reason
/// whatever else it holds.
#[derive(Deserialize)]
struct VersionOnly {
    version: serde_json::Value,
}

/// Why a save file is damaged.
#[derive(Debug, PartialEq, Eq)]
pub enum Damage {
    /// Longer than [`MAX_SAVE_BYTES`].
    Oversized,
    /// Not JSON, truncated, or not the expected fields.
    Syntax,
    /// A version this app does not know.
    Version,
    /// A strength that is neither a number from 1320 to 3190, 20 (`Max`) nor an old level.
    /// An `opponent` value that is neither `"stockfish"` nor `"maia"` fails the parse, so it is
    /// `Syntax` like any other field that does not fit.
    Strength,
    /// The moves do not replay.
    Replay(RestoreError),
    /// A `gameId` that is not 16 lower-case hexadecimal characters.
    GameId,
}

/// The bytes of the save file for `game`.
pub fn encode(game: &Game) -> io::Result<Vec<u8>> {
    let file = SaveFile {
        version: VERSION,
        colour: match game.user() {
            Color::White => ColourName::White,
            Color::Black => ColourName::Black,
        },
        strength: game.strength(),
        opponent: OpponentName::of(game.opponent()),
        start_fen: game.start_fen(),
        moves: game.moves().iter().map(|m| m.to_string()).collect(),
        resigned: game.status() == Status::Resigned,
        game_id: Some(game.id().to_string()),
    };
    serde_json::to_vec(&file).map_err(io::Error::other)
}

/// Rebuild the game from the bytes of a save file. Strict: any problem is [`Damage`].
pub fn decode(bytes: &[u8]) -> Result<Game, Damage> {
    if bytes.len() > MAX_SAVE_BYTES {
        return Err(Damage::Oversized);
    }
    let version: VersionOnly = serde_json::from_slice(bytes).map_err(|_| Damage::Syntax)?;
    if version.version != VERSION {
        return Err(Damage::Version);
    }
    let file: SaveFile = serde_json::from_slice(bytes).map_err(|_| Damage::Syntax)?;
    let opponent = file.opponent.to_opponent();
    // For Maia the number is a level; one that is not shipped maps to the nearest shipped one,
    // ties to the higher (`1200` → `1300`), like the old-level migration, never damaged.
    let strength = match opponent {
        Opponent::Stockfish => Strength::from_saved(file.strength).ok_or(Damage::Strength)?,
        Opponent::Maia => Strength::Elo(maia_level(file.strength)),
    };
    let user = match file.colour {
        ColourName::White => Color::White,
        ColourName::Black => Color::Black,
    };
    let mut game = Game::from_san_moves(
        user,
        strength.number(),
        &file.start_fen,
        &file.moves,
        file.resigned,
    )
    .map_err(Damage::Replay)?;
    game.set_opponent(opponent);
    // A bad id is damage whatever else the file holds.
    if let Some(id) = &file.game_id {
        if !game.set_id(id) {
            return Err(Damage::GameId);
        }
    }
    Ok(game)
}

/// Save `game` in `dir`: create the directory if needed, write `save.tmp` and sync it, rotate
/// `save` to `save.prev`, rename the temporary file over `save`, sync the directory.
///
/// The new content is written and synced **before** the rotation (the task text lists the
/// rotation first): the effects are the same, but a failure while writing leaves `save` itself
/// in place, and the window with no `save` (rotated, not yet renamed) is one rename long. A
/// crash in that window leaves `save.prev` only (and a complete `save.tmp`), and loading
/// continues from there.
///
/// A current `save` that is not a good save (damaged content, or unreadable) is never rotated
/// over the backup: a damaged one is set aside as `save.damaged`; one that is not a regular file
/// (a directory, say) makes the save fail with an error and leaves `save.prev` alone.
///
/// A damaged `save.prev` is not overwritten by the rotation either: it is set aside as
/// `save.damaged` first. The slot holds one file, so a newer damaged file replaces an older one.
///
/// A `save` that is a symbolic link is not followed and not replaced: the save fails with the
/// "not a regular file" error, and nothing changes (the app itself never creates one).
pub fn save(dir: &Path, game: &Game) -> io::Result<()> {
    save_bytes(dir, &encode(game)?, write_synced)
}

enum Existing {
    Nothing,
    /// A good save: it becomes the backup.
    Rotate,
    /// Anything else readable as a file: kept as `save.damaged`, not rotated.
    SetAside,
}

fn save_bytes(
    dir: &Path,
    bytes: &[u8],
    write: impl Fn(&Path, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    create_data_dir(dir)?;
    let (save, prev, tmp) = (dir.join(SAVE), dir.join(PREV), dir.join(TMP));
    // Look at the current save before anything changes.
    let existing = match fs::symlink_metadata(&save) {
        Err(e) if e.kind() == io::ErrorKind::NotFound => Existing::Nothing,
        Err(e) => return Err(e),
        Ok(m) if !m.is_file() => {
            return Err(io::Error::other(
                "the save is not a regular file; nothing was changed and the backup is kept",
            ))
        }
        Ok(_) => match read_slot(&save) {
            Slot::Good(_) => Existing::Rotate,
            _ => Existing::SetAside,
        },
    };
    write(&tmp, bytes)?;
    match existing {
        Existing::Nothing => {}
        Existing::Rotate => {
            // A backup that is itself damaged is not overwritten: it is set aside (one slot).
            if matches!(read_slot(&prev), Slot::Damaged) {
                fs::rename(&prev, dir.join(DAMAGED))?;
            }
            fs::rename(&save, &prev)?
        }
        Existing::SetAside => fs::rename(&save, dir.join(DAMAGED))?,
    }
    fs::rename(&tmp, &save)?;
    File::open(dir)?.sync_all()
}

/// Create the data directory; when it is new, sync its parent so the entry is on disk.
pub(crate) fn create_data_dir(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    match dir.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => File::open(parent)?.sync_all(),
        _ => Ok(()),
    }
}

/// Write `bytes` to a new file at `path` (mode 0600; a leftover is removed first) and sync it.
pub(crate) fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    write_and_sync(&mut file, bytes)
}

fn write_and_sync(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    file.write_all(bytes)?;
    file.sync_all()
}

/// What starting the app finds.
pub enum Loaded {
    /// Start a new game; show `message` on the status line when there is one.
    NewGame { message: Option<&'static str> },
    /// Continue this game; show `message` when there is one.
    Restored {
        game: Game,
        message: Option<&'static str>,
    },
}

enum Slot {
    Missing,
    /// The file could not be read (permissions, I/O error, a directory...): nothing is known
    /// about its content, so it is never deleted or moved.
    Unreadable,
    /// It was read and is not a good save (garbage, truncated, illegal, oversized, unknown
    /// version).
    Damaged,
    Good(Game),
}

fn read_slot(path: &Path) -> Slot {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Slot::Missing,
        Err(_) => return Slot::Unreadable,
    };
    // One byte more than the limit shows an oversized file without reading all of it.
    let mut bytes = Vec::new();
    if file
        .take(MAX_SAVE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Slot::Unreadable;
    }
    match decode(&bytes) {
        Ok(game) => Slot::Good(game),
        Err(_) => Slot::Damaged,
    }
}

fn restored(game: Game, message: Option<&'static str>) -> Loaded {
    Loaded::Restored { game, message }
}

/// The backup after a `save` that could not be used.
fn fall_back(prev: &Path) -> Loaded {
    match read_slot(prev) {
        Slot::Good(game) => restored(game, Some(MSG_PREVIOUS)),
        _ => Loaded::NewGame {
            message: Some(MSG_NEW),
        },
    }
}

/// Load the game at start. Never panics, whatever the files hold, and never deletes a file:
///
/// - `save` good: continue from it, silently.
/// - `save` missing: a complete `save.tmp` (written and synced, but not yet renamed when the
///   app died) is the newest state, so it wins; else a good `save.prev` (the same crash, a
///   little earlier); both continue silently. Neither file: a new game, silently. A damaged or
///   unreadable `save.prev` gives a new game with [`MSG_NEW`] and is left where it is.
/// - `save` damaged (its content is bad, or its version unknown): it is moved to
///   `save.damaged` (one slot, overwritten next time), so the next save cannot rotate it over
///   the backup; then the backup is used with [`MSG_PREVIOUS`], or a new game with
///   [`MSG_NEW`].
/// - `save` unreadable (a permission or I/O error, a directory): left alone; the same fallback.
///   The next [`save`] does not rotate it either.
pub fn load(dir: &Path) -> Loaded {
    let (save_path, prev_path, tmp_path) = (dir.join(SAVE), dir.join(PREV), dir.join(TMP));
    match read_slot(&save_path) {
        Slot::Good(game) => restored(game, None),
        Slot::Missing => {
            if let Slot::Good(game) = read_slot(&tmp_path) {
                return restored(game, None);
            }
            match read_slot(&prev_path) {
                Slot::Good(game) => restored(game, None),
                Slot::Missing => Loaded::NewGame { message: None },
                Slot::Damaged | Slot::Unreadable => Loaded::NewGame {
                    message: Some(MSG_NEW),
                },
            }
        }
        Slot::Damaged => {
            // If this fails, the next save tries again and reports the error.
            let _ = fs::rename(&save_path, dir.join(DAMAGED));
            fall_back(&prev_path)
        }
        Slot::Unreadable => fall_back(&prev_path),
    }
}

/// The game a new start begins with: the user plays White at `1800`.
pub fn default_game() -> Game {
    Game::new(Color::White, crate::engine::DEFAULT_STRENGTH.number())
}

#[cfg(test)]
mod tests;
