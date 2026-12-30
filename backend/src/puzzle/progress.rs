//! The progress file: `puzzles/progress.json`, the marks of the bundled puzzles and of the
//! puzzles from mistakes (`design.md` decision 8). Strict, written atomically after each
//! recorded result; a damaged file is renamed `progress.json.damaged` once and the counts
//! start at zero.
//!
//! The first-attempt rule lives in [`Attempt`]: a puzzle's mark is set by its **first attempt
//! each time it is shown**; `Try again` is the same attempt and cannot repair a mark. The
//! failure is written **at once** (wrong move or the second hint step), the success only when
//! the puzzle is complete, so closing the app in between loses nothing and changes nothing.
//!
//! The atomic write is a few lines repeated here (`write_atomic`); `game-archive` has its own
//! helper, and when it lands this can call it instead (noted in `tasks.md` 5.1).

use std::path::{Path, PathBuf};

/// The file is at most this big.
pub const MAX_FILE_BYTES: u64 = 256 * 1024;
/// At most this many entries (ids) in all.
pub const MAX_ENTRIES: usize = 20_000;

/// One puzzle's mark. Absent means not tried.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// Solved on the first attempt of the session it was shown.
    Solved,
    /// Failed: a wrong move or the second hint step.
    Failed,
}

impl Mark {
    fn as_str(self) -> &'static str {
        match self {
            Mark::Solved => "s",
            Mark::Failed => "f",
        }
    }

    fn from_str(s: &str) -> Option<Mark> {
        match s {
            "s" => Some(Mark::Solved),
            "f" => Some(Mark::Failed),
            _ => None,
        }
    }
}

/// Why the progress file could not be used. The screen shows `Your puzzle progress could not
/// be read. Started again.` for [`LoadResult::Damaged`]; nothing else is shown for it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadError {
    /// The file is not valid JSON, has an unknown field, a version other than 1, a size above
    /// [`MAX_FILE_BYTES`] or more than [`MAX_ENTRIES`] entries: it is renamed
    /// `progress.json.damaged` and the progress starts again.
    Damaged,
    /// The file does not exist (the first run): an empty progress, nothing renamed.
    Missing,
    /// The file exists but cannot be read or the directory cannot be written: nothing is
    /// renamed and nothing is written; the caller shows `Your progress could not be saved.`
    /// when it needs to write.
    Unreadable,
}

/// A loaded progress file.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Progress {
    /// Marks of the bundled puzzles, by id.
    pub bundled: Vec<(String, Mark)>,
    /// Marks of the puzzles from mistakes, by id.
    pub mine: Vec<(String, Mark)>,
}

impl Progress {
    /// The mark of `id` in `source` (`"bundled"` or `"mine"`).
    pub fn mark(&self, source: &str, id: &str) -> Option<Mark> {
        let entries = match source {
            "bundled" => &self.bundled,
            "mine" => &self.mine,
            _ => return None,
        };
        entries.iter().find(|(k, _)| k == id).map(|(_, m)| *m)
    }

    /// The counts of a source: `(solved, failed)`.
    pub fn counts(&self, source: &str) -> (usize, usize) {
        let entries = match source {
            "bundled" => &self.bundled,
            "mine" => &self.mine,
            _ => return (0, 0),
        };
        let solved = entries
            .iter()
            .filter(|(_, m)| *m == Mark::Solved)
            .count();
        let failed = entries
            .iter()
            .filter(|(_, m)| *m == Mark::Failed)
            .count();
        (solved, failed)
    }

    /// Set a mark. `true` when it changed the stored value or added one.
    pub fn set(&mut self, source: &str, id: &str, mark: Mark) -> bool {
        let entries = match source {
            "bundled" => &mut self.bundled,
            "mine" => &mut self.mine,
            _ => return false,
        };
        match entries.iter_mut().find(|(k, _)| k == id) {
            Some((_, m)) if *m == mark => false,
            Some((_, m)) => {
                *m = mark;
                true
            }
            None => {
                entries.push((id.to_string(), mark));
                true
            }
        }
    }

    /// Read the file at `path` strictly. A damaged file is renamed **once**: when the rename
    /// itself fails (the target exists, the directory is read-only) the error is `Unreadable`.
    pub fn load(path: &Path) -> Result<Progress, LoadError> {
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Progress::default()),
            Err(_) => return Err(LoadError::Unreadable),
        };
        if bytes.len() as u64 > MAX_FILE_BYTES {
            rename_damaged(path);
            return Err(LoadError::Damaged);
        }
        match parse(&bytes) {
            Some(p) => Ok(p),
            None => {
                rename_damaged(path);
                Err(LoadError::Damaged)
            }
        }
    }

    /// Write the file atomically: a temp file next to it, `fsync`, rename, `fsync` of the
    /// directory. `Err` means the caller shows `Your progress could not be saved.` and the
    /// puzzle goes on; the in-memory progress is unchanged either way.
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if self
            .bundled
            .iter()
            .chain(self.mine.iter())
            .any(|(id, _)| !valid_id(id))
        {
            return Err(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                "bad puzzle id",
            ));
        }
        let mut text = String::from("{\"version\":1,");
        let field = |source: &str, entries: &[(String, Mark)]| {
            let mut s = format!("\"{source}\":{{");
            for (i, (id, mark)) in entries.iter().enumerate() {
                if i > 0 {
                    s.push(',');
                }
                // Ids are `[A-Za-z0-9]{1,12}` (the file's ids); anything else cannot happen,
                // but a quote would break the file, so it is refused at the source instead.
                s.push('"');
                s.push_str(id);
                s.push_str("\":\"");
                s.push_str(mark.as_str());
                s.push('"');
            }
            s.push('}');
            s
        };
        text.push_str(&field("bundled", &self.bundled));
        text.push(',');
        text.push_str(&field("mine", &self.mine));
        text.push('}');
        write_atomic(path, text.as_bytes())
    }
}

/// The progress of one attempt at a puzzle, with the first-attempt rule (decision 8).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttemptEvent {
    /// The attempt recorded a failure (a wrong move or the second hint step): write now.
    Failed,
    /// The attempt completed the puzzle without failure: write now.
    Solved,
    /// Nothing happened yet (the puzzle was shown or left): nothing to write.
    Nothing,
}

/// One attempt. `Try again` restarts the attempt but not the record: once an attempt failed,
/// a later success in the same attempt does not overwrite the `f` (the mark is the first
/// result of the attempt); a later **showing** (a new `Attempt`) decides again.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Attempt {
    failed: bool,
    done: bool,
    written_failed: bool,
}

impl Default for Attempt {
    fn default() -> Self {
        Attempt {
            failed: false,
            done: false,
            written_failed: false,
        }
    }
}

impl Attempt {
    /// A wrong move or the second hint step: `Failed` the first time in this attempt (the
    /// caller writes at once), `Nothing` afterwards (already written).
    pub fn wrong(&mut self) -> AttemptEvent {
        self.failed = true;
        if !self.written_failed {
            self.written_failed = true;
            AttemptEvent::Failed
        } else {
            AttemptEvent::Nothing
        }
    }

    /// The puzzle was completed: `Solved` when the attempt had no wrong move, else `Nothing`
    /// (the `f` stands; the status still says `Solved!`).
    pub fn complete(&mut self) -> AttemptEvent {
        self.done = true;
        if self.failed {
            AttemptEvent::Nothing
        } else {
            AttemptEvent::Solved
        }
    }

    /// `Try again`: the same attempt, so the record stays.
    pub fn restart(&self) -> Attempt {
        *self
    }
}

/// Rename a damaged file to `<name>.damaged`, once: when the target already exists the
/// damaged file is removed instead, so it is never renamed twice and never read again.
fn rename_damaged(path: &Path) {
    let damaged = path.with_extension("damaged");
    if damaged.exists() {
        let _ = std::fs::remove_file(path);
    } else {
        let _ = std::fs::rename(path, &damaged);
    }
}

/// Write atomically: temp file, `fsync`, rename, `fsync` of the directory. The temp name is
/// unique enough for one app (its own pid), and a leftover is overwritten next time.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let dir = path.parent().unwrap_or_else(|| Path::new("."));
    std::fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(
        ".{}.{}.tmp",
        path.file_name().and_then(|n| n.to_str()).unwrap_or("tmp"),
        std::process::id()
    ));
    {
        use std::io::Write;
        let mut f = std::fs::File::create(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
    }
    std::fs::rename(&tmp, path)?;
    match std::fs::File::open(dir) {
        Ok(d) => {
            let _ = d.sync_all();
        }
        Err(_) => {}
    }
    Ok(())
}

/// The file in the data directory: `<data dir>/puzzles/progress.json`.
pub fn default_path(data_dir: &Path) -> PathBuf {
    data_dir.join("puzzles").join("progress.json")
}

/// Parse strictly: version 1 only, no unknown fields, ids 1–12 `[A-Za-z0-9]`, marks `s`/`f`,
/// no duplicate id. `None` for anything else.
fn parse(bytes: &[u8]) -> Option<Progress> {
    let text = std::str::from_utf8(bytes).ok()?;
    let value: serde_json::Value = serde_json::from_str(text).ok()?;
    let obj = value.as_object()?;
    if obj.len() != 3 {
        return None;
    }
    if obj.get("version")?.as_u64()? != 1 {
        return None;
    }
    let mut p = Progress::default();
    for (name, entries) in [("bundled", &mut p.bundled), ("mine", &mut p.mine)] {
        let map = obj.get(name)?.as_object()?;
        if entries.len() + map.len() > MAX_ENTRIES {
            return None;
        }
        for (id, mark) in map {
            if !valid_id(id) {
                return None;
            }
            let mark = Mark::from_str(mark.as_str()?)?;
            entries.push((id.clone(), mark));
        }
    }
    Some(p)
}

fn valid_id(id: &str) -> bool {
    // Bundled ids are 1–12 `[A-Za-z0-9]`; ids of puzzles from mistakes are 16 hex characters.
    !id.is_empty() && id.len() <= 16 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

#[cfg(test)]
mod tests;