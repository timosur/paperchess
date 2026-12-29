//! The fake Lichess tests itself (task 1.3): it answers a request, a stream and a `302`, logs
//! requests and closes, and checks PKCE.

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

use fake_lichess::{base64url, param, percent_decode, sha256, FakeLichess, Reply, Step};

/// A raw HTTP/1.1 request; returns everything the server sent until it closed.
fn raw(fake: &FakeLichess, request: &str) -> String {
    let mut s = TcpStream::connect(("127.0.0.1", fake.port())).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(5)))
        .expect("timeout");
    s.write_all(request.as_bytes()).expect("write");
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    String::from_utf8_lossy(&out).into_owned()
}

fn get(fake: &FakeLichess, target: &str) -> String {
    raw(
        fake,
        &format!("GET {target} HTTP/1.1\r\nHost: x\r\nUser-Agent: test\r\n\r\n"),
    )
}

#[test]
fn it_answers_a_request_and_logs_it() {
    let fake = FakeLichess::start();
    fake.on("GET", "/api/ping", Reply::json("{\"ok\":true}"));
    let r = get(&fake, "/api/ping?a=1&b=x%20y");
    assert!(r.starts_with("HTTP/1.1 200 OK"), "{r}");
    assert!(r.ends_with("{\"ok\":true}"), "{r}");
    let log = fake.requests();
    assert_eq!(log.len(), 1);
    assert_eq!(log[0].method, "GET");
    assert_eq!(log[0].path, "/api/ping");
    assert_eq!(log[0].query, "a=1&b=x%20y");
    assert_eq!(log[0].header("User-Agent"), Some("test"));
    assert_eq!(log[0].param("b").as_deref(), Some("x y"));
    // An unrouted path is a 404.
    assert!(get(&fake, "/nope").starts_with("HTTP/1.1 404"));
}

#[test]
fn it_logs_a_post_body_and_runs_scripted_sequences() {
    let fake = FakeLichess::start();
    fake.on_seq(
        "POST",
        "/api/x",
        vec![Reply::status(500), Reply::status(204)],
    );
    let post = |body: &str| {
        raw(
            &fake,
            &format!(
                "POST /api/x HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        )
    };
    assert!(post("time=10&increment=0").starts_with("HTTP/1.1 500"));
    assert!(post("a=b").starts_with("HTTP/1.1 204"));
    assert!(
        post("a=b").starts_with("HTTP/1.1 204"),
        "the last reply repeats"
    );
    assert_eq!(fake.requests()[0].body_text(), "time=10&increment=0");
}

#[test]
fn it_streams_chunked_lines_with_keepalives_and_pauses() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/event",
        Reply::stream(vec![
            Step::Line("{\"type\":\"a\"}".into()),
            Step::Keepalive,
            Step::Pause(Duration::from_millis(80)),
            Step::Line("{\"type\":\"b\"}".into()),
        ]),
    );
    let t = Instant::now();
    let r = get(&fake, "/api/stream/event");
    assert!(t.elapsed() >= Duration::from_millis(80));
    assert!(r.contains("Transfer-Encoding: chunked"), "{r}");
    assert!(r.contains("{\"type\":\"a\"}\n"), "{r}");
    assert!(r.contains("{\"type\":\"b\"}\n"), "{r}");
    assert!(r.ends_with("0\r\n\r\n"), "the body ends properly: {r}");
}

#[test]
fn a_drop_mid_line_ends_without_the_terminal_chunk() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/s",
        Reply::stream(vec![Step::DropMidLine("{\"type\":\"gam".into())]),
    );
    let r = get(&fake, "/s");
    assert!(r.contains("{\"type\":\"gam"), "{r}");
    assert!(!r.ends_with("0\r\n\r\n"), "{r}");
}

#[test]
fn it_answers_302_429_and_401() {
    let fake = FakeLichess::start();
    fake.on("GET", "/r", Reply::redirect("http://127.0.0.1:1/x"));
    fake.on("GET", "/l", Reply::too_many(180));
    fake.on("GET", "/u", Reply::status(401));
    let r = get(&fake, "/r");
    assert!(r.starts_with("HTTP/1.1 302"), "{r}");
    assert!(r.contains("Location: http://127.0.0.1:1/x"), "{r}");
    let r = get(&fake, "/l");
    assert!(
        r.starts_with("HTTP/1.1 429") && r.contains("Retry-After: 180"),
        "{r}"
    );
    assert!(get(&fake, "/u").starts_with("HTTP/1.1 401"));
}

#[test]
fn it_logs_when_the_client_closes_a_held_stream() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/seek",
        Reply::stream(vec![Step::Keepalive]).hold_open(),
    );
    let mut s = TcpStream::connect(("127.0.0.1", fake.port())).expect("connect");
    s.write_all(b"GET /seek HTTP/1.1\r\nHost: x\r\n\r\n")
        .expect("write");
    let mut buf = [0u8; 512];
    let _ = s.read(&mut buf).expect("headers");
    assert!(fake
        .wait_for_close("/seek", Duration::from_millis(100))
        .is_none());
    let t = Instant::now();
    drop(s);
    let closed = fake
        .wait_for_close("/seek", Duration::from_secs(2))
        .expect("the close is logged");
    assert!(closed.duration_since(t) < Duration::from_millis(500));
}

#[test]
fn oauth_and_token_check_pkce_and_the_redirect_uri() {
    let fake = FakeLichess::start();
    let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
    let challenge = base64url(&sha256(verifier.as_bytes()));
    assert_eq!(challenge, "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"); // RFC 7636, appendix B
    let redirect = "http://192.168.1.23:41234/callback";
    let authorize = |challenge: &str| {
        get(
            &fake,
            &format!(
                "/oauth?response_type=code&client_id=paperchess&redirect_uri=http%3A%2F%2F192.168.1.23%3A41234%2Fcallback&code_challenge_method=S256&code_challenge={challenge}&state=st%40te"
            ),
        )
    };
    let page = authorize(&challenge);
    let body = page.split("\r\n\r\n").nth(1).expect("body");
    let v: serde_json::Value = serde_json::from_str(body).expect("json");
    assert_eq!(v["redirect_uri"], redirect);
    assert_eq!(v["state"], "st@te");
    let code = v["code"].as_str().expect("code").to_string();

    let token = |code: &str, verifier: &str, redirect: &str| {
        let body = format!(
            "grant_type=authorization_code&code={code}&code_verifier={verifier}&redirect_uri={}&client_id=paperchess",
            redirect.replace(':', "%3A").replace('/', "%2F")
        );
        raw(
            &fake,
            &format!(
                "POST /api/token HTTP/1.1\r\nHost: x\r\nContent-Length: {}\r\n\r\n{body}",
                body.len()
            ),
        )
    };
    // A wrong redirect_uri and a wrong verifier are refused (and burn nothing they should not).
    assert!(token(&code, verifier, "http://evil.example/cb").starts_with("HTTP/1.1 400"));
    let page = authorize(&challenge);
    let v: serde_json::Value =
        serde_json::from_str(page.split("\r\n\r\n").nth(1).expect("body")).expect("json");
    let code2 = v["code"].as_str().expect("code").to_string();
    assert!(token(&code2, "wrong-verifier", redirect).starts_with("HTTP/1.1 400"));
    // A code works once, with the right verifier and redirect_uri.
    let page = authorize(&challenge);
    let v: serde_json::Value =
        serde_json::from_str(page.split("\r\n\r\n").nth(1).expect("body")).expect("json");
    let code3 = v["code"].as_str().expect("code").to_string();
    let ok = token(&code3, verifier, redirect);
    assert!(
        ok.starts_with("HTTP/1.1 200") && ok.contains("access_token"),
        "{ok}"
    );
    assert!(
        token(&code3, verifier, redirect).starts_with("HTTP/1.1 400"),
        "a code is used once"
    );
}

#[test]
fn sha256_and_decoding_helpers_are_right() {
    let hex = |d: [u8; 32]| d.iter().map(|b| format!("{b:02x}")).collect::<String>();
    assert_eq!(
        hex(sha256(b"abc")),
        "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"
    );
    assert_eq!(
        hex(sha256(b"")),
        "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855"
    );
    assert_eq!(
        hex(sha256(&[b'a'; 1000])),
        "41edece42d63e8d9bf515a9ba6932e1c20cbc9f5a5d134645adb5db1b9737ea3"
    );
    assert_eq!(percent_decode("a%20b+c%zz%2"), "a b c%zz%2");
    assert_eq!(param("x=1&y=%41", "y").as_deref(), Some("A"));
}
