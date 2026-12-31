//! Making puzzles from one analysed game (`design.md` decision 5): which marked moves are looked
//! at again, what the second search has to show, and the state of the step. No engine, no
//! clock, no file: the controller asks [`Maker::next_request`], hands the answer of the
//! two-line search to [`Maker::record`] and stores what comes back.

use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{Chess, EnPassantMode, Position};

use crate::analysis::marks::marks;
use crate::analysis::score::{drop, win_percent, Class};
use crate::analysis::store::{digest, AnalysisFile};
use crate::analysis::uci::Score;
use crate::archive::Entry;
use crate::puzzle::mine::{puzzle_id, MinePuzzle, MAX_LINE};
use crate::puzzle::model::start_position;

/// The user's win percentage before the move has to be at least this much: in a position that is
/// lost already the best move teaches little.
pub const MIN_BEFORE: f64 = 35.0;
/// The best line has to beat the second by at least this many points (a Blunder's worth).
pub const MIN_GAP: f64 = 15.0;
/// The most positions of one game that are searched again.
pub const MAX_POSITIONS: usize = 12;

/// A marked move that may become a puzzle.
#[derive(Debug, Clone, PartialEq)]
pub struct Wanted {
    pub ply: usize,
    /// The position before the move, the user to move.
    pub fen: String,
    pub played: String,
    /// The move before it in SAN, when there is one.
    pub last_san: Option<String>,
    /// What the move cost, in points of win probability.
    pub drop: f64,
}

/// The positions to search again: the user's `Mistake` and `Blunder` moves of a complete
/// analysis with the win percentage before at least [`MIN_BEFORE`] and two or more legal moves,
/// the largest drops first (the earlier move first among equals), at most [`MAX_POSITIONS`].
/// Empty for an analysis that is not complete.
pub fn candidates(entry: &Entry, file: &AnalysisFile) -> Vec<Wanted> {
    if !file.is_complete() {
        return Vec::new();
    }
    let Ok(positions) = entry.positions() else {
        return Vec::new();
    };
    let mut out: Vec<Wanted> = Vec::new();
    for mark in marks(entry, file, entry.colour.color()) {
        if mark.class < Class::Mistake {
            continue;
        }
        let ply = mark.ply;
        let (Some(before), Some(after), Some(pos)) = (
            file.positions.get(ply).and_then(|p| p.score()),
            file.positions.get(ply + 1).and_then(|p| p.score()),
            positions.get(ply),
        ) else {
            continue;
        };
        if win_percent(before) < MIN_BEFORE || pos.legal_moves().len() < 2 {
            continue;
        }
        out.push(Wanted {
            ply,
            fen: Fen::from_position(pos, EnPassantMode::Legal).to_string(),
            played: mark.played_uci,
            last_san: ply
                .checked_sub(1)
                .and_then(|i| san_of(positions.get(i)?, entry.moves.get(i)?)),
            drop: drop(before, after),
        });
    }
    out.sort_by(|a, b| b.drop.total_cmp(&a.drop).then(a.ply.cmp(&b.ply)));
    out.truncate(MAX_POSITIONS);
    out
}

fn san_of(pos: &Chess, uci: &str) -> Option<String> {
    let mv = uci.parse::<UciMove>().ok()?.to_move(pos).ok()?;
    let san = SanPlus::from_move(pos.clone(), mv).to_string();
    // The previous move is shown in a status line: a plain short text or nothing.
    (san.len() <= crate::puzzle::mine::MAX_SAN && san.bytes().all(|b| (0x21..0x7f).contains(&b)))
        .then_some(san)
}

/// Does the answer of the two-line search make `wanted` a puzzle? `best`, `score` and `pv` are
/// the first line and `second` the score of the second line, all from the user's side (the user
/// is to move). The best move must not be the one played, and the second line has to be worse
/// by [`MIN_GAP`] points, or to lose to a forced mate while the first does not. With no second
/// line there is no puzzle.
pub fn decide(
    wanted: &Wanted,
    game_id: &str,
    best: &str,
    score: Score,
    pv: &[String],
    second: Option<Score>,
) -> Option<MinePuzzle> {
    let second = second?;
    if best == wanted.played {
        return None;
    }
    let mated = |s: Score| matches!(s, Score::Mate(n) if n < 0);
    let gap = win_percent(score) - win_percent(second);
    if !(gap >= MIN_GAP || (mated(second) && !mated(score))) {
        return None;
    }
    let line: Vec<String> = if pv.first().map(String::as_str) == Some(best) {
        pv.iter().take(MAX_LINE).cloned().collect()
    } else {
        vec![best.to_string()]
    };
    start_position(&wanted.fen)?;
    Some(MinePuzzle {
        id: puzzle_id(&wanted.fen, best),
        fen: wanted.fen.clone(),
        best: best.to_string(),
        played: wanted.played.clone(),
        last_san: wanted.last_san.clone(),
        line,
        game_id: game_id.to_string(),
        ply: u32::try_from(wanted.ply).ok()?,
    })
}

/// Where the step stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MakerState {
    Running,
    /// `Stop`, or leaving the viewer: what is made stays, the game is not processed.
    Stopped,
    /// The engine failed: the same.
    Failed,
    /// Every position was searched.
    Done,
}

/// The step of one game.
#[derive(Debug)]
pub struct Maker {
    pub game_id: String,
    /// The digest of the game's moves, to record the game as processed.
    pub fnv: String,
    queue: Vec<Wanted>,
    next: usize,
    state: MakerState,
    made: usize,
}

impl Maker {
    /// The step for `entry` with its complete analysis `file`. With nothing to search it is
    /// `Done` at once.
    pub fn new(entry: &Entry, file: &AnalysisFile) -> Maker {
        let queue = candidates(entry, file);
        Maker {
            game_id: entry.id.clone(),
            fnv: digest(entry),
            state: if queue.is_empty() {
                MakerState::Done
            } else {
                MakerState::Running
            },
            queue,
            next: 0,
            made: 0,
        }
    }

    pub fn state(&self) -> MakerState {
        self.state
    }

    /// The positions to search.
    pub fn total(&self) -> usize {
        self.queue.len()
    }

    /// The positions searched.
    pub fn done(&self) -> usize {
        self.next
    }

    /// The puzzles made in this step (those that were kept).
    pub fn made(&self) -> usize {
        self.made
    }

    /// The number of the position being searched, as the progress line shows it.
    pub fn current(&self) -> usize {
        (self.next + 1).min(self.total())
    }

    /// The position to search next: its number and FEN. The same one comes back until it is
    /// recorded; `None` when the step is not running or has nothing left.
    pub fn next_request(&self) -> Option<(usize, String)> {
        if self.state != MakerState::Running {
            return None;
        }
        self.queue
            .get(self.next)
            .map(|w| (self.next, w.fen.clone()))
    }

    /// The answer for position `index`, which has to be the next one (else nothing changes and
    /// the result is `None`): the puzzle it gives, if any. The step is `Done` after the last.
    pub fn record(
        &mut self,
        index: usize,
        best: &str,
        score: Score,
        pv: &[String],
        second: Option<Score>,
    ) -> Option<MinePuzzle> {
        if self.state != MakerState::Running || index != self.next {
            return None;
        }
        let wanted = self.queue.get(index)?;
        let puzzle = decide(wanted, &self.game_id, best, score, pv, second);
        self.next += 1;
        if self.next >= self.queue.len() {
            self.state = MakerState::Done;
        }
        puzzle
    }

    /// A puzzle of this step was kept.
    pub fn kept(&mut self) {
        self.made += 1;
    }

    pub fn stop(&mut self) {
        if self.state == MakerState::Running {
            self.state = MakerState::Stopped;
        }
    }

    pub fn fail(&mut self) {
        if self.state == MakerState::Running {
            self.state = MakerState::Failed;
        }
    }
}

#[cfg(test)]
mod tests;
