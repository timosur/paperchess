use super::*;

const GOOD_ROW: &str = "00abc\t4k3/8/8/8/8/8/4p3/4K3 w - - 0 1\te1e2 e8e7\t900\tendgame fork";

fn file(rows: &[&str]) -> Vec<u8> {
    let mut s = format!("#paperchess-puzzles 1 {} 2026-12-30\n", rows.len());
    for r in rows {
        s.push_str(r);
        s.push('\n');
    }
    s.into_bytes()
}

#[test]
fn a_good_file_loads_with_header_date_and_rows() {
    let b = Bundled::from_bytes(&file(&[GOOD_ROW])).unwrap();
    assert_eq!(b.rows.len(), 1);
    assert_eq!(b.date, "2026-12-30");
    assert_eq!(b.skipped, 0);
    assert_eq!(b.rows[0].moves, ["e1e2", "e8e7"]);
}

#[test]
fn a_damaged_line_is_skipped_and_counted() {
    let mut rows = vec![GOOD_ROW; 40];
    rows.push("garbage line");
    let b = Bundled::from_bytes(&file(&rows)).unwrap();
    assert_eq!(b.rows.len(), 40);
    assert_eq!(b.skipped, 1);
}

#[test]
fn more_than_one_bad_line_in_twenty_makes_the_file_unavailable() {
    let mut rows = vec![GOOD_ROW; 10];
    rows.extend(["bad"; 5]);
    assert_eq!(
        Bundled::from_bytes(&file(&rows)).unwrap_err(),
        LoadError::TooManyBadLines
    );
}

#[test]
fn hostile_lines_are_skipped_without_panic() {
    let long_line = format!("a\tb\t{}\t1\tfork", "e2e4 ".repeat(100));
    let hostile = [
        "x\t8/8/8/8/8/8/8/8 w - - 0 1\te2e9 e7e5\t900\tfork",
        "x\tfen\te2e4 e7e5\t99999\tfork",
        "x\tfen\te2e4 e7e5\t900\tunknownTheme",
        "x\tfen\te2e4 e7e5\t900\t",
        "bad id!\tfen\te2e4 e7e5\t900\tfork",
        "x\tfen\t\t900\tfork",
        "x\tfen\te2e4\t900\tfork\textra",
        &long_line,
    ];
    let mut rows = vec![GOOD_ROW; 400];
    rows.extend(hostile);
    let b = Bundled::from_bytes(&file(&rows)).unwrap();
    assert_eq!(b.rows.len(), 400);
    assert_eq!(b.skipped, hostile.len());
}

#[test]
fn a_hostile_file_is_refused() {
    // no header
    assert_eq!(
        Bundled::from_bytes(GOOD_ROW.as_bytes()).unwrap_err(),
        LoadError::BadHeader
    );
    assert_eq!(Bundled::from_bytes(b"").unwrap_err(), LoadError::BadHeader);
    // wrong version, count, date
    for h in [
        "#paperchess-puzzles 2 1 2026-12-30",
        "#paperchess-puzzles 1 5 2026-12-30",
        "#paperchess-puzzles 1 1 30-12-2026",
        "#paperchess-puzzles 1 1",
    ] {
        let t = format!("{h}\n{GOOD_ROW}\n");
        assert_eq!(
            Bundled::from_bytes(t.as_bytes()).unwrap_err(),
            LoadError::BadHeader,
            "{h}"
        );
    }
    // a byte above 127
    let mut b = file(&[GOOD_ROW]);
    b.push(0xC3);
    assert_eq!(Bundled::from_bytes(&b).unwrap_err(), LoadError::BadLine);
    // a 1 MB line
    let mut t = file(&[GOOD_ROW]);
    t.extend(vec![b'a'; 1024 * 1024]);
    assert_eq!(Bundled::from_bytes(&t).unwrap_err(), LoadError::BadLine);
    // 10 MB
    let big = vec![b'a'; 10 * 1024 * 1024];
    assert_eq!(Bundled::from_bytes(&big).unwrap_err(), LoadError::TooBig);
}

#[test]
fn too_many_lines_are_refused() {
    let rows = vec![GOOD_ROW; MAX_LINES + 1];
    assert_eq!(
        Bundled::from_bytes(&file(&rows)).unwrap_err(),
        LoadError::TooManyLines
    );
}

#[test]
fn a_missing_or_oversized_file_on_disk_is_unavailable() {
    let dir = std::env::temp_dir().join(format!("paperchess-bundled-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    assert_eq!(
        Bundled::load(&dir.join("nope.tsv")).unwrap_err(),
        LoadError::Unreadable
    );
    assert_eq!(Bundled::load(&dir).unwrap_err(), LoadError::Unreadable);
    let big = dir.join("big.tsv");
    std::fs::write(&big, vec![b'a'; MAX_FILE_BYTES as usize + 1]).unwrap();
    assert_eq!(Bundled::load(&big).unwrap_err(), LoadError::TooBig);
    let ok = dir.join("ok.tsv");
    std::fs::write(&ok, file(&[GOOD_ROW])).unwrap();
    assert_eq!(Bundled::load(&ok).unwrap().rows.len(), 1);
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn a_row_whose_position_fails_is_refused_when_chosen_not_when_loaded() {
    let bad = "x1\t8/8/8/8/8/8/8/8 w - - 0 1\te2e4 e7e5\t900\tfork";
    let mut rows = vec![GOOD_ROW; 40];
    rows.push(bad);
    let b = Bundled::from_bytes(&file(&rows)).unwrap();
    assert!(b.rows[0].puzzle().is_ok());
    assert!(b.rows[40].puzzle().is_err());
}

#[test]
fn every_committed_puzzle_is_valid_and_the_file_is_small() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../puzzles/bundled.tsv");
    let len = std::fs::metadata(&path)
        .expect("puzzles/bundled.tsv is committed")
        .len();
    assert!(len <= 600 * 1024, "{len} bytes");
    let b = Bundled::load(&path).unwrap();
    assert_eq!(b.skipped, 0);
    assert!(b.rows.len() >= 2500, "{}", b.rows.len());
    let mut ids = std::collections::BTreeSet::new();
    let mut fens = std::collections::BTreeSet::new();
    let mut buckets = [0usize; 10];
    for r in &b.rows {
        let p = r.puzzle().unwrap_or_else(|e| panic!("{}: {e}", r.id));
        assert!(ids.insert(r.id.clone()), "duplicate id {}", r.id);
        assert!(fens.insert(r.fen.clone()), "duplicate FEN {}", r.id);
        assert_eq!(p.solution.len() % 2, 1);
        let k = ((r.rating.max(600) - 600) / 200) as usize;
        buckets[k.min(9)] += 1;
    }
    assert!(buckets.iter().all(|n| *n >= 100), "{buckets:?}");
}

#[test]
fn a_damaged_line_near_the_top_is_skipped_too() {
    let mut rows = vec!["a\tb\tc\td"];
    rows.extend(vec![GOOD_ROW; 400]);
    let b = Bundled::from_bytes(&file(&rows));
    assert_eq!(b.map(|b| b.rows.len()), Ok(400));
}

#[test]
fn the_file_is_found_next_to_the_backend_folder_of_the_package() {
    let dir = std::env::temp_dir().join(format!("paperchess-pzpath-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    let backend = dir.join("backend");
    std::fs::create_dir_all(&backend).unwrap();
    assert_eq!(packaged_file(&backend), None);
    std::fs::create_dir_all(dir.join("puzzles")).unwrap();
    std::fs::write(dir.join("puzzles/bundled.tsv"), file(&[GOOD_ROW])).unwrap();
    assert_eq!(
        packaged_file(&backend),
        Some(dir.join("puzzles/bundled.tsv"))
    );
    let _ = std::fs::remove_dir_all(&dir);
}
