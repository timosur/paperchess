//! The state machine of one analysis run: which position is searched next, what was scored,
//! how far it is and how long it will take. No I/O, no engine, no clock: the controller asks
//! [`Run::next_request`], hands the engine's answer to [`Run::record`] with the time it took, and
//! saves [`Run::file`] when it wants to.

use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{Chess, EnPassantMode};

use super::store::{AnalysisFile, Over, Position};
use super::uci::Score;
use crate::archive::Entry;

/// Where a run stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunState {
    Running,
    /// Ended by `Stop` or by leaving the viewer; the finished positions are kept.
    Stopped,
    /// The engine failed; the finished positions are kept.
    Failed,
    /// Every position has its evaluation.
    Done,
}

/// The position to search next.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Request {
    /// The number of plies before it (`positions[index]` of the file).
    pub index: usize,
    pub fen: String,
}

pub struct Run {
    positions: Vec<Chess>,
    file: AnalysisFile,
    state: RunState,
    /// Searches finished in this run and the milliseconds they took: the average is the
    /// estimate for the rest (positions of an earlier run are not counted).
    scored: u64,
    spent_ms: u64,
}

impl Run {
    /// A run for `entry`: from the first position, or, with `existing` (a good file of this game
    /// and these settings), at the first missing position. `None` for a game with no move or one
    /// whose positions cannot be replayed.
    pub fn new(entry: &Entry, existing: Option<AnalysisFile>, engine: &str) -> Option<Run> {
        if entry.moves.is_empty() {
            return None;
        }
        let positions = entry.positions().ok()?;
        let file = existing.unwrap_or_else(|| AnalysisFile::new(entry, engine));
        if file.positions.len() > positions.len() {
            return None;
        }
        let mut run = Run {
            positions,
            file,
            state: RunState::Running,
            scored: 0,
            spent_ms: 0,
        };
        run.skip_decided();
        Some(run)
    }

    pub fn file(&self) -> &AnalysisFile {
        &self.file
    }

    pub fn state(&self) -> RunState {
        self.state
    }

    /// The positions of the game, `total()` of them.
    pub fn total(&self) -> usize {
        self.positions.len()
    }

    /// The positions that have their evaluation.
    pub fn done(&self) -> usize {
        self.file.positions.len()
    }

    /// Positions decided by the rules get their value without a search.
    fn skip_decided(&mut self) {
        while let Some(pos) = self.positions.get(self.file.positions.len()) {
            match Over::of(pos) {
                Some(over) => self.file.positions.push(Position::over(over)),
                None => break,
            }
        }
        if self.file.is_complete() {
            self.state = RunState::Done;
        }
    }

    /// The next position to search, or `None` when the run is not running or has nothing left
    /// (then it is `Done`). The same position comes back until it is recorded.
    pub fn next_request(&mut self) -> Option<Request> {
        if self.state != RunState::Running {
            return None;
        }
        self.skip_decided();
        let index = self.file.positions.len();
        let pos = self.positions.get(index)?;
        Some(Request {
            index,
            fen: Fen::from_position(pos, EnPassantMode::Legal).to_string(),
        })
    }

    /// Keep the engine's answer for `index`, which has to be the next position, and the time the
    /// search took. `false` (nothing changed) for another index, a run that is not running, or a
    /// best move that is not a move.
    pub fn record(
        &mut self,
        index: usize,
        score: Score,
        best: &str,
        pv: &[String],
        took_ms: u64,
    ) -> bool {
        if self.state != RunState::Running || index != self.file.positions.len() {
            return false;
        }
        let Some(pos) = self.positions.get(index) else {
            return false;
        };
        let legal = best
            .parse::<UciMove>()
            .ok()
            .is_some_and(|m| m.to_move(pos).is_ok());
        if !legal {
            return false;
        }
        self.file.positions.push(Position::scored(score, best, pv));
        self.scored += 1;
        self.spent_ms = self.spent_ms.saturating_add(took_ms);
        self.skip_decided();
        true
    }

    /// The engine failed: the finished positions stay.
    pub fn fail(&mut self) {
        if self.state == RunState::Running {
            self.state = RunState::Failed;
        }
    }

    /// `Stop`, or leaving the viewer.
    pub fn stop(&mut self) {
        if self.state == RunState::Running {
            self.state = RunState::Stopped;
        }
    }

    /// The seconds left, from the third finished search of this run on: the average time of the
    /// searches so far times the positions that are left.
    pub fn seconds_left(&self) -> Option<u64> {
        if self.scored < 3 || self.state != RunState::Running {
            return None;
        }
        let left = (self.total() - self.done()) as u64;
        Some(
            (self.spent_ms / self.scored)
                .saturating_mul(left)
                .div_ceil(1000),
        )
    }

    /// The number of the position being searched, as the progress line shows it
    /// (`Analysing… 1 of 81` before anything is finished).
    pub fn current(&self) -> usize {
        (self.done() + 1).min(self.total())
    }
}

#[cfg(test)]
mod tests;
