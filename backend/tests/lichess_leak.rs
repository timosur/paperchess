//! `lichess-auth: The token never leaks`: a helper process (`examples/token_leak_check.rs`) runs
//! the token code against a fake Lichess that answers 401, 429, 500, a dropped connection and bad
//! JSON, with canary values for the token, the code and the verifier, and logs everything the way
//! the backend does. Its standard error and every file in the data directory except
//! `lichess-token` must not hold a canary.
//!
//! The same canary check runs on the backend binary in `lichess_backend_leak.rs` (the Lichess menu
//! and sign-out). The helper stays for the exchange and the requests no screen sends yet (the event
//! stream and the games come in section 4).

#[path = "support/fake_lichess.rs"]
mod fake_lichess;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use fake_lichess::{FakeLichess, Reply, Step};

const TOKEN: &str = "lip_CANARY123";
const CODE: &str = "CODE_CANARY456";
const VERIFIER: &str = "VERIFIER_CANARY789_abcdefghijklmnopqrstuvwxyz";

fn find_helper() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors()
        .map(|a| a.join("examples").join("token_leak_check"))
        .find(|p| p.is_file())
}

//! Build the helper (a no-op when it is current): `cargo test --test lichess_leak` does not build
/// examples, and a stale one would test old code.
fn helper() -> PathBuf {
    let status = Command::new(env!("CARGO"))
        .args(["build", "--example", "token_leak_check", "--manifest-path"])
        .arg(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
        .status()
        .expect("cargo build");
    assert!(status.success());
    find_helper().expect("the helper is built")
}

/// Every failure, in this order; the canary is in the bodies on purpose.
fn failures() -> Vec<Reply> {
    let canary = format!("{{\"error\":\"{TOKEN} {CODE} {VERIFIER}\"}}");
    vec![
        Reply::status(401).body(canary.clone().into_bytes()),
        Reply::too_many(1).body(canary.clone().into_bytes()),
        Reply::status(500).body(canary.clone().into_bytes()),
        Reply::stream(vec![Step::DropMidLine(format!(
            "{{\"access_token\":\"{TOKEN}"
        ))]),
        Reply::json(&format!("{TOKEN} not json {CODE} {VERIFIER}")),
    ]
}

#[test]
fn the_token_never_leaks() {
    let fake = FakeLichess::start();
    for (method, path) in [
        ("POST", "/api/token"),
        ("GET", "/api/account"),
        ("POST", "/api/board/game/g/move/e2e4"),
        ("POST", "/api/stream/event"),
    ] {
        fake.on_seq(method, path, failures());
    }
    let dir = std::env::temp_dir().join(format!("pc-leak-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("dir");
    // Another file in the data directory: it must stay clean too.
    fs::write(dir.join("save"), "{\"version\":1}").expect("save");

    let exe = helper();
    assert!(
        exe.exists(),
        "{} is not built (cargo test builds examples)",
        exe.display()
    );
    let out = Command::new(exe)
        .arg(fake.url())
        .arg(&dir)
        .env("CANARY_TOKEN", TOKEN)
        .env("CANARY_CODE", CODE)
        .env("CANARY_VERIFIER", VERIFIER)
        .output()
        .expect("run the helper");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{stderr}");
    assert!(
        stderr.lines().count() > 20,
        "the helper logged what it did:\n{stderr}"
    );
    assert!(stderr.contains("token file written"), "{stderr}");
    assert!(stderr.contains("Token(<redacted>)"), "{stderr}");
    // Every kind of failure really happened (the helper did not skip them).
    for needle in ["Status(401)", "RateLimited", "Status(500)", "Io", "Refused"] {
        assert!(stderr.contains(needle), "no {needle} in:\n{stderr}");
    }
    let stdout = String::from_utf8_lossy(&out.stdout);

    for canary in [TOKEN, CODE, VERIFIER] {
        assert!(!stderr.contains(canary), "{canary} is in stderr:\n{stderr}");
        assert!(!stdout.contains(canary), "{canary} is in stdout");
    }
    // The data directory: only `lichess-token` may hold the token; nothing holds code or verifier.
    let mut seen = Vec::new();
    for entry in fs::read_dir(&dir).expect("dir").flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let bytes = fs::read(entry.path()).unwrap_or_default();
        let text = String::from_utf8_lossy(&bytes);
        assert!(
            !text.contains(CODE) && !text.contains(VERIFIER),
            "{name} holds the code or the verifier"
        );
        if name != "lichess-token" {
            assert!(!text.contains(TOKEN), "{name} holds the token");
        }
        seen.push(name);
    }
    seen.sort();
    assert_eq!(
        seen,
        ["lichess-token", "save"],
        "no temporary file is left behind"
    );
    assert!(fs::read_to_string(dir.join("lichess-token"))
        .expect("token file")
        .contains(TOKEN));
    let _ = fs::remove_dir_all(&dir);
}
