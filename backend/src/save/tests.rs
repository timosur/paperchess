use super::*;
use crate::game::{EngineState, MAX_PLIES};
use shakmaty::Color::{Black, White};
use std::fs::OpenOptions;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};

static COUNTER: AtomicU32 = AtomicU32::new(0);

/// A fresh temporary data directory (not created yet), removed at the end.
struct Tmp(PathBuf);

impl Tmp {
    fn new() -> Tmp {
        Tmp(std::env::temp_dir().join(format!(
            "paperchess-save-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        )))
    }

    fn dir(&self) -> &Path {
        &self.0
    }

    fn file(&self, name: &str) -> PathBuf {
        self.0.join(name)
    }

    fn write(&self, name: &str, bytes: &[u8]) {
        fs::create_dir_all(&self.0).unwrap();
        fs::write(self.file(name), bytes).unwrap();
    }

    fn read(&self, name: &str) -> Vec<u8> {
        fs::read(self.file(name)).unwrap()
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Play moves from either side, the engine's through its pending reply.
fn play(g: &mut Game, moves: &str) {
    for m in moves.split_whitespace() {
        if g.turn() == g.user() {
            g.user_move_uci(m).unwrap();
        } else {
            let t = g.pending_reply().unwrap();
            g.engine_move_uci(t, m).unwrap();
        }
    }
}

fn enc(g: &Game) -> Vec<u8> {
    encode(g).unwrap()
}

fn italian() -> Game {
    let mut g = Game::new(White, 1800);
    play(&mut g, "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6");
    g
}

fn restored(l: Loaded) -> (Game, Option<&'static str>) {
    match l {
        Loaded::Restored { game, message } => (game, message),
        Loaded::NewGame { message } => {
            panic!("expected a restored game, got a new one ({message:?})")
        }
    }
}

fn new_game(l: Loaded) -> Option<&'static str> {
    match l {
        Loaded::NewGame { message } => message,
        Loaded::Restored { .. } => panic!("expected a new game"),
    }
}

/// A valid save file as text, to damage in tests.
fn valid_json(moves: &str, extra: &str) -> String {
    format!(
        r#"{{"version":1,"colour":"white","strength":1800,"startFen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","moves":[{moves}]{extra}}}"#
    )
}

// ---- format ----

#[test]
fn the_file_has_the_documented_fields() {
    let json: serde_json::Value = serde_json::from_slice(&enc(&italian())).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["colour"], "white");
    assert_eq!(json["strength"], 1800);
    assert_eq!(
        json["startFen"],
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    );
    assert_eq!(
        json["moves"],
        serde_json::json!(["e4", "e5", "Nf3", "Nc6", "Bc4", "Nf6"])
    );
    assert_eq!(json["resigned"], false);
}

#[test]
fn round_trip_keeps_position_turn_moves_colour_and_strength() {
    for (user, strength) in [(White, 1320), (Black, 20), (White, 2500), (Black, 3190)] {
        let tmp = Tmp::new();
        let mut g = Game::new(user, strength);
        let first = if user == Black {
            "e2e4 e7e5 g1f3"
        } else {
            "e2e4 e7e5 g1f3 b8c6"
        };
        play(&mut g, first);
        save(tmp.dir(), &g).unwrap();
        let (r, message) = restored(load(tmp.dir()));
        assert_eq!(message, None);
        assert_eq!(r.fen(), g.fen());
        assert_eq!(r.turn(), g.turn());
        assert_eq!(r.moves(), g.moves());
        assert_eq!(r.move_list(), g.move_list());
        assert_eq!(r.user(), user);
        assert_eq!(r.strength(), strength);
        assert_eq!(r.orientation(), user);
        assert_eq!(r.engine(), g.engine());
    }
}

#[test]
fn special_moves_survive_the_round_trip() {
    // Castling, en passant, promotion with check, captures: all through SAN.
    let mut g = Game::new(White, 11);
    play(
        &mut g,
        "e2e4 a7a6 g1f3 b7b5 f1e2 c7c6 e1g1 d7d5 e4e5 f7f5 e5f6 g8f6 d2d4 e7e6 c2c3 f8d6 c1g5 e8g8",
    );
    let (r, _) = restored(decode_after_save(&g));
    assert_eq!(r.fen(), g.fen());
    assert_eq!(r.move_list(), g.move_list());
    assert!(r.moves().contains(&"O-O") && r.moves().contains(&"exf6"));
}

fn decode_after_save(g: &Game) -> Loaded {
    let tmp = Tmp::new();
    save(tmp.dir(), g).unwrap();
    load(tmp.dir())
}

#[test]
fn an_engine_reply_still_pending_after_restore_is_asked_again() {
    let mut g = Game::new(White, 11);
    g.user_move_uci("e2e4").unwrap();
    assert_eq!(g.engine(), EngineState::Thinking);
    let (r, _) = restored(decode_after_save(&g));
    assert_eq!(r.engine(), EngineState::Thinking);
    assert!(r.pending_reply().is_some());
}

#[test]
fn the_game_goes_on_after_a_restore() {
    let (mut r, _) = restored(decode_after_save(&italian()));
    r.user_move_uci("d2d3").unwrap();
    assert_eq!(r.moves().len(), 7);
}

// ---- saving ----

#[test]
fn save_after_the_users_move_holds_the_position_after_it() {
    let tmp = Tmp::new();
    let mut g = Game::new(White, 11);
    g.user_move_uci("e2e4").unwrap();
    save(tmp.dir(), &g).unwrap();
    let json: serde_json::Value = serde_json::from_slice(&tmp.read("save")).unwrap();
    assert_eq!(json["moves"], serde_json::json!(["e4"]));
    assert!(
        !tmp.file("save.tmp").exists(),
        "the temporary file was renamed"
    );
}

#[test]
fn the_directory_is_created_on_the_first_save() {
    let tmp = Tmp::new();
    let dir = tmp.dir().join("a").join("b");
    assert!(!dir.exists());
    save(&dir, &Game::new(White, 11)).unwrap();
    assert!(dir.join("save").is_file());
    assert!(matches!(load(&dir), Loaded::Restored { .. }));
}

#[test]
fn every_save_rotates_the_previous_one() {
    let tmp = Tmp::new();
    let mut g = Game::new(White, 11);
    save(tmp.dir(), &g).unwrap();
    assert!(
        !tmp.file("save.prev").exists(),
        "nothing to rotate on the first save"
    );
    let first = tmp.read("save");
    g.user_move_uci("e2e4").unwrap();
    save(tmp.dir(), &g).unwrap();
    let second = tmp.read("save");
    assert_eq!(tmp.read("save.prev"), first);
    assert_ne!(first, second);
    play(&mut g, "e7e5 g1f3");
    save(tmp.dir(), &g).unwrap();
    assert_eq!(tmp.read("save.prev"), second);
    assert_eq!(tmp.read("save"), enc(&g));
}

#[test]
fn a_failed_write_leaves_the_old_save_and_backup_intact() {
    let tmp = Tmp::new();
    let mut g = Game::new(White, 11);
    save(tmp.dir(), &g).unwrap();
    g.user_move_uci("e2e4").unwrap();
    save(tmp.dir(), &g).unwrap();
    let (old_save, old_prev) = (tmp.read("save"), tmp.read("save.prev"));
    play(&mut g, "e7e5");
    // The disk fills up half way through the new file: half the bytes are written, then an error.
    let half_write = |path: &Path, bytes: &[u8]| {
        fs::write(path, &bytes[..bytes.len() / 2])?;
        Err(io::Error::other("no space left on device"))
    };
    assert!(save_bytes(tmp.dir(), &enc(&g), half_write).is_err());
    assert_eq!(tmp.read("save"), old_save);
    assert_eq!(tmp.read("save.prev"), old_prev);
    // The half-written temporary file is there, and is never loaded.
    assert!(tmp.file("save.tmp").exists());
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!((message, r.moves()), (None, vec!["e4"]));
    // The next save overwrites the leftover and succeeds.
    save(tmp.dir(), &g).unwrap();
    assert!(!tmp.file("save.tmp").exists());
    assert_eq!(tmp.read("save"), enc(&g));
    assert_eq!(tmp.read("save.prev"), old_save);
}

#[test]
fn a_crash_while_writing_leaves_a_garbage_temp_file_that_is_ignored() {
    let tmp = Tmp::new();
    save(tmp.dir(), &italian()).unwrap();
    tmp.write("save.tmp", b"{\"version\":1,\"col");
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!((message, r.moves().len()), (None, 6));
}

#[test]
fn saving_into_an_impossible_place_is_an_error_not_a_panic() {
    let tmp = Tmp::new();
    tmp.write("file", b"x");
    // The parent of the directory is a file.
    assert!(save(&tmp.file("file").join("data"), &Game::new(White, 11)).is_err());
    // The temporary file's name is a directory.
    fs::create_dir_all(tmp.file("save.tmp")).unwrap();
    assert!(save(tmp.dir(), &Game::new(White, 11)).is_err());
    assert!(!tmp.file("save").exists());
}

// ---- loading: the silent paths ----

#[test]
fn first_start_is_a_new_game_without_a_message() {
    let tmp = Tmp::new();
    assert_eq!(new_game(load(tmp.dir())), None);
    fs::create_dir_all(tmp.dir()).unwrap();
    assert_eq!(new_game(load(tmp.dir())), None);
}

#[test]
fn only_the_backup_continues_silently() {
    let tmp = Tmp::new();
    let g = italian();
    save(tmp.dir(), &g).unwrap();
    fs::rename(tmp.file("save"), tmp.file("save.prev")).unwrap();
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!(message, None);
    assert_eq!(r.fen(), g.fen());
}

// ---- loading: damage ----

fn assert_damaged(bytes: &[u8]) {
    assert!(
        decode(bytes).is_err(),
        "{:?}",
        String::from_utf8_lossy(&bytes[..bytes.len().min(80)])
    );
    // Through the loader, with and without a backup: a new game, or the backup.
    let tmp = Tmp::new();
    tmp.write("save", bytes);
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    // The damaged file is set aside, not deleted.
    assert!(!tmp.file("save").exists());
    assert_eq!(tmp.read("save.damaged"), bytes);
    let tmp = Tmp::new();
    tmp.write("save", bytes);
    tmp.write("save.prev", &enc(&italian()));
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!(message, Some(MSG_PREVIOUS));
    assert_eq!(r.moves().len(), 6);
}

#[test]
fn every_truncation_of_a_save_is_damaged() {
    let full = enc(&italian());
    for len in 0..full.len() {
        assert!(decode(&full[..len]).is_err(), "prefix of {len} bytes");
    }
    assert_damaged(&full[..full.len() / 2]);
    assert_damaged(b"");
}

#[test]
fn garbage_is_damaged_and_does_not_panic() {
    let garbage: Vec<&[u8]> = vec![
        b"\xff\xfe\x00\x01 not json",
        b"null",
        b"[]",
        b"42",
        b"\"version\"",
        b"{}",
        b"{\"version\":1}",
        b"{{{{{{{{",
        &[0u8; 1000],
        b"\xef\xbb\xbf{\"version\":1}",
    ];
    for g in garbage {
        assert_damaged(g);
    }
    // Deeply nested JSON must not overflow the stack.
    let deep = format!("{}{}", "[".repeat(100_000), "]".repeat(100_000));
    assert!(decode(deep.as_bytes()).is_err());
    let deep_obj = format!(
        "{{\"version\":1,\"x\":{}{}}}",
        "[".repeat(5000),
        "]".repeat(5000)
    );
    assert!(decode(deep_obj.as_bytes()).is_err());
}

#[test]
fn an_unknown_version_is_damaged() {
    for v in [
        "0",
        "2",
        "99",
        "-1",
        "1.5",
        "\"1\"",
        "null",
        "true",
        "18446744073709551616",
    ] {
        let json = valid_json("\"e4\"", "").replace("\"version\":1", &format!("\"version\":{v}"));
        assert_eq!(decode(json.as_bytes()).err(), Some(Damage::Version), "{v}");
        assert_damaged(json.as_bytes());
    }
    // Another version with other fields: still rejected for its version.
    assert_eq!(
        decode(br#"{"version":2,"anything":[1,2]}"#).err(),
        Some(Damage::Version)
    );
    // No version at all.
    assert!(decode(br#"{"colour":"white"}"#).is_err());
}

#[test]
fn an_illegal_move_is_damaged() {
    for moves in [
        r#""e5""#,                         // a pawn cannot go there
        r#""e4","e4""#,                    // the same move twice
        r#""Nf6""#,                        // no knight can
        r#""e4","e5","Ke2","Ke7","Kxe7""#, // a king capturing a king
        r#""O-O""#,                        // castling through pieces
        r#"""#,                            // unterminated
        r#""""#,                           // empty move
        r#""e9""#,
        r#""🙂""#,
        r#"1"#, // a number, not a string
        r#"null"#,
    ] {
        let json = valid_json(moves, "");
        assert!(decode(json.as_bytes()).is_err(), "{moves}");
    }
    let json = valid_json(r#""e5""#, "");
    assert_damaged(json.as_bytes());
    assert!(matches!(
        decode(json.as_bytes()).err(),
        Some(Damage::Replay(RestoreError::BadMove(_)))
    ));
}

#[test]
fn a_move_after_the_game_ended_is_damaged() {
    let json = valid_json(r#""f3","e5","g4","Qh4#","a3""#, "");
    assert!(matches!(
        decode(json.as_bytes()).err(),
        Some(Damage::Replay(RestoreError::BadMove(
            crate::game::MoveError::GameOver
        )))
    ));
    assert!(decode(valid_json(r#""f3","e5","g4","Qh4#""#, "").as_bytes()).is_ok());
}

#[test]
fn bad_fields_are_damaged() {
    let base = valid_json("\"e4\"", "");
    for (from, to) in [
        ("\"white\"", "\"green\""),
        ("\"white\"", "\"White\""),
        ("\"white\"", "1"),
        ("\"strength\":1800", "\"strength\":7"),
        ("\"strength\":1800", "\"strength\":300"),
        ("\"strength\":1800", "\"strength\":-1"),
        ("\"strength\":1800", "\"strength\":\"1800\""),
        ("rnbqkbnr/pppppppp", "rnbqkbnr/ppppppp"),
        ("w KQkq - 0 1", "x KQkq - 0 1"),
    ] {
        let json = base.replace(from, to);
        assert_ne!(json, base);
        assert!(decode(json.as_bytes()).is_err(), "{to}");
    }
    // Unknown extra fields are not tolerated either.
    assert!(decode(valid_json("\"e4\"", ",\"extra\":1").as_bytes()).is_err());
    // A start position that is not a legal position (two white kings).
    let bad_start = base.replace(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR",
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBKKBNR",
    );
    assert_eq!(
        decode(bad_start.as_bytes()).err(),
        Some(Damage::Replay(RestoreError::BadStart))
    );
}

#[test]
fn too_many_moves_are_damaged() {
    let many = vec!["\"Nf3\""; MAX_PLIES + 1].join(",");
    assert!(matches!(
        decode(valid_json(&many, "").as_bytes()).err(),
        Some(Damage::Replay(RestoreError::TooManyMoves))
    ));
}

#[test]
fn an_oversized_file_is_damaged_even_when_it_is_valid_json() {
    let at_limit = {
        let base = valid_json("\"e4\"", "");
        let pad = " ".repeat(MAX_SAVE_BYTES - base.len());
        format!("{base}{pad}")
    };
    assert_eq!(at_limit.len(), MAX_SAVE_BYTES);
    assert!(decode(at_limit.as_bytes()).is_ok());
    let over = format!("{at_limit} ");
    assert_eq!(decode(over.as_bytes()).err(), Some(Damage::Oversized));
    assert_damaged(over.as_bytes());
    // A file far over the limit is not read whole: 50 MB of valid-looking padding.
    let tmp = Tmp::new();
    tmp.write("save", b"");
    let f = fs::OpenOptions::new()
        .write(true)
        .open(tmp.file("save"))
        .unwrap();
    f.set_len(50_000_000).unwrap();
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
}

#[test]
fn a_directory_or_unreadable_entry_instead_of_the_file_is_damaged() {
    let tmp = Tmp::new();
    fs::create_dir_all(tmp.file("save")).unwrap();
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    assert!(
        tmp.file("save").is_dir(),
        "an unreadable entry is never removed"
    );
}

#[test]
fn the_fallback_does_not_destroy_the_backup() {
    let tmp = Tmp::new();
    let mut g = Game::new(White, 11);
    g.user_move_uci("e2e4").unwrap();
    save(tmp.dir(), &g).unwrap();
    play(&mut g, "e7e5");
    save(tmp.dir(), &g).unwrap();
    let good_prev = tmp.read("save.prev");
    // The current save is damaged.
    tmp.write("save", b"{\"version\":1,\"colour\":\"wh");
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!(message, Some(MSG_PREVIOUS));
    assert_eq!(r.moves(), ["e4"]);
    // The damaged file is gone, the backup is untouched.
    assert!(!tmp.file("save").exists());
    assert_eq!(tmp.read("save.prev"), good_prev);
    // The next save does not rotate the damaged file over the backup...
    let mut next = r;
    play(&mut next, "e7e5 g1f3");
    save(tmp.dir(), &next).unwrap();
    assert_eq!(tmp.read("save.prev"), good_prev);
    assert!(decode(&tmp.read("save.prev")).is_ok());
    // ...and from then on the saves rotate as usual.
    play(&mut next, "b8c6");
    save(tmp.dir(), &next).unwrap();
    assert_eq!(decode(&tmp.read("save.prev")).unwrap().moves().len(), 3);
}

#[test]
fn a_damaged_save_with_a_damaged_backup_starts_a_new_game_and_keeps_both_files() {
    let tmp = Tmp::new();
    tmp.write("save", b"garbage");
    tmp.write("save.prev", b"more garbage");
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    // Nothing is deleted: the damaged save is set aside, the damaged backup stays.
    assert_eq!(tmp.read("save.damaged"), b"garbage");
    assert_eq!(tmp.read("save.prev"), b"more garbage");
    assert!(!tmp.file("save").exists());
    // Only a damaged backup, no save.
    let tmp = Tmp::new();
    tmp.write("save.prev", b"garbage");
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    assert_eq!(tmp.read("save.prev"), b"garbage");
    // Then the first save works and does not rotate anything.
    save(tmp.dir(), &default_game()).unwrap();
    assert_eq!(tmp.read("save.prev"), b"garbage");
    // The next one rotates the good save over the garbage.
    save(tmp.dir(), &default_game()).unwrap();
    assert!(decode(&tmp.read("save.prev")).is_ok());
}

#[test]
fn an_unknown_version_is_set_aside_not_deleted() {
    // A save of a newer version of the app must survive being read by this one.
    let tmp = Tmp::new();
    let newer = br#"{"version":2,"anything":"a newer app wrote this"}"#;
    tmp.write("save", newer);
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    assert!(!tmp.file("save").exists());
    assert_eq!(tmp.read("save.damaged"), newer);
    // The slot is overwritten by the next damaged save.
    tmp.write("save", b"other garbage");
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    assert_eq!(tmp.read("save.damaged"), b"other garbage");
}

#[test]
fn a_save_that_is_a_directory_is_not_deleted_and_the_backup_survives_the_next_save() {
    let tmp = Tmp::new();
    fs::create_dir_all(tmp.file("save").join("inner")).unwrap();
    tmp.write("save.prev", &enc(&italian()));
    let good_prev = tmp.read("save.prev");
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!((message, r.moves().len()), (Some(MSG_PREVIOUS), 6));
    assert!(
        tmp.file("save").join("inner").is_dir(),
        "the directory was left alone"
    );
    assert!(!tmp.file("save.damaged").exists());
    // The next save fails with a clear error, changes nothing, and keeps the backup.
    let err = save(tmp.dir(), &default_game()).unwrap_err();
    assert!(err.to_string().contains("not a regular file"), "{err}");
    assert_eq!(tmp.read("save.prev"), good_prev);
    assert!(tmp.file("save").join("inner").is_dir());
    // Once the obstacle is gone, saving works again and the backup is not lost to garbage.
    fs::remove_dir_all(tmp.file("save")).unwrap();
    save(tmp.dir(), &default_game()).unwrap();
    assert_eq!(tmp.read("save.prev"), good_prev);
    assert!(matches!(
        load(tmp.dir()),
        Loaded::Restored { message: None, .. }
    ));
}

#[test]
fn when_setting_the_damaged_save_aside_fails_the_next_save_fails_and_keeps_the_backup() {
    let tmp = Tmp::new();
    tmp.write("save", b"garbage");
    tmp.write("save.prev", &enc(&italian()));
    let good_prev = tmp.read("save.prev");
    // `save.damaged` is a non-empty directory: the rename onto it fails.
    fs::create_dir_all(tmp.file("save.damaged").join("x")).unwrap();
    let (_r, message) = restored(load(tmp.dir()));
    assert_eq!(message, Some(MSG_PREVIOUS));
    assert_eq!(
        tmp.read("save"),
        b"garbage",
        "it could not be moved and is still there"
    );
    // The next save does not rotate the garbage over the backup, and says why it failed.
    assert!(save(tmp.dir(), &default_game()).is_err());
    assert_eq!(tmp.read("save.prev"), good_prev);
    assert_eq!(tmp.read("save"), b"garbage");
    // When the obstacle is removed, the save goes through and the backup is still the good one.
    fs::remove_dir_all(tmp.file("save.damaged")).unwrap();
    save(tmp.dir(), &default_game()).unwrap();
    assert_eq!(tmp.read("save.prev"), good_prev);
    assert_eq!(tmp.read("save.damaged"), b"garbage");
    assert!(decode(&tmp.read("save")).is_ok());
}

#[test]
fn a_damaged_save_found_at_save_time_is_set_aside_not_rotated() {
    let tmp = Tmp::new();
    let g = italian();
    save(tmp.dir(), &g).unwrap();
    save(tmp.dir(), &g).unwrap();
    let good_prev = tmp.read("save.prev");
    tmp.write("save", b"corrupted while the app was running");
    save(tmp.dir(), &g).unwrap();
    assert_eq!(tmp.read("save.prev"), good_prev);
    assert_eq!(
        tmp.read("save.damaged"),
        b"corrupted while the app was running"
    );
}

#[test]
fn a_complete_temp_file_without_a_save_is_the_newest_state() {
    // The app died between the rotation and the rename: `save.prev` holds the older game and
    // `save.tmp` the newer, complete one. No move is lost.
    let tmp = Tmp::new();
    let mut g = Game::new(White, 11);
    g.user_move_uci("e2e4").unwrap();
    save(tmp.dir(), &g).unwrap();
    play(&mut g, "e7e5 g1f3");
    save(tmp.dir(), &g).unwrap();
    fs::rename(tmp.file("save"), tmp.file("save.tmp")).unwrap();
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!((message, r.moves().len()), (None, 3));
    // A partial temp file is ignored; the backup is used.
    tmp.write("save.tmp", b"{\"version\":1,");
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!((message, r.moves().len()), (None, 1));
    // With a good save present, the temp file is not looked at.
    tmp.write("save", &enc(&italian()));
    assert_eq!(restored(load(tmp.dir())).0.moves().len(), 6);
}

#[test]
fn writing_to_a_full_disk_is_an_error_not_a_panic() {
    let Ok(mut file) = OpenOptions::new().write(true).open("/dev/full") else {
        println!("SKIPPED: /dev/full not available");
        return;
    };
    assert!(write_and_sync(&mut file, &enc(&italian())).is_err());
}

#[test]
fn the_save_file_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let tmp = Tmp::new();
    save(tmp.dir(), &italian()).unwrap();
    save(tmp.dir(), &italian()).unwrap();
    for name in ["save", "save.prev"] {
        let mode = fs::metadata(tmp.file(name)).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600, "{name}");
    }
}

#[test]
fn a_leftover_temp_file_is_replaced_not_reused() {
    let tmp = Tmp::new();
    tmp.write("save.tmp", &[b'x'; 100_000]);
    save(tmp.dir(), &italian()).unwrap();
    assert!(decode(&tmp.read("save")).is_ok());
    assert!(!tmp.file("save.tmp").exists());
}

#[test]
fn a_blocked_temp_name_stops_the_save_before_anything_changes() {
    // `save` encodes first: with the data directory already holding a save, a failing
    // write (temp file name is a directory) also changes nothing.
    let tmp = Tmp::new();
    save(tmp.dir(), &italian()).unwrap();
    let before = tmp.read("save");
    fs::create_dir_all(tmp.file("save.tmp")).unwrap();
    assert!(save(tmp.dir(), &default_game()).is_err());
    assert_eq!(tmp.read("save"), before);
    assert!(!tmp.file("save.prev").exists());
}

// ---- a resigned game stays resigned ----

#[test]
fn a_resigned_game_stays_over_after_restart() {
    let tmp = Tmp::new();
    let mut g = italian();
    g.resign().unwrap();
    save(tmp.dir(), &g).unwrap();
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!(message, None);
    assert_eq!(r.status(), Status::Resigned);
    assert_eq!(r.status_text(), Some("You resigned — Stockfish wins."));
    assert_eq!(r.moves(), g.moves());
    assert_eq!(r.engine(), EngineState::Idle);
    assert_eq!(r.pending_reply(), None);
    let mut r = r;
    assert!(r.user_move_uci("d2d3").is_err());
}

#[test]
fn files_without_the_resigned_field_are_not_resigned() {
    let g = decode(valid_json("\"e4\"", "").as_bytes()).unwrap();
    assert_eq!(g.status(), Status::Playing);
    // `resigned` on a game that was over already is inconsistent: damaged.
    let json = valid_json(r#""f3","e5","g4","Qh4#""#, r#","resigned":true"#);
    assert_eq!(
        decode(json.as_bytes()).err(),
        Some(Damage::Replay(RestoreError::Inconsistent))
    );
    assert!(decode(valid_json("\"e4\"", r#","resigned":"yes""#).as_bytes()).is_err());
}

// ---- configuration ----

#[test]
fn the_default_data_directory_is_outside_the_package_folder() {
    assert_eq!(DEFAULT_DATA_DIR, "/home/root/.local/share/paperchess/");
    assert!(!Path::new(DEFAULT_DATA_DIR).starts_with("/home/root/xovi/exthome/appload"));
}

#[test]
fn a_damaged_backup_is_set_aside_not_overwritten_by_the_rotation() {
    let tmp = Tmp::new();
    let g = italian();
    save(tmp.dir(), &g).unwrap();
    tmp.write("save.prev", b"the backup, damaged");
    save(tmp.dir(), &g).unwrap();
    assert_eq!(tmp.read("save.damaged"), b"the backup, damaged");
    // The good game is now the backup and the current save.
    assert!(matches!(
        load(tmp.dir()),
        Loaded::Restored { message: None, .. }
    ));
    assert_eq!(tmp.read("save.prev").len(), tmp.read("save").len());
}

#[test]
fn a_symbolic_link_as_the_save_fails_clearly_and_changes_nothing() {
    let tmp = Tmp::new();
    let g = italian();
    save(tmp.dir(), &g).unwrap();
    save(tmp.dir(), &g).unwrap();
    let prev_before = tmp.read("save.prev");
    fs::remove_file(tmp.file("save")).unwrap();
    std::os::unix::fs::symlink(tmp.file("save.prev"), tmp.file("save")).unwrap();
    let error = save(tmp.dir(), &g).unwrap_err();
    assert!(error.to_string().contains("not a regular file"));
    assert_eq!(tmp.read("save.prev"), prev_before);
}

// ---- strength: migration, round trip, rejected values ----

/// `valid_json` with another `strength` (a JSON value as text).
fn json_with_strength(value: &str) -> String {
    valid_json("\"e4\"", "").replace("\"strength\":1800", &format!("\"strength\":{value}"))
}

#[test]
fn each_old_level_loads_as_the_closest_new_strength_and_saves_the_new_number() {
    // Spec "An old save with a level": 2, 6, 11, 16 → 1320, 1500, 1800, 2100; 20 stays Max.
    for (old, new) in [(2, 1320), (6, 1500), (11, 1800), (16, 2100), (20, 20)] {
        let tmp = Tmp::new();
        tmp.write("save", json_with_strength(&old.to_string()).as_bytes());
        let (g, message) = restored(load(tmp.dir()));
        assert_eq!(message, None, "level {old}: loads without a message");
        assert_eq!(g.strength(), new, "level {old}");
        let json: serde_json::Value = serde_json::from_slice(&enc(&g)).unwrap();
        assert_eq!(json["strength"], new, "level {old}: the next save");
        assert_eq!(json["version"], 1);
    }
}

#[test]
fn new_strengths_load_unchanged() {
    for n in [1320u16, 1500, 1800, 2100, 2500, 3190, 20] {
        let g = decode(json_with_strength(&n.to_string()).as_bytes()).unwrap();
        assert_eq!(g.strength(), n);
    }
}

#[test]
fn an_unknown_strength_is_damaged_and_falls_back_to_the_previous_save() {
    // Spec "An unknown strength": a number, a negative, a string, a float, a number above u16.
    for bad in [
        "0",
        "1",
        "3",
        "7",
        "1000",
        "1319",
        "3191",
        "65535",
        "-1",
        "\"Normal\"",
        "11.5",
        "1800.0",
        "65536",
        "99999999999",
        "null",
        "true",
    ] {
        let json = json_with_strength(bad);
        let err = decode(json.as_bytes()).err();
        assert!(
            matches!(err, Some(Damage::Strength) | Some(Damage::Syntax)),
            "{bad}: {err:?}"
        );
        // Without a previous save: a new game and a message. With one: the previous game.
        let tmp = Tmp::new();
        tmp.write("save", json.as_bytes());
        tmp.write("save.prev", &enc(&italian()));
        let (g, message) = restored(load(tmp.dir()));
        assert_eq!(message, Some(MSG_PREVIOUS), "{bad}");
        assert_eq!(g.fen(), italian().fen(), "{bad}");
        assert!(tmp.dir().join("save.damaged").exists(), "{bad}");
    }
}

#[test]
fn the_default_game_is_white_at_1800() {
    let g = default_game();
    assert_eq!(g.user(), White);
    assert_eq!(g.strength(), 1800);
}

// ---- the id of a game (game-archive) ----

fn id_of(bytes: &[u8]) -> Option<String> {
    let json: serde_json::Value = serde_json::from_slice(bytes).unwrap();
    json["gameId"].as_str().map(str::to_string)
}

#[test]
fn a_new_game_gets_an_id_that_stays_over_moves_and_take_back() {
    let tmp = Tmp::new();
    let mut g = Game::new(White, 1800);
    g.user_move_uci("e2e4").unwrap();
    save(tmp.dir(), &g).unwrap();
    let id = id_of(&tmp.read("save")).expect("the save holds an id");
    assert!(crate::game::is_game_id(&id));
    assert_eq!(id, g.id());
    g.engine_move_uci(g.pending_reply().unwrap(), "e7e5")
        .unwrap();
    save(tmp.dir(), &g).unwrap();
    assert_eq!(id_of(&tmp.read("save")), Some(id.clone()));
    g.take_back().unwrap();
    save(tmp.dir(), &g).unwrap();
    assert_eq!(id_of(&tmp.read("save")), Some(id.clone()));
    let (r, _) = restored(load(tmp.dir()));
    assert_eq!(r.id(), id);
}

#[test]
fn every_new_game_has_its_own_id() {
    let ids: std::collections::HashSet<String> = (0..200)
        .map(|_| Game::new(White, 1800).id().to_string())
        .collect();
    assert_eq!(ids.len(), 200);
    assert!(ids.iter().all(|i| crate::game::is_game_id(i)));
}

#[test]
fn an_older_save_without_an_id_loads_and_gets_one_on_the_next_save() {
    let tmp = Tmp::new();
    tmp.write("save", valid_json(r#""e4","e5""#, "").as_bytes());
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!(message, None);
    assert_eq!(r.moves(), vec!["e4", "e5"]);
    save(tmp.dir(), &r).unwrap();
    assert_eq!(id_of(&tmp.read("save")), Some(r.id().to_string()));
    let (again, _) = restored(load(tmp.dir()));
    assert_eq!(again.id(), r.id());
}

#[test]
fn an_id_that_is_not_valid_is_damaged() {
    for bad in [
        "",
        "abc",
        "0123456789abcde",
        "0123456789abcdef0",
        "0123456789ABCDEF",
        "0123456789abcdeg",
        "../../save/0000000",
        "0123456789abcdé",
    ] {
        let json = valid_json("", &format!(r#","gameId":"{bad}""#));
        assert_eq!(
            decode(json.as_bytes()).err(),
            Some(Damage::GameId),
            "{bad:?}"
        );
    }
    let json = valid_json("", r#","gameId":12"#);
    assert_eq!(decode(json.as_bytes()).err(), Some(Damage::Syntax));
    let tmp = Tmp::new();
    tmp.write("save", valid_json("", r#","gameId":"nope""#).as_bytes());
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    assert!(tmp.file("save.damaged").exists());
}

#[test]
fn a_valid_id_is_kept() {
    let json = valid_json(r#""e4""#, r#","gameId":"9f2c41d07ab3e655""#);
    assert_eq!(decode(json.as_bytes()).unwrap().id(), "9f2c41d07ab3e655");
}

// ---- the opponent field (maia-opponent) ----

/// A minimal valid save with extra fields spliced in.
fn save_json(extra: &str) -> String {
    format!(
        r#"{{"version":1,"colour":"white",{extra}"strength":1800,"startFen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","moves":["e4"]}}"#
    )
}

/// Spec scenario "An old save without an opponent kind": loads as Stockfish, and the next
/// save holds `"opponent": "stockfish"`.
#[test]
fn an_old_save_without_an_opponent_kind_loads_as_stockfish() {
    let t = Tmp::new();
    t.write("save", save_json("").as_bytes());
    let (g, msg) = restored(load(t.dir()));
    assert_eq!(msg, None);
    assert_eq!(g.opponent(), Opponent::Stockfish);
    assert_eq!(g.strength(), 1800);
    let bytes = enc(&g);
    let text = String::from_utf8(bytes).unwrap();
    assert!(text.contains(r#""opponent":"stockfish""#), "{text}");
}

/// Spec scenario "A Maia game is saved and continued": the save holds `"opponent": "maia"` and
/// the level as `strength`, and it loads back as Maia at that level.
#[test]
fn a_maia_game_is_saved_and_continued() {
    let mut g = Game::new_with_opponent(White, Opponent::Maia, 1500);
    g.user_move_uci("e2e4").unwrap();
    let bytes = enc(&g);
    let text = String::from_utf8(bytes.clone()).unwrap();
    assert!(text.contains(r#""opponent":"maia""#), "{text}");
    assert!(text.contains(r#""strength":1500"#), "{text}");
    let back = decode(&bytes).unwrap();
    assert_eq!(back.opponent(), Opponent::Maia);
    assert_eq!(back.strength(), 1500);
    assert_eq!(back.moves(), vec!["e4"]);
}

/// Spec scenario "An unknown opponent kind": `"opponent": "maia2"` is a damaged save.
#[test]
fn an_unknown_opponent_kind_is_a_damaged_save() {
    let t = Tmp::new();
    t.write("save", save_json(r#""opponent":"maia2","#).as_bytes());
    let l = load(t.dir());
    assert!(matches!(l, Loaded::NewGame { .. }), "not a new game");
}

/// Spec scenario "A saved Maia level that is not shipped": maps to the nearest shipped level,
/// ties to the higher one (`1200` → `1300`), with no message, and the next save holds the mapped
/// level.
#[test]
fn a_saved_maia_level_that_is_not_shipped_maps_to_the_nearest_shipped_one() {
    for (saved, mapped) in [(1200u16, 1300u16), (1400, 1500), (1000, 1100), (2000, 1900)] {
        let t = Tmp::new();
        let json = format!(
            r#"{{"version":1,"colour":"white","opponent":"maia","strength":{saved},"startFen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","moves":["e4"]}}"#
        );
        t.write("save", json.as_bytes());
        let (g, msg) = restored(load(t.dir()));
        assert_eq!(msg, None, "no message for {saved}");
        assert_eq!(g.opponent(), Opponent::Maia);
        assert_eq!(g.strength(), mapped, "{saved}");
        let text = String::from_utf8(enc(&g)).unwrap();
        assert!(text.contains(&format!(r#""strength":{mapped}"#)), "{text}");
    }
}
