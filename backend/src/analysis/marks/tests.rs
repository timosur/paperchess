use super::*;

fn cp(v: i32) -> String {
    eval_text(Score::Cp(v))
}

#[test]
fn evaluation_texts() {
    assert_eq!(cp(40), "+0.4");
    assert_eq!(cp(-520), "\u{2212}5.2");
    assert_eq!(cp(0), "0.0");
    assert_eq!(eval_text(Score::Mate(3)), "Mate in 3");
    assert_eq!(eval_text(Score::Mate(-3)), "Mated in 3");
    assert_eq!(eval_text(Score::Mate(1)), "Mate in 1");
    assert_eq!(eval_text(Score::Mate(0)), "Checkmate");
}

#[test]
fn centipawns_round_to_a_tenth_with_halves_away_from_zero() {
    assert_eq!(cp(4), "0.0");
    assert_eq!(cp(-4), "0.0");
    assert_eq!(cp(5), "+0.1");
    assert_eq!(cp(-5), "\u{2212}0.1");
    assert_eq!(cp(44), "+0.4");
    assert_eq!(cp(45), "+0.5");
    assert_eq!(cp(99), "+1.0");
    assert_eq!(cp(123), "+1.2");
    assert_eq!(cp(-987), "\u{2212}9.9");
}

#[test]
fn beyond_ten_pawns_the_text_says_so() {
    assert_eq!(cp(1000), "+10.0");
    assert_eq!(cp(-1000), "\u{2212}10.0");
    assert_eq!(cp(1001), "+10+");
    assert_eq!(cp(-1001), "\u{2212}10+");
    assert_eq!(cp(32_000), "+10+");
    assert_eq!(cp(i32::MIN), "\u{2212}10+");
    assert_eq!(cp(i32::MAX), "+10+");
    assert_eq!(
        eval_text(Score::Mate(i32::MIN)),
        format!("Mated in {}", 2_147_483_648u32)
    );
}

#[test]
fn a_score_is_turned_to_the_users_side() {
    assert_eq!(for_user(Score::Cp(40), true), Score::Cp(40));
    assert_eq!(for_user(Score::Cp(40), false), Score::Cp(-40));
    assert_eq!(for_user(Score::Mate(3), false), Score::Mate(-3));
    assert_eq!(for_user(Score::Mate(0), false), Score::Mate(0));
    // Black as the user: the opponent (White) is ahead by 0.8, which reads −0.8 for the user.
    assert_eq!(eval_text(for_user(Score::Cp(80), false)), "\u{2212}0.8");
    assert_eq!(eval_text(for_user(Score::Mate(-2), false)), "Mate in 2");
    assert_eq!(for_user(Score::Cp(i32::MIN), false), Score::Cp(i32::MAX));
}

#[test]
fn class_names() {
    assert_eq!(class_name(Class::Inaccuracy), "Inaccuracy");
    assert_eq!(class_name(Class::Mistake), "Mistake");
    assert_eq!(class_name(Class::Blunder), "Blunder");
}

#[test]
fn the_counts_line_has_plurals_and_leaves_out_empty_classes() {
    let c = |blunder, mistake, inaccuracy| Counts {
        inaccuracy,
        mistake,
        blunder,
    };
    assert_eq!(
        counts_text(c(1, 2, 3)),
        "1 blunder \u{b7} 2 mistakes \u{b7} 3 inaccuracies"
    );
    assert_eq!(
        counts_text(c(2, 1, 1)),
        "2 blunders \u{b7} 1 mistake \u{b7} 1 inaccuracy"
    );
    assert_eq!(counts_text(c(0, 0, 1)), "1 inaccuracy");
    assert_eq!(counts_text(c(0, 4, 0)), "4 mistakes");
    assert_eq!(counts_text(c(0, 0, 0)), "No mistakes found.");
}

#[test]
fn counts_add_up() {
    let mut c = Counts::default();
    for class in [
        Class::Blunder,
        Class::Mistake,
        Class::Mistake,
        Class::Inaccuracy,
    ] {
        c.add(class);
    }
    assert_eq!(
        (c.blunder, c.mistake, c.inaccuracy, c.total()),
        (1, 2, 1, 4)
    );
    let mut full = Counts {
        inaccuracy: u32::MAX,
        mistake: u32::MAX,
        blunder: 0,
    };
    full.add(Class::Inaccuracy);
    assert_eq!(full.inaccuracy, u32::MAX);
    assert_eq!(full.total(), u32::MAX);
}

#[test]
fn time_left_rounds_up_to_ten_seconds_below_one_hundred() {
    assert_eq!(time_left_text(0), "about 10 s");
    assert_eq!(time_left_text(1), "about 10 s");
    assert_eq!(time_left_text(10), "about 10 s");
    assert_eq!(time_left_text(11), "about 20 s");
    assert_eq!(time_left_text(60), "about 60 s");
    assert_eq!(time_left_text(90), "about 90 s");
    assert_eq!(time_left_text(91), "about 2 min");
}

#[test]
fn time_left_goes_in_steps_of_thirty_seconds_and_minutes_from_one_hundred() {
    assert_eq!(time_left_text(100), "about 2 min");
    assert_eq!(time_left_text(120), "about 2 min");
    assert_eq!(time_left_text(121), "about 2 min 30 s");
    assert_eq!(time_left_text(150), "about 2 min 30 s");
    assert_eq!(time_left_text(151), "about 3 min");
    assert_eq!(time_left_text(322), "about 5 min 30 s");
    assert_eq!(time_left_text(u64::MAX), time_left_text(u64::MAX - 1));
}

// ---- the marks of a game ----

use crate::analysis::store::{AnalysisFile, Position};
use crate::archive::{Colour, Entry, GameResult, Reason, Source};
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::Color::{Black, White};
use shakmaty::{CastlingMode, Chess};

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn entry(start: &str, moves: &[&str], colour: Colour) -> Entry {
    Entry {
        version: 1,
        id: "9f2c41d07ab3e655".to_string(),
        source: Source::Stockfish,
        colour,
        strength: 1320,
        start_fen: start.to_string(),
        moves: moves.iter().map(|m| m.to_string()).collect(),
        result: GameResult::Unfinished,
        reason: Reason::Left,
        ended_at: 1,
    }
}

fn pos(cp: i32, best: &str) -> Position {
    Position::scored(Score::Cp(cp), best, &[])
}

fn file(e: &Entry, positions: Vec<Position>) -> AnalysisFile {
    let mut f = AnalysisFile::new(e, "Stockfish");
    f.positions = positions;
    f
}

/// 1. e4 e5 2. Nf3 Nc6.
fn open_game(colour: Colour) -> Entry {
    entry(START, &["e2e4", "e7e5", "g1f3", "b8c6"], colour)
}

#[test]
fn a_blunder_of_white_has_its_numbers_texts_and_position() {
    let e = open_game(Colour::White);
    // White could have had +0.2 with d4; e4 leaves Black ahead by 1.5.
    let f = file(
        &e,
        vec![
            pos(20, "d2d4"),
            pos(150, "d7d5"),
            pos(0, "g1f3"),
            pos(0, "b8c6"),
            pos(0, "f1b5"),
        ],
    );
    let m = marks(&e, &f, White);
    assert_eq!(m.len(), 1, "{m:?}");
    let m = &m[0];
    assert_eq!((m.ply, m.number, m.black), (0, 1, false));
    assert_eq!((m.san.as_str(), m.best_san.as_str()), ("e4", "d4"));
    assert_eq!(m.class, Class::Blunder);
    assert_eq!(m.eval_before, "+0.2");
    assert_eq!(m.eval_after, "\u{2212}1.5");
    assert_eq!(
        (m.played_uci.as_str(), m.best_uci.as_str()),
        ("e2e4", "d2d4")
    );
    assert_eq!(m.fen, START);
}

#[test]
fn black_as_the_user_gets_the_same_numbers_from_black_side() {
    let e = open_game(Colour::Black);
    // Black could have had +0.2 with d5; e5 leaves White ahead by 1.5. White's own first move
    // is as bad for White as it was, and is not marked.
    let f = file(
        &e,
        vec![
            pos(20, "d2d4"),
            pos(20, "d7d5"),
            pos(150, "g1f3"),
            pos(0, "b8c6"),
            pos(0, "f1b5"),
        ],
    );
    let m = marks(&e, &f, Black);
    assert_eq!(m.len(), 1, "{m:?}");
    assert_eq!((m[0].ply, m[0].number, m[0].black), (1, 1, true));
    assert_eq!((m[0].san.as_str(), m[0].best_san.as_str()), ("e5", "d5"));
    assert_eq!(m[0].eval_before, "+0.2");
    assert_eq!(m[0].eval_after, "\u{2212}1.5");
    assert_eq!(
        m[0].fen,
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1"
    );
    // The same game, the same file, seen as White: the bad move of White at ply 0 is not one.
    assert!(marks(&e, &f, White).iter().all(|m| m.ply % 2 == 0));
}

#[test]
fn the_engines_own_move_and_the_opponents_moves_are_never_marked() {
    let e = open_game(Colour::White);
    let f = file(
        &e,
        // e4 is the best move: no mark although the scores differ. Black's e5 costs 3 pawns.
        vec![
            pos(20, "e2e4"),
            pos(-300, "e7e5"),
            pos(0, "g1f3"),
            pos(0, "b8c6"),
            pos(0, "f1b5"),
        ],
    );
    assert_eq!(marks(&e, &f, White), []);
}

#[test]
fn a_partial_result_marks_only_moves_with_both_positions() {
    let e = open_game(Colour::White);
    let positions = vec![
        pos(20, "d2d4"),
        pos(150, "d7d5"),
        pos(0, "g1f3"),
        // The second white move is bad too, but its second position is missing.
        pos(0, "b8c6"),
    ];
    let mut f = file(&e, positions.clone());
    assert_eq!(marks(&e, &f, White).len(), 1);
    f.positions.truncate(1);
    assert_eq!(marks(&e, &f, White), []);
    f.positions.clear();
    assert_eq!(marks(&e, &f, White), []);
}

#[test]
fn a_file_that_does_not_fit_the_game_gives_no_panic() {
    let e = open_game(Colour::White);
    let mut f = file(
        &e,
        vec![Position::over(crate::analysis::store::Over::Mate); 9],
    );
    assert_eq!(marks(&e, &f, White), []);
    f.positions = vec![pos(0, "zz"), pos(500, "e7e5"), pos(0, "g1f3")];
    assert_eq!(marks(&e, &f, White), []);
    let mut bad = e.clone();
    bad.start_fen = "nonsense".to_string();
    assert_eq!(marks(&bad, &f, White), []);
}

fn legal_in(fen: &str, uci: &str) -> bool {
    let p: Chess = fen
        .parse::<Fen>()
        .unwrap()
        .into_position(CastlingMode::Standard)
        .unwrap();
    uci.parse::<UciMove>().unwrap().to_move(&p).is_ok()
}

#[test]
fn castling_en_passant_and_promotion_are_written_and_drawn_right() {
    // (start, played, better): the san of both, the squares for the arrows.
    for (start, played, best, san, best_san) in [
        (
            "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1",
            "e1g1",
            "e1c1",
            "O-O",
            "O-O-O",
        ),
        (
            "4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1",
            "e5d6",
            "e5e6",
            "exd6",
            "e6",
        ),
        (
            "8/P6k/8/8/8/8/8/K7 w - - 0 1",
            "a7a8r",
            "a7a8q",
            "a8=R",
            "a8=Q",
        ),
    ] {
        let e = entry(start, &[played], Colour::White);
        let f = file(&e, vec![pos(0, best), pos(400, "h7h6")]);
        let m = marks(&e, &f, White);
        assert_eq!(m.len(), 1, "{start}");
        assert_eq!((m[0].san.as_str(), m[0].best_san.as_str()), (san, best_san));
        // The arrows run from the first two to the last two characters.
        assert_eq!(m[0].played_uci, played);
        assert_eq!(m[0].best_uci, best);
        assert!(legal_in(&m[0].fen, &m[0].best_uci));
        assert!(legal_in(&m[0].fen, &m[0].played_uci));
    }
}

#[test]
fn the_best_move_of_every_mark_is_legal_in_its_position() {
    let e = open_game(Colour::White);
    let f = file(
        &e,
        vec![
            pos(20, "d2d4"),
            pos(150, "d7d5"),
            pos(0, "g1f3"),
            pos(0, "b8c6"),
            pos(0, "f1b5"),
        ],
    );
    for m in marks(&e, &f, White) {
        assert!(legal_in(&m.fen, &m.best_uci));
        assert!(legal_in(&m.fen, &m.played_uci));
    }
}

#[test]
fn walking_into_a_mate_is_a_blunder_with_a_mate_text() {
    let e = open_game(Colour::White);
    let mut f = file(
        &e,
        vec![
            pos(0, "d2d4"),
            pos(0, "d7d5"),
            pos(0, "g1f3"),
            pos(0, "b8c6"),
            pos(0, "f1b5"),
        ],
    );
    // After e4 Black has a mate in 2; the user sees `Mated in 2`.
    f.positions[1] = Position::scored(Score::Mate(2), "d8h4", &[]);
    let m = marks(&e, &f, White);
    assert_eq!(m.len(), 1);
    assert_eq!(m[0].class, Class::Blunder);
    assert_eq!(m[0].eval_after, "Mated in 2");
    assert_eq!(m[0].eval_before, "0.0");
}

#[test]
fn the_counts_of_a_list_of_marks() {
    let e = open_game(Colour::White);
    let f = file(
        &e,
        vec![
            pos(20, "d2d4"),
            pos(150, "d7d5"),
            pos(0, "g1f3"),
            pos(0, "b8c6"),
            pos(0, "f1b5"),
        ],
    );
    let c = counts(&marks(&e, &f, White));
    assert_eq!((c.blunder, c.mistake, c.inaccuracy), (1, 0, 0));
    assert_eq!(counts(&[]), Counts::default());
}

#[test]
fn the_evaluation_bar_reads_the_shown_position_for_the_user() {
    let e = open_game(Colour::Black);
    let positions = e.positions().unwrap();
    let f = file(&e, vec![pos(40, "d2d4"), pos(-40, "d7d5")]);
    // Ply 0, White to move, +0.4 for White: −0.4 for Black.
    let (text, win) = evaluation_at(&f, &positions, 0, Black).unwrap();
    assert_eq!(text, "\u{2212}0.4");
    assert!(win < 50.0);
    // Ply 1, Black to move, −0.4 for Black.
    let (text, _) = evaluation_at(&f, &positions, 1, Black).unwrap();
    assert_eq!(text, "\u{2212}0.4");
    // Seen as White the same file reads the other way round.
    let (text, win) = evaluation_at(&f, &positions, 0, White).unwrap();
    assert_eq!(text, "+0.4");
    assert!(win > 50.0);
    assert_eq!(evaluation_at(&f, &positions, 2, Black), None);
}

#[test]
fn a_mate_for_the_user_fills_the_bar() {
    let e = open_game(Colour::White);
    let positions = e.positions().unwrap();
    let mut f = file(&e, vec![Position::scored(Score::Mate(3), "e2e4", &[])]);
    let (text, win) = evaluation_at(&f, &positions, 0, White).unwrap();
    assert_eq!((text.as_str(), win), ("Mate in 3", 100.0));
    f.positions[0] = Position::scored(Score::Mate(-3), "e2e4", &[]);
    let (text, win) = evaluation_at(&f, &positions, 0, White).unwrap();
    assert_eq!((text.as_str(), win), ("Mated in 3", 0.0));
}
