//! What was measured on Lichess during planning, kept as fixtures (task 0.1): the examples of the
//! API specification (`lichess-org/api`, `doc/specs/examples/`, commit 96cb4b27) and ten
//! anonymous `GET /api/puzzle/next` answers. A change on Lichess's side shows up here.
//!
//! These tests read files only. The one that asks the real Lichess is `lichess_live.rs`
//! (`#[ignore]`d, never part of `make check`).

use std::fs;
use std::path::PathBuf;

use serde_json::Value;
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Position};

fn dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/lichess")
}

fn load(name: &str) -> Value {
    let text = fs::read_to_string(dir().join(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    serde_json::from_str(&text).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn the_api_examples_are_there_and_have_the_shape_the_app_reads() {
    let full = load("board-streamBoardGameState-gameFull.json");
    assert_eq!(full["type"], "gameFull");
    assert_eq!(full["state"]["type"], "gameState");
    assert!(full["white"].is_object() && full["black"].is_object());

    let state = load("board-streamBoardGameState-gameState.json");
    assert_eq!(state["type"], "gameState");
    assert!(state["moves"].is_string() && state["wtime"].is_number());

    assert_eq!(
        load("board-streamBoardGameState-chatLine.json")["type"],
        "chatLine"
    );
    assert_eq!(
        load("board-streamBoardGameState-opponentGone.json")["type"],
        "opponentGone"
    );
    for name in ["stream-gameStart.json", "stream-gameStart-ai.json"] {
        let v = load(name);
        assert_eq!(v["type"], "gameStart", "{name}");
        assert!(v["game"]["gameId"].is_string(), "{name}");
    }
    for name in ["stream-gameFinish.json", "stream-gameFinish-ai.json"] {
        assert_eq!(load(name)["type"], "gameFinish", "{name}");
    }
    let seek = load("board-createRealTimeSeek.json");
    assert!(seek.is_string() || seek.is_object(), "{seek}");
    let puzzle = load("puzzles-getNewPuzzle.json");
    assert!(puzzle["puzzle"]["solution"].is_array());
}

/// The rule of design 16, checked on every stored puzzle: `puzzle.fen` is the position after
/// `lastMove`, the side to move plays `solution[0]`, and every later solution move is legal in turn.
#[test]
fn anonymous_puzzles_have_a_legal_solution_and_the_fen_is_after_the_last_move() {
    let mut names: Vec<String> = fs::read_dir(dir())
        .expect("fixtures dir")
        .filter_map(|e| e.ok()?.file_name().into_string().ok())
        .filter(|n| n.starts_with("puzzle-next-") || n == "puzzles-getNewPuzzle.json")
        .collect();
    names.sort();
    assert!(
        names.len() >= 11,
        "ten anonymous puzzles and the API example: {names:?}"
    );
    for name in names {
        let v = load(&name);
        let puzzle = &v["puzzle"];
        let fen = puzzle["fen"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}: fen"));
        let mut pos: Chess = fen
            .parse::<Fen>()
            .unwrap_or_else(|e| panic!("{name}: {e}"))
            .into_position(CastlingMode::Standard)
            .unwrap_or_else(|e| panic!("{name}: {e}"));

        let last: UciMove = puzzle["lastMove"]
            .as_str()
            .unwrap_or_else(|| panic!("{name}: lastMove"))
            .parse()
            .unwrap_or_else(|e| panic!("{name}: {e}"));
        let to = match last {
            UciMove::Normal { to, .. } | UciMove::Put { to, .. } => to,
            UciMove::Null => panic!("{name}: null lastMove"),
        };
        assert!(
            pos.board().piece_at(to).is_some(),
            "{name}: the last move's target square is empty"
        );

        let solution = puzzle["solution"].as_array().expect("solution");
        assert!(!solution.is_empty(), "{name}");
        for (i, m) in solution.iter().enumerate() {
            let uci: UciMove = m
                .as_str()
                .unwrap_or_else(|| panic!("{name}: move {i}"))
                .parse()
                .unwrap_or_else(|e| panic!("{name}: move {i}: {e}"));
            let mv = uci
                .to_move(&pos)
                .unwrap_or_else(|e| panic!("{name}: solution move {i} ({m}) is illegal: {e}"));
            pos.play_unchecked(mv);
        }
    }
}
