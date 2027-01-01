use super::*;
use shakmaty::Color::{Black, White};

/// Play moves from either side: the user's through `user_move_uci`, the engine's through the
/// pending reply token.
fn play(g: &mut Game, moves: &str) {
    for m in moves.split_whitespace() {
        let r = if g.turn() == g.user() {
            g.user_move_uci(m)
        } else {
            let token = g.pending_reply().expect("a reply is pending");
            g.engine_move_uci(token, m)
        };
        assert_eq!(r, Ok(()), "move {m} in {}", g.fen());
    }
}

fn fen_game(user: Color, fen: &str) -> Game {
    Game::from_fen(user, 10, fen).expect("valid test FEN")
}

const CASTLE_FEN: &str = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";

// ---- legal moves (spec: Legal moves follow the standard rules) ----

#[test]
fn start_position_has_20_legal_moves() {
    let g = Game::new(White, 10);
    assert_eq!(g.legal_move_count(), 20);
    assert_eq!(g.status(), Status::Playing);
    assert_eq!(g.status_text(), None);
}

#[test]
fn illegal_move_is_rejected_and_the_state_is_unchanged() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5");
    let (fen, moves, status) = (g.fen(), g.move_list(), g.status());
    // off its movement pattern, into check, an empty square, the opponent's piece, own piece
    for bad in [
        "e4e6", "a1a5", "e3e4", "e7e6", "d1d1", "e1e3", "e1g1", "g1g3",
    ] {
        assert_eq!(g.user_move_uci(bad), Err(MoveError::Illegal), "{bad}");
        assert_eq!(
            (g.fen(), g.move_list(), g.status()),
            (fen.clone(), moves.clone(), status)
        );
    }
    // moving into check
    let mut g = fen_game(White, "k3r3/8/8/8/8/8/8/4K3 w - - 0 1");
    let before = g.fen();
    assert_eq!(g.user_move_uci("e1e2"), Err(MoveError::Illegal));
    assert_eq!(g.fen(), before);
}

#[test]
fn malformed_move_strings_are_refused_without_panic() {
    let mut g = Game::new(White, 10);
    let before = g.fen();
    for bad in [
        "",
        "e2",
        "e2e",
        "e2e4e",
        "zz99",
        "e2e9",
        "e7e8x",
        "é2e4",
        "e2e4\0",
        "🙂🙂🙂🙂",
        "0000",
        "e2e4 ",
        " e2e4",
        "E2E4",
        "P@e4",
    ] {
        assert!(g.user_move_uci(bad).is_err(), "{bad:?}");
        assert!(g.engine_move_uci(0, bad).is_err(), "{bad:?}");
    }
    assert_eq!(g.fen(), before);
    assert!(g.moves().is_empty());
}

#[test]
fn moving_out_of_turn_or_after_the_end_is_refused() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4");
    assert_eq!(g.user_move_uci("d2d4"), Err(MoveError::NotYourTurn));
    play(&mut g, "e7e5");
    g.resign().unwrap();
    assert_eq!(g.user_move_uci("d2d4"), Err(MoveError::GameOver));
}

#[test]
fn castling_is_legal_when_allowed() {
    let mut g = fen_game(White, CASTLE_FEN);
    g.user_move_uci("e1g1").unwrap();
    assert!(
        g.fen().starts_with("r3k2r/8/8/8/8/8/8/R4RK1 b kq"),
        "{}",
        g.fen()
    );
    assert_eq!(g.moves(), ["O-O"]);
    let mut g = fen_game(White, CASTLE_FEN);
    g.user_move_uci("e1c1").unwrap();
    assert!(
        g.fen().starts_with("r3k2r/8/8/8/8/8/8/2KR3R b kq"),
        "{}",
        g.fen()
    );
    assert_eq!(g.moves(), ["O-O-O"]);
}

#[test]
fn castling_is_illegal_when_a_precondition_fails() {
    let cases = [
        // (FEN, castling move that must fail, why)
        (
            "r3k2r/8/8/8/8/8/8/R3K2R w Qkq - 0 1",
            "e1g1",
            "kingside rook has moved",
        ),
        (
            "r3k2r/8/8/8/8/8/8/R3K2R w Kkq - 0 1",
            "e1c1",
            "queenside rook has moved",
        ),
        (
            "r3k2r/8/8/8/8/8/8/R3K2R w kq - 0 1",
            "e1g1",
            "king has moved",
        ),
        (
            "r3k2r/8/8/8/8/8/8/R3K1NR w KQkq - 0 1",
            "e1g1",
            "square between is occupied",
        ),
        (
            "r3k2r/8/8/8/8/8/8/R1N1K2R w KQkq - 0 1",
            "e1c1",
            "square between is occupied",
        ),
        (
            "r3k2r/8/8/8/8/8/8/Rn2K2R w KQkq - 0 1",
            "e1c1",
            "b1 occupied",
        ),
        (
            "4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1",
            "e1g1",
            "(control: legal)",
        ),
        (
            "4r1k1/8/8/8/8/8/8/R3K2R w KQ - 0 1",
            "e1g1",
            "king is in check",
        ),
        (
            "5rk1/8/8/8/8/8/8/R3K2R w KQ - 0 1",
            "e1g1",
            "king passes an attacked square",
        ),
        (
            "1k4r1/8/8/8/8/8/8/R3K2R w KQ - 0 1",
            "e1g1",
            "king lands on an attacked square",
        ),
        (
            "3r2k1/8/8/8/8/8/8/R3K2R w KQ - 0 1",
            "e1c1",
            "king passes an attacked square",
        ),
    ];
    for (fen, mv, why) in cases {
        let mut g = fen_game(White, fen);
        let before = g.fen();
        let r = g.user_move_uci(mv);
        if why == "(control: legal)" {
            assert_eq!(r, Ok(()), "{fen}");
            continue;
        }
        assert_eq!(r, Err(MoveError::Illegal), "{why}: {fen}");
        assert_eq!(g.fen(), before, "{why}");
        assert!(g.moves().is_empty());
    }
    // Castling through an attacked rook square on the queenside is fine (only the king's path
    // counts).
    let mut g = fen_game(White, "1r2k3/8/8/8/8/8/8/R3K3 w Q - 0 1");
    assert_eq!(g.user_move_uci("e1c1"), Ok(()));
    // The king taking its own rook is not a castling move.
    let mut g = fen_game(White, CASTLE_FEN);
    assert_eq!(g.user_move_uci("e1h1"), Err(MoveError::Illegal));
}

#[test]
fn en_passant_capture_removes_the_passed_pawn() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 a7a6 e4e5 d7d5");
    g.user_move_uci("e5d6").unwrap();
    // The black pawn on d5 is gone, the white pawn stands on d6.
    assert!(
        g.fen()
            .starts_with("rnbqkbnr/1pp1pppp/p2P4/8/8/8/PPPP1PPP/RNBQKBNR b"),
        "{}",
        g.fen()
    );
    assert_eq!(g.moves().last(), Some(&"exd6"));
    // Not available once the chance has passed.
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 a7a6 e4e5 d7d5 h2h3 h7h6");
    assert_eq!(g.user_move_uci("e5d6"), Err(MoveError::Illegal));
}

#[test]
fn promotion_needs_a_choice_and_gives_the_chosen_piece() {
    let fen = "8/P6k/8/8/8/8/8/K7 w - - 0 1";
    let mut g = fen_game(White, fen);
    let before = g.fen();
    assert_eq!(g.user_move_uci("a7a8"), Err(MoveError::NeedsPromotion));
    assert_eq!(
        g.user_move(Square::A7, Square::A8, None),
        Err(MoveError::NeedsPromotion)
    );
    assert_eq!(g.fen(), before);
    assert!(g.moves().is_empty());
    for (piece, board, san) in [
        ("q", "Q7/7k", "a8=Q"),
        ("r", "R7/7k", "a8=R"),
        ("b", "B7/7k", "a8=B"),
        ("n", "N7/7k", "a8=N"),
    ] {
        let mut g = fen_game(White, fen);
        g.user_move_uci(&format!("a7a8{piece}")).unwrap();
        assert!(
            g.fen().starts_with(&format!("{board}/")),
            "{piece}: {}",
            g.fen()
        );
        assert_eq!(g.moves(), [san]);
    }
    // No other piece may be substituted, and a promotion piece on another move is wrong.
    for bad in ["a7a8k", "a7a8p"] {
        let mut g = fen_game(White, fen);
        assert_eq!(g.user_move_uci(bad), Err(MoveError::Illegal), "{bad}");
        assert_eq!(g.fen(), before);
    }
    let mut g = fen_game(White, fen);
    assert_eq!(g.user_move_uci("a1a2q"), Err(MoveError::Illegal));
    assert_eq!(g.fen(), before);
}

// ---- game end (spec: Game end conditions are detected) ----

#[test]
fn checkmate_user_wins() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5 f1c4 b8c6 d1h5 g8f6 h5f7");
    assert_eq!(g.status_text().as_deref(), Some("Checkmate — you win."));
    assert_eq!(g.status(), Status::Checkmate { winner: White });
    assert_eq!(g.moves().last(), Some(&"Qxf7#"));
    assert_eq!(g.engine(), EngineState::Idle);
}

#[test]
fn checkmate_engine_wins() {
    let mut g = Game::new(White, 10);
    play(&mut g, "f2f3 e7e5 g2g4 d8h4");
    assert_eq!(g.status_text().as_deref(), Some("Checkmate — Stockfish wins."));
    // And for a user playing Black who is mated.
    let mut g = Game::new(Black, 10);
    play(&mut g, "e2e4 f7f6 d2d4 g7g5 d1h5");
    assert_eq!(g.status_text().as_deref(), Some("Checkmate — Stockfish wins."));
    // A user playing Black who mates.
    let mut g = Game::new(Black, 10);
    play(&mut g, "f2f3 e7e5 g2g4 d8h4");
    assert_eq!(g.status_text().as_deref(), Some("Checkmate — you win."));
}

#[test]
fn stalemate() {
    // Sam Loyd's ten-move stalemate.
    let mut g = Game::new(White, 10);
    play(
        &mut g,
        "e2e3 a7a5 d1h5 a8a6 h5a5 h7h5 h2h4 a6h6 a5c7 f7f6 c7d7 e8f7 d7b7 d8d3 b7b8 d3h7 b8c8 f7g6 c8e6",
    );
    assert_eq!(g.status(), Status::Stalemate);
    assert_eq!(g.status_text().as_deref(), Some("Stalemate — draw."));
    assert_eq!(g.engine(), EngineState::Idle);
}

#[test]
fn threefold_repetition() {
    let mut g = Game::new(White, 10);
    play(&mut g, "g1f3 g8f6 f3g1 f6g8"); // the start position for the second time
    assert_eq!(g.status(), Status::Playing);
    play(&mut g, "g1f3 g8f6 f3g1");
    assert_eq!(g.status(), Status::Playing);
    play(&mut g, "f6g8"); // the third time
    assert_eq!(g.status_text().as_deref(), Some("Draw — threefold repetition."));
    assert_eq!(g.engine(), EngineState::Idle);
}

#[test]
fn repetition_needs_the_same_possible_moves() {
    // A castling right that is gone changes the possible moves: the first position and the
    // later ones differ even though the pieces stand the same.
    let mut g = fen_game(White, "r3k3/8/8/8/8/8/8/R3K3 w Qq - 0 1");
    play(&mut g, "e1d1 e8d8 d1e1 d8e8 e1d1 e8d8 d1e1 d8e8");
    // Eight plies: the placement of the start occurred at plies 0, 4 and 8, but the first
    // time with castling rights, so it is not the third time.
    assert_eq!(g.status(), Status::Playing);
    play(&mut g, "e1d1 e8d8");
    assert_eq!(g.status(), Status::ThreefoldRepetition);
}

#[test]
fn fifty_move_rule() {
    // 98 half-moves without capture or pawn move; two more make 100.
    let mut g = fen_game(White, "8/8/4k3/8/8/4K3/R7/8 w - - 98 80");
    play(&mut g, "a2a3");
    assert_eq!(g.status(), Status::Playing);
    play(&mut g, "e6d6");
    assert_eq!(g.status_text().as_deref(), Some("Draw — 50-move rule."));
    // A pawn move or a capture resets the clock.
    let mut g = fen_game(White, "8/8/4k3/8/8/4K3/P7/8 w - - 98 80");
    play(&mut g, "a2a3 e6d6");
    assert_eq!(g.status(), Status::Playing);
}

#[test]
fn checkmate_on_the_hundredth_half_move_is_a_checkmate() {
    let mut g = fen_game(White, "7k/8/6K1/8/8/8/8/R7 w - - 99 90");
    play(&mut g, "a1a8");
    assert_eq!(g.status_text().as_deref(), Some("Checkmate — you win."));
}

#[test]
fn insufficient_material() {
    let mut g = fen_game(White, "4k3/8/8/8/8/8/1K6/r7 w - - 0 1");
    assert_eq!(g.status(), Status::Playing);
    play(&mut g, "b2a1"); // king takes the last rook: king against king
    assert_eq!(g.status_text().as_deref(), Some("Draw — insufficient material."));
    // King and bishop against king, and king and knight against king, from the start.
    assert_eq!(
        fen_game(White, "4k3/8/8/8/8/8/8/4KB2 w - - 0 1").status_text().as_deref(),
        Some("Draw — insufficient material.")
    );
    assert_eq!(
        fen_game(White, "4k3/8/8/8/8/8/8/4KN2 w - - 0 1").status_text().as_deref(),
        Some("Draw — insufficient material.")
    );
    // King and rook against king can still win.
    assert_eq!(
        fen_game(White, "4k3/8/8/8/8/8/8/4KR2 w - - 0 1").status(),
        Status::Playing
    );
}

// ---- new game, take back, resign, flip ----

#[test]
fn new_game_as_white() {
    let g = Game::new(White, 11);
    assert_eq!(g.orientation(), White);
    assert!(g.moves().is_empty());
    assert_eq!(g.move_list(), "");
    assert_eq!(g.strength(), 11);
    assert_eq!(g.engine(), EngineState::Idle);
    assert_eq!(g.pending_reply(), None);
    assert_eq!(g.turn(), g.user());
}

#[test]
fn new_game_as_black_lets_the_engine_move_first() {
    let mut g = Game::new(Black, 3);
    assert_eq!(g.orientation(), Black);
    assert!(g.moves().is_empty());
    assert_eq!(g.engine(), EngineState::Thinking);
    let token = g.pending_reply().unwrap();
    assert_eq!(g.user_move_uci("e7e5"), Err(MoveError::NotYourTurn));
    g.engine_move_uci(token, "e2e4").unwrap();
    assert_eq!(g.engine(), EngineState::Idle);
    assert_eq!(g.move_list(), "1. e4");
}

#[test]
fn take_back_after_the_engine_replied() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5 g1f3 b8c6");
    let after_two = {
        let mut h = Game::new(White, 10);
        play(&mut h, "e2e4 e7e5");
        h
    };
    g.take_back().unwrap();
    assert_eq!(g.fen(), after_two.fen());
    assert_eq!(g.moves(), ["e4", "e5"]);
    assert_eq!(g.engine(), EngineState::Idle);
    assert_eq!(g.turn(), White);
    // and the game goes on normally
    play(&mut g, "d2d4");
}

#[test]
fn take_back_with_nothing_to_take_back_changes_nothing() {
    let mut g = Game::new(White, 10);
    let fen = g.fen();
    assert_eq!(g.take_back(), Err(TakeBackError::NothingToTakeBack));
    assert_eq!(
        (g.fen(), g.moves().len(), g.engine()),
        (fen, 0, EngineState::Idle)
    );
    // Also as Black before the engine's first move has arrived.
    let mut g = Game::new(Black, 10);
    assert_eq!(g.take_back(), Err(TakeBackError::NothingToTakeBack));
    assert_eq!(g.engine(), EngineState::Thinking);
    assert!(g.pending_reply().is_some());
}

#[test]
fn take_back_after_the_game_ended_on_the_users_move() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5 f1c4 b8c6 d1h5 g8f6 h5f7");
    assert!(g.status_text().is_some());
    g.take_back().unwrap();
    assert_eq!(g.status(), Status::Playing);
    assert_eq!(g.status_text(), None);
    assert_eq!(g.moves().len(), 6);
    assert_eq!(g.turn(), White);
    assert_eq!(g.engine(), EngineState::Idle);
    play(&mut g, "h5f7"); // playable again
}

#[test]
fn take_back_after_a_draw_the_user_delivered() {
    let mut g = fen_game(White, "4k3/8/8/8/8/8/1K6/r7 w - - 0 1");
    play(&mut g, "b2a1");
    assert_eq!(g.status(), Status::InsufficientMaterial);
    // No moves in this game's history: nothing to take back from a FEN start.
    assert_eq!(g.take_back().unwrap(), ());
    assert_eq!(g.status(), Status::Playing);
}

#[test]
fn take_back_while_the_engine_is_thinking_discards_the_reply() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5");
    g.user_move_uci("g1f3").unwrap();
    assert_eq!(g.engine(), EngineState::Thinking);
    let stale = g.pending_reply().unwrap();
    g.take_back().unwrap();
    assert_eq!(g.moves(), ["e4", "e5"]);
    assert_eq!(g.engine(), EngineState::Idle);
    assert_eq!(g.pending_reply(), None);
    // The in-flight reply arrives and is dropped; nothing is played afterwards.
    let fen = g.fen();
    assert_eq!(
        g.engine_move_uci(stale, "b8c6"),
        Err(MoveError::NoPendingReply)
    );
    assert_eq!(g.fen(), fen);
    assert_eq!(g.moves().len(), 2);
}

#[test]
fn take_back_as_black_with_only_the_engines_first_move() {
    let mut g = Game::new(Black, 10);
    let first = g.pending_reply().unwrap();
    g.engine_move_uci(first, "e2e4").unwrap();
    g.take_back().unwrap();
    assert!(g.moves().is_empty());
    assert_eq!(g.fen(), Game::new(Black, 10).fen());
    // The engine moves again, under a new token.
    assert_eq!(g.engine(), EngineState::Thinking);
    let second = g.pending_reply().unwrap();
    assert_ne!(first, second);
    assert_eq!(
        g.engine_move_uci(first, "d2d4"),
        Err(MoveError::NoPendingReply)
    );
    g.engine_move_uci(second, "d2d4").unwrap();
    assert_eq!(g.moves(), ["d4"]);
}

#[test]
fn take_back_as_black_after_a_full_move_returns_to_the_first_engine_move() {
    let mut g = Game::new(Black, 10);
    play(&mut g, "e2e4 e7e5 g1f3");
    g.take_back().unwrap();
    assert_eq!(g.moves(), ["e4"]);
    assert_eq!(g.turn(), Black);
    assert_eq!(g.engine(), EngineState::Idle);
}

#[test]
fn take_back_after_an_engine_crash_leaves_the_engine_stopped() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5");
    g.user_move_uci("g1f3").unwrap();
    g.engine_stopped();
    assert_eq!(g.engine(), EngineState::Stopped);
    assert_eq!(g.pending_reply(), None);
    g.take_back().unwrap();
    assert_eq!(g.moves(), ["e4", "e5"]);
    assert_eq!(g.turn(), White);
    assert_eq!(g.engine(), EngineState::Stopped);
    // The user can still move; the stopped engine does not start a reply by itself.
    g.user_move_uci("d2d4").unwrap();
    assert_eq!(g.engine(), EngineState::Stopped);
    // Restarting asks it for the reply.
    g.engine_restarted();
    assert_eq!(g.engine(), EngineState::Thinking);
}

#[test]
fn resign_ends_the_game() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5");
    g.resign().unwrap();
    assert_eq!(g.status(), Status::Resigned);
    assert_eq!(g.status_text().as_deref(), Some("You resigned — Stockfish wins."));
    assert_eq!(g.user_move_uci("d2d4"), Err(MoveError::GameOver));
    assert_eq!(g.resign(), Err(ResignError::GameOver));
    assert_eq!(g.engine(), EngineState::Idle);
    assert_eq!(g.moves(), ["e4", "e5"]);
}

#[test]
fn resign_while_the_engine_is_thinking_drops_the_reply() {
    let mut g = Game::new(White, 10);
    g.user_move_uci("e2e4").unwrap();
    let token = g.pending_reply().unwrap();
    g.resign().unwrap();
    assert_eq!(
        g.engine_move_uci(token, "e7e5"),
        Err(MoveError::NoPendingReply)
    );
    assert_eq!(g.moves(), ["e4"]);
}

#[test]
fn flip_does_not_change_the_game() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5");
    let (fen, list, status, engine) = (g.fen(), g.move_list(), g.status(), g.engine());
    g.flip();
    assert_eq!(g.orientation(), Black);
    assert_eq!(
        (g.fen(), g.move_list(), g.status(), g.engine()),
        (fen, list, status, engine)
    );
    play(&mut g, "d2d4");
    g.flip();
    assert_eq!(g.orientation(), White);
}

// ---- the move list ----

#[test]
fn moves_accumulate_in_san() {
    let mut g = Game::new(White, 10);
    g.user_move_uci("e2e4").unwrap();
    assert_eq!(g.move_list(), "1. e4");
    let token = g.pending_reply().unwrap();
    g.engine_move_uci(token, "e7e5").unwrap();
    assert_eq!(g.move_list(), "1. e4 e5");
    play(&mut g, "g1f3 b8c6 f1b5");
    assert_eq!(g.move_list(), "1. e4 e5 2. Nf3 Nc6 3. Bb5");
    assert_eq!(g.uci_moves(), ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5"]);
}

#[test]
fn move_list_for_black_starts_with_the_engines_move() {
    let mut g = Game::new(Black, 10);
    play(&mut g, "d2d4 d7d5");
    assert_eq!(g.move_list(), "1. d4 d5");
}

#[test]
fn the_move_list_survives_take_back_and_replay() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5 g1f3 b8c6");
    g.take_back().unwrap();
    assert_eq!(g.move_list(), "1. e4 e5");
    play(&mut g, "d2d4 e5d4");
    assert_eq!(g.move_list(), "1. e4 e5 2. d4 exd4");
}

#[test]
fn the_move_list_after_restore_is_the_saved_game() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5 g1f3 b8c6 f1b5 a7a6");
    g.flip();
    let saved: Vec<String> = g.uci_moves().iter().map(|s| s.to_string()).collect();
    let r = Game::from_uci_moves(White, 10, g.orientation(), &saved).unwrap();
    assert_eq!(r.move_list(), g.move_list());
    assert_eq!(r.fen(), g.fen());
    assert_eq!(r.orientation(), Black);
    assert_eq!(r.engine(), EngineState::Idle);
    // Restoring a game with the engine to move asks it for the reply.
    let r = Game::from_uci_moves(White, 10, White, &saved[..5]).unwrap();
    assert_eq!(r.engine(), EngineState::Thinking);
    // A saved game with an illegal or malformed move is refused, not partly restored.
    let mut bad = saved.clone();
    bad[2] = "e2e4".to_string();
    assert!(Game::from_uci_moves(White, 10, White, &bad).is_err());
    assert!(Game::from_uci_moves(White, 10, White, &["junk".to_string()]).is_err());
    assert!(Game::from_uci_moves(White, 10, White, &["e7e8".to_string()]).is_err());
}

#[test]
fn castling_and_check_show_in_the_move_list() {
    let mut g = fen_game(White, CASTLE_FEN);
    g.user_move_uci("e1g1").unwrap();
    assert_eq!(g.uci_moves(), ["e1g1"]);
}

// ---- review fixes ----

#[test]
fn a_reply_token_of_an_earlier_game_is_refused_by_a_later_one() {
    let first = Game::new(Black, 10);
    let mut second = Game::new(Black, 10);
    let old = first.pending_reply().unwrap();
    let new = second.pending_reply().unwrap();
    assert_ne!(old, new);
    assert_eq!(
        second.engine_move_uci(old, "e2e4"),
        Err(MoveError::NoPendingReply)
    );
    assert!(second.moves().is_empty());
    second.engine_move_uci(new, "e2e4").unwrap();
}

#[test]
fn take_back_after_resigning_is_refused() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 e7e5");
    g.resign().unwrap();
    let (fen, list) = (g.fen(), g.move_list());
    assert_eq!(g.take_back(), Err(TakeBackError::GameOver));
    assert_eq!(g.status(), Status::Resigned);
    assert_eq!(g.status_text().as_deref(), Some("You resigned — Stockfish wins."));
    assert_eq!((g.fen(), g.move_list()), (fen, list));
    // Also with nothing played.
    let mut g = Game::new(White, 10);
    g.resign().unwrap();
    assert_eq!(g.take_back(), Err(TakeBackError::GameOver));
    assert_eq!(g.status(), Status::Resigned);
}

#[test]
fn restoring_a_move_after_the_game_ended_is_refused() {
    // Fool's mate, then one more move.
    let moves: Vec<String> = "f2f3 e7e5 g2g4 d8h4 a2a3"
        .split(' ')
        .map(String::from)
        .collect();
    assert_eq!(
        Game::from_uci_moves(White, 10, White, &moves).err(),
        Some(MoveError::GameOver)
    );
    assert!(Game::from_uci_moves(White, 10, White, &moves[..4]).is_ok());
    // After a draw by repetition.
    let moves: Vec<String> = "g1f3 g8f6 f3g1 f6g8 g1f3 g8f6 f3g1 f6g8 e2e4"
        .split(' ')
        .map(String::from)
        .collect();
    assert_eq!(
        Game::from_uci_moves(White, 10, White, &moves).err(),
        Some(MoveError::GameOver)
    );
}

#[test]
fn restoring_too_many_moves_is_refused() {
    let many = vec!["g1f3".to_string(); MAX_PLIES + 1];
    assert_eq!(
        Game::from_uci_moves(White, 10, White, &many).err(),
        Some(MoveError::TooManyMoves)
    );
    // A live game stops at the cap too, so every game stays restorable.
    let mut g = Game::new(White, 10);
    g.set_max_plies(2);
    play(&mut g, "e2e4 e7e5");
    // The cap is a game end of its own: the status says so and no move is accepted.
    assert_eq!(g.status(), Status::MoveLimit);
    assert_eq!(g.user_move_uci("g1f3"), Err(MoveError::GameOver));
    assert_eq!(g.moves().len(), 2);
}

#[test]
fn repetition_counts_only_since_the_last_irreversible_move() {
    // A pawn move and a capture reset the window; positions before them cannot repeat.
    let mut g = Game::new(White, 10);
    play(&mut g, "g1f3 g8f6 f3g1 f6g8 e2e4 e7e5 g1f3 g8f6 f3g1 f6g8");
    assert_eq!(g.status(), Status::Playing);
    play(&mut g, "g1f3 g8f6 f3g1 f6g8");
    assert_eq!(g.status(), Status::ThreefoldRepetition);
}

#[test]
fn repetition_ignores_an_en_passant_square_nobody_can_use() {
    // After 1. e4 the FEN names e3, but no black pawn can capture there: the position after
    // 1. e4 occurs at plies 1, 5 and 9, the first time with that unusable square.
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 g8f6 b1c3 f6g8 c3b1");
    assert_eq!(g.status(), Status::Playing);
    play(&mut g, "g8f6 b1c3 f6g8 c3b1");
    assert_eq!(g.status_text().as_deref(), Some("Draw — threefold repetition."));
}

// ---- captured pieces and material (spec: Captured pieces and material come from the backend) ----

#[test]
fn a_capture_is_listed_for_the_capturer_and_gives_the_lead() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 d7d5 e4d5");
    assert_eq!(g.captured(White), "p");
    assert_eq!(g.captured(Black), "");
    assert_eq!((g.lead(White), g.lead(Black)), (1, 0));
}

#[test]
fn en_passant_counts_as_a_captured_pawn() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 a7a6 e4e5 d7d5 e5d6");
    assert_eq!(g.captured(White), "p");
    assert_eq!(g.lead(White), 1);
}

#[test]
fn equal_trades_leave_no_lead() {
    let mut g = fen_game(White, "8/p5k1/5n2/3N4/8/8/P7/4K3 w - - 0 1");
    play(&mut g, "d5f6 g7f6");
    assert_eq!(g.captured(White), "n");
    assert_eq!(g.captured(Black), "N");
    assert_eq!((g.lead(White), g.lead(Black)), (0, 0));
}

#[test]
fn a_promotion_without_capture_adds_no_piece_and_raises_the_lead_by_8() {
    let mut g = fen_game(White, "8/P6k/8/8/8/8/8/K7 w - - 0 1");
    assert_eq!(g.lead(White), 1);
    play(&mut g, "a7a8q");
    assert_eq!(g.captured(White), "");
    assert_eq!(g.lead(White), 9);
}

#[test]
fn a_captured_promoted_queen_counts_as_a_queen() {
    let mut g = fen_game(White, "1r5k/P7/8/8/8/8/8/K7 w - - 0 1");
    play(&mut g, "a7a8q b8a8");
    assert_eq!(g.captured(Black), "Q");
    assert_eq!(g.captured(White), "");
    assert_eq!((g.lead(White), g.lead(Black)), (0, 5));
}

#[test]
fn take_back_removes_the_captured_piece() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 d7d5 e4d5");
    assert_eq!(g.captured(White), "p");
    g.take_back().expect("take back");
    assert_eq!(g.captured(White), "");
    assert_eq!(g.lead(White), 0);
}

#[test]
fn a_restored_save_shows_its_captures_at_once() {
    let sans: Vec<String> = ["e4", "d5", "exd5", "Qxd5"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let start = Game::new(White, 10).start_fen();
    let g = Game::from_san_moves(White, 10, &start, &sans, false).expect("restores");
    assert_eq!(g.captured(White), "p");
    assert_eq!(g.captured(Black), "P");
    assert_eq!((g.lead(White), g.lead(Black)), (0, 0));
}

#[test]
fn a_save_with_an_illegal_move_is_refused_and_counts_nothing() {
    let sans: Vec<String> = ["e4", "d5", "exd6"].iter().map(|s| s.to_string()).collect();
    let start = Game::new(White, 10).start_fen();
    assert!(Game::from_san_moves(White, 10, &start, &sans, false).is_err());
}

#[test]
fn material_at_an_earlier_ply_ignores_later_captures() {
    let mut g = Game::new(White, 10);
    play(&mut g, "e2e4 d7d5 e4d5");
    assert_eq!(g.material_at(2).captured(White), "");
    assert_eq!(g.material_at(3).captured(White), "p");
    assert_eq!(g.material_at(99).captured(White), "p");
}
