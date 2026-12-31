use super::*;
use crate::archive::{Colour, GameResult, Reason, Source};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary data directory (not created yet), removed at the end.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        Tmp(std::env::temp_dir().join(format!(
            "paperchess-analysis-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        )))
    }
    fn dir(&self) -> &Path {
        &self.0
    }
    fn folder(&self) -> PathBuf {
        self.0.join(ANALYSIS_DIR)
    }
    fn file(&self, entry: &Entry) -> PathBuf {
        self.folder().join(format!("{}.json", entry.id))
    }
    fn put(&self, name: &str, bytes: &[u8]) {
        fs::create_dir_all(self.folder()).unwrap();
        fs::write(self.folder().join(name), bytes).unwrap();
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const ID: &str = "9f2c41d07ab3e655";

fn entry_of(moves: &[&str]) -> Entry {
    Entry {
        version: 1,
        id: ID.to_string(),
        source: Source::Stockfish,
        colour: Colour::White,
        strength: 1320,
        start_fen: START.to_string(),
        moves: moves.iter().map(|m| m.to_string()).collect(),
        result: GameResult::Unfinished,
        reason: Reason::Left,
        ended_at: 1,
    }
}

/// 1. e4 e5 2. Nf3 Nc6: five positions.
fn open_game() -> Entry {
    entry_of(&["e2e4", "e7e5", "g1f3", "b8c6"])
}

/// Fool's mate: the last of five positions is checkmate.
fn fools_mate() -> Entry {
    let mut e = entry_of(&["f2f3", "e7e5", "g2g4", "d8h4"]);
    e.result = GameResult::Black;
    e.reason = Reason::Checkmate;
    e
}

fn scored(cp: i32, best: &str, pv: &[&str]) -> Position {
    let pv: Vec<String> = pv.iter().map(|m| m.to_string()).collect();
    Position::scored(Score::Cp(cp), best, &pv)
}

fn complete_open_game() -> AnalysisFile {
    let mut f = AnalysisFile::new(&open_game(), "Stockfish 17.1");
    f.positions = vec![
        scored(28, "e2e4", &["e2e4", "e7e5", "g1f3"]),
        scored(-31, "e7e5", &["e7e5", "g1f3"]),
        Position::scored(Score::Mate(3), "g1f3", &[]),
        scored(-20, "b8c6", &["b8c6"]),
        scored(35, "f1b5", &["f1b5", "g8f6"]),
    ];
    f
}

fn json(f: &AnalysisFile) -> serde_json::Value {
    serde_json::to_value(f).unwrap()
}

fn bytes(v: &serde_json::Value) -> Vec<u8> {
    serde_json::to_vec(v).unwrap()
}

fn damaged(tmp: &Tmp, entry: &Entry, content: &[u8]) {
    let _ = fs::remove_dir_all(tmp.folder());
    tmp.put(&format!("{}.json", entry.id), content);
    assert_eq!(load(tmp.dir(), entry), Loaded::Absent);
    assert!(
        !tmp.file(entry).exists(),
        "a damaged file is set aside: {}",
        String::from_utf8_lossy(&content[..content.len().min(80)])
    );
    let aside = tmp.folder().join(format!("{}.json.damaged", entry.id));
    assert_eq!(fs::read(aside).unwrap(), content, "and kept as it was");
}

#[test]
fn the_digest_is_fnv_1a_of_the_start_and_the_moves() {
    let mut e = entry_of(&[]);
    e.start_fen = "a".to_string();
    assert_eq!(digest(&e), "af63dc4c8601ec8c");
    e.start_fen = String::new();
    assert_eq!(digest(&e), "cbf29ce484222325");
    // Moves are joined by single spaces after the start position.
    e.start_fen = "a".to_string();
    e.moves = vec!["b".to_string(), "c".to_string()];
    let mut plain = entry_of(&[]);
    plain.start_fen = "a b c".to_string();
    assert_eq!(digest(&e), digest(&plain));
    assert_ne!(digest(&open_game()), digest(&fools_mate()));
    assert_eq!(digest(&open_game()).len(), 16);
}

#[test]
fn a_written_result_is_read_back() {
    let tmp = Tmp::new();
    let e = open_game();
    let f = complete_open_game();
    assert!(f.is_complete());
    assert_eq!(load(tmp.dir(), &e), Loaded::Absent);
    write(tmp.dir(), &f).unwrap();
    assert_eq!(load(tmp.dir(), &e), Loaded::Good(f));
    // The folder of the analysis, not the archive's.
    assert!(!tmp.dir().join("games").exists());
}

#[test]
fn the_folder_is_created_at_the_first_write_only() {
    let tmp = Tmp::new();
    let e = open_game();
    assert_eq!(load(tmp.dir(), &e), Loaded::Absent);
    remove_leftovers(tmp.dir());
    assert!(!tmp.dir().exists());
    write(tmp.dir(), &AnalysisFile::new(&e, "x")).unwrap();
    assert!(tmp.folder().is_dir());
}

#[test]
fn a_partial_result_is_good_but_not_complete() {
    let tmp = Tmp::new();
    let mut f = complete_open_game();
    f.positions.truncate(3);
    write(tmp.dir(), &f).unwrap();
    match load(tmp.dir(), &open_game()) {
        Loaded::Good(g) => {
            assert_eq!(g.positions.len(), 3);
            assert!(!g.is_complete());
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_game_that_ends_in_mate_stores_the_last_position_as_over() {
    let tmp = Tmp::new();
    let e = fools_mate();
    let mut f = AnalysisFile::new(&e, "Stockfish 17.1");
    f.positions = vec![
        scored(10, "g2g4", &[]),
        scored(0, "e7e5", &[]),
        scored(0, "g2g4", &[]),
        Position::scored(Score::Mate(1), "d8h4", &["d8h4".to_string()]),
        Position::over(Over::Mate),
    ];
    assert!(f.is_complete());
    write(tmp.dir(), &f).unwrap();
    let Loaded::Good(g) = load(tmp.dir(), &e) else {
        panic!("not good");
    };
    assert_eq!(g.positions[4].score(), Some(Score::Mate(0)));
    assert_eq!(g.positions[4].best, None);
    let text = fs::read_to_string(tmp.file(&e)).unwrap();
    assert!(text.contains(r#"{"over":"mate"}"#), "{text}");
}

#[test]
fn over_must_fit_the_rules() {
    let tmp = Tmp::new();
    let e = fools_mate();
    let mut f = AnalysisFile::new(&e, "x");
    f.positions = vec![Position::over(Over::Stalemate)];
    damaged(&tmp, &e, &bytes(&json(&f)));
    // A position that is not over cannot be marked over, and the other way round.
    f.positions = vec![scored(0, "f2f3", &[]); 4];
    f.positions.push(scored(0, "a2a3", &[]));
    damaged(&tmp, &e, &bytes(&json(&f)));
}

#[test]
fn the_score_of_each_kind_of_position() {
    assert_eq!(scored(5, "e2e4", &[]).score(), Some(Score::Cp(5)));
    assert_eq!(
        Position::scored(Score::Mate(-2), "e2e4", &[]).score(),
        Some(Score::Mate(-2))
    );
    assert_eq!(Position::over(Over::Mate).score(), Some(Score::Mate(0)));
    assert_eq!(Position::over(Over::Stalemate).score(), Some(Score::Cp(0)));
    assert_eq!(Position::over(Over::Draw).score(), Some(Score::Cp(0)));
    let mut both = scored(5, "e2e4", &[]);
    both.mate = Some(1);
    assert_eq!(both.score(), None);
}

#[test]
fn a_write_that_fails_leaves_the_old_file() {
    let tmp = Tmp::new();
    let e = open_game();
    let old = complete_open_game();
    write(tmp.dir(), &old).unwrap();
    let before = fs::read(tmp.file(&e)).unwrap();
    // A directory in the place of the temporary file makes the write fail without any
    // permission trick (CI runs as root).
    fs::create_dir(tmp.folder().join(format!("{ID}.json.tmp"))).unwrap();
    let mut newer = old.clone();
    newer.positions.truncate(2);
    assert!(write(tmp.dir(), &newer).is_err());
    assert_eq!(fs::read(tmp.file(&e)).unwrap(), before);
    assert_eq!(load(tmp.dir(), &e), Loaded::Good(old));
}

#[test]
fn a_rename_that_fails_leaves_no_temporary_file() {
    let tmp = Tmp::new();
    let e = open_game();
    // A directory in the place of the result: the rename fails.
    fs::create_dir_all(tmp.file(&e)).unwrap();
    assert!(write(tmp.dir(), &complete_open_game()).is_err());
    assert!(!tmp.folder().join(format!("{ID}.json.tmp")).exists());
    assert!(tmp.file(&e).is_dir());
}

#[test]
fn a_leftover_temporary_file_is_deleted_at_start() {
    let tmp = Tmp::new();
    tmp.put(&format!("{ID}.json.tmp"), b"{\"half");
    tmp.put("0123456789abcdef.json.tmp", b"x");
    tmp.put(&format!("{ID}.json"), b"keep");
    tmp.put("notes.json.tmp", b"keep");
    fs::create_dir(tmp.folder().join("aaaaaaaaaaaaaaaa.json.tmp")).unwrap();
    remove_leftovers(tmp.dir());
    let names: Vec<String> = {
        let mut v: Vec<String> = fs::read_dir(tmp.folder())
            .unwrap()
            .map(|d| d.unwrap().file_name().into_string().unwrap())
            .collect();
        v.sort();
        v
    };
    assert_eq!(
        names,
        [
            &format!("{ID}.json"),
            "aaaaaaaaaaaaaaaa.json.tmp",
            "notes.json.tmp"
        ]
    );
}

#[test]
fn a_leftover_does_not_stop_the_next_write() {
    let tmp = Tmp::new();
    tmp.put(&format!("{ID}.json.tmp"), b"{\"half");
    write(tmp.dir(), &complete_open_game()).unwrap();
    assert!(matches!(load(tmp.dir(), &open_game()), Loaded::Good(_)));
    assert!(!tmp.folder().join(format!("{ID}.json.tmp")).exists());
}

#[test]
fn a_game_that_changed_marks_nothing_and_its_file_is_replaced() {
    let tmp = Tmp::new();
    write(tmp.dir(), &complete_open_game()).unwrap();
    let mut changed = open_game();
    changed.moves[3] = "g8f6".to_string();
    assert_eq!(load(tmp.dir(), &changed), Loaded::Stale);
    // Stale is not damage: nothing is set aside.
    assert!(tmp.file(&changed).exists());
    assert!(!tmp.folder().join(format!("{ID}.json.damaged")).exists());
    let mut f = AnalysisFile::new(&changed, "Stockfish 17.1");
    f.positions = vec![scored(10, "e2e4", &[])];
    write(tmp.dir(), &f).unwrap();
    assert_eq!(load(tmp.dir(), &changed), Loaded::Good(f));
    assert_eq!(load(tmp.dir(), &open_game()), Loaded::Stale);
}

#[test]
fn a_game_with_more_moves_than_the_file_says_is_stale() {
    let tmp = Tmp::new();
    write(tmp.dir(), &complete_open_game()).unwrap();
    let mut longer = open_game();
    longer.moves.push("f1b5".to_string());
    assert_eq!(load(tmp.dir(), &longer), Loaded::Stale);
}

#[test]
fn other_settings_mark_nothing() {
    let tmp = Tmp::new();
    let e = open_game();
    for (key, value) in [("depth", 13), ("movetimeMs", 1000)] {
        let mut v = json(&complete_open_game());
        v[key] = value.into();
        tmp.put(&format!("{ID}.json"), &bytes(&v));
        assert_eq!(load(tmp.dir(), &e), Loaded::Stale, "{key}");
    }
}

#[test]
fn a_damaged_or_hostile_file_is_set_aside_without_a_panic() {
    let tmp = Tmp::new();
    let e = open_game();
    let good = bytes(&json(&complete_open_game()));
    // Truncated.
    damaged(&tmp, &e, &good[..good.len() / 2]);
    damaged(&tmp, &e, b"");
    damaged(&tmp, &e, b"\xff\xfe\x00");
    damaged(&tmp, &e, b"[]");
    // 5 MB.
    damaged(&tmp, &e, &vec![b' '; 5 * 1024 * 1024]);
    // Unknown fields.
    let mut v = json(&complete_open_game());
    v["second"] = 1.into();
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["positions"][0]["extra"] = 1.into();
    damaged(&tmp, &e, &bytes(&v));
    // Version 2 and a version of another type.
    for version in [
        serde_json::json!(2),
        serde_json::json!("1"),
        serde_json::json!(null),
    ] {
        let mut v = json(&complete_open_game());
        v["version"] = version;
        damaged(&tmp, &e, &bytes(&v));
    }
    // An illegal best move, and an illegal move deep in the line.
    let mut v = json(&complete_open_game());
    v["positions"][0]["best"] = "e2e5".into();
    v["positions"][0]["pv"] = serde_json::json!(["e2e5"]);
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["positions"][0]["pv"] = serde_json::json!(["e2e4", "e7e5", "e2e4"]);
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["positions"][0]["pv"] = serde_json::json!(["d2d4"]);
    damaged(&tmp, &e, &bytes(&v));
    // A move that is not a move at all.
    let mut v = json(&complete_open_game());
    v["positions"][1]["best"] = "zz".into();
    v["positions"][1]["pv"] = serde_json::json!([]);
    damaged(&tmp, &e, &bytes(&v));
    // More positions than the game has.
    let mut v = json(&complete_open_game());
    let extra = v["positions"][0].clone();
    v["positions"].as_array_mut().unwrap().push(extra);
    damaged(&tmp, &e, &bytes(&v));
    // A line of nine moves.
    let mut v = json(&complete_open_game());
    v["positions"][0]["pv"] =
        serde_json::json!(["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5a4", "g8f6", "e1g1"]);
    damaged(&tmp, &e, &bytes(&v));
    // Numbers out of range, two evaluations, none, a bad id, other texts.
    for (key, value) in [
        ("cp", serde_json::json!(32001)),
        ("cp", serde_json::json!(99999999999i64)),
        ("cp", serde_json::json!(1.5)),
        ("mate", serde_json::json!(0)),
        ("mate", serde_json::json!(1000)),
    ] {
        let mut v = json(&complete_open_game());
        let p = &mut v["positions"][1];
        p.as_object_mut().unwrap().remove("cp");
        p[key] = value;
        damaged(&tmp, &e, &bytes(&v));
    }
    let mut v = json(&complete_open_game());
    v["positions"][1]["mate"] = 2.into();
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["positions"][1].as_object_mut().unwrap().remove("cp");
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["id"] = "0000000000000000".into();
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["engine"] = "x".repeat(65).into();
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["engine"] = "Stöckfish".into();
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["movesFnv"] = "XYZ".into();
    damaged(&tmp, &e, &bytes(&v));
    let mut v = json(&complete_open_game());
    v["depth"] = 0.into();
    damaged(&tmp, &e, &bytes(&v));
}

#[test]
fn a_file_that_is_a_link_or_a_directory_is_not_read() {
    let tmp = Tmp::new();
    let e = open_game();
    fs::create_dir_all(tmp.folder()).unwrap();
    let other = tmp.dir().join("elsewhere.json");
    fs::write(&other, bytes(&json(&complete_open_game()))).unwrap();
    std::os::unix::fs::symlink(&other, tmp.file(&e)).unwrap();
    assert_eq!(load(tmp.dir(), &e), Loaded::Absent);
    fs::remove_file(tmp.file(&e)).unwrap();
    fs::create_dir(tmp.file(&e)).unwrap();
    assert_eq!(load(tmp.dir(), &e), Loaded::Absent);
    assert!(tmp.file(&e).is_dir());
}

#[test]
fn a_damaged_file_is_never_overwritten_and_never_deleted() {
    let tmp = Tmp::new();
    let e = open_game();
    tmp.put(&format!("{ID}.json.damaged"), b"first");
    tmp.put(&format!("{ID}.json"), b"second");
    assert_eq!(load(tmp.dir(), &e), Loaded::Absent);
    let aside = tmp.folder().join(format!("{ID}.json.damaged"));
    assert_eq!(fs::read(&aside).unwrap(), b"first");
    assert_eq!(fs::read(tmp.file(&e)).unwrap(), b"second");
}

#[test]
fn a_bad_game_id_is_not_read_or_written() {
    let tmp = Tmp::new();
    let mut e = open_game();
    e.id = "../../etc/passwd".to_string();
    assert_eq!(load(tmp.dir(), &e), Loaded::Absent);
    let mut f = complete_open_game();
    f.id = "../../etc/passwd".to_string();
    assert!(write(tmp.dir(), &f).is_err());
    assert!(!tmp.dir().exists());
}

#[test]
fn a_result_too_large_to_read_back_is_not_written() {
    let tmp = Tmp::new();
    let mut f = complete_open_game();
    f.positions = vec![
        scored(
            1,
            "e2e4",
            &["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6", "b5a4", "g8f6"]
        );
        4000
    ];
    assert!(encode(&f).is_err());
    assert!(write(tmp.dir(), &f).is_err());
    assert!(!tmp.file(&open_game()).exists());
}

#[test]
fn the_engine_name_is_cut_and_cleaned() {
    let e = open_game();
    assert_eq!(AnalysisFile::new(&e, &"x".repeat(100)).engine.len(), 64);
    assert_eq!(AnalysisFile::new(&e, "Stöck\nfish").engine, "Stckfish");
    assert_eq!(AnalysisFile::new(&e, "Stockfish 17.1").depth, DEPTH);
    assert_eq!(
        AnalysisFile::new(&e, "Stockfish 17.1").movetime_ms,
        MOVETIME_MS
    );
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn mutated_files_never_panic_and_what_is_accepted_is_valid() {
    let e = open_game();
    let good = bytes(&json(&complete_open_game()));
    let mut rng = Rng(0x2545_f491_4f6c_dd1d);
    let mut accepted = 0;
    for _ in 0..20_000 {
        let mut b = good.clone();
        for _ in 0..=(rng.next() % 3) {
            if b.is_empty() {
                break;
            }
            let at = (rng.next() as usize) % b.len();
            match rng.next() % 5 {
                0 => b[at] = rng.next() as u8,
                1 => {
                    b.remove(at);
                }
                2 => b.insert(at, rng.next() as u8),
                3 => b.truncate(at),
                _ => b[at] = b"0123456789"[(rng.next() % 10) as usize],
            }
        }
        if let Ok(Decoded::Good(f)) = decode(&b, &e) {
            accepted += 1;
            assert!(f.positions.len() <= 5);
            // Whatever is accepted is legal: it can be written and read again.
            let again = encode(&f).unwrap();
            assert_eq!(decode(&again, &e), Ok(Decoded::Good(f)));
        }
    }
    // The mutations that change nothing that matters (a digit of `engine`, say) get through.
    assert!(accepted < 20_000);
}

#[test]
fn nothing_is_read_from_an_entry_with_a_broken_start() {
    let mut e = open_game();
    e.start_fen = "not a fen".to_string();
    let good = bytes(&json(&complete_open_game()));
    // The digest differs, so the file is stale for this game; it is never replayed.
    assert_eq!(decode(&good, &e), Ok(Decoded::Stale));
    let mut f = AnalysisFile::new(&e, "x");
    f.positions = vec![scored(1, "e2e4", &[])];
    assert_eq!(decode(&bytes(&json(&f)), &e), Err(Damage::BadMove));
}

const OTHER: &str = "0123456789abcdef";

fn names(tmp: &Tmp) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(tmp.folder())
        .unwrap()
        .map(|d| d.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

#[test]
fn the_result_of_a_game_that_left_the_archive_is_removed() {
    let tmp = Tmp::new();
    tmp.put(&format!("{ID}.json"), b"{}");
    tmp.put(&format!("{OTHER}.json"), b"{}");
    let removed = remove_orphans(tmp.dir(), |id| id == ID);
    assert_eq!(removed, 1);
    assert_eq!(names(&tmp), [format!("{ID}.json")]);
    // Nothing archived: everything goes; a second run has nothing left to do.
    assert_eq!(remove_orphans(tmp.dir(), |_| false), 1);
    assert_eq!(remove_orphans(tmp.dir(), |_| false), 0);
    assert!(names(&tmp).is_empty());
}

#[test]
fn a_folder_that_is_not_there_has_no_orphans() {
    let tmp = Tmp::new();
    assert_eq!(remove_orphans(tmp.dir(), |_| false), 0);
    assert!(!tmp.dir().exists());
}

#[test]
fn only_plain_files_named_like_a_result_are_orphans() {
    let tmp = Tmp::new();
    tmp.put("notes.json", b"x");
    tmp.put("0123456789ABCDEF.json", b"x");
    tmp.put("0123456789abcde.json", b"x");
    tmp.put(&format!("{OTHER}.json.damaged"), b"damaged");
    tmp.put(&format!("{OTHER}.txt"), b"x");
    fs::create_dir(tmp.folder().join("aaaaaaaaaaaaaaaa.json")).unwrap();
    let outside = tmp.dir().join("outside.json");
    fs::write(&outside, b"keep").unwrap();
    std::os::unix::fs::symlink(&outside, tmp.folder().join("bbbbbbbbbbbbbbbb.json")).unwrap();
    let before = names(&tmp);
    assert_eq!(remove_orphans(tmp.dir(), |_| false), 0);
    assert_eq!(names(&tmp), before);
    assert_eq!(fs::read(&outside).unwrap(), b"keep");
}

#[test]
fn cleaning_removes_leftovers_and_orphans_and_keeps_the_rest() {
    let tmp = Tmp::new();
    tmp.put(&format!("{ID}.json"), b"{}");
    tmp.put(&format!("{ID}.json.tmp"), b"half");
    tmp.put(&format!("{OTHER}.json"), b"{}");
    assert_eq!(clean(tmp.dir(), |id| id == ID), 1);
    assert_eq!(names(&tmp), [format!("{ID}.json")]);
}

/// A data directory with a save and two archived games; returns the bytes and times of them.
fn game_files(tmp: &Tmp) -> Vec<(PathBuf, Vec<u8>, std::time::SystemTime)> {
    fs::create_dir_all(tmp.dir().join("games")).unwrap();
    for (path, bytes) in [
        ("save", &b"save"[..]),
        ("save.prev", b"prev"),
        ("save.damaged", b"damaged"),
        ("games/9f2c41d07ab3e655.json", b"game"),
        ("games/0123456789abcdef.json", b"game2"),
    ] {
        fs::write(tmp.dir().join(path), bytes).unwrap();
    }
    let mut out = Vec::new();
    for path in [
        "save",
        "save.prev",
        "save.damaged",
        "games/9f2c41d07ab3e655.json",
        "games/0123456789abcdef.json",
    ] {
        let p = tmp.dir().join(path);
        let meta = fs::metadata(&p).unwrap();
        out.push((p.clone(), fs::read(&p).unwrap(), meta.modified().unwrap()));
    }
    out
}

fn unchanged(files: &[(PathBuf, Vec<u8>, std::time::SystemTime)]) {
    for (path, bytes, time) in files {
        assert_eq!(&fs::read(path).unwrap(), bytes, "{path:?}");
        assert_eq!(
            &fs::metadata(path).unwrap().modified().unwrap(),
            time,
            "{path:?}"
        );
    }
}

#[test]
fn the_analysis_never_changes_the_save_or_the_games() {
    let tmp = Tmp::new();
    let files = game_files(&tmp);
    let f = complete_open_game();
    assert!(write_reported(tmp.dir(), &f));
    assert!(matches!(load(tmp.dir(), &open_game()), Loaded::Good(_)));
    // A damaged result and an orphan sweep are no business of the games either.
    tmp.put(&format!("{OTHER}.json"), b"{}");
    let mut hostile = open_game();
    hostile.id = OTHER.to_string();
    assert_eq!(load(tmp.dir(), &hostile), Loaded::Absent);
    clean(tmp.dir(), |_| false);
    unchanged(&files);
    // The folders: nothing new inside `games/`.
    let mut listed: Vec<String> = fs::read_dir(tmp.dir().join("games"))
        .unwrap()
        .map(|d| d.unwrap().file_name().into_string().unwrap())
        .collect();
    listed.sort();
    assert_eq!(listed, ["0123456789abcdef.json", "9f2c41d07ab3e655.json"]);
}

#[test]
fn a_failing_write_is_reported_and_changes_nothing_else() {
    let tmp = Tmp::new();
    let files = game_files(&tmp);
    let f = complete_open_game();
    // `analysis` is a plain file: the folder cannot be made (no permission tricks: CI is root).
    fs::write(tmp.dir().join(ANALYSIS_DIR), b"in the way").unwrap();
    assert!(!write_reported(tmp.dir(), &f));
    assert_eq!(
        fs::read(tmp.dir().join(ANALYSIS_DIR)).unwrap(),
        b"in the way"
    );
    unchanged(&files);
    // The result is still in memory and fine: it is only borrowed by the write.
    assert!(f.is_complete());
    // Once the obstacle is gone the next write works.
    fs::remove_file(tmp.dir().join(ANALYSIS_DIR)).unwrap();
    assert!(write_reported(tmp.dir(), &f));
    assert_eq!(load(tmp.dir(), &open_game()), Loaded::Good(f));
    unchanged(&files);
}

#[test]
fn a_failing_write_into_an_existing_folder_keeps_the_old_result() {
    let tmp = Tmp::new();
    let old = complete_open_game();
    assert!(write_reported(tmp.dir(), &old));
    fs::create_dir(tmp.folder().join(format!("{ID}.json.tmp"))).unwrap();
    let mut newer = old.clone();
    newer.positions.truncate(1);
    assert!(!write_reported(tmp.dir(), &newer));
    assert_eq!(load(tmp.dir(), &open_game()), Loaded::Good(old));
}
