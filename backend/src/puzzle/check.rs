//! The checker: the user's move against the stored solution, the opponent's reply, and the
//! end of the puzzle (`design.md` decision 2 and the `Moves are checked against the solution`
//! requirement). No engine is used; the position is replayed with shakmaty only.
//!
//! A move is correct when it equals the solution's move (castling is castle-aware, so `e1g1`
//! and `e1h1` are one castle) **or** when it checkmates. After a correct move that is not the
//! last, the reply is played at once. A wrong move changes nothing.

use shakmaty::{Chess, Color, Position};

use crate::puzzle::model::{parse_move_strict, resolve};

/// What a played move did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// Correct and not the last move: the opponent's reply was played.
    Correct,
    /// The last move of the solution was played: `Solved!`.
    Solved,
    /// The move checkmated: `Solved!`, whatever the solution said.
    Mated,
    /// Not the solution and not a mate: the position is unchanged.
    Wrong,
    /// The string is not a move at all: the position is unchanged.
    Malformed,
}

/// One puzzle being solved. `index` counts the user's moves already played (the solution index
/// of the next move is `2 * index`). `Try again` calls [`Solver::restart`]; leaving and coming
/// back builds a new `Solver`, which is the start position again.
#[derive(Debug, Clone)]
pub struct Solver {
    fen: String,
    solution: Vec<String>,
    pos: Chess,
    index: usize,
}

impl Solver {
    /// A solver for a puzzle. The caller has validated the puzzle already (or the first move
    /// is simply not resolvable and every move reads `Malformed`; nothing panics).
    pub fn new(fen: &str, solution: &[String]) -> Option<Solver> {
        let pos = crate::puzzle::model::start_position(fen)?;
        Some(Solver {
            fen: fen.to_string(),
            solution: solution.to_vec(),
            pos,
            index: 0,
        })
    }

    /// The position the puzzle started from, as a FEN.
    pub fn start_fen(&self) -> &str {
        &self.fen
    }

    /// The position as it stands.
    pub fn pos(&self) -> &Chess {
        &self.pos
    }

    /// Whose move it is (always the user's between moves: replies are played at once).
    pub fn turn(&self) -> Color {
        self.pos.turn()
    }

    /// The user's moves played so far.
    pub fn index(&self) -> usize {
        self.index
    }

    /// Is the solution played to the end?
    pub fn solved(&self) -> bool {
        self.index * 2 >= self.solution.len()
    }

    /// The next solution move of the user (for the hint), when the puzzle is not solved.
    pub fn next_user_move(&self) -> Option<&str> {
        self.solution.get(self.index * 2).map(String::as_str)
    }

    /// Play a move of the user. The position changes only for a correct move (plus the reply).
    pub fn play(&mut self, uci: &str) -> Step {
        if parse_move_strict(uci).is_none() {
            return Step::Malformed;
        }
        let played = match resolve(&self.pos, uci) {
            Some(m) => m,
            None => return Step::Malformed,
        };
        let want = match self.solution.get(self.index * 2) {
            Some(w) => w,
            // The puzzle is complete already: nothing to play.
            None => return Step::Malformed,
        };
        let is_solution = resolve(&self.pos, want) == Some(played);
        let after = match self.pos.clone().play(played) {
            Ok(after) => after,
            Err(_) => return Step::Malformed,
        };
        if !is_solution && !after.is_checkmate() {
            return Step::Wrong;
        }
        self.pos = after;
        self.index += 1;
        if self.pos.is_checkmate() {
            return Step::Mated;
        }
        if self.solved() {
            return Step::Solved;
        }
        // The opponent's reply is part of the solution and legal by validation; play it.
        if let Some(reply) = self.solution.get(self.index * 2 - 1) {
            if let Some(rm) = resolve(&self.pos, reply) {
                if let Ok(after) = self.pos.clone().play(rm) {
                    self.pos = after;
                }
            }
        }
        Step::Correct
    }

    /// Restart from the start position (`Try again`): the same attempt, no new mark.
    pub fn restart(&mut self) {
        if let Some(pos) = crate::puzzle::model::start_position(&self.fen) {
            self.pos = pos;
        }
        self.index = 0;
    }
}
#[cfg(test)]
mod tests;
