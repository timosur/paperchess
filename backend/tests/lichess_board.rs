//! The Chessnut Air in a Lichess game (`lichess-board`, and the Lichess scenarios of
//! `chessnut-air`; tasks 7.2 and 7.3 of `lichess-play`).
//!
//! The reports are **constructed** from boards with `encode_report` (no real board): a fake
//! device plays them into the controller, the game stream is the fake Lichess with injected lines.
//! The 700 ms of wall time are real: the tests wait for them (about a second each).

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::fs;
use std::net::{IpAddr, Ipv4Addr};
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fake_lichess::{FakeLichess, Reply, Step as StreamStep};
use paperchess::board::device::{FakeDevice, FakeOpener, FakeState, Step};
use paperchess::board::position::{encode_leds, encode_report};
use paperchess::controller::{Controller, Settings};
use paperchess::lichess::client::Token;
use paperchess::lichess::flow::SignInSettings;
use paperchess::lichess::net::{NetEvent, StreamEvent, StreamKind};
use paperchess::lichess::token;
use paperchess::texts;
use serde_json::{json, Value};
use shakmaty::uci::UciMove;
use shakmaty::{Board, Chess, Piece, Position, Role, Square};

const SEEK: &str = "/api/board/seek";
const EVENTS: &str = "/api/stream/event";
const GAME_ID: &str = "5IrD6Gzz";
/// 8 reports 110 ms apart: the 8th comes 770 ms after the first.
const GAP: u64 = 110;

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

type Dev = Arc<Mutex<FakeState>>;

struct Rig {
    dir: PathBuf,
    fake: FakeLichess,
    /// Run with the fake engine (the offline game needs one to take a move).
    engine: bool,
    /// A second board for a test that plugs it in again (taken with `spare`).
    spare: std::cell::RefCell<Option<Dev>>,
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("pc-board-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let rig = Rig {
            dir,
            fake: FakeLichess::start(),
            engine: false,
            spare: std::cell::RefCell::new(None),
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
                StreamStep::Pause(Duration::from_millis(300)),
                StreamStep::Line(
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

    fn role(&self) -> String {
        fs::read_to_string(self.dir.join("role")).unwrap_or_default()
    }

    /// A controller with a board that can be connected, and the USB role file as on the tablet.
    fn start(&self) -> (Controller, Dev) {
        fs::write(self.dir.join("role"), "gadget").expect("role");
        let mut s = Settings::from_env();
        s.data_dir = self.dir.clone();
        s.engine_path = if self.engine {
            s.engine_args = vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fake_engine.sh")
                    .into_os_string(),
                self.dir.join("engine.log").into_os_string(),
                self.dir.join("engine.pid").into_os_string(),
            ];
            PathBuf::from("/bin/bash")
        } else {
            PathBuf::from("/nonexistent/engine")
        };
        s.movetime_ms = Some(100);
        s.role_available = true;
        s.role_path = self.dir.join("role");
        s.lichess_url = self.fake.url();
        s.lichess.backoff_base = Duration::from_millis(50);
        s.sign_in = SignInSettings {
            bind: "127.0.0.1:0".into(),
            lan_ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        };
        let (device, state) = FakeDevice::new();
        let mut opener = FakeOpener::new();
        opener.devices.push_back(device);
        let (again, spare) = FakeDevice::new();
        opener.devices.push_back(again);
        *self.spare.borrow_mut() = Some(spare);
        (Controller::with_opener(s, Box::new(opener)), state)
    }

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

fn turn(c: &mut Controller) {
    drop(c.poll_net());
    c.poll_seek(Instant::now(), now_ms());
    c.poll_game(Instant::now(), now_ms());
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

fn full(moves: &str) -> Value {
    json!({"id":GAME_ID,"variant":{"key":"standard","name":"Standard"},"speed":"rapid",
        "rated":false,"createdAt":1796185037532u64,
        "white":{"id":"tester","name":"tester","rating":1710},
        "black":{"id":"bob","name":"Bob","rating":1832},
        "initialFen":"startpos","clock":{"initial":600000,"increment":5000},
        "type":"gameFull",
        "state":{"type":"gameState","moves":moves,"wtime":600000,"btime":600000,
            "winc":5000,"binc":5000,"status":"started"}})
}

fn state_line(moves: &str) -> Value {
    json!({"type":"gameState","moves":moves,"wtime":600000,"btime":600000,
        "winc":5000,"binc":5000,"status":"started"})
}

fn status(c: &Controller) -> String {
    c.state()["status"].as_str().unwrap_or("").to_string()
}

fn lichess(c: &Controller) -> Value {
    c.state()["lichess"].clone()
}

/// A game on the screen with the stream open and silent (the user is White).
fn enter_game(rig: &Rig, mut c: Controller) -> Controller {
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

/// A game with `moves` played and a board connected and showing them.
fn game_with_board(rig: &Rig, moves: &str) -> (Controller, Dev) {
    let (c, dev) = rig.start();
    let mut c = enter_game(rig, c);
    inject_line(&mut c, full(moves));
    send(&mut c, json!({"cmd":"connectBoard"}));
    sync(&mut c, &dev, &pos(moves).board().clone());
    (c, dev)
}

// ---- boards and reports ----

fn pos(moves: &str) -> Chess {
    let mut p = Chess::default();
    for text in moves.split_whitespace() {
        let uci: UciMove = text.parse().expect("uci");
        let m = uci.to_move(&p).expect("legal");
        p.play_unchecked(m);
    }
    p
}

fn piece(role: Role, white: bool) -> Piece {
    Piece {
        color: if white {
            shakmaty::Color::White
        } else {
            shakmaty::Color::Black
        },
        role,
    }
}

fn sq(name: &str) -> Square {
    name.parse().expect("square")
}

/// The board with `names` taken off.
fn without(board: &Board, names: &[&str]) -> Board {
    let mut b = board.clone();
    for n in names {
        b.discard_piece_at(sq(n));
    }
    b
}

fn with(board: &Board, name: &str, p: Piece) -> Board {
    let mut b = board.clone();
    b.set_piece_at(sq(name), p);
    b
}

/// The board reports `board` `n` times, `gap` ms apart, and the loop turns after each.
fn show_slowly(c: &mut Controller, dev: &Dev, board: &Board, n: usize, gap: u64) {
    let report = encode_report(board).to_vec();
    for i in 0..n {
        if i > 0 && gap > 0 {
            std::thread::sleep(Duration::from_millis(gap));
        }
        dev.lock().unwrap().reports.push_back(report.clone());
        c.poll_board();
        turn(c);
    }
}

/// Eight reports over 770 ms: a settled board.
fn settle(c: &mut Controller, dev: &Dev, board: &Board) {
    show_slowly(c, dev, board, 8, GAP);
}

/// The board shows `board` long enough to be in sync with a game that shows it.
fn sync(c: &mut Controller, dev: &Dev, board: &Board) {
    show_slowly(c, dev, board, 10, 0);
    assert_eq!(c.state()["board"], "connected");
}

fn written(dev: &Dev) -> Vec<Vec<u8>> {
    dev.lock().unwrap().written.clone()
}

fn leds(squares: &[&str]) -> Vec<u8> {
    let squares: Vec<Square> = squares.iter().map(|s| sq(s)).collect();
    encode_leds(&squares).to_vec()
}

fn differs(squares: &[&str]) -> Vec<String> {
    squares.iter().map(|s| s.to_string()).collect()
}

const E4: &str = "e2e4";
const E4E5: &str = "e2e4 e7e5";
/// A white pawn on b7 that can promote on b8, a8 and c8, White to move.
const PROMOTION: &str = "b2b4 a7a5 b4a5 b8c6 a5a6 h7h6 a6b7 h6h5";

// ---- lichess-board: a board move is sent only when stable, legal and the user's ----

/// lichess-board: A clean move
#[test]
fn a_clean_move_is_sent_after_the_eighth_report_and_not_before() {
    let rig = Rig::new("clean");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "");
    let after = pos(E4).board().clone();
    // 7 reports spread over more than 700 ms: the time is there, the count is not.
    show_slowly(&mut c, &dev, &after, 7, 120);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty(), "not before the 8th report");
    assert_eq!(lichess(&c)["pending"], false);
    show_slowly(&mut c, &dev, &after, 1, 120);
    assert_eq!(lichess(&c)["pending"], true, "the move is the game's now");
    until(&mut c, "the request", |_| rig.moves_sent().len() == 1);
    assert_eq!(rig.moves_sent(), vec!["e2e4"]);
}

/// lichess-board: Reports in a burst
#[test]
fn eight_reports_in_a_burst_send_nothing_until_700_ms_have_passed() {
    let rig = Rig::new("burst");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "");
    let after = pos(E4).board().clone();
    show_slowly(&mut c, &dev, &after, 9, 0);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty(), "9 reports in a burst: no move");
    std::thread::sleep(Duration::from_millis(700));
    show_slowly(&mut c, &dev, &after, 1, 0);
    until(&mut c, "the request", |_| rig.moves_sent().len() == 1);
    assert_eq!(rig.moves_sent(), vec!["e2e4"]);
}

/// lichess-board: A reading that flickers
#[test]
fn a_reading_that_flickers_sends_one_move_after_the_last_eight_reports() {
    let rig = Rig::new("flicker");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "");
    let start = pos("").board().clone();
    let after = pos(E4).board().clone();
    show_slowly(&mut c, &dev, &after, 7, GAP);
    show_slowly(&mut c, &dev, &start, 1, GAP);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    settle(&mut c, &dev, &after);
    until(&mut c, "the request", |_| rig.moves_sent().len() == 1);
    run_for(&mut c, 200);
    assert_eq!(rig.moves_sent(), vec!["e2e4"]);
}

/// lichess-board: A piece put down and moved on within a second
#[test]
fn a_piece_put_down_on_a_wrong_square_and_moved_on_sends_only_the_right_move() {
    let rig = Rig::new("moved-on");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "");
    let pawn = piece(Role::Pawn, true);
    let base = without(pos("").board(), &["e2"]);
    show_slowly(&mut c, &dev, &with(&base, "e3", pawn), 5, GAP);
    settle(&mut c, &dev, &with(&base, "e4", pawn));
    until(&mut c, "the request", |_| !rig.moves_sent().is_empty());
    run_for(&mut c, 200);
    assert_eq!(rig.moves_sent(), vec!["e2e4"]);
}

/// lichess-board: Pieces in the air
#[test]
fn pieces_in_the_air_send_nothing_and_show_no_mismatch() {
    let rig = Rig::new("air");
    let (mut c, dev) = game_with_board(&rig, "");
    let air = without(pos("").board(), &["e2", "g1"]);
    show_slowly(&mut c, &dev, &air, 60, 0);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    assert!(!status(&c).starts_with("Board and game do not match"));
    assert_eq!(c.state()["boardWait"], "none");
}

/// lichess-board: An illegal rearrangement
#[test]
fn an_illegal_rearrangement_sends_nothing_and_is_a_mismatch_after_a_second() {
    let rig = Rig::new("illegal");
    let (mut c, dev) = game_with_board(&rig, "");
    let mut swapped = pos("").board().clone();
    swapped.set_piece_at(sq("a2"), piece(Role::Pawn, false));
    swapped.set_piece_at(sq("a7"), piece(Role::Pawn, true));
    show_slowly(&mut c, &dev, &swapped, 12, GAP);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(c.state()["boardWait"], "mismatch");
    assert!(status(&c).starts_with("Board and game do not match: a2, a7."));
}

/// Plays `moves` from the position of `before` on the board, `n` reports each.
fn send_after(c: &mut Controller, dev: &Dev, steps: &[(&Board, usize)]) {
    for (board, n) in steps {
        show_slowly(c, dev, board, *n, 20);
    }
}

/// lichess-board: Capture and castling
#[test]
fn a_capture_in_either_order_and_a_castle_king_first_or_rook_first_send_one_correct_move() {
    // A capture: the captured pawn is lifted first (in the air), then the capturing pawn lands.
    let rig = Rig::new("capture");
    rig.fake
        .on("POST", &move_path("e4d5"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "e2e4 d7d5");
    let before = pos("e2e4 d7d5").board().clone();
    let lifted = without(&before, &["d5"]);
    let both = without(&lifted, &["e4"]);
    let after = pos("e2e4 d7d5 e4d5").board().clone();
    send_after(&mut c, &dev, &[(&lifted, 6), (&both, 6)]);
    settle(&mut c, &dev, &after);
    until(&mut c, "the capture", |_| !rig.moves_sent().is_empty());
    run_for(&mut c, 200);
    assert_eq!(rig.moves_sent(), vec!["e4d5"]);

    // A castle, king first, then rook first.
    let line = "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6";
    for (tag, rook_first) in [("king", false), ("rook", true)] {
        let rig = Rig::new(&format!("castle-{tag}"));
        rig.fake
            .on("POST", &move_path("e1g1"), Reply::json(r#"{"ok":true}"#));
        let (mut c, dev) = game_with_board(&rig, line);
        let before = pos(line).board().clone();
        let king = piece(Role::King, true);
        let rook = piece(Role::Rook, true);
        let mid = if rook_first {
            with(&without(&before, &["h1"]), "f1", rook)
        } else {
            with(&without(&before, &["e1"]), "g1", king)
        };
        // Longer than the 700 ms a move needs to settle, fewer reports than the castle hold.
        show_slowly(&mut c, &dev, &mid, 20, 45);
        run_for(&mut c, 50);
        assert!(rig.moves_sent().is_empty(), "{tag} first: half a castle");
        let after = pos(&format!("{line} e1g1")).board().clone();
        settle(&mut c, &dev, &after);
        until(&mut c, "the castle", |_| !rig.moves_sent().is_empty());
        run_for(&mut c, 200);
        assert_eq!(rig.moves_sent(), vec!["e1g1"], "{tag} first");
    }
}

/// lichess-board: En passant
#[test]
fn an_en_passant_capture_is_sent() {
    let rig = Rig::new("ep");
    rig.fake
        .on("POST", &move_path("e5d6"), Reply::json(r#"{"ok":true}"#));
    let line = "e2e4 a7a6 e4e5 d7d5";
    let (mut c, dev) = game_with_board(&rig, line);
    let after = pos(&format!("{line} e5d6")).board().clone();
    settle(&mut c, &dev, &after);
    until(&mut c, "the request", |_| !rig.moves_sent().is_empty());
    assert_eq!(rig.moves_sent(), vec!["e5d6"]);
}

/// lichess-board: Promotion with a capture
#[test]
fn a_promotion_with_a_capture_is_sent_with_the_piece_put_down_and_asks_without() {
    let rig = Rig::new("promo-capture");
    rig.fake
        .on("POST", &move_path("b7c8q"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, PROMOTION);
    let before = pos(PROMOTION).board().clone();
    // Only the pawn on c8: nothing is sent, the picker is shown.
    let pawn_there = with(&without(&before, &["b7"]), "c8", piece(Role::Pawn, true));
    settle(&mut c, &dev, &pawn_there);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(lichess(&c)["promotion"], json!({"from":"b7","to":"c8"}));
    // The queen put down on c8: the capture is part of the move.
    let queen_there = with(&without(&before, &["b7"]), "c8", piece(Role::Queen, true));
    settle(&mut c, &dev, &queen_there);
    until(&mut c, "the request", |_| !rig.moves_sent().is_empty());
    assert_eq!(rig.moves_sent(), vec!["b7c8q"]);
}

/// lichess-board: Not the user's turn
#[test]
fn a_move_made_on_the_board_on_the_opponents_turn_is_not_sent_and_is_a_mismatch() {
    let rig = Rig::new("not-turn");
    let (mut c, dev) = game_with_board(&rig, E4);
    // Bob's pawn is moved on the board while Bob is to move: a legal move, but not the user's.
    let board = pos(E4E5).board().clone();
    show_slowly(&mut c, &dev, &board, 12, GAP);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(c.state()["boardWait"], "mismatch");
    assert!(status(&c).starts_with("Board and game do not match"));
}

/// lichess-board: The stream is down
#[test]
fn a_move_made_while_the_stream_is_down_is_not_sent_even_when_the_stream_returns() {
    let rig = Rig::new("down");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "");
    inject(&c, StreamEvent::Closed);
    drop(c.poll_net());
    c.poll_board();
    assert_eq!(status(&c), texts::GAME_RECONNECTING);
    let after = pos(E4).board().clone();
    settle(&mut c, &dev, &after);
    show_slowly(&mut c, &dev, &after, 12, 0);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(status(&c), texts::GAME_RECONNECTING);
    // The stream is back and the board still differs: the mismatch text, no move.
    inject_line(&mut c, full(""));
    show_slowly(&mut c, &dev, &after, 12, 0);
    run_for(&mut c, 100);
    assert!(
        rig.moves_sent().is_empty(),
        "the board differs until it matches"
    );
    assert!(status(&c).starts_with("Board and game do not match"));
}

// ---- lichess-board: promotion ----

const PROMO_LINE: &str = "b2b4 a7a5 b4a5 b8c6 a5a6 h7h6 a6b7 h6h5";

fn promotion_game(rig: &Rig) -> (Controller, Dev) {
    for p in ["b7b8n", "b7b8r"] {
        rig.fake
            .on("POST", &move_path(p), Reply::json(r#"{"ok":true}"#));
    }
    game_with_board(rig, PROMO_LINE)
}

/// lichess-board: A pawn rests on the last rank
#[test]
fn a_pawn_resting_on_the_last_rank_is_not_sent_and_shows_the_picker_and_the_text() {
    let rig = Rig::new("rests");
    let (mut c, dev) = promotion_game(&rig);
    let before = pos(PROMO_LINE).board().clone();
    let pawn_up = with(&without(&before, &["b7"]), "b8", piece(Role::Pawn, true));
    settle(&mut c, &dev, &pawn_up);
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(status(&c), texts::PROMOTION_PROMPT);
    assert_eq!(lichess(&c)["promotion"], json!({"from":"b7","to":"b8"}));
}

/// lichess-board: The piece is put down
#[test]
fn the_new_piece_put_down_on_the_last_rank_sends_the_move_with_it() {
    let rig = Rig::new("put-down");
    let (mut c, dev) = promotion_game(&rig);
    let before = pos(PROMO_LINE).board().clone();
    let knight_up = with(&without(&before, &["b7"]), "b8", piece(Role::Knight, true));
    settle(&mut c, &dev, &knight_up);
    until(&mut c, "the request", |_| !rig.moves_sent().is_empty());
    assert_eq!(rig.moves_sent(), vec!["b7b8n"]);
}

/// lichess-board: The picker is used
#[test]
fn the_picker_sends_the_move_with_the_chosen_piece() {
    let rig = Rig::new("picker");
    let (mut c, dev) = promotion_game(&rig);
    let before = pos(PROMO_LINE).board().clone();
    let pawn_up = with(&without(&before, &["b7"]), "b8", piece(Role::Pawn, true));
    settle(&mut c, &dev, &pawn_up);
    assert_eq!(status(&c), texts::PROMOTION_PROMPT);
    send(
        &mut c,
        json!({"cmd":"move","from":"b7","to":"b8","promotion":"r"}),
    );
    until(&mut c, "the request", |_| !rig.moves_sent().is_empty());
    assert_eq!(rig.moves_sent(), vec!["b7b8r"]);
    assert!(lichess(&c)["promotion"].is_null(), "the picker goes");
}

// ---- lichess-board: the board differs ----

/// lichess-board: Mismatch on the user's turn
#[test]
fn a_mismatch_on_the_users_turn_names_the_running_clock_and_sends_nothing() {
    let rig = Rig::new("mismatch-user");
    let (mut c, dev) = game_with_board(&rig, E4E5);
    show_slowly(&mut c, &dev, pos("").board(), 12, 0);
    let squares = differs(&["e2", "e4", "e5", "e7"]);
    assert_eq!(status(&c), texts::board_differs_clock(&squares));
    assert_eq!(c.state()["boardWait"], "mismatch");
    assert_eq!(lichess(&c)["running"], "own", "the user's clock counts");
    assert!(rig.moves_sent().is_empty());
}

/// lichess-board: Mismatch on the opponent's turn
#[test]
fn a_mismatch_on_the_opponents_turn_shows_the_offline_text_and_the_clock_counts() {
    let rig = Rig::new("mismatch-opp");
    let (mut c, dev) = game_with_board(&rig, "e2e4 e7e5 g1f3");
    show_slowly(&mut c, &dev, pos("").board(), 12, 0);
    let text = status(&c);
    assert!(text.starts_with("Board and game do not match: "));
    assert!(!text.contains("Your clock is running."));
    assert_eq!(lichess(&c)["running"], "opponent");
}

/// lichess-board: The user plays on the screen instead
#[test]
fn a_touch_move_while_the_board_differs_is_sent_and_the_board_is_compared_with_the_new_position() {
    let rig = Rig::new("screen");
    rig.fake
        .on("POST", &move_path("g1f3"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, E4E5);
    show_slowly(&mut c, &dev, pos("").board(), 12, 0);
    assert_eq!(c.state()["boardWait"], "mismatch");
    send(&mut c, json!({"cmd":"move","from":"g1","to":"f3"}));
    until(&mut c, "the request", |_| rig.moves_sent().len() == 1);
    show_slowly(&mut c, &dev, pos("").board(), 12, 0);
    assert_eq!(rig.moves_sent(), vec!["g1f3"]);
    let state = c.state();
    assert_eq!(state["boardWait"], "mismatch");
    // The squares differ from the new position (the knight on f3, the pawns on e4 and e5).
    let squares: Vec<String> = state["mismatchSquares"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect();
    assert!(squares.contains(&"f3".to_string()));
}

/// lichess-board: Lichess refuses a board move
#[test]
fn a_refused_board_move_takes_the_game_back_and_says_to_move_the_pieces_back() {
    let rig = Rig::new("refused");
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(400));
    let (mut c, dev) = game_with_board(&rig, "");
    let after = pos(E4).board().clone();
    settle(&mut c, &dev, &after);
    until(&mut c, "the refusal", |c| {
        status(c) == texts::MOVE_REFUSED_BOARD
    });
    assert!(c.state()["fen"]
        .as_str()
        .unwrap()
        .starts_with("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR"));
    assert_eq!(rig.moves_sent().len(), 1);
}

/// lichess-board: Lichess refuses a board move
#[test]
fn the_ask_to_move_the_pieces_back_goes_when_the_board_shows_the_game_again() {
    let rig = Rig::new("refused-back");
    rig.fake.on("POST", &move_path("e2e4"), Reply::status(400));
    let (mut c, dev) = game_with_board(&rig, "");
    let after = pos(E4).board().clone();
    settle(&mut c, &dev, &after);
    until(&mut c, "the refusal", |c| {
        status(c) == texts::MOVE_REFUSED_BOARD
    });
    // The pieces are put back: the text goes and the prompt of the move is shown.
    sync(&mut c, &dev, pos("").board());
    assert_eq!(status(&c), texts::YOUR_MOVE_ON_BOARD);
    // A piece lifted afterwards does not bring the text back.
    let lifted = without(pos("").board(), &["a2"]);
    show_slowly(&mut c, &dev, &lifted, 12, 0);
    assert!(!status(&c).contains("did not accept"), "{}", status(&c));
}

// ---- lichess-board: the opponent's move ----

/// A game after White's `g1f3` with the board showing it; Bob then plays `b8c6`.
const BEFORE_REPLY: &str = "e2e4 e7e5 g1f3";
const AFTER_REPLY: &str = "e2e4 e7e5 g1f3 b8c6";

/// lichess-board: One opponent move
#[test]
fn one_opponent_move_is_lit_and_the_lights_go_out_when_it_is_made() {
    let rig = Rig::new("one");
    let (mut c, dev) = game_with_board(&rig, BEFORE_REPLY);
    inject_line(&mut c, state_line(AFTER_REPLY));
    c.poll_board();
    assert_eq!(written(&dev).last().cloned(), Some(leds(&["b8", "c6"])));
    assert_eq!(status(&c), texts::MAKE_OPPONENT_MOVE);
    assert_eq!(c.state()["boardWait"], "makeMove");
    // The board shows the position before: still expected, no mismatch.
    show_slowly(&mut c, &dev, pos(BEFORE_REPLY).board(), 12, 0);
    assert_eq!(status(&c), texts::MAKE_OPPONENT_MOVE);
    // The move is made.
    show_slowly(&mut c, &dev, pos(AFTER_REPLY).board(), 10, 0);
    assert_eq!(written(&dev).last().cloned(), Some(leds(&[])));
    assert_eq!(status(&c), texts::YOUR_MOVE_ON_BOARD);
}

/// lichess-board: A lit opponent move with the clock running
#[test]
fn a_lit_opponent_move_with_the_users_clock_running_is_no_mismatch() {
    let rig = Rig::new("lit-clock");
    let (mut c, dev) = game_with_board(&rig, BEFORE_REPLY);
    inject_line(&mut c, state_line(AFTER_REPLY));
    show_slowly(&mut c, &dev, pos(BEFORE_REPLY).board(), 15, 0);
    assert_eq!(lichess(&c)["running"], "own");
    assert_eq!(status(&c), texts::MAKE_OPPONENT_MOVE);
}

/// lichess-board: A lit opponent move and a board that shows something else
#[test]
fn a_lit_opponent_move_and_another_position_is_a_mismatch_and_the_lights_stay_on() {
    let rig = Rig::new("lit-other");
    let (mut c, dev) = game_with_board(&rig, BEFORE_REPLY);
    inject_line(&mut c, state_line(AFTER_REPLY));
    let writes = written(&dev).len();
    // Neither the position before nor after: the other knight moved.
    show_slowly(&mut c, &dev, pos("e2e4 e7e5 g1f3 g8f6").board(), 12, 0);
    assert_eq!(
        status(&c),
        texts::board_differs_clock(&differs(&["c6", "f6", "b8", "g8"]))
    );
    assert_eq!(written(&dev).len(), writes, "the lights are not touched");
}

/// lichess-board: A mismatch and a lost connection
#[test]
fn a_mismatch_with_the_stream_down_shows_the_connection_text_and_the_mismatch_returns() {
    let rig = Rig::new("mismatch-down");
    let (mut c, dev) = game_with_board(&rig, E4E5);
    show_slowly(&mut c, &dev, pos("").board(), 12, 0);
    assert!(status(&c).starts_with("Board and game do not match"));
    inject(&c, StreamEvent::Closed);
    drop(c.poll_net());
    assert_eq!(status(&c), texts::GAME_RECONNECTING);
    inject_line(&mut c, full(E4E5));
    show_slowly(&mut c, &dev, pos("").board(), 12, 0);
    assert!(status(&c).starts_with("Board and game do not match"));
}

/// lichess-board: Several moves at once after a reconnect
#[test]
fn several_opponent_moves_after_a_reconnect_are_a_mismatch_and_none_is_lit() {
    let rig = Rig::new("several");
    let (mut c, dev) = game_with_board(&rig, E4E5);
    let writes = written(&dev).len();
    inject(&c, StreamEvent::Closed);
    drop(c.poll_net());
    let later = "e2e4 e7e5 g1f3 b8c6 f1c4 g8f6";
    inject_line(&mut c, full(later));
    show_slowly(&mut c, &dev, pos(E4E5).board(), 12, 0);
    assert_eq!(written(&dev).len(), writes, "no old move is lit");
    assert_eq!(c.state()["boardWait"], "mismatch");
    show_slowly(&mut c, &dev, pos(later).board(), 10, 0);
    assert_eq!(c.state()["boardWait"], "none");
    assert_eq!(status(&c), texts::YOUR_MOVE_ON_BOARD);
}

// ---- lichess-board: the board is pulled out, or connected mid-game ----

/// lichess-board: Unplugged mid-game
#[test]
fn a_board_that_fails_mid_game_sends_nothing_goes_back_to_gadget_and_touch_still_works() {
    let rig = Rig::new("unplugged");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "");
    assert_eq!(rig.role(), "host");
    // A move half made: the pawn is in the air, then the cable goes.
    show_slowly(&mut c, &dev, &without(pos("").board(), &["e2"]), 5, 0);
    dev.lock().unwrap().fail_next_read = Some(Step::Reap);
    c.poll_board();
    assert_eq!(rig.role(), "gadget");
    assert_eq!(c.state()["board"], "disconnected");
    assert!(c.state()["notice"]
        .as_str()
        .unwrap()
        .contains(texts::BOARD_DISCONNECTED));
    run_for(&mut c, 100);
    assert!(rig.moves_sent().is_empty());
    send(&mut c, json!({"cmd":"move","from":"e2","to":"e4"}));
    until(&mut c, "the touch move", |_| rig.moves_sent().len() == 1);
    assert_eq!(rig.moves_sent(), vec!["e2e4"]);
}

/// lichess-board: Unplugged mid-game (the lights are forgotten and the clock goes on)
#[test]
fn unplugging_forgets_the_lit_move_and_the_clock_keeps_running() {
    let rig = Rig::new("unplugged-lit");
    let (mut c, dev) = game_with_board(&rig, BEFORE_REPLY);
    inject_line(&mut c, state_line(AFTER_REPLY));
    assert_eq!(status(&c), texts::MAKE_OPPONENT_MOVE);
    dev.lock().unwrap().fail_next_read = Some(Step::Reap);
    c.poll_board();
    assert_eq!(c.state()["board"], "disconnected");
    assert_eq!(rig.role(), "gadget");
    assert_eq!(c.state()["boardWait"], "none");
    assert_ne!(status(&c), texts::MAKE_OPPONENT_MOVE);
    assert_eq!(lichess(&c)["running"], "own");
}

/// lichess-board: Unplugged mid-game (and a board plugged in again is read against the live game)
#[test]
fn a_board_plugged_in_again_after_unplugging_is_compared_with_the_live_game() {
    let rig = Rig::new("replug");
    let (mut c, dev) = game_with_board(&rig, E4E5);
    dev.lock().unwrap().fail_next_read = Some(Step::Reap);
    c.poll_board();
    assert_eq!(c.state()["board"], "disconnected");
    let spare = rig.spare.borrow_mut().take().expect("a spare board");
    send(&mut c, json!({"cmd":"connectBoard"}));
    assert_eq!(rig.role(), "host");
    show_slowly(&mut c, &spare, pos("").board(), 12, 0);
    assert_eq!(c.state()["boardWait"], "mismatch");
    show_slowly(&mut c, &spare, pos(E4E5).board(), 10, 0);
    assert_eq!(status(&c), texts::YOUR_MOVE_ON_BOARD);
}

/// lichess-board: Connecting a board mid-game
#[test]
fn a_board_connected_mid_game_that_shows_another_position_is_a_mismatch_and_the_game_is_unchanged()
{
    let rig = Rig::new("connect");
    let (c, dev) = rig.start();
    let mut c = enter_game(&rig, c);
    inject_line(&mut c, full(E4E5));
    let fen = c.state()["fen"].clone();
    send(&mut c, json!({"cmd":"connectBoard"}));
    assert_eq!(rig.role(), "host");
    show_slowly(&mut c, &dev, pos("").board(), 12, 0);
    assert_eq!(
        status(&c),
        texts::board_differs_clock(&differs(&["e2", "e4", "e5", "e7"]))
    );
    assert_eq!(c.state()["fen"], fen);
    assert!(rig.moves_sent().is_empty());
}

// ---- chessnut-air in a Lichess game ----

/// chessnut-air: Entering a Lichess game with a board connected
#[test]
fn a_board_connected_before_the_game_is_compared_with_the_live_position() {
    let rig = Rig::new("entering");
    let (mut c, dev) = rig.start();
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"connectBoard"}));
    // The pieces are set up for something else in the menu.
    show_slowly(&mut c, &dev, pos(E4E5).board(), 10, 0);
    let mut c = enter_game(&rig, c);
    inject_line(&mut c, full(""));
    show_slowly(&mut c, &dev, pos(E4E5).board(), 12, 0);
    // Compared with the live (start) position, not with the saved offline game.
    assert_eq!(c.state()["boardWait"], "mismatch");
    assert!(status(&c).starts_with("Board and game do not match: e2, e4, e5, e7"));
    assert!(rig.moves_sent().is_empty());
    show_slowly(&mut c, &dev, pos("").board(), 10, 0);
    assert_eq!(status(&c), texts::YOUR_MOVE_ON_BOARD);
}

/// chessnut-air: Back to offline play
#[test]
fn after_the_game_the_board_is_compared_with_the_offline_game_with_the_offline_parameters() {
    let mut rig = Rig::new("back");
    rig.engine = true;
    let (mut c, dev) = game_with_board(&rig, BEFORE_REPLY);
    inject_line(&mut c, state_line(AFTER_REPLY));
    assert_eq!(c.state()["boardWait"], "makeMove");
    let mut over = state_line(AFTER_REPLY);
    over["status"] = json!("resign");
    over["winner"] = json!("black");
    inject_line(&mut c, over);
    send(&mut c, json!({"cmd": "back"}));
    send(&mut c, json!({"cmd": "back"}));
    send(&mut c, json!({"cmd":"continueGame"}));
    assert_eq!(c.state()["screen"], "offline");
    c.poll_board();
    assert_eq!(written(&dev).last().cloned(), Some(leds(&[])), "lights out");
    assert_eq!(c.state()["boardWait"], "none");
    // The offline game (start position): a board move needs only 3 reports there.
    show_slowly(&mut c, &dev, pos("").board(), 5, 0);
    show_slowly(&mut c, &dev, pos(E4).board(), 3, 0);
    assert_eq!(c.state()["moves"], json!(["e4"]));
}

// ---- a board move made during an outage is no move (review F4) ----

/// lichess-board: The stream is down (the board shows the game's position first, then a move)
#[test]
fn a_move_shown_during_an_outage_is_not_sent_when_the_stream_returns() {
    let rig = Rig::new("outage-move");
    rig.fake
        .on("POST", &move_path("e2e4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, "");
    inject(&c, StreamEvent::Closed);
    drop(c.poll_net());
    c.poll_board();
    // The board shows the game's position for a while (it is in step), then the move.
    show_slowly(&mut c, &dev, pos("").board(), 10, 0);
    let after = pos(E4).board().clone();
    settle(&mut c, &dev, &after);
    assert!(rig.moves_sent().is_empty());
    inject_line(&mut c, full(""));
    show_slowly(&mut c, &dev, &after, 12, GAP);
    run_for(&mut c, 200);
    assert!(rig.moves_sent().is_empty(), "nothing is sent for it");
    assert_eq!(c.state()["boardWait"], "mismatch");
    // It counts as differing until it shows the game's position.
    show_slowly(&mut c, &dev, pos("").board(), 10, 0);
    assert_eq!(c.state()["boardWait"], "none");
}

/// lichess-board: The stream is down (the opponent's lit move is completed during the outage)
#[test]
fn a_move_after_the_opponents_lit_move_made_during_an_outage_is_not_sent() {
    let rig = Rig::new("outage-lit");
    rig.fake
        .on("POST", &move_path("d2d4"), Reply::json(r#"{"ok":true}"#));
    let (mut c, dev) = game_with_board(&rig, BEFORE_REPLY);
    inject_line(&mut c, state_line(AFTER_REPLY));
    assert_eq!(status(&c), texts::MAKE_OPPONENT_MOVE);
    inject(&c, StreamEvent::Closed);
    drop(c.poll_net());
    c.poll_board();
    // Bob's move is made on the board, and then the user's own next move.
    show_slowly(&mut c, &dev, pos(AFTER_REPLY).board(), 10, 0);
    let own = pos(&format!("{AFTER_REPLY} d2d4")).board().clone();
    settle(&mut c, &dev, &own);
    inject_line(&mut c, full(AFTER_REPLY));
    show_slowly(&mut c, &dev, &own, 12, GAP);
    run_for(&mut c, 200);
    assert!(rig.moves_sent().is_empty());
    assert_eq!(c.state()["boardWait"], "mismatch");
}
