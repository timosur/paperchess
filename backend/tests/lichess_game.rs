//! A Lichess game through the controller against the fake Lichess (`lichess-game` and the move
//! scenario of `lichess-network`, tasks 5.2 and 5.3 of `lichess-play`).
//!
//! The game stream really runs against the fake (it stays open and silent); its lines are put into
//! the inbox with `inject_for_test`, so that the test decides when they come. Time that matters
//! (retries after a second, the 3 s judgement, the clock) is passed to `poll_game`; nothing waits
//! longer than about a second.

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fake_lichess::{FakeLichess, Reply, Step};
use paperchess::controller::{Controller, Settings};
use paperchess::lichess::client::{NetError, Token};
use paperchess::lichess::flow::SignInSettings;
use paperchess::lichess::marker::{self, Loaded, Marker};
use paperchess::lichess::net::{NetEvent, StreamEvent, StreamKind};
use paperchess::lichess::token;
use serde_json::{json, Value};

const SEEK: &str = "/api/board/seek";
const EVENTS: &str = "/api/stream/event";
const GAME_ID: &str = "5IrD6Gzz";

fn stream_path() -> String {
    format!("/api/board/game/stream/{GAME_ID}")
}

fn move_path(uci: &str) -> String {
    format!("/api/board/game/{GAME_ID}/move/{uci}")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_millis() as u64
}

struct Rig {
    dir: PathBuf,
    fake: FakeLichess,
    /// Run with the fake engine, so that a start of the engine can be seen.
    engine: bool,
    /// The first wait of the stream's backoff.
    backoff_ms: u64,
    /// The fake engine's delay before it answers `go`, seconds ("" = at once).
    delay: &'static str,
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("pc-game-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let rig = Rig {
            dir,
            fake: FakeLichess::start(),
            engine: false,
            backoff_ms: 50,
            delay: "",
        };
        token::save(
            &rig.dir,
            &Token::new("lip_abcdefghijklmnop").expect("token"),
            now_ms() / 1000 + 1_000_000,
        )
        .expect("token file");
        rig.fake.on(
            "GET",
            "/api/account",
            Reply::json(r#"{"username":"tester"}"#),
        );
        rig.fake.on(
            "GET",
            EVENTS,
            Reply::stream(vec![
                Step::Pause(Duration::from_millis(300)),
                Step::Line(
                    json!({"type":"gameStart","game":{"gameId":GAME_ID,"id":GAME_ID,"color":"white",
                    "source":"lobby","hasMoved":false,"speed":"rapid","rated":false,
                    "status":{"id":20,"name":"started"},"variant":{"key":"standard"}}})
                    .to_string(),
                ),
            ])
            .hold_open(),
        );
        rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
        rig.fake
            .on("GET", &stream_path(), Reply::lines(&[]).hold_open());
        rig
    }

    fn start(&self) -> Controller {
        let mut s = Settings::from_env();
        s.data_dir = self.dir.clone();
        s.engine_path = if self.engine {
            s.engine_args = vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fake_engine.sh")
                    .into_os_string(),
                self.dir.join("engine.log").into_os_string(),
                self.dir.join("engine.pid").into_os_string(),
                self.delay.into(),
            ];
            PathBuf::from("/bin/bash")
        } else {
            PathBuf::from("/nonexistent/engine")
        };
        s.role_available = false;
        s.movetime_ms = Some(100);
        s.puzzles_path =
            PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/puzzles/fixture.tsv");
        s.role_path = self.dir.join("no-role");
        s.lichess_url = self.fake.url();
        s.lichess.backoff_base = Duration::from_millis(self.backoff_ms);
        s.sign_in = SignInSettings {
            bind: "127.0.0.1:0".into(),
            lan_ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        };
        Controller::new(s)
    }

    fn marker(&self) -> Option<Marker> {
        match marker::load(&self.dir) {
            Loaded::Marker(m) => Some(m),
            _ => None,
        }
    }

    /// The moves the fake server received, as `e2e4`.
    fn moves_sent(&self) -> Vec<String> {
        self.fake
            .requests()
            .iter()
            .filter(|r| r.method == "POST" && r.path.contains("/move/"))
            .map(|r| r.path.rsplit('/').next().unwrap_or("").to_string())
            .collect()
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn send(c: &mut Controller, command: Value) {
    c.handle_command(&command.to_string());
}

/// One turn of the loop.
fn turn(c: &mut Controller) {
    drop(c.poll_net());
    c.poll_seek(Instant::now(), now_ms());
    c.poll_game(Instant::now(), now_ms());
}

/// One turn with the clocks `later` ahead (the wall clock too, so that no sleep is seen).
fn turn_later(c: &mut Controller, later: Duration) -> bool {
    drop(c.poll_net());
    c.poll_game(
        Instant::now() + later,
        now_ms() + u64::try_from(later.as_millis()).expect("ms"),
    )
}

fn until(c: &mut Controller, what: &str, done: impl Fn(&Controller) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        turn(c);
        if done(c) {
            return;
        }
        assert!(
            Instant::now() < end,
            "timed out waiting for {what}: {}",
            c.state()["status"]
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn run_for(c: &mut Controller, ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        turn(c);
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Seek, get matched, and wait until the game stream is open and silent.
fn in_game(rig: &Rig) -> Controller {
    let mut c = rig.start();
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(&mut c, json!({"cmd":"lichess"}));
    send(&mut c, json!({"cmd":"play"}));
    send(&mut c, json!({"cmd":"seek","control":"10+5","rated":false}));
    until(&mut c, "the game screen", |c| c.state()["screen"] == "game");
    until(&mut c, "the game stream", |_| {
        !rig.fake.requests_for(&stream_path()).is_empty()
    });
    run_for(&mut c, 150);
    c
}

fn inject(c: &Controller, event: StreamEvent) {
    let net = c.net().expect("a network handle");
    let gen = net.current_gen(StreamKind::Game).expect("a game stream");
    net.inject_for_test(NetEvent::Stream {
        kind: StreamKind::Game,
        gen,
        event,
    });
}

fn inject_line(c: &mut Controller, line: Value) {
    inject(c, StreamEvent::Line(line));
    drop(c.poll_net());
}

fn full(moves: &str, wtime: u64, btime: u64) -> Value {
    json!({"id":GAME_ID,"variant":{"key":"standard","name":"Standard"},"speed":"rapid",
        "rated":false,"createdAt":1796185037532u64,
        "white":{"id":"tester","name":"tester","rating":1710},
        "black":{"id":"bob","name":"Bob","rating":1832},
        "initialFen":"startpos","clock":{"initial":600000,"increment":5000},
        "type":"gameFull",
        "state":{"type":"gameState","moves":moves,"wtime":wtime,"btime":btime,
            "winc":5000,"binc":5000,"status":"started"}})
}

fn state_line(moves: &str, wtime: u64, btime: u64) -> Value {
    json!({"type":"gameState","moves":moves,"wtime":wtime,"btime":btime,
        "winc":5000,"binc":5000,"status":"started"})
}

fn legal(c: &Controller) -> Vec<String> {
    c.state()["legalMoves"]
        .as_array()
        .expect("legalMoves")
        .iter()
        .map(|m| m.as_str().expect("text").to_string())
        .collect()
}

fn status(c: &Controller) -> String {
    c.state()["status"].as_str().unwrap_or("").to_string()
}

fn fen_board(c: &Controller) -> String {
    c.state()["fen"]
        .as_str()
        .unwrap_or("")
        .split(' ')
        .next()
        .unwrap_or("")
        .to_string()
}

fn clocks(c: &Controller) -> (String, String) {
    let l = &c.state()["lichess"]["clocks"];
    (
        l["opponent"].as_str().unwrap_or("").to_string(),
        l["own"].as_str().unwrap_or("").to_string(),
    )
}

fn tap(c: &mut Controller, from: &str, to: &str) {
    send(c, json!({"cmd":"move","from":from,"to":to}));
}

/// A game in which the user (White) is to move at the start.
fn started(rig: &Rig) -> Controller {
    let mut c = in_game(rig);
    inject_line(&mut c, full("", 600_000, 600_000));
    assert_eq!(c.state()["screen"], "game");
    c
}

// ---- lichess-game: the game follows the server (the stream thread and the mode) ----

#[test]
fn the_game_screen_shows_the_game_of_the_stream_and_no_engine_runs() {
    let mut rig = Rig::new("shows");
    rig.engine = true;
    let c = started(&rig);
    let s = c.state();
    assert_eq!(s["status"], "Your move.");
    assert_eq!(s["userColour"], "white");
    assert_eq!(s["lichess"]["opponent"], "Bob (1832)");
    assert_eq!(s["lichess"]["own"], "You (1710)");
    assert_eq!(s["lichess"]["info"], "Rapid 10 + 5 · casual");
    assert_eq!(s["engine"], "idle");
    assert_eq!(legal(&c).len(), 20);
    assert!(!c.engine_running());
}

#[test]
fn each_colour_of_a_lichess_game_gets_its_own_clock_text() {
    let rig = Rig::new("players-clock-side");
    let mut c = started(&rig);
    inject_line(&mut c, state_line("e2e4 e7e5", 600_000, 540_000));
    let s = c.state();
    assert_ne!(
        s["lichess"]["clocks"]["own"], s["lichess"]["clocks"]["opponent"],
        "{s}"
    );
    // The user is White in this rig.
    assert_eq!(
        s["players"]["white"]["clock"],
        s["lichess"]["clocks"]["own"]
    );
    assert_eq!(
        s["players"]["black"]["clock"],
        s["lichess"]["clocks"]["opponent"]
    );
}

#[test]
fn the_players_of_a_lichess_game_carry_names_ratings_and_clocks() {
    let rig = Rig::new("players");
    let mut c = started(&rig);
    let p = c.state()["players"].clone();
    assert_eq!(
        p["white"],
        json!({"name": "You", "kind": "person", "rating": "1710", "captured": "", "lead": 0, "clock": c.state()["lichess"]["clocks"]["own"], "clockRunning": false})
    );
    assert_eq!(p["black"]["name"], "Bob");
    assert_eq!(p["black"]["rating"], "1832");
    assert_eq!(
        p["black"]["clock"],
        c.state()["lichess"]["clocks"]["opponent"]
    );
    // After two plies the clock of the side to move runs.
    inject_line(&mut c, state_line("e2e4 e7e5", 600_000, 600_000));
    let p = c.state()["players"].clone();
    assert_eq!(p["white"]["clockRunning"], true);
    assert_eq!(p["black"]["clockRunning"], false);
}

#[test]
fn the_players_of_a_lichess_game_count_a_pending_capture_and_the_server_s_captures() {
    let rig = Rig::new("players-capture");
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    inject_line(&mut c, state_line("e2e4 d7d5", 600_000, 600_000));
    assert_eq!(c.state()["players"]["white"]["captured"], "");
    tap(&mut c, "e4", "d5");
    assert_eq!(c.state()["lichess"]["pending"], true);
    let p = c.state()["players"].clone();
    assert_eq!(p["white"]["captured"], "p");
    assert_eq!(p["white"]["lead"], 1);
    assert_eq!(p["black"]["lead"], 0);
    inject_line(&mut c, state_line("e2e4 d7d5 e4d5", 600_000, 600_000));
    assert_eq!(c.state()["players"]["white"]["captured"], "p");
}

#[test]
fn the_players_of_a_lichess_game_keep_a_hostile_name_short() {
    let rig = Rig::new("players-hostile");
    let mut c = in_game(&rig);
    let long = "x".repeat(5000);
    for name in [long.as_str(), "ünï\u{202e}<b>", "a\u{0}b", ""] {
        let mut line = full("", 600_000, 600_000);
        line["black"]["name"] = json!(name);
        inject_line(&mut c, line);
        let shown = c.state()["players"]["black"]["name"].clone();
        let shown = shown.as_str().expect("a name");
        assert!(shown.chars().count() <= 30, "{name:?} -> {shown:?}");
        assert_eq!(shown, "Opponent", "{name:?}");
    }
}

#[test]
fn the_opponents_move_comes_with_the_game_state_and_opens_the_moves_of_the_user() {
    let rig = Rig::new("opponent");
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    inject_line(&mut c, state_line("e2e4", 600_000, 600_000));
    assert!(legal(&c).is_empty(), "the opponent is to move");
    inject_line(&mut c, state_line("e2e4 e7e5", 600_000, 600_000));
    assert!(legal(&c).contains(&"g1f3".to_string()));
    assert_eq!(c.state()["lastMove"], json!({"from":"e7","to":"e5"}));
    assert_eq!(c.state()["moves"], json!(["e4", "e5"]));
}

#[test]
fn a_stream_that_ends_is_opened_again_and_its_game_full_replaces_the_game() {
    let rig = Rig::new("reconnect");
    rig.fake.on_seq(
        "GET",
        &stream_path(),
        vec![
            Reply::lines(&[&full("", 600_000, 600_000).to_string()]),
            Reply::stream(vec![Step::Line(full("e2e4", 590_000, 600_000).to_string())]).hold_open(),
        ],
    );
    let mut c = in_game(&rig);
    until(&mut c, "the second stream", |c| {
        c.state()["moves"] == json!(["e4"])
    });
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 2);
    until(&mut c, "the stream is up again", |c| {
        c.state()["lichess"]["connected"] == true
    });
    assert_eq!(status(&c), "Waiting for Bob…");
}

#[test]
fn a_game_the_app_cannot_play_is_shown_as_such_and_its_stream_is_not_opened_again() {
    let rig = Rig::new("variant");
    let mut c = in_game(&rig);
    let mut line = full("", 600_000, 600_000);
    line["variant"]["key"] = json!("chess960");
    inject_line(&mut c, line);
    assert_eq!(
        status(&c),
        "This Lichess game cannot be played here. Open it on lichess.org."
    );
    assert!(legal(&c).is_empty());
    run_for(&mut c, 300);
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 1);
}

#[test]
fn messages_that_do_not_fit_the_game_three_times_in_a_row_make_it_unreadable() {
    let rig = Rig::new("hostile");
    let mut c = started(&rig);
    for _ in 0..3 {
        // A bad message restarts the stream; the next line comes on the new one.
        until(&mut c, "the stream", |c| {
            c.net()
                .is_some_and(|n| n.current_gen(StreamKind::Game).is_some())
        });
        inject_line(&mut c, state_line("e2e5", 600_000, 600_000));
    }
    assert_eq!(status(&c), "Lichess sent a game the app cannot read.");
    assert!(legal(&c).is_empty());
    assert!(fen_board(&c).starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"));
}

// ---- lichess-game: the user's move ----

#[test]
fn a_move_by_touch_is_shown_at_once_sent_once_and_pending_until_the_game_state_has_it() {
    let rig = Rig::new("touch");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    assert!(fen_board(&c).starts_with("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR"));
    assert_eq!(c.state()["lichess"]["pending"], true);
    assert!(legal(&c).is_empty(), "no second move while one is pending");
    tap(&mut c, "d2", "d4");
    until(&mut c, "the move request", |_| rig.moves_sent().len() == 1);
    run_for(&mut c, 200);
    assert_eq!(rig.moves_sent(), vec!["e2e4"]);
    assert_eq!(c.state()["lichess"]["pending"], true, "still pending");
    inject_line(&mut c, state_line("e2e4", 600_000, 600_000));
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(rig.moves_sent(), vec!["e2e4"]);
    assert_eq!(status(&c), "Waiting for Bob…");
}

#[test]
fn a_move_when_it_is_not_the_users_turn_is_refused_and_nothing_is_sent() {
    let rig = Rig::new("turn");
    let mut c = started(&rig);
    inject_line(&mut c, state_line("e2e4", 600_000, 600_000));
    let before = c.state()["fen"].clone();
    tap(&mut c, "d2", "d4");
    tap(&mut c, "e7", "e5");
    run_for(&mut c, 200);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(c.state()["fen"], before);
    assert_eq!(c.state()["screen"], "game");
}

#[test]
fn a_move_that_is_not_legal_is_refused_and_nothing_is_sent() {
    let rig = Rig::new("illegal");
    let mut c = started(&rig);
    tap(&mut c, "e2", "e5");
    send(&mut c, json!({"cmd":"move","from":"e2"}));
    run_for(&mut c, 200);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(c.state()["lichess"]["pending"], false);
}

#[test]
fn a_400_takes_the_position_back_to_the_servers_and_says_so() {
    let rig = Rig::new("refused");
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(400));
    let mut c = started(&rig);
    let before = c.state()["fen"].clone();
    tap(&mut c, "e2", "e4");
    assert_ne!(c.state()["fen"], before);
    until(&mut c, "the refusal", |c| {
        status(c) == "Lichess did not accept your move."
    });
    assert_eq!(c.state()["fen"], before);
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(legal(&c).len(), 20, "the user may try another move");
    assert_eq!(rig.moves_sent().len(), 1, "not sent again");
}

/// A reply that fails on the way: the connection drops in the middle of the answer.
fn broken() -> Reply {
    Reply::stream(vec![Step::DropMidLine("{".into())])
}

#[test]
fn a_move_that_fails_on_the_way_is_sent_twice_more_then_waits_for_the_next_game_full() {
    let rig = Rig::new("unsent");
    rig.fake.on_seq(
        "POST",
        &move_path("e2e4"),
        vec![broken(), broken(), broken(), Reply::json("{}")],
    );
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    until(&mut c, "the first try", |_| rig.moves_sent().len() == 1);
    // The retry is a second later: not before.
    run_for(&mut c, 200);
    assert_eq!(rig.moves_sent().len(), 1);
    for tries in 2..=3 {
        for _ in 0..50 {
            turn_later(&mut c, Duration::from_secs(2 * (tries - 1)));
            std::thread::sleep(Duration::from_millis(10));
            if rig.moves_sent().len() == tries as usize {
                break;
            }
        }
        assert_eq!(rig.moves_sent().len(), tries as usize, "try {tries}");
    }
    until(&mut c, "the status", |c| {
        status(c) == "Your move was not sent yet. Reconnecting…"
    });
    run_for(&mut c, 100);
    assert_eq!(rig.moves_sent().len(), 3, "no fourth try by itself");
    assert!(fen_board(&c).contains("4P3"), "the move stays on the board");
    // The next gameFull: the server has the position before the move and it is the user's turn.
    inject_line(&mut c, full("", 600_000, 600_000));
    until(&mut c, "the fourth try", |_| rig.moves_sent().len() == 4);
    inject_line(&mut c, state_line("e2e4", 600_000, 600_000));
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(status(&c), "Waiting for Bob…");
}

#[test]
fn an_unsent_move_is_dropped_when_the_next_game_full_has_other_moves() {
    let rig = Rig::new("dropped");
    rig.fake.on("POST", &move_path("e2e4"), broken());
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    for tries in 1..=3usize {
        for _ in 0..100 {
            turn_later(&mut c, Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
            if rig.moves_sent().len() >= tries {
                break;
            }
        }
    }
    until(&mut c, "the status", |c| {
        status(c) == "Your move was not sent yet. Reconnecting…"
    });
    until(&mut c, "the stream again", |c| {
        c.net()
            .is_some_and(|n| n.current_gen(StreamKind::Game).is_some())
    });
    inject_line(&mut c, full("d2d4 d7d5", 600_000, 600_000));
    assert_eq!(status(&c), "Your move was not played.");
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(c.state()["moves"], json!(["d4", "d5"]));
    assert_eq!(rig.moves_sent().len(), 3, "never sent again");
}

/// The first try fails on the way and the retry answers `400`.
fn retried_and_refused(tag: &str) -> (Rig, Controller) {
    let (rig, c, _) = retried_and_refused_within(tag, 300);
    (rig, c)
}

/// The same, with `settle_ms` for the `400` to come in; the instant after it is returned.
fn retried_and_refused_within(tag: &str, settle_ms: u64) -> (Rig, Controller, Instant) {
    let rig = Rig::new(tag);
    rig.fake.on_seq(
        "POST",
        &move_path("e2e4"),
        vec![broken(), Reply::status(400)],
    );
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    until(&mut c, "the first try", |_| rig.moves_sent().len() == 1);
    for _ in 0..100 {
        turn_later(&mut c, Duration::from_millis(1500));
        std::thread::sleep(Duration::from_millis(10));
        if rig.moves_sent().len() == 2 {
            break;
        }
    }
    assert_eq!(rig.moves_sent().len(), 2);
    // Let the `400` come in without moving the clock far.
    run_for(&mut c, settle_ms);
    let settled = Instant::now();
    (rig, c, settled)
}

#[test]
fn a_400_after_a_retried_move_shows_no_error_when_the_next_state_has_the_move() {
    let (_rig, mut c) = retried_and_refused("retried-ok");
    assert_eq!(
        c.state()["lichess"]["pending"],
        true,
        "judged, not reverted"
    );
    assert_ne!(status(&c), "Lichess did not accept your move.");
    inject_line(&mut c, state_line("e2e4", 590_000, 600_000));
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(status(&c), "Waiting for Bob…");
    assert!(fen_board(&c).contains("4P3"), "the move stays played");
}

#[test]
fn a_400_after_a_retried_move_reverts_when_the_next_state_lacks_the_move() {
    let (_rig, mut c) = retried_and_refused("retried-absent");
    let mut line = state_line("", 600_000, 600_000);
    line["wdraw"] = json!(false);
    inject_line(&mut c, line);
    assert_eq!(status(&c), "Lichess did not accept your move.");
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert!(!fen_board(&c).contains("4P3"));
}

#[test]
fn a_400_after_a_retried_move_reverts_after_three_seconds_without_a_state() {
    let (_rig, mut c) = retried_and_refused("retried-timeout");
    assert_eq!(c.state()["lichess"]["pending"], true);
    // Not yet at 2 s of test time past the answer, then at 5 s.
    turn_later(&mut c, Duration::from_millis(1600));
    assert_eq!(c.state()["lichess"]["pending"], true);
    turn_later(&mut c, Duration::from_secs(6));
    assert_eq!(status(&c), "Lichess did not accept your move.");
    assert_eq!(c.state()["lichess"]["pending"], false);
}

#[test]
fn moves_are_refused_and_legal_moves_empty_while_the_stream_is_down() {
    let rig = Rig::new("down");
    let mut c = started(&rig);
    assert_eq!(legal(&c).len(), 20);
    inject(&c, StreamEvent::Failed(NetError::Io));
    drop(c.poll_net());
    assert!(legal(&c).is_empty());
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    tap(&mut c, "e2", "e4");
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(c.state()["lichess"]["pending"], false);
    // The clocks keep their place and the stream comes back by itself.
    until(&mut c, "the stream again", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
}

/// A game with a white pawn on a7 that can take the knight on b8, White to move.
const PROMOTION: &str = "a2a4 b7b5 a4b5 a7a6 b5a6 c7c6 a6a7 d7d5";

#[test]
fn a_pawn_on_the_last_rank_is_moved_with_the_chosen_piece() {
    let rig = Rig::new("promotion");
    rig.fake
        .on("POST", &move_path("a7b8n"), Reply::json(r#"{"ok":true}"#));
    let mut c = in_game(&rig);
    inject_line(&mut c, full(PROMOTION, 600_000, 600_000));
    let l = legal(&c);
    for piece in ["q", "r", "b", "n"] {
        assert!(l.contains(&format!("a7b8{piece}")), "{piece}");
    }
    assert!(!l.contains(&"a7b8".to_string()));
    // No piece: nothing is played and nothing is sent.
    tap(&mut c, "a7", "b8");
    assert_eq!(c.state()["lichess"]["pending"], false);
    send(
        &mut c,
        json!({"cmd":"move","from":"a7","to":"b8","promotion":"n"}),
    );
    until(&mut c, "the request", |_| !rig.moves_sent().is_empty());
    assert_eq!(rig.moves_sent(), vec!["a7b8n"]);
    assert!(
        fen_board(&c).starts_with("rNbqkbnr"),
        "the knight stands on b8"
    );
}

// ---- lichess-network ----

#[test]
fn a_429_to_a_move_shows_the_wait_sends_the_move_once_after_it_and_keeps_the_stream() {
    let rig = Rig::new("limited");
    rig.fake.on_seq(
        "POST",
        &move_path("e2e4"),
        vec![Reply::too_many(60), Reply::json("{}")],
    );
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    until(&mut c, "the wait text", |c| {
        status(c) == "Lichess asked the app to wait. Trying again in about 1 min."
    });
    assert_eq!(c.state()["lichess"]["pending"], true);
    run_for(&mut c, 300);
    assert_eq!(rig.moves_sent().len(), 1, "nothing is sent during the wait");
    // 30 s of test time: still waiting. 61 s: sent once.
    turn_later(&mut c, Duration::from_secs(30));
    assert_eq!(rig.moves_sent().len(), 1);
    for _ in 0..100 {
        turn_later(&mut c, Duration::from_secs(61));
        std::thread::sleep(Duration::from_millis(10));
        if rig.moves_sent().len() == 2 {
            break;
        }
    }
    assert_eq!(rig.moves_sent().len(), 2);
    run_for(&mut c, 300);
    assert_eq!(rig.moves_sent().len(), 2, "once");
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 1);
    assert_eq!(c.state()["lichess"]["connected"], true);
    assert!(c.state()["lichess"]["pending"] == true);
}

// ---- lichess-auth: a 401 ----

#[test]
fn a_401_to_a_move_ends_the_sign_in_keeps_the_marker_and_takes_the_move_back() {
    let rig = Rig::new("unauthorized");
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(401));
    let mut c = started(&rig);
    let before = c.state()["fen"].clone();
    tap(&mut c, "e2", "e4");
    until(&mut c, "the token text", |c| {
        status(c) == "Your Lichess sign-in is no longer valid."
    });
    assert_eq!(c.state()["fen"], before);
    assert!(legal(&c).is_empty());
    assert!(rig.marker().is_some(), "the game's marker stays");
    assert_eq!(c.state()["screen"], "game");
}

// ---- lichess-game: the clock ----

fn secs(s: f64) -> Duration {
    Duration::from_secs_f64(s)
}

/// A game after two plies with White to move and the given time on White's clock.
fn running(rig: &Rig, wtime: u64) -> Controller {
    let mut c = in_game(rig);
    inject_line(&mut c, full("e2e4 e7e5", wtime, 600_000));
    c
}

#[test]
fn a_running_clock_shows_minutes_above_two_minutes_and_changes_once_at_each_step() {
    let rig = Rig::new("minutes");
    let mut c = running(&rig, 183_000);
    assert_eq!(clocks(&c), ("10 min".into(), "3 min".into()));
    assert!(!turn_later(&mut c, secs(1.0)), "no message between");
    assert!(!turn_later(&mut c, secs(2.5)));
    assert!(turn_later(&mut c, secs(3.5)), "one message at 2 min");
    assert_eq!(clocks(&c).1, "2 min");
    assert!(!turn_later(&mut c, secs(4.0)));
    assert!(!turn_later(&mut c, secs(60.0)));
    assert!(turn_later(&mut c, secs(64.0)), "one message at 1:55");
    assert_eq!(clocks(&c).1, "1:55");
    assert_eq!(clocks(&c).0, "10 min", "the other box does not move");
}

#[test]
fn a_clock_below_two_minutes_changes_in_steps_of_five_seconds() {
    let rig = Rig::new("five");
    let mut c = running(&rig, 97_000);
    assert_eq!(clocks(&c).1, "1:35");
    assert!(
        !turn_later(&mut c, secs(1.5)),
        "96 s: still 1:35 (rounded down)"
    );
    assert_eq!(clocks(&c).1, "1:35");
    assert!(turn_later(&mut c, secs(2.5)), "94.5 s");
    assert_eq!(clocks(&c).1, "1:30");
    assert!(!turn_later(&mut c, secs(6.0)));
    assert!(turn_later(&mut c, secs(7.5)));
    assert_eq!(clocks(&c).1, "1:25");
}

#[test]
fn the_last_twenty_seconds_show_whole_seconds() {
    let rig = Rig::new("whole");
    let mut c = running(&rig, 17_400);
    assert_eq!(clocks(&c).1, "0:17");
    assert!(!turn_later(&mut c, secs(0.3)));
    assert!(turn_later(&mut c, secs(0.5)));
    assert_eq!(clocks(&c).1, "0:16");
    assert!(turn_later(&mut c, secs(1.5)));
    assert_eq!(clocks(&c).1, "0:15");
}

#[test]
fn a_server_event_resets_the_clock_and_leaves_the_other_box_alone() {
    let rig = Rig::new("reset");
    let mut c = in_game(&rig);
    // Black is to move with 59 s left.
    inject_line(&mut c, full("e2e4 e7e5 g1f3", 600_000, 59_900));
    assert_eq!(clocks(&c), ("0:55".into(), "10 min".into()));
    turn_later(&mut c, secs(1.0));
    // A draw offer arrives with a new `btime`: the box shows it at once.
    let mut line = state_line("e2e4 e7e5 g1f3", 600_000, 301_000);
    line["bdraw"] = json!(true);
    inject_line(&mut c, line);
    assert_eq!(clocks(&c), ("5 min".into(), "10 min".into()));
}

#[test]
fn no_clock_counts_down_before_both_sides_have_moved() {
    let rig = Rig::new("before");
    let mut c = started(&rig);
    assert_eq!(clocks(&c), ("10 min".into(), "10 min".into()));
    assert!(!turn_later(&mut c, secs(65.0)));
    assert_eq!(clocks(&c), ("10 min".into(), "10 min".into()));
    inject_line(&mut c, state_line("e2e4", 600_000, 600_000));
    assert!(!turn_later(&mut c, secs(65.0)), "one ply: still stopped");
    assert_eq!(clocks(&c), ("10 min".into(), "10 min".into()));
}

#[test]
fn a_clock_that_reaches_zero_says_so_and_waits_for_the_server_to_end_the_game() {
    let rig = Rig::new("timeup");
    let mut c = running(&rig, 2_000);
    assert!(turn_later(&mut c, secs(2.5)));
    assert_eq!(clocks(&c).1, "0:00");
    assert_eq!(status(&c), "Time is up — waiting for Lichess.");
    assert_eq!(c.state()["gameOver"], false);
    assert!(
        !turn_later(&mut c, secs(30.0)),
        "the display does not change"
    );
    assert!(!legal(&c).is_empty(), "the game is not ended by the app");
    let mut line = state_line("e2e4 e7e5", 0, 600_000);
    line["status"] = json!("outoftime");
    line["winner"] = json!("black");
    inject_line(&mut c, line);
    assert_eq!(status(&c), "Time is up — Bob wins.");
    assert_eq!(c.state()["gameOver"], true);
}

#[test]
fn the_time_the_tablet_slept_is_taken_from_the_running_clock() {
    let rig = Rig::new("slept");
    let mut c = running(&rig, 183_000);
    // The wall clock jumps 20 s more than the monotonic one.
    let wall = now_ms() + 20_000;
    c.poll_game(Instant::now(), wall);
    assert_eq!(clocks(&c).1, "2 min", "163 s");
    c.poll_game(Instant::now() + secs(1.0), wall + 1_000);
    assert_eq!(clocks(&c).1, "2 min");
}

// ---- the user's side ----

#[test]
fn the_users_side_comes_from_the_game_start_when_the_name_could_not_be_fetched() {
    let rig = Rig::new("side");
    rig.fake.on("GET", "/api/account", Reply::status(503));
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(300)),
            Step::Line(
                json!({"type":"gameStart","game":{"gameId":GAME_ID,"id":GAME_ID,"color":"white",
                "source":"lobby","hasMoved":false,"speed":"rapid","rated":false,
                "status":{"id":20,"name":"started"},"variant":{"key":"standard"}}})
                .to_string(),
            ),
        ])
        .hold_open(),
    );
    let c = started(&rig);
    assert_eq!(status(&c), "Your move.");
    assert_eq!(c.state()["userColour"], "white");
    assert_eq!(legal(&c).len(), 20);
}

// ---- the moves: an unsent move with the stream up ----

#[test]
fn a_move_that_failed_three_times_on_a_healthy_stream_is_sent_again_after_the_stream_restarts() {
    let rig = Rig::new("unsent-up");
    rig.fake.on_seq(
        "POST",
        &move_path("e2e4"),
        vec![
            Reply::status(502),
            Reply::status(502),
            Reply::status(502),
            Reply::json("{}"),
        ],
    );
    rig.fake.on_seq(
        "GET",
        &stream_path(),
        vec![
            Reply::lines(&[]).hold_open(),
            Reply::stream(vec![Step::Line(full("", 600_000, 600_000).to_string())]).hold_open(),
        ],
    );
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    for tries in 1..=3usize {
        for _ in 0..100 {
            turn_later(&mut c, Duration::from_secs(10 * tries as u64));
            std::thread::sleep(Duration::from_millis(10));
            if rig.moves_sent().len() >= tries {
                break;
            }
        }
    }
    // The stream is up all the time; nobody injects a `gameFull`.
    for _ in 0..200 {
        turn_later(&mut c, Duration::from_secs(60));
        std::thread::sleep(Duration::from_millis(10));
        if rig.moves_sent().len() == 4 {
            break;
        }
    }
    assert_eq!(
        rig.fake.requests_for(&stream_path()).len(),
        2,
        "a new stream"
    );
    assert_eq!(rig.moves_sent().len(), 4, "the move is sent once more");
}

#[test]
fn a_move_judged_while_the_stream_is_down_is_not_taken_back_before_the_next_game_full() {
    let (_rig, mut c) = retried_and_refused("judged-down");
    inject(&c, StreamEvent::Failed(NetError::Io));
    drop(c.poll_net());
    turn_later(&mut c, Duration::from_secs(6));
    assert_eq!(
        c.state()["lichess"]["pending"],
        true,
        "not judged without a stream"
    );
    assert_ne!(status(&c), "Lichess did not accept your move.");
    inject_line(&mut c, full("e2e4", 590_000, 600_000));
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(status(&c), "Waiting for Bob…");
    assert!(fen_board(&c).contains("4P3"), "the move stays played");
}

#[test]
fn after_a_reconnect_the_user_may_not_move_before_the_game_full_has_come() {
    let rig = Rig::new("opened");
    let mut c = started(&rig);
    inject(&c, StreamEvent::Failed(NetError::Io));
    drop(c.poll_net());
    until(&mut c, "the stream again", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
    run_for(&mut c, 300);
    assert!(legal(&c).is_empty());
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    inject_line(&mut c, full("", 600_000, 600_000));
    assert_eq!(legal(&c).len(), 20);
}

// ---- hostile lines ----

#[test]
fn a_good_game_full_followed_by_an_illegal_state_in_a_loop_stays_bounded_and_ends_unreadable() {
    let rig = Rig::new("loop");
    let mut c = started(&rig);
    for _ in 0..6 {
        if status(&c) == "Lichess sent a game the app cannot read." {
            break;
        }
        until(&mut c, "the stream", |c| {
            c.net()
                .is_some_and(|n| n.current_gen(StreamKind::Game).is_some())
        });
        inject_line(&mut c, full("", 600_000, 600_000));
        inject_line(&mut c, state_line("e2e5", 600_000, 600_000));
    }
    assert_eq!(status(&c), "Lichess sent a game the app cannot read.");
    assert!(
        rig.fake.requests_for(&stream_path()).len() <= 4,
        "{} stream requests",
        rig.fake.requests_for(&stream_path()).len()
    );
}

#[test]
fn a_game_full_that_does_not_fit_the_wire_restarts_the_stream_and_says_so() {
    let rig = Rig::new("nullmoves");
    let mut c = in_game(&rig);
    let mut line = full("", 600_000, 600_000);
    line["state"]["moves"] = Value::Null;
    inject_line(&mut c, line);
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    until(&mut c, "a new stream", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
}

#[test]
fn a_401_to_another_request_during_a_live_game_shows_the_sign_in_again_state() {
    let rig = Rig::new("late-401");
    // The name request of the menu answers late, when the game is already on.
    rig.fake.on(
        "GET",
        "/api/account",
        Reply::status(401).delay_head(Duration::from_millis(2500)),
    );
    let mut c = started(&rig);
    assert_eq!(status(&c), "Your move.");
    until(&mut c, "the token text", |c| {
        status(c) == "Your Lichess sign-in is no longer valid."
    });
    assert!(legal(&c).is_empty());
    assert!(rig.marker().is_some(), "the game's marker stays");
    assert_eq!(c.state()["screen"], "game");
}

#[test]
fn the_not_played_text_goes_when_a_later_state_changes_the_moves() {
    let rig = Rig::new("not-played-goes");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    until(&mut c, "the move request", |_| rig.moves_sent().len() == 1);
    run_for(&mut c, 200);
    // The server says it does not have the accepted move.
    inject_line(&mut c, full("", 600_000, 600_000));
    assert_eq!(status(&c), "Your move was not played.");
    inject_line(&mut c, state_line("d2d4", 600_000, 600_000));
    assert_ne!(status(&c), "Your move was not played.");
}

// ---- the retry rules, pinned ----

/// Wait until the game stream is open again (after a restart).
fn until_stream(c: &mut Controller) {
    until(c, "the stream", |c| {
        c.net()
            .is_some_and(|n| n.current_gen(StreamKind::Game).is_some())
    });
}

#[test]
fn an_unsent_move_is_not_sent_again_on_a_game_state_but_on_the_next_game_full() {
    let rig = Rig::new("unsent-state");
    rig.fake.on_seq(
        "POST",
        &move_path("e2e4"),
        vec![broken(), broken(), broken(), Reply::json("{}")],
    );
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    for tries in 1..=3usize {
        for _ in 0..100 {
            turn_later(&mut c, Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
            if rig.moves_sent().len() >= tries {
                break;
            }
        }
    }
    until(&mut c, "the status", |c| {
        status(c) == "Your move was not sent yet. Reconnecting…"
    });
    until_stream(&mut c);
    // A state with the same moves (a draw offer, say) does not send it.
    inject_line(&mut c, state_line("", 600_000, 600_000));
    run_for(&mut c, 200);
    assert_eq!(rig.moves_sent().len(), 3);
    assert_eq!(c.state()["lichess"]["pending"], true);
    inject_line(&mut c, full("", 600_000, 600_000));
    until(&mut c, "the fourth try", |_| rig.moves_sent().len() == 4);
}

#[test]
fn a_sent_move_stays_pending_on_a_state_without_it_and_is_taken_back_on_a_game_full() {
    let rig = Rig::new("sent-state");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    until(&mut c, "the move request", |_| rig.moves_sent().len() == 1);
    run_for(&mut c, 200);
    let mut line = state_line("", 600_000, 600_000);
    line["wdraw"] = json!(true);
    inject_line(&mut c, line);
    assert_eq!(c.state()["lichess"]["pending"], true);
    inject_line(&mut c, full("", 600_000, 600_000));
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(status(&c), "Your move was not played.");
}

#[test]
fn a_429_does_not_count_as_a_failed_try() {
    let rig = Rig::new("429-not-failed");
    rig.fake.on_seq(
        "POST",
        &move_path("e2e4"),
        vec![
            Reply::too_many(1),
            Reply::too_many(1),
            Reply::too_many(1),
            Reply::json("{}"),
        ],
    );
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    for _ in 0..300 {
        turn_later(&mut c, Duration::from_secs(120));
        std::thread::sleep(Duration::from_millis(10));
        if rig.moves_sent().len() == 4 {
            break;
        }
    }
    assert_eq!(
        rig.moves_sent().len(),
        4,
        "a fourth request after three 429"
    );
    run_for(&mut c, 200);
    assert_ne!(status(&c), "Your move was not sent yet. Reconnecting…");
    assert_eq!(c.state()["lichess"]["pending"], true);
}

#[test]
fn a_game_state_takes_the_slept_time_out_of_the_later_clock_readings() {
    let rig = Rig::new("slept-state");
    let mut c = running(&rig, 183_000);
    let wall = now_ms() + 20_000;
    c.poll_game(Instant::now(), wall);
    assert_eq!(clocks(&c).1, "2 min", "163 s");
    inject_line(&mut c, state_line("e2e4 e7e5", 183_000, 600_000));
    assert_eq!(clocks(&c).1, "3 min", "the sleep is not taken off again");
}

#[test]
fn a_state_with_fewer_moves_than_before_the_pending_move_takes_it_back() {
    let rig = Rig::new("takeback");
    rig.fake
        .on("POST", &move_path("g1f3"), Reply::json(r#"{"ok":true}"#));
    let mut c = running(&rig, 600_000);
    tap(&mut c, "g1", "f3");
    until(&mut c, "the move request", |_| rig.moves_sent().len() == 1);
    run_for(&mut c, 200);
    inject_line(&mut c, state_line("e2e4", 600_000, 600_000));
    assert_eq!(c.state()["lichess"]["pending"], false);
    assert_eq!(status(&c), "Your move was not played.");
}

#[test]
fn the_judgement_after_a_400_waits_three_seconds() {
    let (_rig, mut c, settled) = retried_and_refused_within("judge-wait", 100);
    let at = |c: &mut Controller, d: Duration| {
        let later = (settled + d).saturating_duration_since(Instant::now());
        turn_later(c, later);
    };
    at(&mut c, Duration::from_millis(2800));
    assert_eq!(c.state()["lichess"]["pending"], true, "2.8 s: not yet");
    at(&mut c, Duration::from_millis(3100));
    assert_eq!(c.state()["lichess"]["pending"], false, "3.1 s: judged");
    assert_eq!(status(&c), "Lichess did not accept your move.");
}

// ---- events of a stream that an earlier event of the same batch stopped ----

#[test]
fn three_bad_states_in_one_batch_do_not_give_the_game_up_at_once() {
    let rig = Rig::new("batch-bad");
    let mut c = started(&rig);
    for _ in 0..3 {
        inject(&c, StreamEvent::Line(state_line("e2e5", 600_000, 600_000)));
    }
    drop(c.poll_net());
    // The first one restarted the stream; the other two belonged to the old one.
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    until(&mut c, "a new stream", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
}

#[test]
fn a_game_full_after_a_wrong_one_in_the_same_batch_is_not_taken_from_the_stopped_stream() {
    let rig = Rig::new("batch-full");
    let mut c = started(&rig);
    let mut wrong = full("", 600_000, 600_000);
    wrong["id"] = json!("zzzzzzzz");
    inject(&c, StreamEvent::Line(wrong));
    inject(&c, StreamEvent::Line(full("", 600_000, 600_000)));
    drop(c.poll_net());
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    assert!(legal(&c).is_empty());
    until(&mut c, "a new stream", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
}

// ---- the stream does not start again at once, whatever the game says ----

/// Run for `ms`; every time a new game stream is current, put `lines` into it.
fn feed_new_streams(c: &mut Controller, ms: u64, lines: &dyn Fn() -> Vec<Value>) {
    let end = Instant::now() + Duration::from_millis(ms);
    let mut last = None;
    while Instant::now() < end {
        turn(c);
        let gen = c.net().and_then(|n| n.current_gen(StreamKind::Game));
        if gen.is_some() && gen != last {
            last = gen;
            for line in lines() {
                inject_line(c, line);
            }
        }
        std::thread::sleep(Duration::from_millis(5));
    }
}

#[test]
fn a_game_full_and_a_good_state_followed_by_a_bad_one_in_a_loop_start_few_streams() {
    let rig = Rig::new("backoff-bad");
    let mut c = started(&rig);
    feed_new_streams(&mut c, 3_000, &|| {
        vec![
            full("", 600_000, 600_000),
            state_line("", 590_000, 600_000),
            state_line("e2e5", 600_000, 600_000),
        ]
    });
    let streams = rig.fake.requests_for(&stream_path()).len();
    assert!(
        (3..=12).contains(&streams),
        "{streams} streams in 3 s (a backoff of 50 ms doubling gives about 7)"
    );
}

#[test]
fn a_move_that_the_server_never_takes_starts_few_streams() {
    let rig = Rig::new("backoff-unsent");
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(502));
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    for tries in 1..=3usize {
        for _ in 0..100 {
            turn_later(&mut c, Duration::from_secs(10));
            std::thread::sleep(Duration::from_millis(10));
            if rig.moves_sent().len() >= tries {
                break;
            }
        }
    }
    feed_new_streams(&mut c, 3_000, &|| vec![full("", 600_000, 600_000)]);
    let streams = rig.fake.requests_for(&stream_path()).len();
    assert!(
        (3..=12).contains(&streams),
        "{streams} streams in 3 s (a backoff of 50 ms doubling gives about 7)"
    );
    assert!(rig.moves_sent().len() >= 4, "the loop did run");
}

// ---- a name that is not known yet is not the game's fault ----

#[test]
fn a_game_without_a_known_side_is_not_given_up_while_the_name_is_missing_and_plays_once_it_comes() {
    let rig = Rig::new("name-unknown");
    rig.fake.on("GET", "/api/account", Reply::status(503));
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(300)),
            Step::Line(
                json!({"type":"gameStart","game":{"gameId":GAME_ID,"id":GAME_ID,
                "source":"lobby","hasMoved":false,"speed":"rapid","rated":false,
                "status":{"id":20,"name":"started"},"variant":{"key":"standard"}}})
                .to_string(),
            ),
        ])
        .hold_open(),
    );
    let mut c = in_game(&rig);
    // The players' names are not the user's: the side cannot be found.
    let mut stranger = full("", 600_000, 600_000);
    stranger["white"]["name"] = json!("someone");
    stranger["black"]["name"] = json!("else");
    feed_new_streams(&mut c, 1_500, &|| vec![stranger.clone()]);
    assert_ne!(status(&c), "Lichess sent a game the app cannot read.");
    // The name arrives.
    rig.fake.on(
        "GET",
        "/api/account",
        Reply::json(r#"{"username":"tester"}"#),
    );
    for _ in 0..16 {
        if status(&c) == "Your move." {
            break;
        }
        feed_new_streams(&mut c, 500, &|| vec![full("", 600_000, 600_000)]);
    }
    assert_eq!(status(&c), "Your move.");
}

// ---- the user's side, the name, a silent stream ----

/// A rig whose `gameStart` says no side and whose name request fails.
fn rig_without_side(tag: &str) -> Rig {
    let rig = Rig::new(tag);
    rig.fake.on("GET", "/api/account", Reply::status(503));
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(300)),
            Step::Line(
                json!({"type":"gameStart","game":{"gameId":GAME_ID,"id":GAME_ID,
                "source":"lobby","hasMoved":false,"speed":"rapid","rated":false,
                "status":{"id":20,"name":"started"},"variant":{"key":"standard"}}})
                .to_string(),
            ),
        ])
        .hold_open(),
    );
    rig
}

#[test]
fn the_name_decides_the_side_when_the_game_start_says_the_other() {
    let rig = Rig::new("side-contradicts");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(300)),
            Step::Line(
                json!({"type":"gameStart","game":{"gameId":GAME_ID,"id":GAME_ID,"color":"black",
                "source":"lobby","hasMoved":false,"speed":"rapid","rated":false,
                "status":{"id":20,"name":"started"},"variant":{"key":"standard"}}})
                .to_string(),
            ),
        ])
        .hold_open(),
    );
    // The name is fetched when the menu opens; the game is read after it.
    let c = started(&rig);
    assert_eq!(c.state()["userColour"], "white");
    assert_eq!(status(&c), "Your move.");
}

#[test]
fn a_game_whose_side_and_name_are_unknown_says_that_it_is_reconnecting() {
    let rig = rig_without_side("name-status");
    let mut c = in_game(&rig);
    let mut stranger = full("", 600_000, 600_000);
    stranger["white"]["name"] = json!("someone");
    stranger["black"]["name"] = json!("else");
    inject_line(&mut c, stranger);
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
}

#[test]
fn a_stream_that_opens_and_sends_no_game_full_is_started_again_after_fifteen_seconds() {
    let rig = Rig::new("silent");
    let mut c = in_game(&rig);
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 1);
    turn_later(&mut c, Duration::from_secs(10));
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 1);
    assert_ne!(status(&c), "No connection to Lichess. Reconnecting…");
    turn_later(&mut c, Duration::from_secs(16));
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    // The backoff holds the new request back until its time.
    for _ in 0..20 {
        turn_later(&mut c, Duration::from_secs(40));
        std::thread::sleep(Duration::from_millis(10));
        if rig.fake.requests_for(&stream_path()).len() >= 2 {
            break;
        }
    }
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 2);
}

// ---- messages of the wrong shape ----

#[test]
fn a_game_state_that_does_not_fit_the_wire_restarts_the_stream_like_a_bad_message() {
    let rig = Rig::new("bad-state-wire");
    let mut c = started(&rig);
    let mut line = state_line("", 600_000, 600_000);
    line["wtime"] = json!("soon");
    inject_line(&mut c, line);
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    assert!(legal(&c).is_empty());
    until(&mut c, "a new stream", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
}

#[test]
fn a_game_full_with_other_moves_takes_the_refusal_notice_away() {
    let rig = Rig::new("notice-full");
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(400));
    let mut c = started(&rig);
    tap(&mut c, "e2", "e4");
    until(&mut c, "the refusal", |c| {
        status(c) == "Lichess did not accept your move."
    });
    inject_line(&mut c, full("d2d4 d7d5", 600_000, 600_000));
    assert_eq!(status(&c), "Your move.");
}

#[test]
fn a_game_full_of_another_game_is_not_taken_and_restarts_the_stream() {
    let rig = Rig::new("other-id");
    let mut c = started(&rig);
    let mut other = full("d2d4 d7d5", 600_000, 600_000);
    other["id"] = json!("zzzzzzzz");
    inject_line(&mut c, other);
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    assert!(fen_board(&c).starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"));
    until(&mut c, "a new stream", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
}

// ---- lichess-game: resign, abort, draws, the end ----

fn act_path(what: &str) -> String {
    format!("/api/board/game/{GAME_ID}/{what}")
}

fn posts(rig: &Rig, what: &str) -> usize {
    rig.fake
        .requests_for(&act_path(what))
        .iter()
        .filter(|r| r.method == "POST")
        .count()
}

/// A `gameState` with `moves`, a status and optionally a winner and draw offers.
fn ended(moves: &str, status: &str, winner: Option<&str>) -> Value {
    let mut line = state_line(moves, 600_000, 600_000);
    line["status"] = json!(status);
    if let Some(w) = winner {
        line["winner"] = json!(w);
    }
    line
}

fn lichess(c: &Controller) -> Value {
    c.state()["lichess"].clone()
}

#[test]
fn resign_sends_the_request_and_the_state_with_the_status_ends_the_game() {
    let rig = Rig::new("resign");
    rig.fake
        .on("POST", &act_path("resign"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    inject_line(&mut c, full("e2e4 e7e5", 600_000, 600_000));
    assert_eq!(lichess(&c)["canResign"], true);
    send(&mut c, json!({"cmd":"resign"}));
    until(&mut c, "the request", |_| posts(&rig, "resign") == 1);
    assert!(
        rig.marker().is_some(),
        "the request alone does not end the game"
    );
    inject_line(&mut c, ended("e2e4 e7e5", "resign", Some("black")));
    assert_eq!(status(&c), "You resigned — Bob wins.");
    assert!(rig.marker().is_none(), "the game is over: the marker goes");
}

#[test]
fn the_user_offers_a_draw_and_the_info_strip_says_so_until_the_next_state() {
    let rig = Rig::new("offer");
    rig.fake
        .on("POST", &act_path("draw/yes"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    let info = lichess(&c)["info"].clone();
    assert_eq!(lichess(&c)["canOfferDraw"], true);
    send(&mut c, json!({"cmd":"drawOffer"}));
    until(&mut c, "the offer", |c| {
        lichess(c)["info"] == "Draw offered."
    });
    assert_eq!(posts(&rig, "draw/yes"), 1);
    assert_eq!(lichess(&c)["canOfferDraw"], false);
    inject_line(&mut c, state_line("", 600_000, 600_000));
    assert_eq!(lichess(&c)["info"], info);
}

#[test]
fn the_user_declines_a_draw_and_the_offer_buttons_go() {
    let rig = Rig::new("decline");
    rig.fake
        .on("POST", &act_path("draw/no"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    let mut offer = state_line("", 600_000, 600_000);
    offer["bdraw"] = json!(true);
    inject_line(&mut c, offer);
    assert_eq!(lichess(&c)["opponentOffersDraw"], true);
    send(&mut c, json!({"cmd":"drawDecline"}));
    until(&mut c, "the request", |_| posts(&rig, "draw/no") == 1);
    assert_eq!(lichess(&c)["opponentOffersDraw"], false);
    assert_eq!(posts(&rig, "draw/yes"), 0);
}

#[test]
fn a_400_to_a_decline_shows_the_opponents_offer_again() {
    let rig = Rig::new("decline-400");
    rig.fake
        .on("POST", &act_path("draw/no"), Reply::status(400));
    let mut c = started(&rig);
    let mut offer = state_line("", 600_000, 600_000);
    offer["bdraw"] = json!(true);
    inject_line(&mut c, offer);
    send(&mut c, json!({"cmd":"drawDecline"}));
    until(&mut c, "the refusal", |_| posts(&rig, "draw/no") == 1);
    until(&mut c, "the offer again", |c| {
        lichess(c)["opponentOffersDraw"] == true
    });
}

#[test]
fn a_new_offer_after_a_decline_is_shown() {
    let rig = Rig::new("decline-new");
    rig.fake
        .on("POST", &act_path("draw/no"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    let mut offer = state_line("", 600_000, 600_000);
    offer["bdraw"] = json!(true);
    inject_line(&mut c, offer.clone());
    send(&mut c, json!({"cmd":"drawDecline"}));
    until(&mut c, "the request", |_| posts(&rig, "draw/no") == 1);
    assert_eq!(lichess(&c)["opponentOffersDraw"], false);
    inject_line(&mut c, state_line("", 600_000, 600_000));
    inject_line(&mut c, offer);
    assert_eq!(lichess(&c)["opponentOffersDraw"], true);
    assert_eq!(lichess(&c)["info"], "Bob offers a draw.");
}

#[test]
fn takeback_proposals_are_ignored() {
    let rig = Rig::new("takeback");
    let mut c = started(&rig);
    let before = (status(&c), lichess(&c));
    let mut line = state_line("", 600_000, 600_000);
    line["btakeback"] = json!(true);
    line["wtakeback"] = json!(true);
    inject_line(&mut c, line);
    run_for(&mut c, 200);
    assert_eq!((status(&c), lichess(&c)), before);
    assert!(rig
        .fake
        .requests()
        .iter()
        .all(|r| r.method != "POST" || r.path == SEEK));
    assert_eq!(legal(&c).len(), 20);
}

#[test]
fn an_abort_that_lichess_refuses_says_so_and_the_game_goes_on() {
    let rig = Rig::new("abort-refused");
    rig.fake.on("POST", &act_path("abort"), Reply::status(400));
    let mut c = started(&rig);
    send(&mut c, json!({"cmd":"abort"}));
    until(&mut c, "the refusal", |c| {
        status(c) == "Lichess did not accept that. Try Resign."
    });
    assert_eq!(legal(&c).len(), 20);
    assert!(rig.marker().is_some());
}

#[test]
fn abort_is_offered_instead_of_resign_before_two_plies_and_ends_the_game() {
    let rig = Rig::new("abort-early");
    rig.fake
        .on("POST", &act_path("abort"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    inject_line(&mut c, full("e2e4", 600_000, 600_000));
    assert_eq!(lichess(&c)["canAbort"], true);
    assert_eq!(lichess(&c)["canResign"], false);
    send(&mut c, json!({"cmd":"abort"}));
    until(&mut c, "the request", |_| posts(&rig, "abort") == 1);
    assert!(
        rig.marker().is_some(),
        "the request alone does not end the game"
    );
    inject_line(&mut c, ended("e2e4", "aborted", None));
    assert_eq!(status(&c), "The game was aborted.");
    assert_eq!(lichess(&c)["canAbort"], false);
    assert!(rig.marker().is_none());
}

#[test]
fn abort_is_gone_and_resign_is_there_at_exactly_two_plies() {
    let rig = Rig::new("two-plies");
    let mut c = started(&rig);
    inject_line(&mut c, full("e2e4 e7e5", 600_000, 600_000));
    assert_eq!(lichess(&c)["canAbort"], false);
    assert_eq!(lichess(&c)["canResign"], true);
}

#[test]
fn a_reconnect_whose_game_full_is_over_deletes_the_marker() {
    let rig = Rig::new("reconnect-over");
    let mut c = started(&rig);
    assert!(rig.marker().is_some());
    inject(&c, StreamEvent::Closed);
    drop(c.poll_net());
    let mut over = full("e2e4", 600_000, 600_000);
    over["state"]["status"] = json!("resign");
    over["state"]["winner"] = json!("black");
    inject_line(&mut c, over);
    assert!(rig.marker().is_none());
    assert_eq!(lichess(&c)["canDone"], true);
}

#[test]
fn the_opponents_draw_offer_is_shown_and_accepted_with_draw_yes() {
    let rig = Rig::new("opp-offer");
    rig.fake
        .on("POST", &act_path("draw/yes"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    let mut offer = state_line("", 600_000, 600_000);
    offer["bdraw"] = json!(true);
    inject_line(&mut c, offer);
    assert_eq!(lichess(&c)["info"], "Bob offers a draw.");
    assert_eq!(lichess(&c)["opponentOffersDraw"], true);
    send(&mut c, json!({"cmd":"drawAccept"}));
    until(&mut c, "the request", |_| posts(&rig, "draw/yes") == 1);
    inject_line(&mut c, ended("", "draw", None));
    assert_eq!(status(&c), "Draw.");
}

#[test]
fn a_move_lapses_the_opponents_offer() {
    let rig = Rig::new("lapse");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let mut c = started(&rig);
    let mut offer = state_line("", 600_000, 600_000);
    offer["bdraw"] = json!(true);
    inject_line(&mut c, offer);
    tap(&mut c, "e2", "e4");
    until(&mut c, "the move request", |_| rig.moves_sent().len() == 1);
    assert_eq!(lichess(&c)["opponentOffersDraw"], true, "until the state");
    inject_line(&mut c, state_line("e2e4", 590_000, 600_000));
    assert_eq!(lichess(&c)["opponentOffersDraw"], false);
    assert_eq!(lichess(&c)["info"], "Rapid 10 + 5 · casual");
}

#[test]
fn the_opponent_leaving_shows_a_status_that_goes_when_they_come_back() {
    let rig = Rig::new("gone");
    let mut c = started(&rig);
    inject_line(
        &mut c,
        json!({"type":"opponentGone","gone":true,"claimWinInSeconds":20}),
    );
    assert_eq!(status(&c), "Bob has left the game.");
    assert_eq!(lichess(&c)["opponentGone"], true);
    inject_line(&mut c, json!({"type":"opponentGone","gone":false}));
    assert_eq!(status(&c), "Your move.");
    // A line of the wrong shape is no panic.
    inject_line(&mut c, json!({"type":"opponentGone","gone":"yes"}));
    assert_eq!(status(&c), "Your move.");
}

#[test]
fn back_after_the_result_leaves_for_new_game_and_offline_play_is_back() {
    let mut rig = Rig::new("done");
    rig.engine = true;
    let mut c = started(&rig);
    assert!(rig.marker().is_some());
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "game", "a running game is not left");
    inject_line(&mut c, ended("", "mate", Some("black")));
    assert!(
        rig.marker().is_none(),
        "deleted when the status says it is over"
    );
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(lichess(&c)["canDone"], true);
    assert!(c.lichess_mode(), "the screen is still the game's");
    assert!(!c.engine_running());
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert!(!c.lichess_mode());
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(&mut c, json!({"cmd":"newGame","colour":"black"}));
    until_offline_engine(&mut c);
}

#[test]
fn a_finished_game_stays_over_when_the_old_stream_says_started_again() {
    let rig = Rig::new("revive");
    let mut c = started(&rig);
    let gen = c
        .net()
        .and_then(|n| n.current_gen(StreamKind::Game))
        .expect("a game stream");
    inject_line(&mut c, ended("", "mate", Some("black")));
    assert!(rig.marker().is_none());
    c.net()
        .expect("a network handle")
        .inject_for_test(NetEvent::Stream {
            kind: StreamKind::Game,
            gen,
            event: StreamEvent::Line(state_line("", 600_000, 600_000)),
        });
    drop(c.poll_net());
    assert_eq!(status(&c), "Checkmate — Bob wins.");
    assert_eq!(lichess(&c)["canDone"], true);
    assert!(rig.marker().is_none());
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "setup");
}

#[test]
fn a_game_that_is_not_over_keeps_its_marker_whatever_the_stream_does() {
    let rig = Rig::new("marker-stays");
    let mut c = started(&rig);
    inject(&c, StreamEvent::Closed);
    drop(c.poll_net());
    inject_line(&mut c, full("", 600_000, 600_000));
    inject_line(&mut c, ended("", "created", None));
    assert!(rig.marker().is_some());
    assert!(c.lichess_mode());
}

/// The offline engine starts again after the lock: it is started for the game that begins.
fn until_offline_engine(c: &mut Controller) {
    let end = Instant::now() + Duration::from_secs(5);
    while !c.engine_running() {
        assert!(Instant::now() < end, "the engine did not start");
        std::thread::sleep(Duration::from_millis(10));
        turn(c);
    }
}

#[test]
fn back_on_a_game_the_app_cannot_play_deletes_the_marker() {
    let mut rig = Rig::new("done-unsupported");
    rig.engine = true;
    let mut c = in_game(&rig);
    let mut line = full("", 600_000, 600_000);
    line["variant"] = json!({"key":"chess960","name":"Chess960"});
    inject_line(&mut c, line);
    assert!(rig.marker().is_some());
    assert_eq!(lichess(&c)["canDone"], true);
    assert!(!c.engine_running());
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert!(rig.marker().is_none());
    assert!(!c.lichess_mode());
    // Offline play is back: the engine may start again.
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(&mut c, json!({"cmd":"newGame","colour":"black"}));
    until_offline_engine(&mut c);
}

#[test]
fn a_401_to_a_resign_ends_the_sign_in_and_keeps_the_marker() {
    let rig = Rig::new("resign-401");
    rig.fake.on("POST", &act_path("resign"), Reply::status(401));
    let mut c = started(&rig);
    send(&mut c, json!({"cmd":"resign"}));
    until(&mut c, "the token text", |c| {
        status(c) == "Your Lichess sign-in is no longer valid."
    });
    assert!(rig.marker().is_some());
    assert_eq!(c.state()["screen"], "game");
}

#[test]
fn resign_abort_and_draws_are_refused_when_they_make_no_sense() {
    let rig = Rig::new("act-refused");
    let mut c = started(&rig);
    for cmd in ["drawAccept", "drawDecline"] {
        send(&mut c, json!({"cmd":cmd}));
    }
    inject_line(&mut c, ended("", "mate", Some("white")));
    for cmd in ["resign", "abort", "drawOffer"] {
        send(&mut c, json!({"cmd":cmd}));
    }
    run_for(&mut c, 200);
    assert!(rig
        .fake
        .requests()
        .iter()
        .all(|r| r.method != "POST" || r.path == SEEK));
}

#[test]
fn the_same_action_is_not_sent_again_while_it_is_on_its_way() {
    let rig = Rig::new("in-flight");
    rig.fake.on(
        "POST",
        &act_path("draw/yes"),
        Reply::json(r#"{"ok":true}"#).delay_head(Duration::from_millis(300)),
    );
    let mut c = started(&rig);
    send(&mut c, json!({"cmd":"drawOffer"}));
    send(&mut c, json!({"cmd":"drawOffer"}));
    until(&mut c, "the offer", |c| {
        lichess(c)["info"] == "Draw offered."
    });
    run_for(&mut c, 200);
    assert_eq!(posts(&rig, "draw/yes"), 1);
}

#[test]
fn an_offer_that_lapsed_on_the_way_is_not_shown_as_offered() {
    let rig = Rig::new("offer-lapsed");
    rig.fake.on(
        "POST",
        &act_path("draw/yes"),
        Reply::json(r#"{"ok":true}"#).delay_head(Duration::from_millis(400)),
    );
    let mut c = started(&rig);
    send(&mut c, json!({"cmd":"drawOffer"}));
    until(&mut c, "the request", |_| {
        !rig.fake.requests_for(&act_path("draw/yes")).is_empty()
    });
    // A move came in before the answer: the offer has lapsed.
    inject_line(&mut c, state_line("e2e4", 590_000, 600_000));
    run_for(&mut c, 700);
    assert_ne!(lichess(&c)["info"], "Draw offered.");
    assert_eq!(lichess(&c)["canOfferDraw"], true);
}

#[test]
fn a_resign_or_an_abort_that_gets_a_5xx_says_lichess_did_not_answer() {
    for (what, moves) in [("resign", "e2e4 e7e5"), ("abort", "")] {
        let rig = Rig::new(&format!("{what}-5xx"));
        rig.fake.on("POST", &act_path(what), Reply::status(503));
        let mut c = started(&rig);
        if !moves.is_empty() {
            inject_line(&mut c, full(moves, 600_000, 600_000));
        }
        send(&mut c, json!({"cmd":what}));
        until(&mut c, "the notice", |c| {
            status(c) == "Lichess did not answer. Try again."
        });
        assert!(rig.marker().is_some());
    }
}

// ---- 6.3: failures of a whole game, and the guarantees that need a game ----

use std::io::{Read, Write};
use std::net::TcpStream;

const PLAYING: &str = "/api/account/playing";

impl Rig {
    fn pidfile(&self) -> PathBuf {
        self.dir.join("engine.pid")
    }

    /// The engine process is gone: no pid file, or its process is not in /proc. A killed process
    /// cannot remove its pid file, so a stale one is deleted here (a new engine writes it again).
    fn engine_dead(&self) -> bool {
        let Some(pid) = fs::read_to_string(self.pidfile())
            .ok()
            .and_then(|t| t.trim().parse::<i32>().ok())
        else {
            return !self.pidfile().exists();
        };
        if std::path::Path::new(&format!("/proc/{pid}")).exists() {
            return false;
        }
        let _ = fs::remove_file(self.pidfile());
        true
    }

    /// How often the fake engine was told `go`.
    fn gos(&self) -> usize {
        fs::read_to_string(self.dir.join("engine.log"))
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("go"))
            .count()
    }

    /// The engine is off: no process of the controller, no pid file, and no `go` after `gos`.
    fn engine_is_off(&self, c: &Controller, gos: usize) {
        assert!(!c.engine_running(), "the controller holds no engine");
        assert!(self.engine_dead(), "no engine process runs");
        assert_eq!(self.gos(), gos, "the engine was not asked");
    }
}

/// Review N10, spec "Back and the engine": after Back out of a finished Lichess game the lock
/// is dropped, and the offline game's pending reply is asked for again.
#[test]
fn back_after_a_lichess_game_asks_the_pending_offline_reply_again() {
    let mut rig = Rig::new("back-engine");
    rig.engine = true;
    rig.delay = "30";
    // An offline game with the user's move played and the reply pending, saved.
    {
        let mut c = rig.start();
        send(&mut c, json!({"cmd":"openPlay"}));
        send(&mut c, json!({"cmd":"setup"}));
        send(
            &mut c,
            json!({"cmd":"newGame","colour":"white","strength":1800}),
        );
        send(&mut c, json!({"cmd":"move","from":"e2","to":"e4"}));
        until_gos(&mut c, "the engine to be asked", |_| rig.gos() >= 1);
        c.shutdown();
        let _ = fs::remove_file(rig.dir.join("engine.log"));
        let _ = fs::remove_file(rig.pidfile());
    }
    let mut c = in_game(&rig);
    rig.engine_is_off(&c, 0);
    inject_line(&mut c, full("", 600_000, 600_000));
    inject_line(&mut c, ended("", "resign", Some("black")));
    until(&mut c, "the game over", |c| {
        c.lichess_mode() && c.state()["back"] == "active"
    });
    rig.engine_is_off(&c, 0);
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "setup");
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "play");
    assert!(!c.lichess_mode(), "the lock is dropped");
    send(&mut c, json!({"cmd":"continueGame"}));
    assert_eq!(c.state()["screen"], "offline");
    until_gos(&mut c, "the engine to be asked again", |_| rig.gos() >= 1);
    assert!(c.engine_running());
    c.shutdown();
}

/// `until` with the engine polled too (the engine's `go` is written on its own poll).
fn until_gos(c: &mut Controller, what: &str, done: impl Fn(&Controller) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        c.poll_engine();
        turn(c);
        if done(c) {
            return;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// One turn of the loop with the lock (a restart with a marker is resumed by it).
fn turn_locked(c: &mut Controller) {
    c.poll_lock(Instant::now(), now_ms());
    turn(c);
}

fn until_locked(c: &mut Controller, what: &str, done: impl Fn(&Controller) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        turn_locked(c);
        if done(c) {
            return;
        }
        assert!(
            Instant::now() < end,
            "timed out waiting for {what}: {}",
            c.state()["status"]
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn http_get(port: u16, target: &str) -> (u16, Vec<(String, String)>, String) {
    let mut s = TcpStream::connect(("127.0.0.1", port)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    s.write_all(format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes())
        .expect("write");
    let mut out = String::new();
    let _ = s.read_to_string(&mut out);
    let (head, body) = out.split_once("\r\n\r\n").expect("response");
    let mut lines = head.split("\r\n");
    let code = lines
        .next()
        .expect("status")
        .split(' ')
        .nth(1)
        .expect("code");
    let headers = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    (code.parse().expect("number"), headers, body.to_string())
}

/// The phone side of the sign-in: the page of the short address, Lichess, the callback.
fn complete_sign_in(rig: &Rig, c: &mut Controller) {
    assert_eq!(c.state()["screen"], "signIn");
    let wifi = c.state()["lichess"]["wifi"]
        .as_str()
        .expect("wifi")
        .to_string();
    let (head, path) = wifi.split_once("/s/").expect("short address");
    let port: u16 = head
        .rsplit(':')
        .next()
        .expect("port")
        .parse()
        .expect("number");
    let (code, headers, _) = http_get(port, &format!("/s/{path}"));
    assert_eq!(code, 302);
    let location = headers
        .iter()
        .find(|(k, _)| k == "Location")
        .expect("Location")
        .1
        .clone();
    let target = location.strip_prefix(&rig.fake.url()).expect("fake");
    let (_, _, body) = http_get(rig.fake.port(), target);
    let page: Value = serde_json::from_str(&body).expect("json");
    let callback = format!(
        "/callback?code={}&state={}",
        page["code"].as_str().expect("code"),
        page["state"].as_str().expect("state")
    );
    assert_eq!(http_get(port, &callback).0, 200);
}

/// A game after two plies with White to move; the stream answers the next requests as `replies`.
fn running_with_stream(rig: &Rig, wtime: u64, replies: Vec<Reply>) -> Controller {
    let c = running(rig, wtime);
    rig.fake.on_seq("GET", &stream_path(), replies);
    c
}

/// lichess-network: Wi-Fi lost mid-game
#[test]
fn wifi_lost_mid_game_reconnects_with_backoff_keeps_counting_and_a_new_game_full_replaces_the_game()
{
    let mut rig = Rig::new("wifi-lost");
    rig.backoff_ms = 100;
    let back = full("e2e4 e7e5 g1f3", 150_000, 590_000).to_string();
    let mut c = running_with_stream(
        &rig,
        183_000,
        vec![
            Reply::status(503),
            Reply::status(503),
            Reply::status(503),
            Reply::stream(vec![Step::Line(back)]).hold_open(),
        ],
    );
    assert_eq!(clocks(&c).1, "3 min");
    let dropped = Instant::now();
    inject(&c, StreamEvent::Failed(NetError::Io));
    drop(c.poll_net());
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    assert!(legal(&c).is_empty());
    // The clocks keep counting on the display while there is no connection.
    assert!(turn_later(&mut c, secs(3.5)));
    assert_eq!(clocks(&c).1, "2 min");
    assert_eq!(status(&c), "No connection to Lichess. Reconnecting…");
    // Three refusals, then the answer: the retries follow the backoff, they are not a flood.
    until(&mut c, "the new game full", |c| {
        c.state()["moves"] == json!(["e4", "e5", "Nf3"])
    });
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 5);
    assert!(
        dropped.elapsed() >= Duration::from_millis(250),
        "three waits of 100, 200 and 400 ms (less 20 %), not a flood: {:?}",
        dropped.elapsed()
    );
    // The new `gameFull` replaced the clocks and the status cleared.
    assert_eq!(clocks(&c).1, "2 min");
    assert_eq!(status(&c), "Waiting for Bob…");
    assert_eq!(c.state()["lichess"]["connected"], true);
}

/// lichess-network: The server stream ends
#[test]
fn a_game_stream_that_ends_without_a_final_status_is_read_again_at_once_from_the_game_full() {
    let mut rig = Rig::new("stream-ends");
    // A long first wait: a retry that came after it would be far too late for this test.
    rig.backoff_ms = 5_000;
    rig.fake.on_seq(
        "GET",
        &stream_path(),
        vec![
            Reply::lines(&[&full("", 600_000, 600_000).to_string()]),
            Reply::stream(vec![Step::Line(
                full("e2e4 e7e5", 580_000, 590_000).to_string(),
            )])
            .hold_open(),
        ],
    );
    let mut c = in_game(&rig);
    until(&mut c, "the game read again", |c| {
        c.state()["moves"] == json!(["e4", "e5"])
    });
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 2);
    assert_eq!(clocks(&c), ("9 min".into(), "9 min".into()));
    assert!(rig.marker().is_some(), "the game goes on");
}

/// lichess-game: The tablet sleeps mid-game
#[test]
fn a_tablet_that_sleeps_ten_minutes_restarts_the_stream_and_shows_the_servers_clocks() {
    let mut rig = Rig::new("sleeps");
    rig.backoff_ms = 20;
    let back = full("e2e4 e7e5", 97_000, 590_000).to_string();
    let mut c = running_with_stream(
        &rig,
        900_000,
        vec![Reply::stream(vec![Step::Line(back)]).hold_open()],
    );
    assert_eq!(clocks(&c).1, "15 min");
    assert_eq!(rig.fake.requests_for(&stream_path()).len(), 1);
    // The wall clock jumps by 10 minutes, the monotonic one does not: the tablet slept.
    c.poll_game(Instant::now(), now_ms() + 600_000);
    // Nothing arrives for 10 s: the suspect stream is restarted.
    turn_later(&mut c, secs(11.0));
    assert_eq!(
        clocks(&c).1,
        "4 min",
        "the sleep is taken from the running clock"
    );
    for _ in 0..40 {
        if rig.fake.requests_for(&stream_path()).len() >= 2 {
            break;
        }
        turn_later(&mut c, secs(11.0));
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(
        rig.fake.requests_for(&stream_path()).len(),
        2,
        "the stream was restarted"
    );
    until(&mut c, "the servers clocks", |c| clocks(c).1 == "1:35");
    assert_eq!(clocks(&c).0, "9 min");
    assert!(rig.marker().is_some());
}

/// lichess-auth: The token is revoked during a game
#[test]
fn a_token_revoked_during_a_game_asks_for_a_new_sign_in_and_the_same_game_goes_on() {
    let mut rig = Rig::new("revoked");
    rig.engine = true;
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(401));
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(
            &json!({"nowPlaying":[{"gameId":GAME_ID,"fullId":"5IrD6Gzzabcd","color":"white",
                "source":"lobby","rated":false,"speed":"rapid","hasMoved":false,
                "isMyTurn":true,"variant":{"key":"standard"}}]})
            .to_string(),
        ),
    );
    let mut c = started(&rig);
    let marker = rig.marker().expect("the game's marker");
    tap(&mut c, "e2", "e4");
    until(&mut c, "the token text", |c| {
        status(c) == "Your Lichess sign-in is no longer valid."
    });
    assert_eq!(lichess(&c)["signInAgain"], true);
    assert_eq!(
        rig.marker().expect("the marker stays").game_id,
        marker.game_id
    );
    assert!(legal(&c).is_empty());
    let streams = rig.fake.requests_for(&stream_path()).len();
    // `Sign in again` is the sign-in of a locked game: the screen of the QR code, then back.
    send(&mut c, json!({"cmd":"signIn"}));
    assert_eq!(c.state()["screen"], "signIn");
    complete_sign_in(&rig, &mut c);
    rig.fake.on(
        "GET",
        &stream_path(),
        Reply::stream(vec![Step::Line(full("", 600_000, 600_000).to_string())]).hold_open(),
    );
    until_locked(&mut c, "the same game again", |c| {
        c.state()["screen"] == "game" && !legal(c).is_empty()
    });
    assert!(rig.fake.requests_for(&stream_path()).len() > streams);
    assert_eq!(lichess(&c)["signInAgain"], false);
    assert_eq!(status(&c), "Your move.");
    assert!(rig.marker().is_some());
    rig.engine_is_off(&c, 0);
}

/// lichess-auth: Sign-out during a game
#[test]
fn sign_out_is_refused_during_a_game_and_the_token_stays() {
    let rig = Rig::new("signout");
    let mut c = started(&rig);
    let before = c.state();
    send(&mut c, json!({"cmd":"signOut"}));
    run_for(&mut c, 100);
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(
        c.state()["lichess"]["opponent"],
        before["lichess"]["opponent"]
    );
    assert!(
        fs::metadata(rig.dir.join("token")).is_ok()
            || rig.dir.read_dir().expect("dir").any(|e| {
                e.expect("entry")
                    .file_name()
                    .to_string_lossy()
                    .contains("token")
            }),
        "the token file stays"
    );
    assert!(
        rig.fake
            .requests()
            .iter()
            .all(|r| !(r.method == "DELETE" && r.path == "/api/token")),
        "no revoke request"
    );
    assert!(rig.marker().is_some());
}

/// engine: The engine stays off for the whole game
#[test]
fn the_engine_stays_off_through_a_dropped_stream_a_restart_and_a_401_until_done() {
    let mut rig = Rig::new("engine-off");
    rig.engine = true;
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(
            &json!({"nowPlaying":[{"gameId":GAME_ID,"fullId":"5IrD6Gzzabcd","color":"white",
                "source":"lobby","rated":false,"speed":"rapid","hasMoved":false,
                "isMyTurn":true,"variant":{"key":"standard"}}]})
            .to_string(),
        ),
    );
    let mut c = rig.start();
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(&mut c, json!({"cmd":"lichess"}));
    send(&mut c, json!({"cmd":"play"}));
    send(&mut c, json!({"cmd":"seek","control":"10+5","rated":false}));
    until(&mut c, "the game screen", |c| c.state()["screen"] == "game");
    // From the seek on, the engine is gone: this is where the count starts.
    until(&mut c, "the game stream", |_| {
        !rig.fake.requests_for(&stream_path()).is_empty()
    });
    run_for(&mut c, 150);
    until(&mut c, "the engine to be gone", |_| rig.engine_dead());
    let gos = rig.gos();
    inject_line(&mut c, full("", 600_000, 600_000));
    rig.engine_is_off(&c, gos);
    // A dropped stream.
    inject(&c, StreamEvent::Failed(NetError::Io));
    drop(c.poll_net());
    until(&mut c, "the stream again", |_| {
        rig.fake.requests_for(&stream_path()).len() >= 2
    });
    rig.engine_is_off(&c, gos);
    // A restart of the controller with the marker present.
    c.shutdown();
    rig.engine_is_off(&c, gos);
    let mut c = rig.start();
    assert!(c.lichess_mode());
    assert_eq!(status(&c), "Resuming your Lichess game…");
    rig.fake.on(
        "GET",
        &stream_path(),
        Reply::stream(vec![Step::Line(full("", 600_000, 600_000).to_string())]).hold_open(),
    );
    until_locked(&mut c, "the game again", |c| status(c) == "Your move.");
    rig.engine_is_off(&c, gos);
    // A 401.
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(401));
    tap(&mut c, "e2", "e4");
    until(&mut c, "the token text", |c| {
        status(c) == "Your Lichess sign-in is no longer valid."
    });
    rig.engine_is_off(&c, gos);
    send(&mut c, json!({"cmd":"signIn"}));
    complete_sign_in(&rig, &mut c);
    until_locked(&mut c, "the game after the sign-in", |c| {
        status(c) == "Your move."
    });
    rig.engine_is_off(&c, gos);
    // The game ends (the server says so) and `Done` leaves: until here nothing ran.
    inject_line(&mut c, ended("", "mate", Some("black")));
    assert_eq!(lichess(&c)["canDone"], true);
    rig.engine_is_off(&c, gos);
}

/// saved-game: Offline game and a Lichess game
#[test]
fn a_whole_lichess_game_leaves_save_and_save_prev_as_they_were_and_the_offline_game_goes_on() {
    let mut rig = Rig::new("offline-and-lichess");
    rig.engine = true;
    let mut c = rig.start();
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(
        &mut c,
        json!({"cmd":"newGame","colour":"white","strength":1800}),
    );
    send(&mut c, json!({"cmd":"move","from":"e2","to":"e4"}));
    until_gos(&mut c, "the engine's reply", |c| {
        c.state()["moves"].as_array().is_some_and(|m| m.len() == 2)
    });
    send(&mut c, json!({"cmd":"move","from":"g1","to":"f3"}));
    until_gos(&mut c, "the second reply", |c| {
        c.state()["moves"].as_array().is_some_and(|m| m.len() == 4)
    });
    let fen = c.state()["fen"].clone();
    c.shutdown();
    let files = |rig: &Rig| -> Vec<(String, Option<Vec<u8>>, Option<std::time::SystemTime>)> {
        ["save", "save.prev"]
            .iter()
            .map(|n| {
                let p = rig.dir.join(n);
                (
                    n.to_string(),
                    fs::read(&p).ok(),
                    fs::metadata(&p).and_then(|m| m.modified()).ok(),
                )
            })
            .collect()
    };
    let before = files(&rig);
    assert!(before[0].1.is_some(), "the offline game is saved");
    std::thread::sleep(Duration::from_millis(30));
    // A whole Lichess game: the seek, moves in both directions, the end, `Done`.
    let mut c = rig.start();
    assert_eq!(c.state()["fen"], fen);
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(&mut c, json!({"cmd":"lichess"}));
    send(&mut c, json!({"cmd":"play"}));
    send(&mut c, json!({"cmd":"seek","control":"10+5","rated":false}));
    until(&mut c, "the game screen", |c| c.state()["screen"] == "game");
    until(&mut c, "the game stream", |_| {
        !rig.fake.requests_for(&stream_path()).is_empty()
    });
    inject_line(&mut c, full("", 600_000, 600_000));
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    tap(&mut c, "e2", "e4");
    inject_line(&mut c, state_line("e2e4 e7e5", 600_000, 600_000));
    inject_line(&mut c, ended("e2e4 e7e5", "resign", Some("black")));
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert_eq!(files(&rig), before, "after the game");
    // Back to offline play: the same game, from the same position.
    send(&mut c, json!({"cmd":"back"}));
    send(&mut c, json!({"cmd":"continueGame"}));
    assert_eq!(c.state()["screen"], "offline");
    assert_eq!(c.state()["fen"], fen);
    run_for(&mut c, 100);
    c.shutdown();
    assert_eq!(files(&rig), before, "after the app closed");
}

/// A command of the offline puzzles during a Lichess game starts no engine and changes nothing.
#[test]
fn a_puzzle_command_during_a_game_starts_no_engine_and_changes_nothing() {
    let mut rig = Rig::new("puzzle-in-game");
    rig.engine = true;
    let mut c = rig.start();
    // The puzzle file was read before the game, so that a command that got through would work.
    send(&mut c, json!({"cmd":"openPractice"}));
    send(&mut c, json!({"cmd":"puzzles"}));
    assert_eq!(c.state()["screen"], "puzzles");
    send(
        &mut c,
        json!({"cmd":"puzzleChoose","source":"bundled","difficulty":"easy","theme":"mateIn1"}),
    );
    send(&mut c, json!({"cmd":"back"}));
    send(&mut c, json!({"cmd":"back"}));
    send(&mut c, json!({"cmd":"back"}));
    assert_eq!(c.state()["screen"], "menu");
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(&mut c, json!({"cmd":"lichess"}));
    send(&mut c, json!({"cmd":"play"}));
    send(&mut c, json!({"cmd":"seek","control":"10+5","rated":false}));
    until(&mut c, "the game screen", |c| c.state()["screen"] == "game");
    until(&mut c, "the game stream", |_| {
        !rig.fake.requests_for(&stream_path()).is_empty()
    });
    run_for(&mut c, 150);
    inject_line(&mut c, full("", 600_000, 600_000));
    until(&mut c, "the engine to be gone", |_| rig.engine_dead());
    let before = c.state();
    for command in [
        json!({"cmd":"puzzles"}),
        json!({"cmd":"puzzleStart"}),
        json!({"cmd":"puzzleNext"}),
        json!({"cmd":"puzzleHint"}),
        json!({"cmd":"puzzleRetry"}),
        json!({"cmd":"puzzleBack"}),
        json!({"cmd":"puzzleChoose","source":"bundled","difficulty":"hard","theme":"any"}),
    ] {
        send(&mut c, command);
    }
    run_for(&mut c, 100);
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(c.state()["fen"], before["fen"]);
    assert_eq!(c.state()["puzzles"], Value::Null);
    assert_eq!(c.state()["puzzleMenu"], before["puzzleMenu"]);
    assert_eq!(c.state()["puzzleMenu"]["available"], false);
    rig.engine_is_off(&c, 0);
}

/// `Flip board` on the game screen turns the board and nothing else.
#[test]
fn flip_turns_the_board_of_the_game_and_back() {
    let rig = Rig::new("flip");
    let mut c = started(&rig);
    assert_eq!(c.state()["orientation"], "white");
    send(&mut c, json!({"cmd":"flip"}));
    assert_eq!(c.state()["orientation"], "black");
    assert_eq!(c.state()["userColour"], "white");
    send(&mut c, json!({"cmd":"flip"}));
    assert_eq!(c.state()["orientation"], "white");
}

/// Like [`until`], with the engine's messages read too (the offline game needs them).
fn until_engine(c: &mut Controller, what: &str, done: impl Fn(&Controller) -> bool) {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        c.poll_engine();
        if done(c) {
            return;
        }
        assert!(Instant::now() < end, "timed out waiting for {what}");
        std::thread::sleep(Duration::from_millis(10));
    }
}
