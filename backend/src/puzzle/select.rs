//! Choosing a puzzle (`design.md` decision 9). The `Puzzles` screen sets a source, a
//! difficulty band and a theme; `Start` and `Next puzzle` choose with the same choices, kept
//! in memory. Candidates are the puzzles that match; the order is **never tried** first, then
//! **failed**, then **solved**; inside a class a random one, not among the last 20 shown.
//! Random numbers come from `/dev/urandom` with a time-seeded fallback, behind [`Rng`] so the
//! tests replace it.

use self::rand_shim::Rng;

use crate::puzzle::model::Theme;
use crate::puzzle::progress::Mark;

/// The difficulty bands by rating (`design.md` decision 9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Difficulty {
    /// Under 1000.
    Easy,
    /// 1000–1599.
    Medium,
    /// 1600–1999.
    Hard,
    /// 2000 and up.
    Expert,
}

impl Difficulty {
    /// All four, in screen order.
    pub const ALL: [Difficulty; 4] = [
        Difficulty::Easy,
        Difficulty::Medium,
        Difficulty::Hard,
        Difficulty::Expert,
    ];

    /// The band of a rating.
    pub fn of(rating: u16) -> Difficulty {
        match rating {
            0..=999 => Difficulty::Easy,
            1000..=1599 => Difficulty::Medium,
            1600..=1999 => Difficulty::Hard,
            _ => Difficulty::Expert,
        }
    }

    /// Does the band contain the rating?
    pub fn contains(self, rating: u16) -> bool {
        Difficulty::of(rating) == self
    }
}

/// The theme choice: `Any` or one theme.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeChoice {
    Any,
    One(Theme),
}

/// The source of the puzzles: the bundled set or the user's own mistakes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Source {
    Bundled,
    Mine,
}

/// One candidate for [`choose`]: what the choice needs to know about a puzzle.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate<'a> {
    pub id: &'a str,
    pub rating: u16,
    pub themes: &'a [Theme],
    /// The puzzle is valid in its position (checked when chosen; an invalid one is skipped).
    pub valid: bool,
}

/// The last shown ids, most recent first, at most [`RECENT`].
pub const RECENT: usize = 20;

/// Pick a candidate. `None` when nothing matches (the screen then shows
/// `No puzzles match. Choose another difficulty or theme.` and `Start` is inactive).
///
/// `marks` gives the mark of an id (`None` when not tried). `recent` is updated with the
/// chosen id. For `Source::Mine`, difficulty and theme are not used and the order is
/// not-tried first (newest first — the caller passes the candidates newest first), then
/// failed, then solved.
pub fn choose<'a>(
    source: Source,
    difficulty: Difficulty,
    theme: ThemeChoice,
    candidates: &[Candidate<'a>],
    marks: &dyn Fn(&str) -> Option<Mark>,
    recent: &mut Vec<String>,
    rng: &mut dyn Rng,
) -> Option<Candidate<'a>> {
    // A candidate is only shown when it is valid (a puzzle that fails when chosen is skipped).
    let matching: Vec<Candidate<'a>> = candidates
        .iter()
        .copied()
        .filter(|c| c.valid)
        .filter(|c| match source {
            Source::Mine => true,
            Source::Bundled => {
                difficulty.contains(c.rating)
                    && match theme {
                        ThemeChoice::Any => true,
                        ThemeChoice::One(t) => c.themes.contains(&t),
                    }
            }
        })
        .collect();
    if matching.is_empty() {
        return None;
    }
    // Class order: untried, failed, solved. Inside a class: random, not among the last 20.
    let class_of = |c: &Candidate| match marks(c.id) {
        Some(Mark::Failed) => 1,
        Some(Mark::Solved) => 2,
        None => 0,
    };
    for class in [0u8, 1, 2] {
        let pool: Vec<Candidate<'a>> = matching
            .iter()
            .copied()
            .filter(|c| class_of(c) == class)
            .filter(|c| !recent.iter().any(|r| r == c.id))
            .collect();
        let pool = if pool.is_empty() {
            // Every candidate of this class was shown recently: show one anyway rather than
            // nothing, keeping the class order.
            let all: Vec<Candidate<'a>> = matching
                .iter()
                .copied()
                .filter(|c| class_of(c) == class)
                .collect();
            // …but never the one shown last, when there is another.
            let others: Vec<Candidate<'a>> = all
                .iter()
                .copied()
                .filter(|c| recent.first().map(String::as_str) != Some(c.id))
                .collect();
            if others.is_empty() {
                all
            } else {
                others
            }
        } else {
            pool
        };
        if !pool.is_empty() {
            let pick = pool[rng.below(pool.len()) as usize];
            recent.insert(0, pick.id.to_string());
            recent.truncate(RECENT);
            return Some(pick);
        }
    }
    None
}

/// The count line: `{n} puzzles · {s} solved · {f} failed`. `n` is the number of matching
/// puzzles (the whole source for `Mine`); the counts are of the whole source.
pub fn count_line(matching: usize, solved: usize, failed: usize) -> String {
    let noun = if matching == 1 { "puzzle" } else { "puzzles" };
    format!("{matching} {noun} · {solved} solved · {failed} failed")
}

/// A tiny random source: the tests replace it, the app uses `/dev/urandom` with a fallback.
pub mod rand_shim {
    /// A random source the tests can replace.
    pub trait Rng {
        /// A number in `0..n` (`n > 0`).
        fn below(&mut self, n: usize) -> u32;
    }

    /// The app's source: `/dev/urandom`, else a time-seeded xorshift (never panics; on a
    /// tablet `/dev/urandom` exists).
    pub struct SystemRng {
        state: u64,
        file: Option<std::fs::File>,
    }

    impl SystemRng {
        pub fn new() -> SystemRng {
            let state = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos() as u64)
                .unwrap_or(0x2545F4914F6CDD1D)
                ^ std::process::id() as u64;
            SystemRng {
                state: state | 1,
                file: std::fs::File::open("/dev/urandom").ok(),
            }
        }
    }

    impl Default for SystemRng {
        fn default() -> SystemRng {
            SystemRng::new()
        }
    }

    impl Rng for SystemRng {
        fn below(&mut self, n: usize) -> u32 {
            if n == 0 {
                return 0;
            }
            let mut buf = [0u8; 4];
            let mut value = None;
            if let Some(f) = self.file.as_mut() {
                if read_exact(f, &mut buf) {
                    value = Some(u32::from_le_bytes(buf));
                }
            }
            let value = value.unwrap_or_else(|| {
                // xorshift64 seeded from time and pid.
                self.state ^= self.state << 13;
                self.state ^= self.state >> 7;
                self.state ^= self.state << 17;
                self.state as u32
            });
            value % n as u32
        }
    }

    fn read_exact(f: &mut std::fs::File, buf: &mut [u8]) -> bool {
        use std::io::Read;
        match f.read_exact(buf) {
            Ok(()) => true,
            Err(_) => false,
        }
    }
}

#[cfg(test)]
mod tests;
