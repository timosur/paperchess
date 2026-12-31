use super::*;

const SAMPLE: &str = include_str!("../../../tests/fixtures/puzzles/db-sample.csv");

fn sample_rows() -> Vec<Vec<String>> {
    SAMPLE
        .lines()
        .skip(1)
        .map(|l| l.split(',').map(str::to_string).collect())
        .collect()
}

fn moves(s: &str) -> Vec<String> {
    s.split_whitespace().map(str::to_string).collect()
}

fn puzzle(fen: &str, solution: &str) -> Puzzle {
    Puzzle {
        id: "abc123".into(),
        start_fen: fen.into(),
        solution: moves(solution),
        rating: 1200,
        themes: vec![Theme::Fork],
    }
}

#[test]
fn the_fen_of_a_database_row_is_before_the_opponents_first_move() {
    let rows = sample_rows();
    assert_eq!(rows.len(), 10);
    for r in rows {
        let m = moves(&r[2]);
        assert_eq!(m.len() % 2, 0, "{}: an even move count", r[0]);
        let pos = start_position(&r[1]).expect("legal FEN");
        let first = resolve(&pos, &m[0]).expect("the opponent's move is legal in the FEN");
        let after = pos.play(first).unwrap();
        assert!(
            resolve(&after, &m[1]).is_some(),
            "{}: the user's first move is legal after the opponent's",
            r[0]
        );
    }
}

#[test]
fn every_database_sample_row_becomes_a_valid_puzzle_in_normal_form() {
    for r in sample_rows() {
        let m = moves(&r[2]);
        let p = Puzzle::from_db_moves(r[0].clone(), &r[1], &m, r[3].parse().unwrap(), vec![])
            .unwrap_or_else(|e| panic!("{}: {e}", r[0]));
        assert_eq!(p.solution, m[1..].to_vec());
        assert!(p.validate().is_ok());
        assert!(p.start().is_some());
    }
}

#[test]
fn a_puzzle_whose_move_is_not_legal_fails_validation_and_start() {
    let rows = sample_rows();
    let bad = Puzzle::from_db_moves("x1".into(), &rows[0][1], &moves("a1a8 e6e7"), 1000, vec![]);
    assert!(bad.is_err());
    let p = puzzle("4k3/8/8/8/8/8/8/4K3 w - - 0 1", "e1e5");
    assert!(p.validate().is_err());
    assert!(p.start().is_some(), "the start position itself is legal");
    assert!(puzzle("not a fen", "e1e2").start().is_none());
}

#[test]
fn hostile_puzzles_are_refused_without_panic() {
    let ok = "4k3/8/8/8/8/8/8/4K3 w - - 0 1";
    let long: Vec<String> = (0..61)
        .map(|i| if i % 2 == 0 { "e1e2" } else { "e2e1" }.to_string())
        .collect();
    let mut cases = vec![
        Puzzle {
            id: "".into(),
            ..puzzle(ok, "e1e2")
        },
        Puzzle {
            id: "a b".into(),
            ..puzzle(ok, "e1e2")
        },
        Puzzle {
            id: "abcdefghijklm".into(),
            ..puzzle(ok, "e1e2")
        },
        Puzzle {
            rating: 4001,
            ..puzzle(ok, "e1e2")
        },
        Puzzle {
            rating: 65535,
            ..puzzle(ok, "e1e2")
        },
        puzzle("not a fen", "e1e2"),
        puzzle("", "e1e2"),
        puzzle("8/8/8/8/8/8/8/8 w - - 0 1", "e1e2"),
        puzzle(ok, ""),
        puzzle(ok, "e1e9"),
        puzzle(ok, "e1e2q"),
        puzzle(ok, "\u{0}\u{0}\u{0}\u{0}"),
    ];
    cases.push(Puzzle {
        solution: long,
        ..puzzle(ok, "e1e2")
    });
    for (i, p) in cases.iter().enumerate() {
        assert!(p.validate().is_err(), "case {i} must be refused");
    }
    assert!(puzzle(ok, "e1e2").validate().is_ok());
}

#[test]
fn castling_is_accepted_in_both_notations_and_promotion_needs_its_piece() {
    let castle = "r3k2r/8/8/8/8/8/8/R3K2R w KQkq - 0 1";
    assert!(puzzle(castle, "e1g1").validate().is_ok());
    assert!(puzzle(castle, "e1h1").validate().is_ok());
    assert!(puzzle(castle, "e1c1").validate().is_ok());
    assert!(puzzle(castle, "e1a1").validate().is_ok());
    let promo = "8/P6k/8/8/8/8/8/4K3 w - - 0 1";
    assert!(puzzle(promo, "a7a8q").validate().is_ok());
    assert!(puzzle(promo, "a7a8n").validate().is_ok());
    assert!(puzzle(promo, "a7a8").validate().is_err());
    assert!(puzzle(promo, "a7a8k").validate().is_err());
}

#[test]
fn strict_move_shape_accepts_only_uci() {
    for good in ["e2e4", "e7e8q", "a1h8", "b7b8n"] {
        assert!(parse_move_strict(good).is_some(), "{good}");
    }
    for bad in [
        "", "e2", "e2e9", "e0e4", "E2E4", "e2e4x", "e7e8k", "e2e4qq", "e2 e4", "é2e4",
    ] {
        assert!(parse_move_strict(bad).is_none(), "{bad}");
    }
    assert!(parse_square("e4").is_some());
    assert!(parse_square("e9").is_none());
    assert!(parse_square("E4").is_none());
}

#[test]
fn only_whitelisted_themes_have_codes() {
    for t in Theme::ALL_LIST {
        assert_eq!(Theme::from_code(t.as_str()), Some(t));
    }
    assert_eq!(Theme::from_code("crushing"), None);
    assert_eq!(Theme::from_code(""), None);
    assert_eq!(Theme::ALL_LIST.len(), 8);
}
