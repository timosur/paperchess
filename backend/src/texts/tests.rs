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

// ---- the archive rows ----

mod rows {
    use crate::archive::{Colour, GameResult, Reason, Source, Summary};
    use crate::texts::*;

    // 2026-12-30 12:00:00 UTC
    const NOW: u64 = 1_798_632_000;

    fn s(colour: Colour, result: GameResult, reason: Reason, plies: usize, at: u64) -> Summary {
        Summary {
            id: "0".repeat(16),
            source: Source::Stockfish,
            colour,
            strength: 1800,
            result,
            reason,
            plies,
            ended_at: at,
        }
    }

    #[test]
    fn civil_dates() {
        assert_eq!(civil_date(0), (1970, 1, 1));
        assert_eq!(civil_date(951_782_400), (2000, 2, 29));
        assert_eq!(civil_date(951_868_800), (2000, 3, 1));
        assert_eq!(civil_date(1_709_164_800), (2024, 2, 29));
        assert_eq!(civil_date(1_709_251_200), (2024, 3, 1));
        // 1900 and 2100 are no leap years.
        assert_eq!(civil_date(4_102_444_800), (2100, 1, 1));
        assert_eq!(civil_date(4_107_456_000), (2100, 2, 28));
        assert_eq!(civil_date(4_107_542_400), (2100, 3, 1));
        assert_eq!(civil_date(1_704_067_199), (2023, 12, 31));
        assert_eq!(civil_date(1_704_067_200), (2024, 1, 1));
        assert_eq!(civil_date(NOW), (2026, 12, 30));
        assert!(civil_date(u64::MAX / 2).0 > 1_000_000);
    }

    #[test]
    fn dates_in_this_year_another_year_and_before_2024() {
        assert_eq!(date_text(NOW - 2 * 86_400, NOW).as_deref(), Some("28 Dec"));
        assert_eq!(date_text(NOW, NOW).as_deref(), Some("30 Dec"));
        // 2025-12-30 12:00 UTC
        assert_eq!(
            date_text(NOW - 365 * 86_400, NOW).as_deref(),
            Some("30 Dec 2025")
        );
        assert_eq!(
            date_text(1_709_164_800, NOW).as_deref(),
            Some("29 Feb 2024")
        );
        assert_eq!(
            date_text(FIRST_PLAUSIBLE_TIME, NOW).as_deref(),
            Some("1 Jan 2024")
        );
        assert_eq!(date_text(FIRST_PLAUSIBLE_TIME - 1, NOW), None);
        assert_eq!(date_text(0, NOW), None);
    }

    #[test]
    fn row_texts() {
        let mut lost = s(
            Colour::Black,
            GameResult::White,
            Reason::Checkmate,
            31,
            NOW - 2 * 86_400,
        );
        lost.strength = 2100;
        assert_eq!(row_result(&lost), "You lost — checkmate");
        assert_eq!(
            row_detail(&lost, NOW),
            "Stockfish · 2100 · You played Black · 16 moves · 28 Dec"
        );
    }

    #[test]
    fn every_result_text_for_white_and_for_black() {
        for (colour, mine, theirs) in [
            (Colour::White, GameResult::White, GameResult::Black),
            (Colour::Black, GameResult::Black, GameResult::White),
        ] {
            assert_eq!(
                row_result(&s(colour, mine, Reason::Checkmate, 9, 0)),
                "You won — checkmate"
            );
            assert_eq!(
                row_result(&s(colour, theirs, Reason::Checkmate, 9, 0)),
                "You lost — checkmate"
            );
            assert_eq!(
                row_result(&s(colour, theirs, Reason::Resigned, 9, 0)),
                "You resigned"
            );
        }
        let draw = |r| row_result(&s(Colour::White, GameResult::Draw, r, 9, 0));
        assert_eq!(draw(Reason::Stalemate), "Draw — stalemate");
        assert_eq!(draw(Reason::Repetition), "Draw — threefold repetition");
        assert_eq!(draw(Reason::FiftyMove), "Draw — 50-move rule");
        assert_eq!(draw(Reason::Insufficient), "Draw — insufficient material");
        assert_eq!(draw(Reason::MoveLimit), "Draw — move limit");
    }

    #[test]
    fn an_unfinished_game() {
        let u = s(Colour::White, GameResult::Unfinished, Reason::Left, 12, NOW);
        assert_eq!(row_result(&u), "Not finished");
        assert_eq!(
            row_detail(&u, NOW),
            "Stockfish · 1800 · You played White · 6 moves · 30 Dec"
        );
    }

    #[test]
    fn move_counts_and_a_missing_date() {
        let d = |plies, at| {
            row_detail(
                &s(
                    Colour::White,
                    GameResult::Draw,
                    Reason::Stalemate,
                    plies,
                    at,
                ),
                NOW,
            )
        };
        assert_eq!(d(1, 0), "Stockfish · 1800 · You played White · 1 move");
        assert_eq!(d(2, 0), "Stockfish · 1800 · You played White · 1 move");
        assert_eq!(d(3, 0), "Stockfish · 1800 · You played White · 2 moves");
        assert_eq!(d(0, 0), "Stockfish · 1800 · You played White · 0 moves");
        assert!(d(32, NOW).ends_with("16 moves · 30 Dec"));
        let mut max = s(Colour::White, GameResult::Draw, Reason::Stalemate, 4, 0);
        max.strength = 20;
        assert!(row_detail(&max, NOW).starts_with("Stockfish · Max · "));
    }
}

#[test]
fn the_analysis_texts_are_the_spec_strings() {
    assert_eq!(
        ANALYSIS_LICHESS_OPEN,
        "Analysis is not available while a Lichess game is open."
    );
    assert_eq!(ANALYSIS_NO_ENGINE, "Stockfish is not available.");
    assert_eq!(
        ANALYSIS_ENGINE_BUSY,
        "Stockfish is playing its move. Try again in a moment."
    );
    assert_eq!(
        ANALYSIS_FAILED,
        "Stockfish stopped. Tap Analyse to try again."
    );
    assert_eq!(ANALYSIS_NOT_SAVED, "The analysis could not be saved.");
    assert_eq!(NO_MISTAKES, "No mistakes found.");
}

#[test]
fn the_progress_line_has_the_time_only_when_it_is_known() {
    assert_eq!(analysing(1, 81, None), "Analysing… 1 of 81");
    assert_eq!(
        analysing(23, 81, Some(60)),
        "Analysing… 23 of 81 · about 60 s left"
    );
    assert_eq!(
        analysing(3, 161, Some(130)),
        "Analysing… 3 of 161 · about 2 min 30 s left"
    );
    assert_eq!(
        analysis_stopped(40, 81),
        "Analysis stopped at 40 of 81. Tap Analyse to go on."
    );
}

#[test]
fn a_mark_reads_as_the_spec_says() {
    assert_eq!(
        mark_status(12, false, "Qxf7", "??", "Blunder"),
        "12. Qxf7?? — Blunder"
    );
    assert_eq!(
        mark_status(12, true, "Qxf7", "?", "Mistake"),
        "12… Qxf7? — Mistake"
    );
    assert_eq!(
        mark_row_title(12, false, "Qxf7", "??", "Blunder"),
        "12. Qxf7??  Blunder"
    );
    assert_eq!(
        mark_row_detail("+0.8", "\u{2212}4.1", "Nc3"),
        "You had +0.8, now \u{2212}4.1 · better Nc3"
    );
    assert_eq!(
        mark_better("Nc3", "+0.4", "\u{2212}5.2"),
        "Better: Nc3 (+0.4). After your move: \u{2212}5.2."
    );
}

// ---- puzzles ----

fn puzzle_texts() -> Vec<String> {
    use crate::puzzle::model::Theme;
    let mut v: Vec<String> = [
        PUZZLES,
        NOT_TRIED_YET,
        SOURCE,
        MY_MISTAKES,
        DIFFICULTY,
        EASY,
        MEDIUM,
        HARD,
        EXPERT,
        THEME,
        ANY_THEME,
        NOT_USED_FOR_MY_MISTAKES,
        START,
        HINT,
        TRY_AGAIN,
        NEXT_PUZZLE,
        FLIP_BOARD,
        BACK,
        CORRECT_KEEP_GOING,
        PUZZLE_SOLVED,
        NOT_THE_SOLUTION,
        NOT_THE_SOLUTION_ON_BOARD,
        FROM_YOUR_GAME,
        NO_PUZZLES_MATCH,
        NO_MISTAKE_PUZZLES,
        PUZZLE_FILE_UNREADABLE,
        PUZZLE_LIST_UNREADABLE,
        PROGRESS_UNREADABLE,
        PROGRESS_NOT_SAVED,
        PUZZLES_NOT_SAVED,
        PUZZLES_NOT_AVAILABLE,
        NO_PUZZLES_FROM_GAME,
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    v.extend(Theme::ALL_LIST.iter().map(|t| theme_label(*t).to_string()));
    v
}

#[test]
fn the_puzzle_texts_are_the_spec_strings() {
    assert_eq!(puzzle_progress(41, 7), "Solved 41 · Failed 7");
    assert_eq!(puzzle_progress(0, 0), "Not tried yet");
    assert_eq!(
        puzzle_counts(312, 41, 7),
        "312 puzzles · 41 solved · 7 failed"
    );
    assert_eq!(
        puzzle_opening(true, "Nf3"),
        "White played Nf3. Find the best move for Black."
    );
    assert_eq!(
        puzzle_opening(false, "d5"),
        "Black played d5. Find the best move for White."
    );
    assert_eq!(find_best_move(true), "Find the best move for White.");
    assert_eq!(hint_from("e2"), "Hint: move the piece on e2.");
    assert_eq!(hint_move("e2", "e4"), "Hint: e2 to e4.");
    assert_eq!(puzzle_line(&["e4".into(), "e5".into()]), "Line: e4 e5");
    assert_eq!(puzzle_rating(1544), "Puzzle rating 1544");
    assert_eq!(making_puzzles(3, 12), "Making puzzles… 3 of 12");
    assert_eq!(puzzles_from_game(2), "2 puzzles from this game.");
    assert_eq!(puzzles_from_game(1), "1 puzzle from this game.");
    assert_eq!(puzzles_from_game(0), "No puzzles from this game.");
    assert_eq!(
        making_stopped(3, 7),
        "Making puzzles stopped at 3 of 7. Tap Analyse to go on."
    );
    assert_eq!(
        PUZZLES_NOT_AVAILABLE,
        "Puzzles are not available while a Lichess game is open."
    );
}

#[test]
fn every_puzzle_text_appears_once_in_the_list() {
    let texts = puzzle_texts();
    let mut seen = std::collections::BTreeSet::new();
    for t in &texts {
        assert!(seen.insert(t.clone()), "twice: {t}");
    }
    assert_eq!(texts.len(), 40);
}

#[test]
fn every_puzzle_text_is_written_in_a_spec() {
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
    let mut formatted = vec![
        puzzle_progress(41, 7),
        puzzle_counts(312, 41, 7),
        puzzle_opening(true, "Nf3"),
        find_best_move(true),
        hint_from("e2"),
        hint_move("e2", "e4"),
    ];
    formatted.extend(puzzle_texts());
    // Labels the specs name without backticks around each (the lists of options), and the
    // spec strings that carry a placeholder, are checked by the exact-string test above.
    let labels = [
        SOURCE,
        DIFFICULTY,
        THEME,
        BACK,
        START,
        HINT,
        TRY_AGAIN,
        NEXT_PUZZLE,
        FLIP_BOARD,
    ];
    let mut missing = Vec::new();
    for t in formatted {
        if labels.contains(&t.as_str()) {
            continue;
        }
        let spec_form = t.replace(
            "White played Nf3. Find the best move for Black.",
            "{Side} played {san}. Find the best move for {Side}.",
        );
        if !(all.contains(&format!("`{t}`"))
            || all.contains(&format!("`{spec_form}`"))
            || placeholder_in_spec(&all, &t))
        {
            missing.push(t);
        }
    }
    eprintln!("not in a spec, only in design.md: {missing:?}");
    // Only these are written in design decision 12 and not (yet) in a spec of the change.
    let design_only = [
        NO_MISTAKE_PUZZLES,
        PUZZLE_LIST_UNREADABLE,
        NO_PUZZLES_FROM_GAME,
        NOT_THE_SOLUTION_ON_BOARD,
        PUZZLES_NOT_SAVED,
    ];
    for t in &missing {
        assert!(
            design_only.contains(&t.as_str()),
            "not in any spec, in backticks: {t}"
        );
    }
}

/// A spec string with `{n}`-style placeholders matches the formatted text.
fn placeholder_in_spec(all: &str, text: &str) -> bool {
    all.split('`').any(|piece| {
        piece.contains('{') && {
            let (head, tail) = piece.split_once('{').unwrap_or((piece, ""));
            let tail = tail.rsplit_once('}').map(|(_, t)| t).unwrap_or("");
            !head.is_empty() && text.starts_with(head) && text.ends_with(tail)
        }
    })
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

/// lichess-game: the texts of a move and of the clock.
#[test]
fn the_game_move_texts() {
    assert_eq!(GAME_RECONNECTING, "No connection to Lichess. Reconnecting…");
    assert_eq!(MOVE_NOT_SENT, "Your move was not sent yet. Reconnecting…");
    assert_eq!(MOVE_NOT_PLAYED, "Your move was not played.");
    assert_eq!(MOVE_REFUSED, "Lichess did not accept your move.");
    assert_eq!(
        MOVE_REFUSED_BOARD,
        "Lichess did not accept your move. Move the pieces back to match."
    );
    assert_eq!(TIME_UP_WAITING, "Time is up — waiting for Lichess.");
}

/// lichess-board: the texts of the board in a game.
#[test]
fn the_lichess_board_texts() {
    assert_eq!(
        PROMOTION_PROMPT,
        "Promotion: put the new piece on the board, or pick it on the screen."
    );
    assert_eq!(MAKE_OPPONENT_MOVE, "Make your opponent's move on the board");
    assert_eq!(
        board_differs_clock(&["e4".to_string(), "d5".to_string()]),
        "Board and game do not match: e4, d5. Your clock is running. Move the pieces to match, or play on the screen."
    );
}

/// lichess-game: the texts of the lock at start.
#[test]
fn the_lock_texts() {
    assert_eq!(RESUMING, "Resuming your Lichess game…");
    assert_eq!(
        RESUME_NO_CONNECTION,
        "No connection to Lichess. Your game is still running. Trying again…"
    );
    assert_eq!(
        SIGNIN_AGAIN_GAME,
        "Sign in again to continue your Lichess game."
    );
    assert_eq!(GAME_NOT_RUNNING, "That Lichess game is no longer running.");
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

/// lichess-game: the texts of resign, abort and draws.
#[test]
fn the_game_action_texts() {
    assert_eq!(ACTION_REFUSED, "Lichess did not accept that.");
    assert_eq!(ABORT_REFUSED, "Lichess did not accept that. Try Resign.");
    assert_eq!(ACTION_FAILED, "Lichess did not answer. Try again.");
    assert_eq!(DRAW_OFFERED, "Draw offered.");
    assert_eq!(offers_draw("Bob"), "Bob offers a draw.");
    assert_eq!(has_left("Bob"), "Bob has left the game.");
}

// ---- Maia rows and headers (maia-opponent) ----

mod maia_rows {
    use crate::archive::{Colour, GameResult, Reason, Source, Summary};
    use crate::texts::*;

    // 2026-12-30 12:00:00 UTC
    const NOW: u64 = 1_798_632_000;

    fn maia(colour: Colour, result: GameResult, reason: Reason, plies: usize) -> Summary {
        Summary {
            id: "0".repeat(16),
            source: Source::Maia,
            colour,
            strength: 1500,
            result,
            reason,
            plies,
            ended_at: NOW - 2 * 86_400,
        }
    }

    #[test]
    fn a_maia_row_reads_maia_level() {
        // Spec scenario "A Maia game in the list".
        let m = maia(Colour::White, GameResult::White, Reason::Checkmate, 31);
        assert_eq!(row_result(&m), "You won — checkmate");
        assert_eq!(
            row_detail(&m, NOW),
            "Maia · 1500 · You played White · 16 moves · 28 Dec"
        );
    }

    #[test]
    fn maia_result_texts_name_maia() {
        let lost = maia(Colour::White, GameResult::Black, Reason::Checkmate, 31);
        assert_eq!(result_status(&lost).as_deref(), Some("Checkmate — Maia wins."));
        let resigned = maia(Colour::White, GameResult::Black, Reason::Resigned, 10);
        assert_eq!(result_status(&resigned).as_deref(), Some("You resigned — Maia wins."));
    }

    #[test]
    fn maia_headers_and_export_subjects() {
        assert_eq!(opponent(MAIA, "1500", true), "Maia · 1500 · You play White");
        assert_eq!(
            opponent_played(MAIA, "1500", false),
            "Maia · 1500 · You played Black"
        );
        assert_eq!(
            export_subject(MAIA, "1500", 26),
            "Game against Maia · 1500 · Move 14"
        );
        assert_eq!(
            export_subject_archived(MAIA, "1500", 26, 10),
            "Archived game against Maia · 1500 · Move 10 of 26"
        );
        assert_eq!(MAIA_STOPPED, "Maia stopped.");
        assert_eq!(MAIA_THINKING, "Maia is thinking…");
    }
}
