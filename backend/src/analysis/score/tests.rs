use super::*;

const EQUAL: Score = Score::Cp(0);

/// The class of a move from `before` (the user to move) that leaves the opponent to move at
/// `after`, the engine's own move not being played.
fn mark(before: Score, after: Score) -> Option<Class> {
    classify_move(before, after, false)
}

/// The drop of a user who was at `before` and now stands at `user_cp` (the score after the move
/// is from the opponent's side, so it is negated).
fn leaves(before: i32, user_cp: i32) -> Option<Class> {
    mark(Score::Cp(before), Score::Cp(-user_cp))
}

#[test]
fn the_formula_matches_lichess() {
    // Fixed values of 50 + 50 · (2 / (1 + e^(−0.00368208 · cp)) − 1).
    for (cp, want) in [
        (0, 50.0),
        (100, 59.1),
        (-100, 40.9),
        (200, 67.6),
        (300, 75.1),
        (600, 90.1),
        (900, 96.5),
        (1000, 97.5),
    ] {
        let got = win_percent(Score::Cp(cp));
        assert!((got - want).abs() < 0.06, "{cp}: {got}");
    }
}

#[test]
fn thresholds_at_an_equal_position() {
    assert_eq!(leaves(0, -20), None);
    assert_eq!(leaves(0, -45), None);
    assert_eq!(leaves(0, -50), None);
    assert_eq!(leaves(0, -60), Some(Class::Inaccuracy));
    assert_eq!(leaves(0, -100), Some(Class::Inaccuracy));
    assert_eq!(leaves(0, -120), Some(Class::Mistake));
    assert_eq!(leaves(0, -160), Some(Class::Mistake));
    assert_eq!(leaves(0, -180), Some(Class::Blunder));
    assert_eq!(leaves(0, -400), Some(Class::Blunder));
}

#[test]
fn the_thresholds_are_five_ten_and_fifteen_points() {
    assert_eq!(classify(4.99), None);
    assert_eq!(classify(5.0), Some(Class::Inaccuracy));
    assert_eq!(classify(9.99), Some(Class::Inaccuracy));
    assert_eq!(classify(10.0), Some(Class::Mistake));
    assert_eq!(classify(14.99), Some(Class::Mistake));
    assert_eq!(classify(15.0), Some(Class::Blunder));
    assert_eq!(classify(100.0), Some(Class::Blunder));
}

#[test]
fn the_exact_centipawn_steps_at_an_equal_position() {
    // The first centipawn value of each class.
    let first = |class: Class| (0..2000).find(|cp| leaves(0, -cp) == Some(class)).unwrap();
    assert_eq!(first(Class::Inaccuracy), 55);
    assert_eq!(first(Class::Mistake), 111);
    assert_eq!(first(Class::Blunder), 169);
}

#[test]
fn a_won_position_hides_a_big_loss_in_pawns() {
    // +900 to +700 is 3.6 points of win probability: not marked; +900 to +600 is 6.4.
    assert_eq!(leaves(900, 700), None);
    assert_eq!(leaves(900, 600), Some(Class::Inaccuracy));
    // +600 to +300 costs the same pawns as 0 to -300 but is not a blunder.
    assert_eq!(leaves(600, 300), Some(Class::Mistake));
    assert!(drop(Score::Cp(600), Score::Cp(-300)) < drop(EQUAL, Score::Cp(300)));
    assert_eq!(leaves(0, -300), Some(Class::Blunder));
}

#[test]
fn walking_into_a_mate_is_a_blunder() {
    assert_eq!(mark(EQUAL, Score::Mate(2)), Some(Class::Blunder));
    assert_eq!(mark(Score::Cp(50), Score::Mate(1)), Some(Class::Blunder));
    assert_eq!(win_percent(Score::Mate(-2)), 0.0);
}

#[test]
fn missing_a_mate_that_leaves_a_clearly_won_game_is_an_inaccuracy() {
    // Mate for the user (100) against +700 (92.9 points).
    assert_eq!(
        mark(Score::Mate(3), Score::Cp(-700)),
        Some(Class::Inaccuracy)
    );
    // At +800 the drop is 4.99 points: just not marked.
    assert_eq!(mark(Score::Mate(3), Score::Cp(-800)), None);
    // Against an even position it is a blunder.
    assert_eq!(mark(Score::Mate(3), Score::Cp(0)), Some(Class::Blunder));
    // Mate kept: not marked, whatever the distance.
    assert_eq!(mark(Score::Mate(3), Score::Mate(-9)), None);
}

#[test]
fn the_engines_own_move_is_never_marked() {
    assert_eq!(classify_move(EQUAL, Score::Cp(500), true), None);
    assert_eq!(classify_move(EQUAL, Score::Mate(1), true), None);
    assert_eq!(
        classify_move(EQUAL, Score::Cp(500), false),
        Some(Class::Blunder)
    );
}

#[test]
fn an_improvement_is_not_a_mark() {
    // Search noise can make the position after the move look better than before.
    assert_eq!(leaves(0, 80), None);
    assert_eq!(drop(EQUAL, Score::Cp(-300)), 0.0);
}

#[test]
fn a_checkmate_on_the_board_is_a_loss_for_the_side_to_move() {
    assert_eq!(win_percent(Score::Mate(0)), 0.0);
    // The user moves and the opponent is mated: the best possible result, never a mark.
    assert_eq!(mark(Score::Cp(-900), Score::Mate(0)), None);
    // The user moved into a position of a checkmated user cannot happen; stalemate (cp 0) from
    // a won position costs the win.
    assert_eq!(mark(Score::Cp(900), Score::Cp(0)), Some(Class::Blunder));
}

#[test]
fn cp_beyond_one_thousand_is_clamped() {
    assert_eq!(win_percent(Score::Cp(1000)), win_percent(Score::Cp(32_000)));
    assert_eq!(
        win_percent(Score::Cp(-1000)),
        win_percent(Score::Cp(-32_000))
    );
    assert_eq!(leaves(3000, 1500), None);
}

#[test]
fn mate_is_one_hundred_or_zero_whatever_the_distance() {
    for n in [1, 5, 999] {
        assert_eq!(win_percent(Score::Mate(n)), 100.0);
        assert_eq!(win_percent(Score::Mate(-n)), 0.0);
    }
}

#[test]
fn win_percent_never_falls_and_is_never_nan() {
    let mut last = -1.0;
    for cp in -40_000..=40_000 {
        let w = win_percent(Score::Cp(cp));
        assert!(w.is_finite() && (0.0..=100.0).contains(&w), "{cp}: {w}");
        assert!(w >= last, "{cp}");
        last = w;
    }
    for before in [
        Score::Cp(0),
        Score::Mate(1),
        Score::Mate(-1),
        Score::Cp(i32::MAX),
        Score::Cp(i32::MIN),
    ] {
        for after in [
            Score::Cp(0),
            Score::Mate(1),
            Score::Mate(-1),
            Score::Cp(i32::MIN),
            Score::Mate(i32::MAX),
        ] {
            assert!(drop(before, after).is_finite());
        }
    }
}

#[test]
fn the_drop_grows_as_the_move_gets_worse() {
    let mut last = 0.0;
    for loss in 0..2000 {
        let d = drop(EQUAL, Score::Cp(loss));
        assert!(d >= last);
        last = d;
    }
}

#[test]
fn the_same_game_seen_from_black_gives_the_same_marks() {
    // Evaluations of one game from White's side: before the move (White to move) and after it.
    // A mirrored game with Black as the user has the same numbers with the other sign and the
    // other side to move; the engine sends each one from the side to move.
    let engine = |white_pov: i32, white_to_move: bool| {
        Score::Cp(if white_to_move { white_pov } else { -white_pov })
    };
    for (w0, w1) in [
        (0, -60),
        (0, -130),
        (300, 150),
        (-50, -80),
        (800, -300),
        (0, 30),
    ] {
        let as_white = mark(engine(w0, true), engine(w1, false));
        let as_black = mark(engine(-w0, false), engine(-w1, true));
        assert_eq!(as_white, as_black, "{w0} {w1}");
        let user_before = super::super::marks::for_user(engine(w0, true), true);
        assert_eq!(user_before, Score::Cp(w0));
        let user_after = super::super::marks::for_user(engine(w1, false), false);
        assert_eq!(user_after, Score::Cp(w1));
    }
}

#[test]
fn symbols() {
    assert_eq!(Class::Inaccuracy.symbol(), "?!");
    assert_eq!(Class::Mistake.symbol(), "?");
    assert_eq!(Class::Blunder.symbol(), "??");
    assert!(Class::Inaccuracy < Class::Mistake && Class::Mistake < Class::Blunder);
}
