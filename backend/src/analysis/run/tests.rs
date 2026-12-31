use super::*;
use crate::archive::{Colour, GameResult, Reason, Source};
use shakmaty::{Chess, Position as _};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn entry(start: &str, moves: &[&str]) -> Entry {
    Entry {
        version: 1,
        id: "9f2c41d07ab3e655".to_string(),
        source: Source::Stockfish,
        colour: Colour::White,
        strength: 1320,
        start_fen: start.to_string(),
        moves: moves.iter().map(|m| m.to_string()).collect(),
        result: GameResult::Unfinished,
        reason: Reason::Left,
        ended_at: 1,
    }
}

fn open_game() -> Entry {
    entry(START, &["e2e4", "e7e5", "g1f3", "b8c6"])
}

fn fools_mate() -> Entry {
    let mut e = entry(START, &["f2f3", "e7e5", "g2g4", "d8h4"]);
    e.result = GameResult::Black;
    e.reason = Reason::Checkmate;
    e
}

/// A legal move of the position the run asks about.
fn a_move(fen: &str) -> String {
    let pos: Chess = fen
        .parse::<Fen>()
        .unwrap()
        .into_position(shakmaty::CastlingMode::Standard)
        .unwrap();
    let mv = pos.legal_moves()[0];
    UciMove::from_standard(mv).to_string()
}

/// Answer the next request; the index it asked for.
fn answer(run: &mut Run, cp: i32, ms: u64) -> usize {
    let req = run.next_request().expect("a request");
    let best = a_move(&req.fen);
    assert!(run.record(
        req.index,
        Score::Cp(cp),
        &best,
        std::slice::from_ref(&best),
        ms
    ));
    req.index
}

#[test]
fn a_game_with_no_move_has_no_run() {
    assert!(Run::new(&entry(START, &[]), None, "Stockfish").is_none());
}

#[test]
fn every_position_is_searched_once_in_order() {
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    assert_eq!(run.total(), 5);
    assert_eq!(run.done(), 0);
    let asked: Vec<usize> = (0..5).map(|_| answer(&mut run, 10, 50)).collect();
    assert_eq!(asked, [0, 1, 2, 3, 4]);
    assert_eq!(run.state(), RunState::Done);
    assert_eq!(run.next_request(), None);
    assert!(run.file().is_complete());
}

#[test]
fn the_same_position_is_asked_again_until_it_is_recorded() {
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    let first = run.next_request().unwrap();
    assert_eq!(run.next_request().unwrap(), first);
    assert_eq!(first.index, 0);
    assert_eq!(first.fen, START);
}

#[test]
fn a_game_ending_in_mate_leaves_the_last_position_to_the_rules() {
    let mut run = Run::new(&fools_mate(), None, "Stockfish").unwrap();
    let mut searched = 0;
    while let Some(req) = run.next_request() {
        let best = a_move(&req.fen);
        assert!(run.record(req.index, Score::Cp(0), &best, &[], 10));
        searched += 1;
    }
    assert_eq!(searched, 4, "one search for every position but the last");
    assert_eq!(run.state(), RunState::Done);
    assert_eq!(run.done(), 5);
    assert_eq!(run.file().positions[4], Position::over(Over::Mate));
}

#[test]
fn a_run_goes_on_at_the_first_missing_position() {
    let mut first = Run::new(&open_game(), None, "Stockfish").unwrap();
    for _ in 0..3 {
        answer(&mut first, 5, 10);
    }
    first.stop();
    let saved = first.file().clone();
    let mut again = Run::new(&open_game(), Some(saved), "Stockfish").unwrap();
    assert_eq!(again.done(), 3);
    assert_eq!(again.state(), RunState::Running);
    let mut asked = Vec::new();
    while let Some(req) = again.next_request() {
        asked.push(req.index);
        let best = a_move(&req.fen);
        again.record(req.index, Score::Cp(0), &best, &[], 10);
    }
    assert_eq!(asked, [3, 4], "no position is searched twice");
}

#[test]
fn a_complete_file_gives_a_run_that_is_done() {
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    while run.next_request().is_some() {
        answer(&mut run, 0, 1);
    }
    let again = Run::new(&open_game(), Some(run.file().clone()), "Stockfish").unwrap();
    assert_eq!(again.state(), RunState::Done);
}

#[test]
fn a_game_from_another_start_position_is_walked_from_there() {
    // Black to move, a rook endgame: the first request is that position.
    let fen = "4k2r/8/8/8/8/8/4P3/4K3 b - - 0 1";
    let mut run = Run::new(&entry(fen, &["h8h2", "e1d1"]), None, "Stockfish").unwrap();
    assert_eq!(run.total(), 3);
    assert_eq!(run.next_request().unwrap().fen, fen);
    answer(&mut run, 0, 1);
    let second = run.next_request().unwrap();
    assert_eq!(second.index, 1);
    assert!(second.fen.contains(" w "), "{}", second.fen);
}

#[test]
fn a_stalemate_in_the_middle_is_decided_by_the_rules_too() {
    // After Qf7 Black has no move: stalemate (the game ended there).
    let mut e = entry("7k/8/5K2/8/8/8/8/6Q1 w - - 0 1", &["g1g6"]);
    e.result = GameResult::Draw;
    e.reason = Reason::Stalemate;
    let mut run = Run::new(&e, None, "Stockfish").unwrap();
    answer(&mut run, 900, 1);
    assert_eq!(run.state(), RunState::Done);
    assert_eq!(run.file().positions[1], Position::over(Over::Stalemate));
}

#[test]
fn progress_counts_the_position_being_searched() {
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    assert_eq!((run.current(), run.total()), (1, 5));
    answer(&mut run, 0, 1);
    assert_eq!((run.current(), run.done()), (2, 1));
    while run.next_request().is_some() {
        answer(&mut run, 0, 1);
    }
    assert_eq!((run.current(), run.done(), run.total()), (5, 5, 5));
}

#[test]
fn the_time_left_shows_from_the_third_position_on() {
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    assert_eq!(run.seconds_left(), None);
    answer(&mut run, 0, 1000);
    answer(&mut run, 0, 1000);
    assert_eq!(run.seconds_left(), None);
    answer(&mut run, 0, 1000);
    // Two positions left at one second each.
    assert_eq!(run.seconds_left(), Some(2));
    answer(&mut run, 0, 3000);
    // Average 1.5 s, one left: 1.5 s rounds up.
    assert_eq!(run.seconds_left(), Some(2));
}

#[test]
fn positions_of_an_earlier_run_do_not_count_for_the_estimate() {
    let mut first = Run::new(&open_game(), None, "Stockfish").unwrap();
    for _ in 0..3 {
        answer(&mut first, 0, 1000);
    }
    let mut run = Run::new(&open_game(), Some(first.file().clone()), "Stockfish").unwrap();
    assert_eq!(run.seconds_left(), None);
    answer(&mut run, 0, 1000);
    assert_eq!(run.seconds_left(), None);
}

#[test]
fn a_wrong_index_or_an_illegal_move_is_not_recorded() {
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    let req = run.next_request().unwrap();
    assert!(!run.record(1, Score::Cp(0), "e2e4", &[], 1));
    assert!(!run.record(9, Score::Cp(0), "e2e4", &[], 1));
    assert!(!run.record(req.index, Score::Cp(0), "e2e5", &[], 1));
    assert!(!run.record(req.index, Score::Cp(0), "zz", &[], 1));
    assert_eq!(run.done(), 0);
    assert!(run.record(req.index, Score::Cp(0), "e2e4", &[], 1));
}

#[test]
fn a_stopped_or_failed_run_asks_for_nothing_and_keeps_what_is_done() {
    for end in [Run::stop as fn(&mut Run), Run::fail] {
        let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
        answer(&mut run, 0, 1);
        end(&mut run);
        assert_ne!(run.state(), RunState::Running);
        assert_eq!(run.next_request(), None);
        assert!(!run.record(1, Score::Cp(0), "e7e5", &[], 1));
        assert_eq!(run.done(), 1);
        assert_eq!(run.seconds_left(), None);
    }
}

#[test]
fn a_finished_run_cannot_be_stopped_or_failed() {
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    while run.next_request().is_some() {
        answer(&mut run, 0, 1);
    }
    run.stop();
    run.fail();
    assert_eq!(run.state(), RunState::Done);
}

#[test]
fn a_file_with_more_positions_than_the_game_is_refused() {
    let mut file = AnalysisFile::new(&open_game(), "x");
    file.positions = vec![Position::over(Over::Draw); 6];
    assert!(Run::new(&open_game(), Some(file), "x").is_none());
}

#[test]
fn only_what_changes_between_two_states_is_the_progress() {
    // The numbers of the progress line are all a finished position changes: done/current and
    // the time left. The state of the run stays `Running`.
    let mut run = Run::new(&open_game(), None, "Stockfish").unwrap();
    let before = (run.state(), run.total());
    answer(&mut run, 0, 1);
    assert_eq!((run.state(), run.total()), before);
    assert_eq!(run.done(), 1);
}
