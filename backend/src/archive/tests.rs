use super::*;
use shakmaty::Color::{Black, White};
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary data directory (not created yet), removed at the end.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        Tmp(std::env::temp_dir().join(format!(
            "paperchess-archive-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        )))
    }
    fn dir(&self) -> &Path {
        &self.0
    }
    fn games(&self) -> PathBuf {
        self.0.join(GAMES_DIR)
    }
    fn put(&self, name: &str, bytes: &[u8]) {
        fs::create_dir_all(self.games()).unwrap();
        fs::write(self.games().join(name), bytes).unwrap();
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        // Read-only directories of the tests are made writable again first.
        use std::os::unix::fs::PermissionsExt;
        let _ = fs::set_permissions(self.games(), fs::Permissions::from_mode(0o755));
        let _ = fs::remove_dir_all(&self.0);
    }
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// True when the tests run as root: root ignores file permissions, so a test that makes a
/// failure with `chmod` cannot make it and says so instead (as the engine tests do).
fn is_root() -> bool {
    unsafe { libc::geteuid() == 0 }
}

fn id(n: u64) -> String {
    format!("{n:016x}")
}

fn entry(n: u64, moves: &[&str], result: GameResult, reason: Reason, at: u64) -> Entry {
    Entry {
        version: 1,
        id: id(n),
        source: Source::Stockfish,
        colour: Colour::White,
        strength: 1800,
        start_fen: START.to_string(),
        moves: moves.iter().map(|m| m.to_string()).collect(),
        result,
        reason,
        ended_at: at,
    }
}

const FOOLS: [&str; 4] = ["f2f3", "e7e5", "g2g4", "d8h4"];

fn mate(n: u64, at: u64) -> Entry {
    entry(n, &FOOLS, GameResult::Black, Reason::Checkmate, at)
}

fn left(n: u64, at: u64) -> Entry {
    entry(n, &["e2e4"], GameResult::Unfinished, Reason::Left, at)
}

fn names(dir: &Path) -> Vec<String> {
    let mut v: Vec<String> = fs::read_dir(dir.join(GAMES_DIR))
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    v.sort();
    v
}

// ---- 3.1 format and writing ----

#[test]
fn a_game_ends_by_checkmate_the_file_has_every_field() {
    let tmp = Tmp::new();
    let mut g = Game::new(White, 1800);
    for (i, m) in FOOLS.iter().enumerate() {
        if i % 2 == 0 {
            g.user_move_uci(m).unwrap();
        } else {
            g.engine_move_uci(g.pending_reply().unwrap(), m).unwrap();
        }
    }
    let e = Entry::from_game(&g, 1_767_000_000).unwrap();
    write(tmp.dir(), &e).unwrap();
    let bytes = fs::read(tmp.games().join(format!("{}.json", g.id()))).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["id"], g.id());
    assert_eq!(json["source"], "stockfish");
    assert_eq!(json["colour"], "white");
    assert_eq!(json["strength"], 1800);
    assert_eq!(json["startFen"], START);
    assert_eq!(json["moves"], serde_json::json!(FOOLS));
    assert_eq!(json["result"], "black");
    assert_eq!(json["reason"], "checkmate");
    assert_eq!(json["endedAt"], 1_767_000_000u64);
    assert_eq!(decode(&bytes).unwrap(), e);
}

#[test]
fn the_entry_of_each_end_of_a_game() {
    let mut g = Game::new(White, 1800);
    assert!(
        Entry::from_game(&g, 1).is_none(),
        "no move: nothing to keep"
    );
    g.user_move_uci("e2e4").unwrap();
    let e = Entry::from_game(&g, 1).unwrap();
    assert_eq!((e.result, e.reason), (GameResult::Unfinished, Reason::Left));
    g.engine_move_uci(g.pending_reply().unwrap(), "e7e5")
        .unwrap();
    g.resign().unwrap();
    let e = Entry::from_game(&g, 1).unwrap();
    assert_eq!((e.result, e.reason), (GameResult::Black, Reason::Resigned));
    let mut b = Game::new(Black, 20);
    b.engine_move_uci(b.pending_reply().unwrap(), "e2e4")
        .unwrap();
    b.resign().unwrap();
    let e = Entry::from_game(&b, 1).unwrap();
    assert_eq!((e.result, e.reason), (GameResult::White, Reason::Resigned));
    assert_eq!((e.colour, e.strength), (Colour::Black, 20));
    // Each of them reads back.
    assert!(decode(&encode(&e).unwrap()).is_ok());
}

#[test]
fn the_data_directory_has_no_games_folder() {
    let tmp = Tmp::new();
    assert!(!tmp.dir().exists());
    write(tmp.dir(), &mate(1, 1000)).unwrap();
    assert_eq!(names(tmp.dir()), vec![format!("{}.json", id(1))]);
    assert_eq!(list(tmp.dir()).games.len(), 1);
}

#[test]
fn no_games_folder_is_an_empty_list_and_not_an_error() {
    let tmp = Tmp::new();
    let l = list(tmp.dir());
    assert!(l.games.is_empty() && !l.unreadable);
}

#[test]
fn a_crash_while_writing_leaves_a_tmp_that_is_never_loaded_and_is_deleted() {
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 1000)).unwrap();
    let good = serde_json::to_vec(&mate(2, 2000)).unwrap();
    // A complete but unrenamed file and a half-written one.
    tmp.put(&format!("{}.json.tmp", id(2)), &good);
    tmp.put(&format!("{}.json.tmp", id(3)), &good[..good.len() / 2]);
    let listed = list(tmp.dir()).games;
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].id, id(1));
    assert!(load(tmp.dir(), &id(2)).is_none());
    remove_leftovers(tmp.dir());
    assert_eq!(names(tmp.dir()), vec![format!("{}.json", id(1))]);
    assert_eq!(list(tmp.dir()).games.len(), 1);
}

#[test]
fn remove_leftovers_touches_nothing_else() {
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 1000)).unwrap();
    tmp.put("notes.tmp", b"x");
    tmp.put(&format!("{}.json.damaged", id(5)), b"x");
    tmp.put("x.json.tmp", b"x");
    let before = names(tmp.dir());
    remove_leftovers(tmp.dir());
    assert_eq!(names(tmp.dir()), before);
    // No folder at all is fine.
    remove_leftovers(&tmp.dir().join("nowhere"));
}

#[test]
fn a_game_from_another_start_position() {
    let tmp = Tmp::new();
    let mut e = entry(
        7,
        &["e1g1", "a8a7"],
        GameResult::Unfinished,
        Reason::Left,
        5,
    );
    e.start_fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1".to_string();
    write(tmp.dir(), &e).unwrap();
    let back = load(tmp.dir(), &id(7)).unwrap();
    assert_eq!(back, e);
    let positions = back.positions().unwrap();
    assert_eq!(positions.len(), 3);
    assert_eq!(
        Fen::from_position(&positions[0], EnPassantMode::Legal).to_string(),
        e.start_fen
    );
}

#[test]
fn a_game_is_read_from_a_file_only() {
    // No save file exists: the file alone gives start, legal moves, colour, strength, result.
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(9, 77)).unwrap();
    assert!(!tmp.dir().join("save").exists());
    let e = load(tmp.dir(), &id(9)).unwrap();
    assert_eq!(e.start_fen, START);
    assert_eq!(e.colour, Colour::White);
    assert_eq!(e.strength, 1800);
    assert_eq!((e.result, e.reason), (GameResult::Black, Reason::Checkmate));
    let p = e.positions().unwrap();
    assert_eq!(p.len(), 5);
    assert!(p[4].is_checkmate());
}

#[test]
fn castling_and_en_passant_replay() {
    let moves = [
        "e2e4", "a7a6", "e4e5", "d7d5", "e5d6", "a6a5", "g1f3", "a5a4", "f1e2", "a4a3", "e1g1",
    ];
    let e = entry(1, &moves, GameResult::Unfinished, Reason::Left, 1);
    let p = decode(&encode(&e).unwrap()).unwrap().positions().unwrap();
    assert_eq!(p.len(), moves.len() + 1);
}

#[test]
fn a_write_that_fails_is_an_error_and_leaves_no_partial_file() {
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 1)).unwrap();
    // A directory where the file belongs: the rename fails.
    fs::create_dir(tmp.games().join(format!("{}.json", id(2)))).unwrap();
    assert!(write(tmp.dir(), &mate(2, 2)).is_err());
    assert_eq!(
        names(tmp.dir()),
        vec![format!("{}.json", id(1)), format!("{}.json", id(2))]
    );
    // A file where the folder belongs.
    let tmp2 = Tmp::new();
    fs::create_dir_all(tmp2.dir()).unwrap();
    fs::write(tmp2.games(), b"in the way").unwrap();
    assert!(write(tmp2.dir(), &mate(3, 3)).is_err());
    assert_eq!(fs::read(tmp2.games()).unwrap(), b"in the way");
}

#[test]
fn a_read_only_folder_is_an_error_and_leaves_nothing() {
    if is_root() {
        println!("SKIPPED: root ignores the read-only permission");
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 1)).unwrap();
    fs::set_permissions(tmp.games(), fs::Permissions::from_mode(0o555)).unwrap();
    assert!(write(tmp.dir(), &mate(2, 2)).is_err());
    assert_eq!(names(tmp.dir()), vec![format!("{}.json", id(1))]);
}

#[test]
fn writing_the_same_game_again_replaces_its_file() {
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 100)).unwrap();
    let again = entry(
        1,
        &["e2e4", "e7e5"],
        GameResult::White,
        Reason::Resigned,
        200,
    );
    write(tmp.dir(), &again).unwrap();
    assert_eq!(names(tmp.dir()).len(), 1);
    assert_eq!(load(tmp.dir(), &id(1)).unwrap(), again);
}

#[test]
fn an_entry_that_would_not_read_back_is_not_written() {
    let tmp = Tmp::new();
    let mut e = mate(1, 1);
    e.id = "../escape".to_string();
    assert!(write(tmp.dir(), &e).is_err());
    let mut e = mate(1, 1);
    e.result = GameResult::White;
    assert!(write(tmp.dir(), &e).is_err());
    assert!(!tmp.games().exists() || names(tmp.dir()).is_empty());
}

// ---- 3.2 strict loading ----

#[test]
fn truncated_garbage_and_oversized_files_are_skipped_not_deleted() {
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 10)).unwrap();
    write(tmp.dir(), &mate(2, 20)).unwrap();
    let good = serde_json::to_vec(&mate(9, 5)).unwrap();
    tmp.put(&format!("{}.json", id(3)), &good[..good.len() - 10]);
    tmp.put(
        &format!("{}.json", id(4)),
        &[0xff, 0x00, 0x13, 0x37, b'{', 0x80],
    );
    tmp.put(&format!("{}.json", id(5)), &vec![b' '; 1024 * 1024]);
    let listed = list(tmp.dir());
    let ids: Vec<&str> = listed.games.iter().map(|s| s.id.as_str()).collect();
    assert_eq!(ids, vec![id(2), id(1)]);
    // Every bad file is still there, set aside once.
    let all = names(tmp.dir());
    for n in [3, 4, 5] {
        assert!(all.contains(&format!("{}.json.damaged", id(n))), "{all:?}");
    }
    // Not read again; the second look gives the same list.
    assert_eq!(list(tmp.dir()).games.len(), 2);
}

#[test]
fn a_damaged_file_is_set_aside_once_and_an_existing_damaged_is_not_overwritten() {
    let tmp = Tmp::new();
    let name = format!("{}.json", id(3));
    tmp.put(&name, b"second");
    tmp.put(&format!("{name}.damaged"), b"first");
    assert!(list(tmp.dir()).games.is_empty());
    assert_eq!(fs::read(tmp.games().join(&name)).unwrap(), b"second");
    assert_eq!(
        fs::read(tmp.games().join(format!("{name}.damaged"))).unwrap(),
        b"first"
    );
}

#[test]
fn an_illegal_move_a_wrong_version_or_a_false_result_is_skipped() {
    let tmp = Tmp::new();
    let mut cases: Vec<(u64, Vec<u8>)> = Vec::new();
    let mut e = mate(1, 1);
    e.moves[1] = "e7e3".into();
    cases.push((1, serde_json::to_vec(&e).unwrap()));
    let mut e = mate(2, 1);
    e.version = 2;
    cases.push((2, serde_json::to_vec(&e).unwrap()));
    // `checkmate` for a position that is no mate.
    cases.push((
        3,
        serde_json::to_vec(&entry(
            3,
            &["e2e4"],
            GameResult::White,
            Reason::Checkmate,
            1,
        ))
        .unwrap(),
    ));
    // The wrong winner.
    cases.push((
        4,
        serde_json::to_vec(&entry(4, &FOOLS, GameResult::White, Reason::Checkmate, 1)).unwrap(),
    ));
    // `unfinished` with another reason; `left` with a result.
    cases.push((
        5,
        serde_json::to_vec(&entry(
            5,
            &["e2e4"],
            GameResult::Unfinished,
            Reason::Resigned,
            1,
        ))
        .unwrap(),
    ));
    cases.push((
        6,
        serde_json::to_vec(&entry(6, &["e2e4"], GameResult::White, Reason::Left, 1)).unwrap(),
    ));
    // A stalemate that is none, a repetition that is none, 50 moves that are not.
    for (n, r) in [
        (7, Reason::Stalemate),
        (8, Reason::Repetition),
        (10, Reason::FiftyMove),
        (11, Reason::Insufficient),
    ] {
        cases.push((
            n,
            serde_json::to_vec(&entry(n, &["e2e4"], GameResult::Draw, r, 1)).unwrap(),
        ));
    }
    // A draw is not a resignation.
    cases.push((
        12,
        serde_json::to_vec(&entry(12, &["e2e4"], GameResult::Draw, Reason::Resigned, 1)).unwrap(),
    ));
    // Another id inside than in the name.
    let mut e = mate(14, 1);
    e.id = id(15);
    cases.push((14, serde_json::to_vec(&e).unwrap()));
    // Strength: an old skill level, and nonsense; a start position that is not a position.
    let mut e = mate(16, 1);
    e.strength = 11;
    cases.push((16, serde_json::to_vec(&e).unwrap()));
    let mut e = mate(17, 1);
    e.start_fen = "8/8/8/8/8/8/8/8 w - - 0 1".into();
    cases.push((17, serde_json::to_vec(&e).unwrap()));
    // An unknown field and an unknown source.
    let mut v: serde_json::Value = serde_json::to_value(mate(18, 1)).unwrap();
    v["extra"] = 1.into();
    cases.push((18, serde_json::to_vec(&v).unwrap()));
    let mut v: serde_json::Value = serde_json::to_value(mate(19, 1)).unwrap();
    v["source"] = "lichess".into();
    cases.push((19, serde_json::to_vec(&v).unwrap()));
    for (n, bytes) in &cases {
        tmp.put(&format!("{}.json", id(*n)), bytes);
    }
    write(tmp.dir(), &mate(100, 1)).unwrap();
    let listed = list(tmp.dir());
    assert_eq!(listed.games.len(), 1, "{:?}", listed.games);
    for (n, _) in &cases {
        assert!(
            tmp.games()
                .join(format!("{}.json.damaged", id(*n)))
                .exists(),
            "case {n}"
        );
    }
}

#[test]
fn a_real_repetition_and_a_real_stalemate_are_accepted() {
    let rep = [
        "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8",
    ];
    let e = entry(1, &rep, GameResult::Draw, Reason::Repetition, 1);
    assert!(decode(&encode(&e).unwrap()).is_ok());
    // Stalemate: the black king on h8 with Qg6 and Kf7... use a short known position.
    let mut e = entry(2, &["g6g7"], GameResult::Draw, Reason::Stalemate, 1);
    e.start_fen = "7k/8/5K2/6Q1/8/8/8/8 w - - 0 1".to_string();
    e.moves = vec!["g5g6".into()];
    assert!(
        decode(&encode(&e).unwrap()).is_ok(),
        "{:?}",
        decode(&encode(&e).unwrap())
    );
}

#[test]
fn strange_names_are_never_read() {
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 1)).unwrap();
    let good = serde_json::to_vec(&mate(2, 2)).unwrap();
    // A directory with a good name, a link, `x.json`, upper case, short, long.
    fs::create_dir(tmp.games().join(format!("{}.json", id(3)))).unwrap();
    let outside = tmp.dir().join("outside.json");
    fs::write(&outside, serde_json::to_vec(&mate(4, 4)).unwrap()).unwrap();
    std::os::unix::fs::symlink(&outside, tmp.games().join(format!("{}.json", id(4)))).unwrap();
    tmp.put("x.json", &good);
    tmp.put(&format!("{}.json", id(2)).to_uppercase(), &good);
    tmp.put("123.json", &good);
    tmp.put(&format!("0{}.json", id(2)), &good);
    // A file in the data directory next to `games/`, as the save is.
    fs::write(tmp.dir().join("save"), &good).unwrap();
    let listed = list(tmp.dir());
    assert_eq!(listed.games.len(), 1);
    assert_eq!(listed.games[0].id, id(1));
    // Nothing was renamed or removed.
    assert!(tmp
        .games()
        .join(format!("{}.json", id(4)))
        .symlink_metadata()
        .is_ok());
    assert!(outside.exists());
    assert!(tmp.games().join("x.json").exists());
    // `load` refuses names and ids it does not trust.
    for bad in ["../save", "x", "", &id(3), &id(4), "0123456789ABCDEF"] {
        assert!(load(tmp.dir(), bad).is_none(), "{bad:?}");
    }
}

#[test]
fn at_most_200_entries_are_looked_at() {
    let tmp = Tmp::new();
    for n in 0..(MAX_ENTRIES as u64 + 100) {
        tmp.put(&format!("{}.json", id(n)), b"not a game");
    }
    let _ = list(tmp.dir());
    let renamed = names(tmp.dir())
        .iter()
        .filter(|n| n.ends_with(".damaged"))
        .count();
    assert_eq!(renamed, MAX_ENTRIES);
}

#[test]
fn an_unreadable_directory_is_an_empty_list_with_a_flag() {
    let tmp = Tmp::new();
    fs::create_dir_all(tmp.dir()).unwrap();
    fs::write(tmp.games(), b"a file, not a folder").unwrap();
    let l = list(tmp.dir());
    assert!(l.games.is_empty() && l.unreadable);
    remove_leftovers(tmp.dir());

    if is_root() {
        println!("SKIPPED: root ignores the unreadable permission");
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 1)).unwrap();
    fs::set_permissions(tmp.games(), fs::Permissions::from_mode(0o000)).unwrap();
    let l = list(tmp.dir());
    assert!(l.games.is_empty() && l.unreadable);
    assert!(load(tmp.dir(), &id(1)).is_none());
}

#[test]
fn an_unreadable_file_is_left_alone() {
    if is_root() {
        println!("SKIPPED: root ignores the unreadable permission");
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 1)).unwrap();
    let p = tmp.games().join(format!("{}.json", id(1)));
    fs::set_permissions(&p, fs::Permissions::from_mode(0o000)).unwrap();
    assert!(list(tmp.dir()).games.is_empty());
    assert!(p.exists(), "not renamed, not deleted");
    assert_eq!(names(tmp.dir()).len(), 1);
}

/// A tiny deterministic generator, for the mutations.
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
fn random_bytes_and_mutated_files_never_panic() {
    let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
    for _ in 0..500 {
        let len = (rng.next() % 600) as usize;
        let bytes: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        let _ = decode(&bytes);
    }
    let valid = encode(&mate(1, 123)).unwrap();
    assert!(decode(&valid).is_ok());
    let mut survived = 0;
    for _ in 0..3000 {
        let mut b = valid.clone();
        for _ in 0..1 + rng.next() % 3 {
            let i = (rng.next() as usize) % b.len();
            match rng.next() % 4 {
                0 => b[i] = rng.next() as u8,
                1 => b.truncate(i),
                2 => b.insert(i, rng.next() as u8),
                _ => {
                    b.remove(i);
                }
            }
            if b.is_empty() {
                break;
            }
        }
        if let Ok(e) = decode(&b) {
            // Whatever is accepted is fully valid.
            assert!(e.positions().is_ok());
            survived += 1;
        }
    }
    assert!(survived < 3000);
    // Odd JSON shapes.
    for s in [
        "null",
        "[]",
        "{}",
        "{\"version\":1}",
        "{\"version\":\"1\"}",
        "{\"version\":1.5}",
        "{\"version\":1,\"moves\":null}",
        "\"\"",
        "1e999",
    ] {
        assert!(decode(s.as_bytes()).is_err(), "{s}");
    }
}

// ---- 3.3 pruning ----

#[test]
fn the_51st_game_removes_the_oldest() {
    let tmp = Tmp::new();
    for n in 1..=MAX_GAMES as u64 {
        store(tmp.dir(), &left(n, 1000 + n)).unwrap();
    }
    assert_eq!(list(tmp.dir()).games.len(), 50);
    store(tmp.dir(), &mate(100, 5000)).unwrap();
    let l = list(tmp.dir()).games;
    assert_eq!(l.len(), 50);
    assert_eq!(l[0].id, id(100));
    assert!(!tmp.games().join(format!("{}.json", id(1))).exists());
    assert!(tmp.games().join(format!("{}.json", id(2))).exists());
}

#[test]
fn a_clock_that_went_backwards_keeps_the_new_game() {
    let tmp = Tmp::new();
    for n in 1..=MAX_GAMES as u64 {
        store(tmp.dir(), &left(n, 10_000 + n)).unwrap();
    }
    // The new game is older than all: it stays, the game with the oldest end time goes.
    store(tmp.dir(), &mate(100, 5)).unwrap();
    let l = list(tmp.dir()).games;
    assert_eq!(l.len(), 50);
    assert!(l.iter().any(|s| s.id == id(100)));
    assert!(!l.iter().any(|s| s.id == id(1)));
    assert!(l.iter().any(|s| s.id == id(2)));
}

#[test]
fn the_same_end_time_goes_by_id_and_a_rewrite_does_not_grow_the_list() {
    let tmp = Tmp::new();
    for n in 1..=MAX_GAMES as u64 {
        store(tmp.dir(), &left(n, 1000)).unwrap();
    }
    // The list is ordered by time then id, newest first.
    let l = list(tmp.dir()).games;
    assert_eq!(l[0].id, id(50));
    assert_eq!(l[49].id, id(1));
    // The same game again: still 50.
    store(tmp.dir(), &mate(7, 2000)).unwrap();
    assert_eq!(list(tmp.dir()).games.len(), 50);
    store(tmp.dir(), &mate(51, 1000)).unwrap();
    let l = list(tmp.dir()).games;
    assert_eq!(l.len(), 50);
    assert!(!l.iter().any(|s| s.id == id(1)));
}

#[test]
fn damaged_files_are_not_counted_against_the_limit() {
    let tmp = Tmp::new();
    for n in 1..=MAX_GAMES as u64 {
        store(tmp.dir(), &left(n, 1000 + n)).unwrap();
    }
    tmp.put(&format!("{}.json", id(900)), b"garbage");
    store(tmp.dir(), &mate(100, 9000)).unwrap();
    assert_eq!(list(tmp.dir()).games.len(), 50);
    assert!(tmp
        .games()
        .join(format!("{}.json.damaged", id(900)))
        .exists());
}

#[test]
fn removal_fails_and_the_new_game_is_still_kept() {
    if is_root() {
        println!("SKIPPED: root ignores the read-only permission");
        return;
    }
    use std::os::unix::fs::PermissionsExt;
    let tmp = Tmp::new();
    for n in 1..=MAX_GAMES as u64 {
        write(tmp.dir(), &left(n, 1000 + n)).unwrap();
    }
    // Writing works, removing does not: the folder may be listed and entered, not changed...
    // so write first, then make the removal impossible by a read-only folder.
    write(tmp.dir(), &mate(100, 9000)).unwrap();
    fs::set_permissions(tmp.games(), fs::Permissions::from_mode(0o555)).unwrap();
    prune(tmp.dir(), &id(100));
    assert!(tmp.games().join(format!("{}.json", id(1))).exists());
    // The next write tries again and succeeds.
    fs::set_permissions(tmp.games(), fs::Permissions::from_mode(0o755)).unwrap();
    store(tmp.dir(), &mate(101, 9001)).unwrap();
    let l = list(tmp.dir()).games;
    assert_eq!(l.len(), 50);
    assert!(l.iter().any(|s| s.id == id(100)) && l.iter().any(|s| s.id == id(101)));
}

#[test]
fn every_game_is_yielded_newest_first_from_the_files_alone() {
    let tmp = Tmp::new();
    write(tmp.dir(), &mate(1, 100)).unwrap();
    write(tmp.dir(), &mate(2, 300)).unwrap();
    write(tmp.dir(), &mate(3, 200)).unwrap();
    // A damaged file is not yielded and not deleted.
    let bad = tmp.dir().join(GAMES_DIR).join(format!("{}.json", id(4)));
    fs::write(&bad, b"{ nope").unwrap();
    assert!(!tmp.dir().join("save").exists());
    let all: Vec<Entry> = games(tmp.dir()).collect();
    assert_eq!(
        all.iter().map(|e| e.id.clone()).collect::<Vec<_>>(),
        [id(2), id(3), id(1)]
    );
    for e in &all {
        assert_eq!(e.positions().unwrap().len(), e.moves.len() + 1);
        assert_eq!(e.source, Source::Stockfish);
    }
    assert!(!bad.exists() && bad.with_extension("json.damaged").exists());
    // No games folder: nothing, no error.
    assert_eq!(games(&tmp.dir().join("elsewhere")).count(), 0);
}

// ---- Maia entries (maia-opponent) ----

#[test]
fn a_maia_game_is_archived_with_source_maia_and_its_level() {
    let mut g = Game::new(shakmaty::Color::White, 1500);
    g.set_opponent(crate::engine::Opponent::Maia);
    g.user_move_uci("e2e4").unwrap();
    let t = Tmp::new();
    let e = Entry::from_game(&g, 1_800_000_000).unwrap();
    assert_eq!(e.source, Source::Maia);
    assert_eq!(e.strength, 1500);
    store(t.dir(), &e).unwrap();
    let json: serde_json::Value =
        serde_json::from_slice(&fs::read(t.dir().join("games").join(format!("{}.json", e.id))).unwrap())
            .unwrap();
    assert_eq!(json["source"], "maia");
    let back = load(t.dir(), &e.id).unwrap();
    assert_eq!(back, e);
    let s = e.summary();
    assert_eq!(s.source, Source::Maia);
    assert_eq!(crate::texts::row_detail(&s, 1_800_000_000).starts_with("Maia · 1500 · "), true);
}

#[test]
fn a_maia_entry_with_an_unshipped_level_reads_as_the_nearest_shipped_one() {
    let mut e = entry(9, &FOOLS, GameResult::Black, Reason::Checkmate, 1_800_000_000);
    e.source = Source::Maia;
    e.strength = 1200;
    let bytes = encode(&e).unwrap();
    // The stored number is not rewritten in the file...
    let t = Tmp::new();
    write(t.dir(), &e).unwrap();
    let raw: serde_json::Value = serde_json::from_slice(
        &fs::read(t.dir().join("games").join(format!("{}.json", e.id))).unwrap(),
    )
    .unwrap();
    assert_eq!(raw["strength"], 1200);
    // ...but reading maps it to 1300.
    let back = load(t.dir(), &e.id).unwrap();
    assert_eq!(back.strength, 1300);
    assert_eq!(back.source, Source::Maia);
    let _ = bytes;
}
