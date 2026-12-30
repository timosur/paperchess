//! The Lichess menu, the sign-in screen, sign-out and expiry through the controller, against the
//! fake Lichess (`lichess-auth` scenarios of tasks 3.4 and 3.6).

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::fs;
use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpStream};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use fake_lichess::{FakeLichess, Reply};
use paperchess::controller::{Controller, Settings};
use paperchess::lichess::client::Token;
use paperchess::lichess::flow::SignInSettings;
use paperchess::lichess::token;
use serde_json::{json, Value};

struct Rig {
    dir: PathBuf,
    fake: FakeLichess,
}

impl Rig {
    fn new(tag: &str) -> Rig {
        let dir = std::env::temp_dir().join(format!("pc-screens-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).expect("dir");
        Rig {
            dir,
            fake: FakeLichess::start(),
        }
    }

    fn settings(&self) -> Settings {
        let mut s = Settings::from_env();
        s.data_dir = self.dir.clone();
        s.engine_path = PathBuf::from("/nonexistent/engine");
        s.role_available = false;
        s.role_path = self.dir.join("no-role");
        s.lichess_url = self.fake.url();
        s.sign_in = SignInSettings {
            bind: "127.0.0.1:0".into(),
            lan_ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        };
        s
    }

    fn start(&self) -> Controller {
        Controller::new(self.settings())
    }

    fn sign_in_file(&self, secret: &str, expires: u64) {
        token::save(&self.dir, &Token::new(secret).expect("token"), expires).expect("save");
    }

    fn file(&self) -> PathBuf {
        self.dir.join(token::FILE)
    }
}

impl Drop for Rig {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

fn far_future() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("time")
        .as_secs()
        + 1_000_000
}

fn send(c: &mut Controller, command: Value) {
    c.handle_command(&command.to_string());
}

/// Run the loop's network step until `done` holds for the state.
fn until(c: &mut Controller, what: &str, done: impl Fn(&Value) -> bool) -> Value {
    let end = Instant::now() + Duration::from_secs(10);
    loop {
        drop(c.poll_net());
        let state = c.state();
        if done(&state) {
            return state;
        }
        assert!(
            Instant::now() < end,
            "timed out waiting for {what}: {state}"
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

fn lichess(state: &Value) -> &Value {
    &state["lichess"]
}

/// lichess-auth: Sign-out with a connection
#[test]
fn sign_out_with_a_connection() {
    let rig = Rig::new("out-ok");
    rig.sign_in_file("lip_OLD", far_future());
    rig.fake.on(
        "GET",
        "/api/account",
        Reply::json("{\"username\":\"Alice\"}"),
    );
    rig.fake.on("DELETE", "/api/token", Reply::status(204));
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    let state = until(&mut c, "the name", |s| lichess(s)["name"] == "Alice");
    assert_eq!(state["screen"], "lichessMenu");
    assert_eq!(lichess(&state)["text"], "Signed in as Alice");

    send(&mut c, json!({"cmd": "signOut"}));
    assert!(!rig.file().exists(), "the file goes at once");
    let state = until(&mut c, "the answer", |s| {
        lichess(s)["status"] == "Signed out."
    });
    assert_eq!(lichess(&state)["account"], "out");
    assert!(!rig.file().exists());
    let sent = &rig.fake.requests_for("/api/token");
    assert_eq!(sent.len(), 1);
    assert_eq!(sent[0].method, "DELETE");
    assert_eq!(sent[0].header("authorization"), Some("Bearer lip_OLD"));
    // Nothing stays on: the handle is gone with its threads.
    assert!(c.net().is_none());
    c.shutdown();
}

/// lichess-auth: Sign-out without a connection (a server error, and no server at all)
#[test]
fn sign_out_without_a_connection() {
    const TEXT: &str = "Signed out on this tablet. Lichess could not be reached to revoke the token: revoke it at lichess.org/account/oauth/token.";
    for (tag, dead_server) in [("out-500", false), ("out-down", true)] {
        let rig = Rig::new(tag);
        rig.sign_in_file("lip_OLD", far_future());
        rig.fake.on(
            "GET",
            "/api/account",
            Reply::json("{\"username\":\"Alice\"}"),
        );
        rig.fake.on("DELETE", "/api/token", Reply::status(500));
        let mut settings = rig.settings();
        if dead_server {
            // A port nobody listens on.
            let port = {
                let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
                l.local_addr().expect("addr").port()
            };
            settings.lichess_url = format!("http://127.0.0.1:{port}");
        }
        let mut c = Controller::new(settings);
        send(&mut c, json!({"cmd": "lichess"}));
        until(&mut c, "the menu", |s| s["screen"] == "lichessMenu");
        if !dead_server {
            until(&mut c, "the name", |s| lichess(s)["name"] == "Alice");
        } else {
            until(&mut c, "the failed name", |s| {
                lichess(s)["status"] == "No connection to Lichess."
            });
        }
        send(&mut c, json!({"cmd": "signOut"}));
        let state = until(&mut c, "the text", |s| lichess(s)["status"] == TEXT);
        assert_eq!(lichess(&state)["account"], "out");
        assert!(!rig.file().exists(), "{tag}: the file is deleted anyway");
        assert!(c.net().is_none(), "{tag}");
        c.shutdown();
    }
}

/// lichess-auth: A token file that cannot be deleted keeps the account and revokes nothing.
#[test]
fn sign_out_with_an_undeletable_token_file_changes_nothing() {
    let rig = Rig::new("out-undeletable");
    rig.sign_in_file("lip_OLD", far_future());
    rig.fake.on(
        "GET",
        "/api/account",
        Reply::json("{\"username\":\"Alice\"}"),
    );
    rig.fake.on("DELETE", "/api/token", Reply::status(204));
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    until(&mut c, "the name", |s| lichess(s)["name"] == "Alice");
    // A directory where the file was: removing it as a file fails.
    fs::remove_file(rig.file()).expect("remove");
    fs::create_dir(rig.file()).expect("dir in its place");

    send(&mut c, json!({"cmd": "signOut"}));
    let state = until(&mut c, "the failure text", |s| {
        lichess(s)["status"] == "Could not sign out. Try again."
    });
    assert_eq!(lichess(&state)["account"], "in");
    assert_eq!(lichess(&state)["name"], "Alice");
    std::thread::sleep(Duration::from_millis(500));
    assert!(rig.fake.requests_for("/api/token").is_empty());
    c.shutdown();
}

/// lichess-auth: The token expired — the same text, and not one request.
#[test]
fn the_token_expired() {
    let rig = Rig::new("expired");
    rig.sign_in_file("lip_OLD", 1);
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    let state = c.state();
    assert_eq!(state["screen"], "lichessMenu");
    assert_eq!(lichess(&state)["account"], "expired");
    assert_eq!(
        lichess(&state)["text"],
        "Your Lichess sign-in is no longer valid."
    );
    assert!(rig.file().exists(), "the file stays");
    assert_eq!(c.net_created(), 0);
    assert!(rig.fake.requests().is_empty());
    // `Sign in again` is the sign-in; the file is only replaced by a new one.
    send(&mut c, json!({"cmd": "signIn"}));
    assert_eq!(c.state()["screen"], "signIn");
    send(&mut c, json!({"cmd": "signInCancel"}));
    assert!(rig.file().exists());
    c.shutdown();
}

/// A `401` from Lichess: the sign-in is no longer valid, the file stays.
#[test]
fn a_401_expires_the_sign_in_and_keeps_the_file() {
    let rig = Rig::new("401");
    rig.sign_in_file("lip_OLD", far_future());
    rig.fake.on("GET", "/api/account", Reply::status(401));
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    let state = until(&mut c, "expiry", |s| lichess(s)["account"] == "expired");
    assert_eq!(
        lichess(&state)["text"],
        "Your Lichess sign-in is no longer valid."
    );
    assert!(rig.file().exists());
    c.shutdown();
}

/// lichess-auth: The menu alone opens nothing (signed out)
#[test]
fn the_signed_out_menu_opens_nothing() {
    let rig = Rig::new("menu");
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    let state = c.state();
    assert_eq!(state["screen"], "lichessMenu");
    assert_eq!(lichess(&state)["account"], "out");
    assert_eq!(
        lichess(&state)["text"],
        "Sign in to play on Lichess. Offline play does not need an account."
    );
    assert_eq!(c.net_created(), 0);
    assert!(rig.fake.requests().is_empty());
    // `lichessBack` leads to the start menu, whose state carries no `lichess` object.
    send(&mut c, json!({"cmd": "lichessBack"}));
    let state = c.state();
    assert_eq!(state["screen"], "menu");
    assert!(state["lichess"].is_null());
    c.shutdown();
}

/// lichess-auth: The sign-in screen, Cancel, and the whole sign-in through the controller.
#[test]
fn the_sign_in_screen_and_the_whole_sign_in() {
    let rig = Rig::new("signin");
    rig.fake.on(
        "GET",
        "/api/account",
        Reply::json("{\"username\":\"Alice\"}"),
    );
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    assert_eq!(c.net_created(), 0);
    send(&mut c, json!({"cmd": "signIn"}));
    let state = c.state();
    assert_eq!(state["screen"], "signIn");
    let l = lichess(&state);
    assert_eq!(l["phase"], "waiting");
    assert_eq!(l["status"], "Waiting for you…");
    assert_eq!(l["retry"], false);
    let rows = l["qr"].as_array().expect("qr rows");
    assert_eq!(rows.len(), 33);
    assert!(rows
        .iter()
        .all(|r| r.as_str().is_some_and(|r| r.len() == 33)));
    let wifi = l["wifi"].as_str().expect("wifi address").to_string();
    let (head, nonce) = wifi.split_once("/s/").expect("short address");
    let port: u16 = head
        .rsplit(':')
        .next()
        .expect("port")
        .parse()
        .expect("number");
    assert_eq!(nonce.len(), 22);
    assert!(
        rig.fake.requests().is_empty(),
        "no connection to Lichess before the callback"
    );

    // Cancel: the listener closes, the menu is shown, no file.
    send(&mut c, json!({"cmd": "signInCancel"}));
    assert_eq!(c.state()["screen"], "lichessMenu");
    assert!(!rig.file().exists());
    assert!(c.net().is_none());
    std::thread::sleep(Duration::from_millis(100));
    assert!(
        TcpStream::connect(("127.0.0.1", port)).is_err(),
        "nothing listens any more"
    );

    // Again, to the end.
    send(&mut c, json!({"cmd": "signIn"}));
    let l = c.state()["lichess"].clone();
    let wifi = l["wifi"].as_str().expect("wifi").to_string();
    let port: u16 = wifi
        .split_once("/s/")
        .expect("s")
        .0
        .rsplit(':')
        .next()
        .expect("p")
        .parse()
        .expect("n");
    let path = &wifi[wifi.find("/s/").expect("s")..];
    let (status, headers, _) = http_get(port, path);
    assert_eq!(status, 302);
    let state = until(&mut c, "the phone reached", |s| {
        lichess(s)["phase"] == "reached"
    });
    assert_eq!(
        lichess(&state)["status"],
        "Log in on Lichess, then tap Authorize."
    );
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
    let state = until(&mut c, "signed in", |s| s["screen"] == "lichessMenu");
    assert_eq!(lichess(&state)["account"], "in");
    assert_eq!(lichess(&state)["text"], "Signed in as Alice");
    let mode = fs::metadata(rig.file()).expect("file").permissions();
    assert_eq!(
        std::os::unix::fs::PermissionsExt::mode(&mode) & 0o777,
        0o600
    );
    assert!(c.net().is_none(), "the handle is released");
    c.shutdown();
}

/// A refused exchange shows the text and `Try again` works.
#[test]
fn a_refused_exchange_can_be_tried_again() {
    let rig = Rig::new("refused");
    rig.fake.on("POST", "/api/token", Reply::status(400));
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    send(&mut c, json!({"cmd": "signIn"}));
    let wifi = c.state()["lichess"]["wifi"]
        .as_str()
        .expect("wifi")
        .to_string();
    let port: u16 = wifi
        .split_once("/s/")
        .expect("s")
        .0
        .rsplit(':')
        .next()
        .expect("p")
        .parse()
        .expect("n");
    let path = &wifi[wifi.find("/s/").expect("s")..];
    let (_, headers, _) = http_get(port, path);
    let location = headers
        .iter()
        .find(|(k, _)| k == "Location")
        .expect("Location")
        .1
        .clone();
    let (_, _, body) = http_get(
        rig.fake.port(),
        location.strip_prefix(&rig.fake.url()).expect("fake"),
    );
    let page: Value = serde_json::from_str(&body).expect("json");
    let callback = format!(
        "/callback?code={}&state={}",
        page["code"].as_str().expect("code"),
        page["state"].as_str().expect("state")
    );
    http_get(port, &callback);
    let state = until(&mut c, "the failure", |s| lichess(s)["phase"] == "failed");
    assert_eq!(
        lichess(&state)["status"],
        "Lichess refused the sign-in. Start again."
    );
    assert_eq!(lichess(&state)["retry"], true);
    assert!(lichess(&state)["qr"].as_array().expect("qr").is_empty());
    assert!(!rig.file().exists());
    send(&mut c, json!({"cmd": "signIn"}));
    assert_eq!(c.state()["lichess"]["phase"], "waiting");
    c.shutdown();
}

/// A token file that cannot be judged (a newer version) is kept and the menu says signed out.
#[test]
fn an_unreadable_token_file_means_signed_out_and_is_kept() {
    let rig = Rig::new("unreadable");
    let body = "{\"version\":2,\"token\":\"lip_NEW\",\"expires\":99999999999}";
    fs::write(rig.file(), body).expect("write");
    let mut c = rig.start();
    send(&mut c, json!({"cmd": "lichess"}));
    assert_eq!(c.state()["lichess"]["account"], "out");
    assert_eq!(fs::read_to_string(rig.file()).expect("kept"), body);
    c.shutdown();
}
