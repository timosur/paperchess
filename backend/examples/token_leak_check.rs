//! Helper of the test `lichess_leak.rs` (`lichess-auth: The token never leaks`); not shipped.
//!
//! It runs the code that handles a token through every kind of failure (401, 429, 500, a dropped
//! connection, bad JSON) against a fake Lichess, and logs everything the way the backend logs:
//! with `eprintln!` of the errors, their `Display` and `Debug`, and of every value that holds a
//! token, a code or a verifier. The test then looks for the canary in standard error and in the
//! data directory. Arguments: `<fake url> <data dir>`; environment: `CANARY_TOKEN`,
//! `CANARY_CODE`, `CANARY_VERIFIER`.

use std::time::{Duration, Instant};

use paperchess::lichess::auth::AuthEvent;
use paperchess::lichess::client::{ApiPath, Base, Client, Token};
use paperchess::lichess::net::{Method, Net, Priority, Request, StreamKind, StreamSpec};
use paperchess::lichess::oauth::Session;
use paperchess::lichess::token;
use paperchess::lichess::LichessTimings;

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let (url, dir) = (
        args.get(1).cloned().unwrap_or_default(),
        args.get(2).cloned().unwrap_or_default(),
    );
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let (canary, code, verifier) = (
        env("CANARY_TOKEN"),
        env("CANARY_CODE"),
        env("CANARY_VERIFIER"),
    );
    let dir = std::path::PathBuf::from(dir);
    let timings = LichessTimings {
        read_timeout: Duration::from_millis(50),
        request_timeout: Duration::from_secs(5),
        ..LichessTimings::default()
    };
    let Ok(base) = Base::parse(&url) else {
        eprintln!("paperchess: bad base");
        std::process::exit(2);
    };
    let client = Client::new(base, timings);
    let Some(token) = Token::new(&canary) else {
        eprintln!("paperchess: bad canary");
        std::process::exit(2);
    };
    let session = Session::from_parts(&verifier, "STATE_X", "NONCE_X");

    // The file: written, loaded, printed.
    match token::save(&dir, &token, 1) {
        Ok(()) => eprintln!("paperchess: token file written"),
        Err(e) => eprintln!("paperchess: token file: {e}"),
    }
    eprintln!("paperchess: loaded {:?}", token::load(&dir));

    // The exchange and the account, once for each kind of failure.
    for round in 0..5 {
        let result = token::complete(
            &client,
            &dir,
            &code,
            &verifier,
            "http://127.0.0.1:1/callback",
            0,
        );
        match &result {
            Ok(done) => eprintln!("paperchess: signed in {done:?}"),
            Err(e) => eprintln!("paperchess: sign-in failed: {e:?} / {}", e.text()),
        }
        eprintln!(
            "paperchess: account name {:?}",
            token::account_name(&client, &token)
        );
        let reply = client.get(&ApiPath::new("/api/account").expect("path"), Some(&token));
        eprintln!("paperchess: round {round}: {reply:?}");
        if let Err(e) = &reply {
            eprintln!("paperchess: error {e} / {e:?}");
        }
        if let Ok(r) = reply {
            eprintln!("paperchess: {:?}", r.success());
        }
    }

    // The inbox: a request and a stream with the token, for each failure.
    let mut net = Net::new(&url, timings).expect("net");
    let spec = StreamSpec {
        path: ApiPath::new("/api/stream/event").expect("path"),
        form: Some(vec![
            ("code".into(), code.clone()),
            ("code_verifier".into(), verifier.clone()),
        ]),
        token: Some(token.clone()),
        idle_limit: None,
    };
    eprintln!("paperchess: spec {spec:?}");
    let request = Request {
        priority: Priority::Move,
        method: Method::PostForm(vec![("code".into(), code.clone())]),
        path: ApiPath::new("/api/board/game/g/move/e2e4").expect("path"),
        token: Some(token.clone()),
    };
    eprintln!("paperchess: request {request:?}");
    for _ in 0..5 {
        let _ = net.submit(request.clone());
        net.start_stream(StreamKind::Events, spec.clone());
        let end = Instant::now() + Duration::from_millis(400);
        while Instant::now() < end {
            for ev in net.drain(64) {
                eprintln!("paperchess: event {ev:?}");
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    // The values of the sign-in.
    eprintln!("paperchess: session {session:?} {session:#?}");
    let ev = AuthEvent::Reached;
    eprintln!("paperchess: auth {ev:?}");
    eprintln!("paperchess: token {token:?} {token:#?}");
    eprintln!("paperchess: client {client:?}");
}
