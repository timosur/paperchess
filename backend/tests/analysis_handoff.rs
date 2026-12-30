//! What `local-puzzles` needs from `game-analysis`, through the public API only: for a stored
//! game and its analysis file, the marks with the position before the move, the move played and
//! the better move; and a reader of version 1 that refuses another version.

use paperchess::analysis::marks::marks;
use paperchess::analysis::score::Class;
use paperchess::analysis::store::{self, AnalysisFile, Loaded, Position};
use paperchess::analysis::uci::Score;
use paperchess::archive::{Colour, Entry, GameResult, Reason, Source};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color};
use std::fs;
use std::path::PathBuf;

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// 1. e4 e5 2. Qh5 Nc6, the user plays White.
fn game() -> Entry {
    Entry {
        version: 1,
        id: "00ab00ab00ab00ab".to_string(),
        source: Source::Stockfish,
        colour: Colour::White,
        strength: 1800,
        start_fen: START.to_string(),
        moves: ["e2e4", "e7e5", "d1h5", "b8c6"]
            .iter()
            .map(|m| m.to_string())
            .collect(),
        result: GameResult::Unfinished,
        reason: Reason::Left,
        ended_at: 1,
    }
}

fn scored(cp: i32, best: &str, pv: &[&str]) -> Position {
    let pv: Vec<String> = pv.iter().map(|m| m.to_string()).collect();
    Position::scored(Score::Cp(cp), best, &pv)
}

/// The engine finds 2. Qh5 a blunder: after it Black, to move, is far ahead.
fn analysis(entry: &Entry) -> AnalysisFile {
    let mut file = AnalysisFile::new(entry, "Stockfish");
    file.positions = vec![
        scored(30, "e2e4", &["e2e4", "e7e5"]),
        scored(-30, "e7e5", &["e7e5", "g1f3"]),
        scored(30, "g1f3", &["g1f3", "b8c6"]),
        scored(1500, "g8f6", &["g8f6"]),
        scored(-1500, "g1f3", &["g1f3"]),
    ];
    file
}

struct Tmp(PathBuf);

impl Tmp {
    fn new(name: &str) -> Tmp {
        let dir =
            std::env::temp_dir().join(format!("paperchess-handoff-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        Tmp(dir)
    }
}

impl Drop for Tmp {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn a_later_reader_gets_the_position_the_move_played_and_the_better_move_of_each_mark() {
    let entry = game();
    let tmp = Tmp::new("marks");
    // Through the file, as a later change would read it.
    store::write(&tmp.0, &analysis(&entry)).unwrap();
    let Loaded::Good(file) = store::load(&tmp.0, &entry) else {
        panic!("the file written is read back");
    };
    let found = marks(&entry, &file, Color::White);
    assert_eq!(found.len(), 1, "one mark: the queen move");
    let m = &found[0];
    assert_eq!((m.ply, m.number, m.black), (2, 2, false));
    assert_eq!(m.class, Class::Blunder);
    assert_eq!((m.san.as_str(), m.best_san.as_str()), ("Qh5", "Nf3"));
    assert_eq!(
        (m.played_uci.as_str(), m.best_uci.as_str()),
        ("d1h5", "g1f3")
    );
    // The FEN is the position before the move, and both moves are legal in it.
    assert_eq!(
        m.fen,
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    );
    let pos: Chess = m
        .fen
        .parse::<Fen>()
        .unwrap()
        .into_position(CastlingMode::Standard)
        .unwrap();
    for uci in [&m.played_uci, &m.best_uci] {
        assert!(
            uci.parse::<UciMove>().unwrap().to_move(&pos).is_ok(),
            "{uci}"
        );
    }
    // The engine's line for that position is in the file: the solution of a puzzle.
    assert_eq!(file.positions[2].best.as_deref(), Some("g1f3"));
    assert_eq!(file.positions[2].pv, ["g1f3", "b8c6"]);
}

#[test]
fn a_reader_of_version_one_refuses_another_version_and_sets_the_file_aside() {
    let entry = game();
    for version in [
        serde_json::json!(2),
        serde_json::json!("1"),
        serde_json::json!(0),
    ] {
        let tmp = Tmp::new("version");
        store::write(&tmp.0, &analysis(&entry)).unwrap();
        let path = tmp
            .0
            .join(store::ANALYSIS_DIR)
            .join(format!("{}.json", entry.id));
        let mut value: serde_json::Value =
            serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        assert_eq!(value["version"], 1);
        value["version"] = version;
        fs::write(&path, serde_json::to_vec(&value).unwrap()).unwrap();
        assert_eq!(store::load(&tmp.0, &entry), Loaded::Absent);
        assert!(!path.exists());
        assert!(path.with_extension("json.damaged").exists());
    }
}
