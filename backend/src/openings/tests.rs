use super::*;
use serde_json::json;

fn idea() -> String {
    "a".repeat(MIN_IDEA_CHARS)
}

fn entry(id: &str, side: &str, name: &str, eco: &str, san: &[&str], idea: &str) -> Value {
    json!({
        "id": id,
        "side": side,
        "name": name,
        "eco": eco,
        "san": san,
        "idea": idea,
    })
}

/// A valid entry: a short open game, a good idea text of the fewest allowed characters.
fn good(id: &str, side: &str) -> Value {
    entry(
        id,
        side,
        &format!("Test {id} {side}"),
        "C20",
        &["e4", "e5"],
        &idea(),
    )
}

fn parse_two(a: Value, b: Value) -> (Vec<Opening>, Vec<String>) {
    parse(&format!("[{a}, {b}]"))
}

fn square(name: &str) -> shakmaty::Square {
    name.parse().expect("a square name in a test")
}

// ---- the real file (design decision 4; tasks 1.2 and 1.3) ----

#[test]
fn the_real_file_is_valid() {
    let (openings, errors) = compiled();
    assert!(errors.is_empty(), "the file has errors: {errors:?}");
    assert_eq!(openings.len(), 24);
    assert_eq!(
        openings.iter().filter(|o| o.side == Side::White).count(),
        12,
        "12 openings for White"
    );
    assert_eq!(
        openings.iter().filter(|o| o.side == Side::Black).count(),
        12,
        "12 openings for Black"
    );
    let ids: Vec<&str> = openings.iter().map(|o| o.id.as_str()).collect();
    assert_eq!(
        ids,
        [
            "italian-game",
            "ruy-lopez",
            "scotch-game",
            "vienna-game",
            "kings-gambit",
            "bishops-opening",
            "queens-gambit",
            "london-system",
            "catalan-opening",
            "english-opening",
            "reti-opening",
            "four-knights-game",
            "sicilian-najdorf",
            "sicilian-dragon",
            "french-defense",
            "caro-kann-defense",
            "scandinavian-defense",
            "pirc-defense",
            "alekhine-defense",
            "petrovs-defense",
            "queens-gambit-declined",
            "slav-defense",
            "kings-indian-defense",
            "nimzo-indian-defense",
        ],
        "the chosen openings, for White first"
    );
}

// ---- a broken entry is rejected, each kind with its own message ----

#[test]
fn an_illegal_move_is_rejected() {
    let (openings, errors) = parse_two(
        good("a", "white"),
        entry("b", "white", "Test b", "C20", &["e4", "e5", "O-O"], &idea()),
    );
    assert_eq!(openings.len(), 1, "the good entry stays");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("not legal"), "{}", errors[0]);
}

#[test]
fn a_move_that_is_not_san_is_rejected() {
    let (openings, errors) = parse_two(
        good("a", "white"),
        entry("b", "white", "Test b", "C20", &["e4", "Z9"], &idea()),
    );
    assert_eq!(openings.len(), 1);
    assert!(errors[0].contains("not SAN"), "{}", errors[0]);
}

#[test]
fn a_duplicate_id_is_left_out() {
    let (openings, errors) = parse_two(good("a", "white"), good("a", "black"));
    assert_eq!(openings.len(), 1, "the first entry stays");
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("used twice"), "{}", errors[0]);
}

#[test]
fn a_duplicate_name_is_left_out() {
    let (openings, errors) = parse_two(
        good("a", "white"),
        entry("b", "black", "Test a white", "C20", &["e4", "e5"], &idea()),
    );
    assert_eq!(openings.len(), 1);
    assert!(errors[0].contains("used twice"), "{}", errors[0]);
}

#[test]
fn a_bad_eco_is_rejected() {
    for eco in ["Z99", "F00", "A1", "A123", ""] {
        let (openings, errors) = parse(&format!(
            "[{}]",
            entry("a", "white", "Test", eco, &["e4"], &idea())
        ));
        assert!(openings.is_empty(), "ECO {eco}");
        assert_eq!(errors.len(), 1, "ECO {eco}");
        assert!(errors[0].contains("ECO"), "{}", errors[0]);
    }
}

#[test]
fn a_bad_side_is_rejected() {
    let (openings, errors) = parse_two(
        good("a", "white"),
        entry("b", "green", "Test b", "C20", &["e4", "e5"], &idea()),
    );
    assert_eq!(openings.len(), 1, "the good entry stays");
    assert!(errors[0].contains("side"), "{}", errors[0]);
}

#[test]
fn a_bad_id_is_rejected() {
    for id in ["", "Has Space", "Upper", "ünicode", "a_b"] {
        let (openings, errors) = parse(&format!(
            "[{}]",
            entry(id, "white", "Test", "C20", &["e4"], &idea())
        ));
        assert!(openings.is_empty(), "id {id:?}");
        assert_eq!(errors.len(), 1, "id {id:?}");
        assert!(errors[0].contains("id"), "{}", errors[0]);
    }
}

#[test]
fn a_bad_name_is_rejected() {
    for name in ["", &"x".repeat(MAX_NAME_CHARS + 1), "Test\nName"] {
        let (openings, errors) = parse(&format!(
            "[{}]",
            entry("a", "white", name, "C20", &["e4"], &idea())
        ));
        assert!(openings.is_empty(), "name {name:?}");
        assert_eq!(errors.len(), 1, "name {name:?}");
        assert!(errors[0].contains("name"), "{}", errors[0]);
    }
}

#[test]
fn an_idea_out_of_range_is_rejected() {
    for chars in [MIN_IDEA_CHARS - 1, MAX_IDEA_CHARS + 1] {
        let (openings, errors) = parse(&format!(
            "[{}]",
            entry("a", "white", "Test", "C20", &["e4"], &"a".repeat(chars))
        ));
        assert!(openings.is_empty(), "{chars} characters");
        assert_eq!(errors.len(), 1, "{chars} characters");
        assert!(errors[0].contains("idea"), "{}", errors[0]);
    }
}

#[test]
fn an_idea_with_an_address_or_a_sign_or_a_line_break_is_rejected() {
    for bad in [
        "x".repeat(MIN_IDEA_CHARS - 5) + " http://example.org",
        "x".repeat(MIN_IDEA_CHARS - 1) + "\u{a9}",
        "x".repeat(MIN_IDEA_CHARS - 1) + "\n",
    ] {
        let (openings, errors) = parse(&format!(
            "[{}]",
            entry("a", "white", "Test", "C20", &["e4"], &bad)
        ));
        assert!(openings.is_empty(), "{bad:?}");
        assert_eq!(errors.len(), 1, "{bad:?}");
        assert!(errors[0].contains("idea"), "{}", errors[0]);
    }
}

#[test]
fn a_line_of_25_half_moves_is_rejected() {
    let san: Vec<String> = vec!["e4".to_string(); MAX_PLIES + 1];
    let (openings, errors) = parse(&format!(
        "[{}]",
        json!({
            "id": "a", "side": "white", "name": "Test", "eco": "C20",
            "san": san, "idea": idea(),
        })
    ));
    assert!(openings.is_empty());
    assert!(errors[0].contains("half-moves"), "{}", errors[0]);
}

#[test]
fn an_empty_line_is_rejected() {
    let (openings, errors) = parse(&format!(
        "[{}]",
        entry("a", "white", "Test", "C20", &[], &idea())
    ));
    assert!(openings.is_empty());
    assert!(errors[0].contains("half-moves"), "{}", errors[0]);
}

#[test]
fn more_than_fourteen_per_side_are_left_out() {
    let values: Vec<Value> = (0..=MAX_PER_SIDE)
        .map(|i| good(&format!("e{i}"), "white"))
        .collect();
    let (openings, errors) = parse(&Value::Array(values).to_string());
    assert_eq!(openings.len(), MAX_PER_SIDE);
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("left out"), "{}", errors[0]);
}

// ---- the data file is damaged ----

#[test]
fn text_that_is_not_json_gives_no_entries() {
    let (openings, errors) = parse("not json at all");
    assert!(openings.is_empty());
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("not a JSON array"), "{}", errors[0]);
}

#[test]
fn json_of_the_wrong_shape_gives_no_entries() {
    for text in [r#"{"openings": []}"#, r#""a string""#, "42", ""] {
        let (openings, errors) = parse(text);
        assert!(openings.is_empty(), "{text}");
        assert_eq!(errors.len(), 1, "{text}");
    }
}

#[test]
fn an_entry_of_the_wrong_shape_is_left_out() {
    let (openings, errors) = parse(r#"[{"id": 5, "side": "white"}]"#);
    assert!(openings.is_empty());
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("not an object"), "{}", errors[0]);
}

#[test]
fn an_entry_with_an_unknown_field_is_left_out() {
    let (openings, errors) = parse_two(
        good("a", "white"),
        json!({
            "id": "b", "side": "black", "name": "Test b", "eco": "C20",
            "san": ["e4", "e5"], "idea": idea(), "extra": 1,
        }),
    );
    assert_eq!(openings.len(), 1, "the good entry stays");
    assert_eq!(errors.len(), 1);
}

// ---- positions (task 1.4) ----

/// The position after each ply of the Italian Game, with the mark of the move played.
const ITALIAN: [(&str, Option<(&str, &str)>); 6] = [
    (
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        None,
    ),
    (
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
        Some(("e2", "e4")),
    ),
    (
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
        Some(("e7", "e5")),
    ),
    (
        "rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
        Some(("g1", "f3")),
    ),
    (
        "r1bqkbnr/pppp1ppp/2n5/4p3/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 2 3",
        Some(("b8", "c6")),
    ),
    (
        "r1bqkbnr/pppp1ppp/2n5/4p3/2B1P3/5N2/PPPP1PPP/RNBQK2R b KQkq - 3 3",
        Some(("f1", "c4")),
    ),
];

/// The position after each ply of the Najdorf Variation: the line has a capture (cxd4).
const NAJDORF: [(&str, Option<(&str, &str)>); 11] = [
    (
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1",
        None,
    ),
    (
        "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1",
        Some(("e2", "e4")),
    ),
    (
        "rnbqkbnr/pp1ppppp/8/2p5/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
        Some(("c7", "c5")),
    ),
    (
        "rnbqkbnr/pp1ppppp/8/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R b KQkq - 1 2",
        Some(("g1", "f3")),
    ),
    (
        "rnbqkbnr/pp2pppp/3p4/2p5/4P3/5N2/PPPP1PPP/RNBQKB1R w KQkq - 0 3",
        Some(("d7", "d6")),
    ),
    (
        "rnbqkbnr/pp2pppp/3p4/2p5/3PP3/5N2/PPP2PPP/RNBQKB1R b KQkq - 0 3",
        Some(("d2", "d4")),
    ),
    (
        "rnbqkbnr/pp2pppp/3p4/8/3pP3/5N2/PPP2PPP/RNBQKB1R w KQkq - 0 4",
        Some(("c5", "d4")),
    ),
    (
        "rnbqkbnr/pp2pppp/3p4/8/3NP3/8/PPP2PPP/RNBQKB1R b KQkq - 0 4",
        Some(("f3", "d4")),
    ),
    (
        "rnbqkb1r/pp2pppp/3p1n2/8/3NP3/8/PPP2PPP/RNBQKB1R w KQkq - 1 5",
        Some(("g8", "f6")),
    ),
    (
        "rnbqkb1r/pp2pppp/3p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R b KQkq - 2 5",
        Some(("b1", "c3")),
    ),
    (
        "rnbqkb1r/1p2pppp/p2p1n2/8/3NP3/2N5/PPP2PPP/R1BQKB1R w KQkq - 0 6",
        Some(("a7", "a6")),
    ),
];

fn opening(id: &str) -> Opening {
    compiled()
        .0
        .into_iter()
        .find(|o| o.id == id)
        .expect("the entry is in the real file")
}

fn check_steps(id: &str, expected: &[(&str, Option<(&str, &str)>)]) {
    let o = opening(id);
    assert_eq!(o.san.len(), expected.len() - 1, "the line of {id}");
    for (ply, (fen, mark)) in expected.iter().enumerate() {
        let step = o.step(ply).expect("ply in range");
        assert_eq!(&step.fen, fen, "the FEN of {id} at ply {ply}");
        assert_eq!(
            step.mark,
            mark.map(|(from, to)| (square(from), square(to))),
            "the mark of {id} at ply {ply}"
        );
    }
    assert!(o.step(expected.len()).is_none(), "beyond the line");
}

#[test]
fn the_steps_of_the_italian_game_are_the_expected_positions() {
    check_steps("italian-game", &ITALIAN);
}

#[test]
fn the_steps_of_the_najdorf_are_the_expected_positions() {
    check_steps("sicilian-najdorf", &NAJDORF);
}

#[test]
fn the_step_at_ply_zero_is_the_start_position_with_no_mark() {
    let step = opening("italian-game").step(0).expect("ply 0");
    assert_eq!(
        step.fen,
        "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1"
    );
    assert_eq!(step.mark, None);
}

#[test]
fn a_step_beyond_the_line_is_nothing() {
    let o = opening("english-opening");
    assert!(o.step(1).is_some(), "the one move of the line");
    assert!(o.step(2).is_none(), "beyond the line");
}

#[test]
fn out_of_range_step_values_are_clamped() {
    assert_eq!(clamp_ply(-3, 10), 0);
    assert_eq!(clamp_ply(0, 10), 0);
    assert_eq!(clamp_ply(4, 10), 4);
    assert_eq!(clamp_ply(10, 10), 10);
    assert_eq!(clamp_ply(11, 10), 10);
    assert_eq!(clamp_ply(i64::MIN, 10), 0);
    assert_eq!(clamp_ply(i64::MAX, 10), 10);
}
