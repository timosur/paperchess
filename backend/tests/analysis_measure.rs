//! Task 1.3 of `game-analysis`: how many nodes and milliseconds `go depth 12 movetime 2000`
//! needs for each position of a recorded 40-move game. Informational: the numbers are printed
//! (`--nocapture`), nothing about speed is asserted; the tablet is slower by an unknown factor.

use std::io::{BufRead, BufReader, Write};
use std::process::{Command, Stdio};

const ENGINE: &str = "/usr/games/stockfish";

#[test]
fn the_recorded_game_is_legal_and_its_positions_are_timed() {
    use shakmaty::uci::UciMove;
    use shakmaty::{Chess, Position};

    let path = format!(
        "{}/tests/fixtures/analysis/game40.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    let text = std::fs::read_to_string(path).unwrap();
    let moves: Vec<&str> = text.split_whitespace().collect();
    assert_eq!(moves.len(), 80, "40 moves each side");
    let mut pos = Chess::default();
    let mut fens =
        vec![shakmaty::fen::Fen::from_position(&pos, shakmaty::EnPassantMode::Legal).to_string()];
    for m in &moves {
        let mv = m.parse::<UciMove>().unwrap().to_move(&pos).unwrap();
        pos = pos.play(mv).unwrap();
        fens.push(
            shakmaty::fen::Fen::from_position(&pos, shakmaty::EnPassantMode::Legal).to_string(),
        );
    }
    assert!(!pos.is_game_over());

    if !std::path::Path::new(ENGINE).exists() {
        println!("SKIPPED: engine missing");
        return;
    }
    let mut child = Command::new(ENGINE)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let mut out = BufReader::new(child.stdout.take().unwrap());
    let mut send = |s: &str| writeln!(stdin, "{s}").unwrap();
    send("setoption name Threads value 1");
    send("setoption name Hash value 16");
    send("setoption name Skill Level value 20");
    let mut rows: Vec<(u64, u64)> = Vec::new();
    for fen in &fens {
        send(&format!("position fen {fen}"));
        send("go depth 12 movetime 2000");
        let (mut nodes, mut time) = (0, 0);
        let mut line = String::new();
        loop {
            line.clear();
            assert!(out.read_line(&mut line).unwrap() > 0, "engine ended");
            if line.starts_with("bestmove") {
                break;
            }
            let t: Vec<&str> = line.split_whitespace().collect();
            if t.first() == Some(&"info") && t.contains(&"score") {
                for w in t.windows(2) {
                    match w[0] {
                        "nodes" => nodes = w[1].parse().unwrap_or(nodes),
                        "time" => time = w[1].parse().unwrap_or(time),
                        _ => {}
                    }
                }
            }
        }
        rows.push((nodes, time));
    }
    send("quit");
    let _ = child.wait();
    let mut ms: Vec<u64> = rows.iter().map(|r| r.1).collect();
    let mut nodes: Vec<u64> = rows.iter().map(|r| r.0).collect();
    ms.sort_unstable();
    nodes.sort_unstable();
    let n = rows.len();
    println!(
        "positions {n}; ms: total {} avg {} median {} p90 {} max {}; nodes: median {} max {}",
        ms.iter().sum::<u64>(),
        ms.iter().sum::<u64>() / n as u64,
        ms[n / 2],
        ms[n * 9 / 10],
        ms[n - 1],
        nodes[n / 2],
        nodes[n - 1]
    );
    assert_eq!(n, 81);
}
