use super::*;
use crate::game::{EngineState, MAX_PLIES};
use shakmaty::Color::{Black, White};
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

fn italian() -> Game {
    let mut g = Game::new(White, 11);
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
        r#"{{"version":1,"colour":"white","strength":11,"startFen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","moves":[{moves}]{extra}}}"#
    )
}

// ---- format ----

#[test]
fn the_file_has_the_documented_fields() {
    let json: serde_json::Value = serde_json::from_slice(&encode(&italian())).unwrap();
    assert_eq!(json["version"], 1);
    assert_eq!(json["colour"], "white");
    assert_eq!(json["strength"], 11);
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
    for (user, level) in [
        (White, Level::Gentle),
        (Black, Level::Max),
        (White, Level::Strong),
    ] {
        let tmp = Tmp::new();
        let mut g = Game::new(user, level.skill());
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
        assert_eq!(r.strength(), level.skill());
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
    assert_eq!(tmp.read("save"), encode(&g));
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
    assert!(save_bytes(tmp.dir(), &encode(&g), half_write).is_err());
    assert_eq!(tmp.read("save"), old_save);
    assert_eq!(tmp.read("save.prev"), old_prev);
    // The half-written temporary file is there, and is never loaded.
    assert!(tmp.file("save.tmp").exists());
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!((message, r.moves()), (None, vec!["e4"]));
    // The next save overwrites the leftover and succeeds.
    save(tmp.dir(), &g).unwrap();
    assert!(!tmp.file("save.tmp").exists());
    assert_eq!(tmp.read("save"), encode(&g));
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
    assert!(!tmp.file("save").exists(), "the damaged file is deleted");
    let tmp = Tmp::new();
    tmp.write("save", bytes);
    tmp.write("save.prev", &encode(&italian()));
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!(message, Some(MSG_PREVIOUS));
    assert_eq!(r.moves().len(), 6);
}

#[test]
fn every_truncation_of_a_save_is_damaged() {
    let full = encode(&italian());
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
        ("\"strength\":11", "\"strength\":7"),
        ("\"strength\":11", "\"strength\":300"),
        ("\"strength\":11", "\"strength\":-1"),
        ("\"strength\":11", "\"strength\":\"11\""),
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
fn all_five_levels_load_and_other_strengths_do_not() {
    for level in Level::ALL {
        let json = valid_json("\"e4\"", "").replace(
            "\"strength\":11",
            &format!("\"strength\":{}", level.skill()),
        );
        assert_eq!(decode(json.as_bytes()).unwrap().strength(), level.skill());
    }
    for s in 0..=255u16 {
        if Level::from_skill(s as u8).is_some() && s < 256 {
            continue;
        }
        let json =
            valid_json("\"e4\"", "").replace("\"strength\":11", &format!("\"strength\":{s}"));
        assert_eq!(decode(json.as_bytes()).err(), Some(Damage::Strength), "{s}");
    }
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
fn a_damaged_save_with_a_damaged_backup_starts_a_new_game_and_clears_both() {
    let tmp = Tmp::new();
    tmp.write("save", b"garbage");
    tmp.write("save.prev", b"more garbage");
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    assert!(!tmp.file("save").exists() && !tmp.file("save.prev").exists());
    // Only a damaged backup, no save.
    tmp.write("save.prev", b"garbage");
    assert_eq!(new_game(load(tmp.dir())), Some(MSG_NEW));
    assert!(!tmp.file("save.prev").exists());
    // Then the first save rotates nothing and works.
    save(tmp.dir(), &default_game()).unwrap();
    assert!(!tmp.file("save.prev").exists());
}

#[test]
fn a_damaged_save_that_cannot_be_deleted_still_does_not_panic() {
    let tmp = Tmp::new();
    // `save` is a non-empty directory: it is unreadable and cannot be removed as a file.
    fs::create_dir_all(tmp.file("save").join("inner")).unwrap();
    tmp.write("save.prev", &encode(&italian()));
    let (r, message) = restored(load(tmp.dir()));
    assert_eq!((message, r.moves().len()), (Some(MSG_PREVIOUS), 6));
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
