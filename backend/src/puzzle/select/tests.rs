use super::*;
use crate::puzzle::model::Theme;

struct Seq(Vec<u32>);

impl Rng for Seq {
    fn below(&mut self, n: usize) -> u32 {
        let v = if self.0.is_empty() {
            0
        } else {
            self.0.remove(0)
        };
        v % n as u32
    }
}

const FORK: &[Theme] = &[Theme::Fork];
const PIN: &[Theme] = &[Theme::Pin];
const BOTH: &[Theme] = &[Theme::Fork, Theme::Pin];

fn c(id: &'static str, rating: u16, themes: &'static [Theme]) -> Candidate<'static> {
    Candidate {
        id,
        rating,
        themes,
        valid: true,
    }
}

fn none(_: &str) -> Option<Mark> {
    None
}

fn pick(
    cands: &[Candidate<'static>],
    d: Difficulty,
    t: ThemeChoice,
    marks: &dyn Fn(&str) -> Option<Mark>,
    recent: &mut Vec<String>,
) -> Option<&'static str> {
    choose(
        Source::Bundled,
        d,
        t,
        cands,
        marks,
        recent,
        &mut Seq(vec![]),
    )
    .map(|c| c.id)
}

#[test]
fn the_bands_split_at_1000_1600_and_2000() {
    assert_eq!(Difficulty::of(0), Difficulty::Easy);
    assert_eq!(Difficulty::of(999), Difficulty::Easy);
    assert_eq!(Difficulty::of(1000), Difficulty::Medium);
    assert_eq!(Difficulty::of(1599), Difficulty::Medium);
    assert_eq!(Difficulty::of(1600), Difficulty::Hard);
    assert_eq!(Difficulty::of(1999), Difficulty::Hard);
    assert_eq!(Difficulty::of(2000), Difficulty::Expert);
    assert_eq!(Difficulty::of(4000), Difficulty::Expert);
}

#[test]
fn choosing_a_band_and_theme_only_gives_matching_puzzles() {
    let cands = [
        c("a", 500, FORK),
        c("b", 1200, FORK),
        c("c", 1200, PIN),
        c("d", 1300, BOTH),
    ];
    for _ in 0..20 {
        let mut recent = vec![];
        let id = pick(
            &cands,
            Difficulty::Medium,
            ThemeChoice::One(Theme::Pin),
            &none,
            &mut recent,
        )
        .unwrap();
        assert!(id == "c" || id == "d");
    }
    let mut recent = vec![];
    assert_eq!(
        pick(
            &cands,
            Difficulty::Easy,
            ThemeChoice::Any,
            &none,
            &mut recent
        ),
        Some("a")
    );
}

#[test]
fn nothing_matches_gives_none() {
    let cands = [c("a", 500, FORK)];
    let mut recent = vec![];
    assert_eq!(
        pick(
            &cands,
            Difficulty::Expert,
            ThemeChoice::Any,
            &none,
            &mut recent
        ),
        None
    );
    assert_eq!(
        pick(
            &cands,
            Difficulty::Easy,
            ThemeChoice::One(Theme::Pin),
            &none,
            &mut recent
        ),
        None
    );
    assert_eq!(
        pick(&[], Difficulty::Easy, ThemeChoice::Any, &none, &mut recent),
        None
    );
}

#[test]
fn untried_comes_before_failed_before_solved() {
    let cands = [c("s", 1200, FORK), c("f", 1200, FORK), c("n", 1200, FORK)];
    let marks = |id: &str| match id {
        "s" => Some(Mark::Solved),
        "f" => Some(Mark::Failed),
        _ => None,
    };
    let mut recent = vec![];
    let d = Difficulty::Medium;
    assert_eq!(
        pick(&cands, d, ThemeChoice::Any, &marks, &mut recent),
        Some("n")
    );
    let marks2 = |id: &str| {
        if id == "s" {
            Some(Mark::Solved)
        } else {
            Some(Mark::Failed)
        }
    };
    let mut recent = vec![];
    assert_eq!(
        pick(&cands, d, ThemeChoice::Any, &marks2, &mut recent),
        Some("f")
    );
    let all_solved = |_: &str| Some(Mark::Solved);
    let mut recent = vec![];
    assert!(pick(&cands, d, ThemeChoice::Any, &all_solved, &mut recent).is_some());
}

#[test]
fn not_the_same_puzzle_twice_in_a_row() {
    let cands = [c("a", 1200, FORK), c("b", 1200, FORK)];
    let mut recent = vec![];
    let mut last = None;
    for _ in 0..30 {
        let id = pick(
            &cands,
            Difficulty::Medium,
            ThemeChoice::Any,
            &none,
            &mut recent,
        )
        .unwrap();
        assert_ne!(Some(id), last);
        last = Some(id);
    }
}

#[test]
fn the_last_twenty_are_remembered_and_no_more() {
    let ids: Vec<&'static str> = (0..30)
        .map(|i| &*Box::leak(format!("p{i}").into_boxed_str()))
        .collect();
    let cands: Vec<Candidate> = ids.iter().map(|id| c(id, 1200, FORK)).collect();
    let mut recent = vec![];
    for _ in 0..25 {
        pick(
            &cands,
            Difficulty::Medium,
            ThemeChoice::Any,
            &none,
            &mut recent,
        )
        .unwrap();
    }
    assert_eq!(recent.len(), RECENT);
}

#[test]
fn a_single_puzzle_is_shown_again_rather_than_nothing() {
    let cands = [c("a", 1200, FORK)];
    let mut recent = vec![];
    for _ in 0..3 {
        assert_eq!(
            pick(
                &cands,
                Difficulty::Medium,
                ThemeChoice::Any,
                &none,
                &mut recent
            ),
            Some("a")
        );
    }
}

#[test]
fn an_invalid_puzzle_is_skipped() {
    let mut bad = c("bad", 1200, FORK);
    bad.valid = false;
    let cands = [bad, c("ok", 1200, FORK)];
    for _ in 0..10 {
        let mut recent = vec![];
        assert_eq!(
            pick(
                &cands,
                Difficulty::Medium,
                ThemeChoice::Any,
                &none,
                &mut recent
            ),
            Some("ok")
        );
    }
    let mut recent = vec![];
    assert_eq!(
        pick(
            &cands[..1],
            Difficulty::Medium,
            ThemeChoice::Any,
            &none,
            &mut recent
        ),
        None
    );
}

#[test]
fn my_mistakes_ignore_band_and_theme_and_keep_the_class_order() {
    let cands = [c("a", 100, FORK), c("b", 3000, PIN)];
    let marks = |id: &str| if id == "a" { Some(Mark::Failed) } else { None };
    let mut recent = vec![];
    let got = choose(
        Source::Mine,
        Difficulty::Easy,
        ThemeChoice::One(Theme::Endgame),
        &cands,
        &marks,
        &mut recent,
        &mut Seq(vec![]),
    );
    assert_eq!(got.map(|c| c.id), Some("b"));
}

#[test]
fn the_injected_random_source_decides_inside_a_class() {
    let cands = [c("a", 1200, FORK), c("b", 1200, FORK), c("c", 1200, FORK)];
    for (n, want) in [(0, "a"), (1, "b"), (2, "c")] {
        let mut recent = vec![];
        let got = choose(
            Source::Bundled,
            Difficulty::Medium,
            ThemeChoice::Any,
            &cands,
            &none,
            &mut recent,
            &mut Seq(vec![n]),
        );
        assert_eq!(got.map(|c| c.id), Some(want));
    }
}

#[test]
fn the_system_random_source_stays_in_range() {
    let mut r = rand_shim::SystemRng::new();
    for n in 1..50 {
        assert!(r.below(n) < n as u32);
    }
    assert_eq!(r.below(0), 0);
}

#[test]
fn the_count_line_shows_matching_solved_and_failed() {
    assert_eq!(count_line(120, 7, 3), "120 puzzles · 7 solved · 3 failed");
    assert_eq!(count_line(1, 0, 0), "1 puzzle · 0 solved · 0 failed");
    assert_eq!(count_line(0, 0, 0), "0 puzzles · 0 solved · 0 failed");
}

#[test]
fn with_forty_matching_none_of_the_last_twenty_is_shown_whatever_their_marks() {
    let ids: Vec<&'static str> = (0..40)
        .map(|i| &*Box::leak(format!("q{i}").into_boxed_str()))
        .collect();
    let cands: Vec<Candidate> = ids.iter().map(|id| c(id, 1200, FORK)).collect();
    let marks = |id: &str| match id[1..].parse::<usize>().unwrap() {
        0..=2 => None,
        3..=7 => Some(Mark::Failed),
        _ => Some(Mark::Solved),
    };
    let (d, t) = (Difficulty::Medium, ThemeChoice::Any);
    let mut recent = vec![];
    let mut shown: Vec<&str> = Vec::new();
    for _ in 0..100 {
        let id = pick(&cands, d, t, &marks, &mut recent).unwrap();
        assert!(!shown.iter().rev().take(20).any(|s| *s == id), "{id}");
        shown.push(id);
    }
}
