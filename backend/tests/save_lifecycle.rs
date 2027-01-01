//! The save lifecycle at library level: play a recorded game, save after every move as the app
//! will, "close" or "crash" at any point, load, and find the same game. The real close and
//! crash flows are tested with the controller (task 6.1) and by hand (`Manual:` 10.9, 10.10).

use std::fs;
use std::path::{Path, PathBuf};

use paperchess::game::{EngineState, Game};
use paperchess::save::{self, Loaded, DEFAULT_DATA_DIR};
use shakmaty::Color::{Black, White};

/// A recorded game (the Italian Game), alternating user and engine moves.
const RECORDED: &str = "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6 d2d3 f8c5 c2c3 d7d6 b2b4 c5b6 a2a4 a7a6";

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let p = std::env::temp_dir().join(format!("paperchess-life-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        Tmp(p)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn play_one(g: &mut Game, uci: &str) {
    if g.turn() == g.user() {
        g.user_move_uci(uci).unwrap();
    } else {
        let t = g.pending_reply().expect("a reply is pending");
        g.engine_move_uci(t, uci).unwrap();
    }
}

fn load_game(dir: &Path) -> Game {
    match save::load(dir) {
        Loaded::Restored { game, message } => {
            assert_eq!(message, None, "no message on a clean restore");
            game
        }
        Loaded::NewGame { .. } => panic!("the saved game was not found"),
    }
}

fn assert_same(a: &Game, b: &Game) {
    assert_eq!(a.fen(), b.fen());
    assert_eq!(a.turn(), b.turn());
    assert_eq!(a.moves(), b.moves());
    assert_eq!(a.move_list(), b.move_list());
    assert_eq!(a.user(), b.user());
    assert_eq!(a.strength(), b.strength());
    assert_eq!(a.engine(), b.engine());
}

#[test]
fn closing_after_any_move_and_starting_again_gives_the_same_game() {
    // App closed mid-game / Move list after restore, for every point of the recorded game and
    // for both colours.
    for user in [White, Black] {
        let tmp = Tmp::new(&format!("close-{user:?}"));
        let mut g = Game::new(user, 1800);
        let moves: Vec<&str> = RECORDED.split(' ').collect();
        // As Black the user answers the engine's first move: the same record, shifted.
        for (i, mv) in moves.iter().enumerate() {
            play_one(&mut g, mv);
            save::save(&tmp.0, &g).unwrap();
            let r = load_game(&tmp.0);
            assert_same(&r, &g);
            assert_eq!(r.moves().len(), i + 1);
        }
        // The user plays on after the restore.
        let mut r = load_game(&tmp.0);
        let before = r.moves().len();
        let next = r.fen();
        assert_eq!(r.turn() == r.user(), g.turn() == g.user(), "{next}");
        if r.turn() == r.user() {
            r.user_move_uci("h2h3").unwrap();
            assert_eq!(r.moves().len(), before + 1);
        }
    }
}

#[test]
fn a_crash_after_the_users_move_loses_at_most_the_engine_reply() {
    // App crashed mid-game: the user's move was saved, the engine's reply was in flight.
    let tmp = Tmp::new("crash");
    let mut g = Game::new(White, 1800);
    for mv in ["e2e4", "e7e5", "g1f3", "b8c6"] {
        play_one(&mut g, mv);
        save::save(&tmp.0, &g).unwrap();
    }
    g.user_move_uci("f1c4").unwrap();
    save::save(&tmp.0, &g).unwrap();
    // The process dies here: the reply is never played or saved.
    let r = load_game(&tmp.0);
    assert_same(&r, &g);
    assert_eq!(r.moves().len(), 5);
    assert_eq!(r.engine(), EngineState::Thinking);
    assert!(r.pending_reply().is_some(), "the engine is asked again");
}

#[test]
fn the_save_file_holds_the_last_state_across_a_long_pause() {
    // Tablet slept mid-game (library level): nothing happens to the file in between, and the
    // game loads as it was. Real sleep is `Manual:` 10.9.
    let tmp = Tmp::new("sleep");
    let mut g = Game::new(White, 1800);
    for mv in ["e2e4", "e7e5"] {
        play_one(&mut g, mv);
        save::save(&tmp.0, &g).unwrap();
    }
    let before = fs::read(tmp.0.join("save")).unwrap();
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert_eq!(fs::read(tmp.0.join("save")).unwrap(), before);
    assert_same(&load_game(&tmp.0), &g);
}

#[test]
fn the_game_survives_a_package_update() {
    // The data directory is not inside the package folder: replacing the package folder keeps it.
    let tmp = Tmp::new("update");
    let package = tmp.0.join("appload/paperchess");
    let data = tmp.0.join("local/share/paperchess");
    fs::create_dir_all(package.join("backend")).unwrap();
    fs::write(package.join("backend/entry"), b"old").unwrap();
    let mut g = Game::new(White, 1800);
    play_one(&mut g, "e2e4");
    save::save(&data, &g).unwrap();
    // The update: the package folder is replaced.
    fs::remove_dir_all(&package).unwrap();
    fs::create_dir_all(package.join("backend")).unwrap();
    fs::write(package.join("backend/entry"), b"new").unwrap();
    assert_same(&load_game(&data), &g);
    // And the configured default location is not under the package folder of AppLoad.
    assert!(!Path::new(DEFAULT_DATA_DIR).starts_with("/home/root/xovi/exthome/appload"));
    assert_eq!(DEFAULT_DATA_DIR, "/home/root/.local/share/paperchess/");
}

#[test]
fn saving_and_loading_use_no_network() {
    // A static check, not a run without network (the sandbox cannot cut it): the save module
    // uses `std::fs` only, and the crate has no dependency that could reach a network. Reading
    // and writing the game therefore cannot depend on Wi-Fi or an account.
    let source = include_str!("../src/save.rs");
    let code: String = source
        .lines()
        .filter(|l| !l.trim_start().starts_with("//"))
        .collect::<Vec<_>>()
        .join("\n");
    // Allowlist: every import of the module. A new one fails this test until a person looks at it.
    let allowed = [
        "use std::fs::{self, File, OpenOptions};",
        "use std::io::{self, Read, Write};",
        "use std::os::unix::fs::OpenOptionsExt;",
        "use std::path::Path;",
        "use serde::{Deserialize, Serialize};",
        "use shakmaty::Color;",
        "use crate::engine::{nearest_maia_level, Opponent, Strength};",
        "use crate::game::{Game, RestoreError, Status};",
    ];
    let found: Vec<&str> = code.lines().filter(|l| l.starts_with("use ")).collect();
    assert_eq!(found, allowed);
    for needle in [
        "std::net",
        "TcpStream",
        "TcpListener",
        "UdpSocket",
        "UnixStream",
        "libc::socket",
        "libc::connect",
        "reqwest",
        "hyper",
        "ureq",
        "http",
    ] {
        assert!(!code.contains(needle), "save.rs mentions {needle}");
    }
    let manifest = include_str!("../Cargo.toml");
    let deps: Vec<&str> = manifest
        .lines()
        .skip_while(|l| !l.starts_with("[dependencies]"))
        .skip(1)
        .take_while(|l| !l.starts_with('['))
        .filter(|l| !l.trim().is_empty())
        .map(|l| l.split(['=', ' ']).next().unwrap())
        .collect();
    // The network crates came with `lichess-play` (task 1.1); `save.rs` still imports none of them
    // (checked above). A further dependency fails this test until a person looks at it.
    assert_eq!(
        deps,
        [
            "shakmaty",
            "libc",
            "serde",
            "serde_json",
            "ureq",
            "rustls",
            "ring",
            "qrcodegen"
        ]
    );
}

#[test]
fn a_new_game_after_a_clean_first_start_is_the_default() {
    let tmp = Tmp::new("first");
    match save::load(&tmp.0) {
        Loaded::NewGame { message } => assert_eq!(message, None),
        Loaded::Restored { .. } => panic!("nothing was saved"),
    }
    let g = save::default_game();
    assert_eq!((g.user(), g.strength()), (White, 1800));
}
