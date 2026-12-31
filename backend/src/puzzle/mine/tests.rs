use super::*;
use std::fs;

const FEN: &str = "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4";
const GAME: &str = "9f2c41d07ab3e655";

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let d = std::env::temp_dir().join(format!("paperchess-mine-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        Dir(d)
    }

    fn file(&self) -> PathBuf {
        self.0.join("mine.json")
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn puzzle_at(fen: &str, best: &str, played: &str) -> MinePuzzle {
    MinePuzzle {
        id: puzzle_id(fen, best),
        fen: fen.to_string(),
        best: best.to_string(),
        played: played.to_string(),
        last_san: Some("Nf6".to_string()),
        line: vec![best.to_string()],
        game_id: GAME.to_string(),
        ply: 6,
    }
}

fn puzzle() -> MinePuzzle {
    puzzle_at(FEN, "h5f7", "b1c3")
}

/// A different, legal puzzle position for each `n` of 0 to 199 and more: the same position with
/// another halfmove clock is another FEN, so another id.
fn numbered(n: usize) -> MinePuzzle {
    let fen = format!("r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - {n} 4");
    puzzle_at(&fen, "h5f7", "b1c3")
}

fn no_one_solved(_: &str) -> bool {
    false
}

#[test]
fn a_puzzle_is_saved_and_read_back() {
    let d = Dir::new("roundtrip");
    let mut mine = Mine::load(&d.file());
    assert!(mine.puzzles.is_empty() && !mine.damaged);
    assert!(mine.add(puzzle(), &no_one_solved));
    mine.mark_processed(GAME, "00f1a8c3d2e45b17");
    mine.save().unwrap();
    let again = Mine::load(&d.file());
    assert_eq!(again.puzzles, vec![puzzle()]);
    assert!(again.is_processed(GAME, "00f1a8c3d2e45b17"));
    assert!(!again.is_processed(GAME, "00f1a8c3d2e45b18"));
    assert!(!again.damaged);
}

#[test]
fn the_same_position_and_answer_is_stored_once() {
    let mut mine = Mine::default();
    assert!(mine.add(puzzle(), &no_one_solved));
    let mut other_game = puzzle();
    other_game.game_id = "1111111111111111".to_string();
    other_game.ply = 10;
    assert!(!mine.add(other_game, &no_one_solved));
    assert_eq!(mine.puzzles.len(), 1);
}

#[test]
fn a_full_list_drops_the_oldest_solved_puzzle_first_else_the_oldest() {
    let mut mine = Mine::default();
    for n in 0..MAX_PUZZLES {
        assert!(mine.add(numbered(n), &no_one_solved));
    }
    let solved_id = numbered(36).id;
    let solved = |id: &str| id == solved_id || id == numbered(90).id;
    assert!(mine.add(numbered(1000), &solved));
    assert_eq!(mine.puzzles.len(), MAX_PUZZLES);
    assert!(
        !mine.puzzles.iter().any(|p| p.id == solved_id),
        "the 37th went"
    );
    assert!(mine.puzzles.iter().any(|p| p.id == numbered(0).id));
    assert_eq!(mine.puzzles.last().unwrap().id, numbered(1000).id);
    // Nothing solved: the oldest goes.
    assert!(mine.add(numbered(1001), &no_one_solved));
    assert!(!mine.puzzles.iter().any(|p| p.id == numbered(0).id));
    assert_eq!(mine.puzzles.len(), MAX_PUZZLES);
}

#[test]
fn a_full_file_stays_within_its_size_limit() {
    let d = Dir::new("size");
    let mut mine = Mine::load(&d.file());
    for n in 0..MAX_PUZZLES {
        let mut p = numbered(n);
        p.line = vec!["h5f7".to_string()];
        mine.add(p, &no_one_solved);
    }
    for n in 0..MAX_PROCESSED + 20 {
        mine.mark_processed(&format!("{n:016x}"), &format!("{n:016x}"));
    }
    assert_eq!(mine.processed.len(), MAX_PROCESSED);
    mine.save().unwrap();
    assert!(fs::metadata(d.file()).unwrap().len() <= MAX_FILE_BYTES);
}

#[test]
fn a_bad_entry_is_skipped_and_the_good_ones_stay() {
    let d = Dir::new("entries");
    let good = serde_json::to_value(puzzle()).unwrap();
    let mut illegal_best = puzzle();
    illegal_best.best = "a1a8".into();
    illegal_best.id = puzzle_id(FEN, "a1a8");
    illegal_best.line = vec!["a1a8".into()];
    let mut bad_fen = puzzle();
    bad_fen.fen = "not a fen".into();
    bad_fen.id = puzzle_id("not a fen", "h5f7");
    let mut long_san = puzzle();
    long_san.last_san = Some("N".repeat(100));
    let mut wrong_id = puzzle();
    wrong_id.id = "0000000000000000".into();
    let mut same_move = puzzle();
    same_move.played = "h5f7".into();
    let mut line_not_best = puzzle();
    line_not_best.line = vec!["b1c3".into()];
    let mut unknown = serde_json::to_value(puzzle()).unwrap();
    unknown["extra"] = serde_json::json!(1);
    let doc = serde_json::json!({
        "version": 1,
        "puzzles": [
            good,
            serde_json::to_value(illegal_best).unwrap(),
            serde_json::to_value(bad_fen).unwrap(),
            serde_json::to_value(long_san).unwrap(),
            serde_json::to_value(wrong_id).unwrap(),
            serde_json::to_value(same_move).unwrap(),
            serde_json::to_value(line_not_best).unwrap(),
            unknown,
            "text",
            null,
            serde_json::to_value(puzzle()).unwrap(),
        ],
        "processed": [{"gameId": GAME, "fnv": "00f1a8c3d2e45b17"}, {"gameId": "x", "fnv": "y"}, 5],
    });
    fs::write(d.file(), doc.to_string()).unwrap();
    let mine = Mine::load(&d.file());
    assert_eq!(mine.puzzles, vec![puzzle()], "one good, the repeat skipped");
    assert_eq!(mine.processed.len(), 1);
    assert!(!mine.damaged);
    assert!(d.file().exists(), "a good file is left where it is");
}

#[test]
fn a_bad_file_is_set_aside_once_and_the_list_starts_empty() {
    let good = serde_json::to_string(&serde_json::json!({
        "version": 1, "puzzles": [], "processed": []
    }))
    .unwrap();
    let cases: Vec<(&str, Vec<u8>)> = vec![
        ("not json", b"not json".to_vec()),
        ("truncated", good.as_bytes()[..good.len() - 3].to_vec()),
        (
            "version 2",
            br#"{"version":2,"puzzles":[],"processed":[]}"#.to_vec(),
        ),
        (
            "unknown field",
            br#"{"version":1,"puzzles":[],"processed":[],"x":1}"#.to_vec(),
        ),
        ("missing field", br#"{"version":1,"puzzles":[]}"#.to_vec()),
        ("an array", b"[]".to_vec()),
        ("ten megabytes", vec![b' '; 10_000_000]),
        ("not utf-8", vec![0xff, 0xfe, 0x00]),
    ];
    for (name, bytes) in cases {
        let d = Dir::new("bad");
        fs::write(d.file(), &bytes).unwrap();
        let mine = Mine::load(&d.file());
        assert!(mine.damaged && mine.puzzles.is_empty(), "{name}");
        assert!(!d.file().exists(), "{name}: moved away");
        assert!(d.0.join("mine.json.damaged").exists(), "{name}");
        // The next start meets no damaged file.
        assert!(!Mine::load(&d.file()).damaged, "{name}");
    }
}

#[test]
fn a_directory_or_a_link_in_place_of_the_file_is_a_bad_file() {
    let d = Dir::new("dir");
    fs::create_dir(d.file()).unwrap();
    let mine = Mine::load(&d.file());
    assert!(mine.damaged && mine.puzzles.is_empty());
    let d = Dir::new("link");
    let target = d.0.join("elsewhere.json");
    fs::write(&target, br#"{"version":1,"puzzles":[],"processed":[]}"#).unwrap();
    std::os::unix::fs::symlink(&target, d.file()).unwrap();
    assert!(Mine::load(&d.file()).damaged);
}

#[test]
fn a_file_with_too_many_puzzles_keeps_only_the_first_200() {
    let d = Dir::new("many");
    let many: Vec<_> = (0..MAX_PUZZLES + 30)
        .map(|n| serde_json::to_value(numbered(n)).unwrap())
        .collect();
    let doc = serde_json::json!({"version": 1, "puzzles": many, "processed": []});
    let text = doc.to_string();
    assert!(
        text.len() as u64 <= MAX_FILE_BYTES,
        "the test stays within the size limit"
    );
    fs::write(d.file(), text).unwrap();
    let mine = Mine::load(&d.file());
    assert_eq!(mine.puzzles.len(), MAX_PUZZLES);
    assert_eq!(mine.puzzles[0].id, numbered(0).id);
}

#[test]
fn the_file_is_written_by_rename_and_leaves_no_temporary_file() {
    let d = Dir::new("atomic");
    let mut mine = Mine::load(&d.file());
    mine.add(puzzle(), &no_one_solved);
    mine.save().unwrap();
    let before = fs::read(d.file()).unwrap();
    // A second write replaces the file as a whole: the old content is complete until then.
    mine.mark_processed(GAME, "00f1a8c3d2e45b17");
    mine.save().unwrap();
    let after = fs::read(d.file()).unwrap();
    assert_ne!(before, after);
    assert!(serde_json::from_slice::<serde_json::Value>(&before).is_ok());
    assert!(serde_json::from_slice::<serde_json::Value>(&after).is_ok());
    let names: Vec<_> = fs::read_dir(&d.0)
        .unwrap()
        .map(|e| e.unwrap().file_name().into_string().unwrap())
        .collect();
    assert_eq!(names, ["mine.json"], "no temporary file is left");
}

#[test]
fn a_failed_write_leaves_the_old_file_as_it_was() {
    let d = Dir::new("failed");
    let mut mine = Mine::load(&d.file());
    mine.add(puzzle(), &no_one_solved);
    mine.save().unwrap();
    let before = fs::read(d.file()).unwrap();
    // A directory where the temporary file would go makes the write fail.
    let tmp = d.0.join(format!(".mine.json.{}.tmp", std::process::id()));
    fs::create_dir(&tmp).unwrap();
    mine.mark_processed(GAME, "00f1a8c3d2e45b17");
    assert!(mine.save().is_err());
    assert_eq!(fs::read(d.file()).unwrap(), before);
}

#[test]
fn a_list_that_would_pass_the_size_limit_is_not_written() {
    let d = Dir::new("toobig");
    let mut mine = Mine::load(&d.file());
    mine.add(puzzle(), &no_one_solved);
    // Not reachable through `add`; the check is for a list built by hand.
    for n in 0..2000 {
        mine.puzzles.push(numbered(n));
    }
    assert!(mine.save().is_err());
    assert!(!d.file().exists());
}

#[test]
fn a_processed_game_is_replaced_not_repeated_when_its_digest_changes() {
    let mut mine = Mine::default();
    mine.mark_processed(GAME, "aaaaaaaaaaaaaaaa");
    mine.mark_processed(GAME, "bbbbbbbbbbbbbbbb");
    assert_eq!(mine.processed.len(), 1);
    assert!(mine.is_processed(GAME, "bbbbbbbbbbbbbbbb"));
    assert!(!mine.is_processed(GAME, "aaaaaaaaaaaaaaaa"));
}

#[test]
fn a_puzzle_needs_two_legal_moves_and_a_legal_line() {
    // The king in the corner has one legal move: no puzzle.
    let one_move = "7k/5Q2/6K1/8/8/8/8/8 b - - 0 1";
    let p = puzzle_at(one_move, "h8g8", "h8g8");
    assert!(!p.is_valid());
    let mut p = puzzle();
    p.line = vec!["h5f7".into(), "e1e5".into()];
    assert!(!p.is_valid(), "an illegal second move of the line");
    let mut p = puzzle();
    p.line = vec!["h5f7".into(); 9];
    assert!(!p.is_valid(), "a line of nine moves");
}
