use super::*;
use crate::analysis::store::Position;
use crate::archive::{Colour, GameResult, Reason, Source};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// 1. e4 e5 2. Qh5 Nc6, the user plays White (as in `tests/analysis_handoff.rs`).
fn game() -> Entry {
    Entry {
        version: 1,
        id: "00ab00ab00ab00ab".to_string(),
        source: Source::Stockfish,
        colour: Colour::White,
        strength: 1800,
        start_fen: START.to_string(),
        moves: ["e2e4", "e7e5", "d1h5", "b8c6"]
            .iter()
            .map(|m| m.to_string())
            .collect(),
        result: GameResult::Unfinished,
        reason: Reason::Left,
        ended_at: 1,
    }
}

fn scored(cp: i32, best: &str) -> Position {
    Position::scored(Score::Cp(cp), best, &[best.to_string()])
}

/// The engine finds 2. Qh5 a blunder. `before` is the score of the position before it.
fn analysis(entry: &Entry, before: i32) -> AnalysisFile {
    let mut file = AnalysisFile::new(entry, "Stockfish");
    file.positions = vec![
        scored(30, "e2e4"),
        scored(-30, "e7e5"),
        scored(before, "g1f3"),
        scored(1500, "g8f6"),
        scored(-1500, "g1f3"),
    ];
    file
}

fn wanted() -> Wanted {
    let entry = game();
    let list = candidates(&entry, &analysis(&entry, 30));
    assert_eq!(list.len(), 1);
    list[0].clone()
}

fn pv(moves: &[&str]) -> Vec<String> {
    moves.iter().map(|m| m.to_string()).collect()
}

#[test]
fn a_blunder_of_a_complete_analysis_is_a_candidate_with_its_position_and_previous_move() {
    let w = wanted();
    assert_eq!(w.ply, 2);
    assert_eq!(w.played, "d1h5");
    assert_eq!(w.last_san.as_deref(), Some("e5"));
    assert_eq!(
        w.fen,
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2"
    );
    assert!(w.drop > 40.0);
}

#[test]
fn a_position_that_is_already_lost_is_not_a_candidate() {
    let entry = game();
    // The user was at about 32 % before the blunder: below 35.
    assert!(win_percent(Score::Cp(-200)) < MIN_BEFORE);
    assert!(candidates(&entry, &analysis(&entry, -200)).is_empty());
    // Just inside.
    assert!(win_percent(Score::Cp(-120)) > MIN_BEFORE);
    assert_eq!(candidates(&entry, &analysis(&entry, -120)).len(), 1);
}

#[test]
fn a_partial_analysis_has_no_candidates() {
    let entry = game();
    let mut file = analysis(&entry, 30);
    file.positions.pop();
    assert!(candidates(&entry, &file).is_empty());
}

#[test]
fn an_inaccuracy_and_the_opponents_moves_are_not_candidates() {
    let entry = game();
    let mut file = analysis(&entry, 30);
    // A small drop only: an inaccuracy.
    file.positions[3] = scored(-100, "g8f6");
    assert!(candidates(&entry, &file).is_empty());
}

#[test]
fn at_most_twelve_positions_are_searched_the_largest_drops_first() {
    // A game of 40 plies where the user (White) blunders at each of his 20 moves: the file says
    // the user is at +30 before and the opponent at +20 + (the ply) after, so the drops differ.
    let moves: Vec<String> = [
        "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1",
        "f6g8", "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6",
        "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8", "g1f3",
        "g8f6", "f3g1", "f6g8", "g1f3", "g8f6", "f3g1", "f6g8",
    ]
    .iter()
    .map(|m| m.to_string())
    .collect();
    let mut entry = game();
    entry.moves = moves;
    let mut file = AnalysisFile::new(&entry, "Stockfish");
    for i in 0..=entry.moves.len() {
        // Even plies: White to move, +30 for him; odd plies: Black to move, worse for White
        // with the ply, so later blunders cost more.
        let cp = if i % 2 == 0 { 30 } else { 300 + 10 * i as i32 };
        file.positions.push(scored(cp, "a2a3"));
    }
    let list = candidates(&entry, &file);
    assert_eq!(list.len(), 12);
    let drops: Vec<f64> = list.iter().map(|w| w.drop).collect();
    assert!(drops.windows(2).all(|p| p[0] >= p[1]), "{drops:?}");
    assert!(list[0].ply > list[MAX_POSITIONS - 1].ply);
}

#[test]
fn an_only_move_becomes_a_puzzle_with_its_line() {
    let w = wanted();
    // The best move at about 95 %, the second line at about 58 %.
    let first = Score::Cp(430);
    let second = Score::Cp(60);
    assert!(win_percent(first) - win_percent(second) >= MIN_GAP);
    let p = decide(
        &w,
        "00ab00ab00ab00ab",
        "g1f3",
        first,
        &pv(&["g1f3", "b8c6", "f1b5"]),
        Some(second),
    )
    .unwrap();
    assert_eq!(p.fen, w.fen);
    assert_eq!((p.best.as_str(), p.played.as_str()), ("g1f3", "d1h5"));
    assert_eq!(p.line, ["g1f3", "b8c6", "f1b5"]);
    assert_eq!(p.last_san.as_deref(), Some("e5"));
    assert_eq!((p.ply, p.game_id.as_str()), (2, "00ab00ab00ab00ab"));
    assert!(p.is_valid());
}

#[test]
fn two_good_moves_make_no_puzzle() {
    let w = wanted();
    // About 80 % and 74 % (376 and 284 cp).
    let (first, second) = (Score::Cp(376), Score::Cp(284));
    assert!(win_percent(first) - win_percent(second) < MIN_GAP);
    assert_eq!(
        decide(
            &w,
            "00ab00ab00ab00ab",
            "g1f3",
            first,
            &pv(&["g1f3"]),
            Some(second)
        ),
        None
    );
}

#[test]
fn a_second_line_that_loses_to_a_mate_makes_a_puzzle_even_with_a_small_gap() {
    let w = wanted();
    // Both about 100 %, then the gap is below 15, but the second line is mated.
    let first = Score::Cp(1000);
    let second = Score::Mate(-4);
    let p = decide(
        &w,
        "00ab00ab00ab00ab",
        "g1f3",
        Score::Cp(1000),
        &pv(&["g1f3"]),
        Some(second),
    );
    assert!(p.is_some());
    assert!(
        win_percent(first) - win_percent(second) >= MIN_GAP,
        "the rule alone would do too here"
    );
    // A line that is mated while the first is mated as well: no.
    assert_eq!(
        decide(
            &w,
            "00ab00ab00ab00ab",
            "g1f3",
            Score::Mate(-2),
            &pv(&["g1f3"]),
            Some(Score::Mate(-4))
        ),
        None
    );
    // A small gap with a second line that is not mated: no.
    assert_eq!(
        decide(
            &w,
            "00ab00ab00ab00ab",
            "g1f3",
            Score::Cp(100),
            &pv(&["g1f3"]),
            Some(Score::Cp(60))
        ),
        None
    );
}

#[test]
fn the_move_that_was_played_is_never_the_solution() {
    let w = wanted();
    assert_eq!(
        decide(
            &w,
            "00ab00ab00ab00ab",
            "d1h5",
            Score::Cp(600),
            &pv(&["d1h5"]),
            Some(Score::Cp(-300))
        ),
        None
    );
}

#[test]
fn no_second_line_means_no_puzzle() {
    let w = wanted();
    assert_eq!(
        decide(
            &w,
            "00ab00ab00ab00ab",
            "g1f3",
            Score::Cp(600),
            &pv(&["g1f3"]),
            None
        ),
        None
    );
}

#[test]
fn a_line_that_does_not_start_with_the_best_move_is_replaced_by_it() {
    let w = wanted();
    let p = decide(
        &w,
        "00ab00ab00ab00ab",
        "g1f3",
        Score::Cp(600),
        &pv(&["b1c3"]),
        Some(Score::Cp(-300)),
    )
    .unwrap();
    assert_eq!(p.line, ["g1f3"]);
    let long: Vec<&str> = vec!["g1f3"; 40];
    let p = decide(
        &w,
        "00ab00ab00ab00ab",
        "g1f3",
        Score::Cp(600),
        &pv(&long),
        Some(Score::Cp(-300)),
    )
    .unwrap();
    assert_eq!(p.line.len(), MAX_LINE);
}

#[test]
fn the_step_goes_through_its_positions_and_stops_on_request() {
    let entry = game();
    let file = analysis(&entry, 30);
    let mut m = Maker::new(&entry, &file);
    assert_eq!((m.total(), m.done(), m.current()), (1, 0, 1));
    assert_eq!(m.state(), MakerState::Running);
    let (index, fen) = m.next_request().unwrap();
    assert_eq!(fen, wanted().fen);
    assert_eq!(
        m.next_request(),
        Some((index, fen)),
        "the same one until it is recorded"
    );
    // Another index changes nothing.
    assert_eq!(
        m.record(
            5,
            "g1f3",
            Score::Cp(600),
            &pv(&["g1f3"]),
            Some(Score::Cp(-300))
        ),
        None
    );
    assert_eq!(m.done(), 0);
    let p = m.record(
        0,
        "g1f3",
        Score::Cp(600),
        &pv(&["g1f3"]),
        Some(Score::Cp(-300)),
    );
    assert!(p.is_some());
    assert_eq!(
        (m.state(), m.done(), m.next_request()),
        (MakerState::Done, 1, None)
    );
    // A stopped step asks for nothing and cannot be failed afterwards.
    let mut m = Maker::new(&entry, &file);
    m.stop();
    assert_eq!((m.state(), m.next_request()), (MakerState::Stopped, None));
    m.fail();
    assert_eq!(m.state(), MakerState::Stopped);
    // A game with nothing to search is done at once.
    let mut file = analysis(&entry, 30);
    file.positions[3] = scored(-30, "g8f6");
    assert_eq!(Maker::new(&entry, &file).state(), MakerState::Done);
}

#[test]
fn the_gap_has_to_be_fifteen_points() {
    let w = wanted();
    let made = |second: i32| {
        let best = pv(&["d2d4"]);
        let second = Some(Score::Cp(second));
        decide(&w, "00ab00ab00ab00ab", "d2d4", Score::Cp(0), &best, second).is_some()
    };
    assert!(!made(-160));
    assert!(made(-173));
}
