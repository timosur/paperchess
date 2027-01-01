//! The marker `lichess.json`, the lock clock at start, the deadline check and the engine rule
//! (tasks 4.1 and 4.2 of `lichess-play`), through the controller against the fake Lichess and the
//! fake engine (`tests/fake_engine.sh`, which logs every `go` and keeps a pid file).

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use fake_lichess::{FakeLichess, Reply};
use paperchess::controller::{Controller, Settings};
use paperchess::engine::{available_engine, DEFAULT_ENGINE_PATH};
use paperchess::lichess::client::Token;
use paperchess::lichess::flow::SignInSettings;
use paperchess::lichess::marker::{self, Marker};
use paperchess::lichess::token;
use paperchess::texts;
use serde_json::{json, Value};

const GAME: &str = "abcd1234";
const LISTED: &str = r#"{"nowPlaying":[{"gameId":"abcd1234"}]}"#;
const EMPTY: &str = r#"{"nowPlaying":[]}"#;

struct Rig {
    dir: PathBuf,
    fake: FakeLichess,
    /// The fake engine's delay before it answers `go`, seconds ("" = at once).
    delay: &'static str,
    check_timeout: Duration,
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_millis() as u64
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .expect("time")
        .as_secs()
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("pc-lock-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        // The role file is there, as on the tablet; a crash left `host` in it.
        fs::write(dir.join("role"), "host").expect("role");
        Rig {
            dir,
            fake: FakeLichess::start(),
            delay: "",
            check_timeout: Duration::from_secs(5),
        }
    }

    fn log(&self) -> PathBuf {
        self.dir.join("engine.log")
    }

    fn pidfile(&self) -> PathBuf {
        self.dir.join("engine.pid")
    }

    fn settings(&self) -> Settings {
        let mut s = Settings::from_env();
        s.data_dir = self.dir.clone();
        s.engine_path = PathBuf::from("/bin/bash");
        s.engine_args = vec![
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("tests/fake_engine.sh")
                .into_os_string(),
            self.log().into_os_string(),
            self.pidfile().into_os_string(),
            self.delay.into(),
        ];
        s.movetime_ms = Some(100);
        s.role_path = self.dir.join("role");
        s.role_available = true;
        s.lichess_url = self.fake.url();
        s.lichess.check_timeout = self.check_timeout;
        s.sign_in = SignInSettings {
            bind: "127.0.0.1:0".into(),
            lan_ip: Some(std::net::IpAddr::V4(std::net::Ipv4Addr::LOCALHOST)),
        };
        s
    }

    fn start(&self) -> Controller {
        Controller::new(self.settings())
    }

    fn sign_in(&self) {
        token::save(
            &self.dir,
            &Token::new("lip_abcdefghijklmnop").expect("token"),
            now() + 1_000_000,
        )
        .expect("token file");
        self.fake.on(
            "GET",
            "/api/account",
            Reply::json(r#"{"username":"tester"}"#),
        );
        // The game of the marker, when a restart finds it: open and silent.
        self.fake.on(
            "GET",
            &format!("/api/board/game/stream/{GAME}"),
            Reply::lines(&[]).hold_open(),
        );
    }

    fn marker(&self, m: &Marker) {
        marker::save(&self.dir, m).expect("marker");
    }

    /// A 10+0 game marker whose lock time is `locked_for` seconds, last written just now.
    fn game_marker(&self, locked_for: u64) {
        let mut m = Marker::game(GAME, 10, 0, false, now());
        m.locked_for = locked_for;
        self.rig_marker(m);
    }

    fn rig_marker(&self, m: Marker) {
        self.marker(&m);
    }

    fn file(&self, name: &str) -> PathBuf {
        self.dir.join(name)
    }

    fn gos(&self) -> usize {
        fs::read_to_string(self.log())
            .unwrap_or_default()
            .lines()
            .filter(|l| l.starts_with("go"))
            .count()
    }

    /// An offline game with the user's move made and the engine's reply pending (the fake engine
    /// is slow), saved; the controller is shut down.
    fn pending_game(&mut self) {
        self.delay = "30";
        let mut c = self.start();
        send(&mut c, json!({"cmd":"openPlay"}));
        send(&mut c, json!({"cmd":"setup"}));
        send(
            &mut c,
            json!({"cmd":"newGame","colour":"white","strength":1800}),
        );
        send(&mut c, json!({"cmd":"move","from":"e2","to":"e4"}));
        self.wait_gos(&mut c, 1);
        c.shutdown();
        assert!(self.file("save").exists(), "the offline game is saved");
        self.delay = "";
        let _ = fs::remove_file(self.log());
        let _ = fs::remove_file(self.pidfile());
    }

    /// Run the loop until the engine has been asked `n` times (it answers `uci` and `isready`
    /// only when the controller looks at it).
    fn wait_gos(&self, c: &mut Controller, n: usize) {
        until(c, "the engine to be asked", |_| self.gos() >= n);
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

/// Run the loop's lock and network steps until `done` holds.
fn until(c: &mut Controller, what: &str, done: impl Fn(&Controller) -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    loop {
        c.poll_engine();
        drop(c.poll_net());
        c.poll_lock(Instant::now(), now_ms());
        if done(c) {
            return;
        }
        assert!(
            Instant::now() < end,
            "timed out waiting for {what}: {}",
            c.state()
        );
        std::thread::sleep(Duration::from_millis(10));
    }
}

/// Sign in is on disk: open the Lichess menu.
fn lichess_menu(c: &mut Controller) {
    open_new_game(c);
    assert_eq!(c.state()["screen"], "setup");
}

/// Home → Play → New game with Lichess chosen.
fn open_new_game(c: &mut Controller) {
    send(c, json!({"cmd": "openPlay"}));
    send(c, json!({"cmd": "setup"}));
    send(c, json!({"cmd": "lichess"}));
}

fn engine_pid(rig: &Rig) -> Option<i32> {
    fs::read_to_string(rig.pidfile())
        .ok()
        .and_then(|t| t.trim().parse().ok())
}

fn alive(pid: i32) -> bool {
    Path::new(&format!("/proc/{pid}")).exists()
}

fn playing_requests(rig: &Rig) -> usize {
    rig.fake.requests_for("/api/account/playing").len()
}

fn menu_with(c: &Controller, notice: &str) {
    let s = c.state();
    assert_eq!(s["screen"], "menu", "{s}");
    assert_eq!(s["notice"], notice, "{s}");
}

// ---- saved-game ----

/// saved-game: A damaged marker
#[test]
fn a_damaged_marker() {
    let long = "x".repeat(10 * 1024);
    let bad: Vec<(&str, String)> = vec![
        ("truncated", r#"{"version":1,"phase":"ga"#.into()),
        ("not json", "hello".into()),
        ("10 KiB", long),
        (
            "path id",
            r#"{"version":1,"phase":"game","gameId":"../../x","time":10,"increment":0,"rated":false,"startedAt":5,"lockedFor":0,"seenAt":5}"#.into(),
        ),
    ];
    for (name, text) in bad {
        let rig = Rig::new("damaged");
        fs::write(rig.file(marker::FILE), text).expect("write");
        let mut c = rig.start();
        let s = c.state();
        assert_eq!(s["screen"], "menu", "{name}");
        assert!(!c.lichess_mode(), "{name}");
        assert!(!rig.file(marker::FILE).exists(), "{name}: deleted");
        // the offline game is playable
        send(&mut c, json!({"cmd":"openPlay"}));
        send(&mut c, json!({"cmd":"setup"}));
        send(
            &mut c,
            json!({"cmd":"newGame","colour":"white","strength":1800}),
        );
        assert_eq!(c.state()["screen"], "offline", "{name}");
        c.shutdown();
    }
}

/// saved-game: The marker follows the game (the seeking phase; the game phase is in the module
/// tests, the seek itself comes with 4.3)
#[test]
fn the_marker_follows_the_game() {
    let rig = Rig::new("follows");
    rig.sign_in();
    let mut c = rig.start();
    lichess_menu(&mut c);
    send(&mut c, json!({"cmd":"play"}));
    assert_eq!(c.state()["screen"], "seek");
    let Ok(marker::Loaded::Marker(m)) = Ok::<_, ()>(marker::load(&rig.dir)) else {
        panic!("no marker after the seek started");
    };
    assert_eq!(m.phase, marker::Phase::Seeking);
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "setup");
    assert!(
        !rig.file(marker::FILE).exists(),
        "gone when the seek is left"
    );
    c.shutdown();
}

/// saved-game: A lock that has ended
#[test]
fn a_lock_that_has_ended() {
    let rig = Rig::new("ended");
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::json(EMPTY));
    rig.game_marker(1800);
    let mut c = rig.start();
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    assert!(!rig.file(marker::FILE).exists());
    menu_with(&c, texts::GAME_MUST_HAVE_ENDED);
    assert_eq!(playing_requests(&rig), 1);
    c.shutdown();
}

/// saved-game: A move in a Lichess game saves nothing offline
#[test]
fn a_move_in_a_lichess_game_saves_nothing_offline() {
    let mut rig = Rig::new("nosave");
    rig.pending_game();
    rig.sign_in();
    let before = (
        fs::read(rig.file("save")).expect("save"),
        mtime(&rig.file("save")),
    );
    let prev = rig
        .file("save.prev")
        .exists()
        .then(|| fs::read(rig.file("save.prev")).expect("prev"));
    rig.game_marker(0);
    let mut c = rig.start();
    send(&mut c, json!({"cmd":"move","from":"g1","to":"f3"}));
    send(&mut c, json!({"cmd":"takeBack"}));
    send(&mut c, json!({"cmd":"resign"}));
    c.shutdown();
    assert_eq!(fs::read(rig.file("save")).expect("save"), before.0);
    assert_eq!(mtime(&rig.file("save")), before.1);
    assert_eq!(
        rig.file("save.prev")
            .exists()
            .then(|| fs::read(rig.file("save.prev")).expect("prev")),
        prev
    );
}

fn mtime(p: &Path) -> SystemTime {
    fs::metadata(p).expect("meta").modified().expect("mtime")
}

/// saved-game: Closing the app during a Lichess game (the controller's exit path; the socket
/// close and the signal reach it through `serve`, tested with the binary in `controller_flow`)
#[test]
fn closing_the_app_during_a_lichess_game() {
    let mut rig = Rig::new("closing");
    rig.pending_game();
    let save = fs::read(rig.file("save")).expect("save");
    let when = mtime(&rig.file("save"));
    rig.game_marker(0);
    let mut c = rig.start();
    // the start put the port to gadget; the crash left host again
    fs::write(rig.file("role"), "host").expect("role");
    c.shutdown();
    assert_eq!(
        fs::read_to_string(rig.file("role")).expect("role").trim(),
        "gadget"
    );
    assert_eq!(fs::read(rig.file("save")).expect("save"), save);
    assert_eq!(mtime(&rig.file("save")), when);
    assert!(rig.file(marker::FILE).exists(), "the marker stays");
    let Ok(marker::Loaded::Marker(_)) = Ok::<_, ()>(marker::load(&rig.dir)) else {
        panic!("the marker is not valid after shutdown");
    };
    c.shutdown();
}

// ---- lichess-game ----

/// lichess-game: An old seeking marker at start
#[test]
fn an_old_seeking_marker_at_start() {
    let rig = Rig::new("oldseek");
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::status(503));
    let mut m = Marker::seeking(10, 0, false, now());
    m.locked_for = 26 * 60;
    rig.marker(&m);
    let mut c = rig.start();
    until(&mut c, "the marker to go", |c| !c.lichess_mode());
    assert!(!rig.file(marker::FILE).exists());
    menu_with(&c, texts::SEEK_ENDED);
    assert_eq!(playing_requests(&rig), 1);
    c.shutdown();
}

/// lichess-game: An expired game marker at start, no network
#[test]
fn an_expired_game_marker_at_start_no_network() {
    let mut rig = Rig::new("nonet");
    rig.pending_game();
    rig.sign_in();
    // nothing listens there
    let dead = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = dead.local_addr().expect("addr").port();
    drop(dead);
    rig.game_marker(1800);
    let mut s = rig.settings();
    s.lichess_url = format!("http://127.0.0.1:{port}");
    let mut c = Controller::new(s);
    assert!(c.lichess_mode(), "the lock holds until the check fails");
    assert!(!c.engine_running());
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    assert!(!rig.file(marker::FILE).exists());
    menu_with(&c, texts::GAME_MUST_HAVE_ENDED);
    // the pending reply is asked for now
    rig.wait_gos(&mut c, 1);
    c.shutdown();
}

/// lichess-game: The first state does not wait for the check
#[test]
fn the_first_state_does_not_wait_for_the_check() {
    let mut rig = Rig::new("first");
    rig.check_timeout = Duration::from_secs(10);
    rig.sign_in();
    rig.fake.on(
        "GET",
        "/api/account/playing",
        Reply::json(LISTED).delay_head(Duration::from_secs(5)),
    );
    rig.game_marker(1800);
    let t = Instant::now();
    let mut c = rig.start();
    let s = c.state();
    assert!(
        t.elapsed() < Duration::from_millis(2000),
        "{:?}",
        t.elapsed()
    );
    assert_eq!(s["screen"], "game");
    assert_eq!(s["status"], texts::RESUMING);
    // the answer follows: still listed, so the lock stays and the engine stays off
    until(&mut c, "the answer", |_| {
        playing_requests(&rig) == 1 && t.elapsed() > Duration::from_secs(5)
    });
    std::thread::sleep(Duration::from_millis(300));
    c.poll_net().clear();
    assert!(c.lichess_mode());
    assert!(!c.engine_running());
    assert!(rig.file(marker::FILE).exists());
    c.shutdown();
}

/// lichess-game: The clock is behind and there is no network
#[test]
fn the_clock_is_behind_and_there_is_no_network() {
    let rig = Rig::new("behind");
    rig.sign_in();
    // written "in the future": the wall clock is behind the marker, nothing counts
    let mut m = Marker::game(GAME, 10, 0, false, now() + 3 * 3600);
    m.locked_for = 100;
    rig.marker(&m);
    let mut c = rig.start();
    std::thread::sleep(Duration::from_millis(200));
    c.poll_lock(Instant::now(), now_ms());
    assert!(c.lichess_mode());
    assert!(
        playing_requests(&rig) <= 1,
        "no deadline check before the limit: only the restart asks"
    );
    let s = c.state();
    assert_eq!(s["screen"], "game");
    assert!(s["notice"]
        .as_str()
        .expect("notice")
        .starts_with("Offline play will be available again in about"));
    c.shutdown();
}

/// start-menu: A running Lichess game opens before the menu
#[test]
fn a_running_lichess_game_opens_before_the_menu() {
    let mut rig = Rig::new("opens");
    rig.pending_game();
    rig.sign_in();
    rig.game_marker(0);
    let mut c = rig.start();
    let s = c.state();
    assert_eq!(s["screen"], "game");
    assert_eq!(s["status"], texts::RESUMING);
    assert_eq!(s["notice"], texts::offline_locked(30));
    assert_eq!(s["lichess"], Value::Null);
    c.shutdown();
}

/// lichess-game: A game that is still listed keeps the lock (engine: The lock stays while the
/// game is still listed)
#[test]
fn a_listed_game_keeps_the_lock() {
    let mut rig = Rig::new("listed");
    rig.pending_game();
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::json(LISTED));
    rig.game_marker(1800);
    let mut c = rig.start();
    until(&mut c, "the check", |_| playing_requests(&rig) == 1);
    std::thread::sleep(Duration::from_millis(300));
    c.poll_net().clear();
    assert!(c.lichess_mode());
    assert!(!c.engine_running());
    assert_eq!(rig.gos(), 0);
    assert!(rig.file(marker::FILE).exists());
    assert_eq!(
        playing_requests(&rig),
        1,
        "the next look is 10 minutes away"
    );
    c.shutdown();
}

/// lichess-game: The clock jumps forward (with the controller: the check lists the game and the
/// lock stays; the pure clock is in the marker module tests)
#[test]
fn the_clock_jumps_forward() {
    let rig = Rig::new("jump");
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::json(LISTED));
    let mut m = Marker::game(GAME, 10, 5, true, now());
    m.locked_for = 5 * 60;
    rig.marker(&m);
    let mut c = rig.start();
    assert_eq!(playing_requests(&rig), 0);
    // a day later on the wall clock, one second on the monotonic one
    c.poll_lock(
        Instant::now() + Duration::from_secs(1),
        now_ms() + 86_400_000,
    );
    until(&mut c, "the check", |_| playing_requests(&rig) == 1);
    std::thread::sleep(Duration::from_millis(300));
    c.poll_net().clear();
    assert!(c.lichess_mode(), "listed: the lock stays");
    c.shutdown();
}

/// No token: the lock cannot be confirmed and ends at the limit.
#[test]
fn without_a_token_the_lock_ends_at_the_limit() {
    let rig = Rig::new("notoken");
    rig.game_marker(1800);
    let mut c = rig.start();
    assert!(!c.lichess_mode());
    menu_with(&c, texts::GAME_MUST_HAVE_ENDED);
    assert_eq!(c.net_created(), 0, "no network without a token");
    c.shutdown();
}

/// The answer of a check that took too long is ignored.
#[test]
fn a_check_that_takes_too_long_ends_the_lock_and_its_answer_is_ignored() {
    let mut rig = Rig::new("slow");
    rig.check_timeout = Duration::from_millis(300);
    rig.sign_in();
    rig.fake.on(
        "GET",
        "/api/account/playing",
        Reply::json(LISTED).delay_head(Duration::from_secs(2)),
    );
    rig.game_marker(1800);
    let mut c = rig.start();
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    std::thread::sleep(Duration::from_secs(2));
    c.poll_net().clear();
    assert!(!c.lichess_mode(), "the late answer changes nothing");
    c.shutdown();
}

/// The offline start stays offline: no token and no marker, no thread, no socket.
#[test]
fn no_token_and_no_marker_creates_no_network() {
    let rig = Rig::new("offline");
    let mut c = rig.start();
    assert_eq!(c.net_created(), 0);
    assert!(rig.fake.requests().is_empty());
    c.shutdown();
}

// ---- engine ----

/// The engines of the tests: the fake always, Stockfish when it is there (a missing real engine is
/// said, not hidden, like in `controller_flow`).
fn each_engine(flow: impl Fn(bool)) {
    flow(false);
    if available_engine(DEFAULT_ENGINE_PATH).is_some() {
        flow(true);
    } else {
        eprintln!("SKIPPED: engine missing (the lock ran with the fake engine only)");
    }
}

fn stockfish_children() -> usize {
    let me = std::process::id().to_string();
    let Ok(dir) = fs::read_dir("/proc") else {
        return 0;
    };
    dir.flatten()
        .filter_map(|e| fs::read_to_string(e.path().join("stat")).ok())
        .filter(|stat| {
            // pid (comm) state ppid ...
            let Some((head, rest)) = stat.split_once(") ") else {
                return false;
            };
            head.contains("(stockfish") && rest.split(' ').nth(1) == Some(me.as_str())
        })
        .count()
}

/// engine: The engine is stopped when a seek starts
#[test]
fn the_engine_is_stopped_when_a_seek_starts() {
    each_engine(|real| {
        let mut rig = Rig::new(if real { "seek-real" } else { "seek-fake" });
        rig.delay = "30";
        rig.sign_in();
        let mut s = rig.settings();
        if real {
            s.engine_path = PathBuf::from("/usr/games/stockfish");
            s.engine_args = Vec::new();
            s.movetime_ms = Some(60_000);
        }
        let mut c = Controller::new(s);
        send(&mut c, json!({"cmd":"openPlay"}));
        send(&mut c, json!({"cmd":"setup"}));
        send(
            &mut c,
            json!({"cmd":"newGame","colour":"white","strength":1800}),
        );
        send(&mut c, json!({"cmd":"move","from":"e2","to":"e4"}));
        assert_eq!(c.state()["engine"], "thinking");
        let pid = if real {
            None
        } else {
            rig.wait_gos(&mut c, 1);
            Some(engine_pid(&rig).expect("pid file"))
        };
        assert!(c.engine_running());
        let save = fs::read(rig.file("save")).expect("save");
        let when = mtime(&rig.file("save"));
        let gos = rig.gos();
        send(&mut c, json!({"cmd": "back"}));
        lichess_menu(&mut c);
        send(&mut c, json!({"cmd":"play"}));
        assert_eq!(c.state()["screen"], "seek");
        assert!(!c.engine_running());
        match pid {
            Some(pid) => {
                assert!(!alive(pid), "/proc/{pid} is still there");
                // a killed process cannot remove its pid file; a new engine would write it again
                let _ = fs::remove_file(rig.pidfile());
            }
            None => assert_eq!(stockfish_children(), 0, "Stockfish is still running"),
        }
        std::thread::sleep(Duration::from_millis(300));
        c.poll_engine();
        assert_eq!(rig.gos(), gos, "no go after the seek started");
        assert!(!rig.pidfile().exists(), "no new engine");
        assert_eq!(fs::read(rig.file("save")).expect("save"), save);
        assert_eq!(mtime(&rig.file("save")), when);
        // engine: Back to offline play (the seek screen's back): the pending reply is asked again
        if !real {
            send(&mut c, json!({"cmd": "back"}));
            rig.wait_gos(&mut c, gos + 1);
            assert!(c.engine_running());
        }
        c.shutdown();
    });
}

/// engine: The engine stays off after a restart with a running game
#[test]
fn the_engine_stays_off_after_a_restart_with_a_running_game() {
    let mut rig = Rig::new("restart");
    rig.pending_game();
    rig.sign_in();
    rig.game_marker(0);
    let mut c = rig.start();
    std::thread::sleep(Duration::from_millis(500));
    c.poll_engine();
    assert!(!c.engine_running());
    assert!(!rig.pidfile().exists());
    assert_eq!(rig.gos(), 0);
    assert_eq!(c.state()["status"], texts::RESUMING);
    c.shutdown();
}

/// engine: Offline commands are refused
#[test]
fn offline_commands_are_refused() {
    let mut rig = Rig::new("refused");
    rig.pending_game();
    rig.sign_in();
    rig.game_marker(0);
    let mut c = rig.start();
    let fen = c.state()["fen"].clone();
    for command in [
        json!({"cmd":"newGame","colour":"black","strength":1800}),
        json!({"cmd":"takeBack"}),
        json!({"cmd":"restartEngine"}),
        json!({"cmd":"continueGame"}),
        json!({"cmd":"move","from":"g1","to":"f3"}),
        json!({"cmd": "back"}),
    ] {
        send(&mut c, command.clone());
        assert_eq!(c.state()["screen"], "game", "{command}");
        assert_eq!(c.state()["fen"], fen, "{command}");
        assert!(!c.engine_running(), "{command}");
    }
    assert_eq!(rig.gos(), 0);
    c.shutdown();
}

/// engine: Offline commands are refused (the opening catalogue too)
#[test]
fn opening_commands_are_refused() {
    let mut rig = Rig::new("refused-openings");
    rig.pending_game();
    rig.sign_in();
    rig.game_marker(0);
    let mut c = rig.start();
    let fen = c.state()["fen"].clone();
    for command in [
        json!({"cmd":"openings"}),
        json!({"cmd":"openingsSide","side":"black"}),
        json!({"cmd":"openOpening","id":"italian-game"}),
        json!({"cmd":"openingPly","ply":2}),
    ] {
        send(&mut c, command.clone());
        assert_eq!(c.state()["screen"], "game", "{command}");
        assert_eq!(c.state()["fen"], fen, "{command}");
        assert!(!c.engine_running(), "{command}");
    }
    assert_eq!(rig.gos(), 0);
    c.shutdown();
}

/// engine: The lock ends
#[test]
fn the_lock_ends() {
    let mut rig = Rig::new("lockends");
    rig.pending_game();
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::json(EMPTY));
    rig.game_marker(0);
    let mut c = rig.start();
    assert!(c.lichess_mode());
    assert_eq!(rig.gos(), 0);
    // the lock time passes (injected clocks): the limit is 30 minutes
    c.poll_lock(
        Instant::now() + Duration::from_secs(31 * 60),
        now_ms() + 31 * 60 * 1000,
    );
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    rig.wait_gos(&mut c, 1);
    assert!(c.engine_running());
    c.shutdown();
}

/// saved-game: A failed offline save is not dropped when a seek starts
#[test]
fn a_failed_save_is_written_before_a_seek_starts() {
    let rig = Rig::new("save-first");
    rig.sign_in();
    let mut c = rig.start();
    send(&mut c, json!({"cmd":"openPlay"}));
    send(&mut c, json!({"cmd":"setup"}));
    send(
        &mut c,
        json!({"cmd":"newGame","colour":"white","strength":1800}),
    );
    // a directory in the temp file's place: the save fails, also for root
    fs::create_dir(rig.file("save.tmp")).expect("blocker");
    send(&mut c, json!({"cmd":"move","from":"e2","to":"e4"}));
    assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
    send(&mut c, json!({"cmd": "back"}));
    lichess_menu(&mut c);
    // still no room: the seek is not entered
    send(&mut c, json!({"cmd":"play"}));
    assert_eq!(c.state()["screen"], "setup");
    assert_eq!(c.state()["notice"], texts::SAVE_FAILED);
    assert!(!c.lichess_mode());
    // room again
    fs::remove_dir(rig.file("save.tmp")).expect("room again");
    send(&mut c, json!({"cmd":"play"}));
    assert_eq!(c.state()["screen"], "seek");
    c.shutdown();
    let Some(saved) = fs::read_to_string(rig.file("save")).ok() else {
        panic!("no save");
    };
    assert!(saved.contains("e4"), "{saved}");
}

/// lichess-game: A seeking marker restored at start is not left with Back
#[test]
fn back_does_not_end_a_seeking_marker_restored_at_start() {
    let rig = Rig::new("resumed-seek");
    rig.sign_in();
    rig.marker(&Marker::seeking(10, 0, false, now()));
    let mut c = rig.start();
    assert_eq!(c.state()["screen"], "seek");
    send(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "seek");
    assert!(rig.file(marker::FILE).exists(), "the marker stays");
    assert!(c.lichess_mode());
    assert!(!c.engine_running());
    c.shutdown();
}

/// lichess-game: The marker cannot be written
#[test]
fn a_seek_is_not_entered_when_its_marker_cannot_be_written() {
    let mut rig = Rig::new("marker-fails");
    rig.pending_game();
    rig.sign_in();
    // The engine stays slow: its reply is still pending at the failed entry.
    rig.delay = "30";
    let mut c = rig.start();
    rig.wait_gos(&mut c, 1);
    lichess_menu(&mut c);
    fs::create_dir(rig.file(marker::FILE)).expect("a directory in place of the marker");
    send(&mut c, json!({"cmd":"play"}));
    let s = c.state();
    assert_eq!(s["screen"], "setup", "{s}");
    assert_eq!(s["notice"], texts::GAME_NOT_STARTED, "{s}");
    assert!(!c.lichess_mode());
    rig.wait_gos(&mut c, 2);
    // A retry that works leaves no trace of the failure.
    fs::remove_dir(rig.file(marker::FILE)).expect("remove the directory");
    send(&mut c, json!({"cmd":"play"}));
    let s = c.state();
    assert_eq!(s["screen"], "seek", "{s}");
    let notice = s["notice"].as_str().expect("notice");
    assert!(!notice.contains(texts::GAME_NOT_STARTED), "{notice}");
    c.shutdown();
}

/// lichess-game: A full list of games without the marker's game does not release the lock
#[test]
fn a_full_list_without_the_game_keeps_the_lock() {
    let mut rig = Rig::new("full-list");
    rig.pending_game();
    rig.sign_in();
    let others: Vec<Value> = (0..50)
        .map(|i| json!({"gameId": format!("zz{i:06}")}))
        .collect();
    rig.fake.on(
        "GET",
        "/api/account/playing",
        Reply::json(&json!({"nowPlaying": others}).to_string()),
    );
    rig.game_marker(1800);
    let mut c = rig.start();
    until(&mut c, "the check", |_| playing_requests(&rig) == 1);
    std::thread::sleep(Duration::from_millis(300));
    c.poll_net().clear();
    assert!(c.lichess_mode(), "50 listed games may hide the game");
    assert!(!c.engine_running());
    assert!(rig.file(marker::FILE).exists());
    let asked = rig.fake.requests_for("/api/account/playing");
    assert_eq!(asked[0].query, "nb=50");
    c.shutdown();
}

/// lichess-game: A full list at the cap releases the lock
#[test]
fn a_full_list_at_the_cap_releases_the_lock() {
    let mut rig = Rig::new("full-list-cap");
    rig.pending_game();
    rig.sign_in();
    let others: Vec<Value> = (0..50)
        .map(|i| json!({"gameId": format!("zz{i:06}")}))
        .collect();
    rig.fake.on(
        "GET",
        "/api/account/playing",
        Reply::json(&json!({"nowPlaying": others}).to_string()),
    );
    // 180 minutes with no increment: the longest game, whose limit is the 6 h cap.
    let mut m = Marker::game(GAME, 180, 0, false, now());
    m.locked_for = marker::MAX_LOCK_SECS;
    rig.rig_marker(m);
    let mut c = rig.start();
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    assert!(!rig.file(marker::FILE).exists());
    c.shutdown();
}

/// lichess-account: a 401 on the deadline check expires the sign-in
#[test]
fn a_401_on_the_deadline_check_expires_the_account() {
    let mut rig = Rig::new("check-401");
    rig.pending_game();
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::status(401));
    rig.game_marker(1800);
    let mut c = rig.start();
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    open_new_game(&mut c);
    let s = c.state();
    assert_eq!(s["lichess"]["account"], "expired", "{s}");
    c.shutdown();
}

/// saved-game: The notice of a damaged save stays when a lock ends
#[test]
fn the_lock_ended_text_does_not_replace_the_damaged_save_notice() {
    let rig = Rig::new("damaged-and-lock");
    fs::write(rig.file("save"), b"not a game").expect("save");
    rig.game_marker(1800);
    let mut c = rig.start();
    assert!(!c.lichess_mode());
    let s = c.state();
    let notice = s["notice"].as_str().expect("notice");
    assert!(notice.contains(texts::SAVE_DAMAGED_NEW), "{notice}");
    assert!(notice.contains(texts::GAME_MUST_HAVE_ENDED), "{notice}");
    c.shutdown();
}

fn locked_for_in_file(rig: &Rig) -> u64 {
    let marker::Loaded::Marker(m) = marker::load(&rig.dir) else {
        panic!("no marker");
    };
    m.locked_for
}

/// lichess-game: The marker is written every 5 minutes of lock time and at shutdown
#[test]
fn the_marker_is_written_every_five_minutes_of_lock_time() {
    let mut rig = Rig::new("every-five");
    rig.pending_game();
    rig.sign_in();
    rig.game_marker(0);
    let mut c = rig.start();
    let base = Instant::now();
    let wall = now_ms();
    let at = |secs: u64| (base + Duration::from_secs(secs), wall + secs * 1000);
    let (m, w) = at(299);
    c.poll_lock(m, w);
    assert!(locked_for_in_file(&rig) < 60, "not yet written");
    let (m, w) = at(301);
    c.poll_lock(m, w);
    assert!(locked_for_in_file(&rig) >= 300, "written after 5 minutes");
    let (m, w) = at(500);
    c.poll_lock(m, w);
    assert!(locked_for_in_file(&rig) < 400, "not written again at once");
    assert!(c.lichess_mode());
    c.shutdown();
    assert!(locked_for_in_file(&rig) >= 500, "written at shutdown");
}

/// lichess-game: A listed game is looked at again 10 minutes later
#[test]
fn a_listed_game_is_looked_at_again_after_ten_minutes() {
    let mut rig = Rig::new("second-look");
    rig.pending_game();
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::json(LISTED));
    rig.game_marker(1800);
    let mut c = rig.start();
    until(&mut c, "the first check", |_| playing_requests(&rig) == 1);
    std::thread::sleep(Duration::from_millis(300));
    c.poll_net().clear();
    let base = Instant::now();
    let wall = now_ms();
    c.poll_lock(base + Duration::from_secs(9 * 60), wall + 9 * 60 * 1000);
    std::thread::sleep(Duration::from_millis(200));
    assert_eq!(playing_requests(&rig), 1, "9 minutes: not yet");
    c.poll_lock(
        base + Duration::from_secs(10 * 60 + 1),
        wall + (10 * 60 + 1) * 1000,
    );
    until(&mut c, "the second check", |_| playing_requests(&rig) == 2);
    assert!(c.lichess_mode());
    c.shutdown();
}

/// lichess-game: The clock is behind and there is no network (the restarts)
#[test]
fn a_clock_that_stays_behind_ends_the_lock_after_one_limit_of_observed_time() {
    let rig = Rig::new("behind-restarts");
    rig.sign_in();
    let dead = std::net::TcpListener::bind("127.0.0.1:0").expect("port");
    let port = dead.local_addr().expect("addr").port();
    drop(dead);
    let mut m = Marker::game(GAME, 10, 0, false, now() + 3 * 3600);
    m.locked_for = 100;
    rig.marker(&m);
    let mut seen = 100;
    // the limit of 10+0 is 1800 s; each run observes 10 minutes
    for _ in 0..2 {
        let mut s = rig.settings();
        s.lichess_url = format!("http://127.0.0.1:{port}");
        let mut c = Controller::new(s);
        assert!(c.lichess_mode());
        let base = Instant::now();
        c.poll_lock(base + Duration::from_secs(600), now_ms());
        c.shutdown();
        let now_seen = locked_for_in_file(&rig);
        assert!(now_seen >= seen + 600, "{now_seen} after {seen}");
        seen = now_seen;
    }
    assert!(seen < 1800, "{seen}");
    let mut s = rig.settings();
    s.lichess_url = format!("http://127.0.0.1:{port}");
    let mut c = Controller::new(s);
    c.poll_lock(Instant::now() + Duration::from_secs(600), now_ms());
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    assert!(!rig.file(marker::FILE).exists());
    c.shutdown();
}

/// When a lock ends, the game and event streams that it left stop: nothing runs on the start menu.
#[test]
fn a_released_lock_leaves_no_stream_running() {
    use paperchess::lichess::client::ApiPath;
    use paperchess::lichess::net::{StreamKind, StreamSpec};
    let rig = Rig::new("streams");
    rig.sign_in();
    rig.fake
        .on("GET", "/api/account/playing", Reply::json(EMPTY));
    rig.fake
        .on("GET", "/api/stream/event", Reply::lines(&[]).hold_open());
    rig.fake.on(
        "GET",
        &format!("/api/board/game/stream/{GAME}"),
        Reply::lines(&[]).hold_open(),
    );
    rig.game_marker(1800);
    let mut c = rig.start();
    let token = Token::new("lip_abcdefghijklmnop").expect("token");
    let net = c.ensure_net().expect("handle");
    for (kind, path) in [
        (StreamKind::Events, "/api/stream/event".to_string()),
        (StreamKind::Game, format!("/api/board/game/stream/{GAME}")),
    ] {
        net.start_stream(
            kind,
            StreamSpec {
                path: ApiPath::new(&path).expect("path"),
                form: None,
                token: Some(token.clone()),
                idle_limit: None,
            },
        );
    }
    until(&mut c, "the lock to end", |c| !c.lichess_mode());
    assert!(
        c.net().is_none_or(|n| n.active_streams().is_empty()),
        "no stream on the start menu"
    );
    c.shutdown();
}
