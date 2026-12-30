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

/// Joins the two messages of the notice line.
pub const NOTICE_SEPARATOR: &str = "  ·  ";

/// `Board and game do not match: e4, d5. Move the pieces to match, or play on the screen.`
pub fn board_differs(squares: &[String]) -> String {
    format!(
        "{BOARD_DIFFERS_BEFORE}{}{BOARD_DIFFERS_AFTER}",
        squares.join(", ")
    )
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
