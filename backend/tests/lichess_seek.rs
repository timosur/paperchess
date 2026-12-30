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
    json!({"type":"gameStart","game":{"gameId":id,"id":id,"source":source,"hasMoved":has_moved,
        "rated":false,"status":{"id":20,"name":"started"},"variant":{"key":"standard"}}})
    .to_string()
}

struct Rig {
    dir: PathBuf,
    fake: FakeLichess,
    url: Option<String>,
    idle: Option<Duration>,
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
        s.engine_path = PathBuf::from("/nonexistent/engine");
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
    send(c, json!({"cmd":"lichess"}));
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
    assert_eq!(l["back"], true);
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
    assert_eq!(rig.marker().expect("marker").rated, true);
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
    send(&mut c, json!({"cmd":"seekBack"}));
    assert_eq!(c.state()["screen"], "lichessMenu");
    send(&mut c, json!({"cmd":"play"}));
    // The command without `rated` is what the screen sends when nothing was touched.
    send(&mut c, json!({"cmd":"seek","control":"10+0"}));
    until(&mut c, "the second seek", |_| rig.seek_requests() == 2);
    assert_eq!(
        rig.fake.requests_for(SEEK)[1].param("rated").as_deref(),
        Some("false")
    );
    assert_eq!(rig.marker().expect("marker").rated, false);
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
            Step::Pause(Duration::from_millis(500)),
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
fn a_game_started_elsewhere_is_left_alone() {
    let rig = Rig::new("elsewhere");
    rig.fake.on(
        "GET",
        EVENTS,
        Reply::stream(vec![
            Step::Pause(Duration::from_millis(300)),
            Step::Line(game_start("friend001", "friend", false)),
            Step::Pause(Duration::from_millis(300)),
            Step::Line(game_start("moved002", "lobby", true)),
        ])
        .hold_open(),
    );
    rig.fake.on("POST", SEEK, Reply::lines(&[""]).hold_open());
    let mut c = waiting(&rig);
    // During the seek a friend's game is not the seek's.
    run_for(&mut c, 450);
    assert_eq!(phase(&c), "waiting");
    assert_eq!(rig.marker().expect("marker").phase, Phase::Seeking);
    // After a cancel neither a friend's game nor a lobby game that has moves is aborted.
    send(&mut c, json!({"cmd":"seekCancel"}));
    run_for(&mut c, 600);
    let aborts = rig
        .fake
        .requests()
        .into_iter()
        .filter(|r| r.path.ends_with("/abort"))
        .count();
    assert_eq!(aborts, 0);
    assert_eq!(c.state()["screen"], "seek");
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
            Reply::stream(vec![Step::Line(game_start(GAME_ID, "lobby", true))]).hold_open(),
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
    assert_eq!(phase(&c), "choose");
    // Back is not offered while the marker waits to be resolved.
    assert_eq!(seek_screen(&c)["back"], false);
    until(&mut c, "the stream to be back", |_| {
        rig.fake.requests_for(EVENTS).len() == 2
    });
    run_for(&mut c, 200);
    assert!(rig.marker().is_some(), "still within the wait for a game");
    c.poll_seek(Instant::now() + Duration::from_secs(6), now_ms());
    assert!(rig.marker().is_none());
    assert_eq!(seek_screen(&c)["status"], "The seek was cancelled.");
    assert_eq!(seek_screen(&c)["back"], true);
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
    assert_eq!(seek_screen(&c)["back"], true);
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
    until(c, "signed in again", |c| c.state()["screen"] == "seek");
    let l = seek_screen(c);
    assert_eq!(
        (l["phase"].as_str(), l["signInAgain"].as_bool()),
        (Some("choose"), Some(false))
    );
    assert_eq!(l["status"], "");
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
    assert_eq!(l["phase"], "choose");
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
    send(&mut c, json!({"cmd":"seekBack"}));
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
    send(&mut c, json!({"cmd":"seekBack"}));
    assert_eq!(c.state()["screen"], "lichessMenu");
    send(&mut c, json!({"cmd":"play"}));
    assert!(
        rig.marker().is_some(),
        "the placeholder marker locks the engine out"
    );
    send(&mut c, json!({"cmd":"seekCancel"}));
    assert_eq!(c.state()["screen"], "seek");
    send(&mut c, json!({"cmd":"seekBack"}));
    assert_eq!(c.state()["screen"], "lichessMenu");
    assert!(rig.marker().is_none());
}
