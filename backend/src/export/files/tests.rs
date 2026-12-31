//! Tests of the export folder and the atomic write (spec `export`: *Files are named safely and
//! never overwritten*, *Export is written atomically and never touches the game*).

use super::*;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary data directory (not created yet), removed at the end.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        Tmp(std::env::temp_dir().join(format!(
            "paperchess-export-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        )))
    }

    fn dir(&self) -> &Path {
        &self.0
    }

    fn export(
        &self,
        kind: Kind,
        slug: &str,
        now: SystemTime,
        bytes: &[u8],
    ) -> Result<PathBuf, Error> {
        export(self.dir(), kind, Ext::Pdf, slug, now, bytes)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A fixed time: 2026-12-30 14:12 UTC (1798639920 s after the epoch).
fn now() -> SystemTime {
    SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_798_639_920)
}

/// The UTC date of `now()`: 2026-12-30 14:12.
#[test]
fn the_date_is_utc() {
    let (year, month, day, hour, minute) = utc(now());
    assert_eq!((year, month, day, hour, minute), (2026, 12, 30, 14, 12));
    // Known reference points of the algorithm.
    assert_eq!(civil_from_days(0), (1970, 1, 1));
    assert_eq!(civil_from_days(-1), (1969, 12, 31));
    assert_eq!(civil_from_days(20_454), (2026, 1, 1));
}

#[test]
fn a_slug_is_only_lowercase_ascii_alphanumerics_and_dashes() {
    assert_eq!(slugify("Stockfish Normal"), "stockfish-normal");
    assert_eq!(slugify("  Hello, World!  "), "hello-world");
    assert_eq!(slugify("ÄÖÜ ß 漢字"), "");
    assert_eq!(slugify("a..b--c"), "a-b-c");
    assert_eq!(slugify("--x-"), "x");
    assert!(slugify("").is_empty());
}

#[test]
fn a_name_is_within_the_limit_for_a_hostile_slug() {
    let t = Tmp::new();
    // A slug of the maximum length is cut so the name still fits, with room for the counter.
    let long = "x".repeat(500);
    let name = stem(Kind::Game, &long, now());
    let full = format!("{name}.{}", Ext::Pdf.suffix());
    assert!(full.len() <= MAX_NAME - COUNTER_ROOM + 4, "{full}");
    assert!(valid_name(&full));
    let path = t.export(Kind::Game, &long, now(), b"x").unwrap();
    assert!(valid_name(path.file_name().unwrap().to_str().unwrap()));
}

#[test]
fn the_name_is_kind_date_slug_and_extension() {
    let t = Tmp::new();
    let path = t
        .export(Kind::Game, "stockfish (normal)", now(), b"%PDF-1.4")
        .unwrap();
    assert_eq!(
        path.file_name().unwrap().to_str().unwrap(),
        "game-2026-12-30-1412-stockfish-normal.pdf"
    );
    assert_eq!(path.parent().unwrap(), folder(t.dir()).as_path());
    // The position and the puzzle of the same minute differ in the kind, never clash.
    let pos = t.export(Kind::Position, "", now(), b"x").unwrap();
    let puz = t.export(Kind::Puzzle, "", now(), b"x").unwrap();
    assert_eq!(
        pos.file_name().unwrap().to_str().unwrap(),
        "position-2026-12-30-1412.pdf"
    );
    assert_eq!(
        puz.file_name().unwrap().to_str().unwrap(),
        "puzzle-2026-12-30-1412.pdf"
    );
}

// Spec scenario "Two exports in the same minute": the second gets `-2`, the first is unchanged.
#[test]
fn two_exports_in_the_same_minute_get_a_counter() {
    let t = Tmp::new();
    let first = t.export(Kind::Game, "stockfish", now(), b"first").unwrap();
    let second = t.export(Kind::Game, "stockfish", now(), b"second").unwrap();
    let third = t.export(Kind::Game, "stockfish", now(), b"third").unwrap();
    assert_eq!(
        first.file_name().unwrap(),
        "game-2026-12-30-1412-stockfish.pdf"
    );
    assert_eq!(
        second.file_name().unwrap(),
        "game-2026-12-30-1412-stockfish-2.pdf"
    );
    assert_eq!(
        third.file_name().unwrap(),
        "game-2026-12-30-1412-stockfish-3.pdf"
    );
    assert_eq!(
        fs::read(&first).unwrap(),
        b"first",
        "the first file is unchanged"
    );
    assert_eq!(fs::read(&second).unwrap(), b"second");
}

// Spec scenario "The folder is full": nothing is written.
#[test]
fn a_full_folder_writes_nothing() {
    let t = Tmp::new();
    let dir = folder(t.dir());
    fs::create_dir_all(&dir).unwrap();
    for i in 0..MAX_FILES {
        fs::write(dir.join(format!("filler-{i}")), b"x").unwrap();
    }
    let err = t.export(Kind::Game, "x", now(), b"data").unwrap_err();
    match err {
        Error::Full(msg) => {
            assert!(msg.contains("The export folder is full."), "{msg}");
            assert!(msg.contains(&dir.display().to_string()), "{msg}");
        }
        other => panic!("expected Full, got {other:?}"),
    }
    assert_eq!(
        fs::read_dir(&dir).unwrap().count(),
        MAX_FILES,
        "nothing added"
    );
}

// Spec scenario "The app is closed during an export": between the two halves nothing has a
// final name; the next export removes the leftover temporary file.
#[test]
fn a_crash_between_the_two_halves_leaves_no_final_name() {
    let t = Tmp::new();
    let dir = folder(t.dir());
    fs::create_dir_all(&dir).unwrap();
    write_temp(&dir, "game-2026-12-30-1412-x.pdf", b"half").unwrap();
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_str().unwrap().to_string())
        .collect();
    assert_eq!(names, vec![".game-2026-12-30-1412-x.pdf.tmp"]);
    // The crash. The next export runs (it takes the data directory) and cleans up.
    let path = export(t.dir(), Kind::Game, Ext::Pdf, "x", now(), b"whole").unwrap();
    assert_eq!(fs::read(&path).unwrap(), b"whole");
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_str().unwrap().to_string())
        .collect();
    assert_eq!(names, vec!["game-2026-12-30-1412-x.pdf"]);
}

// Spec scenario "The disk is full or read-only": the error, no partial file with a final name.
// A read-only folder is used (the sandbox has no way to fill a disk).
#[test]
fn a_read_only_folder_fails_cleanly() {
    let t = Tmp::new();
    let dir = folder(t.dir());
    fs::create_dir_all(&dir).unwrap();
    let first = t.export(Kind::Game, "x", now(), b"good").unwrap();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o555)).unwrap();
    if fs::write(dir.join("probe"), b"x").is_ok() {
        // Root ignores directory permissions (CI runs as root): nothing to test here.
        fs::remove_file(dir.join("probe")).unwrap();
        eprintln!("skipped: the process can write into a read-only folder (root)");
        return;
    }
    let err = t.export(Kind::Game, "x", now(), b"again").unwrap_err();
    assert!(matches!(err, Error::Io(_)), "{err:?}");
    // No file with a second name, no leftover temporary file, and the first export is intact.
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o755)).unwrap();
    let names: Vec<String> = fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_str().unwrap().to_string())
        .collect();
    assert_eq!(names, vec!["game-2026-12-30-1412-x.pdf"]);
    assert_eq!(fs::read(&first).unwrap(), b"good");
}

#[test]
fn the_folder_is_created_once_with_mode_0755_and_files_with_0644() {
    let t = Tmp::new();
    assert!(!folder(t.dir()).exists());
    let path = t.export(Kind::Game, "x", now(), b"x").unwrap();
    use std::os::unix::fs::PermissionsExt;
    assert_eq!(
        fs::metadata(folder(t.dir())).unwrap().permissions().mode() & 0o777,
        0o755
    );
    assert_eq!(
        fs::metadata(&path).unwrap().permissions().mode() & 0o777,
        0o644
    );
    // Existing files are not touched by a later export.
    t.export(Kind::Game, "x", now(), b"y").unwrap();
    assert_eq!(
        fs::metadata(folder(t.dir())).unwrap().permissions().mode() & 0o777,
        0o755
    );
}

#[test]
fn only_allowed_characters_in_names() {
    for name in [
        "game-2026-12-30-1412.pdf",
        "game-2026-12-30-1412-stockfish-2.pdf",
        "position-2026-12-30-1412.pgn",
    ] {
        assert!(valid_name(name), "{name}");
    }
    for name in [
        "",
        ".",
        "..",
        "Game.pdf",
        "game 1.pdf",
        "game/1.pdf",
        "../x.pdf",
        "game.PDF",
        &"x".repeat(MAX_NAME + 1),
    ] {
        assert!(!valid_name(name), "{name}");
    }
    // The temporary name of any valid name is itself a `.tmp` name.
    assert_eq!(tmp_name("game-x.pdf"), ".game-x.pdf.tmp");
}

// Spec scenario "The disk is full or read-only", also as root (CI): a folder with a file in it
// sits where the temporary file goes, so neither the clean-up nor the write can replace it.
#[test]
fn a_write_that_fails_leaves_no_final_name_whoever_runs_it() {
    let t = Tmp::new();
    let dir = folder(t.dir());
    let first = t.export(Kind::Game, "x", now(), b"good").unwrap();
    let blocked = dir.join(tmp_name("game-2026-12-30-1412-x-2.pdf"));
    fs::create_dir(&blocked).unwrap();
    fs::write(blocked.join("in-the-way"), b"x").unwrap();
    let err = t.export(Kind::Game, "x", now(), b"again").unwrap_err();
    assert!(matches!(err, Error::Io(_)), "{err:?}");
    assert!(!dir.join("game-2026-12-30-1412-x-2.pdf").exists());
    assert_eq!(fs::read(&first).unwrap(), b"good");
}
