//! Every text the backend shows the user, in one place. The frontend shows the status line as the
//! backend sends it, so these strings are what the user reads. The tests compare each with the
//! spec text, and the controller and the board code use only these constants.

// ---- the engine ----

/// The status line while the engine is thinking.
pub const THINKING: &str = "Stockfish is thinking…";
/// The same for Maia.
pub const MAIA_THINKING: &str = "Maia is thinking…";
/// The status line while the engine is stopped (crashed, hung or refused).
pub const ENGINE_STOPPED: &str = "Stockfish stopped.";
/// The same for Maia.
pub const MAIA_STOPPED: &str = "Maia stopped.";
/// The label of the button that restarts it (shown by the frontend).
pub const RESTART_ENGINE: &str = "Restart engine";

// ---- the end of a game ----

pub const CHECKMATE_USER_WINS: &str = "Checkmate — you win.";
pub const CHECKMATE_ENGINE_WINS: &str = "Checkmate — Stockfish wins.";
/// `Checkmate — Maia wins.`
pub fn checkmate_engine_wins(name: &str) -> String {
    format!("Checkmate — {name} wins.")
}
pub const STALEMATE: &str = "Stalemate — draw.";
pub const THREEFOLD_REPETITION: &str = "Draw — threefold repetition.";
pub const FIFTY_MOVE_RULE: &str = "Draw — 50-move rule.";
pub const INSUFFICIENT_MATERIAL: &str = "Draw — insufficient material.";
pub const MOVE_LIMIT: &str = "Draw — move limit.";
pub const RESIGNED: &str = "You resigned — Stockfish wins.";
/// `You resigned — Maia wins.`
pub fn resigned(name: &str) -> String {
    format!("You resigned — {name} wins.")
}

// ---- the saved game ----

/// After a fallback to the previous save.
pub const SAVE_DAMAGED_PREVIOUS: &str =
    "The saved game could not be read. Started the previous save.";
/// After a fallback to a new game.
pub const SAVE_DAMAGED_NEW: &str = "The saved game could not be read. Started a new game.";
/// When writing the save failed; play goes on.
pub const SAVE_FAILED: &str = "The game could not be saved. Play continues.";
/// When the entry of an ended game could not be written to the archive; play goes on.
pub const ARCHIVE_FAILED: &str = "The game could not be added to Recent games.";
/// The question when the old game cannot be kept (shown by the frontend, `Texts.js`).
pub const KEEP_FAILED_QUESTION: &str = "Start without keeping the old game?";
/// The question before a new game over a game that is kept (`Texts.js`).
pub const CONFIRM_NEW_GAME: &str = "Start a new game? The current game goes to Recent games.";

// ---- the board (sections 7 and 8) ----

pub const BOARD_DISCONNECTED: &str = "Board is not connected. Touch play works.";
/// The board did not answer after the user asked to connect it.
pub const BOARD_NOT_FOUND: &str = "Board not found. Check the cable. Touch play works.";
pub const BOARD_CONNECTING: &str = "Connecting to the board…";
/// Writing the USB role failed (`host` failed, or `gadget` is still to be written): a notice.
pub const USB_NOT_SWITCHED: &str = "The USB port could not be switched.";
/// The user's turn, when no board is connected or the board has not matched the game yet.
pub const YOUR_MOVE: &str = "Your move";
/// A board is connected and in sync, and it is the user's turn.
pub const YOUR_MOVE_ON_BOARD: &str = "Your move — on the board or on the screen.";
pub const MAKE_ENGINE_MOVE: &str = "Make Stockfish's move on the board";
/// `Make Maia's move on the board`
pub fn make_engine_move(name: &str) -> String {
    format!("Make {name}'s move on the board")
}
pub const PROMOTED_TO_QUEEN: &str = "Promoted to a queen — change it on the screen";
const BOARD_DIFFERS_BEFORE: &str = "Board and game do not match: ";
const BOARD_DIFFERS_AFTER: &str = ". Move the pieces to match, or play on the screen.";

/// The names of the two sides in the bars of the game screen.
pub const STOCKFISH: &str = "Stockfish";
pub const MAIA: &str = "Maia";
pub const YOU: &str = "You";

/// The first line of the header: `Stockfish · 1800 · You play Black`, or `Maia · 1500 · …`.
/// `name` is the opponent's name (`Stockfish` / `Maia`), `strength` the strength's label (an Elo
/// number, `Max`, or a Maia level).
pub fn opponent(name: &str, strength: &str, user_is_white: bool) -> String {
    let colour = if user_is_white { "White" } else { "Black" };
    format!("{name} · {strength} · You play {colour}")
}

// ---- the archive (Recent games) ----

/// A clock before this (2024-01-01 00:00:00 UTC) was never set: no date is shown.
pub const FIRST_PLAUSIBLE_TIME: u64 = 1_704_067_200;

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// Year, month (1 to 12) and day of a Unix time, in UTC (days since 1970-01-01 to the civil
/// calendar, after Howard Hinnant's public-domain algorithm).
pub fn civil_date(unix_seconds: u64) -> (u64, u64, u64) {
    let z = unix_seconds / 86_400 + 719_468;
    let era = z / 146_097;
    let doe = z % 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + u64::from(month <= 2);
    (year, month, day)
}

/// `30 Dec`, with the year (`30 Dec 2025`) when it is not the year of `now`; `None` for a time
/// before [`FIRST_PLAUSIBLE_TIME`]. UTC.
pub fn date_text(ended_at: u64, now: u64) -> Option<String> {
    if ended_at < FIRST_PLAUSIBLE_TIME {
        return None;
    }
    let (year, month, day) = civil_date(ended_at);
    let month = MONTHS[(month as usize - 1) % 12];
    if year == civil_date(now).0 {
        Some(format!("{day} {month}"))
    } else {
        Some(format!("{day} {month} {year}"))
    }
}

/// The first line of a row: the result for the user.
pub fn row_result(s: &crate::archive::Summary) -> String {
    use crate::archive::{GameResult, Reason};
    let user_won = match s.result {
        GameResult::White => Some(s.colour == crate::archive::Colour::White),
        GameResult::Black => Some(s.colour == crate::archive::Colour::Black),
        _ => None,
    };
    let why = match s.reason {
        Reason::Checkmate => "checkmate",
        Reason::Stalemate => "stalemate",
        Reason::Repetition => "threefold repetition",
        Reason::FiftyMove => "50-move rule",
        Reason::Insufficient => "insufficient material",
        Reason::MoveLimit => "move limit",
        Reason::Resigned | Reason::Left => "",
    };
    match (s.result, user_won, s.reason) {
        (GameResult::Unfinished, _, _) => "Not finished".to_string(),
        (_, Some(false), Reason::Resigned) => "You resigned".to_string(),
        (_, Some(true), Reason::Resigned) => "Stockfish resigned".to_string(),
        (GameResult::Draw, _, _) => format!("Draw — {why}"),
        (_, Some(true), _) => format!("You won — {why}"),
        _ => format!("You lost — {why}"),
    }
}

/// The second line of a row: `Stockfish · 1800 · You played White · 31 moves · 30 Dec`, or
/// `Maia · 1500 · …`. `now` is the time now, for the year.
pub fn row_detail(s: &crate::archive::Summary, now: u64) -> String {
    let name = match s.source {
        crate::archive::Source::Stockfish => STOCKFISH,
        crate::archive::Source::Maia => MAIA,
    };
    let strength = match s.source {
        crate::archive::Source::Stockfish => crate::engine::Strength::from_number(s.strength)
            .unwrap_or(crate::engine::DEFAULT_STRENGTH)
            .label(),
        crate::archive::Source::Maia => crate::engine::maia_level(s.strength).to_string(),
    };
    let colour = match s.colour {
        crate::archive::Colour::White => "White",
        crate::archive::Colour::Black => "Black",
    };
    let moves = s.plies.div_ceil(2);
    let moves = if moves == 1 {
        "1 move".to_string()
    } else {
        format!("{moves} moves")
    };
    let mut text = format!("{name} · {strength} · You played {colour} · {moves}");
    if let Some(date) = date_text(s.ended_at, now) {
        text.push_str(" · ");
        text.push_str(&date);
    }
    text
}

/// The status line while looking at an earlier move of the running game.
pub fn looking_at(ply: usize, plies: usize) -> String {
    format!("Looking at move {ply} of {plies}")
}

/// The status line of an archived game that is not at its end, or has no result.
pub fn move_of(ply: usize, plies: usize) -> String {
    format!("Move {ply} of {plies}")
}

/// The status line at ply 0 of an archived game.
pub const START_POSITION: &str = "Start position";

/// Notice while looking: the engine's move waits on the connected board.
pub const WAITING_ENGINE_MOVE: &str = "Stockfish's move is waiting on the board. Tap End.";
/// `Maia's move is waiting on the board. Tap End.`
pub fn waiting_engine_move(name: &str) -> String {
    format!("{name}'s move is waiting on the board. Tap End.")
}

/// Notice while looking: the user's move waits in the live game.
pub const WAITING_YOUR_MOVE: &str = "Your move is waiting. Tap End.";

/// The file of a row could not be read when it was opened.
pub const GAME_UNREADABLE: &str = "This game could not be read.";

/// The header line of an archived game: `Stockfish · 1800 · You played Black`, or
/// `Maia · 1500 · …`.
pub fn opponent_played(name: &str, strength: &str, user_is_white: bool) -> String {
    let colour = if user_is_white { "White" } else { "Black" };
    format!("{name} · {strength} · You played {colour}")
}

/// The status line at the end of an archived game: the same text the game screen shows for the
/// end; `None` for a game that was left unfinished.
pub fn result_status(s: &crate::archive::Summary) -> Option<String> {
    use crate::archive::{Colour, GameResult, Reason};
    let name = match s.source {
        crate::archive::Source::Stockfish => STOCKFISH,
        crate::archive::Source::Maia => MAIA,
    };
    let user_won = match s.result {
        GameResult::White => s.colour == Colour::White,
        GameResult::Black => s.colour == Colour::Black,
        _ => false,
    };
    match (s.result, s.reason) {
        (GameResult::Unfinished, _) | (_, Reason::Left) => None,
        (_, Reason::Resigned) => Some(resigned(name)),
        (_, Reason::Checkmate) if user_won => Some(CHECKMATE_USER_WINS.to_string()),
        (_, Reason::Checkmate) => Some(checkmate_engine_wins(name)),
        (_, Reason::Stalemate) => Some(STALEMATE.to_string()),
        (_, Reason::Repetition) => Some(THREEFOLD_REPETITION.to_string()),
        (_, Reason::FiftyMove) => Some(FIFTY_MOVE_RULE.to_string()),
        (_, Reason::Insufficient) => Some(INSUFFICIENT_MATERIAL.to_string()),
        (_, Reason::MoveLimit) => Some(MOVE_LIMIT.to_string()),
    }
}

// ---- the analysis of an archived game ----

/// A Lichess game, seek or puzzle is open (or its lock marker exists): no local engine.
pub const ANALYSIS_LICHESS_OPEN: &str = "Analysis is not available while a Lichess game is open.";
pub const ANALYSIS_NO_ENGINE: &str = "Stockfish is not available.";
/// The game's engine is computing its reply.
pub const ANALYSIS_ENGINE_BUSY: &str = "Stockfish is playing its move. Try again in a moment.";
/// The engine crashed, hung or gave an unusable answer during an analysis.
pub const ANALYSIS_FAILED: &str = "Stockfish stopped. Tap Analyse to try again.";
pub const ANALYSIS_NOT_SAVED: &str = "The analysis could not be saved.";
pub const NO_MISTAKES: &str = "No mistakes found.";

/// The progress in the notice line: `Analysing… 23 of 81 · about 60 s left`; the time is left out
/// until `seconds_left` is known.
pub fn analysing(position: usize, total: usize, seconds_left: Option<u64>) -> String {
    match seconds_left {
        Some(s) => format!(
            "Analysing… {position} of {total} \u{b7} {} left",
            crate::analysis::marks::time_left_text(s)
        ),
        None => format!("Analysing… {position} of {total}"),
    }
}

/// After `Stop`, a failure that kept the finished positions, or leaving the viewer.
pub fn analysis_stopped(done: usize, total: usize) -> String {
    format!("Analysis stopped at {done} of {total}. Tap Analyse to go on.")
}

/// The status line at a marked move: `12. Qxf7?? — Blunder`, `12… Qxf7?? — Blunder` for Black.
pub fn mark_status(number: usize, black: bool, san: &str, symbol: &str, class: &str) -> String {
    format!(
        "{} {san}{symbol} \u{2014} {class}",
        move_label(number, black)
    )
}

/// `12.` for White, `12…` for Black.
pub fn move_label(number: usize, black: bool) -> String {
    format!("{number}{}", if black { "\u{2026}" } else { "." })
}

/// The first line of a row of the list: `12. Qxf7??  Blunder`.
pub fn mark_row_title(number: usize, black: bool, san: &str, symbol: &str, class: &str) -> String {
    format!("{} {san}{symbol}  {class}", move_label(number, black))
}

/// The second line of a row: `You had +0.8, now −4.1 · better Nc3`.
pub fn mark_row_detail(before: &str, after: &str, best_san: &str) -> String {
    format!("You had {before}, now {after} \u{b7} better {best_san}")
}

/// The notice line at a marked move.
pub fn mark_better(best_san: &str, before: &str, after: &str) -> String {
    format!("Better: {best_san} ({before}). After your move: {after}.")
}

/// Joins the two messages of the notice line.
pub const NOTICE_SEPARATOR: &str = "  ·  ";

/// `Board and game do not match: e4, d5. Move the pieces to match, or play on the screen.`
pub fn board_differs(squares: &[String]) -> String {
    format!(
        "{BOARD_DIFFERS_BEFORE}{}{BOARD_DIFFERS_AFTER}",
        squares.join(", ")
    )
}

// ---- puzzles (`local-puzzles`, design decision 12) ----

pub const PUZZLES: &str = "Puzzles";
pub const NOT_TRIED_YET: &str = "Not tried yet";
pub const SOURCE: &str = "Source";
pub const MY_MISTAKES: &str = "My mistakes";
pub const DIFFICULTY: &str = "Difficulty";
pub const EASY: &str = "Easy";
pub const MEDIUM: &str = "Medium";
pub const HARD: &str = "Hard";
pub const EXPERT: &str = "Expert";
pub const THEME: &str = "Theme";
pub const ANY_THEME: &str = "Any";
pub const MATE_IN_1: &str = "Mate in 1";
pub const MATE_IN_2: &str = "Mate in 2";
pub const FORK: &str = "Fork";
pub const PIN: &str = "Pin";
pub const BACK_RANK: &str = "Back rank";
pub const DISCOVERED_ATTACK: &str = "Discovered attack";
pub const ENDGAME: &str = "Endgame";
pub const HANGING_PIECE: &str = "Hanging piece";
pub const NOT_USED_FOR_MY_MISTAKES: &str = "Not used for My mistakes";
pub const START: &str = "Start";
pub const HINT: &str = "Hint";
pub const TRY_AGAIN: &str = "Try again";
pub const NEXT_PUZZLE: &str = "Next puzzle";
pub const FLIP_BOARD: &str = "Flip board";
pub const BACK: &str = "Back";
pub const CORRECT_KEEP_GOING: &str = "Correct. Keep going.";
pub const PUZZLE_SOLVED: &str = "Solved!";
pub const NOT_THE_SOLUTION: &str = "Not the solution. Try again.";
/// A wrong puzzle move made on the board: the board shows it until the pieces are back.
pub const NOT_THE_SOLUTION_ON_BOARD: &str =
    "Not the solution. Move the pieces back to match, then try again.";
pub const FROM_YOUR_GAME: &str = "From your game";
pub const NO_PUZZLES_MATCH: &str = "No puzzles match. Choose another difficulty or theme.";
pub const NO_MISTAKE_PUZZLES: &str =
    "No puzzles from your games yet. Analyse a game under Recent games.";
pub const PUZZLE_FILE_UNREADABLE: &str = "The puzzle file could not be read.";
pub const PUZZLE_LIST_UNREADABLE: &str = "Your puzzle list could not be read. Started a new one.";
pub const PROGRESS_UNREADABLE: &str = "Your puzzle progress could not be read. Started again.";
pub const PROGRESS_NOT_SAVED: &str = "Your progress could not be saved.";
pub const PUZZLES_NOT_SAVED: &str = "Your puzzles could not be saved.";
pub const PUZZLES_NOT_AVAILABLE: &str = "Puzzles are not available while a Lichess game is open.";
pub const NO_PUZZLES_FROM_GAME: &str = "No puzzles from this game.";

/// The menu's line: `Solved 41 · Failed 7`, or `Not tried yet` when both are 0.
pub fn puzzle_progress(solved: usize, failed: usize) -> String {
    if solved == 0 && failed == 0 {
        NOT_TRIED_YET.to_string()
    } else {
        format!("Solved {solved} · Failed {failed}")
    }
}

/// The count line of `Puzzles`: `312 puzzles · 41 solved · 7 failed`.
pub fn puzzle_counts(matching: usize, solved: usize, failed: usize) -> String {
    crate::puzzle::select::count_line(matching, solved, failed)
}

/// `White` or `Black`.
pub fn side_name(white: bool) -> &'static str {
    if white {
        "White"
    } else {
        "Black"
    }
}

/// `White played Nf3. Find the best move for Black.`
pub fn puzzle_opening(played_white: bool, san: &str) -> String {
    format!(
        "{} played {san}. {}",
        side_name(played_white),
        find_best_move(!played_white)
    )
}

/// `Find the best move for White.`
pub fn find_best_move(white: bool) -> String {
    format!("Find the best move for {}.", side_name(white))
}

/// `Hint: move the piece on e2.`
pub fn hint_from(square: &str) -> String {
    format!("Hint: move the piece on {square}.")
}

/// `Hint: e2 to e4.`
pub fn hint_move(from: &str, to: &str) -> String {
    format!("Hint: {from} to {to}.")
}

/// `Line: e4 e5 Nf3` (the moves of a puzzle from a mistake, after it ends).
pub fn puzzle_line(sans: &[String]) -> String {
    format!("Line: {}", sans.join(" "))
}

/// `Puzzle rating 1544`.
pub fn puzzle_rating(rating: u16) -> String {
    format!("Puzzle rating {rating}")
}

/// `Making puzzles… 3 of 12`.
pub fn making_puzzles(done: usize, total: usize) -> String {
    format!("Making puzzles… {done} of {total}")
}

/// `3 puzzles from this game.`, `1 puzzle from this game.` or `No puzzles from this game.`
pub fn puzzles_from_game(n: usize) -> String {
    match n {
        0 => NO_PUZZLES_FROM_GAME.to_string(),
        1 => "1 puzzle from this game.".to_string(),
        n => format!("{n} puzzles from this game."),
    }
}

/// `Making puzzles stopped at 3 of 7. Tap Analyse to go on.`
pub fn making_stopped(done: usize, total: usize) -> String {
    format!("Making puzzles stopped at {done} of {total}. Tap Analyse to go on.")
}

/// The label of a theme, for the info line after a puzzle ends.
pub fn theme_label(theme: crate::puzzle::model::Theme) -> &'static str {
    use crate::puzzle::model::Theme;
    match theme {
        Theme::MateIn1 => MATE_IN_1,
        Theme::MateIn2 => MATE_IN_2,
        Theme::Fork => FORK,
        Theme::Pin => PIN,
        Theme::BackRankMate => BACK_RANK,
        Theme::DiscoveredAttack => DISCOVERED_ATTACK,
        Theme::Endgame => ENDGAME,
        Theme::HangingPiece => HANGING_PIECE,
    }
}

// ---- Lichess: the network ----

/// Any failure to reach Lichess (no connection, a redirect, a refused request).
pub const LICHESS_UNREACHABLE: &str = "Could not reach Lichess.";
/// The TLS handshake failed because the tablet's date is outside the certificate's dates.
pub const LICHESS_CLOCK_WRONG: &str =
    "The tablet's date or time looks wrong. Lichess cannot be reached.";

// ---- Lichess: sign-in ----

pub const SIGNIN_WAITING: &str = "Waiting for you…";
pub const SIGNIN_LOG_IN: &str = "Log in on Lichess, then tap Authorize.";
pub const SIGNING_IN: &str = "Signing in…";
pub const SIGNIN_DENIED: &str = "Sign-in was cancelled on Lichess.";
pub const SIGNIN_REFUSED: &str = "Lichess refused the sign-in. Start again.";
pub const SIGNIN_TIMED_OUT: &str = "Sign-in timed out. Start again.";
pub const SIGNIN_NO_ADDRESS: &str =
    "The tablet has no network address. Connect it to Wi-Fi and try again.";
pub const SIGNIN_COULD_NOT_START: &str = "Sign-in could not start on this tablet.";
pub const SIGNIN_NOTHING_REACHED: &str =
    "Nothing has reached the tablet yet. Your phone must be on the same Wi-Fi as the tablet.";
pub const SIGNIN_UNREACHABLE: &str = "Could not reach Lichess. Check the Wi-Fi and try again.";
pub const SIGNED_IN: &str = "Signed in.";

pub const SIGNED_OUT: &str = "Signed out.";
pub const SIGNED_OUT_NOT_REVOKED: &str = "Signed out on this tablet. Lichess could not be reached to revoke the token: revoke it at lichess.org/account/oauth/token.";
pub const COULD_NOT_SIGN_OUT: &str = "Could not sign out. Try again.";
pub const TOKEN_INVALID: &str = "Your Lichess sign-in is no longer valid.";
pub const LICHESS_MENU_SIGNED_OUT: &str =
    "Sign in to play on Lichess. Offline play does not need an account.";
pub const NO_CONNECTION: &str = "No connection to Lichess.";

/// `Signed in as Alice`
pub fn signed_in_as(name: &str) -> String {
    format!("Signed in as {name}")
}

/// The status of a game screen opened by a marker at start.
pub const RESUMING: &str = "Resuming your Lichess game…";
/// The status while the list of running games cannot be fetched at start.
pub const RESUME_NO_CONNECTION: &str =
    "No connection to Lichess. Your game is still running. Trying again…";
/// The sign-in screen when the token is gone or dead at start.
pub const SIGNIN_AGAIN_GAME: &str = "Sign in again to continue your Lichess game.";
/// The stored game is unknown to Lichess (`404`).
pub const GAME_NOT_RUNNING: &str = "That Lichess game is no longer running.";
/// The notice while a marker locks offline play (minutes left, rounded up to 10).
pub fn offline_locked(minutes: u64) -> String {
    format!("Offline play will be available again in about {minutes} min.")
}
pub const GAME_MUST_HAVE_ENDED: &str =
    "This Lichess game must have ended by now. Open lichess.org to see the result.";
pub const SEEK_ENDED: &str = "The seek ended when the app closed.";
/// A seek could not start because its marker could not be written.
pub const GAME_NOT_STARTED: &str =
    "The game could not be started: the tablet could not save its state.";

// ---- Lichess: the seek ----

pub const SEEK_CANCELLED: &str = "Seek cancelled.";
pub const SEEK_NO_OPPONENT: &str = "No opponent was found. Try again.";
pub const SEEK_NO_OPPONENT_20: &str = "No opponent was found in 20 minutes. Try again.";
pub const SEEK_COULD_NOT_START: &str = "Could not start the seek. Check the connection.";
pub const SEEK_REFUSED: &str = "Lichess refused the seek.";
/// The event stream failed while the seek waited.
pub const SEEK_LOST: &str = "The seek was cancelled.";
pub const SEEK_ASLEEP: &str = "The seek ended while the tablet was asleep. Seek again.";

/// While Lichess has asked the app to wait (minutes, rounded up):
/// `Lichess asked the app to wait. Trying again in about 3 min.`
pub fn rate_limited(minutes: u64) -> String {
    format!("Lichess asked the app to wait. Trying again in about {minutes} min.")
}

#[cfg(test)]
mod tests;

// ---- a Lichess game ----

/// A game with another variant or start position than the app plays.
pub const LICHESS_GAME_UNSUPPORTED: &str =
    "This Lichess game cannot be played here. Open it on lichess.org.";
/// A game whose moves are not legal, or that is not what the app expects, after three tries.
pub const LICHESS_GAME_UNREADABLE: &str = "Lichess sent a game the app cannot read.";
pub const ABORTED: &str = "The game was aborted.";
pub const ABORTED_NO_START: &str = "The game was aborted — a first move was not made in time.";
pub const DRAW: &str = "Draw.";
pub const GAME_ENDED: &str = "The game ended.";
pub const YOUR_MOVE_LICHESS: &str = "Your move.";
/// The game stream is down; the clocks keep running on the display.
pub const GAME_RECONNECTING: &str = "No connection to Lichess. Reconnecting…";
/// A move that could not be sent yet (three tries failed).
pub const MOVE_NOT_SENT: &str = "Your move was not sent yet. Reconnecting…";
/// A move that was dropped after the reconnect.
pub const MOVE_NOT_PLAYED: &str = "Your move was not played.";
/// Lichess answered `400` to a move.
pub const MOVE_REFUSED: &str = "Lichess did not accept your move.";
/// The same, with a board connected that still shows the move.
pub const MOVE_REFUSED_BOARD: &str =
    "Lichess did not accept your move. Move the pieces back to match.";
/// A pawn rests on the last rank in a Lichess game.
pub const PROMOTION_PROMPT: &str =
    "Promotion: put the new piece on the board, or pick it on the screen.";
/// The opponent's move is lit and waits to be made on the board.
pub const MAKE_OPPONENT_MOVE: &str = "Make your opponent's move on the board";
const YOUR_CLOCK_RUNNING: &str = " Your clock is running.";

/// The mismatch text on the user's turn in a Lichess game, when their clock runs.
pub fn board_differs_clock(squares: &[String]) -> String {
    format!(
        "{BOARD_DIFFERS_BEFORE}{}.{YOUR_CLOCK_RUNNING}{}",
        squares.join(", "),
        BOARD_DIFFERS_AFTER.trim_start_matches('.')
    )
}
/// The running clock reached zero and the server has not ended the game.
pub const TIME_UP_WAITING: &str = "Time is up — waiting for Lichess.";

/// `Checkmate — Bob wins.`
pub fn checkmate_wins(name: &str) -> String {
    format!("Checkmate — {name} wins.")
}

/// `You resigned — Bob wins.`
pub fn you_resigned(name: &str) -> String {
    format!("You resigned — {name} wins.")
}

/// `Bob resigned — you win.`
pub fn opponent_resigned(name: &str) -> String {
    format!("{name} resigned — you win.")
}

/// `Time is up — you win.` / `Time is up — Bob wins.`
pub fn time_is_up(user_won: bool, name: &str) -> String {
    if user_won {
        "Time is up — you win.".to_string()
    } else {
        format!("Time is up — {name} wins.")
    }
}

/// `Bob left the game — you win.` / `You left the game — Bob wins.`
pub fn left_the_game(user_won: bool, name: &str) -> String {
    if user_won {
        format!("{name} left the game — you win.")
    } else {
        format!("You left the game — {name} wins.")
    }
}

/// Lichess answered `4xx` to a resign, a draw answer or a draw offer.
pub const ACTION_REFUSED: &str = "Lichess did not accept that.";
/// Lichess answered `4xx` to an abort.
pub const ABORT_REFUSED: &str = "Lichess did not accept that. Try Resign.";
/// A resign or an abort that got no answer from Lichess, or a `5xx`.
pub const ACTION_FAILED: &str = "Lichess did not answer. Try again.";
/// The info strip after the user offered a draw.
pub const DRAW_OFFERED: &str = "Draw offered.";

/// `Bob offers a draw.`
pub fn offers_draw(name: &str) -> String {
    format!("{name} offers a draw.")
}

/// `Bob has left the game.`
pub fn has_left(name: &str) -> String {
    format!("{name} has left the game.")
}

/// `Waiting for Bob…`
pub fn waiting_for(name: &str) -> String {
    format!("Waiting for {name}…")
}

// ---- export (change `pdf-export`) ----

/// The subject line of the export screen: `Game against Stockfish · 1800 · Move 14`, or
/// `Game against Maia · 1500 · Move 14`.
pub fn export_subject(name: &str, strength: &str, plies: usize) -> String {
    format!("Game against {name} · {strength} · Move {}", plies / 2 + 1)
}

/// The title of a position document: `Position after move 14` (the full move of the last ply),
/// or `Start position` before the first move.
pub fn export_position_title(plies: usize) -> String {
    if plies == 0 {
        START_POSITION.to_string()
    } else {
        format!("Position after move {}", plies.div_ceil(2))
    }
}

/// The result area after a saved file.
pub fn export_saved(path: &str) -> String {
    format!("Saved: {path}")
}

/// How to read the file on the tablet, shown after the first export of a session.
pub const EXPORT_HINT: &str = "To read it on the tablet: turn on the USB web interface in Settings, connect the cable, open http://10.11.99.1 on a computer and drop the file there.\nOr copy it from the folder above with a computer.";
/// The file could not be written (a read-only folder, a full disk).
pub const EXPORT_WRITE_FAILED: &str = "The file could not be written.";
/// A saved game that cannot be drawn or written out (a move that is not legal in the list).
pub const EXPORT_CANNOT: &str = "This game cannot be exported.";

/// The result line of an archived game that was left before its end.
pub const EXPORT_NOT_FINISHED: &str = "Not finished";

/// Where a bundled puzzle comes from, on its document.
pub fn lichess_puzzle(id: &str) -> String {
    format!("Lichess puzzle {id}")
}

/// The subject line of the export screen for an archived game: `Game against Stockfish · 1800 ·
/// Move 14` (or `Maia · 1500`), and the move the viewer is on when it is not the end.
pub fn export_subject_archived(name: &str, strength: &str, plies: usize, shown: usize) -> String {
    if shown >= plies {
        export_subject(name, strength, plies)
    } else {
        format!(
            "Archived game against {name} · {strength} · Move {} of {plies}",
            shown.max(1)
        )
    }
}

/// The subject line of the export screen for a puzzle.
pub const EXPORT_SUBJECT_PUZZLE: &str = "The puzzle on the screen";
