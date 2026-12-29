//! Engine availability. Engine tests use `/usr/games/stockfish`; when it is missing (or hidden
//! with `PAPERCHESS_NO_ENGINE=1`) they skip and say so in the output — run with `--nocapture`
//! to see it. Later engine tests start with `engine_path()` the same way.

use std::io::{Read, Write};
use std::process::{Command, Stdio};

const ENGINE: &str = "/usr/games/stockfish";

/// The engine path, or `None` after printing the explicit skip message.
fn engine_path() -> Option<&'static str> {
    if std::env::var_os("PAPERCHESS_NO_ENGINE").is_some() || !std::path::Path::new(ENGINE).exists()
    {
        println!("SKIPPED: engine missing ({ENGINE} not available or hidden)");
        return None;
    }
    Some(ENGINE)
}

#[test]
fn engine_answers_uci() {
    let Some(path) = engine_path() else { return };
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start engine");
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(b"uci\nquit\n")
        .expect("write");
    let mut out = String::new();
    child
        .stdout
        .take()
        .expect("stdout")
        .read_to_string(&mut out)
        .expect("read");
    child.wait().expect("wait");
    assert!(out.contains("uciok"), "no uciok in {out:?}");
}
