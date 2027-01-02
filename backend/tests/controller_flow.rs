//! The backend as a whole, through the AppLoad endpoint: the real binary, a socket in a temp
//! folder, and an engine. Each flow runs with a fake engine (`tests/fake_engine.sh`, always) and
//! with the real Stockfish (skipped with a message when it is missing or hidden with
//! `PAPERCHESS_NO_ENGINE=1`). The test plays the part of AppLoad: it listens on the socket and
//! the backend connects to it.

use std::ffi::CString;
use std::os::fd::{FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use paperchess::appload::{Endpoint, Event};
use paperchess::engine::{available_engine, DEFAULT_ENGINE_PATH};
use serde_json::{json, Value};

#[derive(Clone, Copy, PartialEq)]
enum Kind {
    Fake,
    Real,
}

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("pc-flow-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Listen on a `SOCK_SEQPACKET` socket at `path`.
fn listen(path: &Path) -> OwnedFd {
    let cpath = CString::new(path.to_str().unwrap()).unwrap();
    // SAFETY: plain syscalls on a socket this function creates and owns.
    unsafe {
        let raw = libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0);
        assert!(raw >= 0);
        let fd = OwnedFd::from_raw_fd(raw);
        let mut addr: libc::sockaddr_un = std::mem::zeroed();
        addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
        for (dst, src) in addr.sun_path.iter_mut().zip(cpath.as_bytes()) {
            *dst = *src as libc::c_char;
        }
        let len = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
        use std::os::fd::AsRawFd;
        assert_eq!(
            libc::bind(
                fd.as_raw_fd(),
                &addr as *const libc::sockaddr_un as *const libc::sockaddr,
                len
            ),
            0
        );
        assert_eq!(libc::listen(fd.as_raw_fd(), 1), 0);
        fd
    }
}

fn accept(listener: &OwnedFd, timeout: Duration) -> Option<OwnedFd> {
    use std::os::fd::AsRawFd;
    let mut p = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd; `accept` gets no address buffers.
    unsafe {
        if libc::poll(&mut p, 1, timeout.as_millis() as i32) <= 0 {
            return None;
        }
        let raw = libc::accept4(
            listener.as_raw_fd(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            libc::SOCK_CLOEXEC,
        );
        (raw >= 0).then(|| OwnedFd::from_raw_fd(raw))
    }
}

/// A running backend and the test's end of its socket.
struct Backend {
    child: Child,
    ep: Option<Endpoint>,
    // The newest state received: an answer to a command may already hold what a test waits for
    // (a fast engine replies before the answer is sent).
    last: Option<Value>,
    // The socket of `ep`, for packets the endpoint does not send (valid while `ep` is).
    raw: std::os::fd::RawFd,
}

impl Backend {
    /// The backend's command, with the environment of a test: its own data folder, a role file
    /// that holds `host` (what a crash leaves behind), and no board.
    fn command(
        dir: &Dir,
        kind: Kind,
        movetime_ms: u64,
        delay: Option<&str>,
        sock: &Path,
    ) -> Command {
        // A test of a tablet without the role file makes `no-role` first: the path stays missing.
        if !dir.0.join("no-role").exists() {
            std::fs::write(dir.0.join("role"), "host").unwrap();
        }
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_paperchess"));
        cmd.arg(sock)
            .env("PAPERCHESS_USB_ROLE", dir.0.join("role"))
            .env("PAPERCHESS_USB_SYSFS", dir.0.join("sys"))
            .env("PAPERCHESS_USB_DEVFS", dir.0.join("dev"))
            .env("FAKE_ENGINE_PIDFILE", dir.0.join("engine.pid"))
            .env_remove("PAPERCHESS_PARENT")
            .env_remove("PAPERCHESS_FAKE_BOARD")
            .env("PAPERCHESS_DATA_DIR", dir.0.join("data"))
            .env("PAPERCHESS_MOVETIME_MS", movetime_ms.to_string())
            // Nothing listens there: no test reaches the real Lichess.
            .env("PAPERCHESS_LICHESS_URL", "http://127.0.0.1:1")
            .stdin(Stdio::null());
        match kind {
            Kind::Fake => {
                cmd.env("PAPERCHESS_ENGINE", "/bin/bash").env(
                    "PAPERCHESS_ENGINE_ARG",
                    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake_engine.sh"),
                );
            }
            Kind::Real => {
                cmd.env("PAPERCHESS_ENGINE", DEFAULT_ENGINE_PATH)
                    .env_remove("PAPERCHESS_ENGINE_ARG");
            }
        }
        // A test that plays a board makes the file first; the backend reads its reports from it.
        // Short where a test waits for the board to give up; long where a loaded machine must
        // not make the board time out while it is being played.
        let wait = if dir.0.join("board.in").exists() {
            "5000"
        } else {
            "300"
        };
        cmd.env("PAPERCHESS_BOARD_WAIT_MS", wait);
        if dir.0.join("board.in").exists() {
            cmd.env("PAPERCHESS_FAKE_BOARD", dir.0.join("board.in"));
        }
        if let Some(d) = delay {
            cmd.env("FAKE_ENGINE_DELAY", d);
        }
        cmd
    }

    fn start(dir: &Dir, kind: Kind, movetime_ms: u64, delay: Option<&str>) -> Backend {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sock = dir.0.join(format!("s{n}.sock"));
        let listener = listen(&sock);
        let mut cmd = Backend::command(dir, kind, movetime_ms, delay, &sock);
        let child = cmd.spawn().expect("start the backend");
        let fd = accept(&listener, Duration::from_secs(10)).expect("the backend connects");
        let raw = std::os::fd::AsRawFd::as_raw_fd(&fd);
        Backend {
            child,
            ep: Some(Endpoint::from_fd(fd)),
            last: None,
            raw,
        }
    }

    /// One packet, as it is, even an empty one.
    fn raw_packet(&self, bytes: &[u8]) {
        // SAFETY: `bytes` is valid for its length; `raw` is the open socket of `ep`.
        let r = unsafe {
            libc::send(
                self.raw,
                bytes.as_ptr().cast(),
                bytes.len(),
                libc::MSG_NOSIGNAL,
            )
        };
        assert_eq!(r, bytes.len() as isize);
    }

    /// A message the way AppLoad sends it: the header, then the contents packet, which is there
    /// (and empty) even for a message of length 0 (design decision 3).
    fn appload_message(&self, kind: i32, contents: &str) {
        let mut header = Vec::new();
        header.extend_from_slice(&kind.to_ne_bytes());
        header.extend_from_slice(&(contents.len() as i32).to_ne_bytes());
        self.raw_packet(&header);
        self.raw_packet(contents.as_bytes());
    }

    fn ep(&mut self) -> &mut Endpoint {
        self.ep.as_mut().unwrap()
    }

    fn send(&mut self, command: Value) {
        self.appload_message(1, &command.to_string());
    }

    /// The next state message within `timeout`.
    fn next_state(&mut self, timeout: Duration) -> Option<Value> {
        let end = Instant::now() + timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            if !self.ep().wait_readable(left).unwrap() {
                return None;
            }
            match self.ep().recv().unwrap() {
                Event::Message { kind: 2, contents } => {
                    let state: Value = serde_json::from_str(&contents).expect("a JSON state");
                    self.last = Some(state.clone());
                    return Some(state);
                }
                Event::Closed => return None,
                _ => {}
            }
        }
    }

    /// The newest state if it satisfies `done`, else the next states until one does, within ten
    /// seconds.
    fn until(&mut self, done: impl Fn(&Value) -> bool) -> Value {
        if let Some(last) = self.last.clone().filter(|s| done(s)) {
            return last;
        }
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            let s = self
                .next_state(left)
                .expect("a state message before the deadline");
            if done(&s) {
                return s;
            }
        }
    }

    /// Send `command` and return the state that answers it.
    fn ask(&mut self, command: Value) -> Value {
        self.send(command);
        self.next_state(Duration::from_secs(10))
            .expect("an answer to the command")
    }

    fn state(&mut self) -> Value {
        self.ask(json!({"cmd": "state"}))
    }

    /// Close the socket and wait for the backend to exit; its exit code.
    fn close(mut self) -> i32 {
        self.ep = None;
        self.wait_exit()
    }

    fn wait_exit(&mut self) -> i32 {
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            if let Some(status) = self.child.try_wait().unwrap() {
                return status.code().unwrap_or(-1);
            }
            assert!(Instant::now() < end, "the backend did not exit");
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Kill the backend, as a crash does.
    fn crash(mut self) {
        self.child.kill().unwrap();
        let _ = self.child.wait();
    }
}

impl Drop for Backend {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn moves(s: &Value) -> Vec<String> {
    s["moves"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .collect()
}

fn new_game(b: &mut Backend, colour: &str) -> Value {
    // Home → Play → New game, then the game itself.
    b.ask(json!({"cmd": "openPlay"}));
    b.ask(json!({"cmd": "setup"}));
    b.ask(json!({"cmd": "newGame", "colour": colour, "strength": 1800}))
}

fn play(b: &mut Backend, from: &str, to: &str) -> Value {
    b.ask(json!({"cmd": "move", "from": from, "to": to}))
}

/// Runs `flow` for each engine that is there; a missing real engine is said, not hidden.
fn each_engine(flow: impl Fn(Kind)) {
    flow(Kind::Fake);
    if available_engine(DEFAULT_ENGINE_PATH).is_some() {
        flow(Kind::Real);
    } else {
        eprintln!("SKIPPED: engine missing (the flow ran with the fake engine only)");
    }
}

#[test]
fn new_game_move_reply_take_back_resign_restore() {
    each_engine(|kind| {
        let dir = Dir::new("full");
        let mut b = Backend::start(&dir, kind, 300, Some("0.3"));
        let s = new_game(&mut b, "white");
        assert_eq!(moves(&s), Vec::<String>::new());
        assert_eq!(s["gameInProgress"], false);
        // The user's move is answered at once, with the engine thinking.
        let s = play(&mut b, "e2", "e4");
        assert_eq!(moves(&s), ["e4"]);
        assert_eq!(s["status"], "Stockfish is thinking…");
        // Then the engine's reply arrives, unasked.
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 2);
        assert_eq!(s["engine"], "idle");
        assert_eq!(s["turn"], "white");
        let reply = moves(&s)[1].clone();
        // Take back removes both moves.
        let s = b.ask(json!({"cmd": "takeBack"}));
        assert_eq!(moves(&s), Vec::<String>::new());
        // Play again; the engine answers again.
        play(&mut b, "e2", "e4");
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 2);
        if kind == Kind::Fake {
            assert_eq!(moves(&s)[1], reply);
        }
        // Resign.
        let s = b.ask(json!({"cmd": "resign"}));
        assert_eq!(s["status"], "You resigned — Stockfish wins.");
        assert_eq!(s["legalMoves"], json!([]));
        let before = moves(&s);
        assert_eq!(b.close(), 0);
        // Restore: the same game, still resigned.
        let mut b = Backend::start(&dir, kind, 100, None);
        let s = b.state();
        assert_eq!(moves(&s), before);
        assert_eq!(s["status"], "You resigned — Stockfish wins.");
    });
}

#[test]
fn a_state_request_is_answered_during_a_search() {
    each_engine(|kind| {
        let dir = Dir::new("during");
        // The engine takes two seconds (the fake sleeps; Stockfish thinks).
        let mut b = Backend::start(&dir, kind, 2000, Some("2"));
        new_game(&mut b, "white");
        let s = play(&mut b, "e2", "e4");
        assert_eq!(s["engine"], "thinking");
        for _ in 0..3 {
            let asked = Instant::now();
            let s = b.state();
            assert!(
                asked.elapsed() < Duration::from_millis(300),
                "the answer took {:?}",
                asked.elapsed()
            );
            assert_eq!(s["engine"], "thinking");
            assert_eq!(s["status"], "Stockfish is thinking…");
        }
        // Flipping is answered too, and changes nothing else.
        let s = b.ask(json!({"cmd": "flip"}));
        assert_eq!(s["orientation"], "black");
        assert_eq!(s["engine"], "thinking");
    });
}

#[test]
fn an_illegal_move_is_refused_and_the_state_is_still_sent() {
    each_engine(|kind| {
        let dir = Dir::new("illegal");
        let mut b = Backend::start(&dir, kind, 100, None);
        let before = new_game(&mut b, "white");
        for (from, to) in [("e2", "e5"), ("e7", "e5"), ("a1", "a3"), ("e2", "e2")] {
            let s = play(&mut b, from, to);
            assert_eq!(s, before, "{from}{to} must change nothing");
        }
        // Garbage gets a state too.
        b.appload_message(1, "this is not json");
        assert_eq!(b.next_state(Duration::from_secs(5)).unwrap(), before);
        b.appload_message(77, "{}");
        // A message with no contents at all gets its state too.
        b.appload_message(1, "");
        assert_eq!(b.next_state(Duration::from_secs(5)).unwrap(), before);
        assert_eq!(b.next_state(Duration::from_secs(5)).unwrap(), before);
    });
}

#[test]
fn moves_accumulate() {
    each_engine(|kind| {
        let dir = Dir::new("accumulate");
        let mut b = Backend::start(&dir, kind, 100, None);
        new_game(&mut b, "white");
        play(&mut b, "e2", "e4");
        b.until(|s| s["moves"].as_array().unwrap().len() == 2);
        play(&mut b, "g1", "f3");
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 4);
        let m = moves(&s);
        assert_eq!((m[0].as_str(), m[2].as_str()), ("e4", "Nf3"));
        if kind == Kind::Fake {
            assert_eq!(m, ["e4", "e5", "Nf3", "Nc6"]);
        }
    });
}

#[test]
fn app_closed_mid_game_the_same_game_comes_back() {
    each_engine(|kind| {
        let dir = Dir::new("closed");
        let mut b = Backend::start(&dir, kind, 100, None);
        new_game(&mut b, "white");
        play(&mut b, "e2", "e4");
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 2);
        let before = moves(&s);
        // The socket closes: the backend saves and exits cleanly.
        assert_eq!(b.close(), 0);
        let mut b = Backend::start(&dir, kind, 100, None);
        let s = b.state();
        assert_eq!(moves(&s), before);
        assert_eq!(s["turn"], "white");
        assert_eq!(s["userColour"], "white");
        assert_eq!(s["gameInProgress"], true);
    });
}

#[test]
fn app_crashed_mid_game_the_game_is_restored_and_the_engine_is_asked() {
    each_engine(|kind| {
        let dir = Dir::new("crashed");
        // A slow engine, so that the backend is killed before the reply.
        let mut b = Backend::start(&dir, kind, 2000, Some("2"));
        new_game(&mut b, "white");
        let s = play(&mut b, "e2", "e4");
        assert_eq!(moves(&s), ["e4"]);
        b.crash();
        let mut b = Backend::start(&dir, kind, 100, None);
        let s = b.state();
        assert_eq!(moves(&s), ["e4"]);
        assert_eq!(s["engine"], "thinking");
        assert_eq!(s["status"], "Stockfish is thinking…");
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 2);
        assert_eq!(s["engine"], "idle");
    });
}

#[test]
fn a_user_playing_black_gets_the_engines_first_move() {
    each_engine(|kind| {
        let dir = Dir::new("black");
        let mut b = Backend::start(&dir, kind, 100, None);
        let s = new_game(&mut b, "black");
        assert_eq!(s["gameInProgress"], true);
        assert_eq!(s["orientation"], "black");
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 1);
        assert_eq!(s["turn"], "black");
        assert!(!s["legalMoves"].as_array().unwrap().is_empty());
    });
}

/// The user's first legal move in `s`, as `(from, to)`.
fn first_legal(s: &Value) -> (String, String) {
    let m = s["legalMoves"][0].as_str().unwrap();
    (m[..2].to_string(), m[2..4].to_string())
}

#[test]
fn start_menu_new_game_as_black_menu_restart_continue_resign_rematch() {
    each_engine(|kind| {
        let dir = Dir::new("menu-flow");
        let mut b = Backend::start(&dir, kind, 100, None);
        // The app opens on the menu, with no game.
        let s = b.state();
        assert_eq!(s["screen"], "menu");
        assert_eq!(s["gameInProgress"], false);
        // A new game as Black opens the game screen; the engine opens as White.
        let s = new_game(&mut b, "black");
        assert_eq!(s["screen"], "offline");
        assert_eq!(s["opponent"], "Stockfish · 1800 · You play Black");
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 1);
        // A move, answered by the engine (the fake engine knows this one line only).
        let (from, to) = match kind {
            Kind::Fake => ("e7".to_string(), "e5".to_string()),
            Kind::Real => first_legal(&s),
        };
        play(&mut b, &from, &to);
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 3);
        let before = moves(&s);
        // Back leaves the game as it is: to Play, and Home with a second Back.
        let s = b.ask(json!({"cmd": "back"}));
        assert_eq!(s["screen"], "play");
        let s = b.ask(json!({"cmd": "back"}));
        assert_eq!(s["screen"], "menu");
        assert_eq!(s["gameInProgress"], true);
        assert_eq!(moves(&s), before);
        // A restart opens on the menu again, with the same game.
        assert_eq!(b.close(), 0);
        let mut b = Backend::start(&dir, kind, 100, None);
        let s = b.state();
        assert_eq!(s["screen"], "menu");
        assert_eq!(s["gameInProgress"], true);
        assert_eq!(moves(&s), before);
        // Continue shows the game; resign ends it.
        b.ask(json!({"cmd": "openPlay"}));
        let s = b.ask(json!({"cmd": "continueGame"}));
        assert_eq!(s["screen"], "offline");
        assert_eq!(s["orientation"], "black");
        assert_eq!(s["gameOver"], false);
        let s = b.ask(json!({"cmd": "resign"}));
        assert_eq!(s["gameOver"], true);
        assert_eq!(s["status"], "You resigned — Stockfish wins.");
        // Rematch: the same colour and strength, the engine opens again.
        let s = b.ask(json!({"cmd": "newGame", "colour": "black", "strength": 1800}));
        assert_eq!(s["screen"], "offline");
        assert_eq!(s["gameOver"], false);
        assert_eq!(moves(&s), Vec::<String>::new());
        let s = b.until(|s| s["moves"].as_array().unwrap().len() == 1);
        assert_eq!(s["turn"], "black");
    });
}

#[test]
fn terminate_ends_the_backend_cleanly() {
    let dir = Dir::new("terminate");
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    new_game(&mut b, "white");
    b.appload_message(-1, "");
    assert_eq!(b.wait_exit(), 0);
}

#[test]
fn a_stray_empty_packet_does_not_stall_the_loop() {
    // An empty packet makes the socket readable. The loop must not wait for a header behind it:
    // the engine's answer (due in a second) still goes out on time.
    let dir = Dir::new("empty");
    let mut b = Backend::start(&dir, Kind::Fake, 100, Some("1"));
    new_game(&mut b, "white");
    play(&mut b, "e2", "e4");
    b.raw_packet(&[]);
    let started = Instant::now();
    let s = b
        .next_state(Duration::from_secs(5))
        .expect("the engine's reply must be sent although nothing else arrives");
    assert_eq!(moves(&s).len(), 2);
    assert!(
        started.elapsed() < Duration::from_millis(2500),
        "took {:?}",
        started.elapsed()
    );
}

// ---- the USB port and the exit path (tasks 8.2 and 8.3) ----
//
// Every test starts the backend with a role file that holds `host`, as a crash would leave it.

fn role(dir: &Dir) -> String {
    std::fs::read_to_string(dir.0.join("role")).unwrap()
}

/// The pid in a file, once the file is there.
fn pid_in(path: &Path) -> i32 {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if let Some(pid) = std::fs::read_to_string(path)
            .ok()
            .and_then(|t| t.trim().parse().ok())
        {
            return pid;
        }
        assert!(Instant::now() < end, "no pid in {}", path.display());
        std::thread::sleep(Duration::from_millis(20));
    }
}

/// Gone: not there, or only a zombie that nobody has collected yet.
fn gone(pid: i32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Err(_) => true,
        Ok(stat) => stat
            .rsplit(") ")
            .next()
            .is_some_and(|rest| rest.starts_with('Z')),
    }
}

fn wait_gone(pid: i32, what: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    while !gone(pid) {
        assert!(Instant::now() < end, "{what} (pid {pid}) is still running");
        std::thread::sleep(Duration::from_millis(20));
    }
}

fn wait_role(dir: &Dir, want: &str) {
    let end = Instant::now() + Duration::from_secs(10);
    while role(dir) != want {
        assert!(
            Instant::now() < end,
            "the role is {}, not {want}",
            role(dir)
        );
        std::thread::sleep(Duration::from_millis(20));
    }
}

// Spec scenario "Start after a crash"
#[test]
fn the_port_is_gadget_at_start_even_when_the_last_run_left_host() {
    let dir = Dir::new("role-start");
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    let s = b.state();
    assert_eq!(s["board"], "disconnected");
    assert_eq!(role(&dir), "gadget");
}

// Spec scenario "User connects the board", then the board never comes
#[test]
fn connecting_writes_host_shows_the_text_and_falls_back_to_gadget_when_no_board_comes() {
    let dir = Dir::new("role-connect");
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    b.ask(json!({"cmd": "openPlay"}));
    let s = b.ask(json!({"cmd": "connectBoard"}));
    assert_eq!(s["board"], "connecting");
    assert_eq!(s["notice"], "Connecting to the board…");
    assert_eq!(role(&dir), "host");
    // The wait is 300 ms here (10 s on the tablet): then the port goes back and the text says so.
    let s = b.until(|s| s["board"] == "disconnected");
    assert_eq!(
        s["notice"],
        "Board not found. Check the cable. Touch play works."
    );
    assert_eq!(role(&dir), "gadget");
    // The game is still there by touch.
    new_game(&mut b, "white");
    // The engine's reply may already be in the answer.
    assert_eq!(moves(&play(&mut b, "e2", "e4"))[0], "e4");
    b.ask(json!({"cmd": "disconnectBoard"}));
    assert_eq!(role(&dir), "gadget");
}

/// A backend on a tablet without the role file: the env path points at a file that is not there.
fn start_without_role(tag: &str) -> (Dir, Backend) {
    let dir = Dir::new(tag);
    std::fs::write(dir.0.join("no-role"), "").unwrap();
    let b = Backend::start(&dir, Kind::Fake, 100, None);
    (dir, b)
}

// Spec scenario "A tablet without the role file"
#[test]
fn without_the_role_file_nothing_is_written_and_the_state_says_no_board_is_available() {
    let (dir, mut b) = start_without_role("norole-start");
    let s = b.state();
    assert_eq!(s["boardAvailable"], false);
    assert_eq!(s["board"], "disconnected");
    assert_eq!(s["notice"], "");
    // Longer than the one-second retry of a failed `gadget`.
    std::thread::sleep(Duration::from_millis(1300));
    assert_eq!(b.state()["notice"], "");
    assert!(!dir.0.join("role").exists());
}

// Spec scenario "A command to connect anyway"
#[test]
fn connect_board_without_the_role_file_changes_nothing() {
    let (dir, mut b) = start_without_role("norole-connect");
    new_game(&mut b, "white");
    let s = b.ask(json!({"cmd": "connectBoard"}));
    assert_eq!(s["board"], "disconnected");
    assert_eq!(s["notice"], "");
    assert!(!dir.0.join("role").exists());
    assert_eq!(moves(&play(&mut b, "e2", "e4")), ["e4"]);
}

// Spec scenario "Closing and crashing without the role file"
#[test]
fn closing_sigterm_and_a_crash_without_the_role_file_write_nothing() {
    let (dir, b) = start_without_role("norole-close");
    b.close();
    assert!(!dir.0.join("role").exists());
    let (dir, mut b) = start_without_role("norole-term");
    b.state();
    assert_eq!(unsafe { libc::kill(b.child.id() as i32, libc::SIGTERM) }, 0);
    b.wait_exit();
    assert!(!dir.0.join("role").exists());
    let (dir, b) = start_without_role("norole-kill");
    b.crash();
    assert!(!dir.0.join("role").exists());
}

// Spec scenario "A reMarkable 2"
#[test]
fn with_the_role_file_the_state_says_a_board_is_available() {
    let dir = Dir::new("role-available");
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    assert_eq!(b.state()["boardAvailable"], true);
}

/// Start a game with the engine running and the port in `host`, so that an exit has something
/// to undo; the engine's pid, and the moves.
fn busy_backend(dir: &Dir) -> (Backend, i32, Vec<String>) {
    let mut b = Backend::start(dir, Kind::Fake, 100, Some("5"));
    new_game(&mut b, "white");
    let s = play(&mut b, "e2", "e4");
    b.ask(json!({"cmd": "connectBoard"}));
    assert_eq!(role(dir), "host");
    let engine = pid_in(&dir.0.join("engine.pid"));
    assert!(!gone(engine));
    (b, engine, moves(&s))
}

fn after_the_exit(dir: &Dir, engine: i32, moves_before: &[String]) {
    assert_eq!(role(dir), "gadget");
    wait_gone(engine, "the engine");
    // The game was saved: it is back at the next start.
    let mut b = Backend::start(dir, Kind::Fake, 100, None);
    assert_eq!(moves(&b.state()), moves_before);
}

// Spec scenarios "Backend killed" and "App closed from the AppLoad UI": the signal path.
#[test]
fn sigterm_writes_gadget_kills_the_engine_saves_and_exits() {
    let dir = Dir::new("sigterm");
    let (mut b, engine, moves_before) = busy_backend(&dir);
    // SAFETY: a signal to the child this test started.
    assert_eq!(unsafe { libc::kill(b.child.id() as i32, libc::SIGTERM) }, 0);
    assert_eq!(b.wait_exit(), 0);
    after_the_exit(&dir, engine, &moves_before);
}

#[test]
fn sighup_takes_the_same_path() {
    let dir = Dir::new("sighup");
    let (mut b, engine, moves_before) = busy_backend(&dir);
    // SAFETY: a signal to the child this test started.
    assert_eq!(unsafe { libc::kill(b.child.id() as i32, libc::SIGHUP) }, 0);
    assert_eq!(b.wait_exit(), 0);
    after_the_exit(&dir, engine, &moves_before);
}

// Spec scenario "App closed from the AppLoad UI": the socket closes, and the terminate message.
#[test]
fn a_closed_socket_takes_the_same_path() {
    let dir = Dir::new("sock-close");
    let (b, engine, moves_before) = busy_backend(&dir);
    assert_eq!(b.close(), 0);
    after_the_exit(&dir, engine, &moves_before);
}

#[test]
fn the_terminate_message_takes_the_same_path() {
    let dir = Dir::new("terminate-path");
    let (mut b, engine, moves_before) = busy_backend(&dir);
    b.appload_message(-1, "");
    assert_eq!(b.wait_exit(), 0);
    after_the_exit(&dir, engine, &moves_before);
}

/// Whatever way a test ends, the shell, the backend and the engine of the wrapper test are
/// killed (the pids come from the files they wrote; a missing file is nothing to kill).
struct Wrapper {
    sh: Child,
    pidfiles: Vec<PathBuf>,
}

impl Drop for Wrapper {
    fn drop(&mut self) {
        let _ = self.sh.kill();
        let _ = self.sh.wait();
        for file in &self.pidfiles {
            if let Some(pid) = std::fs::read_to_string(file)
                .ok()
                .and_then(|t| t.trim().parse::<i32>().ok())
            {
                // A pid that is no longer ours (the process ended and the number was reused) is
                // left alone: its command line must still be the backend's or the engine's.
                let cmdline = std::fs::read(format!("/proc/{pid}/cmdline")).unwrap_or_default();
                let ours = String::from_utf8_lossy(&cmdline);
                if ours.contains("paperchess") || ours.contains("fake_engine.sh") {
                    // SAFETY: a signal to a pid this test started, checked just above.
                    unsafe { libc::kill(pid, libc::SIGKILL) };
                }
            }
        }
    }
}

// Spec scenario "Wrapper is killed" (and "Backend killed": the parent's death): the real
// `PR_SET_PDEATHSIG`. The backend runs under a shell, as it does under the wrapper; the test
// plays AppLoad on the socket, then kills the shell.
#[test]
fn when_the_wrapper_is_killed_the_backend_gets_sigterm_and_leaves_gadget() {
    let dir = Dir::new("wrapper-killed");
    let sock = dir.0.join("w.sock");
    let listener = listen(&sock);
    let pidfile = dir.0.join("backend.pid");
    let backend = Backend::command(&dir, Kind::Fake, 100, Some("5"), &sock);
    let mut sh = Command::new("/bin/sh");
    sh.arg("-c")
        .arg("\"$0\" \"$1\" & echo $! > \"$2\"; wait")
        .arg(backend.get_program())
        .arg(&sock)
        .arg(&pidfile)
        .stdin(Stdio::null());
    for (key, value) in backend.get_envs() {
        match value {
            Some(v) => sh.env(key, v),
            None => sh.env_remove(key),
        };
    }
    let mut wrapper = Wrapper {
        sh: sh.spawn().expect("start the shell"),
        pidfiles: vec![pidfile.clone(), dir.0.join("engine.pid")],
    };
    let fd = accept(&listener, Duration::from_secs(10)).expect("the backend connects");
    let mut ep = Endpoint::from_fd(fd);
    let backend_pid = pid_in(&pidfile);
    for command in [
        json!({"cmd": "openPlay"}),
        json!({"cmd": "setup"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        json!({"cmd": "move", "from": "e2", "to": "e4"}),
        json!({"cmd": "connectBoard"}),
    ] {
        ep.send(1, &command.to_string()).unwrap();
    }
    wait_role(&dir, "host");
    let engine = pid_in(&dir.0.join("engine.pid"));
    wrapper.sh.kill().unwrap();
    let _ = wrapper.sh.wait();
    // Nobody closes the socket: the kernel's SIGTERM is the only way the backend learns.
    wait_role(&dir, "gadget");
    wait_gone(backend_pid, "the backend");
    wait_gone(engine, "the engine");
    drop(ep);
}

// Spec scenario "Wrapper is killed": the parent is gone before the backend can ask for the
// signal. `PAPERCHESS_PARENT` says which parent the backend should have; a pid that is not it
// plays the part of a parent that died early (a test cannot make the real one die on cue).
#[test]
fn a_parent_that_is_gone_at_start_runs_the_exit_path_at_once() {
    let dir = Dir::new("parent-gone");
    let sock = dir.0.join("g.sock"); // nobody listens: the backend must not even try
    let mut cmd = Backend::command(&dir, Kind::Fake, 100, None, &sock);
    let mut child = cmd
        .env("PAPERCHESS_PARENT", "999999")
        .spawn()
        .expect("start the backend");
    let end = Instant::now() + Duration::from_secs(10);
    let code = loop {
        if let Some(status) = child.try_wait().unwrap() {
            break status.code();
        }
        assert!(Instant::now() < end, "the backend did not exit");
        std::thread::sleep(Duration::from_millis(20));
    };
    assert_eq!(code, Some(0));
    assert_eq!(role(&dir), "gadget");
}

// ---- the board, played from a file (tasks 8.4–8.6) ----
//
// The backend reads the board's reports from `PAPERCHESS_FAKE_BOARD` (a file the test appends
// hex lines to, see `FileOpener`) and records what it writes to the board in `<file>.out`.
// Chosen over an in-process test of the controller so that the real binary, its socket, its
// loop and its exit path are all exercised; the in-process tests of the controller are in
// `controller/tests.rs`.

use paperchess::board::position::{board_from_placement, encode_leds, encode_report};

const START_POSITION: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR";
const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR";
const AFTER_E5: &str = "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR";

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// The board reports `placement` `n` times.
fn board_shows(dir: &Dir, placement: &str, n: usize) {
    use std::io::Write;
    let report = hex(&encode_report(&board_from_placement(placement).unwrap()));
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.0.join("board.in"))
        .unwrap();
    for _ in 0..n {
        writeln!(file, "{report}").unwrap();
    }
}

fn board_line(dir: &Dir, line: &str) {
    use std::io::Write;
    let mut file = std::fs::OpenOptions::new()
        .append(true)
        .open(dir.0.join("board.in"))
        .unwrap();
    writeln!(file, "{line}").unwrap();
}

/// What the backend wrote to the board, one hex string per message.
fn board_written(dir: &Dir) -> Vec<String> {
    std::fs::read_to_string(dir.0.join("board.in.out"))
        .map(|t| t.lines().map(str::to_string).collect())
        .unwrap_or_default()
}

fn leds(squares: &[&str]) -> String {
    let squares: Vec<shakmaty::Square> = squares.iter().map(|s| s.parse().unwrap()).collect();
    hex(&encode_leds(&squares))
}

// Spec scenarios "Simple move on the board" (end to end), "Lights stay until the reply is
// played", "Old position with lights is not a mismatch", "Lights cleared on board change",
// "Board unplugged"
#[test]
fn a_game_on_the_board_from_the_first_move_to_the_cable_pulled() {
    let dir = Dir::new("board-flow");
    std::fs::write(dir.0.join("board.in"), "").unwrap();
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    new_game(&mut b, "white");
    let s = b.ask(json!({"cmd": "connectBoard"}));
    assert_eq!(s["notice"], "Connecting to the board…");
    board_shows(&dir, START_POSITION, 3);
    let s = b.until(|s| s["board"] == "connected");
    assert_eq!(s["status"], "Your move — on the board or on the screen.");
    assert_eq!(role(&dir), "host");
    // The user moves e2-e4 on the board: played, saved, answered by the engine.
    board_shows(&dir, AFTER_E4, 3);
    let s = b.until(|s| s["moves"].as_array().unwrap().len() == 2);
    assert_eq!(moves(&s), ["e4", "e5"]);
    assert_eq!(s["boardWait"], "makeMove");
    assert_eq!(s["status"], "Make Stockfish's move on the board");
    let written = board_written(&dir);
    assert_eq!(
        written[0],
        hex(&[0x21, 0x01, 0x00]),
        "the start message first"
    );
    assert_eq!(written.last().unwrap(), &leds(&["e7", "e5"]));
    // The board still shows the old position for a long time: no mismatch.
    board_shows(&dir, AFTER_E4, 30);
    let s = b.state();
    assert_eq!(s["boardWait"], "makeMove");
    assert_eq!(s["mismatchSquares"], json!([]));
    // The user makes the engine's move: the lights go out.
    board_shows(&dir, AFTER_E5, 3);
    let s = b.until(|s| s["boardWait"] == "none");
    assert_eq!(s["status"], "Your move — on the board or on the screen.");
    assert_eq!(board_written(&dir).last().unwrap(), &leds(&[]));
    // The game was saved after the board's move: a restart has it.
    // The cable is pulled: gadget, the text, and touch play still works.
    board_line(&dir, "ERR");
    let s = b.until(|s| s["board"] == "disconnected");
    assert_eq!(s["notice"], "Board is not connected. Touch play works.");
    assert_eq!(s["status"], "Your move");
    assert_eq!(role(&dir), "gadget");
    let s = play(&mut b, "g1", "f3");
    assert_eq!(moves(&s).len(), 3);
    assert_eq!(b.close(), 0);
    // The saved game comes back at the next start.
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    assert_eq!(moves(&b.state()).len(), 3);
}

// Spec scenario "Play with no board ever connected": the flows above run with no board file.
#[test]
fn with_no_board_the_state_says_so_and_nothing_is_written() {
    let dir = Dir::new("no-board");
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    let s = new_game(&mut b, "white");
    assert_eq!(s["board"], "disconnected");
    assert_eq!(s["boardWait"], "none");
    assert_eq!(s["status"], "Your move");
    assert_eq!(s["notice"], "");
    play(&mut b, "e2", "e4");
    let s = b.until(|s| s["moves"].as_array().unwrap().len() == 2);
    assert_eq!(s["notice"], "");
    assert!(board_written(&dir).is_empty());
}

#[test]
fn the_events_arrive_as_type_3_messages() {
    let dir = Dir::new("events");
    let mut b = Backend::start(&dir, Kind::Fake, 100, None);
    new_game(&mut b, "white");
    play(&mut b, "e2", "e4");
    // Read the raw stream until the engine's event shows.
    let end = Instant::now() + Duration::from_secs(10);
    let mut seen = Vec::new();
    while Instant::now() < end {
        match b.ep().recv() {
            Ok(Event::Message { kind: 3, contents }) => {
                seen.push(serde_json::from_str::<Value>(&contents).unwrap());
                break;
            }
            Ok(_) => {}
            Err(_) => break,
        }
    }
    assert_eq!(seen, [json!({"event": "engineMoved", "move": "e5"})]);
}

// ---- a running Lichess game (task 4.2) ----

/// saved-game: Closing the app during a Lichess game, through the real binary: the socket
/// closes, or SIGTERM arrives. The offline files stay as they were, the port goes to `gadget`,
/// the marker stays, and the engine was never started.
#[test]
fn closing_the_app_during_a_lichess_game() {
    for how in ["socket", "sigterm"] {
        let dir = Dir::new(&format!("lichess-close-{how}"));
        let data = dir.0.join("data");
        // An offline game with the engine's reply pending, saved by a first run.
        let mut b = Backend::start(&dir, Kind::Fake, 100, Some("30"));
        new_game(&mut b, "white");
        play(&mut b, "e2", "e4");
        assert_eq!(b.close(), 0);
        let files = |name: &str| {
            let p = data.join(name);
            p.exists().then(|| {
                (
                    std::fs::read(&p).unwrap(),
                    std::fs::metadata(&p).unwrap().modified().unwrap(),
                )
            })
        };
        let (save, prev) = (files("save"), files("save.prev"));
        assert!(save.is_some());
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        std::fs::write(
            data.join("lichess.json"),
            format!(
                r#"{{"version":1,"phase":"game","gameId":"abcd1234","time":10,"increment":0,"rated":false,"startedAt":{now},"lockedFor":0,"seenAt":{now}}}"#
            ),
        )
        .unwrap();
        // A token, so that the game is looked for (no token would open the sign-in screen).
        paperchess::lichess::token::save(
            &data,
            &paperchess::lichess::client::Token::new("lip_abcdefghijklmnop").unwrap(),
            now + 1_000_000,
        )
        .unwrap();
        let _ = std::fs::remove_file(dir.0.join("engine.pid"));
        let mut b = Backend::start(&dir, Kind::Fake, 100, Some("30"));
        let s = b.state();
        assert_eq!(s["screen"], "game", "{how}");
        assert_eq!(role(&dir), "gadget", "{how}");
        // the port is left in host by a crash of the last run: write it again, then close
        std::fs::write(dir.0.join("role"), "host").unwrap();
        let code = if how == "socket" {
            b.close()
        } else {
            // SAFETY: a signal to the child process of this test.
            unsafe { libc::kill(b.child.id() as i32, libc::SIGTERM) };
            b.wait_exit()
        };
        assert_eq!(code, 0, "{how}");
        wait_role(&dir, "gadget");
        assert_eq!(files("save"), save, "{how}: save is untouched");
        assert_eq!(files("save.prev"), prev, "{how}: save.prev is untouched");
        let marker = std::fs::read_to_string(data.join("lichess.json")).unwrap();
        assert!(marker.contains("abcd1234"), "{how}: the marker stays");
        assert!(
            !dir.0.join("engine.pid").exists(),
            "{how}: no engine was started"
        );
    }
}
