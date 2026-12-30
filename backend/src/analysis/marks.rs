//! The numbers of an analysis as the short texts the viewer shows. Pure functions: the scores
//! are from the user's side (see [`for_user`]), the texts are plain strings.

use super::score::Class;
use super::uci::Score;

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

#[cfg(test)]
mod tests;
