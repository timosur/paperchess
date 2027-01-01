//! A game in progress on Lichess (design decision 12): the position, rebuilt from the `moves` of
//! every `gameFull` and `gameState`, the players, the clocks and the status. What Lichess sends is
//! untrusted: a message with an illegal move is refused as a whole and the game stays as it was.

use std::time::Instant;

use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Move, Position};

use super::wire::{GameFull, GameState, OpponentGone, Player, Status};
use crate::material::{self, Material};
use crate::texts;

/// Why a game was not taken.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LiveError {
    /// Another variant or start position: it is not shown and the app cannot play it.
    Unsupported,
    /// The user is neither player, or a move is illegal, or a message does not fit the game.
    Unreadable,
}

impl LiveError {
    /// The status text of the game screen.
    pub fn text(self) -> &'static str {
        match self {
            LiveError::Unsupported => texts::LICHESS_GAME_UNSUPPORTED,
            LiveError::Unreadable => texts::LICHESS_GAME_UNREADABLE,
        }
    }
}

/// The clocks as the server last said them, with the moment they arrived.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Clocks {
    pub wtime: u64,
    pub btime: u64,
    pub winc: u64,
    pub binc: u64,
    pub received_at: Instant,
}

/// The moves of `list` played from the start position. `None` when one is not legal.
fn replay(list: &[String]) -> Option<(Chess, Vec<Move>)> {
    let mut pos = Chess::default();
    let mut moves = Vec::with_capacity(list.len());
    for text in list {
        let m = find_move(&pos, text)?;
        pos.play_unchecked(m);
        moves.push(m);
    }
    Some((pos, moves))
}

/// The legal move that `text` names. Lichess writes a castling move as the king's two squares
/// (`e1g1`) or as king takes rook (`e1h1`); both name the same move.
pub fn find_move(pos: &Chess, text: &str) -> Option<Move> {
    let wanted: UciMove = text.parse().ok()?;
    pos.legal_moves().into_iter().find(|m| {
        UciMove::from_move(*m, CastlingMode::Standard) == wanted
            || UciMove::from_move(*m, CastlingMode::Chess960) == wanted
    })
}

#[derive(Debug, Clone)]
pub struct LiveGame {
    pub id: String,
    pub user: Color,
    pub white: Player,
    pub black: Player,
    pub rated: bool,
    pub speed: String,
    /// The time control: minutes and seconds of increment.
    pub control: Option<(u64, u64)>,
    pub created_at: Option<u64>,
    position: Chess,
    moves: Vec<Move>,
    pub clocks: Clocks,
    pub status: Status,
    pub winner: Option<Color>,
    pub wdraw: bool,
    pub bdraw: bool,
    pub opponent_gone: Option<OpponentGone>,
}

impl LiveGame {
    /// The game of a `gameFull`; `user` is the side of the signed-in user. Fails for a game the
    /// app cannot play and for moves that are not legal.
    pub fn from_full(full: &GameFull, user: Color, now: Instant) -> Result<LiveGame, LiveError> {
        if full.variant != "standard" || !full.startpos {
            return Err(LiveError::Unsupported);
        }
        let (position, moves) = replay(&full.state.moves).ok_or(LiveError::Unreadable)?;
        let state = &full.state;
        Ok(LiveGame {
            id: full.id.clone(),
            user,
            white: full.white.clone(),
            black: full.black.clone(),
            rated: full.rated,
            speed: full.speed.clone(),
            control: full
                .clock
                .map(|c| (c.initial_ms / 60_000, c.increment_ms / 1000)),
            created_at: full.created_at,
            position,
            moves,
            clocks: Clocks {
                wtime: state.wtime,
                btime: state.btime,
                winc: state.winc,
                binc: state.binc,
                received_at: now,
            },
            status: state.status,
            winner: state.winner,
            wdraw: state.wdraw,
            bdraw: state.bdraw,
            opponent_gone: None,
        })
    }

    /// A `gameState`: the position is rebuilt from its moves. An illegal move refuses the whole
    /// update and the game stays as it was.
    pub fn apply_state(&mut self, state: &GameState, now: Instant) -> Result<(), LiveError> {
        let (position, moves) = replay(&state.moves).ok_or(LiveError::Unreadable)?;
        self.position = position;
        self.moves = moves;
        self.clocks = Clocks {
            wtime: state.wtime,
            btime: state.btime,
            winc: state.winc,
            binc: state.binc,
            received_at: now,
        };
        self.status = state.status;
        self.winner = state.winner;
        self.wdraw = state.wdraw;
        self.bdraw = state.bdraw;
        Ok(())
    }

    pub fn apply_opponent_gone(&mut self, gone: OpponentGone) {
        self.opponent_gone = gone.gone.then_some(gone);
    }

    pub fn position(&self) -> &Chess {
        &self.position
    }

    pub fn fen(&self) -> String {
        shakmaty::fen::Fen::from_position(&self.position, EnPassantMode::Legal).to_string()
    }

    /// The pieces taken and the lead, with `pending` (a move sent and not yet confirmed) played.
    pub fn material(&self, pending: Option<Move>) -> Material {
        material::of(&Chess::default(), self.moves.iter().copied().chain(pending))
    }

    pub fn plies(&self) -> usize {
        self.moves.len()
    }

    /// The last move as Lichess writes it to the Board API (`e1g1` for castling).
    pub fn last_move(&self) -> Option<String> {
        self.moves
            .last()
            .map(|m| UciMove::from_move(*m, CastlingMode::Standard).to_string())
    }

    /// The move at `index` as Lichess writes it (`e1g1` for castling).
    pub fn uci_at(&self, index: usize) -> Option<String> {
        self.moves
            .get(index)
            .map(|m| UciMove::from_move(*m, CastlingMode::Standard).to_string())
    }

    /// The moves in SAN, for the `moves` field of the state.
    pub fn sans(&self) -> Vec<String> {
        let mut pos = Chess::default();
        let mut out = Vec::with_capacity(self.moves.len());
        for m in &self.moves {
            out.push(SanPlus::from_move_and_play_unchecked(&mut pos, *m).to_string());
        }
        out
    }

    pub fn turn(&self) -> Color {
        self.position.turn()
    }

    pub fn is_over(&self) -> bool {
        self.status.is_over()
    }

    pub fn user_to_move(&self) -> bool {
        !self.is_over() && self.turn() == self.user
    }

    pub fn opponent(&self) -> &Player {
        match self.user {
            Color::White => &self.black,
            Color::Black => &self.white,
        }
    }

    /// `Bob (1832)` for the opponent, `You (1710)` for the user; no rating, no brackets.
    pub fn player_line(&self, colour: Color) -> String {
        let (player, name) = if colour == self.user {
            (
                match colour {
                    Color::White => &self.white,
                    Color::Black => &self.black,
                },
                "You",
            )
        } else {
            (self.opponent(), self.opponent().name.as_str())
        };
        match player.rating {
            Some(r) => format!("{name} ({r})"),
            None => name.to_string(),
        }
    }

    /// `Rapid 10 + 5 · casual`.
    pub fn info_line(&self) -> String {
        let mode = super::seek::mode(self.rated);
        let mut speed = self.speed.clone();
        if let Some(first) = speed.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        match self.control {
            Some((m, s)) if !speed.is_empty() => format!("{speed} {m} + {s} · {mode}"),
            Some((m, s)) => format!("{m} + {s} · {mode}"),
            None if !speed.is_empty() => format!("{speed} · {mode}"),
            None => mode.to_string(),
        }
    }

    /// The status line: the result when the game is over, else whose move it is.
    pub fn status_line(&self) -> String {
        match self.result_text() {
            Some(text) => text,
            None if self.user_to_move() => texts::YOUR_MOVE_LICHESS.to_string(),
            None => texts::waiting_for(&self.opponent().name),
        }
    }

    /// The result of a game that is over; `None` while it runs.
    pub fn result_text(&self) -> Option<String> {
        result_text(self.status, self.winner, self.user, &self.opponent().name)
    }
}

/// The text of a finished game from its status and winner, for the user on `user`'s side and an
/// opponent called `name`. `None` for `created` and `started`.
pub fn result_text(
    status: Status,
    winner: Option<Color>,
    user: Color,
    name: &str,
) -> Option<String> {
    let user_won = winner == Some(user);
    let decided = winner.is_some();
    Some(match status {
        Status::Created | Status::Started => return None,
        Status::Mate if user_won => texts::CHECKMATE_USER_WINS.to_string(),
        Status::Mate if decided => texts::checkmate_wins(name),
        Status::Resign if user_won => texts::opponent_resigned(name),
        Status::Resign if decided => texts::you_resigned(name),
        Status::Stalemate => texts::STALEMATE.to_string(),
        Status::Draw => texts::DRAW.to_string(),
        Status::OutOfTime if decided => texts::time_is_up(user_won, name),
        Status::OutOfTime => texts::DRAW.to_string(),
        Status::Timeout if decided => texts::left_the_game(user_won, name),
        Status::Timeout => texts::DRAW.to_string(),
        Status::Aborted => texts::ABORTED.to_string(),
        Status::NoStart => texts::ABORTED_NO_START.to_string(),
        Status::InsufficientMaterialClaim => texts::INSUFFICIENT_MATERIAL.to_string(),
        _ => texts::GAME_ENDED.to_string(),
    })
}
