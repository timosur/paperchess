use super::*;
use std::fs;
use std::path::Path;
use std::time::Instant;

fn fake_engine() -> Vec<OsString> {
    vec![Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fake_engine.sh")
        .into_os_string()]
}

struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("paperchess-ctl-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        Dir(p)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn settings(dir: &Dir) -> Settings {
    // The role file is there, as on the tablet.
    fs::create_dir_all(&dir.0).unwrap();
    if !dir.0.join("role").exists() {
        fs::write(dir.0.join("role"), "host").unwrap();
    }
    Settings {
        data_dir: dir.0.clone(),
        engine_path: PathBuf::from("/bin/bash"),
        engine_args: fake_engine(),
        movetime_ms: Some(100),
        role_path: dir.0.join("role"),
        role_available: true,
        usb: UsbPaths {
            sysfs: dir.0.join("sys"),
            devfs: dir.0.join("dev"),
        },
        board_wait: Duration::from_secs(60),
        puzzles_path: dir.0.join("puzzles-none.tsv"),
        lichess_url: crate::lichess::DEFAULT_URL.to_string(),
        lichess: crate::lichess::LichessTimings::default(),
        sign_in: Default::default(),
    }
}

fn start(dir: &Dir) -> Controller {
    Controller::new(settings(dir))
}

fn cmd(c: &mut Controller, command: Value) {
    c.handle_command(&command.to_string());
}

fn new_game(c: &mut Controller, colour: &str, strength: u16) {
    // `newGame` lives on the New game screen (and on the game screen for a rematch).
    if screen(c) != "offline" && screen(c) != "setup" {
        open_setup(c);
    }
    cmd(
        c,
        json!({"cmd": "newGame", "colour": colour, "strength": strength}),
    );
}

fn mv(c: &mut Controller, from: &str, to: &str) {
    cmd(c, json!({"cmd": "move", "from": from, "to": to}));
}

/// Let the engine answer: poll until `done` holds or five seconds pass.
fn wait_until(c: &mut Controller, done: impl Fn(&Controller) -> bool) {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        c.poll_engine();
        if done(c) {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("timed out; state: {}", c.state());
}

fn moves(c: &Controller) -> Vec<String> {
    c.game().moves().iter().map(|m| m.to_string()).collect()
}

#[test]
fn a_new_game_as_white_waits_for_the_user_and_is_not_in_progress() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    let s = c.state();
    assert_eq!(s["gameInProgress"], false);
    assert_eq!(s["engine"], "idle");
    assert_eq!(s["status"], texts::YOUR_MOVE);
    assert_eq!(s["legalMoves"].as_array().unwrap().len(), 20);
    assert_eq!(s["orientation"], "white");
    assert_eq!(s["promotionCorrection"], Value::Null);
}

#[test]
fn a_new_game_as_black_is_in_progress_and_the_engine_moves_first() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "black", 1500);
    let s = c.state();
    assert_eq!(s["gameInProgress"], true);
    assert_eq!(s["engine"], "thinking");
    assert_eq!(s["status"], texts::THINKING);
    assert_eq!(s["legalMoves"], json!([]));
    assert_eq!(s["orientation"], "black");
    wait_until(&mut c, |c| c.game().moves().len() == 1);
    let s = c.state();
    assert_eq!(s["moves"], json!(["e4"]));
    assert_eq!(s["engine"], "idle");
    assert_eq!(s["legalMoves"].as_array().unwrap().len(), 20);
}

#[test]
fn a_move_is_played_saved_and_answered_by_the_engine() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    let s = c.state();
    assert_eq!(s["moves"], json!(["e4"]));
    assert_eq!(s["status"], texts::THINKING);
    assert_eq!(s["legalMoves"], json!([]));
    assert_eq!(s["gameInProgress"], true);
    // Saved at once, before the engine has answered.
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.moves() == vec!["e4"]
    ));
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let s = c.state();
    assert_eq!(s["moves"], json!(["e4", "e5"]));
    assert_eq!(s["lastMove"], json!({"from": "e7", "to": "e5"}));
    assert_eq!(s["status"], texts::YOUR_MOVE);
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.moves() == vec!["e4", "e5"]
    ));
}

#[test]
fn moves_accumulate() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    mv(&mut c, "g1", "f3");
    wait_until(&mut c, |c| c.game().moves().len() == 4);
    assert_eq!(moves(&c), ["e4", "e5", "Nf3", "Nc6"]);
}

#[test]
fn an_illegal_move_is_refused_and_nothing_changes() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    let before = c.state();
    mv(&mut c, "e2", "e5");
    mv(&mut c, "e7", "e5");
    mv(&mut c, "a1", "a1");
    assert_eq!(c.state(), before);
}

#[test]
fn bad_commands_are_ignored_and_never_panic() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    let before = c.state();
    let long = "x".repeat(10_000);
    for text in [
        "",
        "not json",
        "[]",
        "null",
        "42",
        "\"move\"",
        "{",
        "{}",
        "{\"cmd\": 5}",
        "{\"cmd\": \"fly\"}",
        "{\"cmd\": \"move\"}",
        "{\"cmd\": \"move\", \"from\": 1, \"to\": 2}",
        "{\"cmd\": \"move\", \"from\": \"e2\", \"to\": \"e4\", \"promotion\": \"queen\"}",
        "{\"cmd\": \"move\", \"from\": \"é2\", \"to\": \"é4\"}",
        "{\"cmd\": \"move\", \"from\": \"e2e\", \"to\": \"4\"}",
        "{\"cmd\": \"promote\", \"piece\": \"k\"}",
        "{\"cmd\": \"promote\"}",
        "{\"cmd\": \"newGame\", \"colour\": \"green\", \"strength\": 1800}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 12}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 2}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 6}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 11}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 16}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 1319}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 3191}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 1800.5}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 65536}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": \"1800\"}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": -1}",
        "{\"cmd\": \"newGame\", \"colour\": \"white\", \"strength\": 99999999999}",
        "{\"cmd\": \"takeBack\"}",
        "{\"cmd\": \"restartEngine\"}",
        &long,
    ] {
        c.handle_command(text);
        assert_eq!(c.state(), before, "changed by {text:.60}");
    }
}

#[test]
fn take_back_during_a_search_undoes_the_move_and_drops_the_reply() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    cmd(&mut c, json!({"cmd": "takeBack"}));
    let s = c.state();
    assert_eq!(s["moves"], json!([]));
    assert_eq!(s["engine"], "idle");
    // The reply of the dropped search never arrives in the game.
    std::thread::sleep(Duration::from_millis(300));
    c.poll_engine();
    assert_eq!(c.state()["moves"], json!([]));
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.moves().is_empty()
    ));
}

#[test]
fn resign_ends_the_game_with_its_text_and_is_saved() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    cmd(&mut c, json!({"cmd": "resign"}));
    let s = c.state();
    assert_eq!(s["status"], texts::RESIGNED);
    assert_eq!(s["gameInProgress"], false);
    assert_eq!(s["legalMoves"], json!([]));
    // A second resignation and a take back after it change nothing.
    cmd(&mut c, json!({"cmd": "resign"}));
    cmd(&mut c, json!({"cmd": "takeBack"}));
    assert_eq!(c.state(), s);
    let restored = Controller::new(settings(&dir));
    assert_eq!(restored.state()["status"], texts::RESIGNED);
}

#[test]
fn flip_turns_the_board_without_changing_the_game() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    cmd(&mut c, json!({"cmd": "flip"}));
    let s = c.state();
    assert_eq!(s["orientation"], "black");
    assert_eq!(s["userColour"], "white");
    assert_eq!(s["moves"], json!([]));
}

#[test]
fn a_restored_game_continues_with_position_turn_and_moves() {
    let dir = Dir::new();
    {
        let mut c = start(&dir);
        new_game(&mut c, "white", 2100);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
    }
    let c = start(&dir);
    let s = c.state();
    assert_eq!(s["moves"], json!(["e4", "e5"]));
    assert_eq!(s["turn"], "white");
    assert_eq!(c.game().strength(), 2100);
    assert_eq!(s["status"], texts::YOUR_MOVE);
}

#[test]
fn a_restored_game_in_the_engines_turn_asks_the_engine() {
    // The app crashed after the user's move, before the engine's reply.
    let dir = Dir::new();
    {
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        // Dropped without waiting for the reply: the save holds the user's move only.
    }
    let mut c = start(&dir);
    assert_eq!(c.state()["engine"], "thinking");
    assert_eq!(c.state()["status"], texts::THINKING);
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    assert_eq!(moves(&c), ["e4", "e5"]);
}

#[test]
fn a_damaged_save_shows_its_text_until_the_game_changes() {
    let dir = Dir::new();
    fs::create_dir_all(&dir.0).unwrap();
    fs::write(dir.0.join("save"), b"garbage").unwrap();
    let mut c = start(&dir);
    assert_eq!(c.state()["status"], texts::YOUR_MOVE);
    assert_eq!(c.state()["notice"], texts::SAVE_DAMAGED_NEW);
    assert!(dir.0.join("save.damaged").exists());
    continue_saved(&mut c);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["notice"], "");
}

#[test]
fn a_failed_save_is_shown_and_play_continues() {
    let dir = Dir::new();
    fs::create_dir_all(&dir.0).unwrap();
    let blocker = dir.0.join("file");
    fs::write(&blocker, b"x").unwrap();
    // The data directory is below a file: no save can be written.
    let mut s = settings(&dir);
    s.data_dir = blocker.join("data");
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["moves"], json!(["e4"]));
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    // The failure is a notice beside the status, not the status itself.
    assert_eq!(c.state()["status"], texts::YOUR_MOVE);
    assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
    // The game goes on.
    mv(&mut c, "g1", "f3");
    assert_eq!(c.game().moves().len(), 3);
}

#[test]
fn a_missing_engine_shows_stopped_and_the_game_can_still_be_played() {
    let dir = Dir::new();
    let mut s = settings(&dir);
    s.engine_path = PathBuf::from("/nonexistent/stockfish");
    s.engine_args = Vec::new();
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    assert_eq!(c.state()["status"], texts::ENGINE_STOPPED);
    assert_eq!(c.state()["engine"], "stopped");
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["moves"], json!(["e4"]));
    assert_eq!(c.state()["status"], texts::ENGINE_STOPPED);
    // Restarting cannot help while there is no engine.
    cmd(&mut c, json!({"cmd": "restartEngine"}));
    assert_eq!(c.state()["engine"], "stopped");
}

#[test]
fn restart_engine_plays_the_move_for_the_current_position() {
    let dir = Dir::new();
    let mut s = settings(&dir);
    let args = std::mem::take(&mut s.engine_args);
    s.engine_args = vec![OsString::from("/nonexistent/engine.sh")];
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    // bash cannot run the script: the engine dies at once.
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.state()["engine"] == "stopped");
    assert_eq!(c.state()["status"], texts::ENGINE_STOPPED);
    // A working engine and a restart: the engine moves for the current position.
    c.settings.engine_args = args;
    cmd(&mut c, json!({"cmd": "restartEngine"}));
    assert_eq!(c.state()["status"], texts::THINKING);
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    assert_eq!(moves(&c), ["e4", "e5"]);
}

#[test]
fn the_legal_moves_use_uci_with_castling_as_the_kings_move_and_every_promotion() {
    let dir = Dir::new();
    let mut c = start(&dir);
    c.game = Game::from_fen(Color::White, 1800, "1n2k2r/P7/8/8/8/8/8/R3K2R w KQk - 0 1").unwrap();
    let legal: Vec<String> = c.state()["legalMoves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect();
    for m in [
        "e1g1", "e1c1", "a7a8q", "a7a8r", "a7a8b", "a7a8n", "a7b8q", "a7b8n",
    ] {
        assert!(legal.contains(&m.to_string()), "{m} missing from {legal:?}");
    }
    assert!(!legal.contains(&"e1h1".to_string()));
    assert!(!legal.contains(&"a7a8".to_string()));
}

#[test]
fn the_promotion_can_be_changed_while_the_engine_thinks() {
    let dir = Dir::new();
    let log = dir.0.with_extension("log");
    let _ = fs::remove_file(&log);
    let mut s = settings(&dir);
    s.engine_args.push(log.clone().into_os_string());
    let mut c = Controller::new(s);
    in_game(&mut c);
    c.game = Game::from_fen(Color::White, 1800, "8/4P2k/8/8/8/8/P7/K7 w - - 0 1").unwrap();
    // The engine finishes its handshake first, so that the first search really starts.
    wait_until(&mut c, |c| c.engine.as_ref().is_some_and(|e| e.ready()));
    mv(&mut c, "e7", "e8");
    // No promotion piece: refused.
    assert!(c.game().moves().is_empty());
    cmd(
        &mut c,
        json!({"cmd": "move", "from": "e7", "to": "e8", "promotion": "q"}),
    );
    assert_eq!(c.state()["moves"], json!(["e8=Q"]));
    cmd(&mut c, json!({"cmd": "promote", "piece": "n"}));
    assert_eq!(c.state()["moves"], json!(["e8=N"]));
    assert_eq!(c.state()["engine"], "thinking");
    // The search restarted: the engine was asked about the queen position, then again about
    // the corrected one (the fake logs the `position` and `go` lines it gets).
    let end = Instant::now() + Duration::from_secs(5);
    let lines = loop {
        c.poll_engine();
        let text = fs::read_to_string(&log).unwrap_or_default();
        let lines: Vec<String> = text.lines().map(String::from).collect();
        if lines.iter().filter(|l| *l == "go movetime 100").count() >= 2 || Instant::now() > end {
            break lines;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = fs::remove_file(&log);
    let positions: Vec<&String> = lines.iter().filter(|l| l.starts_with("position")).collect();
    assert_eq!(positions.len(), 2, "{lines:?}");
    assert!(positions[0].contains("4Q3/"), "{}", positions[0]);
    assert!(positions[1].contains("4N3/"), "{}", positions[1]);
    assert_eq!(lines.iter().filter(|l| l.starts_with("go")).count(), 2);
    assert_eq!(c.state()["engine"], "thinking");
    // A promote of anything else is refused.
    cmd(&mut c, json!({"cmd": "promote", "piece": "k"}));
    assert_eq!(c.state()["moves"], json!(["e8=N"]));
}

#[test]
fn a_new_game_with_a_stopped_engine_starts_a_fresh_one() {
    let dir = Dir::new();
    let mut c = start(&dir);
    c.game.engine_stopped();
    new_game(&mut c, "black", 1320);
    assert_eq!(c.state()["engine"], "thinking");
    wait_until(&mut c, |c| c.game().moves().len() == 1);
}

#[test]
fn check_names_the_square_of_the_king_in_check() {
    let dir = Dir::new();
    let mut c = start(&dir);
    assert_eq!(c.state()["check"], Value::Null);
    for (fen, turn, square) in [
        ("4k3/8/8/8/8/8/4r3/4K3 w - - 0 1", Color::White, "e1"),
        ("4k3/4R3/8/8/8/8/8/4K3 b - - 0 1", Color::Black, "e8"),
        ("R6k/8/6K1/8/8/8/8/8 b - - 0 1", Color::Black, "h8"),
    ] {
        c.game = Game::from_fen(turn, 1800, fen).unwrap();
        assert_eq!(c.state()["check"], json!(square), "{fen}");
    }
    c.game = Game::from_fen(Color::White, 1800, "4k3/8/8/8/8/8/8/4K3 w - - 0 1").unwrap();
    assert_eq!(c.state()["check"], Value::Null);
}

#[test]
fn the_state_has_every_field_of_the_schema() {
    let dir = Dir::new();
    let c = start(&dir);
    let s = c.state();
    let keys: Vec<&str> = s.as_object().unwrap().keys().map(String::as_str).collect();
    for k in [
        "fen",
        "orientation",
        "turn",
        "userColour",
        "legalMoves",
        "moves",
        "lastMove",
        "status",
        "notice",
        "engine",
        "board",
        "boardAvailable",
        "boardWait",
        "mismatchSquares",
        "keepFailed",
        "gameInProgress",
        "promotionCorrection",
        "battery",
        "opponent",
        "players",
        "strength",
        "gameOver",
        "check",
        "screen",
        "view",
        "recentCount",
        "openings",
        "openingsSide",
        "opening",
        "recentUnreadable",
        "recent",
        "analysis",
        "marks",
        "mark",
        "marksView",
        "puzzleMenu",
        "puzzles",
        "lichess",
        "export",
        "exportAvailable",
        "back",
    ] {
        assert!(keys.contains(&k), "missing {k}");
    }
    assert_eq!(keys.len(), 41);
    assert!(!keys.contains(&"dirty"));
}

#[test]
fn the_wait_is_bounded() {
    let dir = Dir::new();
    let c = start(&dir);
    assert!(c.wait() <= MAX_WAIT);
}

#[test]
fn a_failed_save_of_the_last_move_shows_the_game_over_text_and_the_notice() {
    let dir = Dir::new();
    fs::create_dir_all(&dir.0).unwrap();
    let blocker = dir.0.join("file");
    fs::write(&blocker, b"x").unwrap();
    let mut s = settings(&dir);
    s.data_dir = blocker.join("data");
    let mut c = Controller::new(s);
    in_game(&mut c);
    // White to move mates with Ra8.
    c.game = Game::from_fen(Color::White, 1800, "7k/8/6K1/8/8/8/8/R7 w - - 0 1").unwrap();
    mv(&mut c, "a1", "a8");
    let state = c.state();
    assert_eq!(state["status"], texts::CHECKMATE_USER_WINS);
    assert_eq!(
        state["notice"],
        format!(
            "{}{}{}",
            texts::SAVE_FAILED,
            texts::NOTICE_SEPARATOR,
            texts::ARCHIVE_FAILED
        )
    );
    // Resigning another game: the same.
    new_game(&mut c, "white", 1800);
    // The old game cannot be kept either: the user is asked, and starts anyway.
    cmd(&mut c, json!({"cmd": "confirmNewGame"}));
    mv(&mut c, "e2", "e4");
    cmd(&mut c, json!({"cmd": "resign"}));
    assert_eq!(c.state()["status"], texts::RESIGNED);
    assert_eq!(
        c.state()["notice"],
        format!(
            "{}{}{}",
            texts::SAVE_FAILED,
            texts::NOTICE_SEPARATOR,
            texts::ARCHIVE_FAILED
        )
    );
}

#[test]
fn the_notice_goes_away_with_the_next_successful_save() {
    let dir = Dir::new();
    fs::create_dir_all(&dir.0).unwrap();
    let blocker = dir.0.join("file");
    fs::write(&blocker, b"x").unwrap();
    let mut s = settings(&dir);
    s.data_dir = blocker.join("data");
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
    c.settings.data_dir = dir.0.join("fine");
    mv(&mut c, "e7", "e5");
    // (not the user's turn: refused, nothing saved) the notice stays until a save works
    assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
    cmd(&mut c, json!({"cmd": "resign"}));
    assert_eq!(c.state()["notice"], "");
}

#[test]
fn the_movetime_from_the_environment_is_clamped() {
    // Only this test touches the variable.
    for (value, expected) in [("1", 50), ("100", 100), ("999999", 10_000), ("-5", 3000)] {
        std::env::set_var("PAPERCHESS_MOVETIME_MS", value);
        let s = Settings::from_env();
        match value {
            "-5" => assert_eq!(s.movetime_ms, None),
            _ => assert_eq!(s.movetime_ms, Some(expected), "{value}"),
        }
    }
    std::env::remove_var("PAPERCHESS_MOVETIME_MS");
    assert_eq!(Settings::from_env().movetime_ms, None);
}

// ---- 7.4: the backend half of the promotion from the board ----

fn board_move(uci: &str, queen_by_default: bool) -> crate::board::recognition::BoardMove {
    crate::board::recognition::BoardMove {
        uci: uci.into(),
        queen_by_default,
    }
}

const PROMOTION_FEN: &str = "8/P6k/8/8/8/8/4P3/K7 w - - 0 1";

// Spec scenario "Knight placed down"
#[test]
fn a_promotion_from_the_board_with_a_piece_put_down_sets_no_correction() {
    let dir = Dir::new();
    let mut c = start(&dir);
    c.game = Game::from_fen(Color::White, 1800, PROMOTION_FEN).unwrap();
    assert!(c.board_move(&board_move("a7a8n", false)));
    let s = c.state();
    assert_eq!(s["moves"], json!(["a8=N"]));
    assert_eq!(s["promotionCorrection"], Value::Null);
    assert_eq!(s["status"], texts::THINKING);
}

// Spec scenario "Pawn left on the last rank"
#[test]
fn a_pawn_left_on_the_last_rank_plays_a_queen_and_offers_the_correction() {
    let dir = Dir::new();
    let mut c = start(&dir);
    c.game = Game::from_fen(Color::White, 1800, PROMOTION_FEN).unwrap();
    assert!(c.board_move(&board_move("a7a8q", true)));
    let s = c.state();
    assert_eq!(s["moves"], json!(["a8=Q"]));
    assert_eq!(
        s["promotionCorrection"],
        json!({"square": "a8", "piece": "q"})
    );
    assert_eq!(s["status"], texts::PROMOTED_TO_QUEEN);
    assert_eq!(s["engine"], "thinking");
}

// Spec scenario "Correcting the promotion on screen" (backend half)
#[test]
fn correcting_the_queen_replaces_the_move_and_restarts_the_search() {
    let dir = Dir::new();
    let log = dir.0.with_extension("log2");
    let _ = fs::remove_file(&log);
    let mut s = settings(&dir);
    s.engine_args.push(log.clone().into_os_string());
    let mut c = Controller::new(s);
    in_game(&mut c);
    c.game = Game::from_fen(Color::White, 1800, PROMOTION_FEN).unwrap();
    wait_until(&mut c, |c| c.engine.as_ref().is_some_and(|e| e.ready()));
    assert!(c.board_move(&board_move("a7a8q", true)));
    cmd(&mut c, json!({"cmd": "promote", "piece": "n"}));
    let s = c.state();
    assert_eq!(s["moves"], json!(["a8=N"]));
    assert_eq!(s["promotionCorrection"], Value::Null);
    assert_ne!(s["status"], texts::PROMOTED_TO_QUEEN);
    // The engine was asked again, about the corrected position.
    let end = Instant::now() + Duration::from_secs(5);
    let positions = loop {
        c.poll_engine();
        let text = fs::read_to_string(&log).unwrap_or_default();
        let positions: Vec<String> = text
            .lines()
            .filter(|l| l.starts_with("position"))
            .map(String::from)
            .collect();
        if positions.len() >= 2 || Instant::now() > end {
            break positions;
        }
        std::thread::sleep(Duration::from_millis(20));
    };
    let _ = fs::remove_file(&log);
    assert_eq!(positions.len(), 2, "{positions:?}");
    assert!(positions[0].contains("Q7/") && positions[1].contains("N7/"));
}

#[test]
fn the_correction_ends_when_the_engine_replies() {
    let dir = Dir::new();
    let mut c = start(&dir);
    c.game = Game::from_fen(Color::White, 1800, PROMOTION_FEN).unwrap();
    c.board_move(&board_move("a7a8q", true));
    assert!(c.state()["promotionCorrection"].is_object());
    // The fake engine does not know this position: it never answers; take the reply by hand.
    let token = c.game.pending_reply().unwrap();
    c.game.engine_move_uci(token, "h7g6").unwrap();
    c.changed();
    assert_eq!(c.state()["promotionCorrection"], Value::Null);
    // Too late to correct.
    cmd(&mut c, json!({"cmd": "promote", "piece": "n"}));
    assert_eq!(c.game().moves()[0], "a8=Q");
}

#[test]
fn a_move_the_game_refuses_changes_nothing() {
    let dir = Dir::new();
    let mut c = start(&dir);
    let before = c.state();
    assert!(!c.board_move(&board_move("e2e5", false)));
    assert!(!c.board_move(&board_move("zz", false)));
    assert_eq!(c.state(), before);
}

// ---- review N2: board moves are refused when the game does not want them ----

#[test]
fn a_board_move_while_the_engine_is_thinking_is_refused() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["engine"], "thinking");
    let before = c.state();
    // Black's move: it is the engine's turn.
    assert!(!c.board_move(&board_move("d7d5", false)));
    assert!(!c.board_move(&board_move("e4e5", false)));
    assert_eq!(c.state(), before);
}

#[test]
fn a_board_move_after_the_game_is_over_is_refused() {
    let dir = Dir::new();
    let mut c = start(&dir);
    c.game = Game::from_fen(Color::White, 1800, "7k/8/6K1/8/8/8/8/R7 w - - 0 1").unwrap();
    assert!(c.board_move(&board_move("a1a8", false)));
    assert_eq!(c.state()["status"], texts::CHECKMATE_USER_WINS);
    let before = c.state();
    assert!(!c.board_move(&board_move("g6g7", false)));
    assert_eq!(c.state(), before);
}

// ---- the board connection (tasks 8.1–8.3) ----

#[test]
fn the_opponent_line_stays_after_the_game_ended() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "black", 2100);
    assert_eq!(c.state()["gameOver"], false);
    cmd(&mut c, json!({"cmd": "resign"}));
    let s = c.state();
    assert_eq!(s["gameOver"], true);
    assert_eq!(s["opponent"], "Stockfish · 2100 · You play Black");
    assert_eq!(s["status"], texts::RESIGNED);
}

// Spec scenario "The user's turn by touch"
#[test]
fn the_status_names_the_users_turn_when_no_board_is_connected() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    assert_eq!(c.state()["status"], "Your move");
    assert_eq!(c.state()["notice"], "");
}

// Spec scenario "Three messages at once"
#[test]
fn only_two_of_three_notices_are_shown() {
    let dir = Dir::new();
    fs::create_dir_all(&dir.0).unwrap();
    let mut s = settings(&dir);
    fs::remove_file(dir.0.join("role")).unwrap();
    s.data_dir = dir.0.join("not-a-dir");
    fs::write(&s.data_dir, "x").unwrap();
    let mut c = Controller::with_opener(s, Box::new(crate::board::device::FakeOpener::new()));
    new_game(&mut c, "white", 1800);
    c.board_notice = Some(texts::BOARD_DISCONNECTED);
    mv(&mut c, "e2", "e4");
    // The move on the screen clears the board's text; put it back as the unplugged board's.
    c.board_notice = Some(texts::BOARD_DISCONNECTED);
    assert_eq!(
        c.state()["notice"],
        "The game could not be saved. Play continues.  ·  The USB port could not be switched."
    );
}

// Spec scenario "Damaged save texts": in the notice line, the status keeps the turn.
#[test]
fn a_damaged_save_goes_to_the_notice_line_with_either_text() {
    let dir = Dir::new();
    fs::create_dir_all(&dir.0).unwrap();
    fs::write(dir.0.join("save"), b"garbage").unwrap();
    let c = start(&dir);
    assert_eq!(
        c.state()["notice"],
        "The saved game could not be read. Started a new game."
    );
    assert_eq!(c.state()["status"], "Your move");
}

mod board_link {
    use super::*;
    use crate::board::device::{FakeDevice, FakeOpener, FakeState, Step};
    use std::sync::{Arc, Mutex};

    fn started(dir: &Dir, opener: FakeOpener) -> Controller {
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(dir.0.join("role"), "host").unwrap();
        Controller::with_opener(settings(dir), Box::new(opener))
    }

    fn role(dir: &Dir) -> String {
        fs::read_to_string(dir.0.join("role")).unwrap()
    }

    fn opener_with_board() -> (FakeOpener, Arc<Mutex<FakeState>>) {
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        (opener, state)
    }

    // Spec scenario "Start after a crash"
    #[test]
    fn the_port_is_gadget_before_the_first_command() {
        let dir = Dir::new();
        let c = started(&dir, FakeOpener::new());
        assert_eq!(role(&dir), "gadget");
        assert_eq!(c.state()["board"], "disconnected");
        assert_eq!(c.status_text(), texts::YOUR_MOVE);
        assert_eq!(
            c.state()["notice"],
            "",
            "never asked for: no word about the board"
        );
    }

    // Spec scenario "User connects the board" (the status text)
    #[test]
    fn connect_board_writes_host_and_shows_connecting_until_positions_arrive() {
        let dir = Dir::new();
        let (opener, state) = opener_with_board();
        let mut c = started(&dir, opener);
        connect_board(&mut c);
        assert_eq!(role(&dir), "host");
        assert_eq!(c.state()["board"], "connecting");
        assert_eq!(c.state()["notice"], texts::BOARD_CONNECTING);
        assert_eq!(c.status_text(), texts::YOUR_MOVE);
        assert!(!c.poll_board(), "opened, no position yet");
        assert_eq!(c.state()["notice"], texts::BOARD_CONNECTING);
        state.lock().unwrap().reports.push_back(a_report());
        assert!(c.poll_board());
        assert_eq!(c.state()["board"], "connected");
        assert_eq!(c.state()["notice"], "");
    }

    #[test]
    fn disconnect_board_releases_the_device_and_writes_gadget() {
        let dir = Dir::new();
        let (opener, state) = opener_with_board();
        let mut c = started(&dir, opener);
        connect_board(&mut c);
        c.poll_board();
        cmd(&mut c, json!({"cmd": "disconnectBoard"}));
        assert_eq!(role(&dir), "gadget");
        assert!(state.lock().unwrap().closed);
        assert_eq!(c.state()["board"], "disconnected");
        assert_eq!(c.state()["notice"], "", "the user asked for it");
    }

    // Spec scenario "Board unplugged": the game goes on by touch.
    #[test]
    fn a_board_unplugged_mid_game_leaves_gadget_the_text_and_a_playable_game() {
        let dir = Dir::new();
        let (opener, state) = opener_with_board();
        let mut c = started(&dir, opener);
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        state.lock().unwrap().reports.push_back(a_report());
        c.poll_board();
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() >= 2);
        let before = c.game().fen();
        state.lock().unwrap().fail_next_read = Some(Step::Reap);
        assert!(c.poll_board());
        assert_eq!(role(&dir), "gadget");
        assert_eq!(c.status_text(), texts::YOUR_MOVE);
        assert_eq!(c.state()["notice"], texts::BOARD_DISCONNECTED);
        assert_eq!(c.game().fen(), before, "the game is untouched");
        mv(&mut c, "g1", "f3");
        assert_eq!(c.game().moves().len(), 3, "still playable by touch");
    }

    #[test]
    fn a_board_that_does_not_appear_in_time_ends_in_gadget_and_the_text() {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(dir.0.join("role"), "host").unwrap();
        let mut s = settings(&dir);
        s.board_wait = Duration::from_millis(50);
        let mut c = Controller::with_opener(s, Box::new(FakeOpener::new()));
        connect_board(&mut c);
        assert_eq!(role(&dir), "host");
        std::thread::sleep(Duration::from_millis(80));
        assert!(c.poll_board());
        assert_eq!(role(&dir), "gadget");
        assert_eq!(c.state()["notice"], texts::BOARD_NOT_FOUND);
    }

    #[test]
    fn a_role_file_that_cannot_be_written_does_not_stop_the_app() {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        // A role "file" that cannot be written: a folder.
        let s = settings(&dir);
        fs::remove_file(dir.0.join("role")).unwrap();
        fs::create_dir(dir.0.join("role")).unwrap();
        let mut c = Controller::with_opener(s, Box::new(FakeOpener::new()));
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        assert_eq!(c.status_text(), texts::YOUR_MOVE);
        assert_eq!(
            c.state()["notice"],
            texts::USB_NOT_SWITCHED,
            "the start write failed too"
        );
        assert_eq!(c.state()["board"], "disconnected");
        mv(&mut c, "e2", "e4");
        assert_eq!(c.game().moves().len(), 1);
    }

    #[test]
    fn both_notices_are_shown_joined() {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        // A role that cannot be written (a folder), and a data folder that is a file.
        let mut s = settings(&dir);
        fs::remove_file(dir.0.join("role")).unwrap();
        fs::create_dir(dir.0.join("role")).unwrap();
        s.data_dir = dir.0.join("role-is-not-a-dir");
        fs::write(&s.data_dir, "x").unwrap();
        let mut c = Controller::with_opener(s, Box::new(FakeOpener::new()));
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        assert_eq!(
            c.state()["notice"],
            format!("{}  ·  {}", texts::SAVE_FAILED, texts::USB_NOT_SWITCHED)
        );
    }

    #[test]
    fn thinking_wins_over_connecting_in_the_status() {
        let dir = Dir::new();
        let mut c = started(&dir, FakeOpener::new());
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        mv(&mut c, "e2", "e4");
        assert_eq!(c.status_text(), texts::THINKING);
    }

    // The one exit path: gadget, the device released, the engine killed, the game saved.
    #[test]
    fn shutdown_writes_gadget_releases_the_board_kills_the_engine_and_saves() {
        let dir = Dir::new();
        let (opener, state) = opener_with_board();
        let mut c = started(&dir, opener);
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        c.poll_board();
        mv(&mut c, "e2", "e4");
        c.shutdown();
        assert_eq!(role(&dir), "gadget");
        assert!(state.lock().unwrap().closed);
        assert!(c.engine.is_none());
        c.shutdown(); // again: nothing breaks
        let saved = crate::save::load(&dir.0);
        assert!(matches!(saved, Loaded::Restored { .. }));
    }
}

/// A report that decodes as a position.
fn a_report() -> Vec<u8> {
    use crate::board::position::{board_from_placement, encode_report};
    encode_report(&board_from_placement("8/8/8/8/8/8/8/K6k").unwrap()).to_vec()
}

// ---- the board plays: tasks 8.4 and 8.6 (a fake device, recorded positions) ----

mod board_play {
    use super::*;
    use crate::board::device::{FakeDevice, FakeOpener, FakeState, Step};
    use crate::board::position::{board_from_placement, encode_leds, encode_report, START_SENDING};
    use std::sync::{Arc, Mutex};

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
    const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR";
    const AFTER_E5: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR";

    struct Play {
        c: Controller,
        device: Arc<Mutex<FakeState>>,
        dir: Dir,
    }

    impl Play {
        /// A new game as white, the board connected and showing the start position.
        fn new() -> Play {
            let dir = Dir::new();
            let (device, state) = FakeDevice::new();
            let mut opener = FakeOpener::new();
            opener.devices.push_back(device);
            fs::create_dir_all(&dir.0).unwrap();
            let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
            new_game(&mut c, "white", 1800);
            connect_board(&mut c);
            let mut p = Play {
                c,
                device: state,
                dir,
            };
            p.show(START, 3);
            assert_eq!(p.c.state()["board"], "connected");
            p
        }

        /// The board reports `placement` `n` times.
        fn show(&mut self, placement: &str, n: usize) {
            let report = encode_report(&board_from_placement(placement).unwrap()).to_vec();
            for _ in 0..n {
                self.device
                    .lock()
                    .unwrap()
                    .reports
                    .push_back(report.clone());
                self.c.poll_board();
            }
        }

        fn written(&self) -> Vec<Vec<u8>> {
            self.device.lock().unwrap().written.clone()
        }

        fn last_written(&self) -> Vec<u8> {
            self.written().last().cloned().unwrap()
        }

        fn state(&self) -> Value {
            self.c.state()
        }

        fn engine_replied(&mut self) {
            wait_until(&mut self.c, |c| c.game().moves().len() >= 2);
        }
    }

    fn leds(squares: &[&str]) -> Vec<u8> {
        let squares: Vec<shakmaty::Square> = squares.iter().map(|s| s.parse().unwrap()).collect();
        encode_leds(&squares).to_vec()
    }

    // Spec scenario "Simple move on the board", end to end, and the lights
    #[test]
    fn a_board_move_is_played_the_engine_replies_and_the_lights_follow_it() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        assert_eq!(p.c.game().moves(), ["e4"]);
        assert_eq!(p.state()["engine"], "thinking");
        // The save has the move: the game is never lost.
        assert!(matches!(
            crate::save::load(&p.dir.0),
            Loaded::Restored { .. }
        ));
        p.engine_replied();
        // Spec scenario "Lights stay until the reply is played"
        assert_eq!(p.last_written(), leds(&["e7", "e5"]));
        assert_eq!(p.state()["boardWait"], "makeMove");
        // Spec scenario "Old position with lights is not a mismatch"
        p.show(AFTER_E4, 40);
        assert_eq!(p.state()["status"], "Make Stockfish's move on the board");
        assert_eq!(p.state()["boardWait"], "makeMove");
        assert_eq!(p.state()["mismatchSquares"], json!([]));
        assert_eq!(p.last_written(), leds(&["e7", "e5"]), "still lit");
        // Spec scenario "Lights cleared on board change"
        p.show(AFTER_E5, 3);
        assert_eq!(p.last_written(), leds(&[]));
        assert_eq!(p.state()["boardWait"], "none");
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        // And the next move of the user is read from the new position.
        p.show("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R", 3);
        assert_eq!(p.c.game().moves(), ["e4", "e5", "Nf3"]);
    }

    #[test]
    fn the_events_go_to_the_frontend() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.engine_replied();
        let events = p.c.take_events();
        assert_eq!(events[0], json!({"event": "boardMoved", "move": "e4"}));
        assert_eq!(events[1], json!({"event": "engineMoved", "move": "e5"}));
        assert!(p.c.take_events().is_empty(), "taken once");
        cmd(&mut p.c, json!({"cmd": "resign"}));
        assert_eq!(
            p.c.take_events(),
            [json!({"event": "gameOver", "text": "You resigned — Stockfish wins."})]
        );
    }

    // Spec scenario "Board move while the engine thinks"
    #[test]
    fn a_board_move_while_the_engine_thinks_is_not_played() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        assert_eq!(
            p.state()["engine"],
            "thinking",
            "the reply is not collected yet"
        );
        // The user moves again on the board before the reply.
        p.show("rnbqkbnr/pppppppp/8/8/4P3/5N2/PPPP1PPP/RNBQKB1R", 12);
        assert_eq!(p.c.game().moves(), ["e4"], "not played from the board");
        p.engine_replied();
        assert_eq!(p.c.game().moves().len(), 2);
    }

    // Spec scenario "Illegal position on the board" and "User fixes the board by hand"
    #[test]
    fn a_position_no_move_explains_is_a_mismatch_and_fixing_it_clears_the_text() {
        let mut p = Play::new();
        p.show("rnbqkbnr/pppppppp/8/8/8/4P3/PPPP1P1P/RNBQKBNR", 10); // e2 and g2 pawns moved
        let s = p.state();
        assert_eq!(s["boardWait"], "mismatch");
        assert_eq!(s["mismatchSquares"], json!(["e2", "g2", "e3"]));
        assert_eq!(
            s["status"],
            "Board and game do not match: e2, g2, e3. Move the pieces to match, or play on the screen."
        );
        assert!(p.c.game().moves().is_empty(), "the game is unchanged");
        p.show(START, 3);
        assert_eq!(p.state()["boardWait"], "none");
    }

    // Spec scenario "Connect mid-game with a different position"
    #[test]
    fn a_board_connected_mid_game_with_another_position_shows_the_mismatch_only() {
        let dir = Dir::new();
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        fs::create_dir_all(&dir.0).unwrap();
        let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() >= 2);
        let fen = c.game().fen();
        connect_board(&mut c);
        // The board shows the start position, which a legal move of the game does not explain
        // from here... and which would explain "e4" if it were read: it must not be.
        let report = encode_report(&board_from_placement(START).unwrap()).to_vec();
        for _ in 0..12 {
            state.lock().unwrap().reports.push_back(report.clone());
            c.poll_board();
        }
        assert_eq!(c.state()["boardWait"], "mismatch");
        assert_eq!(c.game().fen(), fen, "the game is unchanged");
        assert_eq!(c.game().moves().len(), 2);
    }

    // Spec scenario "Take back with the board connected" (the lights half, and no replay)
    #[test]
    fn a_take_back_clears_the_lights_and_the_old_board_is_a_mismatch_never_replayed() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.engine_replied();
        assert_eq!(p.last_written(), leds(&["e7", "e5"]));
        cmd(&mut p.c, json!({"cmd": "takeBack"}));
        assert_eq!(p.last_written(), leds(&[]), "the lights are out");
        assert!(p.c.game().moves().is_empty());
        // The board still shows the position after e4.
        p.show(AFTER_E4, 12);
        assert_eq!(p.state()["boardWait"], "mismatch");
        assert!(p.c.game().moves().is_empty(), "never replayed");
        p.show(START, 3);
        assert_eq!(p.state()["boardWait"], "none");
    }

    #[test]
    fn a_new_game_a_resignation_and_a_disconnect_put_the_lights_out() {
        for how in ["newGame", "resign", "disconnectBoard"] {
            let mut p = Play::new();
            p.show(AFTER_E4, 3);
            p.engine_replied();
            assert_eq!(p.last_written(), leds(&["e7", "e5"]), "{how}");
            let command = match how {
                "newGame" => json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
                other => json!({ "cmd": other }),
            };
            cmd(&mut p.c, command);
            assert_eq!(p.last_written(), leds(&[]), "{how}");
            assert_eq!(p.state()["boardWait"], "none", "{how}");
        }
    }

    #[test]
    fn a_disconnect_closes_the_device_and_writes_gadget() {
        let mut p = Play::new();
        cmd(&mut p.c, json!({"cmd": "disconnectBoard"}));
        assert!(p.device.lock().unwrap().closed);
        assert_eq!(fs::read_to_string(p.dir.0.join("role")).unwrap(), "gadget");
        assert_eq!(p.state()["board"], "disconnected");
        assert_eq!(p.state()["notice"], "", "the user asked for it");
    }

    // Touch play at every moment
    #[test]
    fn a_touch_move_with_the_board_connected_works_and_the_board_then_differs() {
        let mut p = Play::new();
        mv(&mut p.c, "e2", "e4");
        assert_eq!(p.c.game().moves(), ["e4"]);
        wait_until(&mut p.c, |c| c.game().moves().len() >= 2);
        // The board still shows the start position.
        p.show(START, 12);
        assert_eq!(p.state()["boardWait"], "mismatch");
        // Moving the pieces to the game's position clears it.
        p.show(AFTER_E5, 3);
        assert_eq!(p.state()["boardWait"], "none");
        assert_eq!(p.c.game().moves().len(), 2);
    }

    // Spec scenario "Board unplugged", mid-game: the device fails, touch play goes on
    #[test]
    fn the_cable_pulled_mid_game_leaves_gadget_the_text_and_touch_play() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.engine_replied();
        assert_eq!(p.state()["boardWait"], "makeMove");
        p.device.lock().unwrap().fail_next_read = Some(Step::Reap);
        assert!(p.c.poll_board());
        let s = p.state();
        assert_eq!(s["board"], "disconnected");
        assert_eq!(s["boardWait"], "none");
        assert_eq!(s["notice"], texts::BOARD_DISCONNECTED);
        assert_eq!(fs::read_to_string(p.dir.0.join("role")).unwrap(), "gadget");
        mv(&mut p.c, "g1", "f3");
        assert_eq!(p.c.game().moves().len(), 3, "the touch move still works");
    }

    #[test]
    fn a_failing_light_write_is_a_disconnect_and_the_game_goes_on() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.device.lock().unwrap().fail_next_write = Some(Step::Write);
        p.engine_replied();
        assert_eq!(p.state()["board"], "disconnected");
        assert_eq!(fs::read_to_string(p.dir.0.join("role")).unwrap(), "gadget");
        assert_eq!(p.c.game().moves().len(), 2);
        mv(&mut p.c, "g1", "f3");
        assert_eq!(p.c.game().moves().len(), 3);
    }

    #[test]
    fn the_start_message_was_sent_and_the_battery_is_in_the_state() {
        let mut p = Play::new();
        assert_eq!(p.written()[0], START_SENDING.to_vec());
        assert_eq!(p.state()["battery"], Value::Null);
        p.device
            .lock()
            .unwrap()
            .reports
            .push_back(vec![0x2a, 0x02, 0x80 | 90, 0]);
        p.c.poll_board();
        assert_eq!(
            p.state()["battery"],
            json!({"percent": 90, "charging": true})
        );
    }

    // Spec scenario "Pawn left on the last rank" through the controller
    #[test]
    fn a_pawn_left_on_the_last_rank_is_a_queen_and_the_status_says_so() {
        let dir = Dir::new();
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        fs::create_dir_all(&dir.0).unwrap();
        let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
        c.game = Game::from_fen(Color::White, 1800, "1n2k3/P6p/8/8/8/8/8/4K3 w - - 0 1").unwrap();
        connect_board(&mut c);
        cmd(&mut c, json!({"cmd": "continueGame"}));
        let report = |p: &str| encode_report(&board_from_placement(p).unwrap()).to_vec();
        for _ in 0..3 {
            state
                .lock()
                .unwrap()
                .reports
                .push_back(report("1n2k3/P6p/8/8/8/8/8/4K3"));
            c.poll_board();
        }
        for _ in 0..3 {
            state
                .lock()
                .unwrap()
                .reports
                .push_back(report("Pn2k3/7p/8/8/8/8/8/4K3"));
            c.poll_board();
        }
        assert_eq!(c.game().moves(), ["a8=Q"]);
        assert_eq!(c.state()["status"], texts::PROMOTED_TO_QUEEN);
        assert_eq!(c.state()["promotionCorrection"]["piece"], "q");
    }

    // Spec scenario "Board connected, the user's turn"
    #[test]
    fn a_connected_board_in_sync_on_the_users_turn_says_so() {
        let mut p = Play::new();
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        // Not while the engine thinks, nor on a mismatch, nor when the game is over.
        p.show(AFTER_E4, 3);
        assert_eq!(p.state()["status"], texts::THINKING);
        p.engine_replied();
        assert_eq!(p.state()["status"], texts::MAKE_ENGINE_MOVE);
        p.show(START, 12);
        assert!(p.state()["status"]
            .as_str()
            .unwrap()
            .starts_with("Board and game do not match"));
        cmd(&mut p.c, json!({"cmd": "resign"}));
        assert_eq!(p.state()["status"], texts::RESIGNED);
    }

    // The order of the events: the move, then the end of the game it caused, once.
    #[test]
    fn the_game_over_event_comes_after_the_move_and_only_once() {
        let dir = Dir::new();
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        fs::create_dir_all(&dir.0).unwrap();
        let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
        c.game = Game::from_fen(Color::White, 1800, "7k/8/6K1/8/8/8/8/R7 w - - 0 1").unwrap();
        connect_board(&mut c);
        cmd(&mut c, json!({"cmd": "continueGame"}));
        let report = |p: &str| encode_report(&board_from_placement(p).unwrap()).to_vec();
        for p in ["7k/8/6K1/8/8/8/8/R7", "R6k/8/6K1/8/8/8/8/8"] {
            for _ in 0..3 {
                state.lock().unwrap().reports.push_back(report(p));
                c.poll_board();
            }
        }
        let events = c.take_events();
        assert_eq!(events.len(), 2, "{events:?}");
        assert_eq!(events[0], json!({"event": "boardMoved", "move": "Ra8#"}));
        assert_eq!(events[1]["event"], "gameOver");
        c.changed();
        assert!(c.take_events().is_empty(), "once per game");
        new_game(&mut c, "white", 1800);
        c.game = Game::from_fen(Color::White, 1800, "7k/8/6K1/8/8/8/8/R7 w - - 0 1").unwrap();
        mv(&mut c, "a1", "a8");
        assert_eq!(c.take_events().len(), 1, "a new game can end again");
    }

    // Spec scenario "Piece held above the board": the screen does not change at all.
    #[test]
    fn a_piece_in_the_air_changes_nothing_in_the_state() {
        let mut p = Play::new();
        let before = p.state();
        assert_eq!(before["status"], texts::YOUR_MOVE_ON_BOARD);
        for n in 0..30 {
            p.show("rnbqkbnr/pppppppp/8/8/8/8/PPPP1PPP/RNBQKBNR", 1);
            assert_eq!(p.state(), before, "report {n} of the lifted piece");
        }
        // Two pieces lifted, too.
        for n in 0..30 {
            p.show("rnbqkbnr/pppppppp/8/8/8/8/PPPP1P1P/RNBQKBNR", 1);
            assert_eq!(p.state(), before, "report {n} of two lifted pieces");
        }
        p.show(AFTER_E4, 3);
        assert_eq!(p.c.game().moves(), ["e4"], "and the move is still read");
    }

    // The your-move text needs a board that has matched the game.
    #[test]
    fn the_your_move_text_waits_for_the_board_to_match_the_game() {
        let dir = Dir::new();
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        fs::create_dir_all(&dir.0).unwrap();
        let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        let mut p = Play {
            c,
            device: state,
            dir,
        };
        // Connected, no position read yet.
        assert_ne!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        p.show(START, 1);
        assert_ne!(
            p.state()["status"],
            texts::YOUR_MOVE_ON_BOARD,
            "one report is not a match"
        );
        p.show(START, 3);
        assert_eq!(p.state()["board"], "connected");
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        for _ in 0..30 {
            p.show("rnbqkbnr/pppppppp/8/8/8/8/PPPP1PPP/RNBQKBNR", 1);
            assert_eq!(
                p.state()["status"],
                texts::YOUR_MOVE_ON_BOARD,
                "a piece in the air"
            );
        }
    }

    #[test]
    fn after_a_take_back_with_the_board_in_the_old_position_the_text_does_not_show() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.engine_replied();
        p.show(AFTER_E5, 3);
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        cmd(&mut p.c, json!({"cmd": "takeBack"}));
        // The board still shows the old position: no your-move text, a few reports or many.
        assert_ne!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        p.show(AFTER_E5, 1);
        assert_ne!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        // The user puts the pieces back: the text returns.
        p.show(START, 3);
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
    }

    // Spec scenario "A board that has not matched the game yet"
    #[test]
    fn a_board_that_has_not_matched_yet_leaves_the_short_text() {
        let dir = Dir::new();
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        assert_eq!(c.state()["status"], texts::YOUR_MOVE);
        let report = encode_report(&board_from_placement(START).unwrap()).to_vec();
        state.lock().unwrap().reports.push_back(report);
        c.poll_board();
        assert_eq!(c.state()["board"], "connected");
        assert_eq!(c.state()["status"], texts::YOUR_MOVE, "not matched yet");
        assert_eq!(c.state()["notice"], "");
    }

    // Spec scenario "Board disconnected": gone after a touch move.
    #[test]
    fn the_unplugged_text_goes_with_the_next_touch_move() {
        let mut p = Play::new();
        p.device.lock().unwrap().fail_next_read = Some(Step::Reap);
        p.c.poll_board();
        assert_eq!(p.state()["notice"], texts::BOARD_DISCONNECTED);
        assert_eq!(p.state()["status"], texts::YOUR_MOVE);
        mv(&mut p.c, "e2", "e4");
        assert_eq!(p.state()["notice"], "");
    }

    // Spec scenario "Board disconnected": still there after an engine reply.
    #[test]
    fn the_unplugged_text_stays_after_the_engines_reply() {
        let mut p = Play::new();
        mv(&mut p.c, "e2", "e4");
        p.device.lock().unwrap().fail_next_read = Some(Step::Reap);
        p.c.poll_board();
        assert_eq!(p.state()["notice"], texts::BOARD_DISCONNECTED);
        p.engine_replied();
        assert_eq!(p.state()["notice"], texts::BOARD_DISCONNECTED);
        assert_eq!(p.state()["status"], texts::YOUR_MOVE);
    }

    // Spec scenario "Board disconnected": also after a failing light write.
    #[test]
    fn a_failing_light_write_leaves_the_text_too() {
        let mut p = Play::new();
        mv(&mut p.c, "e2", "e4");
        p.device.lock().unwrap().fail_next_write = Some(Step::Reap);
        p.engine_replied();
        assert_eq!(p.state()["board"], "disconnected");
        assert_eq!(p.state()["notice"], texts::BOARD_DISCONNECTED);
        assert_eq!(fs::read_to_string(p.dir.0.join("role")).unwrap(), "gadget");
    }

    // A new game, connecting and disconnecting clear the text too.
    #[test]
    fn the_unplugged_text_goes_with_a_new_game_and_with_connect_and_disconnect() {
        for command in [
            json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
            json!({"cmd": "connectBoard"}),
            json!({"cmd": "disconnectBoard"}),
        ] {
            let mut p = Play::new();
            p.device.lock().unwrap().fail_next_read = Some(Step::Reap);
            p.c.poll_board();
            assert_eq!(p.state()["notice"], texts::BOARD_DISCONNECTED);
            cmd(&mut p.c, command.clone());
            assert!(
                p.state()["notice"] != texts::BOARD_DISCONNECTED,
                "{command} keeps the text"
            );
        }
    }

    // ---- the board while the menu is open: start-menu task 3.2 ----

    const AFTER_NF3: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R";

    /// A game with e4 e5 played on the board, then the menu.
    fn in_the_menu() -> Play {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.engine_replied();
        p.show(AFTER_E5, 3);
        cmd(&mut p.c, json!({"cmd": "back"}));
        assert_eq!(p.state()["screen"], "play");
        p
    }

    // Spec scenarios "Setting up the pieces in the menu" and "Continue with a different board"
    #[test]
    fn pieces_set_up_in_the_menu_are_no_move_and_continue_shows_the_mismatch() {
        let mut p = in_the_menu();
        p.show(AFTER_NF3, 50); // a legal move of the game, for five seconds
        assert_eq!(p.c.game().moves(), ["e4", "e5"]);
        assert_eq!(p.state()["board"], "connected", "the board stays connected");
        assert!(matches!(
            crate::save::load(&p.dir.0),
            Loaded::Restored { game, .. } if game.moves() == vec!["e4", "e5"]
        ));
        cmd(&mut p.c, json!({"cmd": "continueGame"}));
        p.show(AFTER_NF3, 12);
        assert_eq!(p.c.game().moves(), ["e4", "e5"], "the move is not played");
        assert!(p.state()["status"]
            .as_str()
            .unwrap()
            .starts_with("Board and game do not match"));
    }

    #[test]
    fn continuing_with_the_board_as_it_was_reads_moves_after_one_match() {
        let mut p = in_the_menu();
        cmd(&mut p.c, json!({"cmd": "continueGame"}));
        p.show(AFTER_E5, 3);
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        p.show(AFTER_NF3, 3);
        assert_eq!(p.c.game().moves(), ["e4", "e5", "Nf3"]);
    }

    // Spec scenario "Board moves are ignored" of opening-library
    #[test]
    fn board_moves_are_ignored_while_the_catalogue_is_open() {
        let mut p = in_the_menu();
        open_openings(&mut p.c);
        p.show(AFTER_NF3, 50);
        assert_eq!(p.c.game().moves(), ["e4", "e5"]);
        cmd(
            &mut p.c,
            json!({"cmd": "openOpening", "id": "italian-game"}),
        );
        p.show(AFTER_NF3, 50);
        assert_eq!(p.c.game().moves(), ["e4", "e5"]);
        assert_eq!(p.state()["screen"], "opening");
        assert_eq!(p.state()["board"], "connected", "the board stays connected");
        continue_saved(&mut p.c);
        p.show(AFTER_NF3, 12);
        assert_eq!(p.c.game().moves(), ["e4", "e5"], "the usual mismatch rules");
        assert!(p.state()["status"]
            .as_str()
            .unwrap()
            .starts_with("Board and game do not match"));
    }

    // Spec scenario "Start with the pieces set up"
    #[test]
    fn start_with_the_pieces_set_up_reads_the_next_board_move() {
        let mut p = in_the_menu();
        p.show(START, 3);
        new_game(&mut p.c, "white", 1800);
        assert_eq!(p.state()["screen"], "offline");
        p.show(START, 3);
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
        p.show(AFTER_E4, 3);
        assert_eq!(p.c.game().moves(), ["e4"]);
    }

    // Spec scenario "Stockfish replied while the menu was open"
    #[test]
    fn stockfish_replying_in_the_menu_is_lit_and_made_on_the_board_after_continue() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        cmd(&mut p.c, json!({"cmd": "back"}));
        p.engine_replied();
        assert_eq!(p.last_written(), leds(&["e7", "e5"]));
        cmd(&mut p.c, json!({"cmd": "continueGame"}));
        p.show(AFTER_E4, 5);
        assert_eq!(p.state()["status"], texts::MAKE_ENGINE_MOVE);
        assert_eq!(p.last_written(), leds(&["e7", "e5"]), "still lit");
        p.show(AFTER_E5, 3);
        assert_eq!(p.last_written(), leds(&[]));
        assert_eq!(p.state()["status"], texts::YOUR_MOVE_ON_BOARD);
    }

    // Spec scenario "Back to the screen"
    #[test]
    fn choosing_the_screen_in_the_menu_disconnects_the_board_and_writes_gadget() {
        let mut p = in_the_menu();
        cmd(&mut p.c, json!({"cmd": "disconnectBoard"}));
        assert_eq!(p.state()["board"], "disconnected");
        assert_eq!(fs::read_to_string(p.dir.0.join("role")).unwrap(), "gadget");
        assert_eq!(p.state()["screen"], "play");
    }

    // Spec scenario "Start does not touch the USB port"
    #[test]
    fn the_menu_at_start_leaves_the_port_in_gadget_and_asks_for_no_board() {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(dir.0.join("role"), "host").unwrap();
        let mut c = Controller::with_opener(settings(&dir), Box::new(FakeOpener::new()));
        assert_eq!(c.state()["screen"], "menu");
        assert_eq!(c.state()["board"], "disconnected");
        assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), "gadget");
        new_game(&mut c, "white", 1800);
        assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), "gadget");
    }

    // Spec scenario "The board is not found"
    #[test]
    fn a_board_not_found_from_the_menu_leaves_gadget_the_text_and_both_buttons_working() {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        let mut s = settings(&dir);
        s.board_wait = Duration::from_millis(50);
        let mut c = Controller::with_opener(s, Box::new(FakeOpener::new()));
        connect_board(&mut c);
        assert_eq!(c.state()["board"], "connecting");
        std::thread::sleep(Duration::from_millis(80));
        c.poll_board();
        let s = c.state();
        assert_eq!(s["board"], "disconnected");
        assert_eq!(s["notice"], texts::BOARD_NOT_FOUND);
        assert_eq!(s["screen"], "play");
        assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), "gadget");
        cmd(&mut c, json!({"cmd": "continueGame"}));
        assert_eq!(c.state()["screen"], "offline");
        cmd(&mut c, json!({"cmd": "back"}));
        new_game(&mut c, "black", 1500);
        assert_eq!(c.state()["screen"], "offline");
    }

    // ---- looking back with a board (game-archive, section 5.2) ----

    /// A game with e4 e5 played on the board, the user to move; the board shows it.
    fn two_plies() -> Play {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.engine_replied();
        p.show(AFTER_E5, 3);
        p
    }

    // Spec scenarios "Pieces moved while looking" and "Returning with a different board"
    #[test]
    fn pieces_moved_while_looking_play_nothing_and_close_shows_the_mismatch() {
        let mut p = two_plies();
        cmd(&mut p.c, json!({"cmd": "look", "to": "back"}));
        p.show(AFTER_NF3, 50); // a legal move of the live game, for five seconds
        assert_eq!(p.c.game().moves(), ["e4", "e5"]);
        assert!(matches!(
            crate::save::load(&p.dir.0),
            Loaded::Restored { game, .. } if game.moves() == vec!["e4", "e5"]
        ));
        assert_eq!(p.state()["board"], "connected");
        cmd(&mut p.c, json!({"cmd": "back"}));
        p.show(AFTER_NF3, 12);
        assert_eq!(p.c.game().moves(), ["e4", "e5"], "the move is not played");
        assert_eq!(p.state()["boardWait"], "mismatch");
        assert!(p.state()["status"]
            .as_str()
            .unwrap()
            .starts_with("Board and game do not match"));
    }

    #[test]
    fn a_board_that_still_matches_reads_the_next_move_after_close() {
        let mut p = two_plies();
        cmd(&mut p.c, json!({"cmd": "look", "to": "back"}));
        p.show(AFTER_E5, 5);
        cmd(&mut p.c, json!({"cmd": "look", "to": "end"}));
        p.show(AFTER_E5, 3);
        p.show(AFTER_NF3, 3);
        assert_eq!(p.c.game().moves(), ["e4", "e5", "Nf3"]);
    }

    // Spec scenario "Stockfish's move is lit"
    #[test]
    fn stockfishs_move_stays_lit_while_looking_and_waits_after_close() {
        let mut p = Play::new();
        p.show(AFTER_E4, 3);
        p.engine_replied();
        let lit = p.last_written();
        assert_eq!(lit, leds(&["e7", "e5"]));
        let writes = p.written().len();
        cmd(&mut p.c, json!({"cmd": "look", "to": "back"}));
        p.show(AFTER_E4, 20);
        assert_eq!(p.written().len(), writes, "no light written while looking");
        assert_eq!(p.state()["notice"], texts::WAITING_ENGINE_MOVE);
        assert_eq!(p.state()["status"], "Looking at move 1 of 2");
        cmd(&mut p.c, json!({"cmd": "look", "to": "end"}));
        assert_eq!(p.state()["boardWait"], "makeMove", "still waiting for it");
        p.show(AFTER_E5, 3);
        assert_eq!(p.last_written(), leds(&[]));
    }

    // Spec scenario "Board unplugged while looking"
    #[test]
    fn a_board_unplugged_while_looking_changes_nothing_shown_until_close() {
        let mut p = two_plies();
        cmd(&mut p.c, json!({"cmd": "look", "to": "back"}));
        let before = p.state();
        p.device.lock().unwrap().fail_next_read = Some(Step::Reap);
        assert!(p.c.poll_board());
        let s = p.state();
        assert_eq!(s["board"], "disconnected");
        for key in ["fen", "view", "status", "moves", "legalMoves", "lastMove"] {
            assert_eq!(s[key], before[key], "{key}");
        }
        assert_eq!(s["notice"], texts::WAITING_YOUR_MOVE);
        cmd(&mut p.c, json!({"cmd": "look", "to": "end"}));
        assert_eq!(p.state()["notice"], texts::BOARD_DISCONNECTED);
        assert_eq!(fs::read_to_string(p.dir.0.join("role")).unwrap(), "gadget");
    }
}

#[test]
fn the_engine_of_the_package_is_found_next_to_the_backend_folder() {
    let dir = Dir::new();
    let backend = dir.0.join("backend");
    fs::create_dir_all(&backend).unwrap();
    assert_eq!(packaged_engine(&backend), None, "no engine in the package");
    fs::create_dir_all(dir.0.join("stockfish")).unwrap();
    fs::write(dir.0.join("stockfish/stockfish"), "x").unwrap();
    assert_eq!(
        packaged_engine(&backend),
        Some(dir.0.join("stockfish/stockfish"))
    );
}

// ---- the menu: start-menu section 3 ----

fn screen(c: &Controller) -> Value {
    c.state()["screen"].clone()
}

// menu-navigation: the groups sit under Home, so the tests walk back to Home first.
fn go_home(c: &mut Controller) {
    for _ in 0..8 {
        if screen(c) == "menu" {
            return;
        }
        cmd(c, json!({"cmd": "back"}));
    }
    assert_eq!(screen(c), "menu", "back did not reach Home");
}

fn on_play(c: &mut Controller) {
    if screen(c) != "play" && screen(c) != "offline" {
        go_home(c);
        cmd(c, json!({"cmd": "openPlay"}));
    }
    assert!(
        screen(c) == "play" || screen(c) == "offline",
        "not on Play: {}",
        screen(c)
    );
}

fn connect_board(c: &mut Controller) {
    on_play(c);
    cmd(c, json!({"cmd": "connectBoard"}));
}

/// On the game screen with a fresh game, for tests that set `c.game` by hand afterwards.
fn in_game(c: &mut Controller) {
    if screen(c) != "offline" && screen(c) != "game" {
        new_game(c, "white", 1800);
    }
}

/// Continue the saved game from Home: Play, then `continueGame`.
fn continue_saved(c: &mut Controller) {
    on_play(c);
    cmd(c, json!({"cmd": "continueGame"}));
    assert!(
        screen(c) == "offline" || screen(c) == "game",
        "not in the game: {}",
        screen(c)
    );
}

fn open_games(c: &mut Controller) {
    go_home(c);
    cmd(c, json!({"cmd": "openGames"}));
    assert_eq!(screen(c), "games");
}

fn open_practice(c: &mut Controller) {
    go_home(c);
    cmd(c, json!({"cmd": "openPractice"}));
    assert_eq!(screen(c), "practice");
}

fn open_setup(c: &mut Controller) {
    go_home(c);
    cmd(c, json!({"cmd": "openPlay"}));
    cmd(c, json!({"cmd": "setup"}));
    assert_eq!(screen(c), "setup");
}

fn open_openings(c: &mut Controller) {
    open_practice(c);
    cmd(c, json!({"cmd": "openings"}));
    assert_eq!(screen(c), "openings");
}

fn open_puzzles(c: &mut Controller) {
    open_practice(c);
    cmd(c, json!({"cmd": "puzzles"}));
    assert_eq!(screen(c), "puzzles");
}

fn open_export(c: &mut Controller) {
    // `exportOpen` also lives on the game, viewer and puzzle screens; open it where we are.
    if !matches!(
        screen(c).as_str(),
        Some("games" | "offline" | "review" | "localPuzzle")
    ) {
        open_games(c);
    }
    cmd(c, json!({"cmd": "exportOpen"}));
    assert_eq!(screen(c), "export");
}

fn saved_moves(dir: &Dir) -> Vec<String> {
    match save::load(&dir.0) {
        Loaded::Restored { game, .. } => game.moves().iter().map(|m| m.to_string()).collect(),
        Loaded::NewGame { .. } => panic!("no saved game"),
    }
}

// Spec scenarios "Start with a game in progress" and "First start"
#[test]
fn every_start_is_on_the_menu_with_the_saved_game_unchanged() {
    let dir = Dir::new();
    let c = start(&dir);
    assert_eq!(screen(&c), "menu", "first start");
    assert_eq!(c.state()["gameInProgress"], false);
    assert_eq!(c.state()["notice"], "");
    drop(c);
    {
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        assert_eq!(screen(&c), "offline");
    }
    let c = start(&dir);
    assert_eq!(screen(&c), "menu");
    assert_eq!(c.state()["gameInProgress"], true);
    assert_eq!(moves(&c), ["e4", "e5"]);
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
}

// Spec scenario "Start a game"
#[test]
fn a_new_game_from_the_menu_opens_the_game_screen() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "black", 2100);
    let s = c.state();
    assert_eq!(s["screen"], "offline");
    assert_eq!(s["userColour"], "black");
    assert_eq!(s["strength"], 2100);
}

#[test]
fn an_invalid_new_game_changes_nothing_and_stays_on_home() {
    let dir = Dir::new();
    let mut c = start(&dir);
    let before = c.state();
    cmd(
        &mut c,
        json!({"cmd": "newGame", "colour": "green", "strength": 1800}),
    );
    cmd(&mut c, json!({"cmd": "newGame", "colour": "white"}));
    cmd(
        &mut c,
        json!({"cmd": "newGame", "colour": "white", "strength": 12}),
    );
    cmd(&mut c, json!({"cmd": "newGame", "colour": "white"}));
    assert_eq!(c.state(), before);
    assert_eq!(screen(&c), "menu");
}

// Spec scenario "To the menu and back"
#[test]
fn the_menu_and_back_keep_position_moves_turn_and_orientation() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    cmd(&mut c, json!({"cmd": "flip"}));
    let mut before = c.state();
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(screen(&c), "play");
    cmd(&mut c, json!({"cmd": "continueGame"}));
    let after = c.state();
    assert_eq!(after["screen"], "offline");
    assert_eq!(after["orientation"], "black");
    before["screen"] = json!("offline");
    assert_eq!(after, before);
}

// Spec scenario "Stockfish replies while the menu is open"
#[test]
fn stockfish_replies_while_the_menu_is_open_and_the_reply_is_saved() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["engine"], "thinking");
    cmd(&mut c, json!({"cmd": "back"}));
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    assert_eq!(screen(&c), "play");
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
    cmd(&mut c, json!({"cmd": "continueGame"}));
    assert_eq!(c.state()["moves"], json!(["e4", "e5"]));
}

// Spec scenario "The app is closed in the menu"
#[test]
fn closing_the_app_in_the_menu_leaves_the_save_and_puts_the_port_in_gadget() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    cmd(&mut c, json!({"cmd": "back"}));
    c.shutdown();
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
    assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), "gadget");
}

// Spec scenario "The engine stops while the menu is open"
#[test]
fn the_engine_stopping_in_the_menu_shows_on_the_game_screen() {
    let dir = Dir::new();
    let mut s = settings(&dir);
    // bash cannot run the script: the engine dies at once.
    s.engine_args = vec![OsString::from("/nonexistent/engine.sh")];
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    cmd(&mut c, json!({"cmd": "back"}));
    wait_until(&mut c, |c| c.state()["engine"] == "stopped");
    assert_eq!(screen(&c), "play");
    cmd(&mut c, json!({"cmd": "continueGame"}));
    let s = c.state();
    assert_eq!(s["status"], texts::ENGINE_STOPPED);
    assert_eq!(s["engine"], "stopped");
}

// Spec scenarios "App closed mid-game" and "Tablet slept mid-game": the save holds the state
// after every change, whatever the screen did.
#[test]
fn a_game_restored_from_the_save_continues_exactly_where_it_stopped() {
    let dir = Dir::new();
    {
        let mut c = start(&dir);
        new_game(&mut c, "black", 1500);
        wait_until(&mut c, |c| c.game().moves().len() == 1);
        mv(&mut c, "e7", "e5");
        cmd(&mut c, json!({"cmd": "back"}));
        cmd(&mut c, json!({"cmd": "continueGame"}));
        assert_eq!(saved_moves(&dir), moves(&c));
    }
    let mut c = start(&dir);
    cmd(&mut c, json!({"cmd": "continueGame"}));
    let s = c.state();
    assert_eq!(s["userColour"], "black");
    assert_eq!(s["moves"], json!(["e4", "e5"]));
}

// Spec scenario "App crashed mid-game": the user's move was saved, the reply was in flight.
#[test]
fn after_a_crash_the_game_behind_the_menu_still_asks_the_engine() {
    let dir = Dir::new();
    {
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
    }
    let mut c = start(&dir);
    assert_eq!(screen(&c), "menu");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
}

// Spec scenario "Resigned game stays over after restart"
#[test]
fn a_resigned_game_stays_over_after_a_restart_and_takes_no_move() {
    let dir = Dir::new();
    {
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        cmd(&mut c, json!({"cmd": "resign"}));
    }
    let mut c = start(&dir);
    assert_eq!(screen(&c), "menu");
    assert_eq!(c.state()["gameOver"], true);
    assert_eq!(c.state()["gameInProgress"], false);
    cmd(&mut c, json!({"cmd": "continueGame"}));
    assert_eq!(c.state()["status"], texts::RESIGNED);
    mv(&mut c, "g1", "f3");
    assert_eq!(moves(&c), ["e4", "e5"]);
}

// Spec scenarios "Opponent line" and "Opponent line at the ends".
#[test]
fn the_opponent_line_names_the_strength_and_the_users_colour() {
    let dir = Dir::new();
    let mut c = start(&dir);
    for (strength, name) in [
        (1320, "1320"),
        (1800, "1800"),
        (2100, "2100"),
        (2500, "2500"),
        (3190, "3190"),
        (20, "Max"),
    ] {
        for (colour, side) in [("white", "White"), ("black", "Black")] {
            new_game(&mut c, colour, strength);
            let s = c.state();
            assert_eq!(
                s["opponent"],
                format!("Stockfish · {name} · You play {side}")
            );
            assert_eq!(s["strength"], strength);
        }
    }
}

#[test]
fn an_old_level_number_from_the_frontend_changes_nothing() {
    // 2, 6, 11 and 16 are only read from old save files; `newGame` refuses them.
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 2100);
    let before = c.state();
    for old in [2, 6, 11, 16] {
        new_game(&mut c, "black", old);
        assert_eq!(c.state(), before, "level {old}");
    }
}

#[test]
fn a_new_game_at_2500_starts_the_engine_with_those_options() {
    let dir = Dir::new();
    let log = dir.0.with_extension("log3");
    let _ = fs::remove_file(&log);
    let mut s = settings(&dir);
    s.engine_args.push(log.clone().into_os_string());
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 2500);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let text = fs::read_to_string(&log).unwrap_or_default();
    let _ = fs::remove_file(&log);
    let lines: Vec<&str> = text.lines().collect();
    assert!(
        lines.contains(&"setoption name UCI_LimitStrength value true"),
        "{lines:?}"
    );
    assert!(
        lines.contains(&"setoption name UCI_Elo value 2500"),
        "{lines:?}"
    );
    assert!(
        !lines.iter().any(|l| l.contains("Skill Level")),
        "{lines:?}"
    );
}

#[test]
fn a_save_with_an_old_level_continues_at_the_new_strength() {
    // Spec "An old save with a level": each old number from a real file in the data folder.
    for (old, header, new) in [
        (2, "1320", 1320),
        (6, "1500", 1500),
        (11, "1800", 1800),
        (16, "2100", 2100),
        (20, "Max", 20),
    ] {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(
            dir.0.join("save"),
            format!(
                r#"{{"version":1,"colour":"white","strength":{old},"startFen":"rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1","moves":["e4","e5"]}}"#
            ),
        )
        .unwrap();
        let c = start(&dir);
        let s = c.state();
        assert_eq!(s["moves"], json!(["e4", "e5"]), "level {old}");
        assert_eq!(s["strength"], new, "level {old}");
        assert_eq!(
            s["opponent"],
            format!("Stockfish · {header} · You play White"),
            "level {old}"
        );
    }
}

// ---- the archive (game-archive, section 4) ----

const MATE_IN_ONE: &str = "7k/8/6K1/8/8/8/8/R7 w - - 0 1";

fn entries(dir: &Dir) -> Vec<archive::Entry> {
    let (mut all, _) = archive::read_all(&dir.0);
    all.sort_by(|a, b| (a.ended_at, &a.id).cmp(&(b.ended_at, &b.id)));
    all
}

fn game_files(dir: &Dir) -> usize {
    fs::read_dir(dir.0.join("games"))
        .map(|d| d.count())
        .unwrap_or(0)
}

/// The games folder is a file: nothing can be written there ("the disk is full").
fn block_archive(dir: &Dir) {
    fs::create_dir_all(&dir.0).unwrap();
    fs::write(dir.0.join("games"), b"in the way").unwrap();
}

fn save_bytes(dir: &Dir) -> Vec<u8> {
    fs::read(dir.0.join("save")).unwrap()
}

fn mate_game(user: Color) -> Game {
    Game::from_fen(user, 1800, MATE_IN_ONE).unwrap()
}

// Spec scenario "A game ends by checkmate"
#[test]
fn a_mate_by_the_user_is_archived_with_the_save_in_the_same_step() {
    let dir = Dir::new();
    let mut c = start(&dir);
    in_game(&mut c);
    c.game = mate_game(Color::White);
    let id = c.game.id().to_string();
    mv(&mut c, "a1", "a8");
    // Written before the next command is read: the entry is there right after the move.
    let all = entries(&dir);
    assert_eq!(all.len(), 1);
    let e = &all[0];
    assert_eq!(e.id, id);
    assert_eq!(e.moves, vec!["a1a8"]);
    assert_eq!(e.start_fen, "7k/8/6K1/8/8/8/8/R7 w - - 0 1");
    assert_eq!(
        (e.result, e.reason),
        (archive::GameResult::White, archive::Reason::Checkmate)
    );
    assert_eq!(e.colour, archive::Colour::White);
    assert!(e.ended_at > crate::texts::FIRST_PLAUSIBLE_TIME);
    // The save holds the finished game.
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.status() != Status::Playing && game.id() == id
    ));
    assert_eq!(c.state()["notice"], "");
}

#[test]
fn a_mate_on_the_engines_move_is_archived() {
    let dir = Dir::new();
    let mut c = start(&dir);
    // The user plays Black, White (the engine) mates.
    c.game = mate_game(Color::Black);
    let token = c.game.pending_reply().unwrap();
    c.game.engine_move_uci(token, "a1a8").unwrap();
    c.changed();
    let all = entries(&dir);
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0].result, all[0].reason, all[0].colour),
        (
            archive::GameResult::White,
            archive::Reason::Checkmate,
            archive::Colour::Black
        )
    );
}

// Spec scenario "Resignation"
#[test]
fn a_resignation_is_archived_as_a_win_of_the_engine() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    assert_eq!(
        game_files(&dir),
        0,
        "a game in progress is not in the archive"
    );
    cmd(&mut c, json!({"cmd": "resign"}));
    let all = entries(&dir);
    assert_eq!(all.len(), 1);
    assert_eq!(
        (all[0].result, all[0].reason),
        (archive::GameResult::Black, archive::Reason::Resigned)
    );
    assert_eq!(all[0].moves, vec!["e2e4", "e7e5"]);
}

// Spec scenario "New game over a game in progress"
#[test]
fn a_new_game_over_a_game_in_progress_archives_it_as_not_finished_first() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let old = c.game.id().to_string();
    new_game(&mut c, "black", 1500);
    let all = entries(&dir);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, old);
    assert_eq!(
        (all[0].result, all[0].reason),
        (archive::GameResult::Unfinished, archive::Reason::Left)
    );
    assert_eq!(all[0].moves, vec!["e2e4", "e7e5"]);
    // The new game has its own id, and the save holds it.
    assert_ne!(c.game.id(), old);
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.id() == c.game.id() && game.user() == Color::Black
    ));
}

#[test]
fn a_new_game_as_black_with_the_engines_first_move_is_a_game_with_a_move() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "black", 1800);
    wait_until(&mut c, |c| c.game().moves().len() == 1);
    new_game(&mut c, "white", 1800);
    assert_eq!(entries(&dir).len(), 1);
}

// Spec scenario "New game with no move played"
#[test]
fn a_new_game_with_no_move_played_archives_nothing() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    new_game(&mut c, "black", 1800);
    new_game(&mut c, "white", 1800);
    assert_eq!(game_files(&dir), 0);
    assert!(!dir.0.join("games").exists());
}

// Spec scenario "New game over a finished game, and rematch"
#[test]
fn a_new_game_or_rematch_over_a_finished_game_writes_no_second_entry() {
    let dir = Dir::new();
    let mut c = start(&dir);
    in_game(&mut c);
    c.game = mate_game(Color::White);
    mv(&mut c, "a1", "a8");
    let first = entries(&dir);
    assert_eq!(first.len(), 1);
    // The same colour and strength: a rematch.
    new_game(&mut c, "white", 1800);
    new_game(&mut c, "black", 1800);
    assert_eq!(
        entries(&dir),
        first,
        "the entry is as it was, and the only one"
    );
    assert_eq!(game_files(&dir), 1);
}

// Spec scenario "The same game is archived twice"
#[test]
fn a_game_taken_back_after_its_end_and_ended_again_has_one_entry() {
    let dir = Dir::new();
    let mut c = start(&dir);
    in_game(&mut c);
    c.game = mate_game(Color::White);
    let id = c.game.id().to_string();
    mv(&mut c, "a1", "a8");
    assert_eq!(entries(&dir)[0].reason, archive::Reason::Checkmate);
    cmd(&mut c, json!({"cmd": "takeBack"}));
    assert_eq!(c.game.status(), Status::Playing);
    assert_eq!(c.game.id(), id, "a take back keeps the id");
    cmd(&mut c, json!({"cmd": "resign"}));
    let all = entries(&dir);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, id);
    assert_eq!(all[0].reason, archive::Reason::Resigned);
    assert!(all[0].moves.is_empty());
}

#[test]
fn a_crash_between_the_entry_and_the_save_is_repeated_without_a_duplicate() {
    let dir = Dir::new();
    {
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        // The entry of the old game is written; the app dies before the save is replaced.
        assert!(c.archive_game());
        assert_eq!(entries(&dir).len(), 1);
    }
    let old_save = save_bytes(&dir);
    for _ in 0..2 {
        let mut c = start(&dir);
        cmd(&mut c, json!({"cmd": "continueGame"}));
        assert_eq!(moves(&c), ["e4", "e5"], "the save still holds the old game");
        new_game(&mut c, "white", 1800);
        assert_eq!(entries(&dir).len(), 1, "the same id: one entry");
        // Back to the old save, as if it had not been replaced.
        drop(c);
        fs::write(dir.0.join("save"), &old_save).unwrap();
    }
    assert_eq!(game_files(&dir), 1);
}

#[test]
fn a_finished_game_without_an_entry_is_archived_at_the_next_new_game() {
    // The app died after the save of the last move and before the entry (or the entry was lost).
    let dir = Dir::new();
    let mut g = mate_game(Color::White);
    g.user_move_uci("a1a8").unwrap();
    save::save(&dir.0, &g).unwrap();
    let mut c = start(&dir);
    assert_eq!(game_files(&dir), 0);
    new_game(&mut c, "white", 1800);
    let all = entries(&dir);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, g.id());
    assert_eq!(all[0].reason, archive::Reason::Checkmate);
}

// Spec scenario "The game ends and the disk is full"
#[test]
fn when_the_entry_cannot_be_written_the_game_stays_saved_and_the_notice_says_so() {
    let dir = Dir::new();
    let mut c = start(&dir);
    block_archive(&dir);
    in_game(&mut c);
    c.game = mate_game(Color::White);
    mv(&mut c, "a1", "a8");
    let s = c.state();
    assert_eq!(s["status"], texts::CHECKMATE_USER_WINS);
    assert_eq!(s["notice"], texts::ARCHIVE_FAILED);
    assert_eq!(
        texts::ARCHIVE_FAILED,
        "The game could not be added to Recent games."
    );
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.status() != Status::Playing
    ));
    // The game goes on: take back works, and the notice goes away with the finished game.
    cmd(&mut c, json!({"cmd": "takeBack"}));
    assert_eq!(c.state()["notice"], "");
    assert_eq!(c.game.status(), Status::Playing);
}

#[test]
fn the_archive_notice_comes_after_the_save_notice_within_two_messages() {
    let dir = Dir::new();
    let mut c = start(&dir);
    c.save_failed = true;
    c.archive_failed = true;
    c.startup_notice = Some(texts::SAVE_DAMAGED_NEW);
    assert_eq!(
        c.state()["notice"],
        format!(
            "{}{}{}",
            texts::SAVE_FAILED,
            texts::NOTICE_SEPARATOR,
            texts::ARCHIVE_FAILED
        )
    );
}

// Spec scenario "New game and the old game cannot be kept"
#[test]
fn a_new_game_asks_when_the_old_game_cannot_be_kept_and_cancel_changes_nothing() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    block_archive(&dir);
    let (id, bytes) = (c.game.id().to_string(), save_bytes(&dir));
    assert_eq!(c.state()["keepFailed"], false);
    new_game(&mut c, "black", 1500);
    assert_eq!(c.state()["keepFailed"], true);
    assert_eq!(
        texts::KEEP_FAILED_QUESTION,
        "Start without keeping the old game?"
    );
    assert_eq!(c.game.id(), id);
    assert_eq!(moves(&c), ["e4", "e5"]);
    assert_eq!(save_bytes(&dir), bytes, "the saved game is untouched");
    cmd(&mut c, json!({"cmd": "cancelNewGame"}));
    assert_eq!(c.state()["keepFailed"], false);
    assert_eq!(c.game.id(), id);
    assert_eq!(save_bytes(&dir), bytes);
    // `confirmNewGame` with nothing asked does nothing.
    cmd(&mut c, json!({"cmd": "confirmNewGame"}));
    assert_eq!(c.game.id(), id);
}

#[test]
fn the_new_game_button_of_the_question_starts_the_game_and_drops_the_old_one() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let old = c.game.id().to_string();
    block_archive(&dir);
    new_game(&mut c, "black", 1500);
    state_must_ask(&c);
    cmd(&mut c, json!({"cmd": "confirmNewGame"}));
    assert_ne!(c.game.id(), old);
    assert_eq!(c.game.user(), Color::Black);
    assert_eq!(c.game.strength(), 1500);
    assert_eq!(c.state()["keepFailed"], false);
    assert_eq!(c.state()["screen"], "offline");
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.id() == c.game.id()
    ));
}

fn state_must_ask(c: &Controller) {
    assert_eq!(c.state()["keepFailed"], true);
}

#[test]
fn the_question_is_answered_only_by_the_next_command() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    let old = c.game.id().to_string();
    block_archive(&dir);
    new_game(&mut c, "black", 1500);
    state_must_ask(&c);
    cmd(&mut c, json!({"cmd": "state"}));
    state_must_ask(&c);
    cmd(&mut c, json!({"cmd": "flip"}));
    assert_eq!(c.state()["keepFailed"], false);
    cmd(&mut c, json!({"cmd": "confirmNewGame"}));
    assert_eq!(c.game.id(), old, "a late `confirmNewGame` starts nothing");
}

#[test]
fn a_finished_game_that_could_not_be_archived_asks_before_a_rematch() {
    let dir = Dir::new();
    let mut c = start(&dir);
    block_archive(&dir);
    in_game(&mut c);
    c.game = mate_game(Color::White);
    mv(&mut c, "a1", "a8");
    let id = c.game.id().to_string();
    new_game(&mut c, "white", 1800);
    state_must_ask(&c);
    assert_eq!(c.game.id(), id);
}

// Spec scenarios "A damaged archive leaves the save alone", "Saved game survives..."
#[test]
fn the_archive_never_changes_the_save_files() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let seen = |name: &str| {
        let p = dir.0.join(name);
        (
            fs::read(&p).ok(),
            fs::metadata(&p).and_then(|m| m.modified()).ok(),
        )
    };
    let before: Vec<_> = ["save", "save.prev", "save.tmp", "save.damaged"]
        .iter()
        .map(|n| seen(n))
        .collect();
    std::thread::sleep(Duration::from_millis(20));
    assert!(c.archive_game());
    assert!(c.archive_game());
    let after: Vec<_> = ["save", "save.prev", "save.tmp", "save.damaged"]
        .iter()
        .map(|n| seen(n))
        .collect();
    assert_eq!(before, after);
    assert_eq!(entries(&dir).len(), 1);
}

#[test]
fn a_damaged_archive_leaves_continue_as_it_is() {
    let dir = Dir::new();
    {
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
    }
    let games = dir.0.join("games");
    fs::create_dir_all(&games).unwrap();
    for n in 0..20u64 {
        fs::write(games.join(format!("{n:016x}.json")), b"\xff garbage").unwrap();
    }
    let bytes = save_bytes(&dir);
    let c = start(&dir);
    let s = c.state();
    assert_eq!(s["gameInProgress"], true);
    assert_eq!(s["moves"], json!(["e4", "e5"]));
    assert_eq!(s["notice"], "");
    assert_eq!(save_bytes(&dir), bytes);
    // Even a `games` that is no folder.
    fs::remove_dir_all(&games).unwrap();
    fs::write(&games, b"x").unwrap();
    assert_eq!(start(&dir).state()["gameInProgress"], true);
}

#[test]
fn a_left_over_tmp_of_the_archive_is_deleted_at_start() {
    let dir = Dir::new();
    let games = dir.0.join("games");
    fs::create_dir_all(&games).unwrap();
    let tmp = games.join(format!("{:016x}.json.tmp", 5));
    fs::write(&tmp, b"{").unwrap();
    let _c = start(&dir);
    assert!(!tmp.exists());
}

#[test]
fn a_new_game_after_a_start_with_no_data_directory_creates_games_on_first_write() {
    let dir = Dir::new();
    let mut s = settings(&dir);
    fs::remove_dir_all(&dir.0).unwrap();
    s.data_dir = dir.0.join("deep").join("data");
    s.role_path = dir.0.join("role-missing");
    s.role_available = false;
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    cmd(&mut c, json!({"cmd": "resign"}));
    let data = dir.0.join("deep").join("data");
    assert!(data.join("save").is_file());
    assert_eq!(archive::read_all(&data).0.len(), 1);
}

// ---- looking back in the running game (game-archive, section 5) ----

/// A game as White with e4 e5 Nf3 Nc6 played, the user to move.
fn four_plies(dir: &Dir) -> Controller {
    let mut c = start(dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    mv(&mut c, "g1", "f3");
    wait_until(&mut c, |c| c.game().moves().len() == 4);
    c
}

fn look(c: &mut Controller, to: Value) {
    cmd(c, json!({"cmd": "look", "to": to}));
}

fn view(c: &Controller) -> Value {
    c.state()["view"].clone()
}

const FEN_START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

// Spec scenarios "Look one move back", "Looking at the start position", "Step and return"
#[test]
fn looking_back_shows_the_earlier_position_with_its_marks_and_the_status_line() {
    let dir = Dir::new();
    let mut c = four_plies(&dir);
    let live = c.state();
    look(&mut c, json!("back"));
    let s = c.state();
    assert_eq!(s["view"], json!({"kind": "live", "ply": 3, "plies": 4}));
    assert_eq!(s["status"], "Looking at move 3 of 4");
    assert_eq!(
        s["fen"],
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2"
    );
    assert_eq!(s["lastMove"], json!({"from": "g1", "to": "f3"}));
    assert_eq!(s["turn"], "black");
    assert_eq!(
        s["moves"], live["moves"],
        "the move list is all of the game"
    );
    assert_eq!(s["legalMoves"], json!([]), "taps do nothing");
    assert_eq!(s["gameOver"], false);
    look(&mut c, json!("start"));
    let s = c.state();
    assert_eq!(s["view"]["ply"], 0);
    assert_eq!(s["status"], "Looking at move 0 of 4");
    assert_eq!(s["fen"], FEN_START);
    assert_eq!(s["lastMove"], Value::Null, "no mark at the start");
    look(&mut c, json!("forward"));
    assert_eq!(view(&c)["ply"], 1);
    assert_eq!(c.state()["lastMove"], json!({"from": "e2", "to": "e4"}));
    look(&mut c, json!("end"));
    let s = c.state();
    assert_eq!(s["view"], Value::Null);
    assert_eq!(s["fen"], live["fen"]);
    assert_eq!(s["status"], live["status"]);
    assert_eq!(s["legalMoves"], live["legalMoves"]);
}

// Spec scenario "The game is unchanged by looking"
#[test]
fn stepping_back_five_times_and_returning_leaves_game_and_save_as_they_were() {
    let dir = Dir::new();
    let mut c = four_plies(&dir);
    let before = (
        c.game().fen(),
        moves(&c),
        c.game().turn(),
        c.game().id().to_string(),
    );
    let save = save_bytes(&dir);
    let saved_at = fs::metadata(dir.0.join("save"))
        .unwrap()
        .modified()
        .unwrap();
    for _ in 0..5 {
        look(&mut c, json!("back"));
    }
    assert_eq!(view(&c)["ply"], 0, "stops at the start");
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(view(&c), Value::Null);
    let after = (
        c.game().fen(),
        moves(&c),
        c.game().turn(),
        c.game().id().to_string(),
    );
    assert_eq!(before, after);
    assert_eq!(save_bytes(&dir), save);
    assert_eq!(
        fs::metadata(dir.0.join("save"))
            .unwrap()
            .modified()
            .unwrap(),
        saved_at,
        "looking writes nothing"
    );
}

// Spec scenario "A position outside the game"
#[test]
fn a_position_outside_the_game_changes_nothing() {
    let dir = Dir::new();
    let mut c = four_plies(&dir);
    // Not looking: only `back` and a ply inside the game do anything.
    for bad in [
        json!(99),
        json!(-1),
        json!(1.5),
        json!("text"),
        json!("forward"),
        json!("start"),
        json!("end"),
        json!(true),
        json!(null),
        json!([1]),
        json!({"ply": 1}),
    ] {
        look(&mut c, bad);
        assert_eq!(view(&c), Value::Null);
    }
    cmd(&mut c, json!({"cmd": "look"}));
    assert_eq!(view(&c), Value::Null);
    look(&mut c, json!(2));
    let looking = c.state();
    assert_eq!(looking["view"]["ply"], 2);
    for bad in [
        json!(99),
        json!(5),
        json!(-1),
        json!(18446744073709551615u64),
        json!("text"),
        json!(""),
        json!(null),
        json!(false),
        json!([]),
        json!({}),
    ] {
        look(&mut c, bad);
        assert_eq!(c.state(), looking);
    }
    cmd(&mut c, json!({"cmd": "look"}));
    assert_eq!(c.state(), looking);
    assert_eq!(moves(&c).len(), 4);
}

// Spec scenario "Moves with no move played"
#[test]
fn moves_with_no_move_played_does_nothing() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    for to in [json!("back"), json!(0), json!("start")] {
        look(&mut c, to);
        assert_eq!(view(&c), Value::Null);
    }
    assert_eq!(c.state()["status"], texts::YOUR_MOVE);
}

#[test]
fn stepping_forward_stops_at_the_last_move_and_only_end_returns() {
    let dir = Dir::new();
    let mut c = four_plies(&dir);
    look(&mut c, json!("back"));
    look(&mut c, json!("forward"));
    look(&mut c, json!("forward"));
    assert_eq!(view(&c)["ply"], 4);
    assert_eq!(c.state()["status"], "Looking at move 4 of 4");
    assert_eq!(c.state()["fen"], c.game().fen());
    look(&mut c, json!("end"));
    assert_eq!(view(&c), Value::Null);
}

// Spec scenario "Taps do nothing"
#[test]
fn the_game_commands_do_nothing_while_looking_but_flip_works() {
    let dir = Dir::new();
    let mut c = four_plies(&dir);
    look(&mut c, json!(1));
    let before = c.state();
    for command in [
        json!({"cmd": "move", "from": "d2", "to": "d4"}),
        json!({"cmd": "promote", "piece": "q"}),
        json!({"cmd": "takeBack"}),
        json!({"cmd": "resign"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        json!({"cmd": "confirmNewGame"}),
        json!({"cmd": "restartEngine"}),
        json!({"cmd": "connectBoard"}),
        json!({"cmd": "disconnectBoard"}),
        json!({"cmd": "recent"}),
        json!({"cmd": "openGame", "id": "0000000000000000"}),
    ] {
        cmd(&mut c, command);
        assert_eq!(c.state(), before);
    }
    assert_eq!(moves(&c), ["e4", "e5", "Nf3", "Nc6"]);
    cmd(&mut c, json!({"cmd": "flip"}));
    let flipped = c.state();
    assert_eq!(flipped["orientation"], "black");
    assert_eq!(flipped["view"], before["view"], "the view stays");
    assert_eq!(flipped["fen"], before["fen"]);
}

// Spec scenario "A reply arrives while looking", and "Engine thinking while the user looks"
#[test]
fn the_engines_reply_is_played_and_saved_while_the_user_looks() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["engine"], "thinking");
    look(&mut c, json!("back"));
    assert_eq!(view(&c)["ply"], 0);
    assert_eq!(c.state()["engine"], "thinking", "looking does not touch it");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let s = c.state();
    assert_eq!(s["view"], json!({"kind": "live", "ply": 0, "plies": 2}));
    assert_eq!(s["fen"], FEN_START, "the position shown does not change");
    assert_eq!(s["status"], "Looking at move 0 of 2");
    assert_eq!(s["notice"], texts::WAITING_YOUR_MOVE);
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
    assert_eq!(s["engine"], "idle");
    // Spec scenario "The game goes on while the user looks": the total grows.
    assert_eq!(c.game().moves().len(), 2);
}

#[test]
fn the_notice_says_nothing_while_the_engine_is_to_move() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    look(&mut c, json!("back"));
    assert_eq!(c.state()["notice"], "");
}

// Spec scenario "The game ends while the user looks"
#[test]
fn the_game_ending_while_looking_shows_no_game_over_and_end_shows_the_result() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    look(&mut c, json!("back"));
    // The game ends behind the view (a resignation cannot be sent from the stepping row).
    c.game.resign().unwrap();
    c.changed();
    let s = c.state();
    assert_eq!(s["gameOver"], false, "no game-over panel while looking");
    assert_eq!(s["status"], "Looking at move 1 of 2");
    assert_eq!(s["notice"], "");
    assert_eq!(s["view"]["ply"], 1);
    assert_eq!(entries(&dir).len(), 1, "it is archived when it ends");
    look(&mut c, json!("end"));
    let s = c.state();
    assert_eq!(s["gameOver"], true);
    assert_eq!(s["status"], texts::RESIGNED);
}

// Spec scenario "Looking is not saved"
#[test]
fn looking_is_not_saved_and_a_new_start_shows_the_menu() {
    let dir = Dir::new();
    let mut c = four_plies(&dir);
    look(&mut c, json!(1));
    c.shutdown();
    drop(c);
    let c = start(&dir);
    let s = c.state();
    assert_eq!(s["screen"], "menu");
    assert_eq!(s["view"], Value::Null);
    assert_eq!(s["fen"], c.game().fen());
    assert_eq!(moves(&c), ["e4", "e5", "Nf3", "Nc6"]);
    assert!(!fs::read_to_string(dir.0.join("save"))
        .unwrap()
        .contains("look"));
}

#[test]
fn a_new_game_clears_the_look() {
    let dir = Dir::new();
    let mut c = four_plies(&dir);
    look(&mut c, json!(1));
    c.begin_game(Color::White, DEFAULT_STRENGTH);
    assert_eq!(view(&c), Value::Null);
}

// Spec scenario "Lichess game", for now: looking never asks for an engine in any mode
#[test]
fn looking_never_starts_or_restarts_the_engine() {
    let dir = Dir::new();
    let mut s = settings(&dir);
    s.engine_path = dir.0.join("no-such-engine");
    s.engine_args = Vec::new();
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["engine"], "stopped");
    look(&mut c, json!("back"));
    look(&mut c, json!("forward"));
    cmd(&mut c, json!({"cmd": "restartEngine"}));
    assert_eq!(
        c.state()["engine"],
        "stopped",
        "not restarted while looking"
    );
    assert!(c.engine.is_none());
    look(&mut c, json!("end"));
    assert!(c.engine.is_none());
}

// ---- the list and the viewer (game-archive, sections 5.3 and 6) ----

const SCHOLAR: [&str; 7] = ["e2e4", "e7e5", "d1h5", "b8c6", "f1c4", "g8f6", "h5f7"];

fn uci(moves: &[&str]) -> Vec<String> {
    moves.iter().map(|m| m.to_string()).collect()
}

/// Put a game of the user (White) with these moves in the archive: ended (checkmate) or left
/// unfinished, as the moves say. Returns its id.
fn archive_moves(dir: &Dir, moves: &[&str], ended_at: u64) -> String {
    let game = Game::from_uci_moves(Color::White, 1800, Color::White, &uci(moves)).unwrap();
    let mut entry = Entry::from_game(&game, ended_at).unwrap();
    entry.ended_at = ended_at;
    archive::store(&dir.0, &entry).unwrap();
    entry.id
}

fn scholar(dir: &Dir) -> String {
    archive_moves(dir, &SCHOLAR, now_secs())
}

fn open_list(c: &mut Controller) {
    open_games(c);
    cmd(c, json!({"cmd": "recent"}));
    assert_eq!(screen(c), "recent");
}

fn open_game(c: &mut Controller, id: &str) {
    if screen(c) != "recent" {
        open_list(c);
    }
    cmd(c, json!({"cmd": "openGame", "id": id}));
    assert_eq!(screen(c), "review");
}

fn recent_ids(c: &Controller) -> Vec<String> {
    c.state()["recent"]["rows"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["id"].as_str().unwrap().to_string())
        .collect()
}

// Spec scenario "Open a game"
#[test]
fn opening_a_game_shows_its_final_position_and_result() {
    let dir = Dir::new();
    let id = scholar(&dir);
    let mut c = start(&dir);
    open_list(&mut c);
    assert_eq!(c.state()["screen"], "recent");
    open_game(&mut c, &id);
    let s = c.state();
    assert_eq!(s["screen"], "review");
    assert_eq!(
        s["view"],
        json!({"kind": "archive", "mode": "viewer", "ply": 7, "plies": 7})
    );
    assert_eq!(s["status"], texts::CHECKMATE_USER_WINS);
    assert_eq!(s["notice"], "");
    assert_eq!(s["opponent"], "Stockfish · 1800 · You played White");
    assert_eq!(s["lastMove"], json!({"from": "h5", "to": "f7"}));
    assert_eq!(s["check"], "e8");
    assert_eq!(s["legalMoves"], json!([]));
    assert_eq!(s["gameOver"], false, "no game-over panel in the viewer");
    assert_eq!(
        s["moves"],
        json!(["e4", "e5", "Qh5", "Nc6", "Bc4", "Nf6", "Qxf7#"])
    );
    assert_eq!(
        s["fen"],
        "r1bqkb1r/pppp1Qpp/2n2n2/4p3/2B1P3/8/PPPP1PPP/RNB1K1NR b KQkq - 0 4"
    );
    assert_eq!(s["orientation"], "white");
    assert_eq!(s["userColour"], "white");
}

// Spec scenarios "Step back and forward" and "Start and End"
#[test]
fn stepping_in_the_viewer_changes_the_shown_position_only() {
    let dir = Dir::new();
    let id = scholar(&dir);
    let mut c = start(&dir);
    let save = save_bytes_or_none(&dir);
    let file = fs::read(dir.0.join("games").join(format!("{id}.json"))).unwrap();
    open_list(&mut c);
    open_game(&mut c, &id);
    for _ in 0..3 {
        look(&mut c, json!("back"));
    }
    look(&mut c, json!("forward"));
    let s = c.state();
    assert_eq!(s["view"]["ply"], 5);
    assert_eq!(s["status"], "Move 5 of 7");
    assert_eq!(s["lastMove"], json!({"from": "f1", "to": "c4"}));
    assert_eq!(s["check"], Value::Null);
    look(&mut c, json!("start"));
    let s = c.state();
    assert_eq!(s["status"], texts::START_POSITION);
    assert_eq!(s["fen"], FEN_START);
    assert_eq!(s["lastMove"], Value::Null);
    look(&mut c, json!("back"));
    assert_eq!(view(&c)["ply"], 0, "the start is the first position");
    look(&mut c, json!("end"));
    assert_eq!(view(&c)["ply"], 7);
    assert_eq!(c.state()["status"], texts::CHECKMATE_USER_WINS);
    look(&mut c, json!("forward"));
    assert_eq!(view(&c)["ply"], 7, "nothing after the last move");
    look(&mut c, json!(3));
    assert_eq!(view(&c)["ply"], 3);
    assert_eq!(
        save_bytes_or_none(&dir),
        save,
        "the saved game is unchanged"
    );
    assert_eq!(
        fs::read(dir.0.join("games").join(format!("{id}.json"))).unwrap(),
        file,
        "the file is unchanged"
    );
    assert!(!c.state()["gameInProgress"].as_bool().unwrap());
}

fn save_bytes_or_none(dir: &Dir) -> Option<Vec<u8>> {
    fs::read(dir.0.join("save")).ok()
}

#[test]
fn an_unfinished_game_ends_on_a_move_count_not_a_result() {
    let dir = Dir::new();
    let id = archive_moves(&dir, &["e2e4", "e7e5"], now_secs());
    let mut c = start(&dir);
    open_list(&mut c);
    open_game(&mut c, &id);
    assert_eq!(c.state()["status"], "Move 2 of 2");
}

// Spec scenario "Castling and en passant"
#[test]
fn castling_and_en_passant_positions_are_shown_correctly() {
    let dir = Dir::new();
    let castle = archive_moves(
        &dir,
        &["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "f8c5", "e1g1"],
        now_secs(),
    );
    let ep = archive_moves(
        &dir,
        &["e2e4", "a7a6", "e4e5", "d7d5", "e5d6"],
        now_secs() - 100,
    );
    let mut c = start(&dir);
    open_list(&mut c);
    open_game(&mut c, &castle);
    let s = c.state();
    assert_eq!(
        s["fen"],
        "r1bqk1nr/pppp1ppp/2n5/2b1p3/2B1P3/5N2/PPPP1PPP/RNBQ1RK1 b kq - 5 4"
    );
    assert_eq!(s["moves"][6], "O-O");
    assert_eq!(s["lastMove"], json!({"from": "e1", "to": "g1"}));
    open_list(&mut c);
    open_game(&mut c, &ep);
    let s = c.state();
    assert_eq!(
        s["fen"],
        "rnbqkbnr/1pp1pppp/p2P4/8/8/8/PPPP1PPP/RNBQKBNR b KQkq - 0 3"
    );
    assert_eq!(s["moves"][4], "exd6");
}

// Spec scenario "A game from another start position"
#[test]
fn a_game_from_another_start_position_opens_at_that_position_at_the_start() {
    let dir = Dir::new();
    let fen = "7k/8/6K1/8/8/8/8/R7 w - - 0 1";
    let game = {
        let mut g = Game::from_fen(Color::White, 1800, fen).unwrap();
        g.user_move_uci("a1a8").unwrap();
        g
    };
    let entry = Entry::from_game(&game, now_secs()).unwrap();
    archive::store(&dir.0, &entry).unwrap();
    let mut c = start(&dir);
    open_list(&mut c);
    open_game(&mut c, &entry.id);
    look(&mut c, json!("start"));
    assert_eq!(c.state()["fen"], fen);
    assert_eq!(c.state()["status"], texts::START_POSITION);
}

// Spec scenario "Back to the list"
#[test]
fn back_to_the_list_shows_the_page_the_game_was_on() {
    let dir = Dir::new();
    let now = now_secs();
    let ids: Vec<String> = (0..11)
        .map(|i| archive_moves(&dir, &["e2e4", "e7e5"], now - 1000 + i))
        .collect();
    let mut c = start(&dir);
    open_list(&mut c);
    cmd(&mut c, json!({"cmd": "recentPage", "page": 2}));
    let rows = recent_ids(&c);
    assert_eq!(rows.len(), 3);
    assert_eq!(rows[0], ids[2], "the oldest three are on page 2");
    open_game(&mut c, &rows[1]);
    assert_eq!(c.state()["screen"], "review");
    cmd(&mut c, json!({"cmd": "back"}));
    let s = c.state();
    assert_eq!(s["screen"], "recent");
    assert_eq!(s["recent"]["page"], 2);
    assert_eq!(s["view"], Value::Null);
    // `menu` from the viewer goes to the menu, and the list opens at page 1 again.
    open_game(&mut c, &rows[1]);
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "recent");
    open_list(&mut c);
    assert_eq!(c.state()["recent"]["page"], 1);
}

// Spec scenario "The file is damaged when it is opened"
#[test]
fn a_file_damaged_since_the_list_was_made_leaves_the_list_with_a_notice() {
    let dir = Dir::new();
    let keep = scholar(&dir);
    let bad = archive_moves(&dir, &["e2e4", "e7e5"], now_secs() - 50);
    let mut c = start(&dir);
    let path = dir.0.join("games").join(format!("{bad}.json"));
    fs::write(&path, b"{ not json").unwrap();
    open_list(&mut c);
    assert_eq!(c.state()["recentCount"], 2);
    cmd(&mut c, json!({"cmd": "openGame", "id": bad}));
    let s = c.state();
    assert_eq!(s["screen"], "recent");
    assert_eq!(s["notice"], texts::GAME_UNREADABLE);
    assert_eq!(recent_ids(&c), std::slice::from_ref(&keep));
    assert_eq!(s["recentCount"], 1);
    assert!(path.exists(), "the file is not deleted");
    // The notice goes with the next command.
    cmd(&mut c, json!({"cmd": "state"}));
    assert_eq!(c.state()["notice"], texts::GAME_UNREADABLE);
    open_game(&mut c, &keep);
    open_list(&mut c);
    assert_eq!(c.state()["notice"], "");
}

// Spec scenario "Hostile commands"
#[test]
fn hostile_commands_in_the_list_and_the_viewer_change_nothing() {
    let dir = Dir::new();
    let id = scholar(&dir);
    let mut c = start(&dir);
    // Not in the list yet: `openGame`, `look` and `recentPage` do nothing in the menu.
    open_game(&mut c, &id);
    look(&mut c, json!("back"));
    cmd(&mut c, json!({"cmd": "recentPage", "page": 1}));
    assert_eq!(c.state()["screen"], "review");
    open_list(&mut c);
    let list = c.state();
    for bad in [
        json!({"cmd": "openGame", "id": "0000000000000000"}),
        json!({"cmd": "openGame", "id": "../save"}),
        json!({"cmd": "openGame", "id": 5}),
        json!({"cmd": "openGame", "id": null}),
        json!({"cmd": "openGame"}),
        json!({"cmd": "openGame", "id": id.to_uppercase()}),
        json!({"cmd": "recentPage", "page": 0}),
        json!({"cmd": "recentPage", "page": 2}),
        json!({"cmd": "recentPage", "page": -1}),
        json!({"cmd": "recentPage", "page": "1"}),
        json!({"cmd": "recentPage"}),
        json!({"cmd": "look", "to": "back"}),
        json!({"cmd": "move", "from": "e2", "to": "e4"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        json!({"cmd": "continueGame"}),
        json!({"cmd": "takeBack"}),
        json!({"cmd": "resign"}),
        json!({"cmd": "connectBoard"}),
    ] {
        cmd(&mut c, bad);
        assert_eq!(c.state(), list);
    }
    open_game(&mut c, &id);
    let viewer = c.state();
    assert_eq!(viewer["screen"], "review");
    for bad in [
        json!({"cmd": "openGame", "id": id}),
        json!({"cmd": "recentPage", "page": 1}),
        json!({"cmd": "look", "to": 99}),
        json!({"cmd": "look", "to": -3}),
        json!({"cmd": "look", "to": "sideways"}),
        json!({"cmd": "look", "to": null}),
        json!({"cmd": "look"}),
        json!({"cmd": "forward"}),
        json!({"cmd": "move", "from": "e2", "to": "e4"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        json!({"cmd": "confirmNewGame"}),
        json!({"cmd": "continueGame"}),
        json!({"cmd": "takeBack"}),
        json!({"cmd": "resign"}),
        json!({"cmd": "restartEngine"}),
        json!({"cmd": "connectBoard"}),
        json!({"cmd": "promote", "piece": "q"}),
    ] {
        cmd(&mut c, bad);
        assert_eq!(c.state(), viewer);
    }
    cmd(&mut c, json!({"cmd": "flip"}));
    assert_eq!(c.state()["orientation"], "black");
    assert_eq!(c.state()["view"], viewer["view"]);
    assert_eq!(c.game().moves().len(), 0, "the live game is untouched");
}

// Spec scenario "The viewer never wakes the engine"
#[test]
fn the_viewer_starts_no_engine_and_reads_no_board() {
    let dir = Dir::new();
    let id = scholar(&dir);
    let mut s = settings(&dir);
    s.engine_path = dir.0.join("no-such-engine");
    s.engine_args = Vec::new();
    let mut c = Controller::new(s);
    let engine_before = c.game().engine();
    open_list(&mut c);
    open_game(&mut c, &id);
    look(&mut c, json!("start"));
    assert!(c.engine.is_none());
    cmd(&mut c, json!({"cmd": "back"}));
    assert!(c.engine.is_none());
    assert_eq!(c.game().engine(), engine_before);
}

#[test]
fn the_viewer_does_not_read_a_move_from_the_board() {
    use crate::board::device::{FakeDevice, FakeOpener};
    use crate::board::position::{board_from_placement, encode_report};
    let dir = Dir::new();
    let id = scholar(&dir);
    let (device, state) = FakeDevice::new();
    let mut opener = FakeOpener::new();
    opener.devices.push_back(device);
    fs::create_dir_all(&dir.0).unwrap();
    let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
    new_game(&mut c, "white", 1800);
    connect_board(&mut c);
    let report =
        |placement: &str| encode_report(&board_from_placement(placement).unwrap()).to_vec();
    for _ in 0..3 {
        state
            .lock()
            .unwrap()
            .reports
            .push_back(report("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"));
        c.poll_board();
    }
    cmd(&mut c, json!({"cmd": "back"}));
    open_list(&mut c);
    open_game(&mut c, &id);
    for _ in 0..30 {
        state
            .lock()
            .unwrap()
            .reports
            .push_back(report("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR"));
        c.poll_board();
    }
    assert_eq!(c.game().moves().len(), 0, "no move is read in the viewer");
    assert_eq!(c.state()["board"], "connected");
}

// ---- state fields (section 6.1) ----

// Spec scenarios "A page of games" and "Row texts"
#[test]
fn the_list_has_pages_of_eight_with_row_texts_made_by_the_backend() {
    let dir = Dir::new();
    let now = now_secs();
    for i in 0..11 {
        archive_moves(&dir, &SCHOLAR, now - 10 * i);
    }
    let mut c = start(&dir);
    assert_eq!(c.state()["recentCount"], 11);
    assert_eq!(c.state()["recent"], Value::Null, "only on the list screen");
    open_list(&mut c);
    let s = c.state();
    let r = &s["recent"];
    assert_eq!(
        (r["count"].clone(), r["page"].clone(), r["pages"].clone()),
        (json!(11), json!(1), json!(2))
    );
    assert_eq!(r["rows"].as_array().unwrap().len(), 8);
    assert_eq!(r["rows"][0]["title"], "You won — checkmate");
    let date = texts::date_text(now, now).unwrap();
    assert_eq!(
        r["rows"][0]["detail"],
        format!("Stockfish · 1800 · You played White · 4 moves · {date}")
    );
    let first_page = recent_ids(&c);
    cmd(&mut c, json!({"cmd": "recentPage", "page": 2}));
    let s = c.state();
    assert_eq!(s["recent"]["page"], 2);
    assert_eq!(recent_ids(&c).len(), 3);
    assert!(recent_ids(&c).iter().all(|id| !first_page.contains(id)));
    cmd(&mut c, json!({"cmd": "recentPage", "page": 1}));
    assert_eq!(recent_ids(&c), first_page);
}

// Spec scenario "No games"
#[test]
fn an_empty_archive_gives_an_empty_page() {
    let dir = Dir::new();
    let mut c = start(&dir);
    open_list(&mut c);
    let s = c.state();
    assert_eq!(s["recentCount"], 0);
    assert_eq!(s["recentUnreadable"], false);
    assert_eq!(
        s["recent"],
        json!({"count": 0, "page": 1, "pages": 1, "unreadable": false, "rows": []})
    );
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "games");
}

// Spec scenario "Directory unreadable"
#[test]
fn an_unreadable_games_folder_gives_an_empty_list_that_says_so() {
    let dir = Dir::new();
    use std::os::unix::fs::PermissionsExt;
    let games = dir.0.join("games");
    fs::create_dir_all(&games).unwrap();
    fs::set_permissions(&games, fs::Permissions::from_mode(0o000)).unwrap();
    // Root reads anything: the case cannot be made there.
    if fs::read_dir(&games).is_ok() {
        eprintln!("SKIPPED: a folder with no permissions can still be read (running as root)");
        fs::set_permissions(&games, fs::Permissions::from_mode(0o755)).unwrap();
        return;
    }
    let mut c = start(&dir);
    open_list(&mut c);
    let s = c.state();
    assert_eq!(s["recentUnreadable"], true);
    assert_eq!(s["recentCount"], 0);
    assert_eq!(s["recent"]["unreadable"], true);
    assert_eq!(s["recent"]["rows"], json!([]));
    cmd(&mut c, json!({"cmd": "back"}));
    new_game(&mut c, "white", 1800);
    assert_eq!(c.state()["screen"], "offline", "games can still be played");
    fs::set_permissions(&games, fs::Permissions::from_mode(0o755)).unwrap();
}

#[test]
fn a_game_that_ends_is_in_the_list_without_reading_the_folder_again() {
    let dir = Dir::new();
    let mut c = start(&dir);
    assert_eq!(c.state()["recentCount"], 0);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    cmd(&mut c, json!({"cmd": "resign"}));
    assert_eq!(c.state()["recentCount"], 1);
    cmd(&mut c, json!({"cmd": "back"}));
    open_list(&mut c);
    assert_eq!(c.state()["recent"]["rows"][0]["title"], "You resigned");
}

// Review R1: an older entry of the same game is not "the game is archived"
#[test]
fn a_stale_entry_of_the_same_game_is_replaced_at_the_next_new_game_after_a_restart() {
    let dir = Dir::new();
    let id;
    {
        let mut c = start(&dir);
        in_game(&mut c);
        c.game = mate_game(Color::White);
        id = c.game.id().to_string();
        mv(&mut c, "a1", "a8");
        assert_eq!(entries(&dir)[0].reason, archive::Reason::Checkmate);
        cmd(&mut c, json!({"cmd": "takeBack"}));
        // The next write fails: a directory sits where the temporary file goes.
        let tmp = dir.0.join("games").join(format!("{id}.json.tmp"));
        fs::create_dir(&tmp).unwrap();
        cmd(&mut c, json!({"cmd": "resign"}));
        assert_eq!(c.state()["notice"], texts::ARCHIVE_FAILED);
        fs::remove_dir(&tmp).unwrap();
    }
    assert_eq!(
        entries(&dir)[0].reason,
        archive::Reason::Checkmate,
        "still the old entry"
    );
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    let all = entries(&dir);
    assert_eq!(all.len(), 1);
    assert_eq!(all[0].id, id);
    assert_eq!(
        all[0].reason,
        archive::Reason::Resigned,
        "the newer result is kept"
    );
    assert!(all[0].moves.is_empty());
    assert_eq!(c.state()["keepFailed"], false);
}

// Review R3: a game resigned before its first move shows its result, not `Start position`
#[test]
fn a_game_resigned_before_its_first_move_shows_the_result_in_the_viewer() {
    let dir = Dir::new();
    let mut game = Game::new(Color::White, 1800);
    game.resign().unwrap();
    let entry = Entry::from_game(&game, now_secs()).unwrap();
    assert!(entry.moves.is_empty());
    archive::store(&dir.0, &entry).unwrap();
    let mut c = start(&dir);
    open_list(&mut c);
    open_game(&mut c, &entry.id);
    let s = c.state();
    assert_eq!(
        s["view"],
        json!({"kind": "archive", "mode": "viewer", "ply": 0, "plies": 0})
    );
    assert_eq!(s["status"], texts::RESIGNED);
}

// ---- the opening catalogue: opening-library section 2 ----

fn open_catalogue(c: &mut Controller) {
    open_openings(c);
    assert_eq!(screen(c), "openings");
}

fn open_row(c: &mut Controller, id: &str) {
    cmd(c, json!({"cmd": "openOpening", "id": id}));
}

fn ply(c: &Controller) -> Value {
    c.state()["opening"]["ply"].clone()
}

fn step_to(c: &mut Controller, n: i64) {
    cmd(c, json!({"cmd": "openingPly", "ply": n}));
}

fn files(dir: &Dir) -> Vec<String> {
    let mut names: Vec<String> = fs::read_dir(&dir.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// Spec scenarios "Open the list" and "Switch side"
#[test]
fn the_list_opens_for_white_and_switches_side() {
    let dir = Dir::new();
    let mut c = start(&dir);
    let before = files(&dir);
    open_catalogue(&mut c);
    let s = c.state();
    assert_eq!(s["openingsSide"], "white");
    let rows = s["openings"].as_array().unwrap();
    assert_eq!(rows.len(), 12);
    assert!(rows.iter().all(|r| r["side"] == "white"));
    assert_eq!(rows[0]["name"], "Italian Game");
    assert_eq!(rows[0]["eco"], "C50");
    assert_eq!(s["opening"], Value::Null);
    cmd(&mut c, json!({"cmd": "openingsSide", "side": "black"}));
    let s = c.state();
    assert_eq!(s["openingsSide"], "black");
    assert!(s["openings"]
        .as_array()
        .unwrap()
        .iter()
        .all(|r| r["side"] == "black"));
    assert_eq!(files(&dir), before, "the catalogue writes no file");
}

// Spec scenario "The list is empty outside the list screen" (state shape)
#[test]
fn the_catalogue_fields_are_empty_outside_the_list() {
    let dir = Dir::new();
    let mut c = start(&dir);
    let s = c.state();
    assert_eq!(s["screen"], "menu");
    assert_eq!(s["openings"], json!([]));
    assert_eq!(s["opening"], Value::Null);
    assert_eq!(s["openingsSide"], "white");
    open_catalogue(&mut c);
    open_row(&mut c, "italian-game");
    assert_eq!(c.state()["openings"], json!([]));
}

// Spec scenario "Back to the menu"
#[test]
fn back_to_the_menu_leaves_the_saved_game_unchanged() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    cmd(&mut c, json!({"cmd": "back"}));
    open_catalogue(&mut c);
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(screen(&c), "practice");
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
}

// Spec scenarios "Open an opening", "Step forward and back", "Start", "The end of the line"
#[test]
fn an_opening_opens_at_the_start_and_steps_through_its_line() {
    let dir = Dir::new();
    let mut c = start(&dir);
    open_catalogue(&mut c);
    open_row(&mut c, "italian-game");
    let s = c.state();
    assert_eq!(s["screen"], "opening");
    let o = &s["opening"];
    assert_eq!(o["name"], "Italian Game");
    assert_eq!(o["eco"], "C50");
    assert_eq!(o["side"], "white");
    assert_eq!(o["ply"], 0);
    assert_eq!(o["mark"], Value::Null);
    assert_eq!(o["san"], json!(["e4", "e5", "Nf3", "Nc6", "Bc4"]));
    assert_eq!(o["fen"], fen_of(&Chess::default()));
    assert!(o["idea"].as_str().unwrap().len() >= 40);
    for n in [1, 2, 3, 2] {
        step_to(&mut c, n);
    }
    let o = &c.state()["opening"];
    assert_eq!(o["ply"], 2);
    assert_eq!(o["mark"], json!({"from": "e7", "to": "e5"}));
    assert_eq!(
        o["fen"],
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    );
    step_to(&mut c, 99);
    assert_eq!(ply(&c), 5, "the end of the line");
    step_to(&mut c, -4);
    assert_eq!(ply(&c), 0);
    step_to(&mut c, 3);
    step_to(&mut c, 0);
    assert_eq!(c.state()["opening"]["mark"], Value::Null, "Start");
}

// Spec scenarios "An opening for Black" and "Back to the list"
#[test]
fn an_opening_for_black_keeps_its_side_through_detail_and_back() {
    let dir = Dir::new();
    let mut c = start(&dir);
    open_catalogue(&mut c);
    cmd(&mut c, json!({"cmd": "openingsSide", "side": "black"}));
    open_row(&mut c, "french-defense");
    let s = c.state();
    assert_eq!(s["opening"]["side"], "black");
    open_openings(&mut c);
    let s = c.state();
    assert_eq!(s["screen"], "openings");
    assert_eq!(s["openingsSide"], "black");
    assert_eq!(s["opening"], Value::Null);
    cmd(&mut c, json!({"cmd": "back"}));
    open_catalogue(&mut c);
    assert_eq!(
        c.state()["openingsSide"],
        "black",
        "kept while the app runs"
    );
}

// Spec scenarios "A bad command" and "A bad step"
#[test]
fn bad_catalogue_commands_change_nothing() {
    let dir = Dir::new();
    let mut c = start(&dir);
    // Outside the catalogue nothing of it works.
    open_catalogue(&mut c);
    open_row(&mut c, "italian-game");
    step_to(&mut c, 1);
    cmd(&mut c, json!({"cmd": "openingsSide", "side": "black"}));
    assert_eq!(c.state()["screen"], "opening");
    assert_eq!(c.state()["openingsSide"], "white");
    open_catalogue(&mut c);
    let before = c.state();
    for bad in [
        json!({"cmd": "openingsSide", "side": "green"}),
        json!({"cmd": "openingsSide", "side": 3}),
        json!({"cmd": "openingsSide"}),
        json!({"cmd": "openOpening", "id": "nope"}),
        json!({"cmd": "openOpening", "id": 7}),
        json!({"cmd": "openOpening", "id": "french-defense"}),
        json!({"cmd": "openOpening"}),
        json!({"cmd": "openingPly", "ply": 1}),
        json!({"cmd": "move", "from": "e2", "to": "e4"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
    ] {
        cmd(&mut c, bad);
        assert_eq!(c.state(), before);
    }
    open_row(&mut c, "italian-game");
    step_to(&mut c, 3);
    let before = c.state();
    for bad in [
        json!({"cmd": "openingPly", "ply": "2"}),
        json!({"cmd": "openingPly", "ply": 1.5}),
        json!({"cmd": "openingPly", "ply": null}),
        json!({"cmd": "openingPly"}),
        json!({"cmd": "openingsSide", "side": "black"}),
        json!({"cmd": "openOpening", "id": "ruy-lopez"}),
    ] {
        cmd(&mut c, bad);
        assert_eq!(c.state(), before);
    }
}

// Spec scenarios "Stockfish replies while the catalogue is open" and "Continue after the
// catalogue"; "A game in progress" of start-menu
#[test]
fn stockfish_replies_while_the_catalogue_is_open_and_continue_shows_the_reply() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["engine"], "thinking");
    cmd(&mut c, json!({"cmd": "back"}));
    open_catalogue(&mut c);
    open_row(&mut c, "italian-game");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    assert_eq!(screen(&c), "opening", "the catalogue stays open");
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
    cmd(&mut c, json!({"cmd": "back"}));
    cmd(&mut c, json!({"cmd": "continueGame"}));
    assert_eq!(c.state()["moves"], json!(["e4", "e5"]));
    assert_eq!(c.state()["orientation"], "white");
}

// Spec scenario "The app is closed in the catalogue"
#[test]
fn closing_the_app_in_the_catalogue_leaves_the_save_and_the_port_in_gadget() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    cmd(&mut c, json!({"cmd": "back"}));
    open_catalogue(&mut c);
    open_row(&mut c, "italian-game");
    let before = files(&dir);
    c.shutdown();
    assert_eq!(saved_moves(&dir), ["e4", "e5"]);
    assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), "gadget");
    assert_eq!(files(&dir), before);
    assert_eq!(
        screen(&start(&dir)),
        "menu",
        "the next start shows the menu"
    );
}

#[test]
fn an_opening_ply_beyond_the_integer_range_is_clamped_to_the_nearest_end() {
    let dir = Dir::new();
    let mut c = start(&dir);
    open_catalogue(&mut c);
    open_row(&mut c, "italian-game");
    step_to(&mut c, 2);
    for (raw, want) in [
        ("18446744073709551615", 5),
        ("9223372036854775808", 5),
        ("1e30", 5),
        ("-1e30", 0),
        ("-9223372036854775809", 0),
    ] {
        step_to(&mut c, 2);
        c.handle_command(&format!(r#"{{"cmd":"openingPly","ply":{raw}}}"#));
        assert_eq!(ply(&c), want, "{raw}");
    }
    step_to(&mut c, 2);
    cmd(&mut c, json!({"cmd": "openingPly", "ply": 1.5}));
    assert_eq!(ply(&c), 2, "a fraction changes nothing");
}

// ---- puzzles (`local-puzzles`) ----

const PUZZLE_FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/puzzles/fixture.tsv"
);

fn start_with_puzzles(dir: &Dir) -> Controller {
    let mut s = settings(dir);
    s.puzzles_path = PathBuf::from(PUZZLE_FIXTURE);
    Controller::new(s)
}

fn choose(c: &mut Controller, difficulty: &str, theme: &str) {
    cmd(
        c,
        json!({"cmd": "puzzleChoose", "source": "bundled", "difficulty": difficulty, "theme": theme}),
    );
}

fn open_puzzle(c: &mut Controller, difficulty: &str, theme: &str) {
    open_puzzles(c);
    choose(c, difficulty, theme);
    cmd(c, json!({"cmd": "puzzleStart"}));
    assert_eq!(c.state()["screen"], "localPuzzle", "{}", c.state());
}

/// The solution of the puzzle on the screen, found from its legal moves: the one that mates, or
/// failing that the first with the id's stored solution (the tests know the fixture).
fn solution_of(c: &Controller) -> Vec<String> {
    c.puzzles.active_solution().unwrap()
}

/// Every regular file under `dir` (not `puzzles/`): name and bytes.
fn files_except_puzzles(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut out: Vec<(String, Vec<u8>)> = fs::read_dir(dir)
        .unwrap()
        .flatten()
        .filter(|e| e.path().is_file())
        .map(|e| {
            (
                e.file_name().to_string_lossy().into_owned(),
                fs::read(e.path()).unwrap(),
            )
        })
        .collect();
    out.sort();
    out
}

#[test]
fn puzzles_opens_from_the_menu_and_reads_the_file_only_then() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    assert!(!c.puzzles.is_loaded(), "nothing is read at start");
    let s = c.state();
    assert_eq!(s["screen"], "menu");
    assert_eq!(s["puzzleMenu"]["available"], true);
    assert_eq!(s["puzzleMenu"]["progress"], "Not tried yet");
    open_puzzles(&mut c);
    assert!(c.puzzles.is_loaded());
    let s = c.state();
    assert_eq!(s["screen"], "puzzles");
    assert_eq!(s["puzzles"]["source"], "bundled");
    assert_eq!(s["puzzles"]["difficulty"], "easy");
    assert_eq!(s["puzzles"]["theme"], "any");
    assert_eq!(s["puzzles"]["countLine"], "2 puzzles · 0 solved · 0 failed");
    assert_eq!(s["puzzles"]["canStart"], true);
}

#[test]
fn choices_are_kept_in_memory_and_start_shows_a_matching_puzzle() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    open_puzzles(&mut c);
    choose(&mut c, "hard", "fork");
    assert_eq!(
        c.state()["puzzles"]["countLine"],
        "1 puzzle · 0 solved · 0 failed"
    );
    cmd(&mut c, json!({"cmd": "puzzleStart"}));
    let s = c.state();
    assert_eq!(s["screen"], "localPuzzle");
    assert_eq!(s["puzzle"]["rating"], 1652);
    assert_eq!(s["puzzle"]["themes"], json!([]));
    assert_eq!(s["puzzles"], Value::Null);
    // Back to the choices, which are kept.
    cmd(&mut c, json!({"cmd": "back"}));
    let s = c.state();
    assert_eq!(s["screen"], "puzzles");
    assert_eq!(s["puzzles"]["difficulty"], "hard");
    assert_eq!(s["puzzles"]["theme"], "fork");
}

#[test]
fn a_puzzle_is_solved_by_moves_on_the_screen() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    open_puzzle(&mut c, "easy", "mateIn1");
    let sol = solution_of(&c);
    let wrong = c.state()["legalMoves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .find(|m| *m != sol[0])
        .unwrap();
    cmd(
        &mut c,
        json!({"cmd": "move", "from": &wrong[0..2], "to": &wrong[2..4]}),
    );
    assert_eq!(c.state()["status"], texts::NOT_THE_SOLUTION);
    cmd(
        &mut c,
        json!({"cmd": "move", "from": &sol[0][0..2], "to": &sol[0][2..4]}),
    );
    let s = c.state();
    assert_eq!(s["status"], texts::PUZZLE_SOLVED);
    assert_eq!(s["puzzle"]["themes"], json!(["Mate in 1"]));
    assert_eq!(s["legalMoves"], json!([]));
    assert_eq!(s["puzzle"]["counts"], json!({"solved": 0, "failed": 1}));
}

#[test]
fn hints_come_in_two_steps_in_the_state() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    open_puzzle(&mut c, "easy", "mateIn1");
    let sol = solution_of(&c);
    cmd(&mut c, json!({"cmd": "puzzleHint"}));
    let s = c.state();
    assert_eq!(s["status"], texts::hint_from(&sol[0][0..2]));
    assert_eq!(
        s["puzzle"]["hint"],
        json!({"from": &sol[0][0..2], "to": null})
    );
    cmd(&mut c, json!({"cmd": "puzzleHint"}));
    let s = c.state();
    assert_eq!(s["status"], texts::hint_move(&sol[0][0..2], &sol[0][2..4]));
    assert_eq!(
        s["puzzle"]["hint"],
        json!({"from": &sol[0][0..2], "to": &sol[0][2..4]})
    );
    cmd(&mut c, json!({"cmd": "puzzleRetry"}));
    assert_eq!(c.state()["puzzle"]["hint"], Value::Null);
}

#[test]
fn a_saved_game_is_byte_identical_after_solving_puzzles() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let before = files_except_puzzles(&dir.0);
    let role_before = fs::read_to_string(dir.0.join("role")).unwrap();
    go_home(&mut c);
    for (band, theme) in [("easy", "mateIn1"), ("medium", "endgame"), ("hard", "fork")] {
        open_puzzle(&mut c, band, theme);
        let sol = solution_of(&c);
        cmd(
            &mut c,
            json!({"cmd": "move", "from": &sol[0][0..2], "to": &sol[0][2..4]}),
        );
    }
    go_home(&mut c);
    let s = c.state();
    assert_eq!(s["screen"], "menu");
    assert_eq!(s["gameInProgress"], true);
    assert_eq!(moves(&c), ["e4", "e5"]);
    assert_eq!(files_except_puzzles(&dir.0), before);
    assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), role_before);
    assert!(dir.0.join("puzzles/progress.json").exists());
}

#[test]
fn stockfish_replies_during_a_puzzle_and_the_reply_is_saved() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["engine"], "thinking");
    cmd(&mut c, json!({"cmd": "back"}));
    open_puzzle(&mut c, "easy", "pin");
    let fen = c.state()["fen"].clone();
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    // The puzzle is unaffected, and the reply is saved.
    let s = c.state();
    assert_eq!(s["screen"], "localPuzzle");
    assert_eq!(s["fen"], fen);
    assert!(matches!(
        save::load(&dir.0),
        Loaded::Restored { game, .. } if game.moves() == vec!["e4", "e5"]
    ));
    cmd(&mut c, json!({"cmd": "back"}));
    cmd(&mut c, json!({"cmd": "back"}));
    cmd(&mut c, json!({"cmd": "continueGame"}));
    assert_eq!(c.state()["moves"], json!(["e4", "e5"]));
}

#[test]
fn back_leaves_a_puzzle_then_the_choices_then_the_menu() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    let before = files_except_puzzles(&dir.0);
    open_puzzle(&mut c, "easy", "any");
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "puzzles");
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "practice");
    assert_eq!(files_except_puzzles(&dir.0), before);
}

#[test]
fn closing_mid_puzzle_keeps_the_mark_and_starts_on_the_menu() {
    let dir = Dir::new();
    {
        let mut c = start_with_puzzles(&dir);
        open_puzzle(&mut c, "easy", "mateIn1");
        let sol = solution_of(&c);
        let wrong = c.state()["legalMoves"]
            .as_array()
            .unwrap()
            .iter()
            .map(|m| m.as_str().unwrap().to_string())
            .find(|m| *m != sol[0])
            .unwrap();
        cmd(
            &mut c,
            json!({"cmd": "move", "from": &wrong[0..2], "to": &wrong[2..4]}),
        );
        c.shutdown();
    }
    let c = start_with_puzzles(&dir);
    let s = c.state();
    assert_eq!(s["screen"], "menu");
    assert_eq!(s["puzzle"], Value::Null);
    assert_eq!(s["puzzleMenu"]["progress"], "Solved 0 · Failed 1");
}

#[test]
fn puzzles_are_not_available_while_a_lichess_game_is_open_and_no_file_is_read() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    c.begin_lock(crate::lichess::marker::Marker::seeking(
        10,
        5,
        false,
        1_800_000_000,
    ))
    .expect("a marker");
    let engine_before = c.engine.is_some();
    let s = c.state();
    assert_eq!(s["puzzleMenu"]["available"], false);
    assert_eq!(s["puzzleMenu"]["notice"], texts::PUZZLES_NOT_AVAILABLE);
    open_practice(&mut c);
    cmd(&mut c, json!({"cmd": "puzzles"}));
    assert_eq!(c.state()["screen"], "practice");
    assert!(!c.puzzles.is_loaded());
    assert_eq!(
        c.engine.is_some(),
        engine_before,
        "no engine is started for a puzzle"
    );
}

#[test]
fn hostile_puzzle_commands_are_ignored() {
    let dir = Dir::new();
    let mut c = start_with_puzzles(&dir);
    // Puzzle commands outside their screens.
    let menu = c.state();
    for command in [
        json!({"cmd": "puzzleStart"}),
        json!({"cmd": "puzzleNext"}),
        json!({"cmd": "puzzleHint"}),
        json!({"cmd": "puzzleRetry"}),
        json!({"cmd": "back"}),
        json!({"cmd": "puzzleChoose", "difficulty": "hard"}),
    ] {
        cmd(&mut c, command);
        assert_eq!(c.state(), menu);
    }
    open_puzzles(&mut c);
    let before = c.state();
    // Unknown source, difficulty 9, a theme that is no theme, a number where a name goes: nothing
    // changes, not even the valid part.
    for command in [
        json!({"cmd": "puzzleChoose", "source": "elsewhere"}),
        json!({"cmd": "puzzleChoose", "difficulty": 9}),
        json!({"cmd": "puzzleChoose", "difficulty": "hard", "theme": "crushing"}),
        json!({"cmd": "puzzleChoose", "theme": ["fork"]}),
        json!({"cmd": "move", "from": "e2", "to": "e4"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        json!({"cmd": "continueGame"}),
        json!({"cmd": "puzzleHint"}),
        json!({"cmd": "puzzleNext"}),
    ] {
        cmd(&mut c, command);
        assert_eq!(c.state(), before);
    }
    // On a puzzle: a move in a screen that is not the puzzle's, and game commands, change nothing.
    cmd(&mut c, json!({"cmd": "puzzleStart"}));
    let on_puzzle = c.state();
    for command in [
        json!({"cmd": "move", "from": "z9", "to": "e4"}),
        json!({"cmd": "move", "from": "e2"}),
        json!({"cmd": "promote", "piece": "q"}),
        json!({"cmd": "takeBack"}),
        json!({"cmd": "resign"}),
        json!({"cmd": "recent"}),
        json!({"cmd": "puzzleChoose", "difficulty": "hard"}),
    ] {
        cmd(&mut c, command);
        assert_eq!(c.state(), on_puzzle);
    }
    assert_eq!(moves(&c), Vec::<String>::new());
}

#[test]
fn a_missing_puzzle_file_shows_its_text_and_leaves_the_game_alone() {
    let dir = Dir::new();
    let mut c = start(&dir);
    open_puzzles(&mut c);
    let s = c.state();
    assert_eq!(s["screen"], "puzzles");
    assert_eq!(s["puzzles"]["notice"], texts::PUZZLE_FILE_UNREADABLE);
    assert_eq!(s["puzzles"]["canStart"], false);
    cmd(&mut c, json!({"cmd": "puzzleStart"}));
    assert_eq!(c.state()["screen"], "puzzles");
    cmd(&mut c, json!({"cmd": "back"}));
    new_game(&mut c, "white", 1800);
    assert_eq!(c.state()["screen"], "offline");
}

// ---- puzzles on the Chessnut Air (`local-puzzles` section 8: recorded reports, a fake device) ----

mod puzzle_board {
    use super::*;
    use crate::board::device::{FakeDevice, FakeOpener, FakeState, Step};
    use crate::board::position::{board_from_placement, encode_leds, encode_report};
    use std::sync::{Arc, Mutex};

    // The puzzle `spec1` of the fixture: White played Nf3; Black plays b8c6, White replies f1b5,
    // Black plays a7a6.
    const P0: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R";
    const P1: &str = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R";
    const P2: &str = "r1bqkbnr/pppp1ppp/2n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R";
    const P3: &str = "r1bqkbnr/1ppp1ppp/p1n5/1B2p3/4P3/5N2/PPPP1PPP/RNBQK2R";
    const WRONG: &str = "rnbqkb1r/pppp1ppp/5n2/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R";
    const HOLD: Duration = Duration::from_millis(760);

    struct Rig {
        c: Controller,
        device: Arc<Mutex<FakeState>>,
        dir: Dir,
    }

    impl Rig {
        /// A saved game with one move played, the board connected showing the puzzle's position,
        /// and the puzzle open.
        fn new() -> Rig {
            let dir = Dir::new();
            let (device, state) = FakeDevice::new();
            let mut opener = FakeOpener::new();
            opener.devices.push_back(device);
            fs::create_dir_all(&dir.0).unwrap();
            let mut s = settings(&dir);
            s.puzzles_path = PathBuf::from(PUZZLE_FIXTURE);
            let mut c = Controller::with_opener(s, Box::new(opener));
            new_game(&mut c, "white", 1800);
            mv(&mut c, "e2", "e4");
            wait_until(&mut c, |c| c.game().moves().len() == 2);
            cmd(&mut c, json!({"cmd": "back"}));
            connect_board(&mut c);
            let mut r = Rig {
                c,
                device: state,
                dir,
            };
            r.show(START_ANY, 1);
            open_puzzles(&mut r.c);
            choose(&mut r.c, "easy", "pin");
            cmd(&mut r.c, json!({"cmd": "puzzleStart"}));
            assert_eq!(r.c.state()["screen"], "localPuzzle");
            r.show(P0, 6);
            r
        }

        fn show(&mut self, placement: &str, n: usize) {
            let report = encode_report(&board_from_placement(placement).unwrap()).to_vec();
            for _ in 0..n {
                self.device
                    .lock()
                    .unwrap()
                    .reports
                    .push_back(report.clone());
                self.c.poll_board();
            }
        }

        /// Hold a position for the five reports and the 700 ms.
        fn play(&mut self, placement: &str) {
            self.show(placement, 6);
            std::thread::sleep(HOLD);
            self.show(placement, 1);
        }

        fn last_written(&self) -> Vec<u8> {
            self.device.lock().unwrap().written.last().cloned().unwrap()
        }

        fn status(&self) -> String {
            self.c.state()["status"].as_str().unwrap().to_string()
        }
    }

    const START_ANY: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";

    fn leds(squares: &[&str]) -> Vec<u8> {
        let squares: Vec<shakmaty::Square> = squares.iter().map(|s| s.parse().unwrap()).collect();
        encode_leds(&squares).to_vec()
    }

    fn saved_files(dir: &Dir) -> Vec<(String, Vec<u8>)> {
        files_except_puzzles(&dir.0)
            .into_iter()
            .filter(|(name, _)| name != "role")
            .collect()
    }

    // Spec scenario "A move on the board"
    #[test]
    fn a_correct_board_move_is_judged_after_five_reports_and_700_ms_and_the_reply_is_lit() {
        let mut r = Rig::new();
        let opening = r.status();
        assert_eq!(opening, "White played Nf3. Find the best move for Black.");
        // Eight reports in a burst are not a settled board.
        r.show(P1, 8);
        assert_eq!(r.status(), opening);
        assert_eq!(r.c.state()["puzzle"]["solved"], false);
        std::thread::sleep(HOLD);
        r.show(P1, 1);
        assert_eq!(r.status(), texts::CORRECT_KEEP_GOING);
        assert_eq!(r.last_written(), leds(&["f1", "b5"]), "the reply is lit");
        assert_eq!(
            r.c.state()["fen"]
                .as_str()
                .unwrap()
                .split(' ')
                .next()
                .unwrap(),
            P2,
            "the screen shows the position after the reply"
        );
        // The reply is made on the board: the lights go out, the next move is read from there.
        r.show(P2, 6);
        assert_eq!(r.last_written(), leds(&[]));
        r.play(P3);
        assert_eq!(r.status(), texts::PUZZLE_SOLVED);
        assert_eq!(r.c.state()["puzzle"]["solved"], true);
        assert_eq!(
            r.c.state()["puzzle"]["counts"],
            json!({"solved": 1, "failed": 0})
        );
    }

    #[test]
    fn four_reports_are_not_enough_even_when_they_are_slow() {
        let mut r = Rig::new();
        r.show(P1, 3);
        std::thread::sleep(HOLD);
        r.show(P1, 1);
        assert_eq!(r.c.state()["puzzle"]["solved"], false);
        assert_eq!(
            r.status(),
            "White played Nf3. Find the best move for Black."
        );
    }

    // Spec scenario "A wrong move on the board"
    #[test]
    fn a_wrong_board_move_is_a_mismatch_with_its_text_and_the_screen_still_works() {
        let mut r = Rig::new();
        r.play(WRONG);
        assert_eq!(r.status(), texts::NOT_THE_SOLUTION_ON_BOARD);
        assert_eq!(
            r.c.puzzles.progress_counts(),
            (0, 1),
            "the mark is f, written at once"
        );
        // The puzzle is back at the position before the move.
        assert_eq!(
            r.c.state()["fen"]
                .as_str()
                .unwrap()
                .split(' ')
                .next()
                .unwrap(),
            P0
        );
        // The pieces are put back: the text goes, the puzzle's own status shows.
        r.show(P0, 6);
        assert_eq!(r.status(), texts::NOT_THE_SOLUTION);
        // A move on the screen is accepted.
        cmd(&mut r.c, json!({"cmd": "move", "from": "b8", "to": "c6"}));
        assert_eq!(r.status(), texts::CORRECT_KEEP_GOING);
    }

    #[test]
    fn a_wrong_board_move_then_a_screen_move_is_accepted_at_once() {
        let mut r = Rig::new();
        r.play(WRONG);
        cmd(&mut r.c, json!({"cmd": "move", "from": "b8", "to": "c6"}));
        assert_eq!(r.status(), texts::CORRECT_KEEP_GOING);
        assert!(!r.c.lights_on, "a screen move lights nothing");
    }

    // The board never changes the puzzle but through a legal move; a different position is a
    // mismatch, shown as in a game
    #[test]
    fn a_board_that_shows_another_position_is_a_mismatch_and_changes_nothing() {
        let mut r = Rig::new();
        let before = r.c.state()["fen"].clone();
        r.show(START_ANY, 12);
        let status = r.status();
        assert!(
            status.starts_with("Board and game do not match: "),
            "{status}"
        );
        assert_eq!(r.c.state()["fen"], before);
        assert_eq!(r.c.state()["puzzle"]["solved"], false);
    }

    // Spec scenario "Hints on the board"
    #[test]
    fn a_hint_is_on_the_screen_and_the_lights_are_not_used() {
        let mut r = Rig::new();
        let written = r.device.lock().unwrap().written.len();
        cmd(&mut r.c, json!({"cmd": "puzzleHint"}));
        assert_eq!(r.status(), "Hint: move the piece on b8.");
        cmd(&mut r.c, json!({"cmd": "puzzleHint"}));
        assert_eq!(r.status(), "Hint: b8 to c6.");
        assert_eq!(r.device.lock().unwrap().written.len(), written);
    }

    // Spec scenario "The board is unplugged"
    #[test]
    fn a_board_unplugged_in_a_puzzle_leaves_the_puzzle_and_the_game_alone() {
        let mut r = Rig::new();
        let files = saved_files(&r.dir);
        r.device.lock().unwrap().fail_next_read = Some(Step::Reap);
        assert!(r.c.poll_board());
        assert_eq!(r.c.state()["board"], "disconnected");
        assert_eq!(fs::read_to_string(r.dir.0.join("role")).unwrap(), "gadget");
        cmd(&mut r.c, json!({"cmd": "move", "from": "b8", "to": "c6"}));
        assert_eq!(r.status(), texts::CORRECT_KEEP_GOING);
        assert_eq!(saved_files(&r.dir), files);
    }

    // Spec scenario "Back from a puzzle"
    #[test]
    fn back_compares_the_board_with_the_saved_game_not_the_puzzle() {
        let mut r = Rig::new();
        r.play(P1);
        let files = saved_files(&r.dir);
        cmd(&mut r.c, json!({"cmd": "back"}));
        let accepted = r.c.recognizer.as_ref().unwrap().accepted().clone();
        assert_eq!(&accepted, r.c.game().position().board());
        assert!(!r.c.recognizer.as_ref().unwrap().is_synced());
        // The board still shows the puzzle's position: no move is read from it, the game is as it was.
        r.show(P2, 12);
        assert_eq!(r.c.game().moves(), ["e4", "e5"]);
        assert_eq!(saved_files(&r.dir), files);
        cmd(&mut r.c, json!({"cmd": "back"}));
        continue_saved(&mut r.c);
        assert_eq!(r.c.game().moves(), ["e4", "e5"]);
    }

    // The USB role is never written by a puzzle
    #[test]
    fn a_puzzle_never_writes_the_usb_role() {
        let mut r = Rig::new();
        let role = fs::read_to_string(r.dir.0.join("role")).unwrap();
        assert_eq!(role, "host", "the user connected the board");
        r.play(P1);
        cmd(&mut r.c, json!({"cmd": "puzzleRetry"}));
        cmd(&mut r.c, json!({"cmd": "puzzleNext"}));
        cmd(&mut r.c, json!({"cmd": "back"}));
        cmd(&mut r.c, json!({"cmd": "back"}));
        assert_eq!(fs::read_to_string(r.dir.0.join("role")).unwrap(), role);
        // Without a board the file stays as the start left it.
        let dir = Dir::new();
        let mut c = start_with_puzzles(&dir);
        open_puzzle(&mut c, "easy", "any");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), "gadget");
    }

    #[test]
    fn the_games_reply_does_not_disturb_the_puzzle_board() {
        let mut r = Rig::new();
        cmd(&mut r.c, json!({"cmd": "back"}));
        cmd(&mut r.c, json!({"cmd": "back"}));
        continue_saved(&mut r.c);
        cmd(&mut r.c, json!({"cmd": "takeBack"}));
        mv(&mut r.c, "e2", "e4");
        cmd(&mut r.c, json!({"cmd": "back"}));
        open_puzzles(&mut r.c);
        choose(&mut r.c, "easy", "pin");
        cmd(&mut r.c, json!({"cmd": "puzzleStart"}));
        r.show(P0, 6);
        let opening = r.status();
        let written = r.device.lock().unwrap().written.len();
        wait_until(&mut r.c, |c| c.game().moves().len() == 2);
        assert_eq!(
            r.device.lock().unwrap().written.len(),
            written,
            "nothing is lit"
        );
        r.show(P0, 12);
        assert_eq!(r.status(), opening);
        r.play(P1);
        assert_eq!(r.status(), texts::CORRECT_KEEP_GOING);
    }

    #[test]
    fn unplugging_the_board_clears_the_text_of_a_wrong_board_move() {
        let mut r = Rig::new();
        r.play(WRONG);
        assert_eq!(r.status(), texts::NOT_THE_SOLUTION_ON_BOARD);
        r.device.lock().unwrap().fail_next_read = Some(Step::Reap);
        assert!(r.c.poll_board());
        assert_eq!(r.c.state()["board"], "disconnected");
        assert_ne!(r.status(), texts::NOT_THE_SOLUTION_ON_BOARD);
    }

    // pdf-export: the export screen over a puzzle. The board still belongs to the puzzle.
    #[test]
    fn the_games_reply_does_not_reach_the_puzzles_board_while_the_export_is_open() {
        let mut r = Rig::new();
        open_export(&mut r.c); // opened from the puzzle, so Back returns to it
        assert_eq!(r.c.state()["screen"], "export");
        let written = r.device.lock().unwrap().written.len();
        let before = r.c.game.position().clone();
        r.c.follow_with_board(Cause::Engine(before));
        assert_eq!(
            r.device.lock().unwrap().written.len(),
            written,
            "the game's move is not lit on the puzzle's board"
        );
        cmd(&mut r.c, json!({"cmd": "back"}));
        r.show(P0, 6);
        r.play(P1);
        assert_eq!(r.status(), texts::CORRECT_KEEP_GOING);
    }

    #[test]
    fn after_the_export_the_board_has_to_match_the_puzzle_before_a_move_is_read() {
        let mut r = Rig::new();
        open_export(&mut r.c); // opened from the puzzle, so Back returns to it
                               // The pieces are moved while the export is open: not a move of the puzzle.
        r.play(WRONG);
        cmd(&mut r.c, json!({"cmd": "back"}));
        r.play(WRONG);
        assert_eq!(
            r.c.puzzles.progress_counts(),
            (0, 0),
            "no move is judged before the board has matched"
        );
        r.show(P0, 6);
        r.play(P1);
        assert_eq!(r.status(), texts::CORRECT_KEEP_GOING);
    }
}

mod export_screen {
    use super::*;
    use crate::board::device::{FakeDevice, FakeOpener};
    use crate::board::position::{board_from_placement, encode_report};

    const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR";
    const AFTER_E4_NF3: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R";

    fn open(c: &mut Controller) {
        // `exportOpen` also lives on the game and viewer screens; open it where we are.
        if !matches!(
            screen(c).as_str(),
            Some("games" | "offline" | "review" | "localPuzzle")
        ) {
            open_games(c);
        }
        cmd(c, json!({"cmd": "exportOpen"}));
    }

    fn export(c: &mut Controller, kind: &str) {
        cmd(c, json!({"cmd": "export", "kind": kind}));
    }

    /// A game of 26 plies (move 14 next), played by the user from a restored list.
    fn long_game() -> Game {
        let sans: Vec<String> = [
            "e4", "e5", "Nf3", "Nc6", "Bc4", "Bc5", "c3", "Nf6", "d3", "d6", "O-O", "O-O", "Re1",
            "a6", "Bb3", "Ba7", "Nbd2", "h6", "Nf1", "Be6", "Bxe6", "fxe6", "Ng3", "Qd7", "Nh4",
            "Rf7",
        ]
        .map(String::from)
        .to_vec();
        Game::from_san_moves(
            Color::White,
            1800,
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
            &sans,
            false,
        )
        .unwrap()
    }

    fn files_in(dir: &Dir) -> Vec<String> {
        let mut names: Vec<String> = fs::read_dir(dir.0.join("export"))
            .map(|d| {
                d.map(|e| e.unwrap().file_name().to_str().unwrap().to_string())
                    .collect()
            })
            .unwrap_or_default();
        names.sort();
        names
    }

    // Spec scenario "From the start menu"
    #[test]
    fn the_export_screen_opens_from_the_menu_with_its_subject_line() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        open(&mut c);
        let s = c.state();
        assert_eq!(s["screen"], "export");
        assert_eq!(
            s["export"]["line"],
            "Game against Stockfish · 1800 · Move 14"
        );
        assert_eq!(s["export"]["text"], "");
    }

    #[test]
    fn export_is_not_offered_without_a_game_and_does_not_open() {
        let dir = Dir::new();
        let mut c = start(&dir);
        assert_eq!(c.state()["exportAvailable"], false);
        open(&mut c);
        assert_eq!(c.state()["screen"], "games");
        c.game = long_game();
        assert_eq!(c.state()["exportAvailable"], true);
    }

    // Spec scenario "Back leaves everything as it was"
    #[test]
    fn back_leaves_everything_as_it_was() {
        for from_game_screen in [false, true] {
            let dir = Dir::new();
            let mut c = start(&dir);
            c.game = long_game();
            c.changed();
            if from_game_screen {
                continue_saved(&mut c);
            } else {
                open_games(&mut c);
            }
            let save_before = save_bytes(&dir);
            let mut before = c.state();
            open(&mut c);
            export(&mut c, "gamePgn");
            assert_eq!(c.state()["export"]["ok"], true);
            cmd(&mut c, json!({"cmd": "back"}));
            let mut after = c.state();
            // The screen and the export fields are the only differences: the game is the same.
            assert_eq!(
                after["screen"],
                if from_game_screen { "offline" } else { "games" }
            );
            assert_eq!(after["export"], Value::Null);
            for s in [&mut before, &mut after] {
                s.as_object_mut().unwrap().remove("export");
            }
            assert_eq!(before, after);
            assert_eq!(save_bytes(&dir), save_before);
        }
    }

    // Spec scenario "The engine and the board"
    #[test]
    fn the_engine_replies_and_the_board_is_not_read_while_the_export_screen_is_open() {
        let dir = Dir::new();
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        fs::create_dir_all(&dir.0).unwrap();
        let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        let show = |c: &mut Controller, placement: &str| {
            let report = encode_report(&board_from_placement(placement).unwrap()).to_vec();
            for _ in 0..3 {
                state.lock().unwrap().reports.push_back(report.clone());
                c.poll_board();
            }
        };
        show(&mut c, "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR");
        mv(&mut c, "e2", "e4");
        assert_eq!(c.state()["engine"], "thinking");
        open(&mut c);
        // The reply is played and saved while the screen is open.
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        assert_eq!(saved_moves(&dir), ["e4", "e5"]);
        // A position that would be a move for the user is not read.
        show(&mut c, AFTER_E4_NF3);
        assert_eq!(c.game().moves(), ["e4", "e5"]);
        assert_eq!(c.state()["screen"], "export");
        // Back to the game: the board has to match before a move is read from it.
        cmd(&mut c, json!({"cmd": "back"}));
        show(&mut c, AFTER_E4_NF3);
        assert_eq!(c.game().moves(), ["e4", "e5"], "needs to match once first");
        let _ = AFTER_E4;
    }

    #[test]
    fn no_export_command_works_on_the_lichess_screens_or_starts_anything() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        c.begin_lock(crate::lichess::marker::Marker::seeking(
            10,
            5,
            false,
            1_800_000_000,
        ))
        .expect("a marker");
        for screen in [Screen::Seek, Screen::Game] {
            c.screen = screen;
            for kind in ["gamePdf", "gamePgn", "positionPdf", "puzzlePdf"] {
                export(&mut c, kind);
                assert_eq!(c.state()["export"], Value::Null, "{kind} on {screen:?}");
            }
            assert!(c.screen == screen);
            assert_eq!(c.state()["exportAvailable"], false);
        }
        assert!(files_in(&dir).is_empty());
    }

    // Spec scenario "Not during a Lichess game"
    #[test]
    fn export_is_refused_while_a_lichess_game_is_open() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        c.begin_lock(crate::lichess::marker::Marker::seeking(
            10,
            5,
            false,
            1_800_000_000,
        ))
        .expect("a marker");
        assert_eq!(c.state()["exportAvailable"], false);
        open(&mut c);
        assert_eq!(c.state()["screen"], "games");
        // Even on the screen, the commands are refused once a Lichess game opens.
        c.release_lock();
        open(&mut c);
        c.begin_lock(crate::lichess::marker::Marker::seeking(
            10,
            5,
            false,
            1_800_000_000,
        ))
        .expect("a marker");
        export(&mut c, "gamePdf");
        assert!(files_in(&dir).is_empty());
        assert_eq!(c.state()["export"]["text"], "");
    }

    // Spec scenario "Success message"
    #[test]
    fn a_saved_file_is_named_in_the_result_and_the_hint_comes_once() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        open(&mut c);
        export(&mut c, "gamePdf");
        let s = c.state();
        let path = s["export"]["path"].as_str().unwrap().to_string();
        assert!(path.starts_with(dir.0.join("export").to_str().unwrap()));
        assert!(path.ends_with("-stockfish-1800.pdf"), "{path}");
        assert_eq!(s["export"]["text"], format!("Saved: {path}"));
        assert!(s["export"]["hint"]
            .as_str()
            .unwrap()
            .starts_with("To read it on the tablet: turn on the USB web interface in Settings"));
        assert!(s["export"]["hint"]
            .as_str()
            .unwrap()
            .ends_with("Or copy it from the folder above with a computer."));
        let bytes = fs::read(&path).unwrap();
        assert!(bytes.starts_with(b"%PDF-1.4"));
        // The second export of the session has no hint.
        export(&mut c, "positionPdf");
        let s = c.state();
        assert_eq!(s["export"]["ok"], true);
        assert_eq!(s["export"]["hint"], "");
        assert_eq!(s["export"]["kind"], "positionPdf");
    }

    #[test]
    fn the_pdf_and_the_pgn_of_one_game_share_their_name_and_the_pgn_replays() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        open(&mut c);
        export(&mut c, "gamePdf");
        export(&mut c, "gamePgn");
        let names = files_in(&dir);
        assert_eq!(names.len(), 2, "{names:?}");
        let stem = |n: &str| n.rsplit_once('.').unwrap().0.to_string();
        assert_eq!(stem(&names[0]), stem(&names[1]));
        let pgn = fs::read_to_string(dir.0.join("export").join(&names[1])).unwrap();
        assert!(pgn.contains("[White \"You\"]\n[Black \"Stockfish (1800)\"]"));
        assert!(pgn.contains("[Result \"*\"]"));
        assert!(pgn.contains("1. e4 e5 2. Nf3 Nc6"));
    }

    // Spec scenario "Two exports in the same minute"
    #[test]
    fn a_second_export_of_the_same_kind_in_the_same_minute_gets_a_counter() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        open(&mut c);
        // The second PDF of the same game takes the time of the first, so a minute that turns
        // between the two changes nothing.
        export(&mut c, "gamePdf");
        let first = c.state()["export"]["path"].as_str().unwrap().to_string();
        let first_bytes = fs::read(&first).unwrap();
        export(&mut c, "gamePdf");
        let second = c.state()["export"]["path"].as_str().unwrap().to_string();
        assert_eq!(
            second,
            format!("{}-2.pdf", first.strip_suffix(".pdf").unwrap())
        );
        assert_eq!(fs::read(&first).unwrap(), first_bytes);
    }
    // Spec scenario "The folder is full"
    #[test]
    fn a_full_folder_shows_its_text_and_writes_nothing() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        let folder = dir.0.join("export");
        fs::create_dir_all(&folder).unwrap();
        for i in 0..crate::export::files::MAX_FILES {
            fs::write(folder.join(format!("old-{i}.pdf")), b"x").unwrap();
        }
        open(&mut c);
        export(&mut c, "gamePdf");
        let s = c.state();
        assert_eq!(s["export"]["ok"], false);
        assert_eq!(
            s["export"]["text"],
            format!(
                "The export folder is full. Remove files from {}/ and try again.",
                folder.display()
            )
        );
        assert_eq!(files_in(&dir).len(), crate::export::files::MAX_FILES);
    }

    // Spec scenario "The disk is full or read-only" (not as root: root writes anywhere)
    #[test]
    fn a_folder_that_cannot_be_written_shows_the_write_failure_and_the_game_goes_on() {
        use std::os::unix::fs::PermissionsExt;
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        let folder = dir.0.join("export");
        fs::create_dir_all(&folder).unwrap();
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o555)).unwrap();
        if fs::write(folder.join("probe"), b"x").is_ok() {
            eprintln!("skipped: the process can write into a read-only folder (root)");
            return;
        }
        open(&mut c);
        export(&mut c, "gamePdf");
        fs::set_permissions(&folder, fs::Permissions::from_mode(0o755)).unwrap();
        let s = c.state();
        assert_eq!(s["export"]["text"], "The file could not be written.");
        assert_eq!(s["export"]["ok"], false);
        assert!(files_in(&dir).is_empty());
        assert_eq!(c.game().moves().len(), 26);
    }

    // The same as root (CI): a file sits where the export folder goes.
    #[test]
    fn a_folder_that_cannot_be_created_shows_the_write_failure_and_the_game_goes_on() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(dir.0.join("export"), b"in the way").unwrap();
        open(&mut c);
        export(&mut c, "gamePdf");
        let s = c.state();
        assert_eq!(s["export"]["text"], "The file could not be written.");
        assert_eq!(s["export"]["ok"], false);
        assert_eq!(fs::read(dir.0.join("export")).unwrap(), b"in the way");
        assert_eq!(c.game().moves().len(), 26);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(c.state()["screen"], "games");
    }

    fn pgn_of(c: &mut Controller) -> String {
        export(c, "gamePgn");
        fs::read_to_string(c.state()["export"]["path"].as_str().unwrap()).unwrap()
    }

    #[test]
    fn a_resigned_game_is_a_loss_of_the_user_from_the_menu_and_from_the_archive() {
        for (user, result) in [(Color::White, "0-1"), (Color::Black, "1-0")] {
            let dir = Dir::new();
            let mut c = start(&dir);
            let moves = ["e2e4".to_string(), "e7e5".to_string()];
            c.game = Game::from_uci_moves(user, 1800, user, &moves).unwrap();
            c.game.resign().unwrap();
            c.changed();
            let id = c.game.id().to_string();
            continue_saved(&mut c);
            open(&mut c);
            let live = pgn_of(&mut c);
            cmd(&mut c, json!({"cmd": "back"}));
            open_list(&mut c);
            cmd(&mut c, json!({"cmd": "openGame", "id": id}));
            open(&mut c);
            assert_eq!(c.state()["export"]["subject"], "archive");
            let archived = pgn_of(&mut c);
            for pgn in [live, archived] {
                assert!(pgn.contains(&format!("[Result \"{result}\"]")), "{pgn}");
                assert!(pgn.contains("[Termination \"Resignation\"]"), "{pgn}");
                let you = if user == Color::White {
                    "White"
                } else {
                    "Black"
                };
                assert!(pgn.contains(&format!("[{you} \"You\"]")), "{pgn}");
            }
        }
    }

    #[test]
    fn the_pdf_shows_the_board_as_the_user_sees_it_with_the_last_move() {
        let dir = Dir::new();
        let mut c = start(&dir);
        let moves = ["e2e4".to_string(), "e7e5".to_string()];
        c.game = Game::from_uci_moves(Color::Black, 1800, Color::Black, &moves).unwrap();
        c.changed();
        continue_saved(&mut c);
        open(&mut c);
        for kind in ["gamePdf", "positionPdf"] {
            export(&mut c, kind);
            let bytes = fs::read(c.state()["export"]["path"].as_str().unwrap()).unwrap();
            let checked = crate::export::check::check(&bytes).unwrap();
            let page = String::from_utf8_lossy(&checked.page_contents[0]).into_owned();
            // Black at the bottom: the first file letter under the board is h.
            assert!(page.contains("(h) Tj"), "{kind}");
            assert!(page.find("(h) Tj") < page.find("(a) Tj"), "{kind}");
            // e7 seen from Black: column 3, row 6; x = 102 + 450 + 3, y = 1652 - 1050 + 3.
            assert!(
                page.contains("% last move\n6 w\n555 605 144 144 re\n"),
                "{kind}"
            );
        }
    }

    // Spec scenario "The engine and the board", when no engine move waits on the board.
    #[test]
    fn a_board_moved_during_the_export_has_to_match_the_game_first() {
        let dir = Dir::new();
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        let mut c = Controller::with_opener(settings(&dir), Box::new(opener));
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        connect_board(&mut c);
        let show = |c: &mut Controller, placement: &str| {
            let report = encode_report(&board_from_placement(placement).unwrap()).to_vec();
            for _ in 0..6 {
                state.lock().unwrap().reports.push_back(report.clone());
                c.poll_board();
            }
        };
        const NOW: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR";
        show(&mut c, NOW);
        open(&mut c);
        show(&mut c, AFTER_E4_NF3);
        cmd(&mut c, json!({"cmd": "back"}));
        show(&mut c, AFTER_E4_NF3);
        assert_eq!(c.game().moves(), ["e4", "e5"], "not a move yet");
        show(&mut c, NOW);
        show(&mut c, AFTER_E4_NF3);
        assert_eq!(c.game().moves()[..3], ["e4", "e5", "Nf3"]);
    }

    // A finished game keeps the date it ended on, not the date of the export.
    #[test]
    fn a_finished_game_is_dated_by_its_end() {
        let dir = Dir::new();
        let mut c = start(&dir);
        in_game(&mut c);
        c.game = mate_game(Color::White);
        mv(&mut c, "a1", "a8");
        let id = c.game.id().to_string();
        let entry = c.recent.games.iter_mut().find(|g| g.id == id).unwrap();
        entry.ended_at = 1_800_000_000; // 2027-01-15
        open(&mut c);
        export(&mut c, "gamePgn");
        let path = c.state()["export"]["path"].as_str().unwrap().to_string();
        let pgn = fs::read_to_string(path).unwrap();
        assert!(pgn.contains("[Date \"2027.01.15\"]"), "{pgn}");
    }

    #[test]
    fn a_game_that_ended_is_exported_with_its_result() {
        let dir = Dir::new();
        let mut c = start(&dir);
        in_game(&mut c);
        c.game = mate_game(Color::White);
        mv(&mut c, "a1", "a8");
        open(&mut c);
        export(&mut c, "gamePgn");
        let path = c.state()["export"]["path"].as_str().unwrap().to_string();
        let pgn = fs::read_to_string(path).unwrap();
        assert!(pgn.contains("[Result \"1-0\"]"));
        assert!(pgn.contains("[Termination \"Checkmate\"]"));
        assert!(pgn.contains("[SetUp \"1\"]"));
        assert!(pgn.trim_end().ends_with("1. Ra8# 1-0"), "{pgn}");
    }

    // Spec scenario "Export from the panel": Back returns to the game screen.
    #[test]
    fn back_from_the_game_over_panel_returns_to_the_game_screen() {
        let dir = Dir::new();
        let mut c = start(&dir);
        in_game(&mut c);
        c.game = mate_game(Color::White);
        mv(&mut c, "a1", "a8");
        assert_eq!(c.state()["gameOver"], true);
        open(&mut c);
        assert_eq!(c.state()["screen"], "export");
        cmd(&mut c, json!({"cmd": "back"}));
        let s = c.state();
        assert_eq!(
            (s["screen"].as_str(), s["gameOver"].as_bool()),
            (Some("offline"), Some(true))
        );
    }

    #[test]
    fn the_game_commands_do_nothing_on_the_export_screen_and_bad_kinds_are_ignored() {
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        open(&mut c);
        for command in [
            json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
            json!({"cmd": "resign"}),
            json!({"cmd": "move", "from": "e2", "to": "e4"}),
            json!({"cmd": "export", "kind": "puzzlePdf"}),
            json!({"cmd": "export", "kind": "../../etc/passwd"}),
            json!({"cmd": "export"}),
            json!({"cmd": "export", "kind": 5}),
        ] {
            cmd(&mut c, command);
        }
        assert_eq!(c.state()["screen"], "export");
        assert_eq!(c.game().moves().len(), 26);
        assert!(files_in(&dir).is_empty());
        // And the export commands do nothing off the screen.
        cmd(&mut c, json!({"cmd": "back"}));
        export(&mut c, "gamePdf");
        assert!(files_in(&dir).is_empty());
    }

    // Spec scenario "Nothing is written to the library folder": through the controller, the only
    // new files under the data directory are in `export/`, and the saved game is not touched.
    #[test]
    fn an_export_through_the_controller_writes_only_into_the_export_folder() {
        fn tree(root: &Path) -> Vec<(PathBuf, Vec<u8>)> {
            let mut out = Vec::new();
            let mut stack = vec![root.to_path_buf()];
            while let Some(d) = stack.pop() {
                for e in fs::read_dir(&d).unwrap() {
                    let p = e.unwrap().path();
                    if p.is_dir() {
                        stack.push(p);
                    } else {
                        out.push((p.clone(), fs::read(&p).unwrap()));
                    }
                }
            }
            out.sort();
            out
        }
        let dir = Dir::new();
        let mut c = start(&dir);
        c.game = long_game();
        c.changed();
        let before = tree(&dir.0);
        open(&mut c);
        for kind in ["gamePdf", "gamePgn", "positionPdf"] {
            export(&mut c, kind);
        }
        let after = tree(&dir.0);
        for (path, bytes) in &before {
            assert!(
                after.contains(&(path.clone(), bytes.clone())),
                "{path:?} changed"
            );
        }
        let added: Vec<&PathBuf> = after
            .iter()
            .map(|(p, _)| p)
            .filter(|p| !before.iter().any(|(b, _)| b == *p))
            .collect();
        assert_eq!(added.len(), 3);
        for p in added {
            assert!(p.starts_with(dir.0.join("export")), "{p:?}");
        }
    }
}

// ---- export from the archive viewer, the mistake pages and the puzzle: pdf-export section 5 ----

mod export_plugins {
    use super::*;
    use crate::analysis::store::{self, AnalysisFile, Position as Eval};
    use crate::analysis::uci::Score;
    use crate::export::check;

    const GAME6: [&str; 6] = ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"];

    fn archived(dir: &Dir) -> archive::Entry {
        let moves: Vec<String> = GAME6.iter().map(|m| m.to_string()).collect();
        let game = Game::from_uci_moves(Color::White, 1800, Color::White, &moves).unwrap();
        let mut entry = archive::Entry::from_game(&game, 1_800_000_000).unwrap();
        entry.ended_at = 1_800_000_000;
        archive::store(&dir.0, &entry).unwrap();
        entry
    }

    /// An analysis in which White's 2nd move (ply 2) is a blunder and the 3rd (ply 4) an
    /// inaccuracy; the others are the engine's best.
    fn analysis_for(dir: &Dir, entry: &archive::Entry) {
        let mut file = AnalysisFile::new(entry, "Fake");
        let rows: [(i32, &str); 7] = [
            (0, "e2e4"),
            (0, "e7e5"),
            (0, "d2d4"),
            (300, "b8c6"),
            (0, "d2d4"),
            (100, "a7a6"),
            (0, "d2d4"),
        ];
        for (cp, best) in rows {
            file.positions
                .push(Eval::scored(Score::Cp(cp), best, &[best.to_string()]));
        }
        assert!(file.is_complete());
        store::write(&dir.0, &file).unwrap();
    }

    fn viewer(dir: &Dir, entry: &archive::Entry) -> Controller {
        let mut over = Game::new(Color::White, 1800);
        over.resign().unwrap();
        save::save(&dir.0, &over).unwrap();
        let mut c = start(dir);
        open_list(&mut c);
        cmd(&mut c, json!({"cmd": "openGame", "id": entry.id}));
        assert_eq!(c.state()["screen"], "review", "{}", c.state());
        c
    }

    fn export_files(dir: &Dir) -> Vec<PathBuf> {
        let mut v: Vec<PathBuf> = fs::read_dir(dir.0.join("export"))
            .map(|d| d.map(|e| e.unwrap().path()).collect())
            .unwrap_or_default();
        v.sort();
        v
    }

    fn page_strings(path: &Path) -> Vec<Vec<String>> {
        let bytes = fs::read(path).unwrap();
        let checked = check::check(&bytes).expect("a valid PDF");
        checked
            .page_contents
            .iter()
            .map(|c| {
                check::text_strings(c)
                    .into_iter()
                    .map(|s| s.iter().map(|&b| b as char).collect())
                    .collect()
            })
            .collect()
    }

    #[test]
    fn the_viewer_opens_the_export_of_the_archived_game_and_back_returns_to_it() {
        let dir = Dir::new();
        let entry = archived(&dir);
        let mut c = viewer(&dir, &entry);
        cmd(&mut c, json!({"cmd": "look", "to": 3}));
        let before = c.state();
        assert_eq!(before["exportAvailable"], true);
        open_export(&mut c);
        let s = c.state();
        assert_eq!(s["screen"], "export");
        assert_eq!(s["export"]["subject"], "archive");
        // The position shown is the one of `Position as PDF`: after 3 plies.
        cmd(&mut c, json!({"cmd": "export", "kind": "positionPdf"}));
        let path = PathBuf::from(c.state()["export"]["path"].as_str().unwrap());
        let texts = page_strings(&path);
        // The last move, g1 to f3, is framed.
        let bytes = fs::read(&path).unwrap();
        let page =
            String::from_utf8_lossy(&check::check(&bytes).unwrap().page_contents[0]).into_owned();
        assert!(page.contains("% last move\n6 w\n1005 455 144 144 re\nS\n855 755 144 144 re\n"));
        assert_eq!(texts.len(), 1);
        assert!(
            texts[0].contains(&"Position after move 2".to_string()),
            "{texts:?}"
        );
        assert!(
            texts[0]
                .iter()
                .any(|t| t.starts_with("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/")),
            "{texts:?}"
        );
        // The game's PGN: the stored game, as White, unfinished.
        cmd(&mut c, json!({"cmd": "export", "kind": "gamePgn"}));
        let pgn = fs::read_to_string(c.state()["export"]["path"].as_str().unwrap()).unwrap();
        assert!(pgn.contains("[Date \"2027.01.15\"]"), "{pgn}");
        assert!(pgn.contains("[Result \"*\"]"));
        assert!(pgn.contains("1. e4 e5 2. Nf3 Nc6 3. Bb5 a6"), "{pgn}");
        // Back: the viewer is where it was, the archive and the saved game are untouched.
        cmd(&mut c, json!({"cmd": "back"}));
        let mut after = c.state();
        let mut before = before;
        for s in [&mut before, &mut after] {
            s.as_object_mut().unwrap().remove("export");
        }
        assert_eq!(before, after);
        assert_eq!(archive::load(&dir.0, &entry.id).unwrap(), entry);
    }

    // Spec scenario "Marked mistakes"
    #[test]
    fn a_game_with_an_analysis_gets_one_page_for_each_marked_move_the_largest_drop_first() {
        let dir = Dir::new();
        let entry = archived(&dir);
        analysis_for(&dir, &entry);
        let mut c = viewer(&dir, &entry);
        open_export(&mut c);
        cmd(&mut c, json!({"cmd": "export", "kind": "gamePdf"}));
        let path = PathBuf::from(c.state()["export"]["path"].as_str().unwrap());
        let texts = page_strings(&path);
        // The game page, then the blunder (the larger drop), then the inaccuracy.
        assert_eq!(texts.len(), 3, "{texts:?}");
        assert!(
            texts[1].contains(&"Blunder 2. Nf3 ??".to_string()),
            "{:?}",
            texts[1]
        );
        assert!(
            texts[2].contains(&"Inaccuracy 3. Bb5 ?!".to_string()),
            "{:?}",
            texts[2]
        );
        assert!(texts[1]
            .iter()
            .any(|t| t.starts_with("Played Nf3 (grey arrow)")));
        assert!(texts[1].iter().any(|t| t.contains("Better d4")));
        assert!(texts[1]
            .iter()
            .any(|t| t.starts_with("Evaluation before 0.0, after ")));
        assert!(texts[1].contains(&"Paperchess \u{b7} page 2 of 3".to_string()));
    }

    #[test]
    fn a_game_without_an_analysis_file_gets_no_mistake_pages() {
        let dir = Dir::new();
        let entry = archived(&dir);
        let mut c = viewer(&dir, &entry);
        open_export(&mut c);
        cmd(&mut c, json!({"cmd": "export", "kind": "gamePdf"}));
        let path = PathBuf::from(c.state()["export"]["path"].as_str().unwrap());
        let pages = page_strings(&path);
        assert_eq!(pages.len(), 1);
        // A game that was left is not in progress any more.
        assert!(pages[0].contains(&"Not finished".to_string()), "{pages:?}");
        assert!(!pages[0].contains(&"Game in progress".to_string()));
        assert_eq!(export_files(&dir).len(), 1);
    }

    #[test]
    fn the_running_game_has_no_mistake_pages_and_no_puzzle_button_works_there() {
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        cmd(&mut c, json!({"cmd": "back"}));
        open_export(&mut c);
        cmd(&mut c, json!({"cmd": "export", "kind": "puzzlePdf"}));
        assert!(export_files(&dir).is_empty());
        cmd(&mut c, json!({"cmd": "export", "kind": "gamePdf"}));
        let path = PathBuf::from(c.state()["export"]["path"].as_str().unwrap());
        assert_eq!(page_strings(&path).len(), 1);
    }

    #[test]
    fn export_is_not_offered_on_the_viewer_while_a_lichess_game_is_open() {
        let dir = Dir::new();
        let entry = archived(&dir);
        let mut c = viewer(&dir, &entry);
        c.begin_lock(crate::lichess::marker::Marker::seeking(
            10,
            5,
            false,
            1_800_000_000,
        ))
        .expect("a marker");
        assert_eq!(c.state()["exportAvailable"], false);
        cmd(&mut c, json!({"cmd": "exportOpen"}));
        assert_eq!(c.state()["screen"], "review");
    }

    // The puzzle screen: `Puzzle as PDF` with the solution on page 2
    #[test]
    fn a_puzzle_is_exported_with_its_solution_on_the_second_page() {
        let dir = Dir::new();
        let mut c = start_with_puzzles(&dir);
        open_puzzle(&mut c, "easy", "pin");
        let before = c.state();
        assert_eq!(before["exportAvailable"], true);
        open_export(&mut c);
        let s = c.state();
        assert_eq!(s["screen"], "export");
        assert_eq!(s["export"]["subject"], "puzzle");
        // The game kinds are not for a puzzle.
        cmd(&mut c, json!({"cmd": "export", "kind": "gamePgn"}));
        assert!(export_files(&dir).is_empty());
        cmd(&mut c, json!({"cmd": "export", "kind": "puzzlePdf"}));
        let path = PathBuf::from(c.state()["export"]["path"].as_str().unwrap());
        assert!(path
            .file_name()
            .unwrap()
            .to_str()
            .unwrap()
            .starts_with("puzzle-"));
        let texts = page_strings(&path);
        assert_eq!(texts.len(), 2);
        assert!(
            texts[0].iter().any(|t| t.starts_with("Puzzle \u{97} ")),
            "{texts:?}"
        );
        assert!(
            texts[0].iter().any(|t| t.starts_with("Lichess puzzle ")),
            "{texts:?}"
        );
        let solution = c.puzzles.export_data().unwrap().solution;
        assert!(!solution.is_empty());
        assert!(texts[1].contains(&solution.join(" ")), "{texts:?}");
        assert!(!texts[0].iter().any(|t| t.contains(&solution[0])));
        // Back: the same puzzle is on the screen.
        cmd(&mut c, json!({"cmd": "back"}));
        let after = c.state();
        assert_eq!(after["screen"], "localPuzzle");
        assert_eq!(after["fen"], before["fen"]);
        assert_eq!(after["puzzle"], before["puzzle"]);
    }
}

/// saved-game: A failed offline save is still retried
#[test]
fn a_failed_offline_save_is_still_retried() {
    let dir = Dir::new();
    fs::create_dir_all(&dir.0).unwrap();
    let blocker = dir.0.join("file");
    fs::write(&blocker, b"x").unwrap();
    let mut s = settings(&dir);
    let data = blocker.join("data");
    s.data_dir = data.clone();
    let mut c = Controller::new(s);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
    // The disk comes back: the exit path writes the game, though nothing changed since.
    fs::remove_file(&blocker).unwrap();
    c.shutdown();
    assert!(blocker.join("data/save").exists());
    assert!(!c.game().moves().is_empty());
}

#[test]
fn an_unchanged_offline_game_is_not_written_again_at_the_end() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    mv(&mut c, "e2", "e4");
    wait_until(&mut c, |c| c.game().moves().len() == 2);
    let before = fs::metadata(dir.0.join("save"))
        .unwrap()
        .modified()
        .unwrap();
    std::thread::sleep(Duration::from_millis(20));
    c.shutdown();
    assert_eq!(
        fs::metadata(dir.0.join("save"))
            .unwrap()
            .modified()
            .unwrap(),
        before
    );
}

// ---- the seek screen and a marker that fails after the rename ----

/// A write that errs after the rename leaves a marker file on disk. When `play` cannot take the
/// lock, no file may stay: a marker without a lock would shut offline play out after a restart.
/// The fault comes from a test-only hook in `store.rs`, not from `chmod` (CI runs as root).
#[test]
fn a_seek_screen_whose_marker_write_fails_after_the_rename_leaves_no_marker_file() {
    let dir = Dir::new();
    let mut s = settings(&dir);
    // Nothing is reachable: the menu's name request fails at once.
    s.lichess_url = "http://127.0.0.1:1".to_string();
    crate::lichess::token::save(
        &dir.0,
        &crate::lichess::client::Token::new("lip_abcdefghijklmnop").unwrap(),
        4_000_000_000,
    )
    .unwrap();
    let mut c = Controller::new(s);
    open_setup(&mut c);
    cmd(&mut c, json!({"cmd": "lichess"}));
    assert_eq!(c.state()["screen"], "setup");
    crate::store::tests::FAIL_AFTER_RENAME.with(|f| f.set(true));
    cmd(&mut c, json!({"cmd": "play"}));
    crate::store::tests::FAIL_AFTER_RENAME.with(|f| f.set(false));
    assert_eq!(c.state()["screen"], "setup");
    assert!(!c.lichess_mode());
    assert!(
        !dir.0.join(crate::lichess::marker::FILE).exists(),
        "no marker file without a lock"
    );
    assert_eq!(c.state()["notice"], texts::GAME_NOT_STARTED);
}

// ---- the `players` message (game-screen-players, section 1) ----

fn players(c: &Controller) -> Value {
    c.state()["players"].clone()
}

fn game_with(dir: &Dir, user: Color, strength: u16, sans: &[&str]) -> Controller {
    let sans: Vec<String> = sans.iter().map(|s| s.to_string()).collect();
    let start_fen = Game::new(user, strength).start_fen();
    let g = Game::from_san_moves(user, strength, &start_fen, &sans, false).expect("restores");
    save::save(&dir.0, &g).unwrap();
    start(dir)
}

#[test]
fn the_players_of_a_new_game_against_stockfish_are_named_with_no_captures_or_clock() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "white", 1800);
    let p = players(&c);
    assert_eq!(
        p["white"],
        json!({"name": "You", "kind": "person", "rating": "", "captured": "", "lead": 0, "clock": "", "clockRunning": false})
    );
    assert_eq!(
        p["black"],
        json!({"name": "Stockfish", "kind": "engine", "rating": "1800", "captured": "", "lead": 0, "clock": "", "clockRunning": false})
    );
}

#[test]
fn the_players_show_the_strength_label_at_each_strength() {
    for (strength, label) in [(1320, "1320"), (1800, "1800"), (3190, "3190"), (20, "Max")] {
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", strength);
        assert_eq!(players(&c)["black"]["rating"], label, "{strength}");
    }
}

#[test]
fn the_players_name_the_user_as_black() {
    let dir = Dir::new();
    let mut c = start(&dir);
    new_game(&mut c, "black", 1800);
    let p = players(&c);
    assert_eq!(p["white"]["name"], "Stockfish");
    assert_eq!(p["white"]["kind"], "engine");
    assert_eq!(p["black"]["name"], "You");
    assert_eq!(p["black"]["kind"], "person");
    assert_eq!(p["black"]["rating"], "");
}

#[test]
fn the_players_show_a_capture_and_the_lead() {
    let dir = Dir::new();
    let c = game_with(&dir, Color::White, 1800, &["e4", "d5", "exd5"]);
    let p = players(&c);
    assert_eq!(p["white"]["captured"], "p");
    assert_eq!(p["white"]["lead"], 1);
    assert_eq!(p["black"]["captured"], "");
    assert_eq!(p["black"]["lead"], 0);
}

#[test]
fn the_players_lose_the_capture_with_take_back() {
    let dir = Dir::new();
    let mut c = game_with(&dir, Color::White, 1800, &["e4", "d5", "exd5", "Qxd5"]);
    continue_saved(&mut c);
    assert_eq!(players(&c)["black"]["captured"], "P");
    cmd(&mut c, json!({"cmd": "takeBack"}));
    let p = players(&c);
    assert_eq!(p["white"]["captured"], "");
    assert_eq!(p["black"]["captured"], "");
    assert_eq!(p["white"]["lead"], 0);
}

#[test]
fn a_restored_game_shows_its_captures_in_the_first_state() {
    let dir = Dir::new();
    let c = game_with(&dir, Color::Black, 2100, &["e4", "d5", "exd5", "Qxd5"]);
    let p = players(&c);
    assert_eq!(p["white"]["captured"], "p");
    assert_eq!(p["black"]["captured"], "P");
    assert_eq!(p["black"]["name"], "You");
}

// Spec scenario "An archived game" of the viewing modes (game-screen-players 4.4)
#[test]
fn an_archived_game_shows_the_players_with_the_pieces_taken_up_to_the_move_shown() {
    let dir = Dir::new();
    let id = scholar(&dir);
    let mut c = start(&dir);
    open_list(&mut c);
    open_game(&mut c, &id);
    // The last move, Qxf7#, takes a pawn.
    let p = players(&c);
    assert_eq!(
        p["white"],
        json!({"name": "You", "kind": "person", "rating": "", "captured": "p", "lead": 1, "clock": "", "clockRunning": false})
    );
    assert_eq!(p["black"]["name"], "Stockfish");
    assert_eq!(p["black"]["kind"], "engine");
    assert_eq!(p["black"]["rating"], "1800");
    assert_eq!(p["black"]["captured"], "");
    cmd(&mut c, json!({"cmd": "look", "to": "back"}));
    assert_eq!(c.state()["view"]["ply"], 6);
    let p = players(&c);
    assert_eq!(p["white"]["captured"], "");
    assert_eq!(p["white"]["lead"], 0);
}

#[test]
fn looking_at_an_earlier_move_of_the_running_game_shows_the_pieces_taken_up_to_it() {
    let dir = Dir::new();
    let mut c = game_with(&dir, Color::White, 1800, &["e4", "d5", "exd5", "Qxd5"]);
    assert_eq!(players(&c)["black"]["captured"], "P");
    continue_saved(&mut c);
    cmd(&mut c, json!({"cmd": "look", "to": "back"}));
    assert_eq!(c.state()["view"]["ply"], 3);
    assert_eq!(players(&c)["white"]["captured"], "p");
    assert_eq!(players(&c)["black"]["captured"], "");
}

// ---- menu-navigation, tasks 2.1–2.6: the tree, `back`, origins, Lichess, the save ----

mod menu_navigation {
    use super::*;
    use crate::lichess::client::Reply;
    use crate::lichess::net::NetEvent;

    fn save_token(dir: &Dir) {
        crate::lichess::token::save(
            &dir.0,
            &crate::lichess::client::Token::new("lip_abcdefghijklmnop").unwrap(),
            4_000_000_000,
        )
        .unwrap();
    }

    /// Sign in with a stored name: answer the one name request by hand.
    fn sign_in_with_name(dir: &Dir) -> Controller {
        save_token(dir);
        let mut c = start(dir);
        let net = crate::lichess::net::Net::new(
            "http://127.0.0.1:1",
            crate::lichess::LichessTimings::default(),
        )
        .unwrap();
        let token = c.flow.token().unwrap().clone();
        c.flow.ask_name(&net, token);
        let id = c.flow.name_request_id();
        c.flow.on_event(
            &net,
            NetEvent::Response {
                id,
                result: Ok(Reply {
                    status: 200,
                    retry_after_secs: None,
                    body: br#"{"username":"Alice"}"#.to_vec(),
                }),
            },
        );
        assert_eq!(c.flow.name(), Some("Alice"));
        c
    }

    // ---- 2.1 ----

    #[test]
    fn group_screens_are_opened_from_home() {
        let dir = Dir::new();
        let mut c = start(&dir);
        assert_eq!(screen(&c), "menu");
        cmd(&mut c, json!({"cmd": "openPlay"}));
        assert_eq!(screen(&c), "play");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "menu");
        cmd(&mut c, json!({"cmd": "openPractice"}));
        assert_eq!(screen(&c), "practice");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "menu");
        cmd(&mut c, json!({"cmd": "openGames"}));
        assert_eq!(screen(&c), "games");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "menu");
    }

    #[test]
    fn the_commands_of_each_group_work_only_there() {
        let dir = Dir::new();
        let mut c = start(&dir);
        // On Home only the open commands work.
        let home = c.state();
        for command in [
            json!({"cmd": "continueGame"}),
            json!({"cmd": "setup"}),
            json!({"cmd": "recent"}),
            json!({"cmd": "puzzles"}),
            json!({"cmd": "openings"}),
            json!({"cmd": "exportOpen"}),
            json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        ] {
            cmd(&mut c, command.clone());
            assert_eq!(c.state(), home, "{command} on Home");
        }
        // On Play: its own commands only.
        cmd(&mut c, json!({"cmd": "openPlay"}));
        let play = c.state();
        for command in [
            json!({"cmd": "openPractice"}),
            json!({"cmd": "openGames"}),
            json!({"cmd": "recent"}),
            json!({"cmd": "puzzles"}),
            json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        ] {
            cmd(&mut c, command.clone());
            assert_eq!(screen(&c), "play", "{command} on Play");
        }
        cmd(&mut c, json!({"cmd": "setup"}));
        assert_eq!(screen(&c), "setup");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
        cmd(&mut c, json!({"cmd": "back"}));
        // On Practice: puzzles and openings work, the game's commands do not.
        cmd(&mut c, json!({"cmd": "openPractice"}));
        let before = c.state();
        for command in [
            json!({"cmd": "recent"}),
            json!({"cmd": "continueGame"}),
            json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        ] {
            cmd(&mut c, command.clone());
            assert_eq!(c.state(), before, "{command} on Practice");
        }
        cmd(&mut c, json!({"cmd": "openings"}));
        assert_eq!(screen(&c), "openings");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "practice");
        // On Games: recent and exportOpen work, the others do not.
        cmd(&mut c, json!({"cmd": "back"}));
        cmd(&mut c, json!({"cmd": "openGames"}));
        let before = c.state();
        for command in [
            json!({"cmd": "puzzles"}),
            json!({"cmd": "openings"}),
            json!({"cmd": "continueGame"}),
        ] {
            cmd(&mut c, command.clone());
            assert_eq!(c.state(), before, "{command} on Games");
        }
        cmd(&mut c, json!({"cmd": "recent"}));
        assert_eq!(screen(&c), "recent");
        assert_eq!(play["screen"], "play");
    }

    #[test]
    fn choosing_lichess_sends_nothing() {
        // Signed out: no token, no network handle is even made.
        let dir = Dir::new();
        let mut c = start(&dir);
        open_setup(&mut c);
        cmd(&mut c, json!({"cmd": "lichess"}));
        assert_eq!(screen(&c), "setup");
        assert!(c.net.is_none(), "no network handle while signed out");
        assert_eq!(c.state()["lichess"]["account"], "out");
        // Signed in with a stored name: the name is known, so choosing Lichess sends nothing.
        let dir = Dir::new();
        let mut c = sign_in_with_name(&dir);
        open_setup(&mut c);
        cmd(&mut c, json!({"cmd": "lichess"}));
        assert_eq!(screen(&c), "setup");
        assert!(c.net.is_none(), "no request while the name is stored");
        assert_eq!(c.state()["lichess"]["account"], "in");
        assert_eq!(c.state()["lichess"]["name"], "Alice");
    }

    #[test]
    fn sign_out_on_new_game_keeps_the_saved_game() {
        let dir = Dir::new();
        save_token(&dir);
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        let before = save_bytes(&dir);
        go_home(&mut c);
        open_setup(&mut c);
        cmd(&mut c, json!({"cmd": "signOut"}));
        assert_eq!(c.state()["lichess"]["account"], "out");
        assert_eq!(screen(&c), "setup");
        assert_eq!(save_bytes(&dir), before, "the saved game is untouched");
        assert_eq!(moves(&c), ["e4", "e5"]);
    }

    #[test]
    fn sign_out_is_refused_while_a_seek_is_open() {
        let dir = Dir::new();
        save_token(&dir);
        let mut c = start(&dir);
        c.begin_lock(crate::lichess::marker::Marker::seeking(
            10,
            5,
            false,
            1_800_000_000,
        ))
        .unwrap();
        c.screen = Screen::Seek;
        c.seek.enter();
        c.seek.adopted();
        let before = c.state();
        cmd(&mut c, json!({"cmd": "signOut"}));
        assert_eq!(c.state(), before, "signOut is not for the seek screen");
        assert!(c.flow.is_signed_in());
        assert!(c.lock.is_some(), "the seek keeps its lock");
    }

    // ---- 2.2 ----

    /// The parent of every screen, as the `back` field says it: set the screen, go back, compare.
    #[test]
    fn back_leads_to_the_parent() {
        let parents: [(Screen, &str); 16] = [
            (Screen::Play, "menu"),
            (Screen::Setup, "play"),
            (Screen::Practice, "menu"),
            (Screen::Games, "menu"),
            (Screen::Offline, "play"),
            (Screen::Recent, "games"),
            (Screen::Review, "recent"),
            (Screen::Marks, "review"),
            (Screen::Openings, "practice"),
            (Screen::Opening, "openings"),
            (Screen::Puzzles, "practice"),
            (Screen::LocalPuzzle, "puzzles"),
            (Screen::SignIn, "setup"),
            (Screen::Seek, "setup"),
            (Screen::Export, "games"),
            (Screen::Game, "setup"),
        ];
        assert_eq!(Screen::ALL.len(), 17);
        for (scr, parent) in parents {
            let dir = Dir::new();
            let mut c = start(&dir);
            c.screen = scr;
            if scr == Screen::Game {
                // A game that is over may be left; a running one is 2.5.
                c.play_begin("0123456789abcdef", None);
                c.play_released("Game over");
            }
            cmd(&mut c, json!({"cmd": "back"}));
            assert_eq!(screen(&c), parent, "back from {scr:?}");
        }
    }

    #[test]
    fn every_screen_reaches_home_in_six_steps() {
        for scr in Screen::ALL {
            let dir = Dir::new();
            let mut c = start(&dir);
            c.screen = scr;
            if scr == Screen::Game {
                c.play_begin("0123456789abcdef", None);
                c.play_released("Game over");
            }
            let mut steps = 0;
            while screen(&c) != "menu" && steps < 6 {
                cmd(&mut c, json!({"cmd": "back"}));
                steps += 1;
            }
            assert_eq!(screen(&c), "menu", "{scr:?} reaches Home in {steps} steps");
        }
    }

    #[test]
    fn back_state_is_none_only_on_home() {
        for scr in Screen::ALL {
            let dir = Dir::new();
            let mut c = start(&dir);
            c.screen = scr;
            let back = c.state()["back"].as_str().unwrap().to_string();
            if scr == Screen::Menu {
                assert_eq!(back, "none", "{scr:?}");
            } else {
                assert_eq!(back, "active", "{scr:?}");
            }
        }
    }

    // ---- 2.3 ----

    #[test]
    fn back_from_play_returns_home() {
        let dir = Dir::new();
        let mut c = start(&dir);
        cmd(&mut c, json!({"cmd": "openPlay"}));
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "menu");
    }

    #[test]
    fn back_from_new_game_returns_to_play() {
        let dir = Dir::new();
        let mut c = start(&dir);
        open_setup(&mut c);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
    }

    #[test]
    fn back_from_practice_returns_home() {
        let dir = Dir::new();
        let mut c = start(&dir);
        open_practice(&mut c);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "menu");
    }

    #[test]
    fn back_from_games_returns_home() {
        let dir = Dir::new();
        let mut c = start(&dir);
        open_games(&mut c);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "menu");
    }

    #[test]
    fn back_from_the_game_screen_returns_to_play_and_saves() {
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
        assert_eq!(saved_moves(&dir), ["e4", "e5"]);
    }

    #[test]
    fn back_from_recent_returns_to_games() {
        let dir = Dir::new();
        let mut c = start(&dir);
        open_list(&mut c);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "games");
    }

    #[test]
    fn back_from_the_viewer_returns_to_recent() {
        let dir = Dir::new();
        let id = scholar(&dir);
        let mut c = start(&dir);
        open_game(&mut c, &id);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "recent");
    }

    #[test]
    fn back_from_the_openings_returns_to_practice() {
        let dir = Dir::new();
        let mut c = start(&dir);
        open_openings(&mut c);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "practice");
    }

    #[test]
    fn back_from_an_opening_returns_to_the_list() {
        let dir = Dir::new();
        let mut c = start(&dir);
        open_catalogue(&mut c);
        open_row(&mut c, "italian-game");
        assert_eq!(screen(&c), "opening");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "openings");
    }

    #[test]
    fn back_from_the_puzzles_returns_to_practice() {
        let dir = Dir::new();
        let mut c = start_with_puzzles(&dir);
        open_puzzles(&mut c);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "practice");
    }

    #[test]
    fn back_from_a_puzzle_returns_to_the_list() {
        let dir = Dir::new();
        let mut c = start_with_puzzles(&dir);
        open_puzzle(&mut c, "easy", "any");
        assert_eq!(screen(&c), "localPuzzle");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "puzzles");
    }

    #[test]
    fn back_from_sign_in_returns_to_new_game() {
        let dir = Dir::new();
        let mut c = start(&dir);
        open_setup(&mut c);
        cmd(&mut c, json!({"cmd": "signIn"}));
        assert_eq!(screen(&c), "signIn");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "setup");
    }

    #[test]
    fn back_from_the_seek_choices_returns_to_new_game() {
        let dir = Dir::new();
        save_token(&dir);
        let mut c = start(&dir);
        open_setup(&mut c);
        cmd(&mut c, json!({"cmd": "lichess"}));
        c.screen = Screen::Seek;
        c.seek.enter();
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "setup");
    }

    #[test]
    fn back_from_the_export_returns_to_games() {
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        go_home(&mut c);
        cmd(&mut c, json!({"cmd": "openGames"}));
        cmd(&mut c, json!({"cmd": "exportOpen"}));
        assert_eq!(screen(&c), "export");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "games");
    }

    #[test]
    fn an_old_command_is_ignored_without_a_panic() {
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        let before = c.state();
        for command in [
            json!({"cmd": "menu"}),
            json!({"cmd": "lichessBack"}),
            json!({"cmd": "seekBack"}),
            json!({"cmd": "signInCancel"}),
            json!({"cmd": "exportBack"}),
            json!({"cmd": "puzzleBack"}),
            json!({"cmd": "marksClose"}),
            json!({"cmd": "done"}),
            json!({"cmd": "look", "to": "close"}),
        ] {
            cmd(&mut c, command.clone());
            assert_eq!(c.state(), before, "{command}");
        }
    }

    #[test]
    fn hostile_back_commands_change_nothing() {
        let dir = Dir::new();
        let mut c = start(&dir);
        // On Home, `back` does nothing — twice, and with junk around it.
        let home = c.state();
        for command in [
            json!({"cmd": "back"}),
            json!({"cmd": "back", "extra": 1}),
            json!("back"),
            json!({"cmd": 7}),
        ] {
            cmd(&mut c, command.clone());
            assert_eq!(c.state(), home, "{command}");
        }
        // Away from Home a wrong-typed `cmd` is ignored as well.
        cmd(&mut c, json!({"cmd": "openPlay"}));
        let before = c.state();
        cmd(&mut c, json!({"cmd": null}));
        cmd(&mut c, json!({"cmd": ["back"]}));
        cmd(&mut c, json!({"cmd": {"back": true}}));
        assert_eq!(c.state(), before);
    }

    // ---- 2.4 ----

    #[test]
    fn back_from_the_export_returns_to_where_it_was_opened() {
        // Games, the game screen, the viewer and the puzzle.
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        go_home(&mut c);
        cmd(&mut c, json!({"cmd": "openGames"}));
        cmd(&mut c, json!({"cmd": "exportOpen"}));
        assert_eq!(screen(&c), "export");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "games");

        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        cmd(&mut c, json!({"cmd": "exportOpen"}));
        assert_eq!(screen(&c), "export");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "offline");

        let dir = Dir::new();
        let id = scholar(&dir);
        let mut c = start(&dir);
        open_game(&mut c, &id);
        cmd(&mut c, json!({"cmd": "exportOpen"}));
        assert_eq!(screen(&c), "export");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "review");

        let dir = Dir::new();
        let mut c = start_with_puzzles(&dir);
        open_puzzle(&mut c, "easy", "any");
        cmd(&mut c, json!({"cmd": "exportOpen"}));
        assert_eq!(screen(&c), "export");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "localPuzzle");
    }

    #[test]
    fn back_from_sign_in_returns_to_its_origin() {
        // From New game.
        let dir = Dir::new();
        let mut c = start(&dir);
        open_setup(&mut c);
        cmd(&mut c, json!({"cmd": "signIn"}));
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "setup");
        // From the seek screen.
        let dir = Dir::new();
        let mut c = start(&dir);
        c.sign_in_from_seek = true;
        c.screen = Screen::SignIn;
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "seek");
        // From a game.
        let dir = Dir::new();
        let mut c = start(&dir);
        c.sign_in_from_game = true;
        c.begin_lock(crate::lichess::marker::Marker::game(
            "0123456789abcdef",
            10,
            5,
            false,
            1_800_000_000,
        ))
        .unwrap();
        c.screen = Screen::SignIn;
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "game");
    }

    // ---- 2.5 ----

    fn running_lichess_game(dir: &Dir) -> Controller {
        // A finished save, so the start runs no engine of its own; the marker is on disk before
        // the start, so no engine is started for the Lichess game either.
        let mut over = Game::new(Color::White, 1800);
        over.resign().unwrap();
        save::save(&dir.0, &over).unwrap();
        let marker =
            crate::lichess::marker::Marker::game("0123456789abcdef", 10, 5, false, 1_800_000_000);
        crate::lichess::marker::save(&dir.0, &marker).unwrap();
        let mut c = start(dir);
        c.screen = Screen::Game;
        c.play_begin("0123456789abcdef", None);
        c.begin_lock(marker).unwrap();
        c
    }

    #[test]
    fn back_is_ignored_in_a_running_game() {
        let dir = Dir::new();
        let mut c = running_lichess_game(&dir);
        assert_eq!(c.state()["back"], "inactive");
        let before = c.state();
        for _ in 0..3 {
            cmd(&mut c, json!({"cmd": "back"}));
        }
        assert_eq!(c.state(), before, "nothing is sent or changed");
        assert_eq!(screen(&c), "game");
        assert!(c.lock.is_some());
    }

    #[test]
    fn back_is_ignored_while_a_seek_request_is_open() {
        let dir = Dir::new();
        save_token(&dir);
        let mut c = start(&dir);
        c.begin_lock(crate::lichess::marker::Marker::seeking(
            10,
            5,
            false,
            1_800_000_000,
        ))
        .unwrap();
        c.screen = Screen::Seek;
        c.seek.resumed();
        assert_eq!(c.state()["back"], "inactive");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "seek");
        assert!(c.lock.is_some());
    }

    #[test]
    fn back_after_the_end_leaves_and_drops_the_lock() {
        let dir = Dir::new();
        let mut c = running_lichess_game(&dir);
        c.play_released("Game over");
        assert_eq!(c.state()["back"], "active");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "setup");
        assert!(c.lock.is_none(), "the lock is dropped");
        assert!(!c.play_active());
    }

    #[test]
    fn engine_stays_off_until_play_is_left() {
        let dir = Dir::new();
        let mut c = running_lichess_game(&dir);
        assert!(!c.engine_running(), "no local engine in a Lichess game");
        c.play_released("Game over");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "setup");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
    }

    // ---- 2.6 ----

    #[test]
    fn back_from_the_game_keeps_the_save_byte_identical() {
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        let before = save_bytes(&dir);
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
        assert_eq!(
            save_bytes(&dir),
            before,
            "Back does not write the save again"
        );
    }

    #[test]
    fn back_keeps_a_connected_board() {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        fs::write(dir.0.join("role"), "host").unwrap();
        let mut c = Controller::with_opener(
            settings(&dir),
            Box::new(crate::board::device::FakeOpener::new()),
        );
        new_game(&mut c, "white", 1800);
        connect_board(&mut c);
        assert_eq!(c.state()["board"], "connecting");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
        assert_eq!(
            c.state()["board"],
            "connecting",
            "the board is not touched by Back"
        );
        assert_eq!(fs::read_to_string(dir.0.join("role")).unwrap(), "host");
        cmd(&mut c, json!({"cmd": "continueGame"}));
        assert_eq!(screen(&c), "offline");
        assert_eq!(
            c.state()["board"],
            "connecting",
            "still connected in the game"
        );
    }

    #[test]
    fn back_with_the_engine_busy_plays_the_reply() {
        let dir = Dir::new();
        let mut c = start(&dir);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        assert_eq!(c.state()["engine"], "thinking");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
        wait_until(&mut c, |c| c.game().moves().len() == 2);
        assert_eq!(
            saved_moves(&dir),
            ["e4", "e5"],
            "the reply is played and saved"
        );
        continue_saved(&mut c);
        assert_eq!(moves(&c), ["e4", "e5"]);
    }

    #[test]
    fn back_after_a_failed_save_keeps_the_game() {
        let dir = Dir::new();
        fs::create_dir_all(&dir.0).unwrap();
        let blocker = dir.0.join("file");
        fs::write(&blocker, b"x").unwrap();
        let mut s = settings(&dir);
        s.data_dir = blocker.join("data");
        let mut c = Controller::new(s);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
        assert!(c.dirty, "the unsaved game is still due to be written");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
        assert!(c.dirty, "Back does not clear the pending save");
        assert_eq!(c.game().moves(), ["e4"], "the game is kept in memory");
        assert_eq!(c.state()["gameInProgress"], true);
        assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
    }

    #[test]
    fn back_after_an_engine_crash() {
        let dir = Dir::new();
        let mut s = settings(&dir);
        s.engine_args = vec![OsString::from("/nonexistent/engine.sh")];
        let mut c = Controller::new(s);
        new_game(&mut c, "white", 1800);
        mv(&mut c, "e2", "e4");
        wait_until(&mut c, |c| c.state()["engine"] == "stopped");
        cmd(&mut c, json!({"cmd": "back"}));
        assert_eq!(screen(&c), "play");
        assert_eq!(c.game().moves(), ["e4"], "the move is not lost");
        assert_eq!(c.state()["status"], texts::ENGINE_STOPPED);
    }
}
