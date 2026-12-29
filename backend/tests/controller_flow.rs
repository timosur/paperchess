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
    fn start(dir: &Dir, kind: Kind, movetime_ms: u64, delay: Option<&str>) -> Backend {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let sock = dir.0.join(format!("s{n}.sock"));
        let listener = listen(&sock);
        let mut cmd = Command::new(env!("CARGO_BIN_EXE_paperchess"));
        cmd.arg(&sock)
            .env("PAPERCHESS_DATA_DIR", dir.0.join("data"))
            .env("PAPERCHESS_MOVETIME_MS", movetime_ms.to_string())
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
        if let Some(d) = delay {
            cmd.env("FAKE_ENGINE_DELAY", d);
        }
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
    b.ask(json!({"cmd": "newGame", "colour": colour, "strength": 11}))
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
