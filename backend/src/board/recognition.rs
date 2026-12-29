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
}

pub struct Recognizer {
    accepted: Board,
    /// The board must match `accepted` once before moves are read again.
    needs_sync: bool,
    /// The last report and how many reports in a row were the same.
    last: Option<Board>,
    run: u32,
    status: BoardStatus,
}

impl Recognizer {
    /// Start with the game's position as the accepted one. A board just connected must match it
    /// before it can play a move.
    pub fn new(accepted: Board) -> Recognizer {
        Recognizer {
            accepted,
            needs_sync: true,
            last: None,
            run: 0,
            status: BoardStatus::Synced,
        }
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
    }

    /// One report. `position` is the game's position when a board move is wanted now (the
    /// user's turn, the game on, the engine not thinking), else `None`: then no move is read,
    /// and a changed board is judged like any other unexplained position.
    ///
    /// Returns the user's move when this report completes one. The accepted position is then the
    /// board as it is.
    ///
    /// A pawn on the first or last rank matches whatever piece of its colour the game has there
    /// (a pawn left on the last rank, see [`BoardMove::queen_by_default`]): a pawn cannot stand
    /// there legally, so this hides no real difference.
    ///
    /// When a position is given and the board is in sync, it is the position the recognizer has
    /// accepted (checked in debug builds): the caller re-anchors after every change of the game.
    pub fn feed(&mut self, report: Board, position: Option<&Chess>) -> Option<BoardMove> {
        let report = with_game_pieces_on_the_last_ranks(report, &self.accepted);
        if !self.needs_sync {
            if let Some(position) = position {
                debug_assert_eq!(
                    &with_game_pieces_on_the_last_ranks(self.accepted.clone(), position.board()),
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
        }
        if self.run < STABLE_REPORTS {
            // Not settled: what was shown stays until a stable position replaces it.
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
                if let Some(found) = find_move(position, &report) {
                    // A rook set down on its castling square is a rook move, and the first half
                    // of a castle: give the king time to follow before playing it.
                    if found.starts_a_castle && self.run < CASTLE_HOLD_REPORTS {
                        self.status = BoardStatus::Settling;
                        return None;
                    }
                    let found = found.mv;
                    self.accepted = report;
                    self.status = BoardStatus::Synced;
                    return Some(found);
                }
            }
        }
        // No legal move explains it. A king on its castling square with the rook still in its
        // corner is a castle half made: it gets the long hold before it is a mismatch.
        let delay = match position {
            Some(p) if !self.needs_sync && king_first_castle(p, &report) => CASTLE_HOLD_REPORTS,
            _ => MISMATCH_REPORTS,
        };
        self.status = if self.run >= delay {
            BoardStatus::Mismatch(differing_squares(&report, &self.accepted))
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
        BoardStatus::Synced | BoardStatus::Settling => None,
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
fn find_move(position: &Chess, board: &Board) -> Option<Found> {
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
    for m in legal.iter().filter(|m| m.promotion() == Some(Role::Queen)) {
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

/// `board` with every pawn on the first or last rank replaced by the piece of its colour that
/// `reference` has on that square, when that is not a pawn.
fn with_game_pieces_on_the_last_ranks(mut board: Board, reference: &Board) -> Board {
    for square in Square::ALL {
        if !matches!(
            square.rank(),
            shakmaty::Rank::First | shakmaty::Rank::Eighth
        ) {
            continue;
        }
        if let (Some(shown), Some(game)) = (board.piece_at(square), reference.piece_at(square)) {
            if shown.role == Role::Pawn && game.role != Role::Pawn && shown.color == game.color {
                board.set_piece_at(square, game);
            }
        }
    }
    board
}

/// The king stands on the square it would reach by castling, and its rook is still in its corner,
/// and that castle is legal: the user is castling and has moved the king first.
fn king_first_castle(position: &Chess, board: &Board) -> bool {
    position.legal_moves().iter().any(|m| {
        let Move::Castle { king, rook } = m else {
            return false;
        };
        let mut half = after(position, m).board().clone();
        let rook_square = castle_rook_square(*king, *rook);
        let Some(piece) = half.piece_at(rook_square) else {
            return false;
        };
        half.discard_piece_at(rook_square);
        half.set_piece_at(*rook, piece);
        &half == board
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
