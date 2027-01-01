//! The analysis of an archived game in the controller (change `game-analysis`): the commands
//! `analyse`, `analysisStop`, `marksList`, `marksPage`, `marksOpen`, `marksStep` and
//! `marksClose`, the engine that scores one position per loop turn, the saving of the result,
//! and the fields of the state. The rules are in `crate::analysis`; this file only joins them
//! to the loop. Nothing here touches the saved game or the archive.

use std::time::Instant;

use serde_json::{json, Map, Value};

use super::{Controller, Review, Screen};
use crate::analysis::marks::{self, Mark};
use crate::analysis::run::{Run, RunState};
use crate::analysis::store::{self, AnalysisFile, Loaded};
use crate::analysis::SAVE_EVERY;
use crate::engine::{analysis_config, available_engine, Engine, EngineEvent};
use crate::game::EngineState;
use crate::puzzle::maker::{Maker, MakerState};
use crate::texts;

/// Rows of one page of the list of marks.
const MARKS_PAGE_SIZE: usize = 8;
/// The loop looks at the engine this often while a search is in flight (the engine's output
/// does not wake it).
pub(super) const SEARCH_WAIT: std::time::Duration = std::time::Duration::from_millis(20);

/// How the viewer shows the game.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Mode {
    #[default]
    Viewer,
    /// A mark is open: its position, arrows and numbers.
    Mistakes,
}

/// What the viewer knows of the analysis of its game.
#[derive(Default)]
pub(super) struct ReviewAnalysis {
    /// The good result of this game, as far as it goes.
    file: Option<AnalysisFile>,
    marks: Vec<Mark>,
    mode: Mode,
    /// The mark open in Mistakes mode (an index of `marks`).
    mark: usize,
    /// The page of the list, from 1.
    page: usize,
}

impl ReviewAnalysis {
    /// Whether the viewer is at a marked move (Mistakes mode).
    pub(super) fn mistakes_mode(&self) -> bool {
        self.mode == Mode::Mistakes
    }

    /// Leave Mistakes mode: back to the plain viewer.
    pub(super) fn close_marks(&mut self) {
        self.mode = Mode::Viewer;
    }

    /// Read the result of `entry` from its file (a stale or damaged one is not used).
    pub(super) fn load(dir: &std::path::Path, entry: &crate::archive::Entry) -> ReviewAnalysis {
        let mut a = ReviewAnalysis::default();
        if let Loaded::Good(file) = store::load(dir, entry) {
            a.set_file(entry, file);
        }
        a
    }

    fn set_file(&mut self, entry: &crate::archive::Entry, file: AnalysisFile) {
        self.marks = marks::marks(entry, &file, entry.colour.color());
        self.file = Some(file);
        self.mark = self.mark.min(self.marks.len().saturating_sub(1));
    }
}

impl ReviewAnalysis {
    /// The marked moves as the export's mistake pages take them, with what each cost. Empty
    /// without a good result for the game.
    pub(super) fn mistake_pages(&self) -> Vec<crate::export::MistakePage> {
        let Some(file) = self.file.as_ref() else {
            return Vec::new();
        };
        self.marks
            .iter()
            .filter_map(|m| {
                let before = file.positions.get(m.ply)?.score()?;
                let after = file.positions.get(m.ply + 1)?.score()?;
                Some(crate::export::MistakePage {
                    number: m.number,
                    black: m.black,
                    class: marks::class_name(m.class).to_string(),
                    symbol: m.class.symbol().to_string(),
                    san: m.san.clone(),
                    best_san: m.best_san.clone(),
                    eval_before: m.eval_before.clone(),
                    eval_after: m.eval_after.clone(),
                    played_uci: m.played_uci.clone(),
                    best_uci: m.best_uci.clone(),
                    fen: m.fen.clone(),
                    drop: crate::analysis::score::drop(before, after),
                })
            })
            .collect()
    }
}

/// The engine of an analysis and the run that uses it. Both belong to the viewer's game.
#[derive(Default)]
pub(super) struct Session {
    run: Option<Run>,
    /// The analysis engine: owned until the run ends, then killed; after `Stop` it stays until
    /// it has answered `stop` (or the engine gives up on it).
    engine: Option<Engine>,
    /// The search in flight: the position, its token and when it started.
    searching: Option<(usize, u64, Instant)>,
    token: u64,
    /// Positions recorded since the last write.
    unsaved: usize,
    /// The last write of the result failed.
    save_failed: bool,
    /// The step that makes puzzles from the marks of a complete result (`local-puzzles`): after
    /// the last position, or on `Analyse` for a complete result whose game was not processed.
    making: Option<Maker>,
    /// What the last finished step made, as the notice shows it.
    made_note: Option<String>,
}

impl Session {
    /// The analysis owns an engine process now.
    pub(super) fn owns_engine(&self) -> bool {
        self.engine.is_some()
    }

    fn running(&self) -> bool {
        self.run
            .as_ref()
            .is_some_and(|r| r.state() == RunState::Running)
            || self.making_running()
    }

    fn making_running(&self) -> bool {
        self.making
            .as_ref()
            .is_some_and(|m| m.state() == MakerState::Running)
    }

    /// The loop has to look at the engine soon.
    pub(super) fn busy(&self) -> bool {
        self.running() || self.engine.as_ref().is_some_and(Engine::stopping)
    }

    pub(super) fn due_in(&self) -> Option<std::time::Duration> {
        self.engine.as_ref().and_then(Engine::due_in)
    }

    /// End the engine at once.
    pub(super) fn kill(&mut self) {
        if let Some(mut engine) = self.engine.take() {
            engine.kill();
        }
        self.searching = None;
    }
}

/// Why `Analyse` cannot start.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Blocker {
    NoMoves,
    Lichess,
    NoEngine,
    /// The game's engine is computing its reply.
    Busy,
}

impl Blocker {
    fn text(self) -> Option<&'static str> {
        match self {
            Blocker::NoMoves => None,
            Blocker::Lichess => Some(texts::ANALYSIS_LICHESS_OPEN),
            Blocker::NoEngine => Some(texts::ANALYSIS_NO_ENGINE),
            Blocker::Busy => Some(texts::ANALYSIS_ENGINE_BUSY),
        }
    }
}

impl Controller {
    /// No local engine while a Lichess game, seek or puzzle is open or a lock marker exists.
    pub(in crate::controller) fn lichess_open(&self) -> bool {
        self.lichess_mode()
    }

    /// The engine may run for an analysis (asked before the start and before every `go`).
    fn engine_allowed(&self) -> bool {
        !self.lichess_open()
    }

    fn blocker(&self, r: &Review) -> Option<Blocker> {
        if r.entry.moves.is_empty() {
            Some(Blocker::NoMoves)
        } else if !self.engine_allowed() {
            Some(Blocker::Lichess)
        } else if available_engine(&self.settings.engine_path.to_string_lossy()).is_none()
            && self.settings.engine_args.is_empty()
        {
            Some(Blocker::NoEngine)
        } else if self.game.status() == crate::game::Status::Playing
            && self.game.engine() == EngineState::Thinking
        {
            Some(Blocker::Busy)
        } else {
            None
        }
    }

    /// `none`, `running`, `partial`, `done`, `stopped` or `failed`.
    fn analysis_state(&self, r: &Review) -> &'static str {
        match self.analysis.making.as_ref().map(Maker::state) {
            Some(MakerState::Running) => return "running",
            Some(MakerState::Failed) => return "failed",
            Some(MakerState::Stopped) => return "stopped",
            Some(MakerState::Done) | None => {}
        }
        // A complete result whose puzzles are still to be made can be started again.
        let complete = if self.puzzle_step_open(r) {
            "partial"
        } else {
            "done"
        };
        match self.analysis.run.as_ref().map(Run::state) {
            Some(RunState::Running) => "running",
            Some(RunState::Stopped) => "stopped",
            Some(RunState::Failed) => "failed",
            Some(RunState::Done) => complete,
            None => match &r.an.file {
                None => "none",
                Some(f) if f.is_complete() => complete,
                Some(_) => "partial",
            },
        }
    }

    /// The result of the viewer's game is complete, the game has not been turned into puzzles,
    /// and there is something to search: `Analyse` goes on with the puzzle step. Never while a
    /// Lichess game is open (then nothing is read or started).
    fn puzzle_step_open(&self, r: &Review) -> bool {
        let Some(file) = r.an.file.as_ref().filter(|f| f.is_complete()) else {
            return false;
        };
        !self.lichess_open()
            && !self
                .puzzles
                .mine_processed(&r.entry.id, &store::digest(&r.entry))
            && !crate::puzzle::maker::candidates(&r.entry, file).is_empty()
    }

    // ---- leaving, stopping ----

    /// Close the viewer: a running analysis stops as with `Stop`, saves and its engine goes.
    pub(super) fn leave_review(&mut self) {
        self.end_run(RunState::Stopped, true);
        self.analysis = Session::default();
        self.review = None;
    }

    /// End the run (`Stopped` or `Failed`), save what is done, and let the engine go: at once
    /// with `kill`, else after it has answered `stop`.
    fn end_run(&mut self, how: RunState, kill: bool) {
        if let Some(run) = self.analysis.run.as_mut() {
            match how {
                RunState::Failed => run.fail(),
                _ => run.stop(),
            }
        }
        if let Some(maker) = self.analysis.making.as_mut() {
            match how {
                RunState::Failed => maker.fail(),
                _ => maker.stop(),
            }
            // The puzzles made so far stay; the game is not processed.
            self.puzzles.save_mine();
        }
        if let Some(engine) = self.analysis.engine.as_mut() {
            let _ = engine.abort_search();
        }
        self.analysis.searching = None;
        let run_open = self
            .analysis
            .run
            .as_ref()
            .is_some_and(|r| r.state() != RunState::Done);
        if run_open || self.analysis.unsaved > 0 {
            self.save_result();
        }
        if kill || how == RunState::Failed {
            self.analysis.kill();
        }
    }

    /// Write the result as it stands. A failure is remembered (the notice) and the run goes on
    /// in memory.
    fn save_result(&mut self) {
        let Some(run) = self.analysis.run.as_ref() else {
            return;
        };
        self.analysis.unsaved = 0;
        if run.file().positions.is_empty() {
            return;
        }
        self.analysis.save_failed = !store::write_reported(&self.settings.data_dir, run.file());
    }

    /// Show what the run has so far in the viewer.
    fn refresh_review(&mut self) {
        let (Some(run), Some(r)) = (self.analysis.run.as_ref(), self.review.as_mut()) else {
            return;
        };
        if run.file().id == r.entry.id {
            let file = run.file().clone();
            r.an.set_file(&r.entry.clone(), file);
        }
    }

    /// Delete the leftovers of a crash and the results of games that are not in the archive.
    pub(super) fn clean_analysis(&self) {
        if !self.recent.unreadable {
            store::clean(&self.settings.data_dir, |id| {
                self.recent.games.iter().any(|g| g.id == id)
            });
        }
    }

    // ---- commands ----

    pub(super) fn analyse_command(&mut self) {
        let Some(r) = self
            .review
            .as_ref()
            .filter(|_| self.screen == Screen::Review)
        else {
            return;
        };
        if self.analysis.running() || self.blocker(r).is_some() {
            return;
        }
        if matches!(self.analysis_state(r), "done") {
            return;
        }
        // A complete result: straight to the puzzle step.
        if r.an.file.as_ref().is_some_and(AnalysisFile::is_complete) {
            if self.puzzle_step_open(r) {
                let (entry, file) = (r.entry.clone(), r.an.file.clone());
                if let Some(file) = file {
                    self.analysis.save_failed = false;
                    self.launch_making(entry, file);
                }
            }
            return;
        }
        // The saved partial result, or a new one (a stale or damaged file is replaced).
        let existing = r.an.file.clone();
        let Some(mut run) = Run::new(&r.entry, existing, "Stockfish") else {
            return;
        };
        let mut cfg = analysis_config(self.settings.engine_path.clone());
        cfg.args = self.settings.engine_args.clone();
        if !self.analysis.engine.as_ref().is_some_and(Engine::is_alive) {
            // One engine at a time: the game's engine goes before the analysis engine starts.
            self.analysis.engine = Engine::start_exclusive(cfg, self.engine.as_mut()).ok();
        }
        if !self.analysis.engine.as_ref().is_some_and(Engine::is_alive) {
            run.fail();
            self.analysis.kill();
        }
        self.analysis.searching = None;
        self.analysis.unsaved = 0;
        self.analysis.save_failed = false;
        self.analysis.run = Some(run);
    }

    pub(super) fn analysis_stop(&mut self) {
        if self.analysis.running() {
            self.end_run(RunState::Stopped, false);
        }
    }

    pub(super) fn marks_command(&mut self, cmd: &str, command: &Map<String, Value>) {
        let number = |key: &str| {
            command
                .get(key)
                .and_then(Value::as_u64)
                .and_then(|n| usize::try_from(n).ok())
        };
        let screen = self.screen;
        let Some(r) = self.review.as_mut() else {
            return;
        };
        match (cmd, screen) {
            ("marksList", Screen::Review) if r.an.file.is_some() => {
                r.an.page = 1;
                self.screen = Screen::Marks;
            }
            ("marksPage", Screen::Marks) => {
                let pages = r.an.marks.len().div_ceil(MARKS_PAGE_SIZE).max(1);
                match number("page").filter(|p| (1..=pages).contains(p)) {
                    Some(p) => r.an.page = p,
                    None => eprintln!("paperchess: ignored `marksPage` outside the list"),
                }
            }
            ("marksOpen", Screen::Marks | Screen::Review) => {
                match number("index").and_then(|i| r.an.marks.get(i).map(|m| (i, m.ply))) {
                    Some((index, ply)) => {
                        r.an.mark = index;
                        r.an.mode = Mode::Mistakes;
                        r.ply = ply;
                        self.screen = Screen::Review;
                    }
                    None => {
                        eprintln!("paperchess: ignored `marksOpen` for a mark that is not there")
                    }
                }
            }
            ("marksStep", Screen::Review) if r.an.mode == Mode::Mistakes => {
                let to = match command.get("to").and_then(Value::as_str) {
                    Some("previous") => r.an.mark.checked_sub(1),
                    Some("next") => Some(r.an.mark + 1),
                    _ => None,
                };
                match to.and_then(|i| r.an.marks.get(i).map(|m| (i, m.ply))) {
                    Some((index, ply)) => {
                        r.an.mark = index;
                        r.ply = ply;
                    }
                    None => eprintln!("paperchess: ignored a `marksStep` that goes nowhere"),
                }
            }
            ("marksClose", Screen::Marks | Screen::Review) => {
                r.an.mode = Mode::Viewer;
                self.screen = Screen::Review;
            }
            _ => eprintln!("paperchess: ignored {cmd:?} outside the marks"),
        }
    }

    // ---- the loop ----

    /// One look at the analysis, once per loop turn: ask for the next position, take the
    /// engine's answer, save. Never waits for the engine. `true` when the state changed.
    pub(super) fn pump_analysis(&mut self) -> bool {
        if !self.analysis.running() {
            // After `Stop`: let the engine answer `stop`, then it goes.
            if let Some(engine) = self.analysis.engine.as_mut() {
                let _ = engine.next_event(std::time::Duration::ZERO);
                if !engine.stopping() {
                    self.analysis.kill();
                }
            }
            return false;
        }
        if !self.engine_allowed() {
            self.end_run(RunState::Stopped, true);
            return true;
        }
        if self.analysis.making_running() {
            return self.pump_making();
        }
        let Some(engine) = self.analysis.engine.as_mut() else {
            self.end_run(RunState::Failed, true);
            return true;
        };
        let Some((index, token, started)) = self.analysis.searching else {
            let Some(run) = self.analysis.run.as_mut() else {
                return false;
            };
            return match run.next_request() {
                Some(request) => {
                    self.analysis.token += 1;
                    let token = self.analysis.token;
                    if engine.analyse(token, &request.fen).is_ok() {
                        self.analysis.searching = Some((request.index, token, Instant::now()));
                        false
                    } else {
                        self.end_run(RunState::Failed, true);
                        true
                    }
                }
                None => {
                    // Every position has its evaluation.
                    self.finish_run();
                    true
                }
            };
        };
        match engine.next_event(std::time::Duration::ZERO) {
            None => false,
            Some(EngineEvent::Scored {
                token: t,
                best,
                score,
                pv,
                ..
            }) if t == token => {
                let took = started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64;
                let recorded = self
                    .analysis
                    .run
                    .as_mut()
                    .is_some_and(|run| run.record(index, score, &best, &pv, took));
                self.analysis.searching = None;
                if !recorded {
                    self.end_run(RunState::Failed, true);
                    return true;
                }
                self.analysis.unsaved += 1;
                self.refresh_review();
                let finished = self
                    .analysis
                    .run
                    .as_mut()
                    .is_some_and(|run| run.next_request().is_none());
                if finished {
                    self.finish_run();
                } else if self.analysis.unsaved >= SAVE_EVERY {
                    self.save_result();
                }
                true
            }
            // An answer of a search that was dropped.
            Some(EngineEvent::Scored { .. } | EngineEvent::BestMove { .. }) => false,
            Some(EngineEvent::Failed { .. } | EngineEvent::Died { .. }) => {
                self.end_run(RunState::Failed, true);
                true
            }
        }
    }

    /// The last position is in: save, and go on with the puzzles from the mistakes. The engine
    /// goes when there is nothing more to search.
    fn finish_run(&mut self) {
        self.save_result();
        self.refresh_review();
        let made = self
            .analysis
            .run
            .as_ref()
            .map(|run| run.file().clone())
            .zip(self.review.as_ref().map(|r| r.entry.clone()))
            .filter(|(file, entry)| file.id == entry.id);
        match made {
            Some((file, entry)) => self.launch_making(entry, file),
            None => self.analysis.kill(),
        }
        self.refresh_review();
    }

    // ---- the puzzles from the mistakes (`local-puzzles`) ----

    /// Start the step that makes puzzles from the marks of a complete analysis. A game with no
    /// position to search is processed at once, with no engine.
    fn launch_making(&mut self, entry: crate::archive::Entry, file: AnalysisFile) {
        self.analysis.made_note = None;
        self.analysis.searching = None;
        let mut maker = Maker::new(&entry, &file);
        if maker.state() == MakerState::Done {
            self.analysis.making = Some(maker);
            self.finish_making();
            return;
        }
        if !self.engine_allowed() {
            self.analysis.kill();
            return;
        }
        if !self.analysis.engine.as_ref().is_some_and(Engine::is_alive) {
            let mut cfg = analysis_config(self.settings.engine_path.clone());
            cfg.args = self.settings.engine_args.clone();
            // One engine at a time: the game's engine goes before the analysis engine starts.
            self.analysis.engine = Engine::start_exclusive(cfg, self.engine.as_mut()).ok();
        }
        if !self.analysis.engine.as_ref().is_some_and(Engine::is_alive) {
            maker.fail();
            self.analysis.kill();
        }
        self.analysis.making = Some(maker);
    }

    /// Every position was searched: the game is processed, the list is written, the engine goes.
    fn finish_making(&mut self) {
        let Some(maker) = self.analysis.making.take() else {
            return;
        };
        self.puzzles.mark_mine_processed(&maker.game_id, &maker.fnv);
        let saved = self.puzzles.save_mine();
        let mut note = texts::puzzles_from_game(maker.made());
        if !saved {
            note.push_str(texts::NOTICE_SEPARATOR);
            note.push_str(texts::PUZZLES_NOT_SAVED);
        }
        self.analysis.made_note = Some(note);
        self.analysis.kill();
        self.refresh_review();
    }

    /// One look at the step: ask for the next position, take the answer of the two-line search.
    /// Never waits for the engine. `true` when the state changed.
    fn pump_making(&mut self) -> bool {
        let Some(engine) = self.analysis.engine.as_mut() else {
            self.end_run(RunState::Failed, true);
            return true;
        };
        let Some((index, token, _)) = self.analysis.searching else {
            let Some(maker) = self.analysis.making.as_ref() else {
                return false;
            };
            return match maker.next_request() {
                Some((index, fen)) => {
                    self.analysis.token += 1;
                    let token = self.analysis.token;
                    if engine.analyse_lines(token, &fen, 2).is_ok() {
                        self.analysis.searching = Some((index, token, Instant::now()));
                        false
                    } else {
                        self.end_run(RunState::Failed, true);
                        true
                    }
                }
                None => {
                    self.finish_making();
                    true
                }
            };
        };
        match engine.next_event(std::time::Duration::ZERO) {
            None => false,
            Some(EngineEvent::Scored {
                token: t,
                best,
                score,
                pv,
                second,
                ..
            }) if t == token => {
                self.analysis.searching = None;
                let made = self.analysis.making.as_mut().and_then(|maker| {
                    maker.record(index, &best, score, &pv, second.map(|line| line.score))
                });
                if let Some(puzzle) = made {
                    if self.puzzles.add_mine(puzzle) {
                        if let Some(maker) = self.analysis.making.as_mut() {
                            maker.kept();
                        }
                    }
                }
                if self
                    .analysis
                    .making
                    .as_ref()
                    .is_some_and(|m| m.state() == MakerState::Done)
                {
                    self.finish_making();
                }
                true
            }
            // An answer of a search that was dropped.
            Some(EngineEvent::Scored { .. } | EngineEvent::BestMove { .. }) => false,
            Some(EngineEvent::Failed { .. } | EngineEvent::Died { .. }) => {
                self.end_run(RunState::Failed, true);
                true
            }
        }
    }

    // ---- the state ----

    /// The analysis fields of the state, and what they change in the fields of the viewer.
    pub(super) fn analysis_fields(&self, map: &mut Map<String, Value>) {
        let (Some(r), true) = (
            self.review.as_ref(),
            matches!(self.screen, Screen::Review | Screen::Marks),
        ) else {
            map.insert("analysis".into(), Value::Null);
            map.insert("marks".into(), json!([]));
            map.insert("mark".into(), Value::Null);
            map.insert("marksView".into(), Value::Null);
            return;
        };
        let a = &r.an;
        let state = self.analysis_state(r);
        let (done, total) = match &self.analysis.run {
            Some(run) => (run.done(), run.total()),
            None => (
                a.file.as_ref().map_or(0, |f| f.positions.len()),
                r.entry.moves.len() + 1,
            ),
        };
        let blocker = self.blocker(r);
        let counts = marks::counts(&a.marks);
        let seconds_left = self.analysis.run.as_ref().and_then(Run::seconds_left);
        let shown_mark = (a.mode == Mode::Mistakes)
            .then(|| a.marks.get(a.mark))
            .flatten()
            .filter(|m| m.ply == r.ply);
        let evaluation = (a.mode == Mode::Mistakes)
            .then(|| {
                a.file.as_ref().and_then(|f| {
                    marks::evaluation_at(f, &r.positions, r.ply, r.entry.colour.color())
                })
            })
            .flatten()
            .map(|(text, percent)| json!({ "text": text, "percent": percent }));
        let marked: Vec<usize> = a.marks.iter().map(|m| m.ply).collect();
        // The mark the user last opened, for `Previous` and `Next` (they go from it, also when the
        // user has stepped away from its ply).
        let mark_index = (a.mode == Mode::Mistakes && a.mark < a.marks.len()).then_some(a.mark);
        map.insert(
            "analysis".into(),
            json!({
                "state": state,
                "done": done,
                "total": total,
                "secondsLeft": seconds_left,
                "counts": {
                    "inaccuracy": counts.inaccuracy,
                    "mistake": counts.mistake,
                    "blunder": counts.blunder,
                },
                "marks": a.marks.len(),
                "canStart": blocker.is_none() && !matches!(state, "running" | "done"),
                "evaluation": evaluation,
                "markedPlies": marked,
                "markIndex": mark_index,
            }),
        );
        map.insert(
            "marks".into(),
            Value::Array(a.marks.iter().map(mark_json).collect()),
        );
        map.insert("mark".into(), shown_mark.map_or(Value::Null, mark_json));
        map.insert(
            "marksView".into(),
            if self.screen == Screen::Marks {
                self.marks_view(r)
            } else {
                Value::Null
            },
        );
        // The viewer's own fields, with the marks in them.
        if let Some(Value::Object(view)) = map.get_mut("view") {
            let mode = if a.mode == Mode::Mistakes {
                "mistakes"
            } else {
                "viewer"
            };
            view.insert("mode".into(), json!(mode));
        }
        let symbols: std::collections::HashMap<usize, (&str, &Mark)> = a
            .marks
            .iter()
            .map(|m| (m.ply, (m.class.symbol(), m)))
            .collect();
        let moves: Vec<String> = r
            .sans
            .iter()
            .enumerate()
            .map(|(i, san)| format!("{san}{}", symbols.get(&i).map_or("", |(s, _)| s)))
            .collect();
        map.insert("moves".into(), json!(moves));
        if let Some(m) = shown_mark {
            map.insert("status".into(), json!(mark_status(m)));
        }
        map.insert(
            "notice".into(),
            json!(self.review_notice(state, done, total, seconds_left, shown_mark, blocker)),
        );
    }

    /// The notice line of the viewer: the progress, how a run ended, why `Analyse` is inactive,
    /// a failed write; at a marked move, what was better.
    #[allow(clippy::too_many_arguments)]
    fn review_notice(
        &self,
        state: &str,
        done: usize,
        total: usize,
        seconds_left: Option<u64>,
        shown_mark: Option<&Mark>,
        blocker: Option<Blocker>,
    ) -> String {
        if let Some(m) = shown_mark {
            return texts::mark_better(&m.best_san, &m.eval_before, &m.eval_after);
        }
        let making = self.analysis.making.as_ref();
        let progress = match state {
            "running" => match making {
                Some(m) => Some(texts::making_puzzles(m.current(), m.total())),
                None => self
                    .analysis
                    .run
                    .as_ref()
                    .map(|run| texts::analysing(run.current(), total, seconds_left)),
            },
            "stopped" => Some(match making {
                Some(m) => texts::making_stopped(m.done(), m.total()),
                None => texts::analysis_stopped(done, total),
            }),

            "failed" => Some(texts::ANALYSIS_FAILED.to_string()),
            "none" => blocker.and_then(Blocker::text).map(str::to_string),
            // A complete result with its puzzles still to be made says nothing of a stop.
            "partial" if done >= total => blocker.and_then(Blocker::text).map(str::to_string),
            "partial" => Some(
                blocker
                    .and_then(Blocker::text)
                    .map_or_else(|| texts::analysis_stopped(done, total), str::to_string),
            ),
            "done" => self.analysis.made_note.clone(),
            _ => None,
        };
        [
            progress,
            self.analysis
                .save_failed
                .then(|| texts::ANALYSIS_NOT_SAVED.to_string()),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(texts::NOTICE_SEPARATOR)
    }

    /// The page of the list of marks.
    fn marks_view(&self, r: &Review) -> Value {
        let a = &r.an;
        let pages = a.marks.len().div_ceil(MARKS_PAGE_SIZE).max(1);
        let page = a.page.clamp(1, pages);
        let rows: Vec<Value> = a
            .marks
            .iter()
            .enumerate()
            .skip((page - 1) * MARKS_PAGE_SIZE)
            .take(MARKS_PAGE_SIZE)
            .map(|(index, m)| {
                json!({
                    "index": index,
                    "title": texts::mark_row_title(
                        m.number, m.black, &m.san, m.class.symbol(), marks::class_name(m.class)
                    ),
                    "detail": texts::mark_row_detail(&m.eval_before, &m.eval_after, &m.best_san),
                })
            })
            .collect();
        let complete = a.file.as_ref().is_some_and(AnalysisFile::is_complete);
        json!({
            "page": page,
            "pages": pages,
            "count": a.marks.len(),
            "rows": rows,
            "empty": if a.marks.is_empty() && complete { texts::NO_MISTAKES } else { "" },
        })
    }
}

fn mark_status(m: &Mark) -> String {
    texts::mark_status(
        m.number,
        m.black,
        &m.san,
        m.class.symbol(),
        marks::class_name(m.class),
    )
}

fn mark_json(m: &Mark) -> Value {
    json!({
        "ply": m.ply,
        "number": m.number,
        "san": m.san,
        "class": marks::class_name(m.class).to_lowercase(),
        "symbol": m.class.symbol(),
        "evalBefore": m.eval_before,
        "evalAfter": m.eval_after,
        "bestSan": m.best_san,
        "bestUci": m.best_uci,
        "playedUci": m.played_uci,
        "fen": m.fen,
    })
}

impl Controller {
    /// The app closes: the run stops, its finished positions are written and the engine goes.
    pub(super) fn end_run_for_shutdown(&mut self) {
        self.end_run(RunState::Stopped, true);
    }
}

#[cfg(test)]
mod tests;
