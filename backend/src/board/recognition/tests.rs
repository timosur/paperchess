//! The recognition tests read streams of reports. The boards are written as FEN placements and
//! turned into reports with `encode_report`, then decoded again like real bytes would be. The
//! sequences are **constructed from the documented format** (`docs/chessnut-air.md`), not
//! captured from a board.

use super::*;
use crate::board::position::{board_from_placement, decode_report, encode_report};
use shakmaty::fen::Fen;
use shakmaty::CastlingMode;

fn position(fen: &str) -> Chess {
    fen.parse::<Fen>()
        .unwrap()
        .into_position(CastlingMode::Standard)
        .unwrap()
}

fn placement_of(fen: &str) -> &str {
    fen.split(' ').next().unwrap()
}

/// What the board reports, as decoded from the bytes of a report.
fn reading(placement: &str) -> Board {
    let board = board_from_placement(placement).expect("a placement");
    decode_report(&encode_report(&board)).expect("a report")
}

/// A recognizer for the game at `fen`, already in sync with a board showing it.
struct Rig {
    r: Recognizer,
    pos: Chess,
    moves: Vec<BoardMove>,
    statuses: Vec<BoardStatus>,
}

impl Rig {
    fn new(fen: &str) -> Rig {
        let pos = position(fen);
        let mut rig = Rig {
            r: Recognizer::new(pos.board().clone()),
            pos,
            moves: Vec::new(),
            statuses: Vec::new(),
        };
        rig.show(placement_of(fen), STABLE_REPORTS);
        assert!(rig.r.is_synced());
        rig
    }

    /// The board shows `placement` in `n` reports in a row.
    fn show(&mut self, placement: &str, n: u32) -> Option<BoardMove> {
        self.show_with(placement, n, true)
    }

    /// `board_moves`: the game wants a move from the board (else no position is given).
    fn show_with(&mut self, placement: &str, n: u32, board_moves: bool) -> Option<BoardMove> {
        let mut found = None;
        for _ in 0..n {
            let pos = self.pos.clone();
            let given = board_moves.then_some(&pos);
            if let Some(m) = self.r.feed(reading(placement), given) {
                assert!(found.is_none(), "two moves from one stream");
                self.moves.push(m.clone());
                // The game has played it: the position moves on (as the controller does).
                let parsed: shakmaty::uci::UciMove = m.uci.parse().unwrap();
                let mv = parsed.to_move(&self.pos).unwrap();
                self.pos.play_unchecked(mv);
                found = Some(m);
            }
            self.statuses.push(self.r.status().clone());
        }
        found
    }

    fn never_mismatch(&self) -> bool {
        !self
            .statuses
            .iter()
            .any(|s| matches!(s, BoardStatus::Mismatch(_)))
    }
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR";
const AFTER_E4_BLACK: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";

fn uci(m: Option<BoardMove>) -> String {
    m.expect("a move").uci
}

// ---- stability ----

#[test]
fn a_position_is_stable_after_three_reports_and_not_before() {
    let mut rig = Rig::new(START);
    assert_eq!(rig.show(AFTER_E4, 2), None);
    assert_eq!(uci(rig.show(AFTER_E4, 1)), "e2e4");
}

#[test]
fn a_reading_that_briefly_misses_a_piece_changes_nothing() {
    // "One reading briefly missed a rook": one report without the h1 rook between good ones.
    let mut rig = Rig::new(START);
    rig.show("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBN1", 1);
    rig.show(placement_of(START), 1);
    rig.show("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBN1", 2);
    rig.show(placement_of(START), 5);
    assert!(rig.moves.is_empty());
    assert!(rig.never_mismatch());
    assert_eq!(rig.r.status(), &BoardStatus::Synced);
}

// ---- 7.2: moves ----

// Spec scenario "Simple move on the board"
#[test]
fn a_simple_move_is_recognised_as_the_legal_move() {
    let mut rig = Rig::new(START);
    assert_eq!(
        rig.show(AFTER_E4, 4),
        Some(BoardMove {
            uci: "e2e4".into(),
            queen_by_default: false
        })
    );
    // Once only: the accepted position is the board now.
    assert_eq!(rig.moves.len(), 1);
    assert_eq!(rig.r.status(), &BoardStatus::Synced);
    assert_eq!(rig.r.accepted(), &reading(AFTER_E4));
}

#[test]
fn black_moves_too() {
    let mut rig = Rig::new("rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1");
    let m = rig.show("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR", 3);
    assert_eq!(uci(m), "e7e5");
}

const CAPTURE: &str = "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2";

// Spec scenario "Capture with the captured piece lifted first"
#[test]
fn a_capture_with_the_captured_piece_lifted_first() {
    let mut rig = Rig::new(CAPTURE);
    // The pawn on d5 comes off (a piece in the air), then the capturer is lifted too, then it
    // is set down on d5.
    rig.show("rnbqkbnr/ppp1pppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR", 5);
    rig.show("rnbqkbnr/ppp1pppp/8/8/8/8/PPPP1PPP/RNBQKBNR", 5);
    assert!(rig.moves.is_empty());
    let m = rig.show("rnbqkbnr/ppp1pppp/8/3P4/8/8/PPPP1PPP/RNBQKBNR", 3);
    assert_eq!(uci(m), "e4d5");
    assert!(rig.never_mismatch());
}

#[test]
fn a_capture_with_the_capturing_piece_lifted_first() {
    let mut rig = Rig::new(CAPTURE);
    rig.show("rnbqkbnr/ppp1pppp/8/3p4/8/8/PPPP1PPP/RNBQKBNR", 5);
    rig.show("rnbqkbnr/ppp1pppp/8/8/8/8/PPPP1PPP/RNBQKBNR", 5);
    let m = rig.show("rnbqkbnr/ppp1pppp/8/3P4/8/8/PPPP1PPP/RNBQKBNR", 3);
    assert_eq!(uci(m), "e4d5");
}

#[test]
fn a_capture_in_one_report() {
    let mut rig = Rig::new(CAPTURE);
    let m = rig.show("rnbqkbnr/ppp1pppp/8/3P4/8/8/PPPP1PPP/RNBQKBNR", 3);
    assert_eq!(uci(m), "e4d5");
}

const CASTLE: &str = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w KQkq - 0 1";

// Spec scenario "Castling with the rook moved first"
#[test]
fn castling_with_the_rook_moved_first() {
    let mut rig = Rig::new(CASTLE);
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K3", 4); // the rook is in the air
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3KR2", 4); // set down on f1
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4R2", 4); // the king is lifted
    assert!(rig.moves.is_empty());
    let m = rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1", 3);
    assert_eq!(uci(m), "e1g1");
    assert!(rig.never_mismatch());
}

#[test]
fn castling_with_the_king_moved_first() {
    let mut rig = Rig::new(CASTLE);
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R6R", 4);
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R5KR", 4);
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R5K1", 4);
    let m = rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1", 3);
    assert_eq!(uci(m), "e1g1");
}

#[test]
fn queenside_castling_in_one_report() {
    let mut rig = Rig::new(CASTLE);
    let m = rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/2KR3R", 3);
    assert_eq!(uci(m), "e1c1");
}

#[test]
fn an_en_passant_capture() {
    let mut rig = Rig::new("4k3/8/8/3pP3/8/8/8/4K3 w - d6 0 1");
    rig.show("4k3/8/8/3p4/8/8/8/4K3", 4); // the capturing pawn is in the air
    rig.show("4k3/8/8/8/8/8/8/4K3", 4); // the passed pawn is taken off too
    let m = rig.show("4k3/8/3P4/8/8/8/8/4K3", 3);
    assert_eq!(uci(m), "e5d6");
}

// Spec scenario "Piece placed on a wrong square and corrected"
#[test]
fn a_piece_set_down_wrongly_and_then_corrected_is_one_move() {
    let mut rig = Rig::new(START);
    // The pawn goes to e5 (not a legal move), stays a moment, then is set on e4.
    assert_eq!(
        rig.show("rnbqkbnr/pppppppp/8/4P3/8/8/PPPP1PPP/RNBQKBNR", 5),
        None
    );
    assert!(rig.moves.is_empty());
    let m = rig.show(AFTER_E4, 3);
    assert_eq!(uci(m), "e2e4");
    assert_eq!(rig.moves.len(), 1);
}

#[test]
fn a_wrong_square_shown_for_a_second_is_a_mismatch_and_the_correction_still_plays() {
    let mut rig = Rig::new(START);
    rig.show("rnbqkbnr/pppppppp/8/4P3/8/8/PPPP1PPP/RNBQKBNR", 12);
    assert_eq!(
        rig.r.status(),
        &BoardStatus::Mismatch(vec!["e2".into(), "e5".into()])
    );
    let m = rig.show(AFTER_E4, 3);
    assert_eq!(uci(m), "e2e4");
    assert_eq!(rig.r.status(), &BoardStatus::Synced);
}

// ---- 7.2 / 7.3: the piece in the air, the mismatch ----

// Spec scenario "Piece held above the board"
#[test]
fn a_piece_held_in_the_air_is_not_judged_however_long() {
    let mut rig = Rig::new(START);
    rig.show("rnbqkbnr/pppppppp/8/8/8/8/PPPP1PPP/RNBQKBNR", 100);
    assert!(rig.moves.is_empty());
    assert!(rig.never_mismatch());
    assert_eq!(rig.r.status(), &BoardStatus::Settling);
    // Put back where it was: synced, nothing happened.
    rig.show(placement_of(START), 3);
    assert_eq!(rig.r.status(), &BoardStatus::Synced);
    assert!(rig.moves.is_empty());
}

// Spec scenario "Mismatch waits a second"
#[test]
fn a_mismatch_appears_after_ten_reports_and_not_before() {
    let mut rig = Rig::new(START);
    // Two pawns swapped for knights' squares: no move explains it.
    let odd = "rnbqkbnr/pppppppp/8/8/8/3PP3/PPP2PPP/RNBQKBNR";
    rig.show(odd, MISMATCH_REPORTS - 1);
    assert!(rig.never_mismatch(), "nothing is shown before a second");
    rig.show(odd, 1);
    assert_eq!(
        rig.r.status(),
        &BoardStatus::Mismatch(vec!["d2".into(), "e2".into(), "d3".into(), "e3".into()])
    );
    assert!(rig.moves.is_empty());
}

// Spec scenario "Illegal position on the board"
#[test]
fn an_illegal_position_never_plays_a_move() {
    let mut rig = Rig::new(START);
    // A rook jumps to the middle of the board.
    let odd = "rnbqkbnr/pppppppp/8/8/3R4/8/PPPPPPPP/1NBQKBNR";
    assert_eq!(rig.show(odd, 40), None);
    assert!(rig.moves.is_empty());
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(s) if s == &["a1", "d4"]));
    assert_eq!(rig.r.accepted(), &reading(placement_of(START)));
}

// Spec scenario "User fixes the board by hand"
#[test]
fn fixing_the_board_clears_the_mismatch() {
    let mut rig = Rig::new(START);
    rig.show("rnbqkbnr/pppppppp/8/8/3R4/8/PPPPPPPP/1NBQKBNR", 15);
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
    rig.show(placement_of(START), 3);
    assert_eq!(rig.r.status(), &BoardStatus::Synced);
    // And play goes on from there.
    assert_eq!(uci(rig.show(AFTER_E4, 3)), "e2e4");
}

#[test]
fn a_mismatch_lists_at_most_eight_squares() {
    let mut rig = Rig::new(START);
    rig.show("8/8/8/8/8/8/8/8", 12);
    match rig.r.status() {
        BoardStatus::Mismatch(squares) => {
            assert_eq!(squares.len(), MAX_MISMATCH_SQUARES);
            assert_eq!(squares[0], "a1");
        }
        other => panic!("{other:?}"),
    }
}

// Spec scenario "Connect mid-game with a different position"
#[test]
fn a_board_connected_mid_game_must_match_before_it_can_play() {
    // The game is at the start; the board, just connected, shows the position after e4: a legal
    // move would explain it, but a board that was never in sync changes nothing.
    let pos = position(START);
    let mut r = Recognizer::new(pos.board().clone());
    let mut seen = Vec::new();
    for _ in 0..30 {
        assert_eq!(r.feed(reading(AFTER_E4), Some(&pos)), None);
        seen.push(r.status().clone());
    }
    assert!(!seen[..8]
        .iter()
        .any(|s| matches!(s, BoardStatus::Mismatch(_))));
    assert!(matches!(seen.last(), Some(BoardStatus::Mismatch(s)) if s == &["e2", "e4"]));
    assert!(!r.is_synced());
    // Once the board shows the game, its moves count.
    for _ in 0..3 {
        r.feed(reading(placement_of(START)), Some(&pos));
    }
    assert!(r.is_synced());
    let mut m = None;
    for _ in 0..3 {
        m = r.feed(reading(AFTER_E4), Some(&pos)).or(m);
    }
    assert_eq!(uci(m), "e2e4");
}

// Spec scenario "Board move while the engine thinks"
#[test]
fn a_board_move_while_the_engine_thinks_is_not_played() {
    let mut rig = Rig::new(START);
    // No position is given while the engine thinks (or it is not the user's turn).
    assert_eq!(rig.show_with(AFTER_E4, 30, false), None);
    assert!(rig.moves.is_empty());
    // The status is a mismatch (the game did not move), not a move.
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
}

// Spec scenario "Take back with the board connected" (the re-anchor half)
#[test]
fn after_a_take_back_the_old_board_position_is_a_mismatch_and_is_never_replayed() {
    let mut rig = Rig::new(START);
    assert_eq!(uci(rig.show(AFTER_E4, 3)), "e2e4");
    // The user taps "Take back": the game is at the start again; the board still shows e4.
    let start = position(START);
    rig.r.reanchor(start.board().clone());
    rig.pos = start;
    assert_eq!(rig.show(AFTER_E4, 40), None);
    assert_eq!(rig.moves.len(), 1, "e2e4 is not played a second time");
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(s) if s == &["e2", "e4"]));
    // The user puts the pawn back: in sync again; playing e4 again is a new move.
    rig.show(placement_of(START), 3);
    assert_eq!(rig.r.status(), &BoardStatus::Synced);
    assert_eq!(uci(rig.show(AFTER_E4, 3)), "e2e4");
    assert_eq!(rig.moves.len(), 2);
}

#[test]
fn after_the_engines_reply_the_board_must_catch_up_before_moves_are_read() {
    // The user's e4 is played from the board; the engine answers e5 in the game.
    let mut rig = Rig::new(START);
    rig.show(AFTER_E4, 3);
    let after_reply = position("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2");
    rig.r.reanchor(after_reply.board().clone());
    rig.pos = after_reply;
    // The board still shows the old position for a while: not judged as a move, whatever it is.
    assert_eq!(
        rig.show("rnbqkbnr/pppppppp/8/8/4P3/5N2/PPPP1PPP/RNBQKB1R", 3),
        None
    );
    // The user makes the engine's move on the board: in sync.
    rig.show("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR", 3);
    assert!(rig.r.is_synced());
    // The next move is read.
    let m = rig.show("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R", 3);
    assert_eq!(uci(m), "g1f3");
}

// ---- 7.4: promotion ----

const PROMOTION: &str = "1n2k3/P7/8/8/8/8/8/4K3 w - - 0 1";

// Spec scenario "Knight placed down"
#[test]
fn the_piece_put_down_on_the_last_rank_decides_the_promotion() {
    for (placed, expected) in [
        ("N", "a7a8n"),
        ("Q", "a7a8q"),
        ("R", "a7a8r"),
        ("B", "a7a8b"),
    ] {
        let mut rig = Rig::new(PROMOTION);
        rig.show("1n2k3/8/8/8/8/8/8/4K3", 4);
        let m = rig
            .show(&format!("{placed}n2k3/8/8/8/8/8/8/4K3"), 3)
            .expect("a move");
        assert_eq!(m.uci, expected);
        assert!(!m.queen_by_default, "{placed} was put down");
    }
}

#[test]
fn a_promotion_with_a_capture() {
    let mut rig = Rig::new(PROMOTION);
    let m = rig.show("1N2k3/8/8/8/8/8/8/4K3", 3).expect("a move");
    assert_eq!(m.uci, "a7b8n");
}

// Spec scenario "Pawn left on the last rank"
#[test]
fn a_pawn_left_on_the_last_rank_is_a_queen_by_default() {
    let mut rig = Rig::new(PROMOTION);
    let m = rig.show("Pn2k3/8/8/8/8/8/8/4K3", 3);
    assert_eq!(
        m,
        Some(BoardMove {
            uci: "a7a8q".into(),
            queen_by_default: true
        })
    );
    // The board shows a pawn there; that is the accepted position, so no mismatch follows.
    assert_eq!(rig.r.accepted(), &reading("Pn2k3/8/8/8/8/8/8/4K3"));
    rig.show("Pn2k3/8/8/8/8/8/8/4K3", 30);
    assert_eq!(rig.r.status(), &BoardStatus::Synced);
    assert_eq!(rig.moves.len(), 1);
}

#[test]
fn black_promotes_on_the_first_rank() {
    let mut rig = Rig::new("4k3/8/8/8/8/8/p7/4K3 b - - 0 1");
    rig.show("4k3/8/8/8/8/8/8/4K3", 4);
    let m = rig.show("4k3/8/8/8/8/8/8/n3K3", 3).expect("a move");
    assert_eq!(m.uci, "a2a1n");
}

#[test]
fn recognition_never_panics_on_odd_boards() {
    let mut rig = Rig::new(START);
    for placement in [
        "8/8/8/8/8/8/8/8",
        "KKKKKKKK/KKKKKKKK/KKKKKKKK/KKKKKKKK/kkkkkkkk/kkkkkkkk/kkkkkkkk/kkkkkkkk",
        "Pppppppp/8/8/8/8/8/8/8",
    ] {
        rig.show(placement, 15);
    }
    assert!(rig.moves.is_empty());
}

#[test]
fn a_rook_move_that_is_not_part_of_a_castle_is_played_after_a_second() {
    // The rook goes to f1 and stays: after a second the user meant a rook move.
    let mut rig = Rig::new(CASTLE);
    let held = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3KR2";
    assert_eq!(rig.show(held, CASTLE_HOLD_REPORTS - 1), None);
    let m = rig.show(held, 1);
    assert_eq!(uci(m), "h1f1");
    // Other rook moves, and the rook's move when castling is not legal, are played at once.
    let mut rig = Rig::new(CASTLE);
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K1R1", 3)),
        "h1g1"
    );
    let mut rig = Rig::new("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w - - 0 1");
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3KR2", 3)),
        "h1f1"
    );
}

#[test]
fn only_a_mismatch_has_a_text() {
    assert_eq!(status_text(&BoardStatus::Synced), None);
    assert_eq!(status_text(&BoardStatus::Settling), None);
    assert_eq!(
        status_text(&BoardStatus::Mismatch(vec!["e4".into(), "d5".into()])).as_deref(),
        Some(
            "Board and game do not match: e4, d5. Move the pieces to match, or play on the screen."
        )
    );
}

// ---- review fixes: two hands, king-first castling, the pawn left on the last rank ----

#[test]
fn two_pieces_in_the_air_are_not_judged_however_long() {
    // A capture with both pieces in hand: the captured one and the capturer are off the board.
    let mut rig = Rig::new(CAPTURE);
    rig.show("rnbqkbnr/ppp1pppp/8/8/8/8/PPPP1PPP/RNBQKBNR", 30);
    assert!(rig.moves.is_empty());
    assert!(rig.never_mismatch());
    assert_eq!(rig.r.status(), &BoardStatus::Settling);
    // And then the capture is made.
    assert_eq!(
        uci(rig.show("rnbqkbnr/ppp1pppp/8/3P4/8/8/PPPP1PPP/RNBQKBNR", 3)),
        "e4d5"
    );
}

#[test]
fn the_king_and_the_rook_in_hand_for_a_castle_are_not_judged() {
    let mut rig = Rig::new(CASTLE);
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R7", 30);
    assert!(rig.never_mismatch());
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1", 3)),
        "e1g1"
    );
}

#[test]
fn three_pieces_missing_is_a_mismatch_after_ten_reports() {
    let mut rig = Rig::new(START);
    let missing = "rnbqkbnr/pppppppp/8/8/8/8/PPPPP3/RNBQKBNR";
    rig.show(missing, MISMATCH_REPORTS - 1);
    assert!(rig.never_mismatch());
    rig.show(missing, 1);
    assert_eq!(
        rig.r.status(),
        &BoardStatus::Mismatch(vec!["f2".into(), "g2".into(), "h2".into()])
    );
}

#[test]
fn a_piece_removed_and_another_moved_is_a_mismatch_not_the_air() {
    let mut rig = Rig::new(START);
    // The h2 pawn is off the board and the e2 pawn stands on e4.
    rig.show(
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PP1/RNBQKBNR",
        MISMATCH_REPORTS,
    );
    assert!(
        matches!(rig.r.status(), BoardStatus::Mismatch(s) if s == &["e2", "h2", "e4"]
        || s == &["e2", "h2", "e4"].map(String::from))
    );
}

// Spec scenario "King set down on its castling square" (the king first, the rook slow)
#[test]
fn a_king_on_its_castling_square_waits_for_the_rook_longer_than_a_mismatch_would() {
    let mut rig = Rig::new(CASTLE);
    let half = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R5KR";
    rig.show(half, 2 * MISMATCH_REPORTS);
    assert!(
        rig.never_mismatch(),
        "no text while the castle is half made"
    );
    assert!(rig.moves.is_empty());
    // The rook is lifted (in the air), then set down: the castle is played.
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R5K1", 3);
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1", 3)),
        "e1g1"
    );
    assert!(rig.never_mismatch());
}

#[test]
fn a_king_left_on_its_castling_square_is_a_mismatch_in_the_end() {
    let mut rig = Rig::new(CASTLE);
    let half = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R5KR";
    rig.show(half, CASTLE_HOLD_REPORTS - 1);
    assert!(rig.never_mismatch());
    rig.show(half, 1);
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
    assert!(rig.moves.is_empty());
}

#[test]
fn a_king_move_that_is_no_castle_is_a_mismatch_after_the_ordinary_delay() {
    let mut rig = Rig::new(CASTLE);
    // A king step is a legal move: it is played, not held.
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4K1R", 3)),
        "e1f1"
    );
    let mut rig = Rig::new("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R w - - 0 1");
    // Without castling rights, the king on g1 is simply wrong.
    rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R5KR", MISMATCH_REPORTS);
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
}

// Spec scenario "Pawn left on the last rank" and the re-anchor
#[test]
fn a_pawn_left_on_the_last_rank_survives_the_engines_reply() {
    // White: pawn a7, king e1; Black: knight b8, king e8 and a pawn that will move.
    let mut rig = Rig::new("1n2k3/P6p/8/8/8/8/8/4K3 w - - 0 1");
    let m = rig.show("Pn2k3/7p/8/8/8/8/8/4K3", 3).expect("a move");
    assert!(m.queen_by_default);
    // The game now has a queen on a8; the engine answers h7-h6.
    let mut game = position("1n2k3/P6p/8/8/8/8/8/4K3 w - - 0 1");
    game.play_unchecked(
        "a7a8q"
            .parse::<shakmaty::uci::UciMove>()
            .unwrap()
            .to_move(&game)
            .unwrap(),
    );
    game.play_unchecked(
        "h7h6"
            .parse::<shakmaty::uci::UciMove>()
            .unwrap()
            .to_move(&game)
            .unwrap(),
    );
    rig.r.reanchor(game.board().clone());
    rig.pos = game;
    // The user makes the engine's move on the board; the pawn is still on a8.
    rig.show("Pn2k3/8/7p/8/8/8/8/4K3", 3);
    assert!(rig.r.is_synced());
    assert!(
        rig.never_mismatch(),
        "a pawn on a8 matches the queen of the game"
    );
    // A move by the user is read from there: the king steps.
    assert_eq!(uci(rig.show("Pn2k3/8/7p/8/8/8/8/3K4", 3)), "e1d1");
}

// ---- round 8: a king or a rook carried during a castle, and the narrower last-rank rule ----

// Spec scenario "Castling with the rook moved first", the king still in the hand
#[test]
fn the_rook_on_f1_with_the_king_in_the_hand_is_held_and_then_the_castle_is_played() {
    let mut rig = Rig::new(CASTLE);
    rig.show(
        "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4R2",
        CASTLE_HOLD_REPORTS - 1,
    );
    assert!(rig.never_mismatch());
    assert!(rig.moves.is_empty());
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1", 3)),
        "e1g1"
    );
    assert!(rig.never_mismatch());
}

// Spec scenario "King set down on its castling square", the rook still in the hand
#[test]
fn the_king_on_g1_with_the_rook_in_the_hand_is_held_and_then_the_castle_is_played() {
    let mut rig = Rig::new(CASTLE);
    rig.show(
        "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R5K1",
        CASTLE_HOLD_REPORTS - 1,
    );
    assert!(rig.never_mismatch());
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4RK1", 3)),
        "e1g1"
    );
    assert!(rig.never_mismatch());
}

#[test]
fn queenside_and_black_castles_are_held_in_the_same_way() {
    let mut rig = Rig::new(CASTLE);
    rig.show(
        "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/2K4R",
        CASTLE_HOLD_REPORTS - 1,
    );
    assert!(rig.never_mismatch());
    assert_eq!(
        uci(rig.show("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/2KR3R", 3)),
        "e1c1"
    );
    let mut rig = Rig::new("r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R b KQkq - 0 1");
    rig.show(
        "r4r2/pppppppp/8/8/8/8/PPPPPPPP/R3K2R",
        CASTLE_HOLD_REPORTS - 1,
    );
    assert!(rig.never_mismatch());
    assert_eq!(
        uci(rig.show("r4rk1/pppppppp/8/8/8/8/PPPPPPPP/R3K2R", 3)),
        "e8g8"
    );
}

#[test]
fn a_castle_left_half_made_with_a_piece_in_the_hand_is_a_mismatch_in_the_end() {
    let mut rig = Rig::new(CASTLE);
    let half = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R4R2";
    rig.show(half, CASTLE_HOLD_REPORTS);
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
}

#[test]
fn something_else_changed_while_a_piece_is_carried_is_no_castle() {
    let mut rig = Rig::new(CASTLE);
    // The rook on f1 and, besides the king in the hand, a pawn moved: no castle explains it.
    rig.show("r3k2r/pppppppp/8/8/8/7P/PPPPPPP1/R4R2", MISMATCH_REPORTS);
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
}

#[test]
fn a_white_pawn_on_c1_where_the_game_has_a_bishop_is_a_mismatch() {
    let mut rig = Rig::new(START);
    rig.show(
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNPQKBNR",
        MISMATCH_REPORTS,
    );
    assert_eq!(
        rig.r.status(),
        &BoardStatus::Mismatch(vec!["c1".into()]),
        "only a queen played by default is matched by a pawn"
    );
}

#[test]
fn the_pawn_on_the_last_rank_matches_only_after_a_default_queen_and_until_it_is_forgotten() {
    let mut rig = Rig::new("1n2k3/P6p/8/8/8/8/8/4K3 w - - 0 1");
    let m = rig.show("Pn2k3/7p/8/8/8/8/8/4K3", 3).expect("a move");
    assert!(m.queen_by_default);
    let mut game = position("1n2k3/P6p/8/8/8/8/8/4K3 w - - 0 1");
    game.play_unchecked(
        "a7a8q"
            .parse::<shakmaty::uci::UciMove>()
            .unwrap()
            .to_move(&game)
            .unwrap(),
    );
    rig.r.reanchor(game.board().clone());
    rig.pos = game;
    rig.show("Pn2k3/7p/8/8/8/8/8/4K3", 3);
    assert!(rig.r.is_synced());
    assert!(rig.never_mismatch(), "the pawn on a8 still is the queen");
    // The promotion was corrected or the game restarted: a pawn there is a difference again.
    rig.r.forget_default_queens();
    rig.r.reanchor(rig.pos.board().clone());
    rig.show("Pn2k3/7p/8/8/8/8/8/4K3", MISMATCH_REPORTS);
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
}

// ---- the engine's move waits to be made on the board (task 8.4) ----

/// The game at `fen` after the engine plays `uci`: (before, after as a board, after as a game).
fn engine_plays(fen: &str, uci: &str) -> (Chess, Board, Chess) {
    let before = position(fen);
    let mut after = before.clone();
    after.play_unchecked(
        uci.parse::<shakmaty::uci::UciMove>()
            .unwrap()
            .to_move(&before)
            .unwrap(),
    );
    (before, after.board().clone(), after)
}

// Spec scenario "Old position with lights is not a mismatch"
#[test]
fn the_old_position_is_expected_while_the_engines_move_waits() {
    let mut rig = Rig::new(AFTER_E4_BLACK);
    let (before, after, game) = engine_plays(AFTER_E4_BLACK, "e7e5");
    rig.r.expect_engine_move(before, after);
    rig.pos = game;
    rig.show(placement_of(AFTER_E4_BLACK), 100);
    assert!(rig.never_mismatch());
    assert!(rig.r.awaiting_engine_move());
    assert!(!rig.r.take_engine_move_made());
}

// Spec scenario "Lights cleared on board change"
#[test]
fn the_board_showing_the_position_after_the_engines_move_ends_the_wait() {
    let mut rig = Rig::new(AFTER_E4_BLACK);
    let (before, after, game) = engine_plays(AFTER_E4_BLACK, "e7e5");
    rig.r.expect_engine_move(before, after);
    rig.pos = game;
    // The pawn is lifted (in the air), then set down.
    rig.show("rnbqkbnr/pppp1ppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR", 20);
    assert!(rig.r.awaiting_engine_move());
    rig.show("rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR", 3);
    assert!(!rig.r.awaiting_engine_move());
    assert!(rig.r.take_engine_move_made());
    assert!(!rig.r.take_engine_move_made(), "said once");
    assert!(rig.never_mismatch());
    // The user's move is read from the new position.
    assert_eq!(
        uci(rig.show("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R", 3)),
        "g1f3"
    );
}

#[test]
fn a_board_move_is_not_read_while_the_engines_move_waits() {
    let mut rig = Rig::new(AFTER_E4_BLACK);
    let (before, after, game) = engine_plays(AFTER_E4_BLACK, "e7e5");
    rig.r.expect_engine_move(before, after);
    rig.pos = game;
    // The user plays a white move on the board instead: no move, a mismatch after a second.
    assert!(rig
        .show(
            "rnbqkbnr/pppppppp/8/8/4P3/5N2/PPPP1PPP/RNBQKB1R",
            MISMATCH_REPORTS
        )
        .is_none());
    assert!(matches!(rig.r.status(), BoardStatus::Mismatch(_)));
}

#[test]
fn the_mismatch_names_the_squares_that_differ_from_the_position_to_reach() {
    let mut rig = Rig::new(AFTER_E4_BLACK);
    let (before, after, game) = engine_plays(AFTER_E4_BLACK, "e7e5");
    rig.r.expect_engine_move(before, after);
    rig.pos = game;
    // d7 went to d5 instead of e7 to e5.
    rig.show(
        "rnbqkbnr/ppp1pppp/8/3p4/4P3/8/PPPP1PPP/RNBQKBNR",
        MISMATCH_REPORTS,
    );
    assert_eq!(
        rig.r.status(),
        &BoardStatus::Mismatch(vec!["d5".into(), "e5".into(), "d7".into(), "e7".into()])
    );
}

#[test]
fn an_engine_castle_made_with_the_king_first_is_held_without_a_mismatch() {
    let fen = "r3k2r/pppppppp/8/8/8/8/PPPPPPPP/R3K2R b KQkq - 0 1";
    let mut rig = Rig::new(fen);
    let (before, after, game) = engine_plays(fen, "e8g8");
    rig.r.expect_engine_move(before, after);
    rig.pos = game;
    rig.show(
        "r5k1/pppppppp/8/8/8/8/PPPPPPPP/R3K2R",
        CASTLE_HOLD_REPORTS - 1,
    );
    assert!(rig.never_mismatch());
    rig.show("r4rk1/pppppppp/8/8/8/8/PPPPPPPP/R3K2R", 3);
    assert!(rig.r.take_engine_move_made());
}

#[test]
fn a_reanchor_ends_the_wait() {
    let mut rig = Rig::new(AFTER_E4_BLACK);
    let (before, after, _) = engine_plays(AFTER_E4_BLACK, "e7e5");
    rig.r.expect_engine_move(before, after.clone());
    rig.r.reanchor(after);
    assert!(!rig.r.awaiting_engine_move());
}

// ---- parameters per mode (`local-puzzles`: the puzzle's 5 reports and 700 ms, no default queen) ----

mod params {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR";

    fn synced(params: Params, at: Instant) -> (Recognizer, Chess) {
        let pos = position(START);
        let mut r = Recognizer::with_params(pos.board().clone(), params);
        for i in 0..params.stable_reports {
            r.feed_at(
                reading(placement_of(START)),
                Some(&pos),
                at + Duration::from_millis(i as u64 * 100),
            );
        }
        assert!(r.is_synced());
        (r, pos)
    }

    #[test]
    fn offline_parameters_are_three_reports_no_minimum_and_a_default_queen() {
        assert_eq!(Params::OFFLINE.stable_reports, 3);
        assert_eq!(Params::OFFLINE.min_hold, None);
        assert_eq!(
            Params::OFFLINE,
            Params {
                stable_reports: 3,
                min_hold: None,
                default_queen: true
            }
        );
        let t = Instant::now();
        let (mut r, pos) = synced(Params::OFFLINE, t);
        let mut found = None;
        for _ in 0..3 {
            found = r.feed_at(reading(AFTER_E4), Some(&pos), t);
        }
        assert_eq!(found.map(|m| m.uci), Some("e2e4".to_string()));
    }

    #[test]
    fn a_puzzle_move_needs_five_reports() {
        let t = Instant::now();
        let (mut r, pos) = synced(Params::PUZZLE, t);
        let later = t + Duration::from_secs(5);
        for i in 0..4 {
            assert_eq!(
                r.feed_at(
                    reading(AFTER_E4),
                    Some(&pos),
                    later + Duration::from_millis(i * 250)
                ),
                None
            );
        }
        let found = r.feed_at(
            reading(AFTER_E4),
            Some(&pos),
            later + Duration::from_millis(1000),
        );
        assert_eq!(found.map(|m| m.uci), Some("e2e4".to_string()));
    }

    #[test]
    fn a_burst_of_reports_waits_for_700_ms_of_wall_time() {
        let t = Instant::now();
        let (mut r, pos) = synced(Params::PUZZLE, t);
        let start = t + Duration::from_secs(5);
        for i in 0..8 {
            // 8 reports in 200 ms
            assert_eq!(
                r.feed_at(
                    reading(AFTER_E4),
                    Some(&pos),
                    start + Duration::from_millis(i * 25)
                ),
                None
            );
        }
        assert_eq!(*r.status(), BoardStatus::Settling);
        assert_eq!(
            r.feed_at(
                reading(AFTER_E4),
                Some(&pos),
                start + Duration::from_millis(699)
            ),
            None
        );
        let found = r.feed_at(
            reading(AFTER_E4),
            Some(&pos),
            start + Duration::from_millis(700),
        );
        assert_eq!(found.map(|m| m.uci), Some("e2e4".to_string()));
    }

    #[test]
    fn a_puzzle_never_plays_a_default_queen() {
        let fen = "8/P6k/8/8/8/8/8/4K3 w - - 0 1";
        let pos = position(fen);
        let resting = "P7/7k/8/8/8/8/8/4K3";
        let t = Instant::now();
        let mut r = Recognizer::with_params(pos.board().clone(), Params::PUZZLE);
        for i in 0..5 {
            r.feed_at(
                reading(placement_of(fen)),
                Some(&pos),
                t + Duration::from_millis(i * 200),
            );
        }
        let later = t + Duration::from_secs(10);
        for i in 0..20 {
            assert_eq!(
                r.feed_at(
                    reading(resting),
                    Some(&pos),
                    later + Duration::from_millis(i * 100)
                ),
                None
            );
        }
        // With the queen put down, the move is found.
        let queen = "Q7/7k/8/8/8/8/8/4K3";
        let mut found = None;
        for i in 0..8 {
            found = r
                .feed_at(
                    reading(queen),
                    Some(&pos),
                    later + Duration::from_secs(3) + Duration::from_millis(i * 100),
                )
                .or(found);
        }
        assert_eq!(found.map(|m| m.uci), Some("a7a8q".to_string()));
    }
}

// ---- a Lichess game (`lichess-board`, design decision 13) ----

mod lichess {
    use super::*;

    const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR";
    const PROMOTE: &str = "8/P6k/8/8/8/8/8/4K3 w - - 0 1";

    fn synced(fen: &str, at: Instant) -> (Recognizer, Chess) {
        let pos = position(fen);
        let mut r =
            Recognizer::with_params(pos.board().clone(), Params::LICHESS).with_promotion_prompt();
        for i in 0..8 {
            r.feed_at(
                reading(placement_of(fen)),
                Some(&pos),
                at + Duration::from_millis(i * 100),
            );
        }
        assert!(r.is_synced());
        (r, pos)
    }

    /// `n` reports of `placement`, 100 ms apart from `from`; the move the last one found.
    fn feed(
        r: &mut Recognizer,
        pos: &Chess,
        placement: &str,
        n: u64,
        from: Instant,
    ) -> Option<BoardMove> {
        let mut found = None;
        for i in 0..n {
            found = r
                .feed_at(
                    reading(placement),
                    Some(pos),
                    from + Duration::from_millis(i * 100),
                )
                .or(found);
        }
        found
    }

    #[test]
    fn a_game_needs_eight_reports_and_700_ms_and_offline_stays_at_three() {
        assert_eq!(Params::LICHESS.stable_reports, 8);
        assert_eq!(Params::LICHESS.min_hold, Some(Duration::from_millis(700)));
        let lichess = Params::LICHESS;
        assert!(!lichess.default_queen);
        assert_eq!(Params::OFFLINE.stable_reports, 3);
        assert_eq!(Params::OFFLINE.min_hold, None);
        let t = Instant::now() + Duration::from_secs(5);
        let (mut r, pos) = synced(START, Instant::now());
        // 7 reports 100 ms apart: not yet.
        assert_eq!(feed(&mut r, &pos, AFTER_E4, 7, t), None);
        // The 8th, 700 ms after the first: the move.
        let found = r.feed_at(
            reading(AFTER_E4),
            Some(&pos),
            t + Duration::from_millis(700),
        );
        assert_eq!(found.map(|m| m.uci), Some("e2e4".to_string()));
    }

    #[test]
    fn eight_reports_in_a_burst_wait_for_the_wall_time() {
        let t = Instant::now() + Duration::from_secs(5);
        let (mut r, pos) = synced(START, Instant::now());
        for i in 0..8 {
            assert_eq!(
                r.feed_at(
                    reading(AFTER_E4),
                    Some(&pos),
                    t + Duration::from_millis(i * 25)
                ),
                None
            );
        }
        assert_eq!(
            r.feed_at(
                reading(AFTER_E4),
                Some(&pos),
                t + Duration::from_millis(699)
            ),
            None
        );
        let found = r.feed_at(
            reading(AFTER_E4),
            Some(&pos),
            t + Duration::from_millis(700),
        );
        assert_eq!(found.map(|m| m.uci), Some("e2e4".to_string()));
    }

    #[test]
    fn a_reading_that_flickers_restarts_the_count() {
        let t = Instant::now() + Duration::from_secs(5);
        let (mut r, pos) = synced(START, Instant::now());
        assert_eq!(feed(&mut r, &pos, AFTER_E4, 7, t), None);
        assert_eq!(
            feed(
                &mut r,
                &pos,
                placement_of(START),
                1,
                t + Duration::from_millis(700)
            ),
            None
        );
        let t2 = t + Duration::from_secs(1);
        assert_eq!(feed(&mut r, &pos, AFTER_E4, 7, t2), None);
        let found = r.feed_at(
            reading(AFTER_E4),
            Some(&pos),
            t2 + Duration::from_millis(700),
        );
        assert_eq!(found.map(|m| m.uci), Some("e2e4".to_string()));
    }

    #[test]
    fn a_pawn_on_the_last_rank_asks_for_the_new_piece() {
        let t0 = Instant::now();
        let (mut r, pos) = synced(PROMOTE, t0);
        let t = t0 + Duration::from_secs(5);
        assert_eq!(feed(&mut r, &pos, "P7/7k/8/8/8/8/8/4K3", 20, t), None);
        assert_eq!(
            *r.status(),
            BoardStatus::PromotionNeeded {
                from: "a7".into(),
                to: "a8".into()
            }
        );
        assert_eq!(
            status_text(r.status()).as_deref(),
            Some(crate::texts::PROMOTION_PROMPT)
        );
        // A knight put down: the move with it.
        let found = feed(
            &mut r,
            &pos,
            "N7/7k/8/8/8/8/8/4K3",
            8,
            t + Duration::from_secs(3),
        );
        assert_eq!(found.map(|m| m.uci), Some("a7a8n".to_string()));
    }

    #[test]
    fn a_pawn_on_the_last_rank_is_no_prompt_until_it_has_rested_700_ms() {
        let t0 = Instant::now();
        let (mut r, pos) = synced(PROMOTE, t0);
        let t = t0 + Duration::from_secs(5);
        for i in 0..8 {
            r.feed_at(
                reading("P7/7k/8/8/8/8/8/4K3"),
                Some(&pos),
                t + Duration::from_millis(i * 25),
            );
        }
        assert_eq!(*r.status(), BoardStatus::Settling);
    }

    #[test]
    fn a_capturing_promotion_is_found_with_the_piece_put_down() {
        let fen = "2r4k/3P4/8/8/8/8/8/4K3 w - - 0 1";
        let t0 = Instant::now();
        let (mut r, pos) = synced(fen, t0);
        let t = t0 + Duration::from_secs(5);
        feed(&mut r, &pos, "2P4k/8/8/8/8/8/8/4K3", 10, t);
        assert!(matches!(r.status(), BoardStatus::PromotionNeeded { .. }));
        let found = feed(
            &mut r,
            &pos,
            "2Q4k/8/8/8/8/8/8/4K3",
            8,
            t + Duration::from_secs(3),
        );
        assert_eq!(found.map(|m| m.uci), Some("d7c8q".to_string()));
    }

    #[test]
    fn without_the_prompt_a_pawn_on_the_last_rank_is_a_mismatch_as_before() {
        let pos = position(PROMOTE);
        let t = Instant::now();
        let mut r = Recognizer::with_params(pos.board().clone(), Params::PUZZLE);
        for i in 0..5 {
            r.feed_at(
                reading(placement_of(PROMOTE)),
                Some(&pos),
                t + Duration::from_millis(i * 200),
            );
        }
        for i in 0..20 {
            r.feed_at(
                reading("P7/7k/8/8/8/8/8/4K3"),
                Some(&pos),
                t + Duration::from_secs(5) + Duration::from_millis(i * 100),
            );
        }
        assert!(!matches!(r.status(), BoardStatus::PromotionNeeded { .. }));
    }
}
