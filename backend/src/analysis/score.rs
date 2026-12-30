//! Win probability and the marks, as Lichess computes them. The formula, the clamp and the three
//! thresholds were checked against the source of `lichess-org/scalachess` (`core/src/main/scala/
//! eval.scala`, `WinPercent`) and `lichess-org/lila` (`modules/tree/src/main/Advice.scala`,
//! `CpAdvice`); see design decision 2. All scores are from the side to move, as the engine
//! sends them; the user's side is applied by the callers of [`classify_move`].

use super::uci::Score;

/// The multiplier of Lichess's logistic curve.
const MULTIPLIER: f64 = 0.003_682_08;
/// Centipawns beyond this count as this much.
const CP_LIMIT: i32 = 1000;

/// The drops, in points of win probability, from which a move gets a mark.
pub const INACCURACY_POINTS: f64 = 5.0;
pub const MISTAKE_POINTS: f64 = 10.0;
pub const BLUNDER_POINTS: f64 = 15.0;

/// How bad a move was.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Class {
    Inaccuracy,
    Mistake,
    Blunder,
}

impl Class {
    /// The symbol after the move: `?!`, `?`, `??`.
    pub fn symbol(self) -> &'static str {
        match self {
            Class::Inaccuracy => "?!",
            Class::Mistake => "?",
            Class::Blunder => "??",
        }
    }
}

/// The chance, 0 to 100, that the side the score belongs to wins. A forced mate for it is 100,
/// against it 0 (also a mate of 0 moves: the side is mated on the board).
pub fn win_percent(score: Score) -> f64 {
    match score {
        Score::Mate(n) if n > 0 => 100.0,
        Score::Mate(_) => 0.0,
        Score::Cp(cp) => {
            let cp = f64::from(cp.clamp(-CP_LIMIT, CP_LIMIT));
            50.0 + 50.0 * (2.0 / (1.0 + (-MULTIPLIER * cp).exp()) - 1.0)
        }
    }
}

/// What the user's move cost, in points, never below 0. `before` is the score of the position
/// the user moved in (the user to move: best play), `after` the score of the position that
/// followed (the opponent to move).
pub fn drop(before: Score, after: Score) -> f64 {
    let after_for_user = 100.0 - win_percent(after);
    (win_percent(before) - after_for_user).max(0.0)
}

/// The mark for a drop of `points`, if any.
pub fn classify(points: f64) -> Option<Class> {
    if points >= BLUNDER_POINTS {
        Some(Class::Blunder)
    } else if points >= MISTAKE_POINTS {
        Some(Class::Mistake)
    } else if points >= INACCURACY_POINTS {
        Some(Class::Inaccuracy)
    } else {
        None
    }
}

/// The mark of one move of the user. The engine's own best move is never marked, whatever the
/// two scores say (search noise must not make it a mistake).
pub fn classify_move(before: Score, after: Score, played_is_best: bool) -> Option<Class> {
    if played_is_best {
        return None;
    }
    classify(drop(before, after))
}

#[cfg(test)]
mod tests;
