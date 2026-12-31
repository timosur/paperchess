//! The state of the puzzles in the controller (`design.md` decisions 4, 8 and 9): the lazily
//! loaded bundled file, the progress, the choices of the `Puzzles` screen kept in memory, and
//! the puzzle being solved. Nothing here touches the game, the archive, the engine or the USB
//! port; the controller only asks and shows.
//!
//! A puzzle in progress is memory only: closing the app forgets it (only the marks are on
//! disk, and the failure is written at once).

use std::collections::HashSet;
use std::path::PathBuf;

use serde_json::{json, Value};
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, Position};

use crate::puzzle::bundled::{Bundled, LoadError};
use crate::puzzle::check::{Solver, Step};
use crate::puzzle::mine::{self, Mine, MinePuzzle};
use crate::puzzle::model::{resolve, start_position, Theme};
use crate::puzzle::progress::{self, Attempt, AttemptEvent, Mark, Progress};
use crate::puzzle::select::rand_shim::{Rng, SystemRng};
use crate::puzzle::select::{choose, Candidate, Difficulty, Source, ThemeChoice, RECENT};
use crate::texts;

/// The choices of the `Puzzles` screen (first visit: `Puzzles`, `Easy`, `Any`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Choices {
    pub source: Source,
    pub difficulty: Difficulty,
    pub theme: ThemeChoice,
}

impl Default for Choices {
    fn default() -> Choices {
        Choices {
            source: Source::Bundled,
            difficulty: Difficulty::Easy,
            theme: ThemeChoice::Any,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum HintStep {
    None,
    /// The square of the piece to move is marked.
    From,
    /// The whole move is shown.
    Move,
}

/// What a move did: the checker's verdict and, after a correct move that is not the last, the
/// reply that was played at once.
#[derive(Debug, Clone)]
pub struct Outcome {
    pub step: Step,
    pub reply: Option<Reply>,
}

/// The opponent's reply in a puzzle, for the board: the position before and after it.
#[derive(Debug, Clone)]
pub struct Reply {
    pub before: Chess,
    pub after: Chess,
    pub uci: String,
}

/// The puzzle on the screen.
pub struct Active {
    id: String,
    source: Source,
    rating: u16,
    themes: Vec<Theme>,
    solver: Solver,
    attempt: Attempt,
    solution: Vec<String>,
    /// The user's side, at the bottom.
    user: Color,
    flipped: bool,
    opening: String,
    /// The best line of a puzzle from a mistake as text (`Line: Qxf7+ Kd8`), shown after it.
    line: Option<String>,
    status: String,
    last_move: Option<(String, String)>,
    opening_move: Option<(String, String)>,
    hint: HintStep,
    done: bool,
}

pub struct Puzzles {
    bundled_path: PathBuf,
    progress_path: PathBuf,
    /// Read at the first need (`Puzzles` opened), not at start.
    bundled: Option<Result<Bundled, LoadError>>,
    progress: Progress,
    /// The puzzles from the user's mistakes (read at the start: a small file).
    mine: Mine,
    /// The progress file was damaged and renamed; shown on `Puzzles`.
    progress_damaged: bool,
    /// The last write of the progress failed; shown in the status line.
    save_failed: bool,
    pub choices: Choices,
    recent: Vec<String>,
    /// Ids that failed full validation when chosen: skipped from then on.
    bad: HashSet<String>,
    rng: Box<dyn Rng>,
    pub active: Option<Active>,
}

/// The moves of `line` in SAN from `pos`, as `Line: Qxf7+ Kd8 Qf8#`; the moves are cut at the
/// first one that is not legal.
fn line_text(pos: &Chess, line: &[String]) -> String {
    let mut pos = pos.clone();
    let mut sans = Vec::new();
    for m in line {
        let Some(mv) = resolve(&pos, m) else {
            break;
        };
        sans.push(SanPlus::from_move_and_play_unchecked(&mut pos, mv).to_string());
    }
    texts::puzzle_line(&sans)
}

fn source_name(source: Source) -> &'static str {
    match source {
        Source::Bundled => "bundled",
        Source::Mine => "mine",
    }
}

fn difficulty_name(d: Difficulty) -> &'static str {
    match d {
        Difficulty::Easy => "easy",
        Difficulty::Medium => "medium",
        Difficulty::Hard => "hard",
        Difficulty::Expert => "expert",
    }
}

fn theme_name(t: ThemeChoice) -> &'static str {
    match t {
        ThemeChoice::Any => "any",
        ThemeChoice::One(t) => t.as_str(),
    }
}

impl Puzzles {
    /// The progress is read now (a small file); the bundled file at the first need.
    pub fn new(bundled_path: PathBuf, data_dir: &std::path::Path) -> Puzzles {
        Puzzles::with_rng(bundled_path, data_dir, Box::new(SystemRng::new()))
    }

    pub fn with_rng(
        bundled_path: PathBuf,
        data_dir: &std::path::Path,
        rng: Box<dyn Rng>,
    ) -> Puzzles {
        let progress_path = progress::default_path(data_dir);
        let (progress, progress_damaged) = match Progress::load(&progress_path) {
            Ok(p) => (p, false),
            Err(progress::LoadError::Damaged) => (Progress::default(), true),
            Err(_) => (Progress::default(), false),
        };
        Puzzles {
            bundled_path,
            progress_path,
            bundled: None,
            progress,
            mine: Mine::load(&mine::default_path(data_dir)),
            progress_damaged,
            save_failed: false,
            choices: Choices::default(),
            recent: Vec::new(),
            bad: HashSet::new(),
            rng,
            active: None,
        }
    }

    /// Read the bundled file if it has not been read yet.
    pub fn ensure_loaded(&mut self) {
        if self.bundled.is_none() {
            self.bundled = Some(Bundled::load(&self.bundled_path));
        }
    }

    /// Has the bundled file been read (a test of "no puzzle file is read")?
    pub fn is_loaded(&self) -> bool {
        self.bundled.is_some()
    }

    fn bundled(&self) -> Option<&Bundled> {
        self.bundled.as_ref().and_then(|b| b.as_ref().ok())
    }

    /// The counts of the source on the screen (the tests of the controller read them).
    #[cfg(test)]
    pub fn progress_counts(&self) -> (usize, usize) {
        self.counts_of(self.choices.source)
    }

    /// The marks of the whole progress, `(solved, failed)`, bundled and mine together (the menu).
    pub fn menu_counts(&self) -> (usize, usize) {
        let (bs, bf) = self.progress.counts("bundled");
        let (ms, mf) = self.counts_of(Source::Mine);
        (bs + ms, bf + mf)
    }

    /// `(solved, failed)` of one source. For the puzzles from mistakes only the puzzles that are
    /// still in the list count (the mark of one that was dropped is not shown).
    fn counts_of(&self, source: Source) -> (usize, usize) {
        match source {
            Source::Bundled => self.progress.counts("bundled"),
            Source::Mine => {
                let mut counts = (0, 0);
                for p in &self.mine.puzzles {
                    match self.progress.mark("mine", &p.id) {
                        Some(Mark::Solved) => counts.0 += 1,
                        Some(Mark::Failed) => counts.1 += 1,
                        None => {}
                    }
                }
                counts
            }
        }
    }

    // ---- the puzzles from mistakes (made by the analysis, see `controller/analysis.rs`) ----

    /// Has this game, with this digest of its moves, been turned into puzzles?
    pub fn mine_processed(&self, game_id: &str, fnv: &str) -> bool {
        self.mine.is_processed(game_id, fnv)
    }

    /// Keep a puzzle from a mistake. `false` for one that is there already or not valid.
    pub fn add_mine(&mut self, puzzle: MinePuzzle) -> bool {
        let progress = &self.progress;
        self.mine.add(puzzle, &|id| {
            progress.mark("mine", id) == Some(Mark::Solved)
        })
    }

    /// Record that the game was turned into puzzles.
    pub fn mark_mine_processed(&mut self, game_id: &str, fnv: &str) {
        self.mine.mark_processed(game_id, fnv);
    }

    /// Write the list; `false` when that failed (the list stays in memory).
    pub fn save_mine(&self) -> bool {
        match self.mine.save() {
            Ok(()) => true,
            Err(e) => {
                eprintln!("paperchess: the puzzles could not be saved: {}", e.kind());
                false
            }
        }
    }

    /// The puzzles from mistakes as the list holds them (the tests of the controller read it).
    #[cfg(test)]
    pub fn mine(&self) -> &Mine {
        &self.mine
    }

    /// Forget which games were turned into puzzles (to make a result complete but unprocessed).
    #[cfg(test)]
    pub fn forget_processed(&mut self) {
        self.mine.processed.clear();
    }

    pub fn mark(&self, source: Source, id: &str) -> Option<Mark> {
        self.progress.mark(source_name(source), id)
    }

    /// The number of puzzles that match the choices (`Mine`: all of them, difficulty and theme
    /// are not used).
    pub fn matching(&self) -> usize {
        match (self.choices.source, self.bundled()) {
            (Source::Bundled, Some(b)) => b
                .rows
                .iter()
                .filter(|r| !self.bad.contains(&r.id))
                .filter(|r| self.choices.difficulty.contains(r.rating))
                .filter(|r| match self.choices.theme {
                    ThemeChoice::Any => true,
                    ThemeChoice::One(t) => r.themes.contains(&t),
                })
                .count(),
            (Source::Mine, _) => self.mine.puzzles.len(),
            _ => 0,
        }
    }

    fn source_unavailable(&self) -> bool {
        self.choices.source == Source::Bundled && matches!(self.bundled, Some(Err(_)))
    }

    // ---- the choices ----

    pub fn set_source(&mut self, name: &str) -> bool {
        self.choices.source = match name {
            "bundled" => Source::Bundled,
            "mine" => Source::Mine,
            _ => return false,
        };
        true
    }

    pub fn set_difficulty(&mut self, name: &str) -> bool {
        match Difficulty::ALL
            .iter()
            .find(|d| difficulty_name(**d) == name)
        {
            Some(d) => {
                self.choices.difficulty = *d;
                true
            }
            None => false,
        }
    }

    pub fn set_theme(&mut self, name: &str) -> bool {
        self.choices.theme = if name == "any" {
            ThemeChoice::Any
        } else {
            match Theme::from_code(name) {
                Some(t) => ThemeChoice::One(t),
                None => return false,
            }
        };
        true
    }

    // ---- choosing and starting ----

    /// Choose a puzzle with the choices and show it. `false` when nothing matches (the screen
    /// stays; `notice` says why). A puzzle that fails full validation is skipped for good.
    pub fn start(&mut self) -> bool {
        self.save_failed = false;
        self.ensure_loaded();
        if self.choices.source == Source::Mine {
            return self.start_mine();
        }
        loop {
            let picked = {
                let Some(Ok(b)) = self.bundled.as_ref() else {
                    return false;
                };
                let candidates: Vec<Candidate> = b
                    .rows
                    .iter()
                    .map(|r| Candidate {
                        id: &r.id,
                        rating: r.rating,
                        themes: &r.themes,
                        valid: !self.bad.contains(&r.id),
                    })
                    .collect();
                let progress = &self.progress;
                let marks = |id: &str| progress.mark("bundled", id);
                choose(
                    self.choices.source,
                    self.choices.difficulty,
                    self.choices.theme,
                    &candidates,
                    &marks,
                    &mut self.recent,
                    self.rng.as_mut(),
                )
                .map(|c| c.id.to_string())
            };
            let Some(id) = picked else {
                return false;
            };
            if self.show_bundled(&id) {
                return true;
            }
            self.bad.insert(id);
        }
    }

    /// A puzzle from a mistake: the ones not tried first (the newest first), then the failed,
    /// then the solved, skipping the last 20 shown while others are left.
    fn start_mine(&mut self) -> bool {
        loop {
            let id = {
                let class = |p: &MinePuzzle| match self.progress.mark("mine", &p.id) {
                    None => 0,
                    Some(Mark::Failed) => 1,
                    Some(Mark::Solved) => 2,
                };
                let newest_first: Vec<&MinePuzzle> = self
                    .mine
                    .puzzles
                    .iter()
                    .rev()
                    .filter(|p| !self.bad.contains(&p.id))
                    .collect();
                let fresh = |p: &&MinePuzzle| !self.recent.contains(&p.id);
                let last = self.recent.first();
                let pick = (0..3)
                    .find_map(|c| {
                        newest_first
                            .iter()
                            .find(|p| class(p) == c && fresh(p))
                            .copied()
                    })
                    .or_else(|| {
                        (0..3).find_map(|c| {
                            newest_first
                                .iter()
                                .find(|p| class(p) == c && Some(&p.id) != last)
                                .copied()
                        })
                    })
                    .or_else(|| newest_first.first().copied());
                match pick {
                    Some(p) => p.id.clone(),
                    None => return false,
                }
            };
            self.recent.insert(0, id.clone());
            self.recent.truncate(RECENT);
            if self.show_mine(&id) {
                return true;
            }
            self.bad.insert(id);
        }
    }

    /// Show a puzzle from a mistake by id: the position before the mistake, the stored best move
    /// the only solution. `false` when it cannot be shown.
    fn show_mine(&mut self, id: &str) -> bool {
        let Some(p) = self.mine.puzzles.iter().find(|p| p.id == id).cloned() else {
            return false;
        };
        let Some(start) = start_position(&p.fen) else {
            return false;
        };
        let Some(solver) = Solver::new(&p.fen, std::slice::from_ref(&p.best)) else {
            return false;
        };
        let user = start.turn();
        let opening = match &p.last_san {
            Some(san) => texts::puzzle_opening(user == Color::Black, san),
            None => texts::find_best_move(user == Color::White),
        };
        let line = line_text(&start, &p.line);
        self.active = Some(Active {
            id: p.id.clone(),
            source: Source::Mine,
            rating: 0,
            themes: Vec::new(),
            solver,
            attempt: Attempt::default(),
            solution: vec![p.best.clone()],
            user,
            flipped: false,
            status: opening.clone(),
            opening,
            line: Some(line),
            last_move: None,
            opening_move: None,
            hint: HintStep::None,
            done: false,
        });
        true
    }

    /// Show a bundled puzzle by id, with full validation. `false` when it fails.
    fn show_bundled(&mut self, id: &str) -> bool {
        let Some(row) = self
            .bundled()
            .and_then(|b| b.rows.iter().find(|r| r.id == id))
        else {
            return false;
        };
        let Ok(puzzle) = row.puzzle() else {
            return false;
        };
        let Some(before) = start_position(&row.fen) else {
            return false;
        };
        let Some(first) = row.moves.first().and_then(|m| resolve(&before, m)) else {
            return false;
        };
        let Some(start) = puzzle.start() else {
            return false;
        };
        let played_white = before.turn() == Color::White;
        let san = {
            let mut p = before.clone();
            SanPlus::from_move_and_play_unchecked(&mut p, first).to_string()
        };
        let first_uci = UciMove::from_move(first, CastlingMode::Standard).to_string();
        let opening_move = Some((first_uci[0..2].to_string(), first_uci[2..4].to_string()));
        let Some(solver) = Solver::new(&puzzle.start_fen, &puzzle.solution) else {
            return false;
        };
        let opening = texts::puzzle_opening(played_white, &san);
        self.active = Some(Active {
            id: puzzle.id.clone(),
            source: Source::Bundled,
            rating: puzzle.rating,
            themes: puzzle.themes.clone(),
            solver,
            attempt: Attempt::default(),
            solution: puzzle.solution.clone(),
            user: start.turn(),
            flipped: false,
            status: opening.clone(),
            opening,
            line: None,
            last_move: opening_move.clone(),
            opening_move,
            hint: HintStep::None,
            done: false,
        });
        true
    }

    // ---- solving ----

    /// A move of the user, in UCI. A wrong move changes nothing but the mark and the status.
    /// `None` when there is no puzzle, it is complete, or the string is no legal move.
    pub fn play(&mut self, uci: &str) -> Option<Outcome> {
        self.save_failed = false;
        let a = self.active.as_mut()?;
        if a.done {
            return None;
        }
        let before = a.solver.index();
        let pre = a.solver.pos().clone();
        let step = a.solver.play(uci);
        let mut write = None;
        let mut reply = None;
        match step {
            Step::Malformed => return None,
            Step::Wrong => {
                a.hint = HintStep::None;
                a.status = texts::NOT_THE_SOLUTION.to_string();
                if a.attempt.wrong() == AttemptEvent::Failed {
                    write = Some(Mark::Failed);
                }
            }
            Step::Correct => {
                a.hint = HintStep::None;
                a.status = texts::CORRECT_KEEP_GOING.to_string();
                // The reply that was played at once, shown as the last move.
                let reply_uci = a.solution.get(before * 2 + 1).cloned();
                a.last_move = reply_uci
                    .as_ref()
                    .and_then(|m| Some((m.get(0..2)?.to_string(), m.get(2..4)?.to_string())));
                // The position between the user's move and the reply: a board that shows the
                // first has to make the reply (and lights it) to reach the second.
                let mid = resolve(&pre, uci).and_then(|m| pre.clone().play(m).ok());
                if let (Some(before), Some(uci)) = (mid, reply_uci) {
                    reply = Some(Reply {
                        before,
                        after: a.solver.pos().clone(),
                        uci,
                    });
                }
            }
            Step::Solved | Step::Mated => {
                a.hint = HintStep::None;
                a.done = true;
                a.status = texts::PUZZLE_SOLVED.to_string();
                a.last_move = uci
                    .get(0..2)
                    .zip(uci.get(2..4))
                    .map(|(f, t)| (f.to_string(), t.to_string()));
                if a.attempt.complete() == AttemptEvent::Solved {
                    write = Some(Mark::Solved);
                }
            }
        }
        if let Some(mark) = write {
            self.record(mark);
        }
        Some(Outcome { step, reply })
    }

    /// The position of the puzzle as it stands, and whether a move is wanted (not solved).
    pub fn solver_position(&self) -> Option<(Chess, bool)> {
        self.active
            .as_ref()
            .map(|a| (a.solver.pos().clone(), !a.done))
    }

    /// `Try again`: from the start position, the same attempt (the mark is not repaired).
    pub fn retry(&mut self) {
        self.save_failed = false;
        if let Some(a) = self.active.as_mut() {
            a.solver.restart();
            a.attempt = a.attempt.restart();
            a.hint = HintStep::None;
            a.done = false;
            a.status = a.opening.clone();
            a.last_move = a.opening_move.clone();
        }
    }

    /// `Hint`: the first tap marks the square, the second shows the move and fails the attempt.
    pub fn hint(&mut self) {
        self.save_failed = false;
        let Some(a) = self.active.as_mut() else {
            return;
        };
        if a.done {
            return;
        }
        let Some(next) = a.solver.next_user_move().map(str::to_string) else {
            return;
        };
        let (Some(from), Some(to)) = (next.get(0..2), next.get(2..4)) else {
            return;
        };
        let mut write = None;
        match a.hint {
            HintStep::None => {
                a.hint = HintStep::From;
                a.status = texts::hint_from(from);
            }
            HintStep::From => {
                a.hint = HintStep::Move;
                a.status = texts::hint_move(from, to);
                if a.attempt.wrong() == AttemptEvent::Failed {
                    write = Some(Mark::Failed);
                }
            }
            HintStep::Move => {}
        }
        if let Some(mark) = write {
            self.record(mark);
        }
    }

    /// The solution of the puzzle on the screen (the tests of the controller use it).
    #[cfg(test)]
    pub fn active_solution(&self) -> Option<Vec<String>> {
        self.active.as_ref().map(|a| a.solution.clone())
    }

    /// The puzzle on the screen as a document takes it: its start position, where it comes from,
    /// the solution in SAN (cut at the first move that is not legal) and the side at the bottom.
    pub fn export_data(&self) -> Option<crate::export::PuzzleData> {
        let a = self.active.as_ref()?;
        let start = start_position(a.solver.start_fen())?;
        let mut pos = start.clone();
        let mut sans = Vec::new();
        for m in &a.solution {
            let Some(mv) = resolve(&pos, m) else {
                break;
            };
            sans.push(SanPlus::from_move_and_play_unchecked(&mut pos, mv).to_string());
        }
        let source = match a.source {
            Source::Bundled => texts::lichess_puzzle(&a.id),
            Source::Mine => texts::FROM_YOUR_GAME.to_string(),
        };
        Some(crate::export::PuzzleData {
            fen: a.solver.start_fen().to_string(),
            source,
            solution: sans,
            bottom: if a.flipped { !a.user } else { a.user },
        })
    }

    pub fn flip(&mut self) {
        if let Some(a) = self.active.as_mut() {
            a.flipped = !a.flipped;
        }
    }

    /// Leave the puzzle: nothing is written (the failure, if any, already was).
    pub fn leave(&mut self) {
        self.active = None;
    }

    fn record(&mut self, mark: Mark) {
        let Some(a) = self.active.as_ref() else {
            return;
        };
        let (name, id) = (source_name(a.source), a.id.clone());
        self.progress.set(name, &id, mark);
        self.save_failed = self.progress.save(&self.progress_path).is_err();
    }

    // ---- what the screens show ----

    /// The state of the `Puzzles` screen.
    pub fn screen_state(&self) -> Value {
        let (solved, failed) = self.counts_of(self.choices.source);
        let matching = self.matching();
        let unavailable = self.source_unavailable();
        let notice = if unavailable {
            texts::PUZZLE_FILE_UNREADABLE
        } else if self.choices.source == Source::Mine && matching == 0 {
            if self.mine.damaged {
                texts::PUZZLE_LIST_UNREADABLE
            } else {
                texts::NO_MISTAKE_PUZZLES
            }
        } else if matching == 0 && self.bundled.is_some() {
            texts::NO_PUZZLES_MATCH
        } else if self.progress_damaged {
            texts::PROGRESS_UNREADABLE
        } else {
            ""
        };
        json!({
            "source": source_name(self.choices.source),
            "difficulty": difficulty_name(self.choices.difficulty),
            "theme": theme_name(self.choices.theme),
            "matching": matching,
            "solved": solved,
            "failed": failed,
            "countLine": texts::puzzle_counts(matching, solved, failed),
            "canStart": matching > 0 && !unavailable,
            "bundledAvailable": !matches!(self.bundled, Some(Err(_))),
            "notice": notice,
        })
    }

    /// The fields of the puzzle screen, in the names of the game screen, plus `puzzle`.
    pub fn puzzle_fields(&self) -> Option<Vec<(&'static str, Value)>> {
        let a = self.active.as_ref()?;
        let side = |c: Color| if c == Color::White { "white" } else { "black" };
        let pos: &Chess = a.solver.pos();
        let legal: Vec<String> = if a.done {
            Vec::new()
        } else {
            pos.legal_moves()
                .iter()
                .map(|m| UciMove::from_move(*m, CastlingMode::Standard).to_string())
                .collect()
        };
        let check = pos
            .is_check()
            .then(|| pos.board().king_of(pos.turn()))
            .flatten();
        let orientation = if a.flipped { !a.user } else { a.user };
        let (solved, failed) = self.counts_of(a.source);
        let hint = match (a.hint, a.solver.next_user_move()) {
            (HintStep::From, Some(m)) => json!({ "from": m.get(0..2), "to": Value::Null }),
            (HintStep::Move, Some(m)) => json!({ "from": m.get(0..2), "to": m.get(2..4) }),
            _ => Value::Null,
        };
        let status = if self.save_failed {
            texts::PROGRESS_NOT_SAVED.to_string()
        } else {
            a.status.clone()
        };
        let themes: Vec<&str> = if a.done {
            a.themes.iter().map(|t| texts::theme_label(*t)).collect()
        } else {
            Vec::new()
        };
        let info = match (a.done, a.source) {
            (true, Source::Mine) => match &a.line {
                Some(line) => format!("{} · {line}", texts::FROM_YOUR_GAME),
                None => texts::FROM_YOUR_GAME.to_string(),
            },
            (true, Source::Bundled) => themes.join(" · "),
            (false, Source::Mine) => texts::FROM_YOUR_GAME.to_string(),
            (false, Source::Bundled) => texts::puzzle_rating(a.rating),
        };
        Some(vec![
            (
                "fen",
                json!(
                    shakmaty::fen::Fen::from_position(pos, shakmaty::EnPassantMode::Legal)
                        .to_string()
                ),
            ),
            ("orientation", json!(side(orientation))),
            ("turn", json!(side(pos.turn()))),
            ("userColour", json!(side(a.user))),
            ("legalMoves", json!(legal)),
            ("moves", json!(Vec::<String>::new())),
            (
                "lastMove",
                json!(a
                    .last_move
                    .as_ref()
                    .map(|(f, t)| json!({ "from": f, "to": t }))),
            ),
            ("status", json!(status)),
            ("notice", json!("")),
            ("opponent", json!("")),
            ("gameOver", json!(false)),
            ("check", json!(check.map(|sq| sq.to_string()))),
            ("engine", json!("idle")),
            ("boardWait", json!("none")),
            ("mismatchSquares", json!(Vec::<String>::new())),
            ("promotionCorrection", Value::Null),
            ("view", Value::Null),
            (
                "puzzle",
                json!({
                    "source": source_name(a.source),
                    "id": a.id,
                    "rating": a.rating,
                    "solved": a.done,
                    "themes": themes,
                    "info": info,
                    "hint": hint,
                    "counts": { "solved": solved, "failed": failed },
                }),
            ),
        ])
    }
}

#[cfg(test)]
mod tests;
