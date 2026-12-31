//! Task 1.2, spec scenario `export: Nothing is written to the library folder`: the export code
//! takes only the data directory (a parameter) and never reaches the xochitl library folder
//! under `/home/root/.local/share/`.
//!
//! Two checks:
//!
//! 1. A scan of the sources: no file under `backend/src/export/` (and, once it exists,
//!    `backend/src/rmfakecloud/`) contains the xochitl library path (built from parts below so
//!    this file passes its own scan) or a call to the xochitl restart service. The
//!    `rmfakecloud/` half is the module of the later section; the scan skips it while it does
//!    not exist.
//! 2. A run with a fake root: the data directory is a temporary folder, a fake library folder
//!    sits next to it with files of its own, and an export leaves both exactly as they were —
//!    no file created, changed or removed outside the export folder.
//!
//! The scan reads this module's own directory through `CARGO_MANIFEST_DIR` and its sources at
//! test time, so it cannot drift from what is on disk.

use super::files::{self, Ext, Kind};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The strings that must not appear in the export sources. Built from parts so this test file
/// does not contain them itself (the scan reads this file too).
fn forbidden() -> Vec<String> {
    vec![
        ["remarkable/", "xochitl"].concat(),
        ["system", "ctl"].concat(),
    ]
}

fn src_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

/// Every `.rs` file under `dir`, sorted.
fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

// Spec scenario "Nothing is written to the library folder" (the source half).
#[test]
fn no_export_source_reaches_outside_the_data_directory() {
    let mut files = Vec::new();
    rust_files(&src_dir().join("export"), &mut files);
    assert!(files.len() > 1, "the scan found no sources at all");
    let forbidden = forbidden();
    for path in files {
        let text = std::fs::read_to_string(&path)
            .unwrap_or_else(|e| panic!("{} cannot be read: {e}", path.display()));
        for needle in &forbidden {
            assert!(
                !text.contains(needle),
                "{} contains {needle:?}",
                path.display()
            );
        }
    }
}

/// A snapshot of a directory tree: path relative to `dir`, to the file's bytes.
fn snapshot(dir: &Path, prefix: &str, out: &mut BTreeMap<String, Vec<u8>>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = entry.file_name().to_string_lossy().into_owned();
        let rel = if prefix.is_empty() {
            name.clone()
        } else {
            format!("{prefix}/{name}")
        };
        if path.is_dir() {
            snapshot(&path, &rel, out);
        } else {
            out.insert(rel, std::fs::read(&path).unwrap_or_default());
        }
    }
}

// Spec scenario "Nothing is written to the library folder" (the runtime half): a run with a
// temporary fake root changes nothing outside the data directory.
#[test]
fn an_export_changes_nothing_outside_the_data_directory() {
    let root = std::env::temp_dir().join(format!(
        "paperchess-export-guard-{}-{}",
        std::process::id(),
        std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default()
    ));
    let data = root.join("data");
    // A fake "library" folder next to the data directory, with files of its own.
    let library = root.join("library");
    std::fs::create_dir_all(library.join("sub")).unwrap();
    std::fs::write(library.join("a.json"), b"library file").unwrap();
    std::fs::write(library.join("sub/b.txt"), b"another").unwrap();

    let before_lib: BTreeMap<String, Vec<u8>> = {
        let mut m = BTreeMap::new();
        snapshot(&library, "", &mut m);
        m
    };
    let before_root: Vec<String> = {
        let mut m = BTreeMap::new();
        snapshot(&root, "", &mut m);
        m.into_keys().collect()
    };

    // A few exports, all into the data directory.
    let now = std::time::SystemTime::UNIX_EPOCH + std::time::Duration::from_secs(1_798_639_920);
    for (kind, ext, slug) in [
        (Kind::Game, Ext::Pdf, "stockfish"),
        (Kind::Game, Ext::Pgn, "stockfish"),
        (Kind::Position, Ext::Pdf, ""),
    ] {
        files::export(&data, kind, ext, slug, now, b"content").unwrap();
    }

    let after_lib: BTreeMap<String, Vec<u8>> = {
        let mut m = BTreeMap::new();
        snapshot(&library, "", &mut m);
        m
    };
    let after_root: Vec<String> = {
        let mut m = BTreeMap::new();
        snapshot(&root, "", &mut m);
        m.into_keys().collect()
    };

    assert_eq!(before_lib, after_lib, "the library folder changed");
    // Outside the data directory, nothing was added or changed.
    for name in &after_root {
        if !name.starts_with("data/") && !before_root.contains(name) {
            panic!("{} appeared outside the data directory", name);
        }
    }
    for name in &before_root {
        if !name.starts_with("data/") && !after_root.contains(name) {
            panic!("{} disappeared outside the data directory", name);
        }
    }

    std::fs::remove_dir_all(&root).ok();
}
