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

// Task 1.1. What the installed engine says to `uci` (Stockfish 17.1, Debian):
//
//   id name Stockfish 17.1
//   option name Skill Level type spin default 20 min 0 max 20
//   option name UCI_LimitStrength type check default false
//   option name UCI_Elo type spin default 1320 min 1320 max 3190
//
// Calibration, read from `src/search.h` of Stockfish master (2026): "we convert [UCI_Elo] to an
// appropriate skill level, anchored to the Stash engine ... a fit of the Elo results for games
// played between Stockfish at various skill levels and various versions of the Stash engine.
// Skill 0 .. 19 now covers CCRL Blitz Elo from 1320 to 3190, approximately". So the scale is
// CCRL *Blitz*, not a Lichess rating, and `UCI_Elo 1320` is `Skill 0` (the polynomial is clamped
// at 0 there). The same fit gives `Skill Level 2` about 1550 on that scale, not "under 1320".
// Not verified: the version of that comment in Stockfish 17.1 and 18/19 (only master was read).

/// Run the engine with `input` on stdin (ends with `quit`) and return all of its output.
fn run_uci(path: &str, input: &str) -> String {
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start engine");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(input.as_bytes()).expect("write");
    stdin.write_all(b"quit\n").expect("write");
    drop(stdin);
    let mut out = String::new();
    child
        .stdout
        .take()
        .expect("stdout")
        .read_to_string(&mut out)
        .expect("read");
    child.wait().expect("wait");
    out
}

/// The `min` and `max` of a `spin` option in the output of `uci`.
fn spin_range(out: &str, name: &str) -> Option<(i64, i64)> {
    let line = out
        .lines()
        .find(|l| l.starts_with(&format!("option name {name} type spin")))?;
    let word_after = |key: &str| {
        let mut it = line.split_whitespace();
        it.find(|w| *w == key)?;
        it.next()?.parse::<i64>().ok()
    };
    Some((word_after("min")?, word_after("max")?))
}

#[test]
fn engine_reports_an_elo_range_that_holds_the_steps() {
    let Some(path) = engine_path() else { return };
    let out = run_uci(path, "uci\n");
    let (min, max) = spin_range(&out, "UCI_Elo").expect("UCI_Elo line");
    assert!(min <= 1500, "UCI_Elo min {min} above 1500");
    assert!(max >= 2500, "UCI_Elo max {max} below 2500");
    assert!(out.contains("option name UCI_LimitStrength type check"));
    assert!(spin_range(&out, "Skill Level").is_some());
}

/// The `bestmove` of the start position with `options` set, searched for 100 ms.
fn first_move(path: &str, options: &[&str]) -> String {
    let mut input = String::from("uci\n");
    for o in options {
        input.push_str(&format!("setoption name {o}\n"));
    }
    input.push_str("isready\nposition startpos\ngo movetime 100\n");
    // `quit` would stop the search at once; wait for the move first.
    let mut child = Command::new(path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .expect("start engine");
    let mut stdin = child.stdin.take().expect("stdin");
    stdin.write_all(input.as_bytes()).expect("write");
    let reader = std::io::BufReader::new(child.stdout.take().expect("stdout"));
    let mut found = String::new();
    for line in std::io::BufRead::lines(reader).map_while(Result::ok) {
        if let Some(rest) = line.strip_prefix("bestmove ") {
            found = rest.split_whitespace().next().unwrap_or("").to_string();
            break;
        }
    }
    let _ = stdin.write_all(b"quit\n");
    drop(stdin);
    child.wait().expect("wait");
    found
}

/// The twenty moves White has from the start position.
const START_MOVES: [&str; 20] = [
    "a2a3", "a2a4", "b2b3", "b2b4", "c2c3", "c2c4", "d2d3", "d2d4", "e2e3", "e2e4", "f2f3",
    "f2f4", "g2g3", "g2g4", "h2h3", "h2h4", "b1a3", "b1c3", "g1f3", "g1h3",
];

// Task 1.2.
#[test]
fn engine_plays_a_legal_move_with_every_strength_option() {
    let Some(path) = engine_path() else { return };
    let cases: [&[&str]; 4] = [
        &["UCI_LimitStrength value true", "UCI_Elo value 1320"],
        &["UCI_LimitStrength value true", "UCI_Elo value 3190"],
        &["UCI_LimitStrength value false", "Skill Level value 2"],
        &["UCI_LimitStrength value false", "Skill Level value 20"],
    ];
    for options in cases {
        let mv = first_move(path, options);
        assert!(START_MOVES.contains(&mv.as_str()), "{options:?} gave {mv:?}");
    }
}
