//! From board reports to the user's move, and to the mismatch of board and game (design
//! decision 5). No I/O and no clock: one call to [`Recognizer::feed`] per report (about ten a
//! second), so "one second" is [`MISMATCH_REPORTS`] reports.
//!
//! - **Stable** is the same position in [`STABLE_REPORTS`] reports in a row. Nothing is judged
//!   before that, so a reading that briefly misses a piece never matters.
//! - A stable position is compared with the **last accepted position**, never with the
//!   previous report, so a capture in either order, a castle with the rook first, or a piece set
//!   down on a wrong square and then moved on, all end as one move from the accepted position.
//! - The move is found among the game's legal moves: the one whose resulting position is the
//!   board. No chess rules are written here.
//! - **Pieces in the air** (the accepted position with one or two pieces taken off, nothing else
//!   changed) are not judged: no move, no mismatch, however long it lasts. Two hands are two
//!   pieces: a capture, en passant, a castle.
//! - Any other position that no legal move explains is a **mismatch**, shown only after it
//!   has been reported [`MISMATCH_REPORTS`] times in a row, so a move in progress never flashes
//!   a text.
//! - The board never changes the game except through a recognised legal move on the user's turn.
//!   After [`Recognizer::reanchor`] (the game changed by something other than a board move: a
//!   take back, the engine's reply, a new game) and at the start (a board just connected), no
//!   move is read until the board has matched the game once, so a board that still shows the
//!   old position is a mismatch and is never replayed.

use std::time::{Duration, Instant};

use shakmaty::{Board, Chess, Move, Position, Role, Square};

#[cfg(test)]
mod tests;

/// Reports in a row that make a position stable.
pub const STABLE_REPORTS: u32 = 3;
/// Reports in a row of one unexplained position before it counts as a mismatch (about a second
/// at ten reports a second).
pub const MISMATCH_REPORTS: u32 = 10;
/// How long a castle may be half made, in reports (about three seconds): a rook set down on its
/// castling square is then played as a rook move, and a king on its castling square with the
/// rook still in its corner becomes a mismatch.
pub const CASTLE_HOLD_REPORTS: u32 = 30;
/// The most pieces that may be off the board for it to count as "in the air".
pub const MAX_IN_THE_AIR: usize = 2;
/// The most squares a mismatch lists.
pub const MAX_MISMATCH_SQUARES: usize = 8;

/// What a mode asks of the recognizer (`local-puzzles` design decision 11; `lichess-play` adds its
/// own). Everything else (pieces in the air, castle hold, the mismatch delay) is the same
/// everywhere.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Params {
    /// Reports in a row that make a position stable.
    pub stable_reports: u32,
    /// The least wall time of that stability, so that a burst of reports after a USB stall is not
    /// a settled board. `None`: no minimum.
    pub min_hold: Option<Duration>,
    /// A pawn left on the last rank is played as a queen (offline); otherwise it is no move.
    pub default_queen: bool,
}

impl Params {
    /// The offline game: 3 reports, no minimum, a queen by default.
    pub const OFFLINE: Params = Params {
        stable_reports: STABLE_REPORTS,
        min_hold: None,
        default_queen: true,
    };
    /// A puzzle: 5 reports and at least 700 ms, never a default queen (the piece is put down, or
    /// the move is made on the screen).
    pub const PUZZLE: Params = Params {
        stable_reports: 5,
        min_hold: Some(Duration::from_millis(700)),
        default_queen: false,
    };
    /// A Lichess game: 8 reports and at least 700 ms (a move there is final), never a default
    /// queen: a pawn left on the last rank asks for the new piece (see
    /// [`Recognizer::with_promotion_prompt`]).
    pub const LICHESS: Params = Params {
        stable_reports: 8,
        min_hold: Some(Duration::from_millis(700)),
        default_queen: false,
    };
}

/// A move read from the board.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoardMove {
    /// The move in UCI (`e2e4`, `e1g1`, `a7a8n`), legal in the position that was given.
    pub uci: String,
    /// A pawn was left on the last rank: the move is a queen promotion by default, and the
    /// screen offers the other pieces (design decision 5).
    pub queen_by_default: bool,
}

/// What the board shows compared with the game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BoardStatus {
    /// The board shows the accepted position (or nothing has been judged yet).
    Synced,
    /// Not settled: a position that is not stable yet, a piece in the air, or an unexplained
    /// position not yet reported long enough. Nothing is shown for it.
    Settling,
    /// The squares (at most [`MAX_MISMATCH_SQUARES`], in the order a1, b1 … h8) where the
    /// stable board differs from the accepted position.
    Mismatch(Vec<String>),
    /// Only with [`Recognizer::with_promotion_prompt`]: a pawn rests on the last rank where a
    /// legal promotion would end (`from`, `to`). Nothing is played until the new piece is put
    /// down or picked on the screen.
    PromotionNeeded { from: String, to: String },
}

pub struct Recognizer {
    accepted: Board,
    /// The board must match `accepted` once before moves are read again.
    needs_sync: bool,
    /// The last report and how many reports in a row were the same.
    last: Option<Board>,
    run: u32,
    /// When the run of the same report began.
    run_since: Option<Instant>,
    params: Params,
    status: BoardStatus,
    /// Squares where this recognizer played a queen by default: a pawn left there still matches
    /// the game's queen. Cleared by [`Recognizer::forget_default_queens`].
    default_queens: Vec<Square>,
    /// The engine's move was played in the game and not yet on the board: the board is expected
    /// to show the position before it, then the one after it.
    pending: Option<Pending>,
    engine_move_made: bool,
    /// A pawn left on the last rank is reported as [`BoardStatus::PromotionNeeded`].
    promotion_prompt: bool,
}

/// The engine's move that waits to be made on the board.
struct Pending {
    /// The game before the move (castles in progress are judged against it).
    before: Chess,
    /// The board after the move.
    after: Board,
}

impl Recognizer {
    /// Start with the game's position as the accepted one. A board just connected must match it
    /// before it can play a move.
    pub fn new(accepted: Board) -> Recognizer {
        Recognizer::with_params(accepted, Params::OFFLINE)
    }

    /// [`Recognizer::new`] for a mode with its own parameters.
    pub fn with_params(accepted: Board, params: Params) -> Recognizer {
        Recognizer {
            accepted,
            needs_sync: true,
            last: None,
            run: 0,
            run_since: None,
            params,
            status: BoardStatus::Synced,
            default_queens: Vec::new(),
            pending: None,
            engine_move_made: false,
            promotion_prompt: false,
        }
    }

    /// Report a pawn left on the last rank as [`BoardStatus::PromotionNeeded`] (a Lichess game).
    pub fn with_promotion_prompt(mut self) -> Recognizer {
        self.promotion_prompt = true;
        self
    }

    pub fn accepted(&self) -> &Board {
        &self.accepted
    }

    pub fn status(&self) -> &BoardStatus {
        &self.status
    }

    /// The board has matched the game since the last re-anchor (or start): moves are read.
    pub fn is_synced(&self) -> bool {
        !self.needs_sync
    }

    /// The game changed by something other than a board move (a take back, the engine's reply, a
    /// new game, a screen move): `accepted` is its position now. The board must match it before
    /// it can play a move, and a board that still shows an older position is a mismatch.
    pub fn reanchor(&mut self, accepted: Board) {
        self.accepted = accepted;
        self.needs_sync = true;
        self.last = None;
        self.run = 0;
        self.status = BoardStatus::Synced;
        self.pending = None;
        self.engine_move_made = false;
    }

    /// The engine's move was just played in the game: `before` is the game before it and `after`
    /// the board after it. The board showing the position before is the expected state, not a
    /// mismatch; when it shows the position after, [`Recognizer::take_engine_move_made`] says so.
    /// No board move is read meanwhile. Whether the board matched before the move is kept.
    pub fn expect_engine_move(&mut self, before: Chess, after: Board) {
        self.accepted = before.board().clone();
        self.pending = Some(Pending { before, after });
        self.engine_move_made = false;
        self.last = None;
        self.run = 0;
        self.status = BoardStatus::Synced;
    }

    /// The engine's move is waiting to be made on the board.
    pub fn awaiting_engine_move(&self) -> bool {
        self.pending.is_some()
    }

    /// The board showed the position after the engine's move since the last call.
    pub fn take_engine_move_made(&mut self) -> bool {
        std::mem::take(&mut self.engine_move_made)
    }

    /// The game started over, a move was taken back or the promotion was corrected: a pawn on
    /// the last rank is no longer taken for a queen played by default.
    pub fn forget_default_queens(&mut self) {
        self.default_queens.clear();
    }

    /// One report. `position` is the game's position when a board move is wanted now (the
    /// user's turn, the game on, the engine not thinking), else `None`: then no move is read,
    /// and a changed board is judged like any other unexplained position.
    ///
    /// Returns the user's move when this report completes one. The accepted position is then the
    /// board as it is.
    ///
    /// Where this recognizer played a queen by default (see [`BoardMove::queen_by_default`]), a
    /// pawn of the right colour (white on the eighth rank, black on the first) that is left
    /// there still matches the game's queen. Anywhere else a pawn is a pawn: a white pawn on c1
    /// where the game has a bishop is a difference.
    ///
    /// When a position is given and the board is in sync, it is the position the recognizer has
    /// accepted (checked in debug builds): the caller re-anchors after every change of the game.
    pub fn feed(&mut self, report: Board, position: Option<&Chess>) -> Option<BoardMove> {
        self.feed_at(report, position, Instant::now())
    }

    /// [`Recognizer::feed`] with the time of the report (the tests give their own).
    pub fn feed_at(
        &mut self,
        report: Board,
        position: Option<&Chess>,
        now: Instant,
    ) -> Option<BoardMove> {
        // While the engine's move waits to be made, no board move is read.
        let position = if self.pending.is_some() {
            None
        } else {
            position
        };
        let report = with_default_queens(report, &self.accepted, &self.default_queens);
        if !self.needs_sync {
            if let Some(position) = position {
                debug_assert_eq!(
                    &with_default_queens(
                        self.accepted.clone(),
                        position.board(),
                        &self.default_queens
                    ),
                    position.board(),
                    "the accepted position is not the game's"
                );
            }
        }
        if self.last.as_ref() == Some(&report) {
            self.run = self.run.saturating_add(1);
        } else {
            self.last = Some(report.clone());
            self.run = 1;
            self.run_since = Some(now);
        }
        if self.run < self.params.stable_reports {
            // Not settled: what was shown stays until a stable position replaces it.
            return None;
        }
        if self.pending.as_ref().is_some_and(|p| p.after == report) {
            // The engine's move is on the board.
            self.accepted = report;
            self.pending = None;
            self.needs_sync = false;
            self.engine_move_made = true;
            self.status = BoardStatus::Synced;
            return None;
        }
        if report == self.accepted {
            self.needs_sync = false;
            self.status = BoardStatus::Synced;
            return None;
        }
        if in_the_air(&report, &self.accepted) {
            self.status = BoardStatus::Settling;
            return None;
        }
        if !self.needs_sync {
            if let Some(position) = position {
                if let Some(found) = find_move(position, &report, self.params.default_queen) {
                    // Held long enough? A burst of reports is not a settled board.
                    let held = self.params.min_hold.is_none_or(|hold| {
                        self.run_since
                            .is_some_and(|since| now.saturating_duration_since(since) >= hold)
                    });
                    if !held {
                        self.status = BoardStatus::Settling;
                        return None;
                    }
                    // A rook set down on its castling square is a rook move, and the first half
                    // of a castle: give the king time to follow before playing it.
                    if found.starts_a_castle && self.run < CASTLE_HOLD_REPORTS {
                        self.status = BoardStatus::Settling;
                        return None;
                    }
                    let found = found.mv;
                    if found.queen_by_default {
                        if let Some(square) = found.uci.get(2..4).and_then(|s| s.parse().ok()) {
                            self.default_queens.push(square);
                        }
                    }
                    self.accepted = report;
                    self.status = BoardStatus::Synced;
                    return Some(found);
                }
                if self.promotion_prompt {
                    if let Some((from, to)) = pawn_on_last_rank(position, &report) {
                        let held = self.params.min_hold.is_none_or(|hold| {
                            self.run_since
                                .is_some_and(|since| now.saturating_duration_since(since) >= hold)
                        });
                        self.status = if held {
                            BoardStatus::PromotionNeeded { from, to }
                        } else {
                            BoardStatus::Settling
                        };
                        return None;
                    }
                }
            }
        }
        // No legal move explains it. A castle half made (a king or a rook in the hand, the other
        // piece set down) gets the long hold before it is a mismatch.
        let delay = match position {
            Some(p) if !self.needs_sync && castle_in_progress(p, &report) => CASTLE_HOLD_REPORTS,
            None => match &self.pending {
                Some(p) if castle_in_progress(&p.before, &report) => CASTLE_HOLD_REPORTS,
                _ => MISMATCH_REPORTS,
            },
            _ => MISMATCH_REPORTS,
        };
        // The squares to fix are those that differ from where the board should get to.
        let target = self.pending.as_ref().map_or(&self.accepted, |p| &p.after);
        self.status = if self.run >= delay {
            BoardStatus::Mismatch(differing_squares(&report, target))
        } else {
            BoardStatus::Settling
        };
        None
    }
}

/// The text for a mismatch (`Board and game do not match: e4, d5. …`), or `None` when the board
/// shows nothing to report. The wording is in `texts`.
pub fn status_text(status: &BoardStatus) -> Option<String> {
    match status {
        BoardStatus::Mismatch(squares) => Some(crate::texts::board_differs(squares)),
        BoardStatus::PromotionNeeded { .. } => Some(crate::texts::PROMOTION_PROMPT.to_string()),
        BoardStatus::Synced | BoardStatus::Settling => None,
        BoardStatus::Settling => None,
    }
}

/// `board` is `accepted` with one or two pieces taken off and nothing else changed: no piece added
/// or moved or replaced.
fn in_the_air(board: &Board, accepted: &Board) -> bool {
    let mut missing = 0;
    for square in Square::ALL {
        match (board.piece_at(square), accepted.piece_at(square)) {
            (a, b) if a == b => {}
            (None, Some(_)) => missing += 1,
            _ => return false,
        }
    }
    (1..=MAX_IN_THE_AIR).contains(&missing)
}

fn differing_squares(board: &Board, accepted: &Board) -> Vec<String> {
    Square::ALL
        .into_iter()
        .filter(|&s| board.piece_at(s) != accepted.piece_at(s))
        .take(MAX_MISMATCH_SQUARES)
        .map(|s| s.to_string())
        .collect()
}

struct Found {
    mv: BoardMove,
    /// The move is a rook move that is also the first half of a legal castle.
    starts_a_castle: bool,
}

/// The legal move after which `position` shows `board`.
fn find_move(position: &Chess, board: &Board, default_queen: bool) -> Option<Found> {
    let legal = position.legal_moves();
    for m in &legal {
        if after(position, m).board() == board {
            return Some(Found {
                mv: BoardMove {
                    uci: uci_of(m),
                    queen_by_default: false,
                },
                starts_a_castle: starts_a_castle(&legal, m),
            });
        }
    }
    // A pawn left on the last rank: the user did not put a piece down. It is a queen, unless
    // the screen says otherwise.
    for m in legal
        .iter()
        .filter(|m| default_queen && m.promotion() == Some(Role::Queen))
    {
        let mut shown = after(position, m).board().clone();
        if let Some(piece) = shown.piece_at(m.to()) {
            shown.set_piece_at(
                m.to(),
                shakmaty::Piece {
                    color: piece.color,
                    role: Role::Pawn,
                },
            );
        }
        if &shown == board {
            return Some(Found {
                mv: BoardMove {
                    uci: uci_of(m),
                    queen_by_default: true,
                },
                starts_a_castle: false,
            });
        }
    }
    None
}

/// A legal promotion of `position` after which `board` shows the pawn still on the last rank
/// (the new piece not yet put down): its squares.
fn pawn_on_last_rank(position: &Chess, board: &Board) -> Option<(String, String)> {
    position
        .legal_moves()
        .iter()
        .filter(|m| m.promotion() == Some(Role::Queen))
        .find(|m| {
            let mut shown = after(position, m).board().clone();
            if let Some(piece) = shown.piece_at(m.to()) {
                shown.set_piece_at(
                    m.to(),
                    shakmaty::Piece {
                        color: piece.color,
                        role: Role::Pawn,
                    },
                );
            }
            &shown == board
        })
        .and_then(|m| Some((m.from()?.to_string(), m.to().to_string())))
}

/// `m` moves a rook from its corner to the square it lands on when castling, and that castle is
/// legal.
fn starts_a_castle(legal: &shakmaty::MoveList, m: &Move) -> bool {
    // `legal` is the game's own move list, so the castling rights are covered.
    let (Some(from), to) = (m.from(), m.to()) else {
        return false;
    };
    legal.iter().any(|c| match c {
        Move::Castle { king, rook } if *rook == from => to == castle_rook_square(*king, *rook),
        _ => false,
    })
}

/// `board` with, on each of `squares`, a pawn replaced by the piece `reference` has there: the
/// game's queen, when it is the pawn of its colour that stands on its last rank.
fn with_default_queens(mut board: Board, reference: &Board, squares: &[Square]) -> Board {
    for &square in squares {
        if let (Some(shown), Some(game)) = (board.piece_at(square), reference.piece_at(square)) {
            let last_rank = match shown.color {
                shakmaty::Color::White => shakmaty::Rank::Eighth,
                shakmaty::Color::Black => shakmaty::Rank::First,
            };
            if shown.role == Role::Pawn
                && game.role == Role::Queen
                && shown.color == game.color
                && square.rank() == last_rank
            {
                board.set_piece_at(square, game);
            }
        }
    }
    board
}

/// A castle is half made: for some legal castle, each of the four squares (king from and to, rook
/// from and to) is empty, holds the piece that stood there before, or holds the piece that
/// stands there after the castle, and every other square is as in the game. A king or a rook
/// may be in the hand, the other already set down.
fn castle_in_progress(position: &Chess, board: &Board) -> bool {
    let before = position.board();
    position.legal_moves().iter().any(|m| {
        let Move::Castle { king, rook } = m else {
            return false;
        };
        let done = after(position, m);
        let done = done.board();
        let king_file = if rook.file() > king.file() {
            shakmaty::File::G
        } else {
            shakmaty::File::C
        };
        let four = [
            *king,
            *rook,
            Square::from_coords(king_file, king.rank()),
            castle_rook_square(*king, *rook),
        ];
        Square::ALL.into_iter().all(|s| {
            let shown = board.piece_at(s);
            if four.contains(&s) {
                shown.is_none() || shown == before.piece_at(s) || shown == done.piece_at(s)
            } else {
                shown == before.piece_at(s)
            }
        })
    })
}

/// Where the rook lands when this castle is made.
fn castle_rook_square(king: Square, rook: Square) -> Square {
    let file = if rook.file() > king.file() {
        shakmaty::File::F
    } else {
        shakmaty::File::D
    };
    Square::from_coords(file, king.rank())
}

fn after(position: &Chess, m: &Move) -> Chess {
    let mut next = position.clone();
    next.play_unchecked(*m);
    next
}

fn uci_of(m: &Move) -> String {
    shakmaty::uci::UciMove::from_move(*m, shakmaty::CastlingMode::Standard).to_string()
}
