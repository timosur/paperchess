//! The export folder and its files: names, the 200-file limit, and the atomic write (temporary
//! file, `fsync`, rename, `fsync` of the folder), as in [`crate::save`]. The folder is
//! `<data dir>/export/`, created on first use with mode 0755; files get mode 0644.
//!
//! Names are built here from fixed parts only — kind, UTC date and time, a slug of
//! `[a-z0-9-]` — so no text from outside ever reaches a path. An existing name gets a counter
//! (`-2`, `-3`, …): an export is never overwritten, and the app never deletes an export. The
//! data directory is a parameter; `tests.rs` holds the guard test that nothing of this module
//! reaches outside it (spec `export`: *Nothing is written to the library folder*).

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// The most files the export folder holds; the next export fails.
pub const MAX_FILES: usize = 200;
/// The most characters of a file name, extension included.
pub const MAX_NAME: usize = 80;
/// Room kept in the name for the clash counter (`-200` at most: the folder holds 200 files).
const COUNTER_ROOM: usize = 5;
/// The folder of the data directory that holds the exports.
const FOLDER: &str = "export";

/// What is exported; the first part of the file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Game,
    Position,
    Puzzle,
}

impl Kind {
    pub fn prefix(self) -> &'static str {
        match self {
            Kind::Game => "game",
            Kind::Position => "position",
            Kind::Puzzle => "puzzle",
        }
    }
}

/// The file type; the extension of the file name.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ext {
    Pdf,
    Pgn,
}

impl Ext {
    pub fn suffix(self) -> &'static str {
        match self {
            Ext::Pdf => "pdf",
            Ext::Pgn => "pgn",
        }
    }
}

/// Why an export did not happen. The saved game, the engine and the board are untouched either
/// way.
#[derive(Debug)]
pub enum Error {
    /// The folder holds [`MAX_FILES`] files. The message is the fixed text with the folder's
    /// path, ready to show.
    Full(String),
    /// The file could not be written (a read-only folder, no space): nothing with a final name
    /// exists; at worst a `.tmp` file is left, removed at the next export.
    Io(io::Error),
}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

/// The export folder of a data directory.
pub fn folder(data_dir: &Path) -> PathBuf {
    data_dir.join(FOLDER)
}

/// A slug of `[a-z0-9-]` from any text: lower case, every other character a dash, runs of
/// dashes collapsed, no dash at either end. Empty when nothing is left.
pub fn slugify(raw: &str) -> String {
    let mut out = String::new();
    let mut pending_dash = false;
    for ch in raw.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            if pending_dash && !out.is_empty() {
                out.push('-');
            }
            pending_dash = false;
            out.push(ch);
        } else {
            pending_dash = true;
        }
    }
    out
}

/// The stem of the file name (without extension and counter): `<kind>-<yyyy-mm-dd>-<hhmm>` and
/// the slug when it has something in it, truncated so the whole name fits [`MAX_NAME`] with
/// room for the counter.
pub fn stem(kind: Kind, slug: &str, now: SystemTime) -> String {
    let (year, month, day, hour, minute) = utc(now);
    let slug = slugify(slug);
    let mut stem = format!(
        "{}-{:04}-{:02}-{:02}-{:02}{:02}",
        kind.prefix(),
        year,
        month,
        day,
        hour,
        minute
    );
    if !slug.is_empty() {
        stem.push('-');
        stem.push_str(&slug);
    }
    // The parts are ASCII, so cutting at a byte is cutting at a character.
    let room = MAX_NAME - Ext::Pdf.suffix().len() - 1 - COUNTER_ROOM;
    stem.truncate(room);
    stem
}

/// UTC date and time of `now`, by hand (no clock crate): year, month, day, hour, minute.
pub(super) fn utc(now: SystemTime) -> (i64, u32, u32, u32, u32) {
    let secs = now
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    let days = secs.div_euclid(86_400);
    let day_secs = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    (
        year,
        month,
        day,
        (day_secs / 3600) as u32,
        ((day_secs % 3600) / 60) as u32,
    )
}

/// The civil date of a day count since the Unix epoch (Howard Hinnant's algorithm).
fn civil_from_days(z: i64) -> (i64, u32, u32) {
    let z = z + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let day = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let month = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    let year = yoe as i64 + era * 400;
    (if month <= 2 { year + 1 } else { year }, month, day)
}

/// Write `bytes` as a new export of `kind` (with the optional `slug`) into the export folder of
/// `data_dir`, at the UTC time `now`. Returns the full path of the new file.
///
/// The folder is created with mode 0755 when missing; leftover `.tmp` files are removed first;
/// the write is atomic (see [`write_temp`] and [`commit`]). Fails with [`Error::Full`] when the
/// folder already holds [`MAX_FILES`] files, and with [`Error::Io`] when the file cannot be
/// written.
pub fn export(
    data_dir: &Path,
    kind: Kind,
    ext: Ext,
    slug: &str,
    now: SystemTime,
    bytes: &[u8],
) -> Result<PathBuf, Error> {
    let dir = folder(data_dir);
    create_folder(&dir)?;
    remove_leftover_tmp(&dir);
    if count_files(&dir)? >= MAX_FILES {
        return Err(Error::Full(format!(
            "The export folder is full. Remove files from {} and try again.",
            dir.display()
        )));
    }
    let stem = stem(kind, slug, now);
    let path = unique(&dir, &stem, ext)?;
    write_atomic(&dir, &path, bytes)?;
    Ok(path)
}

/// Create the export folder with mode 0755; when it is new, sync its parent so the entry is on
/// disk (as [`crate::save`] does for the data directory).
fn create_folder(dir: &Path) -> io::Result<()> {
    if dir.is_dir() {
        return Ok(());
    }
    fs::create_dir_all(dir)?;
    fs::set_permissions(dir, fs::Permissions::from_mode(0o755))?;
    match dir.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => File::open(parent)?.sync_all(),
        _ => Ok(()),
    }
}

/// Remove the leftover temporary files of earlier runs: names that start with `.` and end with
/// `.tmp`. Best effort: a folder that cannot be read or written simply keeps them.
fn remove_leftover_tmp(dir: &Path) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        if let Some(name) = entry.file_name().to_str() {
            if name.starts_with('.') && name.ends_with(".tmp") {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

fn count_files(dir: &Path) -> io::Result<usize> {
    let mut count = 0;
    for entry in fs::read_dir(dir)? {
        entry?;
        count += 1;
    }
    Ok(count)
}

/// The first name of `stem` with `ext` that does not exist in `dir`, with the clash counter
/// (`stem-2.ext`, `stem-3.ext`, …). The folder holds at most [`MAX_FILES`] files, so a free name
/// exists among the first [`MAX_FILES`] candidates.
fn unique(dir: &Path, stem: &str, ext: Ext) -> Result<PathBuf, Error> {
    for n in 1..=MAX_FILES {
        let name = if n == 1 {
            format!("{stem}.{}", ext.suffix())
        } else {
            format!("{stem}-{n}.{}", ext.suffix())
        };
        debug_assert!(valid_name(&name));
        match fs::symlink_metadata(dir.join(&name)) {
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(dir.join(name)),
            Err(e) => return Err(Error::Io(e)),
            Ok(_) => continue,
        }
    }
    Err(Error::Full(format!(
        "The export folder is full. Remove files from {} and try again.",
        dir.display()
    )))
}

/// True when `name` is a safe file name for the export folder: at most [`MAX_NAME`] characters
/// of `[a-z0-9.-]`, and neither `.` nor `..`.
fn valid_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= MAX_NAME
        && name != "."
        && name != ".."
        && name
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '.')
}

/// The temporary file of `name` in `dir`: `.<name>.tmp`.
fn tmp_name(name: &str) -> String {
    format!(".{name}.tmp")
}

/// The first half of the atomic write: `bytes` to the temporary file `.<name>.tmp` of `dir`,
/// synced (mode 0644; a leftover is removed first). Public for the test that ends the app
/// between the two halves of a write.
pub fn write_temp(dir: &Path, name: &str, bytes: &[u8]) -> io::Result<()> {
    let tmp = dir.join(tmp_name(name));
    match fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o644)
        .open(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()
}

/// The second half of the atomic write: rename the temporary file over `name` and sync the
/// folder. Public for the test that ends the app between the two halves of a write.
pub fn commit(dir: &Path, name: &str) -> io::Result<()> {
    fs::rename(dir.join(tmp_name(name)), dir.join(name))?;
    File::open(dir)?.sync_all()
}

fn write_atomic(dir: &Path, path: &Path, bytes: &[u8]) -> Result<(), Error> {
    let name = match path.file_name().and_then(|n| n.to_str()) {
        Some(name) if valid_name(name) => name,
        _ => {
            return Err(Error::Io(io::Error::other(
                "the export file name is not safe; nothing was written",
            )))
        }
    };
    match write_temp(dir, name, bytes).and_then(|()| commit(dir, name)) {
        Ok(()) => Ok(()),
        Err(e) => {
            // A half-written temporary file is cleaned at once; a folder that cannot be written
            // keeps whatever it keeps.
            let _ = fs::remove_file(dir.join(tmp_name(name)));
            Err(Error::Io(e))
        }
    }
}

#[cfg(test)]
mod tests;
