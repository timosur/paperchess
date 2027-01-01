//! The Chessnut Air in a Lichess game (`lichess-board`, design decision 13): the recognizer
//! reads the board against the live position, a move it finds is sent like a touch move, and the
//! opponent's move is lit until it is made on the board. The board never changes the game by
//! itself: what no legal move explains is a mismatch.

use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Position};

use super::{Controller, Screen};
use crate::board::link::Phase;
use crate::board::recognition::{BoardStatus, Params, Recognizer};

impl Controller {
    /// One look at the board in a Lichess game: the connection is the caller's. Reads the
    /// positions the board reported and keeps the recognizer in step with the live game.
    pub(super) fn poll_lichess_board(&mut self, positions: Vec<shakmaty::Board>) -> bool {
        let mut changed = false;
        if self.board.phase() == Phase::Connected && self.lichess_board.is_none() {
            // A board connected in the game, or a game opened with a board connected: the old
            // recognizer (anchored on the offline game) is never used again.
            self.lichess_down = !self.play.is_connected();
            self.clear_lights();
            self.recognizer = None;
            if let Some(target) = self.play_target() {
                self.recognizer = Some(
                    Recognizer::with_params(target.position.board().clone(), Params::LICHESS)
                        .with_promotion_prompt(),
                );
                self.lichess_board = Some(target.position);
                changed = true;
            }
        }
        // While the stream is down nothing is sent: the board counts as differing from the game
        // until it shows the game's position (design 13). The board is anchored again when the
        // stream goes down and when it comes back, so what was shown meanwhile is no move.
        let down = !self.play.is_connected();
        if down != self.lichess_down && self.lichess_board.is_some() {
            let target = self.play_target();
            if let (Some(r), Some(target)) = (self.recognizer.as_mut(), target) {
                if !r.awaiting_engine_move() {
                    r.reanchor(target.position.board().clone());
                    changed = true;
                }
            }
        }
        self.lichess_down = down;
        changed |= self.play_board_sync();
        for position in positions {
            changed |= self.read_lichess_position(position);
        }
        changed
    }

    /// The board's recognizer after the game left Lichess mode: nothing of it stays.
    pub(super) fn leave_lichess_board(&mut self) -> bool {
        if self.lichess_board.take().is_none() {
            return false;
        }
        self.clear_lights();
        self.recognizer = None;
        true
    }

    /// The live position changed since the recognizer last saw it: one opponent move is lit and
    /// waited for; anything else (the user's touch move, a refused move, several moves after a
    /// reconnect, the end of the game) re-anchors and puts the lights out. `true` when what the
    /// screen shows changed.
    pub(super) fn play_board_sync(&mut self) -> bool {
        let Some(last) = self.lichess_board.clone() else {
            return false;
        };
        let Some(target) = self.play_target() else {
            return false;
        };
        if last.board() == target.position.board() {
            return false;
        }
        let Some(mut recognizer) = self.recognizer.take() else {
            self.lichess_board = None;
            return false;
        };
        let user = self.play.user_colour();
        let opponent_move = if !target.over && Some(last.turn()) != user && user.is_some() {
            single_move(&last, target.position.board())
        } else {
            None
        };
        match opponent_move {
            Some(uci) => {
                recognizer.expect_engine_move(last, target.position.board().clone());
                self.light_uci(&uci);
            }
            None => {
                self.clear_lights();
                recognizer.reanchor(target.position.board().clone());
            }
        }
        self.recognizer = Some(recognizer);
        self.lichess_board = Some(target.position);
        true
    }

    /// One position from the board: a move of the user is sent like a touch move, the opponent's
    /// move made on the board puts the lights out, a change of status is shown.
    fn read_lichess_position(&mut self, report: shakmaty::Board) -> bool {
        let Some(mut recognizer) = self.recognizer.take() else {
            return false;
        };
        let before = (
            recognizer.status().clone(),
            recognizer.awaiting_engine_move(),
        );
        let target = self.play_target();
        let wanted = target.as_ref().filter(|t| t.user_may_move);
        let found = recognizer.feed(report, wanted.map(|t| &t.position));
        let mut changed = false;
        if let Some(found) = found {
            let (from, to, promotion) = (
                found.uci.get(0..2),
                found.uci.get(2..4),
                found.uci.get(4..5),
            );
            self.play_move(from, to, promotion);
            changed = true;
            match self.play_target() {
                Some(after) if self.play.has_pending() => {
                    // The board shows the move: it is the new position of the game.
                    self.lichess_board = Some(after.position);
                }
                Some(again) => {
                    // Not sent (it cannot happen for a move found in the position).
                    recognizer.reanchor(again.position.board().clone());
                }
                None => {}
            }
        }
        if recognizer.take_engine_move_made() {
            self.clear_lights();
            changed = true;
        }
        changed |= before
            != (
                recognizer.status().clone(),
                recognizer.awaiting_engine_move(),
            );
        self.recognizer = Some(recognizer);
        // The pieces are back: the ask to move them back is done, and does not return when a piece
        // is lifted later.
        changed |= self.clear_refused_notice_when_in_sync();
        changed
    }

    /// A pawn rests on the last rank and the new piece is asked for: its squares.
    pub(super) fn promotion_needed(&self) -> Option<(String, String)> {
        if self.screen != Screen::Game {
            return None;
        }
        match self.recognizer.as_ref().map(Recognizer::status) {
            Some(BoardStatus::PromotionNeeded { from, to }) if self.lichess_board.is_some() => {
                Some((from.clone(), to.clone()))
            }
            _ => None,
        }
    }
}

/// The one legal move of `position` after which the board shows `board`, in UCI.
fn single_move(position: &Chess, board: &shakmaty::Board) -> Option<String> {
    let mut found = position
        .legal_moves()
        .into_iter()
        .filter(|m| {
            let mut next = position.clone();
            next.play_unchecked(*m);
            next.board() == board
        })
        .map(|m| UciMove::from_move(m, CastlingMode::Standard).to_string());
    let one = found.next()?;
    found.next().is_none().then_some(one)
}
