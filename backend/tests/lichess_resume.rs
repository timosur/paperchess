//! A locked Lichess game found again after a restart, and the lock-out (task 6.2 of
//! `lichess-play`): the controller is stopped and a new one starts on the same data directory and
//! the same fake Lichess. Time that matters (the limit, the retries) is passed to `poll_lock`;
//! nothing waits longer than about a second.

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fake_lichess::{FakeLichess, Reply, Step};
use paperchess::controller::{Controller, Settings};
use paperchess::lichess::client::Token;
use paperchess::lichess::flow::SignInSettings;
use paperchess::lichess::marker::{self, Loaded, Marker, Phase};
use paperchess::lichess::net::{NetEvent, StreamEvent, StreamKind};
use paperchess::lichess::token;
use paperchess::texts;
use serde_json::{json, Value};

const GAME: &str = "abcd1234";
const PLAYING: &str = "/api/account/playing";
const EVENTS: &str = "/api/stream/event";
const SEEK: &str = "/api/board/seek";

fn stream_path() -> String {
    format!("/api/board/game/stream/{GAME}")
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_millis() as u64
}

fn now() -> u64 {
    now_ms() / 1000
}

/// One entry of `nowPlaying`.
fn entry(id: &str, source: &str, rated: bool, speed: &str) -> Value {
    json!({"gameId":id,"fullId":format!("{id}abcd"),"color":"white","source":source,
        "rated":rated,"speed":speed,"hasMoved":true,"isMyTurn":true,
        "variant":{"key":"standard"}})
}

fn listing(entries: Vec<Value>) -> String {
    json!({"nowPlaying": entries}).to_string()
}

/// A `gameFull` of the user (White, `tester`) against Bob.
fn full(moves: &str, clock: (u64, u64), rated: bool, created: Value, status: &str) -> Value {
    let mut v = json!({"id":GAME,"variant":{"key":"standard","name":"Standard"},"speed":"rapid",
        "rated":rated,"createdAt":created,
        "white":{"id":"tester","name":"tester","rating":1710},
        "black":{"id":"bob","name":"Bob","rating":1832},
        "initialFen":"startpos","clock":{"initial":clock.0,"increment":clock.1},
        "type":"gameFull",
        "state":{"type":"gameState","moves":moves,"wtime":590_000,"btime":600_000,
            "winc":5000,"binc":5000,"status":status}});
    if status == "mate" {
        v["state"]["winner"] = json!("black");
    }
    v
}

fn running_full() -> Value {
    full(
        "e2e4 e7e5",
        (600_000, 5000),
        false,
        json!(now_ms()),
        "started",
    )
}

struct Rig {
    dir: PathBuf,
    fake: FakeLichess,
    url: Option<String>,
    check_timeout: Duration,
    /// Run with the fake engine, so that a start of the engine can be seen.
    engine: bool,
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("pc-resume-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        fs::write(dir.join("role"), "host").expect("role");
        let rig = Rig {
            dir,
            fake: FakeLichess::start(),
            url: None,
            check_timeout: Duration::from_secs(5),
            engine: true,
        };
        rig.sign_in();
        rig.fake.on(
            "GET",
            "/api/account",
            Reply::json(r#"{"username":"tester"}"#),
        );
        rig
    }

    fn sign_in(&self) {
        token::save(
            &self.dir,
            &Token::new("lip_abcdefghijklmnop").expect("token"),
            now() + 1_000_000,
        )
        .expect("token file");
    }

    fn pidfile(&self) -> PathBuf {
        self.dir.join("engine.pid")
    }

    fn start(&self) -> Controller {
        let mut s = Settings::from_env();
        s.data_dir = self.dir.clone();
        if self.engine {
            s.engine_path = PathBuf::from("/bin/bash");
            s.engine_args = vec![
                PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                    .join("tests/fake_engine.sh")
                    .into_os_string(),
                self.dir.join("engine.log").into_os_string(),
                self.pidfile().into_os_string(),
            ];
        } else {
            s.engine_path = PathBuf::from("/nonexistent/engine");
        }
        s.movetime_ms = Some(100);
        s.role_path = self.dir.join("role");
        s.role_available = true;
        s.lichess_url = self.url.clone().unwrap_or_else(|| self.fake.url());
        s.lichess.backoff_base = Duration::from_millis(50);
        s.lichess.check_timeout = self.check_timeout;
        s.sign_in = SignInSettings {
            bind: "127.0.0.1:0".into(),
            lan_ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        };
        Controller::new(s)
    }

    /// A `game` marker of a 10+5 game with `locked_for` seconds of lock time.
    fn game_marker(&self, locked_for: u64) {
        let mut m = Marker::game(GAME, 10, 5, false, now());
        m.locked_for = locked_for;
        marker::save(&self.dir, &m).expect("marker");
    }

    /// A `seeking` marker of a 10+5 casual seek, sent `ago` seconds ago.
    fn seeking_marker(&self, ago: u64) {
        let m = Marker::seeking(10, 5, false, now() - ago);
        marker::save(&self.dir, &m).expect("marker");
    }

    fn marker(&self) -> Option<Marker> {
        match marker::load(&self.dir) {
            Loaded::Marker(m) => Some(m),
            _ => None,
        }
    }

    /// The game stream shows `gameFull` and stays open.
    fn game_stream(&self, full: Value) {
        self.fake.on(
            "GET",
            &stream_path(),
            Reply::stream(vec![Step::Line(full.to_string())]).hold_open(),
        );
    }

    fn requests(&self, path: &str) -> usize {
        self.fake.requests_for(path).len()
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
    c.poll_lock(Instant::now(), now_ms());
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
            "timed out waiting for {what}: {} / {}",
            c.state()["screen"],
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

fn status(c: &Controller) -> String {
    c.state()["status"].as_str().unwrap_or("").to_string()
}

fn notice(c: &Controller) -> String {
    c.state()["notice"].as_str().unwrap_or("").to_string()
}

fn legal(c: &Controller) -> usize {
    c.state()["legalMoves"].as_array().map_or(0, Vec::len)
}

/// The game is open and shows the server's position.
fn shows_the_game(c: &Controller) -> bool {
    c.state()["screen"] == "game" && c.state()["lichess"]["opponent"].is_string()
}

fn no_engine(rig: &Rig, c: &Controller) {
    assert!(!c.engine_running(), "no engine");
    assert!(!rig.pidfile().exists(), "no engine process was started");
}

// ---- found again after a restart ----

#[test]
fn the_app_is_closed_mid_game_and_started_again() {
    let rig = Rig::new("closed");
    // The first run: a seek, a match, the game on.
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(200)),
            Step::Line(
                json!({"type":"gameStart","game":{"gameId":GAME,"id":GAME,"color":"white",
                "source":"lobby","hasMoved":false,"speed":"rapid","rated":false,
                "status":{"id":20,"name":"started"},"variant":{"key":"standard"}}})
                .to_string(),
            ),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.game_stream(running_full());
    let mut first = rig.start();
    send(&mut first, json!({"cmd":"openPlay"}));
    send(&mut first, json!({"cmd":"setup"}));
    send(&mut first, json!({"cmd":"lichess"}));
    send(&mut first, json!({"cmd":"play"}));
    send(
        &mut first,
        json!({"cmd":"seek","control":"10+5","rated":false}),
    );
    until(&mut first, "the game", shows_the_game);
    assert!(rig.marker().is_some());
    first.shutdown();
    drop(first);
    // The app is started again.
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.fake.on(
        "POST",
        &format!("/api/board/game/{GAME}/move/g1f3"),
        Reply::json(r#"{"ok":true}"#),
    );
    let mut c = rig.start();
    let s = c.state();
    assert_eq!(s["screen"], "game");
    assert_eq!(s["status"], texts::RESUMING);
    no_engine(&rig, &c);
    until(&mut c, "the game again", |c| {
        shows_the_game(c) && legal(c) > 0
    });
    assert_eq!(c.state()["moves"], json!(["e4", "e5"]));
    assert_eq!(status(&c), "Your move.");
    send(&mut c, json!({"cmd":"move","from":"g1","to":"f3"}));
    until(&mut c, "the move", |_| {
        rig.requests(&format!("/api/board/game/{GAME}/move/g1f3")) == 1
    });
    assert!(rig.marker().is_some());
    no_engine(&rig, &c);
    c.shutdown();
}

/// The seek's game, whose stream shows the clock of the marker.
fn adoptable(rig: &Rig, created: Value) {
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.game_stream(full("", (600_000, 5000), false, created, "started"));
}

#[test]
fn the_app_crashes_right_after_the_match() {
    let rig = Rig::new("crash");
    rig.seeking_marker(30);
    adoptable(&rig, json!(now_ms()));
    let mut c = rig.start();
    assert_eq!(c.state()["screen"], "seek");
    no_engine(&rig, &c);
    until(&mut c, "the game", shows_the_game);
    let m = rig.marker().expect("the marker");
    assert_eq!(m.phase, Phase::Game);
    assert_eq!(m.game_id.as_deref(), Some(GAME));
    assert_eq!((m.time, m.increment, m.rated), (10, 5, false));
    assert_eq!(c.state()["screen"], "game");
    no_engine(&rig, &c);
    c.shutdown();
}

#[test]
fn the_seek_is_gone_after_a_restart() {
    let rig = Rig::new("seek-gone");
    rig.seeking_marker(30);
    rig.fake.on("GET", PLAYING, Reply::json(&listing(vec![])));
    let mut c = rig.start();
    assert_eq!(c.state()["screen"], "seek");
    assert!(c.lichess_mode());
    until(&mut c, "the end of the seek", |c| !c.lichess_mode());
    assert!(rig.marker().is_none());
    assert_eq!(c.state()["screen"], "menu");
    assert_eq!(notice(&c), texts::SEEK_ENDED);
    c.shutdown();
}

#[test]
fn a_game_that_is_not_the_seeks() {
    // The lobby game has another clock: it is tried, and not adopted.
    let rig = Rig::new("not-seeks-clock");
    rig.seeking_marker(30);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.game_stream(full(
        "",
        (900_000, 10_000),
        false,
        json!(now_ms()),
        "started",
    ));
    let mut c = rig.start();
    until(&mut c, "the end of the seek", |c| !c.lichess_mode());
    assert!(rig.marker().is_none());
    assert_eq!(c.state()["screen"], "menu");
    assert_eq!(notice(&c), texts::SEEK_ENDED);
    assert_ne!(c.state()["screen"], "game");
    c.shutdown();
    // A rated game is not tried at all.
    let rig = Rig::new("not-seeks-rated");
    rig.seeking_marker(30);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", true, "rapid")])),
    );
    rig.game_stream(running_full());
    let mut c = rig.start();
    until(&mut c, "the end of the seek", |c| !c.lichess_mode());
    assert!(rig.marker().is_none());
    assert_eq!(rig.requests(&stream_path()), 0, "its stream was not opened");
    assert_eq!(notice(&c), texts::SEEK_ENDED);
    c.shutdown();
    // Two lobby games that fit: no guess.
    let rig = Rig::new("not-seeks-two");
    rig.seeking_marker(30);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![
            entry(GAME, "lobby", false, "rapid"),
            entry("efgh5678", "lobby", false, "rapid"),
        ])),
    );
    let mut c = rig.start();
    until(&mut c, "the end of the seek", |c| !c.lichess_mode());
    assert!(rig.marker().is_none());
    assert_eq!(rig.requests(&stream_path()), 0);
    c.shutdown();
}

#[test]
fn the_game_ended_while_the_app_was_closed() {
    let rig = Rig::new("ended");
    rig.game_marker(5 * 60);
    rig.fake.on("GET", PLAYING, Reply::json(&listing(vec![])));
    rig.game_stream(full(
        "f2f3 e7e5 g2g4 d8h4",
        (600_000, 5000),
        false,
        json!(now_ms()),
        "mate",
    ));
    let mut c = rig.start();
    until(&mut c, "the result", |c| {
        status(c) == "Checkmate — Bob wins."
    });
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(c.state()["lichess"]["canDone"], true);
    assert!(rig.marker().is_none(), "the marker is deleted");
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert!(!c.lichess_mode());
    c.shutdown();
}

#[test]
fn the_game_is_unknown() {
    let rig = Rig::new("unknown");
    rig.game_marker(5 * 60);
    rig.fake.on("GET", PLAYING, Reply::json(&listing(vec![])));
    rig.fake.on("GET", &stream_path(), Reply::status(404));
    let mut c = rig.start();
    until(&mut c, "the end of the lock", |c| !c.lichess_mode());
    assert!(rig.marker().is_none());
    assert_eq!(c.state()["screen"], "menu");
    assert_eq!(notice(&c), texts::GAME_NOT_RUNNING);
    c.shutdown();
}

#[test]
fn restart_without_a_network() {
    let mut rig = Rig::new("no-network");
    rig.game_marker(5 * 60);
    // Nothing listens there.
    let dead = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = dead.local_addr().expect("addr").port();
    drop(dead);
    rig.url = Some(format!("http://127.0.0.1:{port}"));
    let mut c = rig.start();
    assert_eq!(status(&c), texts::RESUMING);
    until(&mut c, "the text", |c| {
        status(c) == texts::RESUME_NO_CONNECTION
    });
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(
        c.state()["lichess"],
        Value::Null,
        "no offline game is shown"
    );
    no_engine(&rig, &c);
    c.shutdown();
    // The retries follow the backoff: more than one, and not in a flood.
    let rig = Rig::new("no-network-retries");
    rig.game_marker(5 * 60);
    rig.fake.on("GET", PLAYING, Reply::status(503));
    let mut c = rig.start();
    until(&mut c, "three asks", |_| rig.requests(PLAYING) >= 3);
    assert_eq!(status(&c), texts::RESUME_NO_CONNECTION);
    assert!(
        rig.requests(PLAYING) < 10,
        "the backoff holds the asks back"
    );
    no_engine(&rig, &c);
    c.shutdown();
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
    let (status, headers, _) = http_get(port, &format!("/s/{path}"));
    assert_eq!(status, 302);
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
    let status = lines
        .next()
        .expect("status")
        .split(' ')
        .nth(1)
        .expect("code");
    let headers = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    (status.parse().expect("number"), headers, body.to_string())
}

#[test]
fn restart_with_a_revoked_token() {
    let rig = Rig::new("revoked");
    rig.game_marker(5 * 60);
    rig.fake.on_seq(
        "GET",
        PLAYING,
        vec![
            Reply::status(401),
            Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
        ],
    );
    rig.game_stream(running_full());
    let mut c = rig.start();
    until(&mut c, "the sign-in screen", |c| {
        c.state()["screen"] == "signIn"
    });
    assert_eq!(c.state()["lichess"]["status"], texts::SIGNIN_AGAIN_GAME);
    assert!(rig.marker().is_some(), "the marker stays");
    assert!(c.lichess_mode());
    no_engine(&rig, &c);
    // After signing in the game is continued.
    complete_sign_in(&rig, &mut c);
    until(&mut c, "the game again", |c| {
        shows_the_game(c) && legal(c) > 0
    });
    assert!(rig.marker().is_some());
    no_engine(&rig, &c);
    c.shutdown();
}

// ---- inside the lock ----

#[test]
fn no_network_inside_the_lock() {
    let mut rig = Rig::new("inside");
    rig.game_marker(5 * 60);
    let dead = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = dead.local_addr().expect("addr").port();
    drop(dead);
    rig.url = Some(format!("http://127.0.0.1:{port}"));
    let mut c = rig.start();
    until(&mut c, "the text", |c| {
        status(c) == texts::RESUME_NO_CONNECTION
    });
    assert_eq!(
        notice(&c),
        "Offline play will be available again in about 80 min."
    );
    no_engine(&rig, &c);
    c.shutdown();
}

#[test]
fn a_revoked_token_inside_and_after_the_lock() {
    let rig = Rig::new("revoked-lock");
    rig.game_marker(5 * 60);
    rig.fake.on("GET", PLAYING, Reply::status(401));
    let mut c = rig.start();
    until(&mut c, "the sign-in screen", |c| {
        c.state()["screen"] == "signIn"
    });
    assert_eq!(c.state()["lichess"]["status"], texts::SIGNIN_AGAIN_GAME);
    no_engine(&rig, &c);
    // The limit of a 10+5 game: the check has no token, the lock ends, no sign-in needed.
    c.poll_lock(
        Instant::now() + Duration::from_secs(81 * 60),
        now_ms() + 81 * 60 * 1000,
    );
    assert!(rig.marker().is_none());
    assert!(!c.lichess_mode());
    c.shutdown();
}

#[test]
fn a_locked_out_user_with_no_second_device() {
    let rig = Rig::new("locked-out");
    rig.game_marker(5 * 60);
    rig.fake.on("GET", PLAYING, Reply::status(401));
    let mut c = rig.start();
    until(&mut c, "the sign-in screen", |c| {
        c.state()["screen"] == "signIn"
    });
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "game", "the game screen stays");
    assert_eq!(status(&c), texts::SIGNIN_AGAIN_GAME);
    assert!(rig.marker().is_some());
    no_engine(&rig, &c);
    // The lock ends by itself at the limit.
    c.poll_lock(
        Instant::now() + Duration::from_secs(81 * 60),
        now_ms() + 81 * 60 * 1000,
    );
    assert!(rig.marker().is_none());
    assert!(!c.lichess_mode());
    assert_eq!(c.state()["screen"], "menu");
    c.shutdown();
}

#[test]
fn the_server_ends_the_game_first() {
    let rig = Rig::new("server-ends");
    rig.game_marker(3 * 60);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.fake.on(
        "GET",
        &stream_path(),
        Reply::stream(vec![
            Step::Line(running_full().to_string()),
            Step::Pause(Duration::from_millis(300)),
            Step::Line(
                json!({"type":"gameState","moves":"e2e4 e7e5","wtime":1,"btime":1,
                "winc":0,"binc":0,"status":"resign","winner":"black"})
                .to_string(),
            ),
        ])
        .hold_open(),
    );
    let mut c = rig.start();
    until(&mut c, "the game", shows_the_game);
    assert!(rig.marker().is_some());
    until(&mut c, "the end", |c| {
        c.state()["lichess"]["canDone"] == true
    });
    assert!(rig.marker().is_none(), "long before the limit");
    c.shutdown();
}

/// The game is open, the lock at `locked_for` seconds, the list answers `later` after the first.
fn running_with(rig: &Rig, locked_for: u64, later: Reply) -> Controller {
    rig.game_marker(locked_for);
    rig.fake.on_seq(
        "GET",
        PLAYING,
        vec![
            Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
            later,
        ],
    );
    rig.game_stream(running_full());
    let mut c = rig.start();
    until(&mut c, "the game", shows_the_game);
    c
}

#[test]
fn the_deadline_with_the_game_still_listed() {
    let rig = Rig::new("deadline-listed");
    let listed = Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")]));
    let mut c = running_with(&rig, 5 * 60, listed);
    c.poll_lock(
        Instant::now() + Duration::from_secs(81 * 60),
        now_ms() + 81 * 60 * 1000,
    );
    until(&mut c, "the second check", |_| rig.requests(PLAYING) == 2);
    run_for(&mut c, 200);
    assert!(c.lichess_mode(), "the lock stays");
    assert!(rig.marker().is_some());
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(c.state()["lichess"]["canDone"], false);
    no_engine(&rig, &c);
    c.shutdown();
}

#[test]
fn the_lock_stays_while_the_game_is_still_listed() {
    let rig = Rig::new("engine-listed");
    let listed = Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")]));
    let mut c = running_with(&rig, 5 * 60, listed);
    c.poll_lock(
        Instant::now() + Duration::from_secs(81 * 60),
        now_ms() + 81 * 60 * 1000,
    );
    until(&mut c, "the check", |_| rig.requests(PLAYING) == 2);
    run_for(&mut c, 300);
    assert!(c.lichess_mode());
    assert!(!c.engine_running());
    assert!(!rig.pidfile().exists(), "the engine is not started");
    assert!(rig.marker().is_some());
    c.shutdown();
}

/// The game stream of the game on the screen ends, and Lichess answers `503` to the next ones.
fn stream_goes_down(rig: &Rig, c: &mut Controller) {
    rig.fake.on("GET", &stream_path(), Reply::status(503));
    let net = c.net().expect("a network handle");
    let gen = net.current_gen(StreamKind::Game).expect("a game stream");
    net.inject_for_test(NetEvent::Stream {
        kind: StreamKind::Game,
        gen,
        event: StreamEvent::Closed,
    });
    until(c, "the stream is down", |c| {
        c.state()["lichess"]["connected"] == false
    });
}

#[test]
fn the_deadline_with_no_network_and_the_stream_down() {
    let rig = Rig::new("deadline-nonet");
    let mut c = running_with(&rig, 5 * 60, Reply::status(503));
    stream_goes_down(&rig, &mut c);
    c.poll_lock(
        Instant::now() + Duration::from_secs(81 * 60),
        now_ms() + 81 * 60 * 1000,
    );
    until(&mut c, "the end of the lock", |_| rig.marker().is_none());
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(status(&c), texts::GAME_MUST_HAVE_ENDED);
    assert_eq!(c.state()["lichess"]["canDone"], true);
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert!(!c.lichess_mode());
    c.shutdown();
}

// ---- adoption ----

/// A seek adopted with `created` as the game's `createdAt`: the marker that results.
fn adopted_with(tag: &str, created: Value) -> (Marker, u64) {
    let rig = Rig::new(tag);
    // The seek was sent five minutes ago: its time must not be the game's.
    rig.seeking_marker(300);
    adoptable(&rig, created);
    let mut c = rig.start();
    until(&mut c, "the game", shows_the_game);
    let at = now();
    let m = rig.marker().expect("the marker");
    c.shutdown();
    (m, at)
}

#[test]
fn a_game_adopted_from_a_seek() {
    // Created 40 minutes ago: its own start, and 40 minutes of lock time.
    let created = now_ms() - 40 * 60 * 1000;
    let (m, _) = adopted_with("adopt-40", json!(created));
    assert_eq!(m.started_at, created / 1000);
    assert!((2400..2410).contains(&m.locked_for), "{}", m.locked_for);
    // Missing, invalid or in the future: the time of adoption, never the seek's (5 minutes ago).
    let cases = [
        ("adopt-missing", Value::Null),
        ("adopt-text", json!("yesterday")),
        ("adopt-old", json!(1_000_000u64)),
        ("adopt-future", json!(now_ms() + 3_600_000)),
    ];
    for (tag, created) in cases {
        let (m, at) = adopted_with(tag, created.clone());
        assert!(
            m.started_at >= at - 5 && m.started_at <= at,
            "{tag}: startedAt {} is not the time of adoption {at}",
            m.started_at
        );
        assert!(m.locked_for < 5, "{tag}: lockedFor {}", m.locked_for);
    }
}

// ---- leaving ----

#[test]
fn leaving_is_refused() {
    let rig = Rig::new("leaving");
    rig.game_marker(5 * 60);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.game_stream(running_full());
    let mut c = rig.start();
    until(&mut c, "the game", shows_the_game);
    let before = c.state();
    for command in [
        json!({"cmd": "back"}),
        json!({"cmd": "back"}),
        json!({"cmd": "back"}),
        json!({"cmd":"newGame","colour":"white","strength":1800}),
        json!({"cmd":"takeBack"}),
        json!({"cmd":"continueGame"}),
    ] {
        send(&mut c, command.clone());
        assert_eq!(c.state()["screen"], "game", "{command}");
        assert_eq!(c.state()["fen"], before["fen"], "{command}");
        assert_eq!(c.state()["moves"], before["moves"], "{command}");
        assert!(!c.engine_running(), "{command}");
    }
    assert!(rig.marker().is_some());
    no_engine(&rig, &c);
    c.shutdown();
}

// ---- the first state ----

#[test]
fn the_first_state_does_not_wait_for_the_resume_check() {
    let mut rig = Rig::new("first-state");
    rig.check_timeout = Duration::from_secs(10);
    rig.game_marker(5 * 60);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![])).delay_head(Duration::from_secs(1)),
    );
    let started = Instant::now();
    let mut c = rig.start();
    let s = c.state();
    // The check answers after 1 s: the first state must not wait for it.
    assert!(started.elapsed() < Duration::from_millis(800));
    assert_eq!(s["screen"], "game");
    assert_eq!(s["status"], texts::RESUMING);
    no_engine(&rig, &c);
    c.shutdown();
}

#[test]
fn restart_without_a_token_opens_the_sign_in_screen_and_keeps_the_marker() {
    let rig = Rig::new("no-token");
    rig.game_marker(5 * 60);
    token::delete(&rig.dir).expect("token file gone");
    let mut c = rig.start();
    let s = c.state();
    assert_eq!(s["screen"], "signIn");
    assert_eq!(s["lichess"]["status"], texts::SIGNIN_AGAIN_GAME);
    assert!(rig.marker().is_some());
    assert!(c.lichess_mode());
    no_engine(&rig, &c);
    assert_eq!(rig.requests(PLAYING), 0, "nothing is asked without a token");
    c.shutdown();
}

// ---- a match found again from a `seeking` marker keeps trying (review F3) ----

#[test]
fn a_candidate_stream_that_fails_once_is_opened_again_and_ends_in_the_game() {
    let mut rig = Rig::new("candidate-503");
    rig.engine = false;
    rig.seeking_marker(30);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.fake.on_seq(
        "GET",
        &stream_path(),
        vec![
            Reply::status(503),
            Reply::stream(vec![Step::Line(
                full("", (600_000, 5000), false, json!(now_ms()), "started").to_string(),
            )])
            .hold_open(),
        ],
    );
    let mut c = rig.start();
    until(&mut c, "the first stream request", |_| {
        rig.requests(&stream_path()) >= 1
    });
    // The failure is handled and the retry waits: the loop is not told to spin.
    for _ in 0..100 {
        turn(&mut c);
        if c.wait() > Duration::ZERO {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    assert!(
        c.wait() > Duration::ZERO,
        "the loop would spin while the retry is pending"
    );
    until(&mut c, "the game", shows_the_game);
    assert!(rig.requests(&stream_path()) >= 2);
    assert_eq!(rig.marker().expect("marker").phase, Phase::Game);
    c.shutdown();
}

#[test]
fn a_failed_game_marker_write_is_tried_again_and_ends_in_the_game() {
    let mut rig = Rig::new("candidate-write");
    rig.engine = false;
    rig.seeking_marker(30);
    adoptable(&rig, json!(now_ms()));
    let mut c = rig.start();
    // The marker cannot be replaced now (a folder is in its place); it can later.
    let path = rig.dir.join("lichess.json");
    fs::remove_file(&path).expect("remove the marker");
    fs::create_dir(&path).expect("a folder in its place");
    until(&mut c, "the first stream request", |_| {
        rig.requests(&stream_path()) >= 1
    });
    run_for(&mut c, 300);
    assert!(!shows_the_game(&c), "the marker could not be written");
    fs::remove_dir(&path).expect("remove the folder");
    until(&mut c, "the game", shows_the_game);
    assert_eq!(rig.marker().expect("marker").phase, Phase::Game);
    c.shutdown();
}

#[test]
fn a_failed_deadline_check_keeps_the_lock_while_the_game_stream_is_open() {
    let rig = Rig::new("deadline-open");
    let mut c = running_with(&rig, 5 * 60, Reply::status(503));
    c.poll_lock(
        Instant::now() + Duration::from_secs(81 * 60),
        now_ms() + 81 * 60 * 1000,
    );
    until(&mut c, "the check", |_| rig.requests(PLAYING) == 2);
    run_for(&mut c, 400);
    assert!(c.lichess_mode(), "the lock stays");
    assert!(rig.marker().is_some(), "the marker stays");
    assert_eq!(c.state()["lichess"]["canDone"], false);
    assert!(!c.engine_running());
    assert!(!rig.pidfile().exists(), "the engine is not started");
    c.shutdown();
}

#[test]
fn a_deadline_check_with_no_answer_keeps_the_lock_while_the_game_stream_is_open() {
    let mut rig = Rig::new("deadline-silent");
    rig.check_timeout = Duration::from_millis(400);
    let mut c = running_with(
        &rig,
        5 * 60,
        Reply::json(&listing(vec![])).delay_head(Duration::from_secs(3)),
    );
    let at = Instant::now() + Duration::from_secs(81 * 60);
    c.poll_lock(at, now_ms() + 81 * 60 * 1000);
    until(&mut c, "the check", |_| rig.requests(PLAYING) == 2);
    // No answer within the timeout.
    c.poll_lock(
        at + Duration::from_secs(1),
        now_ms() + 81 * 60 * 1000 + 1000,
    );
    run_for(&mut c, 200);
    assert!(c.lichess_mode(), "the lock stays");
    assert!(rig.marker().is_some(), "the marker stays");
    assert_eq!(c.state()["lichess"]["canDone"], false);
    assert!(!c.engine_running());
    assert!(!rig.pidfile().exists(), "the engine is not started");
    c.shutdown();
}

#[test]
fn a_401_on_the_deadline_check_with_the_game_stream_open_offers_sign_in_again() {
    let rig = Rig::new("deadline-401");
    let mut c = running_with(&rig, 5 * 60, Reply::status(401));
    c.poll_lock(
        Instant::now() + Duration::from_secs(81 * 60),
        now_ms() + 81 * 60 * 1000,
    );
    until(&mut c, "the check", |_| rig.requests(PLAYING) == 2);
    until(&mut c, "the sign-in offer", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    let s = c.state();
    assert_eq!(s["screen"], "game");
    assert_eq!(s["lichess"]["connected"], false);
    assert!(rig.marker().is_some(), "the marker stays");
    assert!(c.lichess_mode());
    assert!(!c.engine_running());
    assert!(!rig.pidfile().exists(), "the engine is not started");
    c.shutdown();
}

#[test]
fn a_failing_candidate_stream_after_the_seek_limit_does_not_flood_the_playing_list() {
    let mut rig = Rig::new("candidate-flood");
    rig.engine = false;
    let mut m = Marker::seeking(10, 5, false, now() - 26 * 60);
    m.locked_for = 26 * 60;
    marker::save(&rig.dir, &m).expect("marker");
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.fake.on("GET", &stream_path(), Reply::status(503));
    let mut c = rig.start();
    let until_at = Instant::now() + Duration::from_secs(3);
    while Instant::now() < until_at {
        turn(&mut c);
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(
        rig.requests(PLAYING) <= 2,
        "{} requests of the playing list in 3 s",
        rig.requests(PLAYING)
    );
    c.shutdown();
}

#[test]
fn a_finished_candidate_game_with_a_failed_marker_write_ends_on_the_menu() {
    let mut rig = Rig::new("candidate-finished");
    rig.engine = false;
    rig.seeking_marker(30);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.game_stream(full(
        "f2f3 e7e5 g2g4 d8h4",
        (600_000, 5000),
        false,
        json!(now_ms()),
        "mate",
    ));
    let mut c = rig.start();
    // The marker cannot be replaced (a folder is in its place), and is not tried again.
    let path = rig.dir.join("lichess.json");
    fs::remove_file(&path).expect("remove the marker");
    fs::create_dir(&path).expect("a folder in its place");
    until(&mut c, "the first stream request", |_| {
        rig.requests(&stream_path()) >= 1
    });
    run_for(&mut c, 600);
    let s = c.state();
    assert_eq!(s["screen"], "menu", "{s}");
    assert!(!c.lichess_mode(), "offline play is possible again");
    c.shutdown();
}

// ---- `Sign in again` stays offered after `Cancel` (review F6, and F3 for a candidate) ----

#[test]
fn after_cancel_on_the_sign_in_of_a_locked_game_sign_in_again_is_offered() {
    let rig = Rig::new("cancel-game");
    rig.game_marker(5 * 60);
    token::delete(&rig.dir).expect("token file gone");
    let mut c = rig.start();
    assert_eq!(c.state()["screen"], "signIn");
    send(&mut c, json!({"cmd": "back"}));
    let s = c.state();
    assert_eq!(s["screen"], "game");
    assert_eq!(s["lichess"]["signInAgain"], true);
    // game-screen-players: the bars of a locked game name no engine and show no offline captures.
    for side in ["white", "black"] {
        assert_eq!(s["players"][side]["kind"], "person", "{s}");
        assert_ne!(s["players"][side]["name"], "Stockfish", "{s}");
        assert_eq!(s["players"][side]["rating"], "", "{s}");
        assert_eq!(s["players"][side]["captured"], "", "{s}");
    }
    send(&mut c, json!({"cmd":"signIn"}));
    assert_eq!(c.state()["screen"], "signIn");
    assert!(rig.marker().is_some());
    c.shutdown();
}

#[test]
fn after_cancel_on_the_sign_in_of_a_locked_seek_sign_in_again_is_offered() {
    let rig = Rig::new("cancel-seek");
    rig.seeking_marker(30);
    token::delete(&rig.dir).expect("token file gone");
    let mut c = rig.start();
    assert_eq!(c.state()["screen"], "signIn");
    send(&mut c, json!({"cmd": "back"}));
    let s = c.state();
    assert_eq!(s["screen"], "seek");
    assert_eq!(s["lichess"]["signInAgain"], true);
    send(&mut c, json!({"cmd":"signIn"}));
    assert_eq!(c.state()["screen"], "signIn");
    c.shutdown();
}

#[test]
fn a_401_on_the_stream_of_a_candidate_game_offers_sign_in_again_on_the_seek_screen() {
    let mut rig = Rig::new("candidate-401");
    rig.engine = false;
    rig.seeking_marker(30);
    rig.fake.on(
        "GET",
        PLAYING,
        Reply::json(&listing(vec![entry(GAME, "lobby", false, "rapid")])),
    );
    rig.fake.on("GET", &stream_path(), Reply::status(401));
    let mut c = rig.start();
    until(&mut c, "the sign-in offer", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    assert_eq!(c.state()["screen"], "seek");
    assert!(rig.marker().is_some(), "the marker stays");
    send(&mut c, json!({"cmd":"signIn"}));
    assert_eq!(c.state()["screen"], "signIn");
    c.shutdown();
}
