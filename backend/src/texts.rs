//! Every text the backend shows the user, in one place. The frontend shows the status line as the
//! backend sends it, so these strings are what the user reads. The tests compare each with the
//! spec text, and the controller and the board code use only these constants.

// ---- the engine ----

/// The status line while the engine is thinking.
pub const THINKING: &str = "Stockfish is thinking…";
/// The status line while the engine is stopped (crashed, hung or refused).
pub const ENGINE_STOPPED: &str = "Stockfish stopped.";
/// The label of the button that restarts it (shown by the frontend).
pub const RESTART_ENGINE: &str = "Restart engine";

// ---- the end of a game ----

pub const CHECKMATE_USER_WINS: &str = "Checkmate — you win.";
pub const CHECKMATE_ENGINE_WINS: &str = "Checkmate — Stockfish wins.";
pub const STALEMATE: &str = "Stalemate — draw.";
pub const THREEFOLD_REPETITION: &str = "Draw — threefold repetition.";
pub const FIFTY_MOVE_RULE: &str = "Draw — 50-move rule.";
pub const INSUFFICIENT_MATERIAL: &str = "Draw — insufficient material.";
pub const MOVE_LIMIT: &str = "Draw — move limit.";
pub const RESIGNED: &str = "You resigned — Stockfish wins.";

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
pub const PROMOTED_TO_QUEEN: &str = "Promoted to a queen — change it on the screen";
const BOARD_DIFFERS_BEFORE: &str = "Board and game do not match: ";
const BOARD_DIFFERS_AFTER: &str = ". Move the pieces to match, or play on the screen.";

/// The first line of the header: `Stockfish · 1800 · You play Black`. `strength` is the strength's
/// label (an Elo number or `Max`).
pub fn opponent(strength: &str, user_is_white: bool) -> String {
    let colour = if user_is_white { "White" } else { "Black" };
    format!("Stockfish · {strength} · You play {colour}")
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

/// The second line of a row: `Stockfish · 1800 · You played White · 31 moves · 30 Dec`. `now` is
/// the time now, for the year.
pub fn row_detail(s: &crate::archive::Summary, now: u64) -> String {
    let strength = crate::engine::Strength::from_number(s.strength)
        .unwrap_or(crate::engine::DEFAULT_STRENGTH)
        .label();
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
    let mut text = format!("Stockfish · {strength} · You played {colour} · {moves}");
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

/// Notice while looking: the user's move waits in the live game.
pub const WAITING_YOUR_MOVE: &str = "Your move is waiting. Tap End.";

/// The file of a row could not be read when it was opened.
pub const GAME_UNREADABLE: &str = "This game could not be read.";

/// The header line of an archived game: `Stockfish · 1800 · You played Black`.
pub fn opponent_played(strength: &str, user_is_white: bool) -> String {
    let colour = if user_is_white { "White" } else { "Black" };
    format!("Stockfish · {strength} · You played {colour}")
}

/// The status line at the end of an archived game: the same text the game screen shows for the
/// end; `None` for a game that was left unfinished.
pub fn result_status(s: &crate::archive::Summary) -> Option<&'static str> {
    use crate::archive::{Colour, GameResult, Reason};
    let user_won = match s.result {
        GameResult::White => s.colour == Colour::White,
        GameResult::Black => s.colour == Colour::Black,
        _ => false,
    };
    match (s.result, s.reason) {
        (GameResult::Unfinished, _) | (_, Reason::Left) => None,
        (_, Reason::Resigned) => Some(RESIGNED),
        (_, Reason::Checkmate) if user_won => Some(CHECKMATE_USER_WINS),
        (_, Reason::Checkmate) => Some(CHECKMATE_ENGINE_WINS),
        (_, Reason::Stalemate) => Some(STALEMATE),
        (_, Reason::Repetition) => Some(THREEFOLD_REPETITION),
        (_, Reason::FiftyMove) => Some(FIFTY_MOVE_RULE),
        (_, Reason::Insufficient) => Some(INSUFFICIENT_MATERIAL),
        (_, Reason::MoveLimit) => Some(MOVE_LIMIT),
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

#[cfg(test)]
mod tests;
