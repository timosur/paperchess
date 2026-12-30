//! The marker `lichess.json`: a small file that says "a Lichess game (or a seek) was open", so that
//! after a crash or a restart the local engine stays off while the game can still be running. It
//! is written through the shared private-file writer, never touches the `save*` files, and is read
//! as untrusted input: a strict loader, a size limit, no panic, and anything unexpected means
//! "no marker".

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::store;

/// The file in the data directory.
pub const FILE: &str = "lichess.json";
/// A marker larger than this is damaged.
pub const MAX_FILE_BYTES: u64 = 4096;
/// How long a `seeking` marker locks the engine, in seconds (25 minutes).
pub const SEEK_LOCK_SECS: u64 = 25 * 60;
/// The marker is written again after this much lock time (5 minutes), in seconds.
pub const WRITE_EVERY_SECS: u64 = 5 * 60;
const MAX_LOCKED_FOR: u64 = 2_147_483_647;
const MAX_CLOCK_MINUTES: u64 = 180;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Seeking,
    Game,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields, rename_all = "camelCase")]
pub struct Marker {
    pub version: u32,
    pub phase: Phase,
    /// Only in the `game` phase: 8 characters `[A-Za-z0-9]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub game_id: Option<String>,
    /// Minutes, 1 to 180.
    pub time: u32,
    /// Seconds, 0 to 180.
    pub increment: u32,
    pub rated: bool,
    /// Unix seconds, positive.
    pub started_at: u64,
    /// Seconds of lock time seen so far.
    pub locked_for: u64,
    /// Unix seconds when the marker was last written, positive.
    pub seen_at: u64,
}

/// What reading the file gave.
#[derive(Debug, PartialEq, Eq)]
pub enum Loaded {
    Marker(Marker),
    /// No file, or one that could not be read for a reason that says nothing about its content.
    None,
    /// The file was damaged (too big, not JSON, an invalid field): it was deleted.
    Damaged,
}

fn valid_id(id: &str) -> bool {
    id.len() == 8 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

impl Marker {
    /// A `seeking` marker for a seek of `time`+`increment`.
    pub fn seeking(time: u32, increment: u32, rated: bool, now: u64) -> Marker {
        Marker {
            version: 1,
            phase: Phase::Seeking,
            game_id: None,
            time,
            increment,
            rated,
            started_at: now.max(1),
            locked_for: 0,
            seen_at: now.max(1),
        }
    }

    /// A `game` marker.
    pub fn game(id: &str, time: u32, increment: u32, rated: bool, now: u64) -> Marker {
        Marker {
            game_id: Some(id.to_string()),
            phase: Phase::Game,
            ..Marker::seeking(time, increment, rated, now)
        }
    }

    fn valid(&self) -> bool {
        let id_ok = match (self.phase, &self.game_id) {
            (Phase::Seeking, None) => true,
            (Phase::Game, Some(id)) => valid_id(id),
            _ => false,
        };
        self.version == 1
            && id_ok
            && (1..=MAX_CLOCK_MINUTES).contains(&u64::from(self.time))
            && u64::from(self.increment) <= MAX_CLOCK_MINUTES
            && self.started_at > 0
            && self.seen_at > 0
            && self.locked_for <= MAX_LOCKED_FOR
    }

    /// Lock time in seconds after which the lock is checked.
    pub fn limit(&self) -> u64 {
        match self.phase {
            Phase::Seeking => SEEK_LOCK_SECS,
            Phase::Game => lock_limit(self.time, self.increment),
        }
    }
}

/// `min(2 × 60 × time + 2 × 300 × increment, 6 h) + 10 min`, in seconds.
pub fn lock_limit(time: u32, increment: u32) -> u64 {
    let play = 2 * 60 * u64::from(time) + 2 * 300 * u64::from(increment);
    play.min(6 * 3600) + 10 * 60
}

/// The longest a lock can last: `lock_limit` at its 6 h cap, in seconds.
pub const MAX_LOCK_SECS: u64 = 6 * 3600 + 10 * 60;

/// The minutes of lock left, rounded up to a multiple of 10, at least 10, at most 999.
pub fn minutes_left(limit: u64, locked_for: u64) -> u64 {
    let secs = limit.saturating_sub(locked_for);
    let minutes = secs.div_ceil(60);
    (minutes.div_ceil(10) * 10).clamp(10, 999)
}

/// Write the marker (private file, temp file and rename).
pub fn save(dir: &Path, marker: &Marker) -> io::Result<()> {
    let bytes = serde_json::to_vec(marker).map_err(|_| io::Error::other("marker"))?;
    store::write_private(dir, FILE, &bytes, 0o600)
}

/// Delete the marker (no error when it is not there).
pub fn delete(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Read the marker. Damaged files are deleted.
pub fn load(dir: &Path) -> Loaded {
    let path = dir.join(FILE);
    let file = fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOFOLLOW)
        .open(&path);
    let Ok(file) = file else {
        return Loaded::None;
    };
    match read_marker(file) {
        Ok(Some(m)) => Loaded::Marker(m),
        Ok(None) => {
            let _ = delete(dir);
            Loaded::Damaged
        }
        Err(_) => Loaded::None,
    }
}

/// `Ok(None)` when the content is bad, `Err` when it could not be read.
fn read_marker(file: File) -> io::Result<Option<Marker>> {
    let meta = file.metadata()?;
    if !meta.is_file() {
        return Err(io::Error::other("not a file"));
    }
    if meta.len() > MAX_FILE_BYTES {
        return Ok(None);
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES + 1).read_to_end(&mut bytes)?;
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return Ok(None);
    }
    Ok(serde_json::from_slice::<Marker>(&bytes)
        .ok()
        .filter(Marker::valid))
}

/// The lock clock: how long the lock has run, counted from what the app saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LockClock {
    pub locked_for: u64,
    /// Unix milliseconds of the last look; whole seconds would count a second twice when the
    /// clock jitters around a boundary.
    pub seen_ms: u64,
}

impl LockClock {
    pub fn from_marker(m: &Marker) -> LockClock {
        LockClock {
            locked_for: m.locked_for,
            seen_ms: m.seen_at.saturating_mul(1000),
        }
    }

    /// At start: the wall time that passed since the marker was last written (never negative).
    /// `now_ms` is unix milliseconds.
    pub fn restart(&mut self, now_ms: u64) {
        self.locked_for = self
            .locked_for
            .saturating_add(now_ms.saturating_sub(self.seen_ms) / 1000)
            .min(MAX_LOCKED_FOR);
        self.seen_ms = now_ms.max(1);
    }

    /// While running: the larger of the monotonic time and the forward wall-clock time.
    /// `wall_ms` is unix milliseconds; a wall clock that stands still or goes back counts nothing.
    pub fn advance(&mut self, mono_secs: u64, wall_ms: u64) {
        let wall = wall_ms.saturating_sub(self.seen_ms) / 1000;
        self.locked_for = self
            .locked_for
            .saturating_add(mono_secs.max(wall))
            .min(MAX_LOCKED_FOR);
        self.seen_ms = wall_ms.max(1);
    }

    pub fn reached(&self, limit: u64) -> bool {
        self.locked_for >= limit
    }

    /// Put the clock into the marker, for writing.
    pub fn stamp(&self, m: &Marker) -> Marker {
        Marker {
            locked_for: self.locked_for,
            seen_at: (self.seen_ms / 1000).max(1),
            ..m.clone()
        }
    }
}

#[cfg(test)]
mod tests;
