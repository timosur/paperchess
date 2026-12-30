//! Sign-in end to end against the fake Lichess (`/oauth`, `/api/token` with PKCE, `/api/account`),
//! the token file and its loader (task 3.3).

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;
use std::sync::mpsc::channel;
use std::time::Duration;

use fake_lichess::{FakeLichess, Reply, Step};
use paperchess::lichess::auth::{AuthEvent, Listener, Params};
use paperchess::lichess::client::{Base, Client, Token};
use paperchess::lichess::oauth::Session;
use paperchess::lichess::token::{self, Loaded, SignInError};
use paperchess::lichess::LichessTimings;

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("pc-token-it-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&p);
        fs::create_dir_all(&p).expect("dir");
        Dir(p)
    }

    fn file(&self) -> PathBuf {
        self.0.join(token::FILE)
    }

    fn mode(&self) -> u32 {
        fs::metadata(self.file())
            .expect("meta")
            .permissions()
            .mode()
            & 0o777
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn client(fake: &FakeLichess) -> Client {
    Client::new(
        Base::parse(&fake.url()).expect("base"),
        LichessTimings {
            request_timeout: Duration::from_secs(5),
            ..LichessTimings::default()
        },
    )
}

fn http_get(addr: (&str, u16), target: &str) -> (u16, Vec<(String, String)>, String) {
    let mut s = TcpStream::connect(addr).expect("connect");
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
        .expect("status line")
        .split(' ')
        .nth(1)
        .expect("status")
        .parse()
        .expect("number");
    let headers = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    (status, headers, body.to_string())
}

/// The whole browser side: open the short address, follow the redirect to the fake `/oauth`, and
/// deliver the callback to the listener. Returns the callback event.
fn browse(
    fake: &FakeLichess,
    listener: &Listener,
    events: &std::sync::mpsc::Receiver<AuthEvent>,
) -> AuthEvent {
    let port = listener.port();
    let (status, headers, _) = http_get(
        ("127.0.0.1", port),
        listener
            .lan_url()
            .split_once(&format!(":{port}"))
            .expect("url")
            .1,
    );
    assert_eq!(status, 302);
    assert_eq!(
        events.recv_timeout(Duration::from_secs(3)).expect("event"),
        AuthEvent::Reached
    );
    let location = headers
        .iter()
        .find(|(k, _)| k == "Location")
        .map(|(_, v)| v.clone())
        .expect("Location");
    let target = location
        .strip_prefix(&fake.url())
        .expect("the authorize page is the fake");
    let (status, _, body) = http_get(("127.0.0.1", fake.port()), target);
    assert_eq!(status, 200);
    let page: serde_json::Value = serde_json::from_str(&body).expect("json");
    let redirect = page["redirect_uri"].as_str().expect("redirect_uri");
    assert_eq!(redirect, format!("http://127.0.0.1:{port}/callback"));
    let callback = format!(
        "/callback?code={}&state={}",
        page["code"].as_str().expect("code"),
        page["state"].as_str().expect("state")
    );
    let (status, _, _) = http_get(("127.0.0.1", port), &callback);
    assert_eq!(status, 200);
    events
        .recv_timeout(Duration::from_secs(3))
        .expect("callback event")
}

struct Rig {
    fake: FakeLichess,
    listener: Listener,
    session: Session,
    events: std::sync::mpsc::Receiver<AuthEvent>,
}

fn rig() -> Rig {
    let fake = FakeLichess::start();
    let session = Session::new().expect("session");
    let (tx, events) = channel();
    let listener = Listener::start(
        Params {
            bind: "0.0.0.0:0".into(),
            lan_ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            origin: fake.url(),
            timings: LichessTimings::default(),
        },
        &session,
        move |e| {
            let _ = tx.send(e);
        },
    )
    .expect("listener");
    Rig {
        fake,
        listener,
        session,
        events,
    }
}

fn callback(r: &Rig) -> (String, String) {
    match browse(&r.fake, &r.listener, &r.events) {
        AuthEvent::Callback { code, redirect_uri } => (code.expose().to_string(), redirect_uri),
        other => panic!("{other:?}"),
    }
}

#[test]
fn successful_sign_in() {
    let r = rig();
    r.fake.on(
        "GET",
        "/api/account",
        Reply::json("{\"id\":\"alice\",\"username\":\"Alice\"}"),
    );
    let dir = Dir::new("ok");
    let (code, redirect_uri) = callback(&r);
    let done = token::complete(
        &client(&r.fake),
        &dir.0,
        &code,
        r.session.verifier(),
        &redirect_uri,
        1_000,
    )
    .expect("signed in");
    assert_eq!(done.name.as_deref(), Some("Alice"));
    assert_eq!(
        token::signed_in_text(done.name.as_deref()),
        "Signed in as Alice"
    );
    assert_eq!(dir.mode(), 0o600);
    assert_eq!(done.expires, 1_000 + 31_536_000);
    // The file loads as the same token.
    match token::load(&dir.0) {
        Loaded::SignedIn(s) => {
            assert_eq!(s.token.expose(), "lip_fake0123456789");
            assert_eq!(s.expires, done.expires);
        }
        other => panic!("{other:?}"),
    }
    // The token request carried the pinned redirect_uri, the code, the verifier, and no token.
    let sent = &r.fake.requests_for("/api/token")[0];
    assert_eq!(
        sent.param("redirect_uri").as_deref(),
        Some(redirect_uri.as_str())
    );
    assert_eq!(
        sent.param("grant_type").as_deref(),
        Some("authorization_code")
    );
    assert_eq!(sent.param("client_id").as_deref(), Some("paperchess"));
    assert_eq!(
        sent.param("code_verifier").as_deref(),
        Some(r.session.verifier())
    );
    assert_eq!(sent.header("authorization"), None);
    // The account request carried the token.
    assert_eq!(
        r.fake.requests_for("/api/account")[0].header("authorization"),
        Some("Bearer lip_fake0123456789")
    );
    // The authorize request carried the exact scopes.
    let oauth = &r.fake.requests_for("/oauth")[0];
    assert_eq!(
        oauth.param("scope").as_deref(),
        Some("board:play puzzle:read")
    );
}

#[test]
fn pkce_is_verified_by_the_fake_server() {
    let r = rig();
    let dir = Dir::new("pkce");
    let (code, redirect_uri) = callback(&r);
    // A verifier that is not the session's: the fake refuses.
    let wrong = Session::new().expect("another session");
    let err = token::complete(
        &client(&r.fake),
        &dir.0,
        &code,
        wrong.verifier(),
        &redirect_uri,
        0,
    )
    .expect_err("refused");
    assert_eq!(err, SignInError::Refused);
    assert!(!dir.file().exists());
    // The same attempt with the right verifier works (a fresh code: a code is used once).
    let r2 = rig();
    let (code, redirect_uri) = callback(&r2);
    token::complete(
        &client(&r2.fake),
        &dir.0,
        &code,
        r2.session.verifier(),
        &redirect_uri,
        0,
    )
    .expect("the session's own verifier");
    assert!(dir.file().exists());
}

#[test]
fn a_wrong_redirect_uri_is_refused_by_the_fake_server() {
    let r = rig();
    let dir = Dir::new("redirect");
    let (code, _) = callback(&r);
    let err = token::complete(
        &client(&r.fake),
        &dir.0,
        &code,
        r.session.verifier(),
        "http://127.0.0.1:1/callback",
        0,
    )
    .expect_err("refused");
    assert_eq!(err, SignInError::Refused);
    assert!(!dir.file().exists());
}

#[test]
fn the_exchange_fails() {
    for (reply, want, text) in [
        (
            Reply::status(400),
            SignInError::Refused,
            "Lichess refused the sign-in. Start again.",
        ),
        (
            Reply::status(401),
            SignInError::Refused,
            "Lichess refused the sign-in. Start again.",
        ),
        (
            Reply::json("not json"),
            SignInError::Refused,
            "Lichess refused the sign-in. Start again.",
        ),
        (
            Reply::json("{\"token_type\":\"Mac\",\"access_token\":\"abc\"}"),
            SignInError::Refused,
            "Lichess refused the sign-in. Start again.",
        ),
        (
            Reply::json("{\"token_type\":\"Bearer\",\"access_token\":\"has space\"}"),
            SignInError::Refused,
            "Lichess refused the sign-in. Start again.",
        ),
        (
            Reply::json(&format!(
                "{{\"token_type\":\"Bearer\",\"access_token\":\"{}\"}}",
                "a".repeat(1025)
            )),
            SignInError::Refused,
            "Lichess refused the sign-in. Start again.",
        ),
        (
            Reply::status(500),
            SignInError::Unreachable,
            "Could not reach Lichess. Check the Wi-Fi and try again.",
        ),
        (
            Reply::too_many(60),
            SignInError::Unreachable,
            "Could not reach Lichess. Check the Wi-Fi and try again.",
        ),
        (
            Reply::stream(vec![Step::DropMidLine("{\"token".into())]),
            SignInError::Unreachable,
            "Could not reach Lichess. Check the Wi-Fi and try again.",
        ),
    ] {
        let fake = FakeLichess::start();
        fake.on("POST", "/api/token", reply);
        let dir = Dir::new("fail");
        let err = token::complete(
            &client(&fake),
            &dir.0,
            "code",
            "verifier",
            "http://127.0.0.1:1/callback",
            0,
        )
        .expect_err("fails");
        assert_eq!(err, want);
        assert_eq!(err.text(), text);
        assert!(
            !dir.file().exists(),
            "no token file after a failed exchange"
        );
    }
    // No connection at all.
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        l.local_addr().expect("addr").port()
    };
    let c = Client::new(
        Base::parse(&format!("http://127.0.0.1:{port}")).expect("base"),
        LichessTimings::default(),
    );
    let dir = Dir::new("noconn");
    assert_eq!(
        token::complete(&c, &dir.0, "c", "v", "http://127.0.0.1:1/callback", 0).expect_err("fails"),
        SignInError::Unreachable
    );
    assert!(!dir.file().exists());
}

#[test]
fn the_name_cannot_be_fetched() {
    let dir = Dir::new("noname");
    for account in [
        Reply::status(500),
        Reply::status(401),
        Reply::json("nope"),
        Reply::json("{\"username\":\"<b>x</b>\"}"),
    ] {
        let r = rig();
        r.fake.on("GET", "/api/account", account);
        let (code, redirect_uri) = callback(&r);
        let done = token::complete(
            &client(&r.fake),
            &dir.0,
            &code,
            r.session.verifier(),
            &redirect_uri,
            0,
        )
        .expect("still signed in");
        assert_eq!(done.name, None);
        assert_eq!(token::signed_in_text(done.name.as_deref()), "Signed in.");
        assert!(dir.file().exists(), "the token file is written");
    }
    // No /api/account route at all (the fake answers 404): the same.
    let r = rig();
    let (code, redirect_uri) = callback(&r);
    let done = token::complete(
        &client(&r.fake),
        &dir.0,
        &code,
        r.session.verifier(),
        &redirect_uri,
        0,
    )
    .expect("signed in");
    assert_eq!(done.name, None);
}

#[test]
fn a_token_file_with_wide_permissions() {
    let dir = Dir::new("wide");
    let t = Token::new("lip_wide").expect("token");
    token::save(&dir.0, &t, 99).expect("save");
    for mode in [0o644, 0o640, 0o666, 0o604] {
        fs::set_permissions(dir.file(), fs::Permissions::from_mode(mode)).expect("chmod");
        match token::load(&dir.0) {
            Loaded::SignedIn(s) => assert_eq!(s.token.expose(), "lip_wide"),
            other => panic!("{mode:o}: {other:?}"),
        }
        assert_eq!(dir.mode(), 0o600, "fixed from {mode:o}");
    }
}

#[test]
fn a_damaged_token_file() {
    let dir = Dir::new("damaged");
    let good = "{\"version\":1,\"token\":\"lip_ok\",\"expires\":5}";
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("truncated", good.as_bytes()[..20].to_vec()),
        ("not JSON", b"lip_plain_token".to_vec()),
        ("empty", Vec::new()),
        (
            "over 4 KiB",
            format!(
                "{{\"version\":1,\"token\":\"lip_ok\",\"expires\":5,\"pad\":\"{}\"}}",
                "x".repeat(5000)
            )
            .into_bytes(),
        ),
        (
            "forbidden character",
            b"{\"version\":1,\"token\":\"lip ok\",\"expires\":5}".to_vec(),
        ),
        (
            "newline in the token",
            b"{\"version\":1,\"token\":\"lip\\nok\",\"expires\":5}".to_vec(),
        ),
        (
            "empty token",
            b"{\"version\":1,\"token\":\"\",\"expires\":5}".to_vec(),
        ),
        (
            "a 1025-character token",
            format!(
                "{{\"version\":1,\"token\":\"{}\",\"expires\":5}}",
                "a".repeat(1025)
            )
            .into_bytes(),
        ),
        (
            "unknown field",
            b"{\"version\":1,\"token\":\"lip_ok\",\"expires\":5,\"x\":1}".to_vec(),
        ),
        (
            "expires of the wrong type",
            b"{\"version\":1,\"token\":\"lip_ok\",\"expires\":\"soon\"}".to_vec(),
        ),
        ("invalid UTF-8", vec![0xff, 0xfe, 0x00]),
    ];
    for (what, bytes) in cases {
        fs::write(dir.file(), &bytes).expect("write");
        assert!(matches!(token::load(&dir.0), Loaded::Damaged), "{what}");
        assert!(!dir.file().exists(), "{what}: the file is deleted");
        assert!(
            matches!(token::load(&dir.0), Loaded::SignedOut),
            "{what}: signed out afterwards"
        );
    }
    // A symbolic link is not a token file.
    let target = dir.0.join("elsewhere");
    fs::write(&target, good).expect("write");
    std::os::unix::fs::symlink(&target, dir.file()).expect("symlink");
    assert!(matches!(token::load(&dir.0), Loaded::Damaged));
    // The good one loads.
    fs::write(dir.file(), good).expect("write");
    fs::set_permissions(dir.file(), fs::Permissions::from_mode(0o600)).expect("chmod");
    assert!(matches!(token::load(&dir.0), Loaded::SignedIn(_)));
}

/// A file that cannot be judged is kept and the user is not signed in: a transient error must
/// not cost the user the sign-in.
#[test]
fn a_file_that_cannot_be_read_is_kept() {
    let dir = Dir::new("unreadable");
    let kept = |what: &str| {
        assert!(
            matches!(token::load(&dir.0), Loaded::Unreadable),
            "{what}: unreadable"
        );
        assert!(
            fs::symlink_metadata(dir.file()).is_ok(),
            "{what}: the file is still there"
        );
    };
    // A newer version of the file.
    let v2 = b"{\"version\":2,\"token\":\"lip_ok\",\"expires\":5,\"more\":{}}";
    fs::write(dir.file(), v2).expect("write");
    kept("version 2");
    assert_eq!(
        fs::read(dir.file()).expect("read"),
        v2.to_vec(),
        "untouched"
    );
    fs::remove_file(dir.file()).expect("rm");

    // No permission to read it (as root a mode 000 file can be read: then there is no error to see).
    fs::write(
        dir.file(),
        "{\"version\":1,\"token\":\"lip_ok\",\"expires\":5}",
    )
    .expect("write");
    fs::set_permissions(dir.file(), fs::Permissions::from_mode(0o000)).expect("chmod");
    // SAFETY: `geteuid` has no preconditions.
    if unsafe { libc::geteuid() } != 0 {
        kept("mode 000");
    } else {
        eprintln!("skipped the mode 000 check: running as root");
    }
    fs::remove_file(dir.file()).expect("rm");

    // A FIFO: opening it must not wait for a writer, and it is not a token file.
    let c = std::ffi::CString::new(dir.file().to_str().expect("utf-8")).expect("cstring");
    // SAFETY: `c` is a valid NUL-terminated path.
    assert_eq!(unsafe { libc::mkfifo(c.as_ptr(), 0o600) }, 0);
    let started = std::time::Instant::now();
    kept("a FIFO");
    assert!(
        started.elapsed() < Duration::from_secs(2),
        "load did not hang"
    );
    fs::remove_file(dir.file()).expect("rm");

    // A directory in its place.
    fs::create_dir(dir.file()).expect("dir");
    kept("a directory");
}

#[test]
fn the_expiry_check_and_delete() {
    let dir = Dir::new("expiry");
    let t = Token::new("lip_e").expect("token");
    token::save(&dir.0, &t, 100).expect("save");
    let Loaded::SignedIn(s) = token::load(&dir.0) else {
        panic!("signed in")
    };
    assert!(!token::is_expired(&s, 99));
    assert!(token::is_expired(&s, 100));
    token::delete(&dir.0).expect("delete");
    token::delete(&dir.0).expect("delete again");
    assert!(matches!(token::load(&dir.0), Loaded::SignedOut));
}

#[test]
fn a_slow_name_request_does_not_hold_the_sign_in_up() {
    let dir = Dir::new("slowname");
    let r = rig();
    r.fake.on(
        "GET",
        "/api/account",
        Reply::json("{\"username\":\"Alice\"}").delay_head(Duration::from_secs(8)),
    );
    let (code, redirect_uri) = callback(&r);
    let started = std::time::Instant::now();
    let done = token::complete(
        &Client::new(
            Base::parse(&r.fake.url()).expect("base"),
            LichessTimings {
                request_timeout: Duration::from_secs(20),
                ..LichessTimings::default()
            },
        ),
        &dir.0,
        &code,
        r.session.verifier(),
        &redirect_uri,
        0,
    )
    .expect("signed in");
    assert!(
        started.elapsed() < Duration::from_secs(6),
        "took {:?}",
        started.elapsed()
    );
    assert_eq!(done.name, None);
    assert_eq!(token::signed_in_text(done.name.as_deref()), "Signed in.");
    assert!(dir.file().exists());
}
