use super::*;

fn moves(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

// Position after the opponent's move in the sample 000hf: black to ... use simple hand puzzles.
// White: Kg1, Ra1, Rb1 against Kh8, pawns g7 h7: Ra8+ Rb8 ... keep it small and exact.

/// Mate in 2: 1.Qg7+?? no. A ladder: Ra7 (any), Rb8#. Black king h8 with g7,h7 pawns is not
/// needed; use a bare king: Ra1 Rb2 vs Kh8 -> 1.Rb7 Kg8 2.Ra8#.
const LADDER: &str = "7k/8/8/8/8/8/1R6/R5K1 w - - 0 1";
const LADDER_SOLUTION: &str = "b2b7 h8g8 a1a8";

fn ladder() -> Solver {
    Solver::new(LADDER, &moves(LADDER_SOLUTION)).unwrap()
}

#[test]
fn solving_by_touch_plays_the_reply_and_ends_with_solved() {
    let mut s = ladder();
    assert_eq!(s.play("b2b7"), Step::Correct);
    assert_eq!(s.turn(), Color::White, "the reply was played at once");
    assert!(!s.solved());
    assert_eq!(s.next_user_move(), Some("a1a8"));
    assert_eq!(s.play("a1a8"), Step::Mated);
    assert!(s.solved());
}

#[test]
fn a_wrong_move_changes_nothing_and_there_is_no_limit_on_attempts() {
    let mut s = ladder();
    let before = s.pos().clone();
    for _ in 0..5 {
        assert_eq!(s.play("a1a2"), Step::Wrong);
        assert_eq!(s.pos(), &before);
        assert_eq!(s.index(), 0);
    }
    assert_eq!(s.play("b2b7"), Step::Correct);
}

#[test]
fn another_mating_move_solves_the_puzzle() {
    // The stored solution is a quiet move; a different move gives checkmate at once.
    let fen = "6k1/5ppp/8/8/8/8/8/R3K3 w - - 0 1";
    let mut s = Solver::new(fen, &moves("e1d1")).unwrap();
    assert_eq!(s.play("a1a8"), Step::Mated);
    assert!(s.pos().is_checkmate());
}

#[test]
fn malformed_and_illegal_strings_are_not_moves_and_change_nothing() {
    let mut s = ladder();
    let before = s.pos().clone();
    for bad in ["", "zzzz", "e2e9", "b2b7qq", "b7b2", "\u{0}", "a1a1"] {
        assert_eq!(s.play(bad), Step::Malformed, "{bad:?}");
    }
    assert_eq!(s.pos(), &before);
}

#[test]
fn castling_matches_in_both_notations() {
    let fen = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
    for mv in ["e1g1", "e1h1"] {
        let mut s = Solver::new(fen, &moves("e1g1")).unwrap();
        assert_eq!(s.play(mv), Step::Solved, "{mv}");
    }
}

#[test]
fn promotion_must_name_the_solution_piece() {
    let fen = "8/P6k/8/8/8/8/8/4K3 w - - 0 1";
    let mut s = Solver::new(fen, &moves("a7a8q")).unwrap();
    assert_eq!(s.play("a7a8n"), Step::Wrong);
    assert_eq!(s.play("a7a8"), Step::Malformed);
    assert_eq!(s.play("a7a8q"), Step::Solved);
}

#[test]
fn try_again_restarts_from_the_start_position() {
    let mut s = ladder();
    let start = s.pos().clone();
    assert_eq!(s.play("b2b7"), Step::Correct);
    s.restart();
    assert_eq!(s.pos(), &start);
    assert_eq!(s.index(), 0);
    assert!(!s.solved());
}

#[test]
fn a_move_after_the_end_is_refused() {
    let mut s = Solver::new("4k3/8/8/8/8/8/8/R3K3 w - - 0 1", &moves("a1a2")).unwrap();
    assert_eq!(s.play("a1a2"), Step::Solved);
    assert_eq!(s.play("e8e7"), Step::Malformed);
}

#[test]
fn a_bad_fen_gives_no_solver() {
    assert!(Solver::new("nonsense", &moves("e2e4")).is_none());
}
