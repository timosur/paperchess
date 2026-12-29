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

use crate::engine::Level;
use crate::game::{Game, RestoreError, Status};

/// Where the tablet keeps the game: outside `/home/root/xovi/exthome/appload/<name>/`, which an
/// update replaces.
pub const DEFAULT_DATA_DIR: &str = "/home/root/.local/share/paperchess/";
/// The largest save file read; anything bigger is damaged. A full game of 1,000 plies is about
/// 6 KB.
pub const MAX_SAVE_BYTES: usize = 64 * 1024;
/// The status line after a fallback to the previous save.
pub const MSG_PREVIOUS: &str = "The saved game could not be read. Started the previous save.";
/// The status line after a fallback to a new game.
pub const MSG_NEW: &str = "The saved game could not be read. Started a new game.";

const VERSION: u32 = 1;
const SAVE: &str = "save";
const PREV: &str = "save.prev";
/// The temporary file of a save. The name is fixed: one left by a crash is overwritten by the
/// next save and never loaded.
const TMP: &str = "save.tmp";

#[derive(Serialize, Deserialize, Debug, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
enum ColourName {
    White,
    Black,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SaveFile {
    version: u32,
    colour: ColourName,
    strength: u8,
    #[serde(rename = "startFen")]
    start_fen: String,
    moves: Vec<String>,
    /// The game was resigned (resigning is not a move). Absent in older files: not resigned.
    #[serde(default)]
    resigned: bool,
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
    /// The file could not be read.
    Unreadable,
    /// Longer than [`MAX_SAVE_BYTES`].
    Oversized,
    /// Not JSON, truncated, or not the expected fields.
    Syntax,
    /// A version this app does not know.
    Version,
    /// A strength that is not one of the five levels.
    Strength,
    /// The moves do not replay.
    Replay(RestoreError),
}

/// The bytes of the save file for `game`.
pub fn encode(game: &Game) -> Vec<u8> {
    let file = SaveFile {
        version: VERSION,
        colour: match game.user() {
            Color::White => ColourName::White,
            Color::Black => ColourName::Black,
        },
        strength: game.strength(),
        start_fen: game.start_fen(),
        moves: game.moves().iter().map(|m| m.to_string()).collect(),
        resigned: game.status() == Status::Resigned,
    };
    // Plain strings and numbers: serialising cannot fail.
    serde_json::to_vec(&file).unwrap_or_default()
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
    Level::from_skill(file.strength).ok_or(Damage::Strength)?;
    let user = match file.colour {
        ColourName::White => Color::White,
        ColourName::Black => Color::Black,
    };
    Game::from_san_moves(
        user,
        file.strength,
        &file.start_fen,
        &file.moves,
        file.resigned,
    )
    .map_err(Damage::Replay)
}

/// Save `game` in `dir`: create the directory if needed, write `save.tmp` and sync it, rotate
/// `save` to `save.prev`, rename the temporary file over `save`, sync the directory.
///
/// The new content is written and synced **before** the rotation (the task text lists the
/// rotation first): the effects are the same, but a failure while writing leaves `save` itself
/// in place, and the window with no `save` (rotated, not yet renamed) is one rename long. A
/// crash in that window leaves `save.prev` only, and loading continues from it silently.
pub fn save(dir: &Path, game: &Game) -> io::Result<()> {
    save_bytes(dir, &encode(game), write_synced)
}

fn save_bytes(
    dir: &Path,
    bytes: &[u8],
    write: impl Fn(&Path, &[u8]) -> io::Result<()>,
) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let (save, prev, tmp) = (dir.join(SAVE), dir.join(PREV), dir.join(TMP));
    write(&tmp, bytes)?;
    match fs::rename(&save, &prev) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    fs::rename(&tmp, &save)?;
    File::open(dir)?.sync_all()
}

fn write_synced(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .mode(0o600)
        .open(path)?;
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
    Damaged,
    Good(Game),
}

fn read_slot(path: &Path) -> Slot {
    let file = match File::open(path) {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Slot::Missing,
        Err(_) => return Slot::Damaged,
    };
    // One byte more than the limit shows an oversized file without reading all of it.
    let mut bytes = Vec::new();
    if file
        .take(MAX_SAVE_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return Slot::Damaged;
    }
    match decode(&bytes) {
        Ok(game) => Slot::Good(game),
        Err(_) => Slot::Damaged,
    }
}

/// Load the game at start. Never panics, whatever the files hold:
///
/// - `save` good: continue from it, silently.
/// - `save` missing, `save.prev` good (a crash between rotation and rename): continue from the
///   backup, silently.
/// - neither file: a new game, silently.
/// - `save` damaged: the damaged file is deleted (so the next save cannot rotate it over the
///   backup); with a good `save.prev` continue from it with [`MSG_PREVIOUS`], else a new game
///   with [`MSG_NEW`].
/// - `save` missing and `save.prev` damaged: it is deleted and a new game starts with
///   [`MSG_NEW`].
pub fn load(dir: &Path) -> Loaded {
    let (save_path, prev_path) = (dir.join(SAVE), dir.join(PREV));
    match read_slot(&save_path) {
        Slot::Good(game) => Loaded::Restored {
            game,
            message: None,
        },
        Slot::Missing => match read_slot(&prev_path) {
            Slot::Good(game) => Loaded::Restored {
                game,
                message: None,
            },
            Slot::Missing => Loaded::NewGame { message: None },
            Slot::Damaged => {
                let _ = fs::remove_file(&prev_path);
                Loaded::NewGame {
                    message: Some(MSG_NEW),
                }
            }
        },
        Slot::Damaged => {
            let _ = fs::remove_file(&save_path);
            match read_slot(&prev_path) {
                Slot::Good(game) => Loaded::Restored {
                    game,
                    message: Some(MSG_PREVIOUS),
                },
                Slot::Missing => Loaded::NewGame {
                    message: Some(MSG_NEW),
                },
                Slot::Damaged => {
                    let _ = fs::remove_file(&prev_path);
                    Loaded::NewGame {
                        message: Some(MSG_NEW),
                    }
                }
            }
        }
    }
}

/// The game a new start begins with: the user plays White at the `Normal` level.
pub fn default_game() -> Game {
    Game::new(Color::White, Level::Normal.skill())
}

#[cfg(test)]
mod tests;
