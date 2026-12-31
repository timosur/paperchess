use super::*;

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!("paperchess-prog-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Tmp(p)
    }
    fn file(&self) -> PathBuf {
        self.0.join("progress.json")
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_missing_file_is_an_empty_progress() {
    let t = Tmp::new("missing");
    assert_eq!(Progress::load(&t.file()).unwrap(), Progress::default());
    assert!(!t.0.join("progress.json.damaged").exists());
}

#[test]
fn progress_round_trips_through_the_file() {
    let t = Tmp::new("round");
    let mut p = Progress::default();
    p.set("bundled", "00abc", Mark::Solved);
    p.set("bundled", "00abd", Mark::Failed);
    p.set("mine", "0123456789abcdef", Mark::Failed);
    p.save(&t.file()).unwrap();
    let q = Progress::load(&t.file()).unwrap();
    assert_eq!(q.mark("bundled", "00abc"), Some(Mark::Solved));
    assert_eq!(q.mark("bundled", "00abd"), Some(Mark::Failed));
    assert_eq!(q.mark("mine", "0123456789abcdef"), Some(Mark::Failed));
    assert_eq!(q.mark("bundled", "zzz"), None);
    assert_eq!(q.counts("bundled"), (1, 1));
    assert_eq!(q.counts("mine"), (0, 1));
    assert_eq!(q.counts("other"), (0, 0));
}

#[test]
fn a_damaged_progress_file_is_renamed_once_and_progress_starts_again() {
    for (i, bad) in [
        "not json",
        "{}",
        "{\"version\":2,\"bundled\":{},\"mine\":{}}",
        "{\"version\":1,\"bundled\":{},\"mine\":{},\"extra\":1}",
        "{\"version\":1,\"bundled\":{\"a b\":\"s\"},\"mine\":{}}",
        "{\"version\":1,\"bundled\":{\"abc\":\"x\"},\"mine\":{}}",
        "{\"version\":1,\"bundled\":[],\"mine\":{}}",
    ]
    .iter()
    .enumerate()
    {
        let t = Tmp::new(&format!("dmg{i}"));
        std::fs::write(t.file(), bad).unwrap();
        assert_eq!(Progress::load(&t.file()), Err(LoadError::Damaged), "{bad}");
        assert!(t.0.join("progress.json.damaged").exists());
        assert!(!t.file().exists());
        // the next load is a fresh start, not a second error
        assert_eq!(Progress::load(&t.file()).unwrap(), Progress::default());
    }
}

#[test]
fn an_oversized_progress_file_is_damaged() {
    let t = Tmp::new("big");
    std::fs::write(t.file(), vec![b' '; MAX_FILE_BYTES as usize + 1]).unwrap();
    assert_eq!(Progress::load(&t.file()), Err(LoadError::Damaged));
}

#[test]
fn progress_that_cannot_be_written_is_an_error_and_memory_is_unchanged() {
    let t = Tmp::new("ro");
    // the target is a directory: the rename fails
    std::fs::create_dir_all(t.file()).unwrap();
    let mut p = Progress::default();
    p.set("bundled", "a1", Mark::Solved);
    assert!(p.save(&t.file()).is_err());
    assert_eq!(p.mark("bundled", "a1"), Some(Mark::Solved));
}

#[test]
fn an_id_that_would_break_the_file_is_refused_on_save() {
    let t = Tmp::new("badid");
    let mut p = Progress::default();
    p.set("bundled", "a\"b", Mark::Solved);
    assert!(p.save(&t.file()).is_err());
    assert!(!t.file().exists());
}

#[test]
fn a_leftover_temp_file_does_not_replace_the_real_one() {
    let t = Tmp::new("kill");
    let mut p = Progress::default();
    p.set("bundled", "a1", Mark::Solved);
    p.save(&t.file()).unwrap();
    // a write killed in the middle leaves a half temp file and the old file intact
    std::fs::write(
        t.0.join(format!(".progress.json.{}.tmp", std::process::id() + 1)),
        "{\"vers",
    )
    .unwrap();
    assert_eq!(
        Progress::load(&t.file()).unwrap().mark("bundled", "a1"),
        Some(Mark::Solved)
    );
    // the next save still works and leaves only the file (its own temp is renamed away)
    p.set("bundled", "a2", Mark::Failed);
    p.save(&t.file()).unwrap();
    assert_eq!(Progress::load(&t.file()).unwrap().counts("bundled"), (1, 1));
}

#[test]
fn set_reports_whether_the_stored_mark_changed() {
    let mut p = Progress::default();
    assert!(p.set("bundled", "a", Mark::Failed));
    assert!(!p.set("bundled", "a", Mark::Failed));
    assert!(p.set("bundled", "a", Mark::Solved));
    assert!(!p.set("nowhere", "a", Mark::Solved));
}

// ---- the first-attempt rule ----

#[test]
fn solved_first_time_is_a_solved_mark() {
    let mut a = Attempt::default();
    assert_eq!(a.complete(), AttemptEvent::Solved);
}

#[test]
fn a_wrong_move_fails_at_once_and_only_once() {
    let mut a = Attempt::default();
    assert_eq!(a.wrong(), AttemptEvent::Failed);
    assert_eq!(a.wrong(), AttemptEvent::Nothing);
}

#[test]
fn retry_does_not_repair_the_mark() {
    let mut a = Attempt::default();
    assert_eq!(a.wrong(), AttemptEvent::Failed);
    let mut again = a.restart();
    assert_eq!(again.complete(), AttemptEvent::Nothing);
}

#[test]
fn shown_again_later_decides_again() {
    let mut p = Progress::default();
    let mut first = Attempt::default();
    assert_eq!(first.wrong(), AttemptEvent::Failed);
    p.set("bundled", "a", Mark::Failed);
    let mut second = Attempt::default();
    assert_eq!(second.complete(), AttemptEvent::Solved);
    p.set("bundled", "a", Mark::Solved);
    assert_eq!(p.mark("bundled", "a"), Some(Mark::Solved));
}

#[test]
fn leaving_without_trying_writes_nothing() {
    // No event is produced until a wrong move or a completion.
    let a = Attempt::default();
    assert_eq!(a, Attempt::default());
}
