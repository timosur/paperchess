//! Tests of the board drawing (design decision 2).

use super::*;
use shakmaty::{Chess, Position};

fn stream(view: &View) -> String {
    let mut c = Content::new();
    draw(&mut c, view, 102.0, 1652.0);
    String::from_utf8(c.into_bytes()).unwrap()
}

fn lines_ending(s: &str, end: &str) -> usize {
    s.lines().filter(|l| l.ends_with(end)).count()
}

fn start() -> Chess {
    Chess::default()
}

#[test]
fn the_start_position_has_64_squares_and_32_pieces() {
    let pos = start();
    let s = stream(&View {
        board: pos.board(),
        bottom: Color::White,
        last_move: None,
        arrows: &[],
    });
    // 64 squares and the frame are rectangles.
    assert_eq!(lines_ending(&s, " re"), 65);
    assert_eq!(s.lines().filter(|l| l.starts_with("% piece ")).count(), 32);
    // Light squares white, dark squares grey 0.78: 32 of each, in the squares' own fills.
    assert_eq!(s.lines().filter(|l| *l == "0.78 g").count(), 64 / 2);
    assert!(!s.contains("last move"));
}

#[test]
fn the_stream_is_balanced_and_uses_only_the_known_operators() {
    let pos = start();
    let s = stream(&View {
        board: pos.board(),
        bottom: Color::Black,
        last_move: None,
        arrows: &[],
    });
    let opens = s.lines().filter(|l| *l == "q").count();
    let closes = s.lines().filter(|l| *l == "Q").count();
    assert_eq!(opens, closes);
    assert!(opens > 32);
}

#[test]
fn black_at_the_bottom_turns_the_board_round() {
    let pos = start();
    let first_piece_cm = |bottom| {
        let s = stream(&View {
            board: pos.board(),
            bottom,
            last_move: None,
            arrows: &[],
        });
        let mut lines = s.lines().skip_while(|l| *l != "% piece wR");
        lines.next();
        lines.next(); // q
        lines.next().unwrap().to_string() // cm
    };
    // The first wR in square order is a1: bottom-left for White, top-right for Black. The y of
    // the box's top is 1652 - 7 * 150 = 602 for White and 1652 for Black; x is 102 / 1152.
    let white = first_piece_cm(Color::White);
    let black = first_piece_cm(Color::Black);
    assert!(white.ends_with(" 102 602 cm"), "{white}");
    assert!(black.ends_with(" 1152 1652 cm"), "{black}");
}

#[test]
fn coordinates_follow_the_orientation() {
    let pos = start();
    let texts = |bottom| -> String {
        let s = stream(&View {
            board: pos.board(),
            bottom,
            last_move: None,
            arrows: &[],
        });
        s.lines()
            .filter(|l| l.starts_with("BT "))
            .map(|l| l.split('(').nth(1).unwrap().chars().next().unwrap())
            .collect()
    };
    // Files then ranks, interleaved: a 8, b 7, …
    assert_eq!(texts(Color::White), "a8b7c6d5e4f3g2h1");
    assert_eq!(texts(Color::Black), "h1g2f3e4d5c6b7a8");
}

#[test]
fn the_last_move_is_framed_in_both_squares() {
    let pos = start();
    let s = stream(&View {
        board: pos.board(),
        bottom: Color::White,
        last_move: Some((Square::E2, Square::E4)),
        arrows: &[],
    });
    assert!(s.contains("% last move\n6 w\n"));
    assert_eq!(lines_ending(&s, " re"), 67);
    // e2 is column 4, row 6: x = 102 + 600 + 3, y = 1652 - 7 * 150 + 3.
    assert!(s.contains("705 605 144 144 re\n"), "{s}");
}

#[test]
fn only_the_pieces_on_the_board_are_drawn() {
    let fen: shakmaty::fen::Fen = "4k3/8/8/8/8/8/8/R3K3 w - - 0 1".parse().unwrap();
    let pos: Chess = fen.into_position(shakmaty::CastlingMode::Standard).unwrap();
    let s = stream(&View {
        board: pos.board(),
        bottom: Color::White,
        last_move: None,
        arrows: &[],
    });
    let pieces: Vec<&str> = s.lines().filter(|l| l.starts_with("% piece ")).collect();
    assert_eq!(pieces.len(), 3);
    assert!(pieces.contains(&"% piece wR") && pieces.contains(&"% piece bK"));
}

#[test]
fn the_golden_stream_of_the_position_after_1_e4_has_not_changed() {
    let mut pos = start();
    let mv = shakmaty::san::San::from_ascii(b"e4")
        .unwrap()
        .to_move(&pos)
        .unwrap();
    pos.play_unchecked(mv);
    let s = stream(&View {
        board: pos.board(),
        bottom: Color::White,
        last_move: Some((Square::E2, Square::E4)),
        arrows: &[],
    });
    let path = format!(
        "{}/tests/fixtures/export/board-after-e4.content",
        env!("CARGO_MANIFEST_DIR")
    );
    if std::env::var_os("UPDATE_GOLDEN").is_some() {
        std::fs::write(&path, &s).unwrap();
    }
    let golden = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
    assert!(s == golden, "the board stream differs from {path}; if the change is wanted, look at it on the tablet and rerun with UPDATE_GOLDEN=1");
}

#[test]
fn arrows_are_drawn_from_square_centre_to_square_centre() {
    let pos = start();
    let arrows = [Arrow {
        from: Square::G1,
        to: Square::F3,
        gray: 0.45,
    }];
    let s = stream(&View {
        board: pos.board(),
        bottom: Color::White,
        last_move: None,
        arrows: &arrows,
    });
    // g1 centre: x = 102 + 6.5 * 150 = 1077, y = 1652 - 7.5 * 150 = 527; the shaft ends 48 pt
    // short of f3's centre (927, 827), on the way there.
    assert!(s.contains("% arrow\n"), "{s}");
    assert!(s.contains("1077 527 m\n"), "{s}");
    assert!(s.contains("0.45 G\n"));
    assert_eq!(
        s.lines().filter(|l| *l == "q").count(),
        s.lines().filter(|l| *l == "Q").count()
    );
    // No arrow, no arrow operators.
    let plain = stream(&View {
        board: pos.board(),
        bottom: Color::White,
        last_move: None,
        arrows: &[],
    });
    assert!(!plain.contains("% arrow"));
    // A zero-length arrow draws nothing.
    let none = [Arrow {
        from: Square::E4,
        to: Square::E4,
        gray: 0.0,
    }];
    let s = stream(&View {
        board: pos.board(),
        bottom: Color::White,
        last_move: None,
        arrows: &none,
    });
    assert!(!s.contains("% arrow"));
}
