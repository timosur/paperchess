use super::*;

const SAMPLE: &str = include_str!("../../../tests/fixtures/puzzles/db-sample.csv");

fn row(id: &str, rating: u16, themes: &str) -> Row {
    Row {
        id: id.into(),
        // after d4 d5 a pawn move for black: any legal pair from the start position
        fen: format!(
            "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 {}",
            id.len()
        ),
        moves: vec!["e2e4".into(), "e7e5".into()],
        rating,
        deviation: 80,
        popularity: 95,
        plays: 5000,
        themes: themes.split(' ').map(str::to_string).collect(),
    }
}

fn csv_rows() -> Vec<Row> {
    SAMPLE
        .lines()
        .skip(1)
        .map(|l| {
            let f: Vec<&str> = l.split(',').collect();
            Row {
                id: f[0].into(),
                fen: f[1].into(),
                moves: f[2].split(' ').map(str::to_string).collect(),
                rating: f[3].parse().unwrap(),
                deviation: f[4].parse().unwrap(),
                popularity: f[5].parse().unwrap(),
                plays: f[6].parse().unwrap(),
                themes: f[7].split(' ').map(str::to_string).collect(),
            }
        })
        .collect()
}

#[test]
fn filters_drop_unpopular_rarely_played_uncertain_odd_or_off_theme_rows() {
    let good = row("a", 1000, "fork");
    assert!(good.passes_filters());
    let mut r = good.clone();
    r.popularity = 89;
    assert!(!r.passes_filters());
    let mut r = good.clone();
    r.plays = 1999;
    assert!(!r.passes_filters());
    let mut r = good.clone();
    r.deviation = 91;
    assert!(!r.passes_filters());
    let mut r = good.clone();
    r.moves.push("a2a3".into());
    assert!(!r.passes_filters());
    let mut r = good.clone();
    r.moves = vec![];
    assert!(!r.passes_filters());
    assert!(!row("a", 1000, "crushing long").passes_filters());
    assert!(!row("a", 599, "fork").passes_filters());
    assert!(!row("a", 2600, "fork").passes_filters());
    assert!(row("a", 2599, "fork").passes_filters());
}

#[test]
fn a_puzzle_that_cannot_be_built_is_dropped_and_counted() {
    let mut bad = row("bad", 1000, "fork");
    bad.moves = vec!["e2e5".into(), "e7e5".into()];
    let built = build(vec![bad, row("good", 1000, "fork")]);
    assert_eq!(built.rows.len(), 1);
    assert_eq!(built.rows[0].id, "good");
    assert_eq!(built.dropped_invalid, 1);
}

#[test]
fn one_puzzle_per_fen() {
    let mut a = row("a", 1000, "fork");
    let mut b = row("b", 1000, "fork");
    a.fen = b.fen.clone();
    b.fen = a.fen.clone();
    let built = build(vec![a, b]);
    assert_eq!(built.rows.len(), 1);
    assert_eq!(built.dropped_duplicate_fen, 1);
}

#[test]
fn the_same_input_gives_the_same_output_in_any_order() {
    let rows = csv_rows();
    let mut rev = rows.clone();
    rev.reverse();
    let ids = |b: Built| b.rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>();
    let first = ids(build(rows));
    assert_eq!(first, ids(build(rev)));
    let mut sorted = first.clone();
    sorted.sort();
    assert_eq!(first, sorted);
}

#[test]
fn the_sample_rows_build_and_keep_whitelist_themes_only() {
    let built = build(csv_rows());
    assert!(!built.rows.is_empty());
    assert!(!built.ok(), "ten rows cannot fill every bucket");
    for t in built.per_theme.keys() {
        assert!(crate::puzzle::model::Theme::from_code(t).is_some());
    }
}

#[test]
fn a_bucket_is_filled_to_the_quota_and_no_further() {
    let rows: Vec<Row> = (0..QUOTA + 50)
        .map(|i| {
            let mut r = row(&format!("p{i:04}"), 1000, "fork");
            // a distinct FEN each: the halfmove clock
            r.fen = format!("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - {i} 1");
            r
        })
        .collect();
    let built = build(rows);
    assert_eq!(built.per_bucket[2], QUOTA);
    assert_eq!(built.rows.len(), QUOTA);
}

#[test]
fn the_quota_is_shared_round_robin_over_the_themes() {
    let mut rows = Vec::new();
    for i in 0..QUOTA + 20 {
        let mut r = row(&format!("a{i:04}"), 1000, "fork");
        r.fen = format!("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - {i} 1");
        rows.push(r);
    }
    for i in 0..40 {
        let mut r = row(&format!("z{i:04}"), 1000, "pin");
        r.fen = format!("rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - {i} 2");
        rows.push(r);
    }
    let built = build(rows);
    assert_eq!(built.per_theme.get("pin"), Some(&40));
}
