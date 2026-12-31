//! Tests of the PGN writer (spec `export`: *A game is also exported as PGN*).

use super::*;
use crate::export::testdata::sample_game;
use crate::export::Outcome;
use shakmaty::san::San;
use shakmaty::{CastlingMode, EnPassantMode};

/// Replay a PGN's movetext with the chess library; the final FEN.
fn replay(pgn: &str, start: Option<&str>) -> String {
    let mut pos: shakmaty::Chess = match start {
        Some(f) => f
            .parse::<Fen>()
            .unwrap()
            .into_position(CastlingMode::Standard)
            .unwrap(),
        None => shakmaty::Chess::default(),
    };
    let movetext = pgn
        .split("\n\n")
        .nth(1)
        .expect("tags, blank line, movetext");
    for token in movetext.split_whitespace() {
        if token.ends_with('.') || matches!(token, "1-0" | "0-1" | "1/2-1/2" | "*") {
            continue;
        }
        let san: San = token.parse().unwrap_or_else(|_| panic!("SAN {token}"));
        let mv = san
            .to_move(&pos)
            .unwrap_or_else(|_| panic!("legal {token}"));
        pos.play_unchecked(mv);
    }
    Fen::from_position(&pos, EnPassantMode::Legal).to_string()
}

#[test]
fn a_pgn_of_a_game_replays_to_the_same_position() {
    let (mut game, fen) = sample_game(41, None);
    game.outcome = Outcome::BlackWins;
    let pgn = build(&game).unwrap();
    assert!(pgn.contains("[Result \"0-1\"]\n"));
    assert!(pgn.contains("\n\n1. "), "movetext starts with 1.: {pgn}");
    assert!(pgn.trim_end().ends_with("0-1"));
    assert!(pgn.is_ascii());
    assert_eq!(replay(&pgn, None), fen);
}

#[test]
fn the_seven_tags_come_first_in_order() {
    let (game, _) = sample_game(2, None);
    let pgn = build(&game).unwrap();
    let tags: Vec<&str> = pgn.lines().take_while(|l| l.starts_with('[')).collect();
    let names: Vec<&str> = tags
        .iter()
        .map(|t| t[1..].split(' ').next().unwrap())
        .collect();
    assert_eq!(
        names,
        ["Event", "Site", "Date", "Round", "White", "Black", "Result"]
    );
    assert!(pgn.contains("[Date \"2026.12.30\"]"));
    assert!(pgn.contains("[White \"You\"]\n[Black \"Stockfish (Normal)\"]"));
    assert!(!pgn.contains("FEN") && !pgn.contains("SetUp") && !pgn.contains("Termination"));
}

#[test]
fn no_movetext_line_is_longer_than_80_characters() {
    let (game, _) = sample_game(200, None);
    let pgn = build(&game).unwrap();
    let movetext = pgn.split("\n\n").nth(1).unwrap();
    assert!(movetext.lines().count() > 3);
    for line in movetext.lines() {
        assert!(line.len() <= WRAP, "{line:?}");
    }
}

#[test]
fn a_game_in_progress_ends_with_a_star() {
    let (game, _) = sample_game(5, None);
    let pgn = build(&game).unwrap();
    assert!(pgn.contains("[Result \"*\"]"));
    assert!(pgn.trim_end().ends_with(" *"));
}

#[test]
fn a_start_position_that_is_not_standard_gets_setup_and_fen() {
    // Black to move, move 12.
    let start = "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 2 12";
    let (mut game, fen) = sample_game(7, Some(start));
    game.termination = Some("Resignation".into());
    let pgn = build(&game).unwrap();
    assert!(pgn.contains(&format!("[SetUp \"1\"]\n[FEN \"{start}\"]\n")));
    assert!(pgn.contains("[Termination \"Resignation\"]"));
    assert!(pgn.contains("\n\n12... "), "{pgn}");
    assert!(pgn.contains(" 13. "));
    assert_eq!(replay(&pgn, Some(start)), fen);
}

#[test]
fn a_start_position_that_is_not_a_fen_is_refused() {
    let (mut game, _) = sample_game(2, None);
    game.start_fen = Some("not a fen".into());
    assert_eq!(build(&game), Err(Error::BadStart));
}

#[test]
fn a_name_with_quotes_or_backslashes_or_non_ascii_keeps_the_tag_shape() {
    let (mut game, _) = sample_game(2, None);
    game.white = "Ann \"The\\Pawn\" Müller\n[Result \"1-0\"]".into();
    let pgn = build(&game).unwrap();
    assert!(pgn.is_ascii());
    let white = pgn.lines().find(|l| l.starts_with("[White")).unwrap();
    assert_eq!(white, "[White \"Ann  The Pawn  M?ller [Result  1-0 ]\"]");
    assert_eq!(
        pgn.matches("[Result").count(),
        2,
        "one real tag, one inside the name"
    );
    assert_eq!(pgn.lines().filter(|l| l.starts_with("[Result")).count(), 1);
}

#[test]
fn odd_characters_in_a_move_are_dropped_not_written() {
    let (mut game, _) = sample_game(0, None);
    game.sans = vec!["e4\n[x]".into(), "e5 ".into()];
    let pgn = build(&game).unwrap();
    assert!(pgn.ends_with("1. e4x e5 *\n"), "{pgn}");
}
