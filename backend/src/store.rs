//! Small private files in the data directory: written whole, through a temporary file that is
//! created with its final mode (so a secret is never readable by others, not even for a moment),
//! synced, renamed over the old file, and the directory synced. `save.rs` has its own writer and
//! is not touched by this module.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Write `bytes` to `dir/name` with the given `mode` (for example `0o600`): temp file in the same
/// directory (created with `mode`, `create_new`), `fsync`, rename, directory `fsync`. A crash
/// leaves the old file or the new one, never a half-written file. The temporary file is named
/// `.<name>.tmp`; one left by a crash is removed first.
pub fn write_private(dir: &Path, name: &str, bytes: &[u8], mode: u32) -> io::Result<()> {
    fs::create_dir_all(dir)?;
    let tmp = dir.join(format!(".{name}.tmp"));
    match fs::remove_file(&tmp) {
        Ok(()) => {}
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let result = (|| {
        let mut f = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&tmp)?;
        f.write_all(bytes)?;
        f.sync_all()?;
        drop(f);
        fs::rename(&tmp, dir.join(name))?;
        #[cfg(test)]
        if tests::FAIL_AFTER_RENAME.with(|f| f.get()) {
            return Err(io::Error::other("injected: failed after the rename"));
        }
        File::open(dir)?.sync_all()
    })();
    if result.is_err() {
        let _ = fs::remove_file(&tmp);
    }
    result
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::cell::Cell;

    thread_local! {
        /// Test-only fault: the write fails after the rename (a file is on disk, the call errs).
        /// Needs no `chmod`, so it also works as root.
        pub(crate) static FAIL_AFTER_RENAME: Cell<bool> = const { Cell::new(false) };
    }
    use std::os::unix::fs::PermissionsExt;

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pc-store-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d
    }

    #[test]
    fn the_file_is_there_with_its_mode_and_no_temp_file_is_left() {
        let d = tmpdir("mode");
        write_private(&d, "secret", b"one", 0o600).expect("write");
        write_private(&d, "secret", b"two", 0o600).expect("overwrite");
        assert_eq!(fs::read(d.join("secret")).expect("read"), b"two");
        let mode = fs::metadata(d.join("secret"))
            .expect("meta")
            .permissions()
            .mode();
        assert_eq!(mode & 0o777, 0o600);
        let names: Vec<_> = fs::read_dir(&d)
            .expect("dir")
            .flatten()
            .map(|e| e.file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("secret")]);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn a_temp_file_left_by_a_crash_is_replaced() {
        let d = tmpdir("crash");
        fs::create_dir_all(&d).expect("dir");
        fs::write(d.join(".secret.tmp"), b"half").expect("stale");
        fs::set_permissions(d.join(".secret.tmp"), fs::Permissions::from_mode(0o644))
            .expect("mode");
        write_private(&d, "secret", b"whole", 0o600).expect("write");
        assert_eq!(fs::read(d.join("secret")).expect("read"), b"whole");
        assert_eq!(
            fs::metadata(d.join("secret"))
                .expect("meta")
                .permissions()
                .mode()
                & 0o777,
            0o600
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn an_impossible_place_is_an_error() {
        assert!(write_private(Path::new("/proc/nonexistent/x"), "f", b"x", 0o600).is_err());
    }
}
