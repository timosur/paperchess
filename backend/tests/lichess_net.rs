//! The network inbox against the fake Lichess (task 2.2): the bounded queue, generations,
//! the serial one-shot worker, the wake pipe. No real network.

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use fake_lichess::{FakeLichess, Reply, Step};
use paperchess::lichess::client::{ApiPath, NetError, Token};
use paperchess::lichess::net::{
    Method, Net, NetEvent, Priority, QueueFull, Request, StreamEvent, StreamKind, StreamSpec,
    API_QUEUE, EVENTS_PER_TURN, MAX_BYTES, MAX_EVENTS,
};
use paperchess::lichess::LichessTimings;

fn timings() -> LichessTimings {
    LichessTimings {
        read_timeout: Duration::from_millis(50),
        idle_limit: Duration::from_secs(5),
        backoff_base: Duration::from_millis(20),
        request_timeout: Duration::from_secs(5),
        ..LichessTimings::default()
    }
}

fn net(fake: &FakeLichess) -> Net {
    Net::new(&fake.url(), timings()).expect("net")
}

fn spec(path: &str) -> StreamSpec {
    StreamSpec {
        path: ApiPath::new(path).expect("path"),
        form: None,
        token: Token::new("lip_test"),
        idle_limit: None,
    }
}

fn req(priority: Priority, path: &str) -> Request {
    Request {
        priority,
        method: Method::Get,
        path: ApiPath::new(path).expect("path"),
        token: None,
    }
}

/// Collect events until `done` says stop or `timeout` passes.
fn collect(
    net: &mut Net,
    timeout: Duration,
    mut done: impl FnMut(&[NetEvent]) -> bool,
) -> Vec<NetEvent> {
    let end = Instant::now() + timeout;
    let mut all = Vec::new();
    while Instant::now() < end {
        all.extend(net.drain(EVENTS_PER_TURN));
        if done(&all) {
            break;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    all
}

fn poll_readable(fd: i32) -> bool {
    let mut p = libc::pollfd {
        fd,
        events: libc::POLLIN,
        revents: 0,
    };
    // SAFETY: one valid pollfd, no wait.
    unsafe { libc::poll(&mut p, 1, 0) > 0 && p.revents & libc::POLLIN != 0 }
}

#[test]
fn a_foreign_base_cannot_build_a_net() {
    for bad in ["http://example.com", "http://localhost:80", "ftp://x"] {
        assert!(
            matches!(Net::new(bad, timings()), Err(NetError::BadRequest)),
            "{bad}"
        );
    }
}

#[test]
fn a_stream_delivers_opened_lines_keepalives_and_closed_with_its_generation() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/event",
        Reply::stream(vec![
            Step::Line("{\"type\":\"gameStart\"}".into()),
            Step::Keepalive,
            Step::Line("{\"type\":\"gameFinish\"}".into()),
        ]),
    );
    let mut net = net(&fake);
    let gen = net.start_stream(StreamKind::Events, spec("/api/stream/event"));
    assert_eq!(net.current_gen(StreamKind::Events), Some(gen));
    let events = collect(&mut net, Duration::from_secs(5), |e| {
        e.iter().any(|x| {
            matches!(
                x,
                NetEvent::Stream {
                    event: StreamEvent::Closed,
                    ..
                }
            )
        })
    });
    let kinds: Vec<&str> = events
        .iter()
        .map(|e| match e {
            NetEvent::Stream {
                kind: StreamKind::Events,
                gen: g,
                event,
            } if *g == gen => match event {
                StreamEvent::Opened => "opened",
                StreamEvent::Line(_) => "line",
                StreamEvent::Keepalive => "keepalive",
                StreamEvent::Closed => "closed",
                StreamEvent::Failed(_) => "failed",
            },
            _ => "other",
        })
        .collect();
    assert_eq!(kinds, ["opened", "line", "keepalive", "line", "closed"]);
    // The token reached the fake as a header, once per stream request.
    assert_eq!(
        fake.requests()[0].header("authorization"),
        Some("Bearer lip_test")
    );
}

#[test]
fn a_stream_that_cannot_open_fails_once_with_its_class() {
    let fake = FakeLichess::start();
    fake.on("GET", "/api/stream/event", Reply::status(401));
    let mut net = net(&fake);
    net.start_stream(StreamKind::Events, spec("/api/stream/event"));
    let events = collect(&mut net, Duration::from_secs(5), |e| !e.is_empty());
    assert!(
        matches!(
            events.as_slice(),
            [NetEvent::Stream {
                event: StreamEvent::Failed(NetError::Status(401)),
                ..
            }]
        ),
        "{events:?}"
    );
}

/// Stale events are dropped: a stream that was replaced can never act (needs the inbox's
/// internals, so it is a test of the module's own).
#[test]
fn replacing_a_stream_drops_what_the_old_one_still_delivers() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/event",
        Reply::stream(vec![Step::Keepalive]).hold_open(),
    );
    let mut net = net(&fake);
    let old = net.start_stream(StreamKind::Events, spec("/api/stream/event"));
    let events = collect(&mut net, Duration::from_secs(5), |e| !e.is_empty());
    assert!(matches!(events[0], NetEvent::Stream { gen, .. } if gen == old));
    let new = net.start_stream(StreamKind::Events, spec("/api/stream/event"));
    assert_ne!(old, new);
    // The old thread's last words, delivered after the replacement.
    net.inject_for_test(NetEvent::Stream {
        kind: StreamKind::Events,
        gen: old,
        event: StreamEvent::Line(serde_json::json!({"type": "gameStart", "stale": true})),
    });
    let events = collect(&mut net, Duration::from_millis(500), |_| false);
    assert!(!events.is_empty(), "the new stream opened");
    for e in &events {
        match e {
            NetEvent::Stream { gen, event, .. } => {
                assert_eq!(*gen, new, "{event:?}");
                assert!(!matches!(event, StreamEvent::Line(_)));
            }
            other => panic!("{other:?}"),
        }
    }
    // A stopped stream's events are dropped too.
    net.stop_stream(StreamKind::Events);
    net.inject_for_test(NetEvent::Stream {
        kind: StreamKind::Events,
        gen: new,
        event: StreamEvent::Keepalive,
    });
    assert!(collect(&mut net, Duration::from_millis(200), |_| false).is_empty());
}

#[test]
fn requests_are_serial_and_moves_go_first() {
    let fake = FakeLichess::start();
    let running = Arc::new(AtomicUsize::new(0));
    let max_running = Arc::new(AtomicUsize::new(0));
    let order = Arc::new(Mutex::new(Vec::<String>::new()));
    for path in ["/slow", "/draw", "/move", "/other"] {
        let (running, max_running, order) = (running.clone(), max_running.clone(), order.clone());
        fake.on_fn("GET", path, move |r| {
            let now = running.fetch_add(1, Ordering::SeqCst) + 1;
            max_running.fetch_max(now, Ordering::SeqCst);
            order.lock().expect("order").push(r.path.clone());
            std::thread::sleep(Duration::from_millis(60));
            running.fetch_sub(1, Ordering::SeqCst);
            Reply::json("{}")
        });
    }
    let mut net = net(&fake);
    let slow = net.submit(req(Priority::Normal, "/slow")).expect("queued");
    assert!(fake
        .wait_for_request("/slow", Duration::from_secs(2))
        .is_some());
    // The worker is busy with /slow. A draw offer, a move and another request queue behind it.
    let draw = net.submit(req(Priority::Action, "/draw")).expect("queued");
    let mv = net.submit(req(Priority::Move, "/move")).expect("queued");
    let other = net.submit(req(Priority::Normal, "/other")).expect("queued");
    let events = collect(&mut net, Duration::from_secs(5), |e| e.len() == 4);
    let ids: Vec<u64> = events
        .iter()
        .filter_map(|e| match e {
            NetEvent::Response { id, result } => {
                assert!(result.as_ref().is_ok_and(|r| r.status == 200));
                Some(*id)
            }
            _ => None,
        })
        .collect();
    assert_eq!(ids, [slow, mv, draw, other]);
    assert_eq!(
        *order.lock().expect("order"),
        ["/slow", "/move", "/draw", "/other"]
    );
    assert_eq!(max_running.load(Ordering::SeqCst), 1, "never two at once");
}

#[test]
fn the_queue_of_one_shot_requests_holds_four() {
    let fake = FakeLichess::start();
    fake.on_fn("GET", "/slow", |_| {
        std::thread::sleep(Duration::from_millis(150));
        Reply::json("{}")
    });
    let net = net(&fake);
    net.submit(req(Priority::Normal, "/slow")).expect("running");
    assert!(fake
        .wait_for_request("/slow", Duration::from_secs(2))
        .is_some());
    for _ in 0..API_QUEUE {
        net.submit(req(Priority::Normal, "/slow")).expect("waiting");
    }
    assert_eq!(net.submit(req(Priority::Move, "/slow")), Err(QueueFull));
}

#[test]
fn a_post_goes_out_with_its_form_and_the_answer_carries_the_status() {
    let fake = FakeLichess::start();
    fake.on("POST", "/api/board/game/g1/move/e2e4", Reply::too_many(75));
    let mut net = net(&fake);
    let id = net
        .submit(Request {
            priority: Priority::Move,
            method: Method::PostForm(vec![("a".into(), "b c".into())]),
            path: ApiPath::new("/api/board/game/g1/move/e2e4").expect("path"),
            token: Token::new("lip_x"),
        })
        .expect("queued");
    let events = collect(&mut net, Duration::from_secs(5), |e| !e.is_empty());
    match &events[..] {
        [NetEvent::Response {
            id: got,
            result: Ok(r),
        }] => {
            assert_eq!(*got, id);
            assert_eq!((r.status, r.retry_after_secs), (429, Some(75)));
        }
        other => panic!("{other:?}"),
    }
    let sent = &fake.requests()[0];
    assert_eq!(sent.body_text(), "a=b%20c");
    assert_eq!(sent.header("authorization"), Some("Bearer lip_x"));
}

#[test]
fn the_wake_pipe_stays_readable_while_events_remain() {
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/s",
        Reply::generated(10, |i| format!("{{\"n\":{i}}}\n").into_bytes()),
    );
    let mut net = net(&fake);
    assert!(!poll_readable(net.wake_fd()));
    net.start_stream(StreamKind::Events, spec("/s"));
    let end = Instant::now() + Duration::from_secs(5);
    while net.queued_events() < 11 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(5));
    }
    assert_eq!(net.queued_events(), 12, "opened, ten lines, closed");
    assert!(poll_readable(net.wake_fd()));
    assert_eq!(net.drain(5).len(), 5);
    assert!(
        poll_readable(net.wake_fd()),
        "events remain, the loop must not sleep"
    );
    assert_eq!(net.drain(64).len(), 7);
    assert!(
        !poll_readable(net.wake_fd()),
        "nothing left, the pipe is empty"
    );
    assert_eq!((net.queued_events(), net.queued_bytes()), (0, 0));
}

#[test]
fn retries_follow_the_backoff_and_a_stopped_stream_does_not_retry() {
    let fake = FakeLichess::start();
    let mut net = net(&fake);
    let t = Instant::now();
    assert_eq!(net.next_due(t), None);
    let due = net.schedule_retry(StreamKind::Game, t);
    // The base is 20 ms: the first delay is 20 ms ±20 %.
    let wait = due.duration_since(t);
    assert!(
        wait >= Duration::from_millis(16) && wait <= Duration::from_millis(24),
        "{wait:?}"
    );
    assert!(net.due_retries(t).is_empty());
    assert!(net.next_due(t).is_some());
    assert_eq!(net.due_retries(due), vec![StreamKind::Game]);
    assert_eq!(net.next_due(due), None, "started: nothing waits");
}

/// A burst of 10,000 lines of 60 KiB: the inbox never holds more than 256 events or 1 MiB, nothing
/// is lost or reordered, and one turn takes at most 64 events.
#[test]
fn a_flood_of_lines_is_bounded_ordered_and_taken_64_per_turn() {
    const LINES: usize = 10_000;
    const LINE_BYTES: usize = 60 * 1024;
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/event",
        Reply::generated(LINES, |i| {
            let head = format!("{{\"n\":{i},\"pad\":\"");
            let mut v = head.into_bytes();
            v.resize(LINE_BYTES - 3, b'x');
            v.extend_from_slice(b"\"}\n");
            v
        }),
    );
    let mut net = net(&fake);
    net.start_stream(StreamKind::Events, spec("/api/stream/event"));
    let (mut next, mut max_events, mut max_bytes, mut max_turn) = (0usize, 0, 0, 0);
    let end = Instant::now() + Duration::from_secs(300);
    let mut closed = false;
    while !closed && Instant::now() < end {
        // A slow loop: the readers must wait for it.
        std::thread::sleep(Duration::from_millis(2));
        max_events = max_events.max(net.queued_events());
        max_bytes = max_bytes.max(net.queued_bytes());
        let turn = net.drain(EVENTS_PER_TURN);
        max_turn = max_turn.max(turn.len());
        for e in turn {
            match e {
                NetEvent::Stream {
                    event: StreamEvent::Line(v),
                    ..
                } => {
                    assert_eq!(v["n"], next, "in order, none lost");
                    next += 1;
                }
                NetEvent::Stream {
                    event: StreamEvent::Closed,
                    ..
                } => closed = true,
                NetEvent::Stream {
                    event: StreamEvent::Opened,
                    ..
                } => {}
                other => panic!("{other:?}"),
            }
        }
    }
    assert!(closed, "the stream ended after {next} lines");
    assert_eq!(next, LINES);
    assert!(max_events <= MAX_EVENTS, "{max_events} events");
    assert!(max_bytes <= MAX_BYTES, "{max_bytes} bytes");
    assert!(max_turn <= EVENTS_PER_TURN, "{max_turn} in one turn");
    assert!(
        max_bytes > LINE_BYTES,
        "the test did fill the inbox ({max_bytes})"
    );
}
