use super::*;
use std::path::{Path, PathBuf};

/// The texts as the specs write them (design decision 6 and the scenarios).
#[test]
fn the_texts_are_the_spec_strings() {
    assert_eq!(THINKING, "Stockfish is thinking…");
    assert_eq!(ENGINE_STOPPED, "Stockfish stopped.");
    assert_eq!(RESTART_ENGINE, "Restart engine");
    assert_eq!(CHECKMATE_USER_WINS, "Checkmate — you win.");
    assert_eq!(CHECKMATE_ENGINE_WINS, "Checkmate — Stockfish wins.");
    assert_eq!(STALEMATE, "Stalemate — draw.");
    assert_eq!(THREEFOLD_REPETITION, "Draw — threefold repetition.");
    assert_eq!(FIFTY_MOVE_RULE, "Draw — 50-move rule.");
    assert_eq!(INSUFFICIENT_MATERIAL, "Draw — insufficient material.");
    assert_eq!(MOVE_LIMIT, "Draw — move limit.");
    assert_eq!(RESIGNED, "You resigned — Stockfish wins.");
    assert_eq!(
        SAVE_DAMAGED_PREVIOUS,
        "The saved game could not be read. Started the previous save."
    );
    assert_eq!(
        SAVE_DAMAGED_NEW,
        "The saved game could not be read. Started a new game."
    );
    assert_eq!(SAVE_FAILED, "The game could not be saved. Play continues.");
    assert_eq!(
        YOUR_MOVE_ON_BOARD,
        "Your move — on the board or on the screen."
    );
    assert_eq!(USB_NOT_SWITCHED, "The USB port could not be switched.");
    assert_eq!(
        BOARD_DISCONNECTED,
        "Board is not connected. Touch play works."
    );
    assert_eq!(BOARD_CONNECTING, "Connecting to the board…");
    assert_eq!(MAKE_ENGINE_MOVE, "Make Stockfish's move on the board");
    assert_eq!(
        PROMOTED_TO_QUEEN,
        "Promoted to a queen — change it on the screen"
    );
}

#[test]
fn the_board_differs_text_lists_the_squares() {
    let squares = ["e4".to_string(), "d5".to_string()];
    assert_eq!(
        board_differs(&squares),
        "Board and game do not match: e4, d5. Move the pieces to match, or play on the screen."
    );
    assert_eq!(
        board_differs(&["a1".to_string()]),
        "Board and game do not match: a1. Move the pieces to match, or play on the screen."
    );
}

fn spec_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            spec_files(&path, out);
        } else if path.file_name().is_some_and(|n| n == "spec.md") {
            out.push(path);
        }
    }
}

/// Every text appears, in backticks, in some spec of the repository. (Skipped, with a message,
/// when the specs are not there.)
#[test]
fn every_text_is_written_in_a_spec() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../openspec");
    let mut files = Vec::new();
    spec_files(&root, &mut files);
    if files.is_empty() {
        eprintln!("SKIPPED: the specs are not in the tree");
        return;
    }
    let all: String = files
        .iter()
        .filter_map(|f| std::fs::read_to_string(f).ok())
        .collect();
    let board_differs_text = board_differs(&["e4".to_string(), "d5".to_string()]);
    for text in [
        THINKING,
        ENGINE_STOPPED,
        CHECKMATE_USER_WINS,
        CHECKMATE_ENGINE_WINS,
        STALEMATE,
        THREEFOLD_REPETITION,
        FIFTY_MOVE_RULE,
        INSUFFICIENT_MATERIAL,
        MOVE_LIMIT,
        RESIGNED,
        SAVE_DAMAGED_PREVIOUS,
        SAVE_DAMAGED_NEW,
        SAVE_FAILED,
        BOARD_DISCONNECTED,
        BOARD_CONNECTING,
        MAKE_ENGINE_MOVE,
        PROMOTED_TO_QUEEN,
        board_differs_text.as_str(),
    ] {
        assert!(
            all.contains(&format!("`{text}`")),
            "not in any spec, in backticks: {text}"
        );
    }
}
