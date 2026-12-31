//! The numbers of an analysis as the short texts the viewer shows. Pure functions: the scores
//! are from the user's side (see [`for_user`]), the texts are plain strings.

use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{Chess, Color, EnPassantMode, Position as _};

use super::score::{classify_move, win_percent, Class};
use super::store::AnalysisFile;
use super::uci::Score;
use crate::archive::Entry;

/// The minus sign of the texts (U+2212), not the hyphen.
const MINUS: char = '\u{2212}';

/// A score from the side to move, read from the user's side: `to_move_is_user` says whose turn
/// it is in the position the score belongs to.
pub fn for_user(score: Score, to_move_is_user: bool) -> Score {
    if to_move_is_user {
        return score;
    }
    match score {
        Score::Cp(v) => Score::Cp(v.saturating_neg()),
        Score::Mate(v) => Score::Mate(v.saturating_neg()),
    }
}

/// The evaluation as text, from the user's side: `+0.4`, `−5.2`, `0.0`, `Mate in 3`,
/// `Mated in 3`, `Checkmate` (the position is the end of the game: mate on the board), and
/// beyond ten pawns `+10+` or `−10+`. Centipawns are rounded to a tenth of a pawn, halves away
/// from zero; a value that rounds to 0 is `0.0`, never `−0.0`.
pub fn eval_text(score: Score) -> String {
    match score {
        Score::Mate(0) => "Checkmate".to_string(),
        Score::Mate(n) if n > 0 => format!("Mate in {n}"),
        Score::Mate(n) => format!("Mated in {}", n.unsigned_abs()),
        Score::Cp(cp) => {
            let magnitude = cp.unsigned_abs();
            if magnitude > 1000 {
                return format!("{}10+", if cp > 0 { '+' } else { MINUS });
            }
            let tenths = (magnitude + 5) / 10;
            let sign = match cp {
                _ if tenths == 0 => "",
                c if c > 0 => "+",
                _ => "\u{2212}",
            };
            format!("{sign}{}.{}", tenths / 10, tenths % 10)
        }
    }
}

/// The word of a class: `Inaccuracy`, `Mistake`, `Blunder`.
pub fn class_name(class: Class) -> &'static str {
    match class {
        Class::Inaccuracy => "Inaccuracy",
        Class::Mistake => "Mistake",
        Class::Blunder => "Blunder",
    }
}

/// How many marks of each class.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub inaccuracy: u32,
    pub mistake: u32,
    pub blunder: u32,
}

impl Counts {
    pub fn add(&mut self, class: Class) {
        let slot = match class {
            Class::Inaccuracy => &mut self.inaccuracy,
            Class::Mistake => &mut self.mistake,
            Class::Blunder => &mut self.blunder,
        };
        *slot = slot.saturating_add(1);
    }

    pub fn total(&self) -> u32 {
        self.inaccuracy
            .saturating_add(self.mistake)
            .saturating_add(self.blunder)
    }
}

fn counted(n: u32, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

/// The line of counts, worst first, classes with none left out: `1 blunder · 2 mistakes ·
/// 3 inaccuracies`. `No mistakes found.` when there are none.
pub fn counts_text(counts: Counts) -> String {
    let parts: Vec<String> = [
        (counts.blunder, "blunder", "blunders"),
        (counts.mistake, "mistake", "mistakes"),
        (counts.inaccuracy, "inaccuracy", "inaccuracies"),
    ]
    .into_iter()
    .filter(|(n, _, _)| *n > 0)
    .map(|(n, one, many)| counted(n, one, many))
    .collect();
    if parts.is_empty() {
        crate::texts::NO_MISTAKES.to_string()
    } else {
        parts.join(" \u{b7} ")
    }
}

/// The time left, rounded up and worded for the progress line: `about 40 s`, from 100 s on in
/// steps of 30 s as minutes (`about 2 min`, `about 2 min 30 s`). Up to 10 s steps below 100 s.
pub fn time_left_text(seconds: u64) -> String {
    let up10 = seconds.div_ceil(10).max(1).saturating_mul(10);
    if up10 < 100 {
        return format!("about {up10} s");
    }
    let up30 = seconds.div_ceil(30).saturating_mul(30);
    let (m, s) = (up30 / 60, up30 % 60);
    if s == 0 {
        format!("about {m} min")
    } else {
        format!("about {m} min {s} s")
    }
}

/// One marked move of the user, with everything the viewer and a later puzzle change need.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Mark {
    /// The index of the move (0-based); the position before it is `positions[ply]`.
    pub ply: usize,
    /// The move number as written: 12 for the 23rd and the 24th ply.
    pub number: usize,
    /// The user plays Black (the move is written `12…`).
    pub black: bool,
    /// The played move and the better one in SAN, both worked out in the position before.
    pub san: String,
    pub best_san: String,
    pub class: Class,
    /// The evaluations from the user's side: of the position before at best play, and after the
    /// played move.
    pub eval_before: String,
    pub eval_after: String,
    pub played_uci: String,
    pub best_uci: String,
    /// The position before the move.
    pub fen: String,
}

fn fen_of(pos: &Chess) -> String {
    Fen::from_position(pos, EnPassantMode::Legal).to_string()
}

fn san_of(pos: &Chess, uci: &str) -> Option<String> {
    let mv = uci.parse::<UciMove>().ok()?.to_move(pos).ok()?;
    Some(SanPlus::from_move(pos.clone(), mv).to_string())
}

/// The user's marked moves of `entry`, in the order of the game, from the evaluations of `file`.
/// Only moves whose two positions both have an evaluation are looked at (a partial or stale
/// result marks what it can), the opponent's moves never, and the engine's own best move never.
/// Everything is replayed from the stored game: a bad file gives fewer marks, never a panic.
pub fn marks(entry: &Entry, file: &AnalysisFile, colour: Color) -> Vec<Mark> {
    let Ok(positions) = entry.positions() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for (ply, played) in entry.moves.iter().enumerate() {
        let (Some(before), Some(after), Some(pos)) = (
            file.positions.get(ply),
            file.positions.get(ply + 1),
            positions.get(ply),
        ) else {
            break;
        };
        if pos.turn() != colour {
            continue;
        }
        let (Some(s_before), Some(s_after)) = (before.score(), after.score()) else {
            continue;
        };
        let Some(best) = before.best.as_deref() else {
            continue;
        };
        let Some(class) = classify_move(s_before, s_after, best == played) else {
            continue;
        };
        let (Some(san), Some(best_san)) = (san_of(pos, played), san_of(pos, best)) else {
            continue;
        };
        out.push(Mark {
            ply,
            number: ply / 2 + 1,
            black: colour == Color::Black,
            san,
            best_san,
            class,
            eval_before: eval_text(for_user(s_before, true)),
            eval_after: eval_text(for_user(s_after, false)),
            played_uci: played.clone(),
            best_uci: best.to_string(),
            fen: fen_of(pos),
        });
    }
    out
}

/// The counts of the classes of `marks`.
pub fn counts(marks: &[Mark]) -> Counts {
    let mut c = Counts::default();
    for m in marks {
        c.add(m.class);
    }
    c
}

/// The evaluation of the position after `ply` plies for the user (`colour`), as text and as the
/// user's win probability (0 to 100), for the evaluation bar. `None` when that position has no
/// evaluation.
pub fn evaluation_at(
    file: &AnalysisFile,
    positions: &[Chess],
    ply: usize,
    colour: Color,
) -> Option<(String, f64)> {
    let score = file.positions.get(ply)?.score()?;
    let to_move_is_user = positions.get(ply)?.turn() == colour;
    let user = for_user(score, to_move_is_user);
    Some((eval_text(user), win_percent(user)))
}

#[cfg(test)]
mod tests;
