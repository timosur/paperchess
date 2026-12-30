//! The sign-in listener (task 3.2): a plain `TcpStream` plays the browser, the timings are short.
//! `127.0.0.1` stands for the Wi-Fi address and `127.0.0.2` for the USB one (the listener is on
//! `0.0.0.0`, so both reach it and each connection has its own local address).

use std::io::{Read, Write};
use std::net::{IpAddr, Ipv4Addr, TcpListener, TcpStream};
use std::sync::mpsc::{channel, Receiver};
use std::time::{Duration, Instant};

use paperchess::lichess::auth::{status_text, AuthEvent, Listener, Params, StartError};
use paperchess::lichess::oauth::Session;
use paperchess::lichess::LichessTimings;

const WIFI: &str = "127.0.0.1";
const USB: &str = "127.0.0.2";

struct Rig {
    listener: Listener,
    session: Session,
    events: Receiver<AuthEvent>,
}

fn rig_with(timings: LichessTimings) -> Rig {
    let session = Session::from_parts("v".repeat(64).as_str(), "STATE-abc_123", "NONCE-xyz_789");
    let (tx, events) = channel();
    let listener = Listener::start(
        Params {
            bind: "0.0.0.0:0".into(),
            lan_ip: Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
            origin: "https://lichess.org".into(),
            timings,
        },
        &session,
        move |e| {
            let _ = tx.send(e);
        },
    )
    .expect("listener starts");
    Rig {
        listener,
        session,
        events,
    }
}

fn rig() -> Rig {
    rig_with(LichessTimings::default())
}

struct Response {
    status: u16,
    headers: Vec<(String, String)>,
    body: String,
}

impl Response {
    fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

/// Send raw bytes to `ip:port` and read the answer until the server closes.
fn raw(ip: &str, port: u16, request: &[u8]) -> Option<Response> {
    let mut s = TcpStream::connect((ip, port)).ok()?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    let _ = s.write_all(request);
    let mut out = Vec::new();
    let _ = s.read_to_end(&mut out);
    let text = String::from_utf8_lossy(&out).into_owned();
    let (head, body) = text.split_once("\r\n\r\n")?;
    let mut lines = head.split("\r\n");
    let status = lines.next()?.split(' ').nth(1)?.parse().ok()?;
    let headers = lines
        .filter_map(|l| l.split_once(": "))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    Some(Response {
        status,
        headers,
        body: body.to_string(),
    })
}

fn get(ip: &str, port: u16, target: &str) -> Response {
    raw(
        ip,
        port,
        format!("GET {target} HTTP/1.1\r\nHost: x\r\n\r\n").as_bytes(),
    )
    .expect("an answer")
}

fn short(r: &Rig) -> String {
    format!("/s/{}", r.session.nonce())
}

fn callback(r: &Rig, extra: &str) -> String {
    format!("/callback?{extra}&state={}", r.session.state())
}

fn next(r: &Rig) -> AuthEvent {
    r.events
        .recv_timeout(Duration::from_secs(3))
        .expect("an event")
}

fn none_for(r: &Rig, d: Duration) {
    assert!(r.events.recv_timeout(d).is_err(), "no event expected");
}

fn refuses(port: u16) -> bool {
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        if TcpStream::connect((WIFI, port)).is_err() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    false
}

fn param(location: &str, name: &str) -> String {
    let query = location.split_once('?').expect("query").1;
    let v = query
        .split('&')
        .find_map(|kv| kv.strip_prefix(&format!("{name}=")))
        .unwrap_or_else(|| panic!("{name} in {location}"));
    v.to_string()
}

#[test]
fn the_urls_hold_the_address_the_port_and_the_nonce() {
    let r = rig();
    let p = r.listener.port();
    assert_eq!(
        r.listener.lan_url(),
        format!("http://127.0.0.1:{p}/s/NONCE-xyz_789")
    );
    assert_eq!(
        r.listener.usb_url(),
        format!("http://10.11.99.1:{p}/s/NONCE-xyz_789")
    );
    assert!(r.listener.lan_url().len() <= 53, "fits a version 4 QR code");
}

#[test]
fn a_phone_on_wifi() {
    let r = rig();
    let resp = get(WIFI, r.listener.port(), &short(&r));
    assert_eq!(resp.status, 302);
    let loc = resp.header("Location").expect("Location");
    assert!(loc.starts_with("https://lichess.org/oauth?"), "{loc}");
    assert_eq!(
        param(loc, "redirect_uri"),
        format!("http%3A%2F%2F127.0.0.1%3A{}%2Fcallback", r.listener.port())
    );
    assert_eq!(param(loc, "code_challenge"), r.session.challenge());
    assert_eq!(param(loc, "code_challenge_method"), "S256");
    assert_eq!(param(loc, "scope"), "board%3Aplay%20puzzle%3Aread");
    assert_eq!(param(loc, "state"), r.session.state());
    assert_eq!(param(loc, "client_id"), "paperchess");
    assert_eq!(param(loc, "response_type"), "code");
    let ev = next(&r);
    assert_eq!(ev, AuthEvent::Reached);
    assert_eq!(
        status_text(&ev),
        Some("Log in on Lichess, then tap Authorize.")
    );
    // The static page's headers.
    assert_eq!(resp.header("Cache-Control"), Some("no-store"));
    assert_eq!(resp.header("Referrer-Policy"), Some("no-referrer"));
    assert_eq!(resp.header("Connection"), Some("close"));
    // The verifier is nowhere in the redirect.
    assert!(!loc.contains(r.session.verifier()));
}

#[test]
fn a_computer_on_the_usb_cable() {
    let r = rig();
    let resp = get(USB, r.listener.port(), &short(&r));
    assert_eq!(resp.status, 302);
    let loc = resp.header("Location").expect("Location");
    assert_eq!(
        param(loc, "redirect_uri"),
        format!("http%3A%2F%2F127.0.0.2%3A{}%2Fcallback", r.listener.port())
    );
    assert_eq!(param(loc, "code_challenge"), r.session.challenge());
    assert_eq!(next(&r), AuthEvent::Reached);
}

#[test]
fn two_addresses_one_callback() {
    let r = rig();
    let p = r.listener.port();
    get(USB, p, &short(&r));
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    none_for(&r, Duration::from_millis(50)); // `Reached` only once
    let resp = get(WIFI, p, &callback(&r, "code=CODE_1"));
    assert_eq!(resp.status, 200);
    match next(&r) {
        AuthEvent::Callback { code, redirect_uri } => {
            assert_eq!(code.expose(), "CODE_1");
            assert_eq!(
                redirect_uri,
                format!("http://127.0.0.1:{p}/callback"),
                "the Wi-Fi pin"
            );
        }
        other => panic!("{other:?}"),
    }
}

#[test]
fn a_callback_on_another_address() {
    let r = rig();
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    let resp = get(USB, p, &callback(&r, "code=CODE_1"));
    assert_eq!(resp.status, 400);
    none_for(&r, Duration::from_millis(100));
    // The session is still open: the callback on the pinned address works.
    assert_eq!(get(WIFI, p, &callback(&r, "code=CODE_1")).status, 200);
    assert!(matches!(next(&r), AuthEvent::Callback { .. }));
}

#[test]
fn a_callback_before_any_short_request_is_refused() {
    let r = rig();
    assert_eq!(
        get(WIFI, r.listener.port(), &callback(&r, "code=C")).status,
        400
    );
    none_for(&r, Duration::from_millis(100));
}

#[test]
fn wrong_nonce() {
    let r = rig();
    let p = r.listener.port();
    for target in [
        "/s/other",
        "/s/",
        &format!("/s/{}x", r.session.nonce()),
        "/s/NONCE-xyz_78",
    ] {
        let resp = get(WIFI, p, target);
        assert_eq!(resp.status, 404, "{target}");
        assert!(
            !resp.body.contains("NONCE") && !resp.body.contains("STATE"),
            "reveals nothing"
        );
    }
    none_for(&r, Duration::from_millis(50));
    assert_eq!(
        get(WIFI, p, &short(&r)).status,
        302,
        "the session stays open"
    );
}

#[test]
fn the_callback_closes_the_listener() {
    let r = rig();
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    let resp = get(WIFI, p, &callback(&r, "code=abc"));
    assert_eq!(resp.status, 200);
    assert!(resp
        .body
        .contains("Paperchess is signed in. You can close this page."));
    assert_eq!(resp.header("Cache-Control"), Some("no-store"));
    let ev = next(&r);
    assert!(matches!(ev, AuthEvent::Callback { .. }));
    assert_eq!(status_text(&ev), Some("Signing in…"));
    assert!(refuses(p), "the port no longer accepts connections");
    none_for(&r, Duration::from_millis(100));
}

#[test]
fn slow_clients_do_not_block_the_callback() {
    let r = rig();
    let p = r.listener.port();
    // Five connections that say nothing.
    let silent: Vec<TcpStream> = (0..5)
        .map(|_| TcpStream::connect((WIFI, p)).expect("connect"))
        .collect();
    std::thread::sleep(Duration::from_millis(50));
    let t = Instant::now();
    assert_eq!(get(WIFI, p, &short(&r)).status, 302);
    assert_eq!(get(WIFI, p, &callback(&r, "code=abc")).status, 200);
    assert!(t.elapsed() < Duration::from_secs(1), "{:?}", t.elapsed());
    assert_eq!(next(&r), AuthEvent::Reached);
    assert!(matches!(next(&r), AuthEvent::Callback { .. }));
    drop(silent);
}

#[test]
fn four_real_requests_at_once_are_never_evicted_for_a_fifth() {
    // Connections that have sent a request line are not evicted: a new one is refused instead.
    let r = rig_with(LichessTimings {
        auth_request_deadline: Duration::from_millis(600),
        ..LichessTimings::default()
    });
    let p = r.listener.port();
    let mut busy = Vec::new();
    for _ in 0..4 {
        let mut s = TcpStream::connect((WIFI, p)).expect("connect");
        s.write_all(b"GET /nothing HTTP/1.1\r\nX: y\r\n")
            .expect("partial head");
        busy.push(s);
    }
    std::thread::sleep(Duration::from_millis(50));
    let mut fifth = TcpStream::connect((WIFI, p)).expect("connect");
    fifth
        .set_read_timeout(Some(Duration::from_millis(300)))
        .expect("timeout");
    let _ = fifth.write_all(format!("GET {} HTTP/1.1\r\n\r\n", short(&r)).as_bytes());
    let mut buf = [0u8; 64];
    let n = fifth.read(&mut buf).unwrap_or(0);
    assert_eq!(
        n, 0,
        "the fifth was refused while four real requests were pending"
    );
    drop(busy);
}

#[test]
fn wrong_state_is_ignored() {
    let r = rig();
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    for target in [
        "/callback?code=abc&state=wrong",
        "/callback?code=abc",
        "/callback?code=abc&state=STATE-abc_12",
        "/callback?code=abc&state=STATE-abc_1234",
        "/callback?error=access_denied&state=wrong",
    ] {
        assert_eq!(get(WIFI, p, target).status, 400, "{target}");
    }
    none_for(&r, Duration::from_millis(100));
    assert_eq!(
        get(WIFI, p, &callback(&r, "code=abc")).status,
        200,
        "still open"
    );
}

#[test]
fn junk_requests() {
    let r = rig_with(LichessTimings {
        auth_request_deadline: Duration::from_millis(300),
        ..LichessTimings::default()
    });
    let p = r.listener.port();
    let status = |req: Vec<u8>| raw(WIFI, p, &req).map(|r| r.status);

    assert_eq!(
        status(b"POST /callback HTTP/1.1\r\n\r\n".to_vec()),
        Some(405)
    );
    assert_eq!(status(b"DELETE /s/x HTTP/1.1\r\n\r\n".to_vec()), Some(405));
    assert_eq!(
        status(b"GET /etc/passwd HTTP/1.1\r\n\r\n".to_vec()),
        Some(404)
    );
    assert_eq!(status(b"GET / HTTP/1.1\r\n\r\n".to_vec()), Some(404));
    assert_eq!(
        status(b"GET /callback/../x HTTP/1.1\r\n\r\n".to_vec()),
        Some(404)
    );
    // A request line of 4 KiB.
    let long = format!("GET /{} HTTP/1.1\r\n\r\n", "a".repeat(4096));
    assert_eq!(status(long.into_bytes()), Some(414));
    // A header block of 16 KiB.
    let mut big = b"GET /x HTTP/1.1\r\n".to_vec();
    for _ in 0..16 {
        big.extend_from_slice(format!("X-Pad: {}\r\n", "b".repeat(1000)).as_bytes());
    }
    big.extend_from_slice(b"\r\n");
    assert_eq!(status(big), Some(431));
    // Not a request at all, bad charset and over-long values.
    assert_eq!(status(b"\x00\x01\x02\r\n\r\n".to_vec()), Some(400));
    assert_eq!(
        status(b"GET /callback?code=%41&state=x HTTP/1.1\r\n\r\n".to_vec()),
        Some(400)
    );
    let long_code = format!(
        "GET /callback?code={}&state=x HTTP/1.1\r\n\r\n",
        "c".repeat(513)
    );
    assert_eq!(status(long_code.into_bytes()), Some(400));
    // Silent for longer than the deadline: dropped, with no answer.
    let t = Instant::now();
    let mut s = TcpStream::connect((WIFI, p)).expect("connect");
    s.set_read_timeout(Some(Duration::from_secs(3)))
        .expect("timeout");
    let mut b = [0u8; 8];
    assert_eq!(s.read(&mut b).unwrap_or(0), 0);
    assert!(t.elapsed() < Duration::from_secs(2), "{:?}", t.elapsed());

    none_for(&r, Duration::from_millis(50));
    // And the real callback still works afterwards.
    get(WIFI, p, &short(&r));
    assert_eq!(get(WIFI, p, &callback(&r, "code=abc")).status, 200);
    assert_eq!(next(&r), AuthEvent::Reached);
    assert!(matches!(next(&r), AuthEvent::Callback { .. }));
}

#[test]
fn the_user_cancels_on_lichess() {
    let r = rig();
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    assert_eq!(
        get(WIFI, p, &callback(&r, "error=access_denied")).status,
        200
    );
    let ev = next(&r);
    assert_eq!(ev, AuthEvent::Denied);
    assert_eq!(status_text(&ev), Some("Sign-in was cancelled on Lichess."));
    assert!(refuses(p));
}

/// Lichess (like OAuth in general) sends the denial with an `error_description` that holds spaces
/// and punctuation: it must not turn the request into a 400 and the cancel into a 5-minute timeout.
#[test]
fn a_denial_with_an_error_description_is_a_denial() {
    let r = rig();
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    let target = callback(
        &r,
        "error=access_denied&error_description=The+resource+owner+denied%20the+request.%3Cb%3E",
    );
    assert_eq!(get(WIFI, p, &target).status, 200);
    assert_eq!(next(&r), AuthEvent::Denied);
    assert!(refuses(p));
}

#[test]
fn another_error_from_lichess() {
    let r = rig();
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    let resp = get(WIFI, p, &callback(&r, "error=server_error"));
    assert!(
        !resp.body.contains("server_error"),
        "the error text is not shown"
    );
    let ev = next(&r);
    assert_eq!(ev, AuthEvent::Refused);
    assert_eq!(
        status_text(&ev),
        Some("Lichess refused the sign-in. Start again.")
    );
    assert!(!format!("{ev:?}").contains("server_error"));
    assert!(refuses(p));
}

#[test]
fn the_session_times_out() {
    let r = rig_with(LichessTimings {
        auth_session: Duration::from_millis(250),
        ..LichessTimings::default()
    });
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    let ev = next(&r);
    assert_eq!(ev, AuthEvent::TimedOut);
    assert_eq!(status_text(&ev), Some("Sign-in timed out. Start again."));
    assert!(refuses(p));
}

#[test]
fn cancel() {
    let r = rig();
    let p = r.listener.port();
    r.listener.close();
    assert!(refuses(p), "the listener closed");
    none_for(&r, Duration::from_millis(100));
    // Dropping the handle closes it too.
    let r2 = rig();
    let p2 = r2.listener.port();
    let Rig {
        listener, events, ..
    } = r2;
    drop(listener);
    assert!(refuses(p2));
    assert!(events.recv_timeout(Duration::from_millis(100)).is_err());
}

#[test]
fn the_phone_is_not_on_the_same_network() {
    let r = rig_with(LichessTimings {
        auth_hint_after: Duration::from_millis(150),
        ..LichessTimings::default()
    });
    let ev = next(&r);
    assert_eq!(ev, AuthEvent::NothingReached);
    assert_eq!(
        status_text(&ev),
        Some("Nothing has reached the tablet yet. Your phone must be on the same Wi-Fi as the tablet. A computer can use the USB cable and the second address.")
    );
    // The session stays open.
    assert_eq!(get(WIFI, r.listener.port(), &short(&r)).status, 302);
    assert_eq!(next(&r), AuthEvent::Reached);
}

#[test]
fn no_hint_when_something_has_reached_the_tablet() {
    let r = rig_with(LichessTimings {
        auth_hint_after: Duration::from_millis(200),
        ..LichessTimings::default()
    });
    get(WIFI, r.listener.port(), &short(&r));
    assert_eq!(next(&r), AuthEvent::Reached);
    none_for(&r, Duration::from_millis(400));
}

#[test]
fn no_second_device_can_reach_the_tablet() {
    let r = rig_with(LichessTimings {
        auth_hint_after: Duration::from_millis(100),
        auth_session: Duration::from_millis(300),
        ..LichessTimings::default()
    });
    assert_eq!(next(&r), AuthEvent::NothingReached);
    assert_eq!(next(&r), AuthEvent::TimedOut);
    assert!(refuses(r.listener.port()));
}

#[test]
fn the_listener_cannot_start() {
    let taken = TcpListener::bind("127.0.0.1:0").expect("bind");
    let port = taken.local_addr().expect("addr").port();
    let session = Session::from_parts("v", "s", "n");
    let params = |bind: String, lan_ip| Params {
        bind,
        lan_ip,
        origin: "https://lichess.org".into(),
        timings: LichessTimings::default(),
    };
    let err = Listener::start(
        params(
            format!("127.0.0.1:{port}"),
            Some(IpAddr::V4(Ipv4Addr::LOCALHOST)),
        ),
        &session,
        |_| {},
    )
    .expect_err("the port is taken");
    assert_eq!(err, StartError::Bind);
    assert_eq!(err.text(), "Sign-in could not start on this tablet.");
}

#[test]
fn the_tablet_has_no_network_address() {
    let session = Session::from_parts("v", "s", "n");
    let err = Listener::start(
        Params {
            bind: "0.0.0.0:0".into(),
            lan_ip: None,
            origin: "https://lichess.org".into(),
            timings: LichessTimings::default(),
        },
        &session,
        |_| {},
    )
    .expect_err("no address");
    assert_eq!(err, StartError::NoAddress);
    assert_eq!(
        err.text(),
        "The tablet has no network address. Connect it to Wi-Fi and try again."
    );
}

#[test]
fn nothing_from_a_request_is_in_a_debug_print() {
    let r = rig();
    let p = r.listener.port();
    get(WIFI, p, &short(&r));
    get(WIFI, p, &callback(&r, "code=SECRET_CODE"));
    let _ = next(&r);
    let ev = next(&r);
    let shown = format!("{ev:?} {:?} {:?}", r.listener, r.session);
    assert!(!shown.contains("SECRET_CODE"), "{shown}");
    assert!(!shown.contains("STATE-abc"), "{shown}");
    assert!(!shown.contains("NONCE-xyz"), "{shown}");
}
