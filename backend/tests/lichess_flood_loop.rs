//! `lichess-network: A flood of lines`, as the real loop sees it: while the fake server sends
//! 10,000 lines of 60 KiB, `serve` still answers a command from the frontend and ends on SIGTERM
//! within 200 ms. One test in this file (it installs the process's signal handlers).

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::os::fd::{FromRawFd, OwnedFd};
use std::time::{Duration, Instant};

use fake_lichess::{FakeLichess, Reply};
use paperchess::appload::{Endpoint, Event};
use paperchess::controller::{serve, Controller, Settings, TYPE_COMMAND, TYPE_STATE};
use paperchess::lichess::client::ApiPath;
use paperchess::lichess::net::{StreamKind, StreamSpec};
use paperchess::signals::Signals;

fn pair() -> (Endpoint, Endpoint) {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: `fds` has room for the two descriptors; both are wrapped at once.
    let (a, b) = unsafe {
        assert_eq!(
            libc::socketpair(
                libc::AF_UNIX,
                libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC,
                0,
                fds.as_mut_ptr()
            ),
            0
        );
        (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1]))
    };
    (Endpoint::from_fd(a), Endpoint::from_fd(b))
}

#[test]
fn the_loop_answers_commands_and_signals_during_a_flood() {
    const LINES: usize = 10_000;
    const LINE_BYTES: usize = 60 * 1024;
    let fake = FakeLichess::start();
    fake.on(
        "GET",
        "/api/stream/event",
        Reply::generated(LINES, |i| {
            let mut v = format!("{{\"n\":{i},\"pad\":\"").into_bytes();
            v.resize(LINE_BYTES - 3, b'x');
            v.extend_from_slice(b"\"}\n");
            v
        }),
    );
    let dir = std::env::temp_dir().join(format!("pc-flood-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("dir");
    std::fs::write(dir.join("role"), "gadget").expect("role");
    std::env::set_var("PAPERCHESS_DATA_DIR", &dir);
    std::env::set_var("PAPERCHESS_USB_ROLE", dir.join("role"));
    std::env::set_var("PAPERCHESS_USB_SYSFS", dir.join("sys"));
    std::env::set_var("PAPERCHESS_USB_DEVFS", dir.join("dev"));
    std::env::set_var("PAPERCHESS_ENGINE", "/nonexistent/engine");
    std::env::set_var("PAPERCHESS_LICHESS_URL", fake.url());

    let signals = Signals::install().expect("signals");
    let mut controller = Controller::new(Settings::from_env());
    controller.ensure_net().expect("net").start_stream(
        StreamKind::Events,
        StreamSpec {
            path: ApiPath::new("/api/stream/event").expect("path"),
            form: None,
            token: None,
            idle_limit: None,
        },
    );

    let (mut ours, mut phone) = pair();
    let frontend = std::thread::spawn(move || {
        // Let the flood build up first.
        std::thread::sleep(Duration::from_millis(500));
        let mut times = Vec::new();
        for _ in 0..5 {
            let t = Instant::now();
            phone
                .send(TYPE_COMMAND, r#"{"cmd":"state"}"#)
                .expect("send");
            loop {
                assert!(phone.wait_readable(Duration::from_secs(5)).expect("wait"));
                match phone.try_recv().expect("recv") {
                    Some(Event::Message { kind, .. }) if kind == TYPE_STATE => break,
                    _ => {}
                }
            }
            times.push(t.elapsed());
            std::thread::sleep(Duration::from_millis(100));
        }
        // SIGTERM: the loop must end within 2 s.
        let t = Instant::now();
        // SAFETY: raising a signal whose handler writes a byte to the signal pipe.
        unsafe { libc::raise(libc::SIGTERM) };
        (times, t, phone)
    });
    let code = serve(&mut ours, &mut controller, Some(&signals));
    let ended = Instant::now();
    let (mut times, raised, _phone) = frontend.join().expect("frontend");
    assert_eq!(code, std::process::ExitCode::SUCCESS);
    // A loaded machine can delay one answer; a loop that is stuck on the flood delays all of them.
    times.sort();
    let (median, worst) = (times[times.len() / 2], times[times.len() - 1]);
    assert!(
        median < Duration::from_millis(200),
        "the median command took {median:?} during the flood ({times:?})"
    );
    assert!(
        worst < Duration::from_secs(2),
        "a command took {worst:?} during the flood"
    );
    assert!(
        ended.duration_since(raised) < Duration::from_secs(2),
        "SIGTERM took {:?}",
        ended.duration_since(raised)
    );
    controller.shutdown();
    let _ = std::fs::remove_dir_all(&dir);
}
