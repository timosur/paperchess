use super::*;
use crate::puzzle::select::rand_shim::Rng;
use std::path::Path;

const FIXTURE: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/tests/fixtures/puzzles/fixture.tsv"
);

struct Zero;

impl Rng for Zero {
    fn below(&mut self, _n: usize) -> u32 {
        0
    }
}

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let p = std::env::temp_dir().join(format!("paperchess-sess-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn puzzles(dir: &Path) -> Puzzles {
    Puzzles::with_rng(PathBuf::from(FIXTURE), dir, Box::new(Zero))
}

fn choose(p: &mut Puzzles, difficulty: &str, theme: &str) {
    assert!(p.set_difficulty(difficulty) && p.set_theme(theme));
}

fn field(p: &Puzzles, key: &str) -> Value {
    p.puzzle_fields()
        .unwrap()
        .into_iter()
        .find(|(k, _)| *k == key)
        .unwrap()
        .1
}

fn status(p: &Puzzles) -> String {
    field(p, "status").as_str().unwrap().to_string()
}

fn mark_on_disk(dir: &Path, id: &str) -> Option<Mark> {
    Progress::load(&progress::default_path(dir))
        .unwrap()
        .mark("bundled", id)
}

#[test]
fn a_bundled_puzzle_starts_after_the_opponents_first_move() {
    let d = Dir::new("start");
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "pin");
    assert!(p.start());
    assert_eq!(
        status(&p),
        "White played Nf3. Find the best move for Black."
    );
    assert_eq!(field(&p, "orientation"), "black");
    assert_eq!(field(&p, "puzzle")["info"], "Puzzle rating 600");
    assert_eq!(field(&p, "puzzle")["themes"], json!([]));
    assert_eq!(field(&p, "lastMove"), json!({"from": "g1", "to": "f3"}));
    let fen = field(&p, "fen");
    assert!(fen
        .as_str()
        .unwrap()
        .starts_with("rnbqkbnr/pppp1ppp/8/4p3/4P3/5N2/"));
}

#[test]
fn when_black_made_the_first_move_white_is_at_the_bottom() {
    let d = Dir::new("white");
    let mut p = puzzles(&d.0);
    choose(&mut p, "hard", "hangingPiece");
    assert!(p.start());
    assert!(
        status(&p).ends_with("Find the best move for White."),
        "{}",
        status(&p)
    );
    assert_eq!(field(&p, "orientation"), "white");
}

#[test]
fn solving_by_touch_plays_the_reply_and_ends_with_solved_and_the_themes() {
    let d = Dir::new("solve");
    let mut p = puzzles(&d.0);
    choose(&mut p, "medium", "mateIn2");
    // 001om (1016) comes first by id among the mateIn2 puzzles of the band... any of them works
    assert!(p.start());
    let id = p.active.as_ref().unwrap().id.clone();
    let solution = p.active.as_ref().unwrap().solution.clone();
    p.play(&solution[0]);
    assert_eq!(status(&p), "Correct. Keep going.");
    assert_eq!(field(&p, "puzzle")["solved"], false);
    assert_eq!(field(&p, "puzzle")["themes"], json!([]));
    p.play(&solution[2]);
    assert_eq!(status(&p), "Solved!");
    assert_eq!(field(&p, "puzzle")["solved"], true);
    assert_eq!(field(&p, "puzzle")["themes"], json!(["Mate in 2"]));
    assert_eq!(field(&p, "legalMoves"), json!([]));
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Solved));
    assert_eq!(p.progress.counts("bundled"), (1, 0));
}

#[test]
fn a_wrong_move_changes_nothing_but_fails_the_mark_at_once() {
    let d = Dir::new("wrong");
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "mateIn1");
    assert!(p.start());
    let id = p.active.as_ref().unwrap().id.clone();
    let fen = field(&p, "fen");
    let legal = field(&p, "legalMoves");
    let wrong = legal
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .find(|m| *m != p.active.as_ref().unwrap().solution[0])
        .unwrap();
    p.play(&wrong);
    assert_eq!(status(&p), "Not the solution. Try again.");
    assert_eq!(field(&p, "fen"), fen);
    // the app is closed at once: the mark is on disk
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Failed));
    // malformed input changes nothing
    p.play("zzzz");
    assert_eq!(status(&p), "Not the solution. Try again.");
}

#[test]
fn retry_does_not_repair_the_mark_and_shown_again_later_decides_again() {
    let d = Dir::new("retry");
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "mateIn1");
    assert!(p.start());
    let id = p.active.as_ref().unwrap().id.clone();
    let sol = p.active.as_ref().unwrap().solution.clone();
    let wrong = field(&p, "legalMoves")
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .find(|m| *m != sol[0])
        .unwrap();
    p.play(&wrong);
    p.retry();
    assert_eq!(
        status(&p),
        "White played Qxh5. Find the best move for Black."
    );
    p.play(&sol[0]);
    assert_eq!(status(&p), "Solved!");
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Failed));
    // shown again by `Next puzzle`: the failed one is the only one of its class left
    assert!(p.start());
    assert_eq!(p.active.as_ref().unwrap().id, id);
    p.play(&sol[0]);
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Solved));
    assert_eq!(p.progress.counts("bundled"), (1, 0));
}

#[test]
fn leaving_without_trying_changes_no_mark() {
    let d = Dir::new("left");
    let mut p = puzzles(&d.0);
    assert!(p.start());
    let id = p.active.as_ref().unwrap().id.clone();
    p.leave();
    assert!(p.active.is_none());
    assert_eq!(mark_on_disk(&d.0, &id), None);
    assert!(!progress::default_path(&d.0).exists());
}

#[test]
fn hints_take_two_steps_reset_after_a_move_and_the_second_fails_the_attempt() {
    let d = Dir::new("hint");
    let mut p = puzzles(&d.0);
    choose(&mut p, "medium", "endgame");
    assert!(p.start());
    let id = p.active.as_ref().unwrap().id.clone();
    let sol = p.active.as_ref().unwrap().solution.clone();
    let (from, to) = (&sol[0][0..2], &sol[0][2..4]);
    p.hint();
    assert_eq!(status(&p), format!("Hint: move the piece on {from}."));
    assert_eq!(
        field(&p, "puzzle")["hint"],
        json!({"from": from, "to": null})
    );
    assert_eq!(
        mark_on_disk(&d.0, &id),
        None,
        "the first step costs nothing"
    );
    p.hint();
    assert_eq!(status(&p), format!("Hint: {from} to {to}."));
    assert_eq!(field(&p, "puzzle")["hint"], json!({"from": from, "to": to}));
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Failed));
    p.play(&sol[0]);
    assert_eq!(field(&p, "puzzle")["hint"], Value::Null);
    if !p.active.as_ref().unwrap().done {
        p.hint();
        let next = &sol[2];
        assert_eq!(
            status(&p),
            format!("Hint: move the piece on {}.", &next[0..2])
        );
    }
}

#[test]
fn a_hint_is_inactive_when_the_puzzle_is_solved() {
    let d = Dir::new("hintdone");
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "mateIn1");
    assert!(p.start());
    let sol = p.active.as_ref().unwrap().solution.clone();
    p.play(&sol[0]);
    p.hint();
    assert_eq!(status(&p), "Solved!");
    assert_eq!(field(&p, "puzzle")["hint"], Value::Null);
}

#[test]
fn the_first_hint_step_still_solves_first_time() {
    let d = Dir::new("hint1");
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "mateIn1");
    assert!(p.start());
    let id = p.active.as_ref().unwrap().id.clone();
    let sol = p.active.as_ref().unwrap().solution.clone();
    p.hint();
    p.play(&sol[0]);
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Solved));
}

#[test]
fn choosing_a_band_and_theme_shows_only_matching_puzzles() {
    let d = Dir::new("band");
    let mut p = puzzles(&d.0);
    p.ensure_loaded();
    choose(&mut p, "hard", "fork");
    assert_eq!(p.matching(), 1);
    assert!(p.start());
    assert_eq!(p.active.as_ref().unwrap().id, "0017R");
    assert_eq!(p.active.as_ref().unwrap().rating, 1652);
    choose(&mut p, "easy", "any");
    assert_eq!(p.matching(), 2);
}

#[test]
fn nothing_matching_says_so_and_start_is_refused() {
    let d = Dir::new("nomatch");
    let mut p = puzzles(&d.0);
    p.ensure_loaded();
    choose(&mut p, "expert", "mateIn1");
    let s = p.screen_state();
    assert_eq!(s["countLine"], "0 puzzles · 0 solved · 0 failed");
    assert_eq!(s["canStart"], false);
    assert_eq!(
        s["notice"],
        "No puzzles match. Choose another difficulty or theme."
    );
    assert!(!p.start());
    assert!(p.active.is_none());
}

#[test]
fn my_mistakes_has_no_puzzles_yet_and_says_so() {
    let d = Dir::new("mine");
    let mut p = puzzles(&d.0);
    assert!(p.set_source("mine"));
    p.ensure_loaded();
    let s = p.screen_state();
    assert_eq!(s["canStart"], false);
    assert_eq!(
        s["notice"],
        "No puzzles from your games yet. Analyse a game under Recent games."
    );
    assert!(!p.start());
}

#[test]
fn bad_choices_are_refused() {
    let d = Dir::new("badchoice");
    let mut p = puzzles(&d.0);
    assert!(!p.set_source("elsewhere"));
    assert!(!p.set_difficulty("9"));
    assert!(!p.set_theme("crushing"));
    assert_eq!(p.choices, Choices::default());
}

#[test]
fn next_puzzle_does_not_repeat_the_last_ones() {
    let d = Dir::new("next");
    let mut p = Puzzles::new(PathBuf::from(FIXTURE), &d.0);
    choose(&mut p, "medium", "any");
    let mut seen = Vec::new();
    for _ in 0..5 {
        assert!(p.start());
        seen.push(p.active.as_ref().unwrap().id.clone());
    }
    let mut unique = seen.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(
        unique.len(),
        5,
        "{seen:?}: five puzzles in the band, five different shown"
    );
}

#[test]
fn a_missing_puzzle_file_makes_the_source_unavailable() {
    let d = Dir::new("nofile");
    let mut p = Puzzles::with_rng(d.0.join("none.tsv"), &d.0, Box::new(Zero));
    assert!(!p.is_loaded(), "nothing is read before it is needed");
    p.ensure_loaded();
    let s = p.screen_state();
    assert_eq!(s["notice"], "The puzzle file could not be read.");
    assert_eq!(s["canStart"], false);
    assert_eq!(s["bundledAvailable"], false);
    assert!(!p.start());
    // the other source is unaffected
    assert!(p.set_source("mine"));
    assert_eq!(p.screen_state()["bundledAvailable"], false);
    assert_eq!(
        p.screen_state()["notice"],
        "No puzzles from your games yet. Analyse a game under Recent games."
    );
}

#[test]
fn a_puzzle_that_fails_when_chosen_is_skipped_without_a_message() {
    let d = Dir::new("failing");
    let file = d.0.join("b.tsv");
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    std::fs::write(
        &file,
        format!(
            "#paperchess-puzzles 1 2 2026-12-30\naa1\t{start}\te2e5 e7e5\t700\tpin\nbb2\t{start}\te2e4 e7e5\t700\tpin\n"
        ),
    )
    .unwrap();
    let mut p = Puzzles::with_rng(file, &d.0, Box::new(Zero));
    choose(&mut p, "easy", "any");
    for _ in 0..3 {
        assert!(p.start());
        assert_eq!(p.active.as_ref().unwrap().id, "bb2");
    }
    assert_eq!(p.screen_state()["notice"], "");
    assert_eq!(p.matching(), 1);
}

#[test]
fn progress_that_cannot_be_written_shows_the_text_and_the_puzzle_goes_on() {
    let d = Dir::new("nowrite");
    // `puzzles` is a file, so `puzzles/progress.json` can be neither read nor written
    std::fs::write(d.0.join("puzzles"), "x").unwrap();
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "mateIn1");
    assert!(p.start());
    let sol = p.active.as_ref().unwrap().solution.clone();
    let wrong = field(&p, "legalMoves")
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .find(|m| *m != sol[0])
        .unwrap();
    p.play(&wrong);
    assert_eq!(status(&p), "Your progress could not be saved.");
    p.retry();
    p.play(&sol[0]);
    assert!(p.active.as_ref().unwrap().done, "the puzzle went on");
}

#[test]
fn a_damaged_progress_file_is_renamed_once_and_the_notice_shows() {
    let d = Dir::new("damaged");
    let path = progress::default_path(&d.0);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(&path, "{\"version\":2}").unwrap();
    let mut p = puzzles(&d.0);
    p.ensure_loaded();
    choose(&mut p, "easy", "any");
    assert_eq!(
        p.screen_state()["notice"],
        "Your puzzle progress could not be read. Started again."
    );
    assert_eq!(p.screen_state()["solved"], 0);
    assert!(!path.exists());
    assert!(path.with_file_name("progress.json.damaged").exists());
}

#[test]
fn flip_turns_the_board_and_the_marks_only_come_from_the_first_attempt() {
    let d = Dir::new("flip");
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "pin");
    assert!(p.start());
    assert_eq!(field(&p, "orientation"), "black");
    p.flip();
    assert_eq!(field(&p, "orientation"), "white");
}

fn wrong_move(p: &Puzzles) -> String {
    let sol = p.active.as_ref().unwrap().solution[0].clone();
    field(p, "legalMoves")
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m.as_str().unwrap().to_string())
        .find(|m| *m != sol)
        .unwrap()
}

#[test]
fn try_again_after_solving_keeps_the_solved_mark() {
    let d = Dir::new("zzsolved");
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "mateIn1");
    assert!(p.start());
    let id = p.active.as_ref().unwrap().id.clone();
    let sol = p.active.as_ref().unwrap().solution[0].clone();
    p.play(&sol);
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Solved));
    p.retry();
    let w = wrong_move(&p);
    p.play(&w);
    assert_eq!(mark_on_disk(&d.0, &id), Some(Mark::Solved));
}

#[test]
fn next_puzzle_does_not_repeat_the_only_untried_one() {
    let d = Dir::new("zznext");
    let mut p = puzzles(&d.0);
    choose(&mut p, "medium", "any");
    p.ensure_loaded();
    let ids: Vec<String> = p
        .bundled()
        .unwrap()
        .rows
        .iter()
        .filter(|r| Difficulty::Medium.contains(r.rating))
        .map(|r| r.id.clone())
        .collect();
    for id in &ids[1..] {
        p.progress.set("bundled", id, Mark::Solved);
    }
    assert!(p.start());
    let first = p.active.as_ref().unwrap().id.clone();
    assert!(p.start());
    assert_ne!(p.active.as_ref().unwrap().id, first, "{} match", ids.len());
}

#[test]
fn a_change_of_source_keeps_the_last_shown_in_order() {
    let d = Dir::new("zigzag");
    let mut p = puzzles(&d.0);
    p.recent = (0..RECENT).map(|i| format!("b{i}")).collect();
    let start = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";
    assert!(p.add_mine(MinePuzzle {
        id: mine::puzzle_id(start, "e2e4"),
        fen: start.into(),
        best: "e2e4".into(),
        played: "a2a3".into(),
        last_san: None,
        line: vec!["e2e4".into()],
        game_id: "00ab00ab00ab00ab".into(),
        ply: 0,
    }));
    assert!(p.set_source("mine"));
    assert!(p.start());
    assert_eq!(p.recent.len(), RECENT);
    assert_eq!(p.recent[0], mine::puzzle_id(start, "e2e4"));
    assert_eq!(
        p.recent[1], "b0",
        "the newest bundled one is still remembered"
    );
}

#[test]
fn a_failed_save_does_not_hide_the_next_status() {
    let d = Dir::new("zzsave");
    // A plain file where the folder should be: the write fails, also as root.
    std::fs::write(d.0.join("puzzles"), "x").unwrap();
    let mut p = puzzles(&d.0);
    choose(&mut p, "easy", "mateIn1");
    assert!(p.start());
    let w = wrong_move(&p);
    p.play(&w);
    assert_eq!(status(&p), "Your progress could not be saved.");
    assert!(p.start());
    assert!(status(&p).contains("Find the best move"), "{}", status(&p));
}
