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

#[test]
fn the_lichess_texts_are_the_spec_strings() {
    assert_eq!(SIGNIN_WAITING, "Waiting for you…");
    assert_eq!(SIGNIN_LOG_IN, "Log in on Lichess, then tap Authorize.");
    assert_eq!(SIGNING_IN, "Signing in…");
    assert_eq!(SIGNIN_DENIED, "Sign-in was cancelled on Lichess.");
    assert_eq!(SIGNIN_TIMED_OUT, "Sign-in timed out. Start again.");
    assert_eq!(
        SIGNIN_COULD_NOT_START,
        "Sign-in could not start on this tablet."
    );
    assert_eq!(
        SIGNIN_NO_ADDRESS,
        "The tablet has no network address. Connect it to Wi-Fi and try again."
    );
    assert_eq!(
        SIGNIN_NOTHING_REACHED,
        "Nothing has reached the tablet yet. Your phone must be on the same Wi-Fi as the tablet."
    );
    assert_eq!(SIGNED_IN, "Signed in.");
    assert_eq!(signed_in_as("Alice"), "Signed in as Alice");
    assert_eq!(SIGNED_OUT, "Signed out.");
    assert_eq!(
        SIGNED_OUT_NOT_REVOKED,
        "Signed out on this tablet. Lichess could not be reached to revoke the token: revoke it at lichess.org/account/oauth/token."
    );
    assert_eq!(COULD_NOT_SIGN_OUT, "Could not sign out. Try again.");
    assert_eq!(TOKEN_INVALID, "Your Lichess sign-in is no longer valid.");
    assert_eq!(
        LICHESS_MENU_SIGNED_OUT,
        "Sign in to play on Lichess. Offline play does not need an account."
    );
    assert_eq!(NO_CONNECTION, "No connection to Lichess.");
}

/// lichess-game: the texts of the lock at start.
#[test]
fn the_lock_texts() {
    assert_eq!(RESUMING, "Resuming your Lichess game…");
    assert_eq!(
        offline_locked(30),
        "Offline play will be available again in about 30 min."
    );
    assert_eq!(
        GAME_MUST_HAVE_ENDED,
        "This Lichess game must have ended by now. Open lichess.org to see the result."
    );
    assert_eq!(SEEK_ENDED, "The seek ended when the app closed.");
    assert_eq!(
        GAME_NOT_STARTED,
        "The game could not be started: the tablet could not save its state."
    );
}

/// lichess-network: Rate limited… — the minutes in the text.
#[test]
fn rate_limited_names_the_minutes() {
    assert_eq!(
        rate_limited(1),
        "Lichess asked the app to wait. Trying again in about 1 min."
    );
    assert_eq!(
        rate_limited(3),
        "Lichess asked the app to wait. Trying again in about 3 min."
    );
}

/// lichess-seek: the texts of the seek.
#[test]
fn the_seek_texts() {
    assert_eq!(SEEK_CANCELLED, "Seek cancelled.");
    assert_eq!(SEEK_NO_OPPONENT, "No opponent was found. Try again.");
    assert_eq!(
        SEEK_NO_OPPONENT_20,
        "No opponent was found in 20 minutes. Try again."
    );
    assert_eq!(
        SEEK_COULD_NOT_START,
        "Could not start the seek. Check the connection."
    );
    assert_eq!(SEEK_REFUSED, "Lichess refused the seek.");
    assert_eq!(SEEK_LOST, "The seek was cancelled.");
    assert_eq!(
        SEEK_ASLEEP,
        "The seek ended while the tablet was asleep. Seek again."
    );
}
