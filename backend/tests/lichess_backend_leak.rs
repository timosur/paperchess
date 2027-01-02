//! `lichess-auth: The token never leaks`, on the real backend: the binary runs with a canary token
//! file, opens the Lichess menu and signs out while the fake Lichess answers 401, 429, 500 and a
//! dropped connection with the canary in every body. Its standard error and every file in the data
//! directory (the token file aside) must not hold the canary.

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::ffi::CString;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::path::Path;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use fake_lichess::{FakeLichess, Reply, Step};
use paperchess::appload::{Endpoint, Event};
use serde_json::{json, Value};

const TOKEN: &str = "lip_CANARY123";

fn listen(path: &Path) -> OwnedFd {
    let cpath = CString::new(path.to_str().expect("utf-8")).expect("c string");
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
        let a = &addr as *const libc::sockaddr_un as *const libc::sockaddr;
        assert_eq!(libc::bind(fd.as_raw_fd(), a, len), 0);
        assert_eq!(libc::listen(fd.as_raw_fd(), 1), 0);
        fd
    }
}

fn accept(listener: &OwnedFd) -> OwnedFd {
    let mut p = libc::pollfd {
        fd: listener.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd; `accept4` gets no address buffers.
    unsafe {
        assert!(libc::poll(&mut p, 1, 10_000) > 0, "the backend connects");
        let raw = libc::accept4(
            listener.as_raw_fd(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            libc::SOCK_CLOEXEC,
        );
        assert!(raw >= 0);
        OwnedFd::from_raw_fd(raw)
    }
}

struct Session {
    ep: Endpoint,
    raw: i32,
    last: Value,
}

impl Session {
    fn packet(&self, bytes: &[u8]) {
        // SAFETY: `bytes` is valid for its length; `raw` is the open socket of `ep`.
        let n = unsafe {
            libc::send(
                self.raw,
                bytes.as_ptr().cast(),
                bytes.len(),
                libc::MSG_NOSIGNAL,
            )
        };
        assert_eq!(n, bytes.len() as isize);
    }

    fn send(&self, command: Value) {
        let text = command.to_string();
        let mut header = 1i32.to_ne_bytes().to_vec();
        header.extend_from_slice(&(text.len() as i32).to_ne_bytes());
        self.packet(&header);
        self.packet(text.as_bytes());
    }

    /// Read states until `done` holds.
    fn until(&mut self, what: &str, done: impl Fn(&Value) -> bool) -> Value {
        if done(&self.last) {
            return self.last.clone();
        }
        let end = Instant::now() + Duration::from_secs(10);
        loop {
            let left = end.saturating_duration_since(Instant::now());
            assert!(
                self.ep.wait_readable(left).expect("wait"),
                "timed out waiting for {what}: {}",
                self.last
            );
            if let Event::Message { kind: 2, contents } = self.ep.recv().expect("recv") {
                self.last = serde_json::from_str(&contents).expect("state");
                if done(&self.last) {
                    return self.last.clone();
                }
            }
        }
    }
}

/// One run: the fake answers as set up; the backend starts with the token file, opens the menu,
/// signs out if it can. Returns what the backend wrote to standard error.
fn run(tag: &str, fake: &FakeLichess, expect_expired: bool) -> String {
    let dir = std::env::temp_dir().join(format!("pc-bleak-{}-{tag}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let data = dir.join("data");
    std::fs::create_dir_all(&data).expect("dirs");
    std::fs::write(
        data.join("lichess-token"),
        format!("{{\"version\":1,\"token\":\"{TOKEN}\",\"expires\":99999999999}}"),
    )
    .expect("token");
    std::fs::write(data.join("save"), "{\"version\":1}").expect("save");
    let sock = dir.join("s.sock");
    let listener = listen(&sock);
    let mut child = Command::new(env!("CARGO_BIN_EXE_paperchess"))
        .arg(&sock)
        .env("PAPERCHESS_DATA_DIR", &data)
        .env("PAPERCHESS_USB_ROLE", dir.join("no-role"))
        .env("PAPERCHESS_USB_SYSFS", dir.join("sys"))
        .env("PAPERCHESS_USB_DEVFS", dir.join("dev"))
        .env("PAPERCHESS_ENGINE", "/nonexistent/engine")
        .env("PAPERCHESS_LICHESS_URL", fake.url())
        .env_remove("PAPERCHESS_PARENT")
        .env_remove("PAPERCHESS_FAKE_BOARD")
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("start the backend");
    let fd = accept(&listener);
    let raw = fd.as_raw_fd();
    let mut s = Session {
        ep: Endpoint::from_fd(fd),
        raw,
        last: Value::Null,
    };
    s.send(json!({"cmd": "state"}));
    s.until("the first state", |v| v["screen"] == "menu");
    // Home → Play → New game → Sign in to Lichess.
    s.send(json!({"cmd": "openPlay"}));
    s.send(json!({"cmd": "setup"}));
    s.until("New game", |v| v["screen"] == "setup");
    // Choosing Lichess on New game makes the one name request; sign-out also lives there.
    s.send(json!({"cmd": "lichess"}));
    s.until("New game with Lichess chosen", |v| {
        v["screen"] == "setup" && v["setupLichess"] == true
    });
    // The name request has been answered (or has failed) once the net is gone or the account
    // changed; a short look at the fake tells.
    let end = Instant::now() + Duration::from_secs(10);
    while fake.requests_for("/api/account").is_empty() {
        assert!(Instant::now() < end, "no name request");
        std::thread::sleep(Duration::from_millis(10));
    }
    if expect_expired {
        s.until("expiry", |v| v["lichess"]["account"] == "expired");
    } else {
        // Wait for the answer to the name request to be handled (any status text or a name).
        std::thread::sleep(Duration::from_millis(500));
        s.send(json!({"cmd": "signOut"}));
        // `signOut` lives on New game; the sign-in screen is left first.
        s.until("signed out", |v| {
            v["lichess"]["account"] == "out"
                && v["lichess"]["status"]
                    .as_str()
                    .is_some_and(|t| !t.is_empty())
        });
        // After a `429` nothing is sent for a minute, the revoke request included.
        let revokes = fake.requests_for("/api/token").len();
        assert_eq!(revokes, usize::from(!tag.starts_with("429")), "{tag}");
        assert!(!data.join("lichess-token").exists());
    }
    drop(s);
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        if child.try_wait().expect("wait").is_some() {
            break;
        }
        assert!(Instant::now() < end, "the backend did not exit");
        std::thread::sleep(Duration::from_millis(20));
    }
    let mut stderr = String::new();
    std::io::Read::read_to_string(&mut child.stderr.take().expect("stderr"), &mut stderr)
        .expect("read stderr");
    for entry in std::fs::read_dir(&data).expect("data").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        if name == "lichess-token" {
            continue;
        }
        let text =
            String::from_utf8_lossy(&std::fs::read(entry.path()).unwrap_or_default()).into_owned();
        assert!(!text.contains("CANARY"), "{tag}: {name} holds the canary");
    }
    let _ = std::fs::remove_dir_all(&dir);
    stderr
}

fn body() -> Vec<u8> {
    format!("{{\"error\":\"{TOKEN} CANARY\"}}").into_bytes()
}

#[test]
fn the_token_never_leaks_from_the_backend() {
    type Answer = fn() -> Reply;
    let cases: [(&str, Answer, Answer, bool); 5] = [
        (
            "401-on-revoke",
            || Reply::json("{\"username\":\"Alice\"}"),
            || Reply::status(401).body(body()),
            false,
        ),
        (
            "500",
            || Reply::status(500).body(body()),
            || Reply::status(500).body(body()),
            false,
        ),
        (
            "429",
            || Reply::too_many(1).body(body()),
            || Reply::status(500).body(body()),
            false,
        ),
        (
            "dropped",
            || Reply::stream(vec![Step::DropMidLine(format!("{{\"username\":\"{TOKEN}"))]),
            || {
                Reply::stream(vec![Step::DropMidLine(format!(
                    "{{\"access_token\":\"{TOKEN}"
                ))])
            },
            false,
        ),
        (
            "401-on-name",
            || Reply::status(401).body(body()),
            || Reply::status(401).body(body()),
            true,
        ),
    ];
    for (tag, account, revoke, expired) in cases {
        let fake = FakeLichess::start();
        fake.on("GET", "/api/account", account());
        fake.on("DELETE", "/api/token", revoke());
        let stderr = run(tag, &fake, expired);
        assert!(
            !stderr.contains("CANARY"),
            "{tag}: the canary is in stderr:\n{stderr}"
        );
        assert!(
            !stderr.contains(TOKEN),
            "{tag}: the token is in stderr:\n{stderr}"
        );
    }
}
