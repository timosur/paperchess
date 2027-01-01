//! The analysis at controller level: a fake engine answers from a table the tests write next to
//! its log (`tests/fake_analysis_engine.sh`), so every position has a known score and best move.

use super::super::lock::wall_now;
use super::super::{fen_of, Controller, Settings};
use crate::archive::{self, Entry};
use crate::board::device::UsbPaths;
use crate::game::Game;
use crate::lichess::marker::Marker;
use serde_json::{json, Value};
use shakmaty::uci::UciMove;
use shakmaty::{Chess, Color, Position as _};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// A temporary data directory, removed at the end.
struct Dir(PathBuf);

impl Dir {
    fn new() -> Dir {
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let p = std::env::temp_dir().join(format!("paperchess-an-{}-{n}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(&p).unwrap();
        Dir(p)
    }
    fn log(&self) -> PathBuf {
        self.0.join("engine.log")
    }
    fn side(&self, suffix: &str) -> PathBuf {
        self.0.join(format!("engine.log.{suffix}"))
    }
    fn file_text(&self, path: &Path) -> String {
        std::fs::read_to_string(path).unwrap_or_default()
    }
    /// What the fake engine logged: `setoption`, `position`, `go` and `stop` lines.
    fn lines(&self) -> Vec<String> {
        self.file_text(&self.log())
            .lines()
            .map(String::from)
            .collect()
    }
    fn gos(&self) -> usize {
        self.lines().iter().filter(|l| l.starts_with("go ")).count()
    }
    /// The pids of every engine process the fake had, in start order.
    fn pids(&self) -> Vec<u32> {
        self.file_text(&self.side("pids"))
            .lines()
            .filter_map(|l| l.trim().parse().ok())
            .collect()
    }
    fn alive(&self) -> usize {
        self.pids().into_iter().filter(|p| !pid_gone(*p)).count()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn pid_gone(pid: u32) -> bool {
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(s) => s
            .rsplit(')')
            .next()
            .is_some_and(|t| t.trim_start().starts_with('Z')),
        Err(_) => true,
    }
}

fn wait_gone_all(dir: &Dir) -> bool {
    let end = Instant::now() + Duration::from_secs(5);
    while Instant::now() < end {
        if dir.alive() == 0 {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    dir.alive() == 0
}

fn settings(dir: &Dir) -> Settings {
    std::fs::write(dir.0.join("role"), "host").unwrap();
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fake_analysis_engine.sh");
    Settings {
        data_dir: dir.0.clone(),
        engine_path: PathBuf::from("/bin/bash"),
        engine_args: vec![script.into_os_string(), dir.log().into_os_string()],
        movetime_ms: Some(100),
        role_path: dir.0.join("role"),
        role_available: true,
        usb: UsbPaths {
            sysfs: dir.0.join("sys"),
            devfs: dir.0.join("dev"),
        },
        board_wait: Duration::from_secs(60),
        puzzles_path: dir.0.join("puzzles-none.tsv"),
        lichess_url: crate::lichess::DEFAULT_URL.to_string(),
        lichess: crate::lichess::LichessTimings::default(),
        sign_in: Default::default(),
    }
}

fn start(dir: &Dir) -> Controller {
    Controller::new(settings(dir))
}

fn cmd(c: &mut Controller, command: Value) {
    c.handle_command(&command.to_string());
}

/// Poll the engine until `done` holds; fifteen seconds at most.
fn pump(c: &mut Controller, done: impl Fn(&Controller) -> bool) {
    let end = Instant::now() + Duration::from_secs(15);
    while Instant::now() < end {
        c.poll_engine();
        if done(c) {
            return;
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    panic!("timed out; state: {}", c.state());
}

fn an_state(c: &Controller) -> String {
    c.state()["analysis"]["state"]
        .as_str()
        .unwrap_or("null")
        .to_string()
}

fn wait_state(c: &mut Controller, want: &str) {
    pump(c, |c| an_state(c) == want);
}

// ---- games and the table of answers ----

const GAME6: [&str; 6] = ["e2e4", "e7e5", "g1f3", "b8c6", "f1b5", "a7a6"];

fn ucis(moves: &[&str]) -> Vec<String> {
    moves.iter().map(|m| m.to_string()).collect()
}

fn fixture_game() -> Vec<String> {
    let text = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/analysis/game40.txt"),
    )
    .unwrap();
    text.split_whitespace().map(String::from).collect()
}

/// Put a game in the archive; returns its entry.
fn archive_game(dir: &Dir, user: Color, moves: &[String]) -> Entry {
    let game = Game::from_uci_moves(user, 1800, user, moves).unwrap();
    let mut entry = Entry::from_game(&game, 1_800_000_000).unwrap();
    entry.ended_at = 1_800_000_000;
    archive::store(&dir.0, &entry).unwrap();
    entry
}

/// A legal move of `pos` other than `not`.
fn other_move(pos: &Chess, not: &str) -> String {
    pos.legal_moves()
        .into_iter()
        .map(|m| UciMove::from_standard(m).to_string())
        .find(|m| m != not)
        .unwrap()
}

/// Write the table of the fake engine for `entry`: every position that is not over is answered
/// with its played move at 0 cp, except that a ply in `bad` is answered with another move and
/// the position after it as 300 cp for the side to move (the mover blundered).
fn write_answers(dir: &Dir, entry: &Entry, bad: &[usize]) {
    let positions = entry.positions().unwrap();
    let mut table = String::new();
    for (i, pos) in positions.iter().enumerate() {
        if pos.is_game_over() {
            continue;
        }
        let played = entry.moves.get(i).cloned();
        let best = match &played {
            Some(p) if !bad.contains(&i) => p.clone(),
            Some(p) => other_move(pos, p),
            None => other_move(pos, ""),
        };
        let cp = if i > 0 && bad.contains(&(i - 1)) {
            300
        } else {
            0
        };
        table.push_str(&format!("{}|{cp}|{best}\n", fen_of(pos)));
    }
    std::fs::write(dir.side("answers"), table).unwrap();
}

/// A controller with `entry` open in the viewer.
fn open(dir: &Dir, entry: &Entry) -> Controller {
    // The saved game is over, so the controller starts no engine of its own at the start.
    let mut over = Game::new(Color::White, 1800);
    over.resign().unwrap();
    crate::save::save(&dir.0, &over).unwrap();
    let mut c = start(dir);
    open_in(&mut c, entry);
    c
}

fn go_home(c: &mut Controller) {
    for _ in 0..8 {
        if c.state()["screen"] == "menu" {
            return;
        }
        cmd(c, json!({"cmd": "back"}));
    }
    assert_eq!(c.state()["screen"], "menu", "back did not reach Home");
}

fn open_games(c: &mut Controller) {
    go_home(c);
    cmd(c, json!({"cmd": "openGames"}));
    assert_eq!(c.state()["screen"], "games");
}

fn open_in(c: &mut Controller, entry: &Entry) {
    open_games(c);
    cmd(c, json!({"cmd": "recent"}));
    cmd(c, json!({"cmd": "openGame", "id": entry.id}));
    assert_eq!(c.state()["screen"], "review", "{}", c.state());
}

fn analyse_fully(c: &mut Controller) {
    cmd(c, json!({"cmd": "analyse"}));
    wait_state(c, "done");
}

// ---- running an analysis ----

#[test]
fn a_game_of_forty_moves_gets_one_search_for_each_of_its_81_positions() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &fixture_game());
    write_answers(&dir, &entry, &[]);
    let mut c = open(&dir, &entry);
    let s = c.state();
    assert_eq!(s["analysis"]["state"], "none");
    assert_eq!(s["analysis"]["canStart"], true);
    cmd(&mut c, json!({"cmd": "analyse"}));
    let s = c.state();
    assert_eq!(s["analysis"]["state"], "running");
    assert_eq!(s["analysis"]["canStart"], false, "the button reads Stop");
    assert_eq!(s["analysis"]["total"], 81);
    assert!(
        s["notice"]
            .as_str()
            .unwrap()
            .starts_with("Analysing… 1 of 81"),
        "{}",
        s["notice"]
    );
    wait_state(&mut c, "done");
    assert_eq!(dir.gos(), 81);
    let lines = dir.lines();
    assert!(lines
        .iter()
        .filter(|l| l.starts_with("go "))
        .all(|l| l == "go depth 12 movetime 2000"));
    let s = c.state();
    assert_eq!(s["analysis"]["done"], 81);
    assert_eq!(s["analysis"]["marks"], 0);
    assert!(
        wait_gone_all(&dir),
        "the engine goes when the analysis is done"
    );
    assert_eq!(dir.pids().len(), 1);
}

#[test]
fn the_analysis_engine_has_no_strength_limit() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    let lines = dir.lines();
    let skill = lines
        .iter()
        .position(|l| l == "setoption name Skill Level value 20")
        .expect("Skill Level 20");
    let first_go = lines.iter().position(|l| l.starts_with("go ")).unwrap();
    assert!(skill < first_go);
    assert!(lines.contains(&"setoption name UCI_LimitStrength value false".to_string()));
}

#[test]
fn the_progress_changes_only_its_own_fields_between_two_positions() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("delay"), "0.1").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    let before = c.state();
    pump(&mut c, |c| {
        c.state()["analysis"]["done"] != before["analysis"]["done"]
    });
    let after = c.state();
    let (mut a, mut b) = (before.clone(), after.clone());
    for s in [&mut a, &mut b] {
        for key in ["analysis", "notice"] {
            s.as_object_mut().unwrap().remove(key);
        }
    }
    assert_eq!(a, b, "only the progress changes");
}

#[test]
fn touch_is_answered_at_once_while_the_engine_is_busy() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("delay"), "2").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    // The search has started; the engine takes two seconds.
    let end = Instant::now() + Duration::from_secs(5);
    while dir.gos() == 0 && Instant::now() < end {
        c.poll_engine();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dir.gos(), 1);
    for command in [
        json!({"cmd": "look", "to": "start"}),
        json!({"cmd": "flip"}),
        json!({"cmd": "look", "to": "back"}),
        json!({"cmd": "state"}),
    ] {
        let t = Instant::now();
        cmd(&mut c, command.clone());
        c.poll_engine();
        let state = c.state();
        assert!(
            t.elapsed() < Duration::from_millis(200),
            "{command}: {:?}",
            t.elapsed()
        );
        assert_eq!(state["analysis"]["state"], "running");
    }
    assert_eq!(c.state()["orientation"], "black");
    // The loop waits only briefly for the socket while the engine searches.
    assert!(c.wait() <= Duration::from_millis(50));
}

// ---- stop, leave, go on ----

#[test]
fn stop_keeps_the_finished_positions_and_tells_the_engine() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("delay"), "0.1").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    // Stop while a search is in flight: one go more than positions done.
    pump(&mut c, |c| {
        let done = c.state()["analysis"]["done"].as_u64().unwrap() as usize;
        done >= 3 && dir.gos() > done
    });
    cmd(&mut c, json!({"cmd": "analysisStop"}));
    let s = c.state();
    let done = s["analysis"]["done"].as_u64().unwrap();
    assert_eq!(s["analysis"]["state"], "stopped");
    assert_eq!(s["analysis"]["canStart"], true, "the button reads Analyse");
    assert_eq!(
        s["notice"],
        format!("Analysis stopped at {done} of 7. Tap Analyse to go on.")
    );
    // No half position: the file holds exactly the finished ones.
    let file =
        std::fs::read_to_string(dir.0.join("analysis").join(format!("{}.json", entry.id))).unwrap();
    let v: Value = serde_json::from_str(&file).unwrap();
    assert_eq!(v["positions"].as_array().unwrap().len() as u64, done);
    // The engine was told to stop. Wait for its log before polling: the poll that takes its answer
    // kills it, perhaps before it has read `stop`.
    let end = Instant::now() + Duration::from_secs(5);
    while !dir.lines().iter().any(|l| l == "stop") && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(dir.lines().iter().any(|l| l == "stop"));
    // It goes once it has answered.
    pump(&mut c, |_| dir.alive() == 0);
    assert!(!c.analysis.owns_engine());
    // Nothing more is scored.
    let gos = dir.gos();
    std::thread::sleep(Duration::from_millis(300));
    c.poll_engine();
    assert_eq!(dir.gos(), gos);
}

#[test]
fn leaving_the_viewer_stops_the_analysis_and_no_engine_remains() {
    for leave in [json!({"cmd": "back"}), json!({"cmd": "back"})] {
        let dir = Dir::new();
        let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
        write_answers(&dir, &entry, &[]);
        std::fs::write(dir.side("delay"), "0.1").unwrap();
        let mut c = open(&dir, &entry);
        cmd(&mut c, json!({"cmd": "analyse"}));
        pump(&mut c, |c| {
            c.state()["analysis"]["done"].as_u64().unwrap() >= 2
        });
        cmd(&mut c, leave);
        assert_ne!(c.state()["screen"], "review");
        assert_eq!(dir.alive(), 0, "no engine process remains");
        assert!(!c.analysis.owns_engine());
        // What was done is on disk.
        let file = dir.0.join("analysis").join(format!("{}.json", entry.id));
        assert!(file.is_file());
        // The viewer, opened again from the list, offers to go on.
        if c.state()["screen"] != "recent" {
            cmd(&mut c, json!({"cmd": "back"}));
        }
        assert_eq!(c.state()["screen"], "recent");
        cmd(&mut c, json!({"cmd": "openGame", "id": entry.id}));
        assert_eq!(c.state()["analysis"]["state"], "partial");
        let done = c.state()["analysis"]["done"].as_u64().unwrap();
        assert_eq!(
            c.state()["notice"],
            format!("Analysis stopped at {done} of 7. Tap Analyse to go on.")
        );
        // Why it cannot go on matters more than where it stopped.
        c.begin_lock(Marker::seeking(10, 0, false, wall_now()))
            .unwrap();
        assert_eq!(
            c.state()["notice"],
            "Analysis is not available while a Lichess game is open."
        );
    }
}

#[test]
fn going_on_searches_only_the_missing_positions() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("delay"), "0.05").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    pump(&mut c, |c| {
        c.state()["analysis"]["done"].as_u64().unwrap() >= 3
    });
    cmd(&mut c, json!({"cmd": "analysisStop"}));
    let done = c.state()["analysis"]["done"].as_u64().unwrap() as usize;
    pump(&mut c, |_| dir.alive() == 0);
    let before = dir.lines();
    cmd(&mut c, json!({"cmd": "analyse"}));
    wait_state(&mut c, "done");
    let positions = entry.positions().unwrap();
    let all = dir.lines();
    for (i, pos) in positions.iter().enumerate().take(done) {
        let line = format!("position fen {}", fen_of(pos));
        assert_eq!(
            all.iter().filter(|l| **l == line).count(),
            1,
            "position {i} twice"
        );
    }
    // The first position of the second run is the first missing one.
    let second: Vec<&String> = all[before.len()..]
        .iter()
        .filter(|l| l.starts_with("position "))
        .collect();
    assert_eq!(
        *second[0],
        format!("position fen {}", fen_of(&positions[done]))
    );
    assert_eq!(c.state()["analysis"]["done"], 7);
}

#[test]
fn a_game_analysed_once_shows_its_marks_after_a_restart_without_an_engine() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[0]);
    {
        let mut c = open(&dir, &entry);
        analyse_fully(&mut c);
        assert_eq!(c.state()["analysis"]["marks"], 1);
        c.shutdown();
    }
    let pids = dir.pids().len();
    let mut c = open(&dir, &entry);
    let s = c.state();
    assert_eq!(s["analysis"]["state"], "done");
    assert_eq!(s["analysis"]["marks"], 1);
    assert_eq!(
        s["analysis"]["canStart"], false,
        "the button reads Mistakes"
    );
    // `analyse` does nothing for a finished analysis.
    cmd(&mut c, json!({"cmd": "analyse"}));
    c.poll_engine();
    assert_eq!(dir.pids().len(), pids, "no engine process was started");
}

#[test]
fn a_game_that_changed_is_analysed_again_from_the_first_position() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    {
        let mut c = open(&dir, &entry);
        analyse_fully(&mut c);
    }
    // The same id, another ending: the stored result is stale.
    let mut other = entry.clone();
    other.moves.truncate(4);
    archive::store(&dir.0, &other).unwrap();
    write_answers(&dir, &other, &[]);
    let gos = dir.gos();
    let mut c = open(&dir, &other);
    assert_eq!(c.state()["analysis"]["state"], "none");
    assert_eq!(c.state()["analysis"]["marks"], 0);
    analyse_fully(&mut c);
    assert_eq!(dir.gos() - gos, 5, "every position again");
}

// ---- who may analyse ----

#[test]
fn a_game_with_no_move_cannot_be_analysed() {
    let dir = Dir::new();
    let mut game = Game::new(Color::White, 1800);
    game.resign().unwrap();
    let entry = Entry::from_game(&game, 1_800_000_000).unwrap();
    archive::store(&dir.0, &entry).unwrap();
    let mut c = open(&dir, &entry);
    assert_eq!(c.state()["analysis"]["canStart"], false);
    cmd(&mut c, json!({"cmd": "analyse"}));
    c.poll_engine();
    assert_eq!(c.state()["analysis"]["state"], "none");
    assert!(dir.pids().is_empty());
}

#[test]
fn a_missing_engine_makes_analyse_inactive_and_says_so() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    let mut s = settings(&dir);
    s.engine_path = dir.0.join("no-such-engine");
    s.engine_args = Vec::new();
    let mut c = Controller::new(s);
    open_in(&mut c, &entry);
    let s = c.state();
    assert_eq!(s["analysis"]["canStart"], false);
    assert_eq!(s["notice"], "Stockfish is not available.");
    cmd(&mut c, json!({"cmd": "analyse"}));
    assert_eq!(c.state()["analysis"]["state"], "none");
}

#[test]
fn no_engine_starts_while_a_lichess_game_is_open() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    let mut c = open(&dir, &entry);
    c.begin_lock(Marker::seeking(10, 0, false, wall_now()))
        .unwrap();
    let s = c.state();
    assert_eq!(s["analysis"]["canStart"], false);
    assert_eq!(
        s["notice"],
        "Analysis is not available while a Lichess game is open."
    );
    cmd(&mut c, json!({"cmd": "analyse"}));
    c.poll_engine();
    assert_eq!(c.state()["analysis"]["state"], "none");
    assert!(dir.pids().is_empty(), "no engine process");
    assert_eq!(dir.gos(), 0);
}

#[test]
fn no_analysis_starts_in_a_game_either() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    let mut c = open(&dir, &entry);
    c.begin_lock(Marker::game("abcd1234", 10, 0, false, wall_now()))
        .unwrap();
    assert_eq!(c.state()["analysis"]["canStart"], false);
    cmd(&mut c, json!({"cmd": "analyse"}));
    c.poll_engine();
    assert_eq!(c.state()["analysis"]["state"], "none");
    assert!(dir.pids().is_empty(), "no engine process");
}

#[test]
fn a_running_analysis_is_stopped_when_a_seek_starts() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("delay"), "0.1").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    pump(&mut c, |c| {
        c.state()["analysis"]["done"].as_u64().unwrap() >= 2
    });
    assert!(c.begin_seek_mode());
    assert_eq!(an_state(&c), "stopped");
    assert_eq!(dir.alive(), 0, "the engine is gone at once");
    assert!(!c.analysis.owns_engine());
    let gos = dir.gos();
    for _ in 0..10 {
        c.poll_engine();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(dir.gos(), gos);
}

#[test]
fn a_lichess_game_that_starts_during_an_analysis_stops_it_and_its_engine() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("delay"), "0.1").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    pump(&mut c, |c| {
        c.state()["analysis"]["done"].as_u64().unwrap() >= 2
    });
    c.begin_lock(Marker::seeking(10, 0, false, wall_now()))
        .unwrap();
    c.poll_engine();
    assert_eq!(an_state(&c), "stopped");
    assert_eq!(dir.alive(), 0, "the engine is gone");
    let gos = dir.gos();
    for _ in 0..10 {
        c.poll_engine();
        std::thread::sleep(Duration::from_millis(20));
    }
    assert_eq!(dir.gos(), gos, "no go while the lock is there");
    assert!(dir
        .0
        .join("analysis")
        .join(format!("{}.json", entry.id))
        .is_file());
}

#[test]
fn a_finished_lichess_game_would_be_analysed_like_any_other() {
    // The archive keeps only `source: stockfish` until `lichess-play` is merged; the guard is
    // the only thing that makes a difference, and it is open when no lock exists.
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    let mut c = open(&dir, &entry);
    assert!(c.engine_allowed());
    analyse_fully(&mut c);
}

// ---- one engine at a time ----

/// A game against the engine in which the engine has replied once, so its process is idle.
fn game_with_an_idle_engine(dir: &Dir, c: &mut Controller) {
    let start = Chess::default();
    let after_e4 = start
        .clone()
        .play(
            start
                .legal_moves()
                .into_iter()
                .find(|m| UciMove::from_standard(*m).to_string() == "e2e4")
                .unwrap(),
        )
        .unwrap();
    let table = format!("{}|0|e7e5\n", fen_of(&after_e4));
    let mut old = dir.file_text(&dir.side("answers"));
    old.push_str(&table);
    std::fs::write(dir.side("answers"), old).unwrap();
    cmd(c, json!({"cmd": "openPlay"}));
    cmd(c, json!({"cmd": "setup"}));
    cmd(
        c,
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
    );
    cmd(c, json!({"cmd": "move", "from": "e2", "to": "e4"}));
    pump(c, |c| c.game().moves().len() == 2);
}

#[test]
fn the_game_engine_is_gone_before_the_analysis_engine_starts() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    let mut c = start(&dir);
    game_with_an_idle_engine(&dir, &mut c);
    assert_eq!(dir.pids().len(), 1);
    let game_engine = dir.pids()[0];
    assert!(!pid_gone(game_engine));
    cmd(&mut c, json!({"cmd": "back"}));
    open_in(&mut c, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    assert!(pid_gone(game_engine), "the game's engine is gone at once");
    let end = Instant::now() + Duration::from_secs(5);
    while dir.pids().len() < 2 && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dir.pids().len(), 2);
    assert!(dir.alive() <= 1);
    // While it runs the viewer ignores everything that would make the game need the engine.
    for command in [
        json!({"cmd": "continueGame"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        json!({"cmd": "restartEngine"}),
        json!({"cmd": "takeBack"}),
        json!({"cmd": "move", "from": "e2", "to": "e4"}),
        json!({"cmd": "resign"}),
    ] {
        cmd(&mut c, command);
        assert_eq!(c.state()["screen"], "review");
        assert!(dir.alive() <= 1);
    }
    wait_state(&mut c, "done");
    assert_eq!(dir.pids().len(), 2, "no third process");
}

#[test]
fn analyse_is_refused_while_stockfish_is_playing_its_move() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    // No answer for the game: the engine is still thinking.
    let mut c = start(&dir);
    go_home(&mut c);
    cmd(&mut c, json!({"cmd": "openPlay"}));
    cmd(&mut c, json!({"cmd": "setup"}));
    cmd(
        &mut c,
        json!({"cmd": "newGame", "colour": "black", "strength": 1800}),
    );
    pump(&mut c, |_| dir.gos() == 1);
    assert_eq!(c.state()["engine"], "thinking");
    cmd(&mut c, json!({"cmd": "back"}));
    open_in(&mut c, &entry);
    let s = c.state();
    assert_eq!(s["analysis"]["canStart"], false);
    assert_eq!(
        s["notice"],
        "Stockfish is playing its move. Try again in a moment."
    );
    cmd(&mut c, json!({"cmd": "analyse"}));
    assert_eq!(an_state(&c), "none");
    assert_eq!(dir.pids().len(), 1, "no second process");
}

// ---- failures ----

#[test]
fn a_crash_ends_the_analysis_keeps_the_positions_and_the_next_try_goes_on_there() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("crash"), "3").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    wait_state(&mut c, "failed");
    let s = c.state();
    assert_eq!(s["notice"], "Stockfish stopped. Tap Analyse to try again.");
    assert_eq!(s["analysis"]["done"], 2);
    assert_eq!(s["analysis"]["canStart"], true);
    assert_eq!(dir.alive(), 0);
    // Still answers touch.
    cmd(&mut c, json!({"cmd": "look", "to": "start"}));
    assert_eq!(c.state()["view"]["ply"], 0);
    // The next try: a new engine, at the position that failed.
    std::fs::remove_file(dir.side("crash")).unwrap();
    cmd(&mut c, json!({"cmd": "analyse"}));
    wait_state(&mut c, "done");
    let lines = dir.lines();
    let second_start = lines
        .iter()
        .enumerate()
        .filter(|(_, l)| *l == "setoption name Hash value 16")
        .nth(1)
        .map(|(i, _)| i)
        .unwrap();
    let first = lines[second_start..]
        .iter()
        .find(|l| l.starts_with("position "))
        .unwrap();
    let positions = entry.positions().unwrap();
    assert_eq!(*first, format!("position fen {}", fen_of(&positions[2])));
    assert_eq!(dir.pids().len(), 2);
}

#[test]
fn two_failures_in_a_row_at_one_position_do_not_loop() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("crash"), "1").unwrap();
    let mut c = open(&dir, &entry);
    for round in 1..=2 {
        cmd(&mut c, json!({"cmd": "analyse"}));
        wait_state(&mut c, "failed");
        assert_eq!(dir.gos(), round, "one go for each try, no automatic retry");
    }
    for _ in 0..20 {
        c.poll_engine();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(dir.gos(), 2);
    assert_eq!(an_state(&c), "failed");
}

#[test]
fn an_illegal_answer_ends_the_analysis_like_a_crash() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    // Position 2 gets a best move that is not legal there.
    let positions = entry.positions().unwrap();
    let fen = fen_of(&positions[2]);
    let table = dir.file_text(&dir.side("answers"));
    let table: String = table
        .lines()
        .map(|l| {
            if l.starts_with(&format!("{fen}|")) {
                format!("{fen}|0|e2e5\n")
            } else {
                format!("{l}\n")
            }
        })
        .collect();
    std::fs::write(dir.side("answers"), table).unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    wait_state(&mut c, "failed");
    assert_eq!(
        c.state()["notice"],
        "Stockfish stopped. Tap Analyse to try again."
    );
    assert_eq!(c.state()["analysis"]["done"], 2);
    assert_eq!(dir.alive(), 0);
}

// ---- the result file ----

#[test]
fn a_write_that_fails_is_shown_and_the_analysis_goes_on_in_memory() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[0]);
    // `analysis` is a plain file: nothing can be written there (CI runs as root).
    std::fs::write(dir.0.join("analysis"), b"in the way").unwrap();
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    let s = c.state();
    assert_eq!(
        s["notice"],
        "No puzzles from this game.  ·  The analysis could not be saved."
    );
    assert_eq!(s["analysis"]["marks"], 1, "the marks can be shown");
    assert_eq!(
        std::fs::read(dir.0.join("analysis")).unwrap(),
        b"in the way"
    );
}

#[test]
fn the_analysis_never_changes_the_save_or_the_archive() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[0]);
    let mut c = open(&dir, &entry);
    c.save_now();
    let watched = [
        dir.0.join("save"),
        dir.0.join("games").join(format!("{}.json", entry.id)),
    ];
    let before: Vec<_> = watched
        .iter()
        .map(|p| {
            (
                std::fs::read(p).unwrap(),
                std::fs::metadata(p).unwrap().modified().unwrap(),
            )
        })
        .collect();
    analyse_fully(&mut c);
    cmd(&mut c, json!({"cmd": "marksList"}));
    cmd(&mut c, json!({"cmd": "marksOpen", "index": 0}));
    let after: Vec<_> = watched
        .iter()
        .map(|p| {
            (
                std::fs::read(p).unwrap(),
                std::fs::metadata(p).unwrap().modified().unwrap(),
            )
        })
        .collect();
    assert_eq!(before, after);
    let games: Vec<_> = std::fs::read_dir(dir.0.join("games")).unwrap().collect();
    assert_eq!(games.len(), 1);
}

#[test]
fn the_results_of_games_that_left_the_archive_are_removed_at_start_and_after_a_game_ends() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    let folder = dir.0.join("analysis");
    std::fs::create_dir_all(&folder).unwrap();
    let orphan = folder.join("0123456789abcdef.json");
    let tmp = folder.join(format!("{}.json.tmp", entry.id));
    let mine = folder.join(format!("{}.json", entry.id));
    for p in [&orphan, &tmp, &mine] {
        std::fs::write(p, b"{}").unwrap();
    }
    let mut c = start(&dir);
    assert!(!orphan.exists() && !tmp.exists());
    assert!(mine.exists(), "the result of a game in the archive stays");
    // Another orphan appears; the end of a game cleans it up too.
    std::fs::write(&orphan, b"{}").unwrap();
    cmd(&mut c, json!({"cmd": "openPlay"}));
    cmd(&mut c, json!({"cmd": "setup"}));
    cmd(
        &mut c,
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
    );
    cmd(&mut c, json!({"cmd": "resign"}));
    assert!(!orphan.exists());
    assert!(mine.exists());
}

#[test]
fn no_network_socket_is_open_during_an_analysis() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.side("delay"), "0.1").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    pump(&mut c, |c| {
        c.state()["analysis"]["done"].as_u64().unwrap() >= 1
    });
    let inodes: Vec<String> = ["tcp", "tcp6", "udp", "udp6"]
        .iter()
        .flat_map(|t| {
            std::fs::read_to_string(format!("/proc/net/{t}"))
                .unwrap_or_default()
                .lines()
                .skip(1)
                .map(|l| l.split_whitespace().nth(9).unwrap_or("").to_string())
                .collect::<Vec<_>>()
        })
        .collect();
    for fd in std::fs::read_dir("/proc/self/fd").unwrap().flatten() {
        if let Ok(target) = std::fs::read_link(fd.path()) {
            let target = target.to_string_lossy().into_owned();
            if let Some(inode) = target
                .strip_prefix("socket:[")
                .and_then(|t| t.strip_suffix(']'))
            {
                assert!(
                    !inodes.iter().any(|i| i == inode),
                    "an internet socket is open: {target}"
                );
            }
        }
    }
}

// ---- the marks ----

/// A game of forty moves with a blunder at each ply of `bad` (all of the user's).
fn marked_game(dir: &Dir, user: Color, bad: &[usize]) -> Entry {
    let entry = archive_game(dir, user, &fixture_game());
    write_answers(dir, &entry, bad);
    entry
}

fn eleven() -> Vec<usize> {
    (0..11).map(|i| i * 6).collect()
}

fn marks_screen(c: &Controller) -> Value {
    c.state()["marksView"].clone()
}

#[test]
fn eleven_marks_make_two_pages_of_eight_and_three() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &eleven());
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    assert_eq!(c.state()["analysis"]["marks"], 11);
    cmd(&mut c, json!({"cmd": "marksList"}));
    assert_eq!(c.state()["screen"], "marks");
    let v = marks_screen(&c);
    assert_eq!(
        (v["page"].clone(), v["pages"].clone()),
        (json!(1), json!(2))
    );
    assert_eq!(v["rows"].as_array().unwrap().len(), 8);
    let first = &v["rows"][0];
    assert_eq!(first["index"], 0);
    assert!(
        first["title"].as_str().unwrap().starts_with("1. "),
        "{first}"
    );
    assert!(
        first["title"].as_str().unwrap().ends_with("??  Blunder"),
        "{first}"
    );
    assert!(
        first["detail"]
            .as_str()
            .unwrap()
            .starts_with("You had 0.0, now \u{2212}"),
        "{first}"
    );
    cmd(&mut c, json!({"cmd": "marksPage", "page": 2}));
    let v = marks_screen(&c);
    assert_eq!(v["page"], 2);
    assert_eq!(v["rows"].as_array().unwrap().len(), 3);
    assert_eq!(v["rows"][0]["index"], 8);
    // Hostile pages change nothing.
    let before = c.state();
    for page in [
        json!(0),
        json!(3),
        json!(-1),
        json!("x"),
        json!(1.5),
        json!(null),
    ] {
        cmd(&mut c, json!({"cmd": "marksPage", "page": page}));
        assert_eq!(c.state(), before, "{page}");
    }
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "review");
    assert_eq!(c.state()["view"]["mode"], "viewer");
}

#[test]
fn a_game_without_marks_has_a_list_that_says_so() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    cmd(&mut c, json!({"cmd": "marksList"}));
    let v = marks_screen(&c);
    assert_eq!(v["empty"], "No mistakes found.");
    assert_eq!(v["rows"], json!([]));
    assert_eq!(v["pages"], 1);
    assert_eq!(
        c.state()["analysis"]["counts"],
        json!({"inaccuracy": 0, "mistake": 0, "blunder": 0})
    );
}

#[test]
fn a_mark_shows_the_position_before_the_move_with_its_texts() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[2, 10]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    cmd(&mut c, json!({"cmd": "marksList"}));
    cmd(&mut c, json!({"cmd": "marksOpen", "index": 1}));
    let s = c.state();
    assert_eq!(s["screen"], "review");
    assert_eq!(s["view"]["mode"], "mistakes");
    assert_eq!(s["view"]["ply"], 10);
    let m = &s["mark"];
    assert_eq!(m["ply"], 10);
    assert_eq!(m["class"], "blunder");
    assert_eq!(m["symbol"], "??");
    assert_eq!(m["number"], 6);
    let positions = entry.positions().unwrap();
    assert_eq!(s["fen"], json!(fen_of(&positions[10])));
    assert_eq!(m["fen"], s["fen"], "the position before the move");
    let san = m["san"].as_str().unwrap();
    assert_eq!(s["status"], format!("6. {san}?? \u{2014} Blunder"));
    let best = m["bestSan"].as_str().unwrap();
    let after = m["evalAfter"].as_str().unwrap();
    assert_eq!(
        s["notice"],
        format!("Better: {best} (0.0). After your move: {after}.")
    );
    assert_eq!(m["evalBefore"], "0.0");
    assert!(after.starts_with('\u{2212}'), "{after}");
    assert_eq!(m["playedUci"], entry.moves[10]);
    // The better move is legal in that position.
    let uci: UciMove = m["bestUci"].as_str().unwrap().parse().unwrap();
    assert!(uci.to_move(&positions[10]).is_ok());
    // Previous and Next go to the neighbouring marks, and stop at the ends.
    cmd(&mut c, json!({"cmd": "marksStep", "to": "previous"}));
    assert_eq!(c.state()["mark"]["ply"], 2);
    let at_start = c.state();
    cmd(&mut c, json!({"cmd": "marksStep", "to": "previous"}));
    assert_eq!(c.state(), at_start);
    cmd(&mut c, json!({"cmd": "marksStep", "to": "next"}));
    assert_eq!(c.state()["mark"]["ply"], 10);
    let at_end = c.state();
    cmd(&mut c, json!({"cmd": "marksStep", "to": "next"}));
    assert_eq!(c.state(), at_end);
    // The evaluation bar reads the shown position for the user.
    assert_eq!(at_end["analysis"]["evaluation"]["text"], "0.0");
    assert_eq!(at_end["analysis"]["evaluation"]["percent"], 50.0);
}

#[test]
fn stepping_away_from_a_mark_hides_it_and_coming_back_shows_it_again() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[4]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    cmd(&mut c, json!({"cmd": "marksOpen", "index": 0}));
    assert!(c.state()["mark"].is_object());
    cmd(&mut c, json!({"cmd": "look", "to": "forward"}));
    let s = c.state();
    assert_eq!(s["mark"], Value::Null);
    assert_eq!(s["view"]["mode"], "mistakes");
    assert_eq!(s["view"]["ply"], 5);
    assert_eq!(s["status"], "Move 5 of 80");
    // The evaluation bar goes on, for the position shown now.
    assert!(s["analysis"]["evaluation"].is_object());
    cmd(&mut c, json!({"cmd": "look", "to": "back"}));
    assert_eq!(c.state()["mark"]["ply"], 4);
    cmd(&mut c, json!({"cmd": "back"}));
    let s = c.state();
    assert_eq!(s["view"]["mode"], "viewer");
    assert_eq!(s["view"]["ply"], 4);
    assert_eq!(s["mark"], Value::Null);
}

#[test]
fn marks_are_in_the_move_list_on_the_users_moves_only() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[4]);
    let mut c = open(&dir, &entry);
    let plain = c.state()["moves"].clone();
    analyse_fully(&mut c);
    let s = c.state();
    let moves = s["moves"].as_array().unwrap();
    assert_eq!(moves.len(), 80);
    assert_eq!(s["analysis"]["markedPlies"], json!([4]));
    for (i, m) in moves.iter().enumerate() {
        let san = plain[i].as_str().unwrap();
        if i == 4 {
            assert_eq!(m, &json!(format!("{san}??")));
        } else {
            assert_eq!(m, &plain[i], "ply {i}");
        }
    }
}

#[test]
fn black_as_the_user_gets_marks_on_black_moves_with_a_black_move_number() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::Black, &[5, 31]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    let s = c.state();
    assert_eq!(s["analysis"]["markedPlies"], json!([5, 31]));
    assert_eq!(s["analysis"]["markIndex"], Value::Null, "no mark open yet");
    cmd(&mut c, json!({"cmd": "marksOpen", "index": 0}));
    let s = c.state();
    assert_eq!(s["view"]["ply"], 5);
    assert_eq!(s["analysis"]["markIndex"], 0);
    cmd(&mut c, json!({"cmd": "look", "to": "back"}));
    assert_eq!(
        c.state()["analysis"]["markIndex"],
        0,
        "it stays while the user steps away"
    );
    cmd(&mut c, json!({"cmd": "marksStep", "to": "next"}));
    assert_eq!(c.state()["analysis"]["markIndex"], 1);
    cmd(&mut c, json!({"cmd": "marksOpen", "index": 0}));
    let s = c.state();
    assert_eq!(s["orientation"], "black", "Black at the bottom");
    let san = s["mark"]["san"].as_str().unwrap();
    assert_eq!(s["status"], format!("3\u{2026} {san}?? \u{2014} Blunder"));
    assert_eq!(s["mark"]["evalBefore"], "0.0");
    assert!(s["mark"]["evalAfter"]
        .as_str()
        .unwrap()
        .starts_with('\u{2212}'));
    // Only Black's moves are marked.
    for m in s["marks"].as_array().unwrap() {
        assert_eq!(m["ply"].as_u64().unwrap() % 2, 1);
    }
}

#[test]
fn a_hostile_marks_command_changes_nothing() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[2, 8]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    cmd(&mut c, json!({"cmd": "marksList"}));
    let list = c.state();
    for index in [
        json!(-1),
        json!(9999),
        json!("x"),
        json!(1.5),
        json!(null),
        json!(2),
        json!([0]),
    ] {
        cmd(&mut c, json!({"cmd": "marksOpen", "index": index}));
        assert_eq!(c.state(), list, "{index}");
    }
    cmd(&mut c, json!({"cmd": "marksOpen"}));
    assert_eq!(c.state(), list);
    cmd(&mut c, json!({"cmd": "marksOpen", "index": 0}));
    let open_state = c.state();
    for step in [json!("x"), json!(1), json!(null), json!("PREVIOUS")] {
        cmd(&mut c, json!({"cmd": "marksStep", "to": step}));
        assert_eq!(c.state(), open_state, "{step}");
    }
    cmd(&mut c, json!({"cmd": "marksStep"}));
    assert_eq!(c.state(), open_state);
    // Commands of the game are ignored in the mode.
    for command in [
        json!({"cmd": "move", "from": "e2", "to": "e4"}),
        json!({"cmd": "newGame", "colour": "white", "strength": 1800}),
        json!({"cmd": "takeBack"}),
        json!({"cmd": "resign"}),
        json!({"cmd": "continueGame"}),
        json!({"cmd": "marksPage", "page": 1}),
    ] {
        cmd(&mut c, command);
        assert_eq!(c.state(), open_state);
    }
}

#[test]
fn the_marks_commands_do_nothing_outside_the_viewer() {
    let dir = Dir::new();
    let mut c = start(&dir);
    let before = c.state();
    for command in [
        "analyse",
        "analysisStop",
        "marksList",
        "marksPage",
        "marksOpen",
        "marksStep",
        "marksClose",
    ] {
        cmd(
            &mut c,
            json!({"cmd": command, "index": 0, "page": 1, "to": "next"}),
        );
        assert_eq!(c.state(), before, "{command}");
    }
    assert_eq!(before["analysis"], Value::Null);
    assert_eq!(before["marks"], json!([]));
}

#[test]
fn partial_marks_show_while_the_analysis_runs() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[0]);
    std::fs::write(dir.side("delay"), "0.05").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    // A move has its mark when both of its positions are done.
    pump(&mut c, |c| c.state()["analysis"]["marks"] == 1);
    assert_eq!(an_state(&c), "running");
    cmd(&mut c, json!({"cmd": "analysisStop"}));
}

#[test]
fn the_data_for_a_puzzle_is_in_the_marks() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[6]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    let s = c.state();
    let marks = s["marks"].as_array().unwrap();
    assert_eq!(marks.len(), 1);
    let m = &marks[0];
    let fen: shakmaty::fen::Fen = m["fen"].as_str().unwrap().parse().unwrap();
    let pos: Chess = fen.into_position(shakmaty::CastlingMode::Standard).unwrap();
    for key in ["bestUci", "playedUci"] {
        let uci: UciMove = m[key].as_str().unwrap().parse().unwrap();
        assert!(uci.to_move(&pos).is_ok(), "{key}");
    }
    assert_ne!(m["bestUci"], m["playedUci"]);
}

#[test]
fn the_loop_does_not_idle_between_two_positions() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    pump(&mut c, |c| c.state()["analysis"]["done"] == 1);
    assert!(
        c.analysis.searching.is_none(),
        "the next go is still to come"
    );
    assert!(c.wait() <= super::SEARCH_WAIT, "{:?}", c.wait());
}

#[test]
fn a_failed_write_is_not_reported_for_another_game() {
    let dir = Dir::new();
    let other = archive_game(&dir, Color::White, &ucis(&["d2d4", "d7d5"]));
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[]);
    std::fs::write(dir.0.join("analysis"), b"in the way").unwrap();
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    assert_eq!(
        c.state()["notice"],
        "No puzzles from this game.  ·  The analysis could not be saved."
    );
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "recent");
    cmd(&mut c, json!({"cmd": "openGame", "id": other.id}));
    assert_eq!(c.state()["notice"], "");
}

fn saved_positions(dir: &Dir, entry: &Entry) -> usize {
    let path = dir.0.join("analysis").join(format!("{}.json", entry.id));
    std::fs::read(path)
        .ok()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
        .and_then(|v| v["positions"].as_array().map(Vec::len))
        .unwrap_or(0)
}

#[test]
fn the_result_is_written_after_every_ten_positions_and_at_shutdown() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &fixture_game());
    write_answers(&dir, &entry, &[]);
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    let done = |c: &Controller| c.state()["analysis"]["done"].as_u64().unwrap() as usize;
    pump(&mut c, |c| done(c) == 9);
    assert_eq!(saved_positions(&dir, &entry), 0, "nothing before ten");
    pump(&mut c, |c| done(c) == 13);
    assert_eq!(
        saved_positions(&dir, &entry),
        10,
        "what a killed backend leaves"
    );
    c.shutdown();
    assert_eq!(saved_positions(&dir, &entry), 13);
}

// ---- puzzles from mistakes (`local-puzzles` section 10) ----

/// The fake engine's second lines: `(ply, score, move)`; `score` is `cp` or `mate` text.
fn write_second(dir: &Dir, entry: &Entry, lines: &[(usize, &str, Option<&str>)]) {
    let positions = entry.positions().unwrap();
    let mut table = String::new();
    for (ply, score, mv) in lines {
        let pos = &positions[*ply];
        let played = entry.moves.get(*ply).cloned().unwrap_or_default();
        let first = other_move(pos, &played);
        let second = mv
            .map(String::from)
            .unwrap_or_else(|| other_move(pos, &first));
        table.push_str(&format!("{}|{score}|{second}\n", fen_of(pos)));
    }
    std::fs::write(dir.side("second"), table).unwrap();
}

fn mine_ids(c: &Controller) -> Vec<String> {
    c.puzzles
        .mine()
        .puzzles
        .iter()
        .map(|p| p.id.clone())
        .collect()
}

fn mine_file(dir: &Dir) -> PathBuf {
    dir.0.join("puzzles").join("mine.json")
}

/// A game of six plies with the user's blunder at `bad` and the engine's table for it, whose
/// second lines are `second`.
fn blundered(dir: &Dir, bad: &[usize], second: &[(usize, &str, Option<&str>)]) -> Entry {
    let entry = archive_game(dir, Color::White, &ucis(&GAME6));
    write_answers(dir, &entry, bad);
    write_second(dir, &entry, second);
    entry
}

#[test]
fn an_only_move_becomes_a_puzzle_and_the_notice_says_so() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[2], &[(2, "-300", None)]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    let mine = c.puzzles.mine().puzzles.clone();
    assert_eq!(mine.len(), 1);
    let p = &mine[0];
    let positions = entry.positions().unwrap();
    assert_eq!(p.fen, fen_of(&positions[2]));
    assert_eq!(p.played, "g1f3");
    assert_eq!(p.best, other_move(&positions[2], "g1f3"));
    assert_eq!(p.line, std::slice::from_ref(&p.best));
    assert_eq!(p.last_san.as_deref(), Some("e5"));
    assert_eq!((p.ply, p.game_id.as_str()), (2, entry.id.as_str()));
    assert_eq!(c.state()["notice"], "1 puzzle from this game.");
    assert!(c
        .puzzles
        .mine_processed(&entry.id, &crate::analysis::store::digest(&entry)));
    assert!(mine_file(&dir).exists());
    // The two-line search was asked for with MultiPV 2, and the engine went.
    let lines = dir.lines();
    assert!(lines.contains(&"setoption name MultiPV value 2".to_string()));
    assert_eq!(dir.gos(), 7 + 1, "seven positions and one second search");
    assert!(wait_gone_all(&dir));
}

#[test]
fn two_good_moves_make_no_puzzle_and_the_game_is_processed_all_the_same() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[2], &[(2, "-10", None)]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    assert!(mine_ids(&c).is_empty());
    assert_eq!(c.state()["notice"], "No puzzles from this game.");
    assert!(c
        .puzzles
        .mine_processed(&entry.id, &crate::analysis::store::digest(&entry)));
}

#[test]
fn a_second_line_that_walks_into_a_mate_makes_a_puzzle() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[2], &[(2, "mate-2", None)]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    assert_eq!(mine_ids(&c).len(), 1);
}

#[test]
fn a_position_that_was_lost_already_is_not_searched_again() {
    let dir = Dir::new();
    let entry = archive_game(&dir, Color::White, &ucis(&GAME6));
    write_answers(&dir, &entry, &[2]);
    // About 19 % before the blunder (−400 cp), about 2 % after it (the opponent at +1000).
    let positions = entry.positions().unwrap();
    let mut table = std::fs::read_to_string(dir.side("answers")).unwrap();
    let before = fen_of(&positions[2]);
    let after = fen_of(&positions[3]);
    table = table
        .lines()
        .map(|l| {
            if l.starts_with(&format!("{before}|")) {
                let best = l.rsplit('|').next().unwrap();
                format!("{before}|-400|{best}")
            } else if l.starts_with(&format!("{after}|")) {
                let best = l.rsplit('|').next().unwrap();
                format!("{after}|1000|{best}")
            } else {
                l.to_string()
            }
        })
        .collect::<Vec<_>>()
        .join("\n");
    std::fs::write(dir.side("answers"), table + "\n").unwrap();
    write_second(&dir, &entry, &[(2, "-900", None)]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    assert_eq!(c.state()["analysis"]["marks"], 1, "the blunder is marked");
    assert!(mine_ids(&c).is_empty());
    assert_eq!(dir.gos(), 7, "no second search");
    assert_eq!(c.state()["notice"], "No puzzles from this game.");
}

#[test]
fn the_same_position_from_a_second_game_is_stored_once() {
    let dir = Dir::new();
    let first = blundered(&dir, &[0], &[(0, "-300", None)]);
    let mut c = open(&dir, &first);
    analyse_fully(&mut c);
    assert_eq!(mine_ids(&c).len(), 1);
    // Another game that starts the same way and blunders in the same position.
    let other = archive_game(
        &dir,
        Color::White,
        &ucis(&["e2e4", "e7e5", "g1f3", "b8c6", "f1c4", "a7a6"]),
    );
    write_answers(&dir, &other, &[0]);
    write_second(&dir, &other, &[(0, "-300", None)]);
    cmd(&mut c, json!({"cmd": "back"}));
    c.recent = archive::list(&dir.0);
    open_in(&mut c, &other);
    analyse_fully(&mut c);
    assert_eq!(mine_ids(&c).len(), 1, "no second puzzle");
    assert_eq!(c.state()["notice"], "No puzzles from this game.");
}

#[test]
fn a_game_that_was_processed_is_not_searched_again_after_a_restart() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[2], &[(2, "-300", None)]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    let gos = dir.gos();
    drop(c);
    let mut c = {
        let mut c = start(&dir);
        open_in(&mut c, &entry);
        c
    };
    let a = c.state()["analysis"].clone();
    assert_eq!(
        (a["state"].as_str(), a["canStart"].as_bool()),
        (Some("done"), Some(false))
    );
    cmd(&mut c, json!({"cmd": "analyse"}));
    assert_eq!(an_state(&c), "done");
    assert_eq!(dir.gos(), gos, "no search");
    assert_eq!(mine_ids(&c).len(), 1);
}

#[test]
fn stop_keeps_the_puzzles_made_and_analyse_goes_on_with_the_step() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[0, 2], &[(0, "-300", None), (2, "-300", None)]);
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    // The positions first, then the step: wait until it has made its first puzzle.
    pump(&mut c, |c| {
        c.analysis.making.as_ref().is_some_and(|m| m.done() >= 1)
    });
    cmd(&mut c, json!({"cmd": "analysisStop"}));
    assert_eq!(an_state(&c), "stopped");
    assert_eq!(
        c.state()["notice"],
        "Making puzzles stopped at 1 of 2. Tap Analyse to go on."
    );
    assert_eq!(mine_ids(&c).len(), 1, "what was made stays");
    assert!(!c
        .puzzles
        .mine_processed(&entry.id, &crate::analysis::store::digest(&entry)));
    assert_eq!(c.state()["analysis"]["canStart"], true);
    // The file on disk has it too.
    assert!(std::fs::read_to_string(mine_file(&dir))
        .unwrap()
        .contains(&entry.id));
    // `Analyse` on the complete result goes straight to the step: no position is searched again.
    let gos = dir.gos();
    cmd(&mut c, json!({"cmd": "analyse"}));
    wait_state(&mut c, "done");
    assert_eq!(dir.gos() - gos, 2, "the two positions of the step only");
    assert_eq!(mine_ids(&c).len(), 2);
    assert!(c
        .puzzles
        .mine_processed(&entry.id, &crate::analysis::store::digest(&entry)));
    assert!(wait_gone_all(&dir));
}

#[test]
fn an_engine_that_crashes_while_making_puzzles_keeps_what_was_made_and_the_analysis() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[0, 2], &[(0, "-300", None), (2, "-300", None)]);
    // Seven searches for the positions, the first of the step, then the crash at the second.
    std::fs::write(dir.side("crash"), "9").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    wait_state(&mut c, "failed");
    assert_eq!(
        c.state()["notice"],
        "Stockfish stopped. Tap Analyse to try again."
    );
    assert_eq!(mine_ids(&c).len(), 1);
    assert_eq!(saved_positions(&dir, &entry), 7, "no position is lost");
    assert!(!c
        .puzzles
        .mine_processed(&entry.id, &crate::analysis::store::digest(&entry)));
    assert!(wait_gone_all(&dir));
    // Tap Analyse again: the step is made again (the engine does not crash now).
    std::fs::remove_file(dir.side("crash")).unwrap();
    cmd(&mut c, json!({"cmd": "analyse"}));
    wait_state(&mut c, "done");
    assert_eq!(mine_ids(&c).len(), 2);
}

#[test]
fn no_puzzle_is_made_while_a_lichess_game_is_open() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[2], &[(2, "-300", None)]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    // Make the result complete but not processed again.
    c.puzzles.forget_processed();
    let gos = dir.gos();
    c.begin_lock(crate::lichess::marker::Marker::seeking(
        10,
        5,
        false,
        1_800_000_000,
    ))
    .expect("a marker");
    let a = c.state()["analysis"].clone();
    assert_eq!(a["state"], "done", "the step is closed");
    assert_eq!(a["canStart"], false);
    cmd(&mut c, json!({"cmd": "analyse"}));
    c.poll_engine();
    assert_eq!(an_state(&c), "done");
    assert_eq!(dir.gos(), gos);
    assert!(wait_gone_all(&dir), "no engine process");
    // Opened again, the step is there.
    c.lock = None;
    assert_eq!(c.state()["analysis"]["state"], "partial");
}

#[test]
fn a_lichess_game_that_opens_during_the_step_stops_it_and_ends_the_engine() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[0, 2], &[(0, "-300", None), (2, "-300", None)]);
    std::fs::write(dir.side("delay"), "0.3").unwrap();
    let mut c = open(&dir, &entry);
    cmd(&mut c, json!({"cmd": "analyse"}));
    pump(&mut c, |c| c.analysis.making.is_some());
    c.begin_lock(crate::lichess::marker::Marker::seeking(
        10,
        5,
        false,
        1_800_000_000,
    ))
    .expect("a marker");
    pump(&mut c, |c| an_state(c) == "stopped");
    assert!(wait_gone_all(&dir));
}

#[test]
fn a_puzzle_stays_when_its_game_leaves_the_archive_and_is_offered_under_my_mistakes() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[2], &[(2, "-300", None)]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    drop(c);
    std::fs::remove_file(dir.0.join("games").join(format!("{}.json", entry.id))).unwrap();
    let _ = std::fs::remove_dir_all(dir.0.join("analysis"));
    let mut c = start(&dir);
    cmd(&mut c, json!({"cmd": "openPractice"}));
    cmd(&mut c, json!({"cmd": "puzzles"}));
    cmd(
        &mut c,
        json!({"cmd": "puzzleChoose", "source": "mine", "difficulty": "easy", "theme": "any"}),
    );
    let s = c.state();
    assert_eq!(s["puzzles"]["matching"], 1);
    assert_eq!(s["puzzles"]["countLine"], "1 puzzle · 0 solved · 0 failed");
    assert_eq!(s["puzzles"]["canStart"], true);
}

/// A puzzle from a mistake on the screen: made from the blunder at ply 2 of `GAME6`.
fn mine_puzzle_open(dir: &Dir) -> (Controller, String, String) {
    let entry = blundered(dir, &[2], &[(2, "-300", None)]);
    let mut c = open(dir, &entry);
    analyse_fully(&mut c);
    let best = c.puzzles.mine().puzzles[0].best.clone();
    go_home(&mut c);
    cmd(&mut c, json!({"cmd": "openPractice"}));
    cmd(&mut c, json!({"cmd": "puzzles"}));
    cmd(
        &mut c,
        json!({"cmd": "puzzleChoose", "source": "mine", "difficulty": "easy", "theme": "any"}),
    );
    cmd(&mut c, json!({"cmd": "puzzleStart"}));
    assert_eq!(c.state()["screen"], "localPuzzle");
    (c, best, "g1f3".to_string())
}

fn uci_move(c: &mut Controller, uci: &str) {
    cmd(
        c,
        json!({"cmd": "move", "from": &uci[0..2], "to": &uci[2..4]}),
    );
}

#[test]
fn a_puzzle_from_a_mistake_starts_before_the_mistake_and_the_best_move_solves_it() {
    let dir = Dir::new();
    let (mut c, best, _) = mine_puzzle_open(&dir);
    let s = c.state();
    assert_eq!(
        s["status"],
        "Black played e5. Find the best move for White."
    );
    assert_eq!(s["userColour"], "white");
    assert_eq!(s["puzzle"]["source"], "mine");
    assert_eq!(s["puzzle"]["info"], "From your game");
    uci_move(&mut c, &best);
    let s = c.state();
    assert_eq!(s["status"], "Solved!");
    let info = s["puzzle"]["info"].as_str().unwrap();
    assert!(info.starts_with("From your game · Line: "), "{info}");
    assert_eq!(s["puzzle"]["counts"], json!({"solved": 1, "failed": 0}));
}

#[test]
fn the_move_that_was_the_mistake_and_a_good_but_different_move_are_not_the_solution() {
    let dir = Dir::new();
    let (mut c, best, played) = mine_puzzle_open(&dir);
    uci_move(&mut c, &played);
    assert_eq!(c.state()["status"], "Not the solution. Try again.");
    assert_eq!(
        c.state()["puzzle"]["counts"],
        json!({"solved": 0, "failed": 1})
    );
    // Another legal move: neither the stored best move nor the played one.
    let pos = c.puzzles.solver_position().unwrap().0;
    let other = pos
        .legal_moves()
        .into_iter()
        .map(|m| UciMove::from_standard(m).to_string())
        .find(|m| *m != best && *m != played && !m.starts_with("d1h5"))
        .unwrap();
    cmd(&mut c, json!({"cmd": "puzzleRetry"}));
    uci_move(&mut c, &other);
    assert_eq!(c.state()["status"], "Not the solution. Try again.");
    assert_eq!(dir.gos(), 7 + 1, "the engine was not asked");
}

#[test]
fn puzzles_from_mistakes_open_no_network_connection() {
    // The code path has no HTTP client: nothing in `puzzle/` or `controller/analysis.rs` names a
    // socket or a URL, and the whole step runs offline in the tests above.
    for file in [
        "src/puzzle/mine.rs",
        "src/puzzle/maker.rs",
        "src/puzzle/session.rs",
        "src/controller/analysis.rs",
    ] {
        let text =
            std::fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join(file)).unwrap();
        for word in [
            "TcpStream",
            "UdpSocket",
            "http://",
            "https://",
            "lichess.org",
        ] {
            assert!(!text.contains(word), "{file} mentions {word}");
        }
    }
}

#[test]
fn a_puzzle_list_that_cannot_be_written_is_said_in_the_notice() {
    let dir = Dir::new();
    let entry = blundered(&dir, &[2], &[(2, "-300", None)]);
    // A plain file where the folder of the list should be: no write can succeed, also as root.
    std::fs::write(dir.0.join("puzzles"), b"in the way").unwrap();
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    assert_eq!(
        c.state()["notice"],
        "1 puzzle from this game.  ·  Your puzzles could not be saved."
    );
    assert_eq!(mine_ids(&c).len(), 1, "the puzzle is in memory");
}

// menu-navigation 2.3: Back from the marks list returns to the viewer
#[test]
fn back_from_the_marks_returns_to_the_viewer() {
    let dir = Dir::new();
    let entry = marked_game(&dir, Color::White, &[4]);
    let mut c = open(&dir, &entry);
    analyse_fully(&mut c);
    cmd(&mut c, json!({"cmd": "marksList"}));
    assert_eq!(c.state()["screen"], "marks");
    cmd(&mut c, json!({"cmd": "back"}));
    assert_eq!(c.state()["screen"], "review");
}
