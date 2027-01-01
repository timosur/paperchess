//! The seek through the controller against the fake Lichess (`lichess-seek` and the seek
//! scenarios of `lichess-network`, task 4.3 of `lichess-play`). Time that matters (20 minutes,
//! 5 s, sleep) is passed to `poll_seek`; nothing waits longer than about a second.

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
use paperchess::lichess::token;
use serde_json::{json, Value};

const SEEK: &str = "/api/board/seek";
const EVENTS: &str = "/api/stream/event";
const GAME_ID: &str = "5IrD6Gzz";

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_millis() as u64
}

fn game_start(id: &str, source: &str, has_moved: bool) -> String {
    game_start_of(id, source, has_moved, "rapid", false)
}

fn game_start_of(id: &str, source: &str, has_moved: bool, speed: &str, rated: bool) -> String {
    json!({"type":"gameStart","game":{"gameId":id,"id":id,"source":source,"hasMoved":has_moved,
        "speed":speed,"rated":rated,"status":{"id":20,"name":"started"},
        "variant":{"key":"standard"}}})
    .to_string()
}

struct Rig {
    dir: PathBuf,
    fake: FakeLichess,
    url: Option<String>,
    idle: Option<Duration>,
    /// Run with the fake engine, so that a start of the engine can be seen.
    engine: bool,
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("pc-seek-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        let rig = Rig {
            dir,
            fake: FakeLichess::start(),
            url: None,
            idle: None,
            engine: false,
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
        rig
    }

    /// The event stream stays open and silent; the seek stays open and silent.
    fn quiet(&self) {
        self.fake.on("GET", EVENTS, Reply::lines(&[]).hold_open());
        self.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    }

    fn start(&self) -> Controller {
        let mut s = Settings::from_env();
        s.data_dir = self.dir.clone();
        s.engine_path = if self.engine {
            s.engine_args = vec![PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fake_engine.sh")
                .into_os_string()];
            PathBuf::from("/bin/bash")
        } else {
            PathBuf::from("/nonexistent/engine")
        };
        s.role_available = false;
        s.role_path = self.dir.join("no-role");
        s.lichess_url = self.url.clone().unwrap_or_else(|| self.fake.url());
        s.lichess.backoff_base = Duration::from_millis(50);
        if let Some(idle) = self.idle {
            s.lichess.idle_limit = idle;
        }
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

    fn seek_requests(&self) -> usize {
        self.fake.requests_for(SEEK).len()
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

/// Home → Play → New game with Lichess chosen.
fn open_new_game(c: &mut Controller) {
    send(c, json!({"cmd": "openPlay"}));
    send(c, json!({"cmd": "setup"}));
    send(c, json!({"cmd": "lichess"}));
}

/// One turn of the loop.
fn turn(c: &mut Controller) {
    drop(c.poll_net());
    c.poll_seek(Instant::now(), now_ms());
}

/// Run the loop until `done` holds.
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
            c.state()["lichess"]
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Run the loop for `ms` milliseconds.
fn run_for(c: &mut Controller, ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        turn(c);
        std::thread::sleep(Duration::from_millis(10));
    }
}

fn seek_screen(c: &Controller) -> Value {
    c.state()["lichess"].clone()
}

fn phase(c: &Controller) -> String {
    seek_screen(c)["phase"].as_str().unwrap_or("").to_string()
}

/// The signed-in user opens the seek screen.
fn open_seek(c: &mut Controller) {
    open_new_game(c);
    send(c, json!({"cmd":"play"}));
    assert_eq!(c.state()["screen"], "seek");
}

fn start_seek(c: &mut Controller, control: &str, rated: bool) {
    send(c, json!({"cmd":"seek","control":control,"rated":rated}));
}

/// Open the screen, tap `Rapid 10 + 5` and wait for the open seek request.
fn waiting(rig: &Rig) -> Controller {
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+5", false);
    until(&mut c, "the seek request", |_| rig.seek_requests() == 1);
    c
}

// ---- lichess-seek ----

#[test]
fn the_choices_are_five_rapid_and_classical_controls_with_back() {
    let rig = Rig::new("choices");
    let mut c = rig.start();
    open_seek(&mut c);
    let l = seek_screen(&c);
    assert_eq!(l["phase"], "choose");
    assert_eq!(c.state()["back"], "active");
    let labels: Vec<&str> = l["controls"]
        .as_array()
        .expect("controls")
        .iter()
        .filter_map(|c| c["label"].as_str())
        .collect();
    assert_eq!(
        labels,
        [
            "Rapid 10 + 0",
            "Rapid 10 + 5",
            "Rapid 15 + 10",
            "Classical 30 + 0",
            "Classical 30 + 20"
        ]
    );
    // Opening the screen opens no stream and sends no seek.
    assert!(rig.fake.requests_for(EVENTS).is_empty() && rig.fake.requests_for(SEEK).is_empty());
}

#[test]
fn rated_is_sent_as_rated_true_to_the_same_endpoint() {
    let rig = Rig::new("rated");
    rig.quiet();
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+5", true);
    until(&mut c, "the seek request", |_| rig.seek_requests() == 1);
    let r = &rig.fake.requests_for(SEEK)[0];
    assert_eq!(r.method, "POST");
    assert_eq!(r.param("time").as_deref(), Some("10"));
    assert_eq!(r.param("increment").as_deref(), Some("5"));
    assert_eq!(r.param("rated").as_deref(), Some("true"));
    assert!(r.param("ratingRange").is_none());
    assert!(rig.marker().expect("marker").rated);
    let l = seek_screen(&c);
    assert_eq!(
        (l["phase"].as_str(), l["rated"].as_bool()),
        (Some("waiting"), Some(true))
    );
}

#[test]
fn a_seek_started_without_the_choice_is_casual_after_a_rated_one() {
    let rig = Rig::new("casual");
    rig.quiet();
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", true);
    until(&mut c, "the seek request", |_| rig.seek_requests() == 1);
    send(&mut c, json!({"cmd":"seekCancel"}));
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "setup");
    send(&mut c, json!({"cmd":"play"}));
    // The command without `rated` is what the screen sends when nothing was touched.
    send(&mut c, json!({"cmd":"seek","control":"10+0"}));
    until(&mut c, "the second seek", |_| rig.seek_requests() == 2);
    assert_eq!(
        rig.fake.requests_for(SEEK)[1].param("rated").as_deref(),
        Some("false")
    );
    assert!(!rig.marker().expect("marker").rated);
}

#[test]
fn the_event_stream_is_open_before_the_seek_is_sent_and_the_engine_is_off() {
    let rig = Rig::new("waiting");
    rig.quiet();
    let mut c = waiting(&rig);
    let events = rig.fake.requests_for(EVENTS);
    let seeks = rig.fake.requests_for(SEEK);
    assert_eq!((events.len(), seeks.len()), (1, 1));
    assert!(events[0].id < seeks[0].id, "events first");
    assert_eq!(seeks[0].param("time").as_deref(), Some("10"));
    assert_eq!(seeks[0].param("increment").as_deref(), Some("5"));
    assert_eq!(seeks[0].param("rated").as_deref(), Some("false"));
    let l = seek_screen(&c);
    assert_eq!(l["phase"], "waiting");
    assert_eq!(l["label"], "Rapid 10 + 5");
    assert_eq!(l["rated"], false);
    assert!(!c.engine_running());
    let m = rig.marker().expect("marker");
    assert_eq!((m.phase, m.time, m.increment), (Phase::Seeking, 10, 5));
    c.shutdown();
}

#[test]
fn cancelling_closes_the_seek_within_a_second_and_shows_the_choices() {
    let rig = Rig::new("cancel");
    rig.quiet();
    let mut c = waiting(&rig);
    let at = Instant::now();
    send(&mut c, json!({"cmd":"seekCancel"}));
    let closed = rig
        .fake
        .wait_for_close(SEEK, Duration::from_secs(2))
        .expect("the seek connection closed");
    assert!(closed.saturating_duration_since(at) <= Duration::from_secs(1));
    assert!(rig.marker().is_none(), "the marker is deleted");
    let l = seek_screen(&c);
    assert_eq!(
        (l["phase"].as_str(), l["status"].as_str()),
        (Some("choose"), Some("Seek cancelled."))
    );
}

#[test]
fn a_lobby_game_that_starts_after_cancelling_is_aborted_and_not_shown() {
    let rig = Rig::new("late");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::AfterClose(SEEK.to_string()),
            Step::Line(game_start(GAME_ID, "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "POST",
        &format!("/api/board/game/{GAME_ID}/abort"),
        Reply::json("{\"ok\":true}"),
    );
    let mut c = waiting(&rig);
    send(&mut c, json!({"cmd":"seekCancel"}));
    until(&mut c, "the abort", |_| {
        !rig.fake
            .requests_for(&format!("/api/board/game/{GAME_ID}/abort"))
            .is_empty()
    });
    run_for(&mut c, 100);
    let state = c.state();
    assert_eq!(state["screen"], "seek");
    assert_eq!(state["lichess"]["phase"], "choose");
    assert!(rig.marker().is_none());
    assert!(rig
        .fake
        .requests_for(&format!("/api/board/game/stream/{GAME_ID}"))
        .is_empty());
}

#[test]
fn a_game_start_during_the_seek_stores_the_game_marker_and_opens_the_game() {
    let rig = Rig::new("matched");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(400)),
            Step::Line(game_start(GAME_ID, "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "GET",
        &format!("/api/board/game/stream/{GAME_ID}"),
        Reply::lines(&[]).hold_open(),
    );
    let mut c = waiting(&rig);
    until(&mut c, "the game screen", |c| c.state()["screen"] == "game");
    let m = rig.marker().expect("marker");
    assert_eq!(m.phase, Phase::Game);
    assert_eq!(m.game_id.as_deref(), Some(GAME_ID));
    assert_eq!((m.time, m.increment, m.rated), (10, 5, false));
    assert!(m.started_at > 1);
    until(&mut c, "the game stream", |_| {
        !rig.fake
            .requests_for(&format!("/api/board/game/stream/{GAME_ID}"))
            .is_empty()
    });
    assert!(
        rig.fake
            .wait_for_close(SEEK, Duration::from_secs(2))
            .is_some(),
        "the seek connection is closed"
    );
    assert!(!c.engine_running());
    c.shutdown();
}

#[test]
fn a_marker_that_cannot_be_written_keeps_the_seeking_marker_and_is_retried() {
    let rig = Rig::new("marker-retry");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(400)),
            Step::Line(game_start(GAME_ID, "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "GET",
        &format!("/api/board/game/stream/{GAME_ID}"),
        Reply::lines(&[]).hold_open(),
    );
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+5", false);
    until(&mut c, "the seek request", |_| rig.seek_requests() == 1);
    // A directory where the temporary file goes blocks every write, for root as well.
    let block = rig.dir.join(".lichess.json.tmp");
    fs::create_dir(&block).expect("blocker");
    run_for(&mut c, 700);
    assert_eq!(c.state()["screen"], "seek", "the game is not shown yet");
    assert_eq!(rig.marker().expect("old marker").phase, Phase::Seeking);
    fs::remove_dir(&block).expect("unblock");
    let later = Instant::now() + Duration::from_secs(2);
    c.poll_seek(later, now_ms());
    assert_eq!(c.state()["screen"], "game");
    assert_eq!(rig.marker().expect("marker").phase, Phase::Game);
}

#[test]
fn the_seek_expires_when_the_server_closes_it_and_no_game_follows_within_5_seconds() {
    let rig = Rig::new("expires");
    rig.fake.on("GET", EVENTS, Reply::lines(&[]).hold_open());
    rig.fake.on("POST", SEEK, Reply::lines(&[""]));
    let mut c = waiting(&rig);
    run_for(&mut c, 300);
    assert_eq!(phase(&c), "waiting", "within the 5 s the seek is not over");
    assert!(rig.marker().is_some());
    c.poll_seek(Instant::now() + Duration::from_secs(6), now_ms());
    let l = seek_screen(&c);
    assert_eq!(l["phase"], "choose");
    assert_eq!(l["status"], "No opponent was found. Try again.");
    assert!(rig.marker().is_none());
}

#[test]
fn a_game_that_follows_the_closed_seek_within_5_seconds_is_the_match() {
    let rig = Rig::new("closed-then-game");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(500)),
            Step::Line(game_start(GAME_ID, "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]));
    rig.fake.on(
        "GET",
        &format!("/api/board/game/stream/{GAME_ID}"),
        Reply::lines(&[]).hold_open(),
    );
    let mut c = waiting(&rig);
    until(&mut c, "the game screen", |c| c.state()["screen"] == "game");
    assert_eq!(rig.marker().expect("marker").phase, Phase::Game);
}

#[test]
fn nobody_in_20_minutes_closes_the_seek_with_its_own_text() {
    let rig = Rig::new("twenty");
    rig.quiet();
    let mut c = waiting(&rig);
    let t0 = Instant::now();
    c.poll_seek(t0 + Duration::from_secs(19 * 60), now_ms());
    assert_eq!(phase(&c), "waiting");
    c.poll_seek(t0 + Duration::from_secs(20 * 60 + 1), now_ms());
    assert!(rig
        .fake
        .wait_for_close(SEEK, Duration::from_secs(2))
        .is_some());
    let l = seek_screen(&c);
    assert_eq!(l["phase"], "choose");
    assert_eq!(
        l["status"],
        "No opponent was found in 20 minutes. Try again."
    );
    assert!(rig.marker().is_none());
}

#[test]
fn a_lost_event_stream_cancels_the_seek_keeps_the_marker_and_a_started_game_is_found() {
    let rig = Rig::new("drops-game");
    rig.fake.on_seq(
        "GET",
        EVENTS,
        vec![
            Reply::stream(vec![
                Step::Pause(Duration::from_millis(300)),
                Step::DropMidLine("{\"ty".into()),
            ]),
            Reply::stream(vec![
                // Moved, same speed and `rated`, but not a lobby game: never the match.
                Step::Line(game_start_of("friend01", "friend", true, "rapid", false)),
                Step::Line(game_start(GAME_ID, "lobby", true)),
            ])
            .hold_open(),
        ],
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "GET",
        &format!("/api/board/game/stream/{GAME_ID}"),
        Reply::lines(&[]).hold_open(),
    );
    let mut c = waiting(&rig);
    until(&mut c, "the lost seek", |c| {
        c.state()["lichess"]["status"] == "The seek was cancelled." || c.state()["screen"] == "game"
    });
    // The seek connection was closed by the app.
    assert!(rig
        .fake
        .wait_for_close(SEEK, Duration::from_secs(2))
        .is_some());
    // After the stream is back, the game that did start is found.
    until(&mut c, "the game", |c| c.state()["screen"] == "game");
    let m = rig.marker().expect("marker");
    assert_eq!(
        (m.phase, m.game_id.as_deref()),
        (Phase::Game, Some(GAME_ID))
    );
}

#[test]
fn a_lost_event_stream_without_a_game_deletes_the_marker_once_the_stream_is_back() {
    let rig = Rig::new("drops-nogame");
    rig.fake.on_seq(
        "GET",
        EVENTS,
        vec![
            Reply::stream(vec![
                Step::Pause(Duration::from_millis(300)),
                Step::DropMidLine("{\"ty".into()),
            ]),
            Reply::lines(&[]).hold_open(),
        ],
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = waiting(&rig);
    until(&mut c, "the lost seek", |c| {
        c.state()["lichess"]["status"] == "The seek was cancelled."
    });
    assert!(
        rig.marker().is_some(),
        "the marker stays: a match may have happened"
    );
    assert_eq!(phase(&c), "locked");
    // Back is not offered while the marker waits to be resolved.
    assert_eq!(c.state()["back"], "inactive");
    until(&mut c, "the stream to be back", |_| {
        rig.fake.requests_for(EVENTS).len() == 2
    });
    run_for(&mut c, 200);
    assert!(rig.marker().is_some(), "still within the wait for a game");
    c.poll_seek(Instant::now() + Duration::from_secs(6), now_ms());
    assert!(rig.marker().is_none());
    assert_eq!(seek_screen(&c)["status"], "The seek was cancelled.");
    assert_eq!(c.state()["back"], "active");
}

#[test]
fn a_silent_event_stream_is_failed_by_the_idle_watchdog() {
    let mut rig = Rig::new("idle");
    rig.idle = Some(Duration::from_millis(400));
    rig.quiet();
    let mut c = waiting(&rig);
    until(&mut c, "the idle failure", |c| {
        c.state()["lichess"]["status"] == "The seek was cancelled."
    });
    // And it is started again.
    until(&mut c, "the reconnect", |_| {
        rig.fake.requests_for(EVENTS).len() >= 2
    });
}

#[test]
fn a_refused_seek_request_says_so_and_deletes_the_marker() {
    let rig = Rig::new("refused");
    rig.fake.on("GET", EVENTS, Reply::lines(&[]).hold_open());
    rig.fake.on("POST", SEEK, Reply::status(400));
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    until(&mut c, "the refusal", |c| {
        c.state()["lichess"]["status"] == "Lichess refused the seek."
    });
    assert_eq!(phase(&c), "choose");
    assert!(rig.marker().is_none());
    assert_eq!(c.state()["back"], "active");
}

#[test]
fn a_seek_that_cannot_connect_says_so_and_deletes_the_marker() {
    let mut rig = Rig::new("no-connection");
    // Nothing listens on port 1.
    rig.url = Some("http://127.0.0.1:1".to_string());
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    until(&mut c, "the failure", |c| {
        c.state()["lichess"]["status"] == "Could not start the seek. Check the connection."
    });
    assert!(rig.marker().is_none());
    assert_eq!(phase(&c), "choose");
}

/// The 401 screen: no marker, the text, `Sign in again`; and after the sign-in the seek screen.
fn check_bad_token(rig: &Rig, c: &mut Controller) {
    until(c, "the 401", |c| {
        c.state()["lichess"]["status"] == "Your Lichess sign-in is no longer valid."
    });
    assert!(rig.marker().is_none(), "nothing is running: no marker");
    let l = seek_screen(c);
    assert_eq!(
        (l["phase"].as_str(), l["signInAgain"].as_bool()),
        (Some("choose"), Some(true))
    );
    assert!(
        matches!(token::load(&rig.dir), token::Loaded::SignedIn(_)),
        "the token file stays"
    );
    // No stream is left running.
    assert!(c.net().is_none_or(|n| n.active_streams().is_empty()));
    send(c, json!({"cmd":"signIn"}));
    complete_sign_in(rig, c);
    until(c, "signed in again", |c| c.state()["screen"] == "seek");
    let l = seek_screen(c);
    assert_eq!(
        (l["phase"].as_str(), l["signInAgain"].as_bool()),
        (Some("choose"), Some(false))
    );
    assert_eq!(l["status"], "");
}

/// The sign-in screen is open: the phone goes through Lichess and the callback arrives.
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
fn a_401_on_the_seek_request_deletes_the_marker_and_offers_to_sign_in_again() {
    let rig = Rig::new("401-seek");
    rig.fake.on("GET", EVENTS, Reply::lines(&[]).hold_open());
    rig.fake.on("POST", SEEK, Reply::status(401));
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    check_bad_token(&rig, &mut c);
}

#[test]
fn a_401_on_the_event_stream_deletes_the_marker_and_offers_to_sign_in_again() {
    let rig = Rig::new("401-events");
    rig.fake.on("GET", EVENTS, Reply::status(401));
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    check_bad_token(&rig, &mut c);
    assert_eq!(rig.seek_requests(), 0, "the seek was never sent");
}

#[test]
fn a_429_on_the_seek_request_waits_a_minute_and_starts_nothing_by_itself() {
    let rig = Rig::new("429");
    rig.fake.on("GET", EVENTS, Reply::lines(&[]).hold_open());
    rig.fake.on("POST", SEEK, Reply::too_many(0));
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    let wait = "Lichess asked the app to wait. Trying again in about 1 min.";
    until(&mut c, "the wait", |c| {
        c.state()["lichess"]["status"] == wait
    });
    assert_eq!(phase(&c), "choose");
    assert!(rig.marker().is_none());
    run_for(&mut c, 300);
    let seen = rig.fake.requests().len();
    // 59 s of test time later nothing has started by itself, and a tap starts nothing either.
    let later = Instant::now() + Duration::from_secs(59);
    c.poll_seek(later, now_ms());
    start_seek(&mut c, "10+0", false);
    run_for(&mut c, 300);
    assert_eq!(
        rig.fake.requests().len(),
        seen,
        "no request during the wait"
    );
    assert_eq!(c.state()["lichess"]["status"], wait);
    assert!(rig.marker().is_none());
}

#[test]
fn a_tablet_that_slept_during_the_seek_closes_it_and_says_so() {
    let rig = Rig::new("sleep");
    rig.quiet();
    let mut c = waiting(&rig);
    let t = Instant::now();
    let wall = now_ms();
    c.poll_seek(t, wall);
    // Ten minutes of wall time passed, no monotonic time.
    c.poll_seek(t, wall + 10 * 60 * 1000);
    assert!(rig
        .fake
        .wait_for_close(SEEK, Duration::from_secs(2))
        .is_some());
    let l = seek_screen(&c);
    assert_eq!(
        l["status"],
        "The seek ended while the tablet was asleep. Seek again."
    );
    assert_eq!(l["phase"], "locked");
    // The seek may have matched unseen: the marker stays until the stream says otherwise.
    assert!(rig.marker().is_some());
}

#[test]
fn back_works_only_before_the_seek_request_and_only_cancel_after_it() {
    let rig = Rig::new("back");
    rig.quiet();
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+5", false);
    until(&mut c, "the seek request", |_| rig.seek_requests() == 1);
    // After the request: `seekBack` does nothing, the seek stays open.
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "seek");
    assert_eq!(phase(&c), "waiting");
    assert!(rig.marker().is_some());
    assert!(rig
        .fake
        .wait_for_close(SEEK, Duration::from_millis(600))
        .is_none());
    send(&mut c, json!({"cmd":"seekCancel"}));
    assert!(rig.marker().is_none());
    // Before the request (a fresh visit): `seekBack` leaves and `seekCancel` is ignored.
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "setup");
    send(&mut c, json!({"cmd":"play"}));
    assert!(
        rig.marker().is_some(),
        "the placeholder marker locks the engine out"
    );
    send(&mut c, json!({"cmd":"seekCancel"}));
    assert_eq!(c.state()["screen"], "seek");
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert!(rig.marker().is_none());
}

// ---- which game is the seek's ----

fn aborts(rig: &Rig) -> usize {
    rig.fake
        .requests()
        .into_iter()
        .filter(|r| r.path.ends_with("/abort"))
        .count()
}

#[test]
fn a_game_that_does_not_fit_the_pick_is_not_the_match() {
    let rig = Rig::new("elsewhere");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            // The opening batch: all games that are running right now.
            Step::Line(game_start_of(
                "corr0001",
                "lobby",
                true,
                "correspondence",
                false,
            )),
            Step::Line(game_start_of(
                "corr0002",
                "lobby",
                false,
                "correspondence",
                false,
            )),
            Step::Pause(Duration::from_millis(300)),
            Step::Line(game_start_of("friend01", "friend", false, "rapid", false)),
            Step::Line(game_start_of("rated001", "lobby", false, "rapid", true)),
            Step::Line(game_start_of(
                "classic1",
                "lobby",
                false,
                "classical",
                false,
            )),
            Step::Line(game_start_of("moved001", "lobby", true, "rapid", false)),
            // No `rated` at all: not known to be the pick.
            Step::Line(
                json!({"type":"gameStart","game":{"gameId":"norated1","source":"lobby",
                    "hasMoved":false,"speed":"rapid"}})
                .to_string(),
            ),
            // More time than the control gives: a game of another seek.
            Step::Line(
                json!({"type":"gameStart","game":{"gameId":"clock001","source":"lobby",
                    "hasMoved":false,"speed":"rapid","rated":false,"secondsLeft":601}})
                .to_string(),
            ),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = waiting(&rig);
    run_for(&mut c, 600);
    assert_eq!(phase(&c), "waiting");
    assert_eq!(c.state()["screen"], "seek");
    assert_eq!(rig.marker().expect("marker").phase, Phase::Seeking);
    assert!(rig
        .fake
        .requests()
        .iter()
        .all(|r| !r.path.contains("/game/stream/")));
    assert_eq!(aborts(&rig), 0);
}

#[test]
fn games_that_are_not_the_cancelled_seeks_are_not_aborted() {
    let rig = Rig::new("not-aborted");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(500)),
            Step::Line(game_start_of("friend01", "friend", false, "rapid", false)),
            Step::Line(game_start_of(
                "corr0001",
                "lobby",
                false,
                "correspondence",
                false,
            )),
            Step::Line(game_start_of("rated001", "lobby", false, "rapid", true)),
            Step::Line(game_start_of("moved001", "lobby", true, "rapid", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = waiting(&rig);
    send(&mut c, json!({"cmd":"seekCancel"}));
    run_for(&mut c, 900);
    assert_eq!(aborts(&rig), 0);
    assert_eq!(c.state()["screen"], "seek");
}

#[test]
fn a_game_that_starts_long_after_the_cancel_is_not_aborted() {
    let rig = Rig::new("late-30s");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::AfterClose(SEEK.to_string()),
            Step::Line(game_start("late0001", "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "POST",
        "/api/board/game/late0001/abort",
        Reply::json("{\"ok\":true}"),
    );
    let mut c = waiting(&rig);
    send(&mut c, json!({"cmd":"seekCancel"}));
    // 31 s later (the injected clocks): the guard is over.
    c.poll_seek(Instant::now() + Duration::from_secs(31), now_ms() + 31_000);
    run_for(&mut c, 1000);
    assert_eq!(aborts(&rig), 0);
}

// ---- a seek that is lost cannot be replaced ----

#[test]
fn a_seek_in_the_lost_state_is_refused_and_its_marker_stays() {
    let rig = Rig::new("lost-seek");
    rig.fake.on_seq(
        "GET",
        EVENTS,
        vec![
            Reply::stream(vec![
                Step::Pause(Duration::from_millis(300)),
                Step::DropMidLine("{\"ty".into()),
            ]),
            Reply::lines(&[]).hold_open(),
        ],
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = waiting(&rig);
    until(&mut c, "the lost seek", |c| {
        c.state()["lichess"]["status"] == "The seek was cancelled."
    });
    let before = rig.marker().expect("marker");
    assert_eq!(
        phase(&c),
        "locked",
        "no choices while the lost seek is open"
    );
    start_seek(&mut c, "10+0", true);
    run_for(&mut c, 200);
    assert_eq!(rig.seek_requests(), 1, "no second seek");
    let after = rig.marker().expect("the marker of the lost seek stays");
    assert_eq!((after.time, after.increment, after.rated), (10, 5, false));
    assert_eq!(after.phase, before.phase);
    assert_eq!(c.state()["screen"], "seek");
}

// ---- a 401 drops the marker only when nothing can be running ----

#[test]
fn a_401_in_the_lost_state_keeps_the_marker() {
    let rig = Rig::new("401-lost");
    rig.fake.on_seq(
        "GET",
        EVENTS,
        vec![
            Reply::stream(vec![
                Step::Pause(Duration::from_millis(300)),
                Step::DropMidLine("{\"ty".into()),
            ]),
            Reply::status(401),
        ],
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = waiting(&rig);
    until(&mut c, "the sign-in prompt", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    assert_eq!(
        rig.marker().expect("the marker stays").phase,
        Phase::Seeking
    );
    // `Back` would delete it: it is not offered.
    assert_eq!(c.state()["back"], "inactive");
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "seek");
    assert!(rig.marker().is_some());
}

/// The event stream drops, the next connection is refused with `401`, and the user signs in again
/// from the seek screen. `after` is what the stream does after the sign-in.
fn lost_then_401_then_signed_in(rig: &Rig, after: Reply) -> Controller {
    rig.fake.on_seq(
        "GET",
        EVENTS,
        vec![
            Reply::stream(vec![
                Step::Pause(Duration::from_millis(300)),
                Step::DropMidLine("{\"ty".into()),
            ]),
            Reply::status(401),
            after,
        ],
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "GET",
        &format!("/api/board/game/stream/{GAME_ID}"),
        Reply::lines(&[]).hold_open(),
    );
    let mut c = waiting(rig);
    until(&mut c, "the sign-in prompt", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    send(&mut c, json!({"cmd":"signIn"}));
    complete_sign_in(rig, &mut c);
    until(&mut c, "the seek screen", |c| c.state()["screen"] == "seek");
    c
}

#[test]
fn after_a_401_in_the_lost_state_and_a_new_sign_in_the_seek_stays_unresolved_until_a_game_is_found()
{
    let rig = Rig::new("401-lost-signin");
    let mut c = lost_then_401_then_signed_in(
        &rig,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(300)),
            Step::Line(game_start(GAME_ID, "lobby", true)),
        ])
        .hold_open(),
    );
    // Unresolved: no way back, no new seek, the marker of the old seek stays.
    assert_eq!(c.state()["back"], "inactive");
    send(&mut c, json!({"cmd": "back"}));
    start_seek(&mut c, "10+0", true);
    assert_eq!(c.state()["screen"], "seek");
    let m = rig.marker().expect("the marker stays");
    assert_eq!(
        (m.phase, m.time, m.increment, m.rated),
        (Phase::Seeking, 10, 5, false)
    );
    assert_eq!(rig.seek_requests(), 1, "no second seek");
    // The event stream was opened again to look for the game.
    until(&mut c, "the event stream again", |_| {
        rig.fake.requests_for(EVENTS).len() == 3
    });
    until(&mut c, "the game", |c| c.state()["screen"] == "game");
    let m = rig.marker().expect("marker");
    assert_eq!(
        (m.phase, m.game_id.as_deref()),
        (Phase::Game, Some(GAME_ID))
    );
}

#[test]
fn after_a_401_in_the_lost_state_and_a_new_sign_in_the_marker_goes_when_no_game_came() {
    let rig = Rig::new("401-lost-nogame");
    let mut c = lost_then_401_then_signed_in(&rig, Reply::lines(&[]).hold_open());
    assert_eq!(c.state()["back"], "inactive");
    until(&mut c, "the event stream again", |_| {
        rig.fake.requests_for(EVENTS).len() == 3
    });
    run_for(&mut c, 200);
    assert!(rig.marker().is_some(), "still within the wait for a game");
    send(&mut c, json!({"cmd": "back"}));
    assert!(rig.marker().is_some(), "Back is refused");
    c.poll_seek(Instant::now() + Duration::from_secs(6), now_ms());
    assert!(rig.marker().is_none());
    assert_eq!(c.state()["back"], "active");
    assert_eq!(phase(&c), "choose");
}

#[test]
fn a_late_401_on_an_abort_keeps_the_marker_of_the_game_that_started_since() {
    let rig = Rig::new("401-abort");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::AfterClose(SEEK.to_string()),
            Step::Line(game_start("late0001", "lobby", false)),
            Step::Pause(Duration::from_millis(1200)),
            Step::Line(game_start(GAME_ID, "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "POST",
        "/api/board/game/late0001/abort",
        Reply::status(401).delay_head(Duration::from_millis(2000)),
    );
    rig.fake.on(
        "GET",
        &format!("/api/board/game/stream/{GAME_ID}"),
        Reply::lines(&[]).hold_open(),
    );
    let mut c = waiting(&rig);
    send(&mut c, json!({"cmd":"seekCancel"}));
    until(&mut c, "the abort", |_| aborts(&rig) == 1);
    // A new seek, and its match, while the abort has not answered.
    start_seek(&mut c, "10+5", false);
    until(&mut c, "the game", |c| c.state()["screen"] == "game");
    run_for(&mut c, 2500);
    let m = rig.marker().expect("the game marker stays");
    assert_eq!(
        (m.phase, m.game_id.as_deref()),
        (Phase::Game, Some(GAME_ID))
    );
}

#[test]
fn a_401_from_the_account_while_the_seek_opens_shows_the_sign_in_again_state() {
    let rig = Rig::new("401-account");
    rig.fake.on(
        "GET",
        "/api/account",
        Reply::status(401).delay_head(Duration::from_millis(300)),
    );
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::lines(&[])
            .hold_open()
            .delay_head(Duration::from_secs(5)),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    until(&mut c, "the sign-in prompt", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    assert_eq!(phase(&c), "choose");
    assert!(rig.marker().is_none(), "nothing was sent: no marker");
    assert!(c.net().is_none_or(|n| n.active_streams().is_empty()));
}

// ---- the sign-in round trip from the seek screen ----

/// A 401 on the event stream, then `Sign in again`, then a move by touch on the sign-in screen
/// (offline mode: the engine starts).
fn sign_in_with_the_engine_running(rig: &Rig) -> Controller {
    rig.fake.on("GET", EVENTS, Reply::status(401));
    let mut c = rig.start();
    // A game is in progress when the seek screen is opened (the engine is off, nothing is asked).
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(
        &mut c,
        json!({"cmd":"newGame","colour":"white","strength":1800}),
    );
    send(&mut c, json!({"cmd": "back"}));
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    until(&mut c, "the 401", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    send(&mut c, json!({"cmd":"signIn"}));
    assert_eq!(c.state()["screen"], "signIn");
    run_for(&mut c, 100);
    c
}

#[test]
fn cancelling_the_sign_in_from_the_seek_screen_stops_the_engine_and_locks() {
    let mut rig = Rig::new("signin-cancel");
    rig.engine = true;
    let mut c = sign_in_with_the_engine_running(&rig);
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "seek");
    assert_eq!(c.state()["back"], "active");
    assert!(!c.engine_running());
    assert!(c.lichess_mode());
    assert_eq!(
        rig.marker().expect("placeholder marker").phase,
        Phase::Seeking
    );
    c.shutdown();
}

#[test]
fn cancelling_a_sign_in_after_a_401_that_dropped_the_marker_leaves_back_and_no_marker() {
    let rig = Rig::new("401-cancel-nomarker");
    rig.fake.on("GET", EVENTS, Reply::status(401));
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    until(&mut c, "the sign-in prompt", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    assert!(rig.marker().is_none(), "nothing was sent: no marker");
    send(&mut c, json!({"cmd":"signIn"}));
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "seek");
    assert_eq!(c.state()["back"], "active");
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert!(rig.marker().is_none());
    assert!(!c.lichess_mode());
}

#[test]
fn signing_in_again_from_the_seek_screen_stops_the_engine_and_locks() {
    let mut rig = Rig::new("signin-done");
    rig.engine = true;
    let mut c = sign_in_with_the_engine_running(&rig);
    complete_sign_in(&rig, &mut c);
    until(&mut c, "the seek screen", |c| c.state()["screen"] == "seek");
    assert!(!c.engine_running());
    assert!(c.lichess_mode());
    assert_eq!(
        rig.marker().expect("placeholder marker").phase,
        Phase::Seeking
    );
    c.shutdown();
}

// ---- the rate gate, the aborts and the 20 minutes ----

#[test]
fn a_seek_is_not_sent_when_lichess_asked_the_app_to_wait_meanwhile() {
    let rig = Rig::new("gate");
    rig.fake.on(
        "GET",
        "/api/account",
        Reply::too_many(60).delay_head(Duration::from_millis(100)),
    );
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::lines(&[])
            .hold_open()
            .delay_head(Duration::from_millis(1500)),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = rig.start();
    open_seek(&mut c);
    start_seek(&mut c, "10+0", false);
    until(&mut c, "the end of the seek", |c| phase(c) == "choose");
    run_for(&mut c, 200);
    assert_eq!(rig.seek_requests(), 0);
    assert!(rig.marker().is_none());
    assert!(seek_screen(&c)["status"]
        .as_str()
        .is_some_and(|s| s.starts_with("Lichess asked the app to wait")));
}

#[test]
fn a_failed_abort_is_sent_once_more_and_the_handle_waits_for_it() {
    let rig = Rig::new("abort-retry");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::AfterClose(SEEK.to_string()),
            Step::Line(game_start("late0001", "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on_seq(
        "POST",
        "/api/board/game/late0001/abort",
        vec![
            Reply::status(503),
            Reply::json("{\"ok\":true}").delay_head(Duration::from_millis(1500)),
        ],
    );
    let mut c = waiting(&rig);
    send(&mut c, json!({"cmd":"seekCancel"}));
    until(&mut c, "the retry", |_| {
        rig.fake
            .requests_for("/api/board/game/late0001/abort")
            .len()
            == 2
    });
    run_for(&mut c, 300);
    assert_eq!(
        rig.fake
            .requests_for("/api/board/game/late0001/abort")
            .len(),
        2,
        "once more, not again and again"
    );
    // The late-match guard has run out; the retry has not answered yet: the handle stays.
    c.poll_seek(Instant::now() + Duration::from_secs(31), now_ms() + 31_000);
    drop(c.poll_net());
    assert!(c.net().is_some(), "the handle waits for the open abort");
}

#[test]
fn the_20_minute_limit_aborts_a_match_whose_marker_could_not_be_written() {
    let rig = Rig::new("limit-pending");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(300)),
            Step::Line(game_start(GAME_ID, "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "POST",
        &format!("/api/board/game/{GAME_ID}/abort"),
        Reply::json("{\"ok\":true}"),
    );
    let mut c = waiting(&rig);
    // The marker cannot be written: a directory sits where the temp file goes.
    fs::create_dir_all(rig.dir.join(".lichess.json.tmp")).expect("blocker");
    run_for(&mut c, 600);
    assert_eq!(c.state()["screen"], "seek", "the match is not stored");
    c.poll_seek(
        Instant::now() + Duration::from_secs(21 * 60),
        now_ms() + 21 * 60_000,
    );
    until(&mut c, "the abort", |_| aborts(&rig) == 1);
    assert_eq!(phase(&c), "choose");
}

/// A late `401` on the abort of an earlier game arrives while a second seek is in `step` (its
/// request stream open, or closed and in its grace time). The user signs in again.
fn late_401_in_a_second_seek(rig: &Rig, second: Reply) -> Controller {
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::AfterClose(SEEK.to_string()),
            Step::Line(game_start("late0001", "lobby", false)),
        ])
        .hold_open(),
    );
    rig.fake
        .on_seq("POST", SEEK, vec![Reply::lines(&[""]).hold_open(), second]);
    rig.fake.on(
        "POST",
        "/api/board/game/late0001/abort",
        Reply::status(401).delay_head(Duration::from_millis(1500)),
    );
    let mut c = waiting(rig);
    send(&mut c, json!({"cmd":"seekCancel"}));
    until(&mut c, "the abort", |_| aborts(rig) == 1);
    start_seek(&mut c, "10+5", false);
    until(&mut c, "the second seek request", |_| {
        rig.seek_requests() == 2
    });
    until(&mut c, "the sign-in prompt", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    assert!(rig.marker().is_some(), "a game may exist: the marker stays");
    send(&mut c, json!({"cmd":"signIn"}));
    complete_sign_in(rig, &mut c);
    until(&mut c, "the seek screen", |c| c.state()["screen"] == "seek");
    c
}

fn assert_unresolved_and_events_reopened(rig: &Rig, c: &mut Controller) {
    assert_eq!(seek_screen(c)["back"], false);
    send(c, json!({"cmd": "back"}));
    start_seek(c, "10+0", false);
    assert_eq!(c.state()["screen"], "seek");
    assert_eq!(rig.seek_requests(), 2, "no third seek");
    assert!(rig.marker().is_some(), "Back is refused");
    until(c, "the event stream again", |_| {
        rig.fake.requests_for(EVENTS).len() == 2
    });
}

#[test]
fn a_401_while_waiting_with_the_seek_open_keeps_the_seek_unresolved_after_signing_in_again() {
    let rig = Rig::new("401-waiting-opened");
    let mut c = late_401_in_a_second_seek(&rig, Reply::lines(&[""]).hold_open());
    assert_unresolved_and_events_reopened(&rig, &mut c);
}

#[test]
fn a_401_while_the_seek_is_closing_keeps_the_seek_unresolved_after_signing_in_again() {
    let rig = Rig::new("401-closing");
    let mut c = late_401_in_a_second_seek(&rig, Reply::lines(&[""]));
    assert_unresolved_and_events_reopened(&rig, &mut c);
}

/// A lock that ends within the 30 s guard after a cancel (a wall-clock jump can do it) keeps the
/// event stream: a match that is still to come must be found and aborted.
#[test]
fn a_lock_released_within_the_late_match_guard_keeps_the_event_stream() {
    use paperchess::lichess::net::StreamKind;
    let rig = Rig::new("lock-in-guard");
    rig.quiet();
    rig.fake.on(
        "GET",
        "/api/account/playing",
        Reply::json(r#"{"nowPlaying":[]}"#),
    );
    let mut c = waiting(&rig);
    until(&mut c, "the event stream", |c| {
        c.net()
            .is_some_and(|n| n.active_streams().contains(&StreamKind::Events))
    });
    send(&mut c, json!({"cmd":"seekCancel"}));
    // a new seek inside the guard of the cancelled one: its lock is the one that ends
    start_seek(&mut c, "10+0", false);
    until(&mut c, "the second seek request", |_| {
        rig.seek_requests() == 2
    });
    // The tablet sleeps for an hour; the seek is lost, and past the grace its lock ends.
    let mono = Instant::now() + Duration::from_secs(1);
    let wall = now_ms() + 3600 * 1000;
    c.poll_seek(Instant::now(), now_ms());
    c.poll_seek(mono, wall);
    c.poll_lock(mono + Duration::from_secs(1), wall + 1000);
    until(&mut c, "the check", |_| {
        rig.fake.requests_for("/api/account/playing").len() == 1
    });
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    let streams = c.net().expect("net").active_streams();
    assert!(streams.contains(&StreamKind::Events), "{streams:?}");
    assert!(!streams.contains(&StreamKind::Seek), "{streams:?}");
}

/// The lock ends while the sign-in screen is open (a seek left unresolved by a `401`, the limit
/// passes): finishing the sign-in goes to the Lichess menu, not back to an offline game's seek
/// screen, and the engine is not touched.
#[test]
fn a_sign_in_that_finishes_after_the_lock_ended_goes_to_the_lichess_menu() {
    let mut rig = Rig::new("lock-ends-in-signin");
    rig.engine = true;
    rig.fake.on_seq(
        "GET",
        EVENTS,
        vec![
            Reply::stream(vec![
                Step::Pause(Duration::from_millis(300)),
                Step::DropMidLine("{\"ty".into()),
            ]),
            Reply::status(401),
        ],
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = waiting(&rig);
    until(&mut c, "the sign-in prompt", |c| {
        c.state()["lichess"]["signInAgain"] == true
    });
    assert!(rig.marker().is_some(), "the seek is unresolved");
    send(&mut c, json!({"cmd":"signIn"}));
    assert_eq!(c.state()["screen"], "signIn");
    // the limit passes while the sign-in screen is open: without a token the lock just ends
    c.poll_lock(
        Instant::now() + Duration::from_secs(26 * 60),
        now_ms() + 26 * 60 * 1000,
    );
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    assert!(rig.marker().is_none());
    assert_eq!(c.state()["screen"], "signIn", "the sign-in goes on");
    let engine_after_lock = c.engine_running();
    assert!(engine_after_lock, "offline play is back");
    complete_sign_in(&rig, &mut c);
    until(&mut c, "the end of the sign-in", |c| {
        c.state()["screen"] != "signIn"
    });
    assert_eq!(c.state()["screen"], "setup");
    assert!(!c.lichess_mode());
    assert_eq!(
        c.engine_running(),
        engine_after_lock,
        "the engine is not touched"
    );
}

#[test]
fn a_sleep_longer_than_the_seeking_lock_limit_does_not_release_the_lock_before_the_match() {
    use paperchess::lichess::marker::Phase;
    let rig = Rig::new("sleep-past-limit");
    // The first event stream is silent; the one opened after the sleep reports the match.
    rig.fake.on_seq(
        "GET",
        EVENTS,
        vec![
            Reply::lines(&[]).hold_open(),
            Reply::stream(vec![Step::Line(game_start("late0001", "lobby", false))]).hold_open(),
        ],
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    rig.fake.on(
        "GET",
        "/api/account/playing",
        Reply::json(r#"{"nowPlaying":[]}"#),
    );
    let mut c = waiting(&rig);
    c.poll_seek(Instant::now(), now_ms());
    // The tablet sleeps for an hour: more than the 25 minutes of the lock. The loop looks at the
    // lock first, then at the seek.
    let mono = Instant::now() + Duration::from_secs(1);
    let wall = now_ms() + 3600 * 1000;
    c.poll_lock(mono, wall);
    c.poll_seek(mono, wall);
    assert!(c.lichess_mode(), "the lock is not released by the sleep");
    assert!(rig.marker().is_some());
    // The event stream reports the match.
    until(&mut c, "the match", |c| c.state()["screen"] == "game");
    let m = rig.marker().expect("the game marker");
    assert_eq!(m.phase, Phase::Game);
    assert_eq!(m.game_id.as_deref(), Some("late0001"));
    assert_eq!(
        rig.fake.requests_for("/api/account/playing").len(),
        0,
        "no deadline check ran"
    );
}
