//! The Lichess client and the NDJSON reader against the local fake Lichess (tasks 1.2 and 1.3).
//! No real network: every request goes to `127.0.0.1`.

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use fake_lichess::{FakeLichess, Reply, Step};
use paperchess::lichess::client::{ApiPath, Base, Client, NetError, Token};
use paperchess::lichess::ndjson::{Item, NdjsonReader};
use paperchess::lichess::LichessTimings;

const READ: Duration = Duration::from_millis(50);

fn timings() -> LichessTimings {
    LichessTimings {
        read_timeout: READ,
        idle_limit: Duration::from_secs(5),
        request_timeout: Duration::from_secs(5),
        ..LichessTimings::default()
    }
}

fn client(fake: &FakeLichess) -> Client {
    Client::new(Base::parse(&fake.url()).expect("base"), timings())
}

fn path(p: &str) -> ApiPath {
    ApiPath::new(p).expect("path")
}

fn token() -> Token {
    Token::new("lip_secret0123456789").expect("token")
}

type Reader = NdjsonReader<ureq::BodyReader<'static>>;

fn open(c: &Client, p: &str, idle: Option<Duration>) -> (Reader, Arc<AtomicBool>) {
    let stop = Arc::new(AtomicBool::new(false));
    let r = c
        .stream(&path(p), None, Some(&token()), stop.clone(), idle)
        .expect("stream opens");
    (r, stop)
}

/// Everything the stream delivers until it ends or fails (ticks left out).
fn drain(r: &mut Reader) -> (Vec<Item>, Option<NetError>) {
    let mut items = Vec::new();
    loop {
        match r.next_item() {
            Ok(Item::Closed) => return (items, None),
            Ok(Item::Tick) => {}
            Ok(i) => items.push(i),
            Err(e) => return (items, Some(e)),
        }
    }
}

fn lines(items: &[Item]) -> Vec<String> {
    items
        .iter()
        .filter_map(|i| match i {
            Item::Line(v) => Some(v.to_string()),
            _ => None,
        })
        .collect()
}

#[test]
fn only_the_fake_server_is_contacted_and_every_request_says_who_it_is() {
    let fake = FakeLichess::start();
    fake.on("GET", "/api/account", Reply::json("{\"id\":\"x\"}"));
    fake.on("GET", "/api/puzzle/daily", Reply::json("{}"));
    fake.on("POST", "/api/board/seek", Reply::status(200));
    let c = client(&fake);

    c.get(&path("/api/puzzle/daily"), None)
        .expect("anonymous get");
    c.get(&path("/api/account"), Some(&token()))
        .expect("get with token");
    c.post_form(
        &path("/api/board/seek"),
        &[("time", "10"), ("rated", "false")],
        Some(&token()),
    )
    .expect("post");

    let log = fake.requests();
    assert_eq!(log.len(), 3);
    for r in &log {
        let ua = r.header("user-agent").expect("User-Agent");
        assert!(
            ua.starts_with("Paperchess/") && ua.contains("(http"),
            "{ua}"
        );
    }
    assert_eq!(log[0].header("authorization"), None);
    assert_eq!(
        log[1].header("authorization"),
        Some("Bearer lip_secret0123456789")
    );
    assert_eq!(
        log[2].header("authorization"),
        Some("Bearer lip_secret0123456789")
    );
    assert_eq!(log[2].body_text(), "time=10&rated=false");
    assert_eq!(
        log[2].header("content-type"),
        Some("application/x-www-form-urlencoded")
    );
}

#[test]
fn a_reply_carries_status_retry_after_and_a_bounded_body() {
    let fake = FakeLichess::start();
    fake.on("GET", "/limited", Reply::too_many(180));
    fake.on(
        "GET",
        "/big",
        Reply::status(200).body(vec![b'x'; 300 * 1024]),
    );
    fake.on("GET", "/ok", Reply::json("{\"a\":1}"));
    let c = client(&fake);

    let r = c.get(&path("/limited"), None).expect("a 429 is a reply");
    assert_eq!((r.status, r.retry_after_secs), (429, Some(180)));
    assert_eq!(
        r.success().expect_err("not a success"),
        NetError::RateLimited {
            retry_after_secs: Some(180)
        }
    );
    assert_eq!(c.get(&path("/big"), None), Err(NetError::TooLarge));
    assert_eq!(c.get(&path("/ok"), None).expect("ok").body, b"{\"a\":1}");
}

#[test]
fn server_error_text_never_reaches_an_error() {
    let fake = FakeLichess::start();
    let fake_400 = Reply::status(400).body(b"{\"error\":\"<script>\"}".to_vec());
    fake.on("POST", "/api/board/game/abc/move/e2e4", fake_400);
    let c = client(&fake);
    let reply = c
        .post_form(&path("/api/board/game/abc/move/e2e4"), &[], Some(&token()))
        .expect("a 400 is a reply");
    assert_eq!(reply.status, 400);
    let err = reply.success().expect_err("a 400");
    assert_eq!(err, NetError::Status(400));
    let shown = format!("{err} {err:?}");
    assert!(
        !shown.contains("script") && !shown.contains("lip_"),
        "{shown}"
    );
}

#[test]
fn a_redirect_is_not_followed_and_the_token_goes_nowhere_else() {
    let target = FakeLichess::start();
    target.on("GET", "/landing", Reply::json("{}"));
    target.on("POST", "/landing", Reply::json("{}"));
    let fake = FakeLichess::start();
    let location = format!("{}/landing", target.url());
    fake.on("GET", "/api/account", Reply::redirect(&location));
    fake.on(
        "POST",
        "/api/board/seek",
        Reply::status(307).header("Location", &location),
    );
    fake.on("GET", "/api/stream/event", Reply::redirect(&location));
    let c = client(&fake);

    assert_eq!(
        c.get(&path("/api/account"), Some(&token())),
        Err(NetError::Redirect)
    );
    assert_eq!(
        c.post_form(&path("/api/board/seek"), &[("time", "10")], Some(&token())),
        Err(NetError::Redirect)
    );
    let stop = Arc::new(AtomicBool::new(false));
    let opened = c.stream(&path("/api/stream/event"), None, Some(&token()), stop, None);
    assert_eq!(opened.err(), Some(NetError::Redirect));

    assert_eq!(fake.requests().len(), 3);
    assert!(
        target.requests().is_empty(),
        "the second server saw {:?}",
        target.requests()
    );
    assert_eq!(NetError::Redirect.to_string(), "Could not reach Lichess.");
}

#[test]
fn a_connection_that_is_refused_is_unreachable() {
    let port = {
        let l = std::net::TcpListener::bind("127.0.0.1:0").expect("bind");
        l.local_addr().expect("addr").port()
    };
    let c = Client::new(
        Base::parse(&format!("http://127.0.0.1:{port}")).expect("base"),
        timings(),
    );
    assert_eq!(
        c.get(&path("/x"), Some(&token())),
        Err(NetError::Unreachable)
    );
}

#[test]
fn a_stream_status_that_is_not_200_is_an_error_class() {
    let fake = FakeLichess::start();
    fake.on("GET", "/api/stream/event", Reply::status(401));
    fake.on("GET", "/api/board/game/stream/x", Reply::too_many(75));
    fake.on("GET", "/api/board/game/stream/y", Reply::status(500));
    let c = client(&fake);
    let stop = || Arc::new(AtomicBool::new(false));
    let t = token();
    let e = |p: &str| c.stream(&path(p), None, Some(&t), stop(), None).err();
    assert_eq!(e("/api/stream/event"), Some(NetError::Status(401)));
    assert_eq!(
        e("/api/board/game/stream/x"),
        Some(NetError::RateLimited {
            retry_after_secs: Some(75)
        })
    );
    assert_eq!(e("/api/board/game/stream/y"), Some(NetError::Status(500)));
}

#[test]
fn a_line_arrives_in_two_parts() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/event",
        Reply::stream(vec![
            Step::Chunk(b"{\"type\":\"gameSt".to_vec()),
            Step::Pause(READ * 3),
            Step::Chunk(b"art\",\"game\":{\"id\":\"abcdefgh\"}}\n".to_vec()),
        ]),
    );
    let (mut r, _stop) = open(&client(&fake), "/api/stream/event", None);
    let (items, err) = drain(&mut r);
    assert_eq!(err, None);
    assert_eq!(
        lines(&items),
        vec!["{\"game\":{\"id\":\"abcdefgh\"},\"type\":\"gameStart\"}"]
    );
}

#[test]
fn keepalive_lines_and_whole_lines_come_through_in_order() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/event",
        Reply::stream(vec![
            Step::Keepalive,
            Step::Line("{\"n\":1}".into()),
            Step::Pause(READ * 2),
            Step::Keepalive,
            Step::Line("{\"n\":2}".into()),
        ]),
    );
    let (mut r, _stop) = open(&client(&fake), "/api/stream/event", None);
    let (items, err) = drain(&mut r);
    assert_eq!(err, None);
    assert_eq!(
        items,
        vec![
            Item::Keepalive,
            Item::Line(serde_json::json!({"n": 1})),
            Item::Keepalive,
            Item::Line(serde_json::json!({"n": 2})),
        ]
    );
}

#[test]
fn hostile_lines_are_dropped_and_the_stream_goes_on() {
    let fake = FakeLichess::start();
    let mut steps = vec![
        Step::Chunk([vec![b'x'; 100 * 1024], b"\n".to_vec()].concat()), // 100 KiB
        Step::Chunk(b"\xff\xfe\xfd\n".to_vec()),                        // not UTF-8
        Step::Line("[\"wrong\",\"shape\"]".into()),
        Step::Line("{\"id\":".into()), // cut JSON
        Step::Line("null".into()),
        Step::Line("42".into()),
        Step::Line("{\"type\":\"gameState\",\"wtime\":\"not a number\"}".into()), // wrong type inside: the wire layer's job
        Step::Line("{\"ok\":true}".into()),
    ];
    steps.push(Step::Keepalive);
    fake.on("GET", "/s", Reply::stream(steps));
    let (mut r, _stop) = open(&client(&fake), "/s", None);
    let (items, err) = drain(&mut r);
    assert_eq!(err, None);
    assert_eq!(items.len(), 3, "{items:?}"); // the object with a wrong inner type, {"ok":true}, the keepalive
    assert_eq!(r.dropped_lines(), 6);
}

#[test]
fn ten_bad_lines_in_a_row_fail_the_stream() {
    let fake = FakeLichess::start();
    let mut steps: Vec<Step> = (0..10).map(|_| Step::Line("null".into())).collect();
    steps.push(Step::Line("{\"never\":\"seen\"}".into()));
    fake.on("GET", "/s", Reply::stream(steps));
    let (mut r, _stop) = open(&client(&fake), "/s", None);
    let (items, err) = drain(&mut r);
    assert!(items.is_empty());
    assert_eq!(err, Some(NetError::Malformed));
}

#[test]
fn a_drop_in_the_middle_of_a_line_loses_only_that_line() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/s",
        Reply::stream(vec![
            Step::Line("{\"n\":1}".into()),
            Step::DropMidLine("{\"n\":2,\"half".into()),
        ]),
    );
    let (mut r, _stop) = open(&client(&fake), "/s", None);
    let (items, err) = drain(&mut r);
    assert_eq!(lines(&items), vec!["{\"n\":1}"]);
    assert!(err.is_none() || err == Some(NetError::Io), "{err:?}");
}

#[test]
fn a_silent_stream_fails_with_idle() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/s",
        Reply::stream(vec![Step::Keepalive]).hold_open(),
    );
    let (mut r, _stop) = open(&client(&fake), "/s", Some(Duration::from_millis(300)));
    let t = Instant::now();
    let (items, err) = drain(&mut r);
    assert_eq!(items, vec![Item::Keepalive]);
    assert_eq!(err, Some(NetError::Idle));
    assert!(t.elapsed() < Duration::from_secs(3));
}

#[test]
fn a_stream_cancelled_by_the_stop_flag_closes_the_connection_within_a_second() {
    let fake = FakeLichess::start();
    fake.on(
        "POST",
        "/api/board/seek",
        Reply::stream(vec![Step::Keepalive]).hold_open(),
    );
    let c = client(&fake);
    let stop = Arc::new(AtomicBool::new(false));
    let mut r = c
        .stream(
            &path("/api/board/seek"),
            Some(&[("time", "10"), ("increment", "0"), ("rated", "false")]),
            Some(&token()),
            stop.clone(),
            None,
        )
        .expect("opens");
    assert!(fake
        .wait_for_request("/api/board/seek", Duration::from_secs(2))
        .is_some());
    let worker = std::thread::spawn(move || {
        let end = loop {
            match r.next_item() {
                Ok(_) => {}
                Err(e) => break e,
            }
        };
        drop(r); // the thread that owns the reader drops it: this closes the connection
        end
    });
    std::thread::sleep(Duration::from_millis(150));
    assert!(fake
        .wait_for_close("/api/board/seek", Duration::from_millis(100))
        .is_none());
    let t = Instant::now();
    stop.store(true, Ordering::Relaxed);
    assert_eq!(worker.join().expect("worker"), NetError::Cancelled);
    let closed = fake
        .wait_for_close("/api/board/seek", Duration::from_secs(2))
        .expect("the fake saw the close");
    assert!(
        closed.duration_since(t) < Duration::from_secs(1),
        "{:?}",
        closed.duration_since(t)
    );
}

/// ureq's per-read timeout covers the TLS handshake, the headers and the body alike (ureq 3.6.1,
/// `timeout_per_read`), so opening a stream must not be limited by the reader's short wake-up:
/// headers that arrive after 800 ms (read timeout 50 ms) open the stream, and a body that then
/// goes silent still ends with `Idle`.
#[test]
fn a_slow_server_opens_a_stream_and_a_silent_body_still_hits_idle() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/slow",
        Reply::stream(vec![
            Step::Line("{\"a\":1}".into()),
            Step::Pause(Duration::from_secs(3)),
        ])
        .delay_head(Duration::from_millis(800)),
    );
    let c = client(&fake);
    let started = std::time::Instant::now();
    let (mut r, _stop) = open(&c, "/api/stream/slow", Some(Duration::from_millis(300)));
    assert!(started.elapsed() >= Duration::from_millis(800));
    let (items, err) = drain(&mut r);
    assert_eq!(items.len(), 1, "the line came");
    assert_eq!(err, Some(NetError::Idle));
}
