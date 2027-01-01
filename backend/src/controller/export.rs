//! Export in the controller (change `pdf-export`, sections 4 and 5): the screen `export`, the
//! commands `exportOpen`, `export {kind}` and `exportBack`, and the `export` fields of the
//! state. It opens from the menu and the game screen (the running game), the archive viewer (the
//! archived game, with the mistake pages of its analysis) and the puzzle screen (the puzzle).
//! The files are written by `crate::export`; this file only joins them to the loop. The file
//! work is short and runs on the controller thread. Nothing here changes the saved game, the
//! archive, the analysis, the engine, the board or the puzzles, and nothing is sent anywhere.

use std::time::{Duration, SystemTime};

use serde_json::{json, Map, Value};
use shakmaty::{Chess, Color, Square};

use super::{fen_of, Controller, Review, Screen};
use crate::archive::{GameResult, Reason};
use crate::engine::{Strength, DEFAULT_STRENGTH};
use crate::export::document;
use crate::export::files::{self, Ext, Kind};
use crate::export::{pgn, GameData, MistakePage, Outcome};
use crate::game::Status;
use crate::texts;

/// What the screen is about.
#[derive(Clone, Copy, Default, PartialEq, Eq)]
pub(super) enum Subject {
    /// The running game, from the menu or the game screen.
    #[default]
    Game,
    /// The archived game in the viewer.
    Archive,
    /// The puzzle on the puzzle screen.
    Puzzle,
}

impl Subject {
    fn name(self) -> &'static str {
        match self {
            Subject::Game => "game",
            Subject::Archive => "archive",
            Subject::Puzzle => "puzzle",
        }
    }
}

/// What the screen's result area says.
pub(super) struct ExportResult {
    /// The command's kind that made it.
    kind: &'static str,
    ok: bool,
    path: String,
    text: String,
    /// How to read the file: only with the first success of a session.
    hint: &'static str,
}

#[derive(Default)]
pub(super) struct ExportState {
    /// The screen `Back` returns to.
    from: Option<Screen>,
    subject: Subject,
    result: Option<ExportResult>,
    /// The hint has been shown once in this run of the app.
    hint_shown: bool,
    /// The time of the last game export, so that the PDF and the PGN of one game share a stem:
    /// the game id, its number of plies and the time.
    stem: Option<(String, usize, SystemTime)>,
}

/// A game (running or archived) as the documents take it.
struct Doc {
    game: GameData,
    id: String,
    /// The position shown: its FEN, title and last move.
    fen: String,
    title: String,
    last_move: Option<(Square, Square)>,
    /// The strength label (`1800`, `1500`) and the opponent's lower-case name for the file
    /// stem (`stockfish`, `maia`).
    label: String,
    slug_name: &'static str,
    /// The mistake pages of the analysis, for an archived game that has one.
    marks: Vec<MistakePage>,
}

impl Controller {
    /// A game exists: it has a move, an engine reply pending, or it is over.
    fn game_exists(&self) -> bool {
        self.game.status() != Status::Playing
            || !self.game.moves().is_empty()
            || self.game.engine() == crate::game::EngineState::Thinking
    }

    /// What `exportOpen` would be about from the screen shown, and whether it is there.
    fn export_subject_here(&self) -> Option<Subject> {
        match self.screen {
            Screen::Menu | Screen::Offline => self.game_exists().then_some(Subject::Game),
            Screen::Review => self.review.is_some().then_some(Subject::Archive),
            Screen::LocalPuzzle => self.puzzles.active.is_some().then_some(Subject::Puzzle),
            Screen::Export => Some(self.export.subject),
            _ => None,
        }
    }

    /// The export may be offered here: its subject is there and no Lichess game, seek or puzzle
    /// is open.
    pub(super) fn export_available(&self) -> bool {
        self.export_subject_here().is_some() && !self.lichess_open()
    }

    /// `exportOpen` from the menu, the game screen, the viewer or the puzzle screen.
    pub(super) fn export_open(&mut self) {
        if self.screen == Screen::Export || !self.export_available() {
            eprintln!("paperchess: ignored `exportOpen` here");
            return;
        }
        let Some(subject) = self.export_subject_here() else {
            return;
        };
        self.export.from = Some(self.screen);
        self.export.subject = subject;
        self.export.result = None;
        self.screen = Screen::Export;
    }

    /// `exportBack`: where the screen was opened from; the game, the viewer and the puzzle are
    /// as they were.
    pub(super) fn export_back(&mut self) {
        if self.screen != Screen::Export {
            return;
        }
        self.screen = self.export.from.take().unwrap_or(Screen::Menu);
        self.export.result = None;
        if matches!(self.screen, Screen::Offline | Screen::LocalPuzzle) {
            self.reanchor_board();
        }
    }

    /// A connected board is compared with the puzzle: it is on the screen, or the export that
    /// was opened from it is.
    pub(super) fn board_on_puzzle(&self) -> bool {
        self.screen == Screen::LocalPuzzle
            || (self.screen == Screen::Export && self.export.from == Some(Screen::LocalPuzzle))
    }

    /// `export {kind}`: build the file, write it, and put the outcome in the result area.
    pub(super) fn export_run(&mut self, kind: Option<&str>) {
        if self.screen != Screen::Export || !self.export_available() {
            eprintln!("paperchess: ignored `export` here");
            return;
        }
        let subject = self.export.subject;
        let (name, what, ext) = match (subject, kind) {
            (Subject::Game | Subject::Archive, Some("gamePdf")) => {
                ("gamePdf", Kind::Game, Ext::Pdf)
            }
            (Subject::Game | Subject::Archive, Some("gamePgn")) => {
                ("gamePgn", Kind::Game, Ext::Pgn)
            }
            (Subject::Game | Subject::Archive, Some("positionPdf")) => {
                ("positionPdf", Kind::Position, Ext::Pdf)
            }
            (Subject::Puzzle, Some("puzzlePdf")) => ("puzzlePdf", Kind::Puzzle, Ext::Pdf),
            _ => {
                eprintln!("paperchess: ignored an `export` of an unknown kind");
                return;
            }
        };
        let now = SystemTime::now();
        // `(id, plies, label, bytes)`: what is written, and what names the file.
        let built = if subject == Subject::Puzzle {
            self.puzzle_bytes()
                .map(|bytes| (String::new(), 0, "puzzle".to_string(), "puzzle", bytes))
        } else {
            self.doc(now).ok_or(texts::EXPORT_CANNOT).and_then(|doc| {
                let bytes = match name {
                    "gamePdf" => document::game_pages(&doc.game)
                        .map(|mut pages| {
                            pages.extend(document::mistake_pages(&doc.marks, doc.game.bottom));
                            pages
                        })
                        .and_then(document::finish)
                        .map_err(|e| e.text())?,
                    "gamePgn" => pgn::build(&doc.game)
                        .map(String::into_bytes)
                        .map_err(|_| texts::EXPORT_CANNOT)?,
                    _ => document::position_pages(
                        &doc.title,
                        &doc.fen,
                        doc.game.bottom,
                        doc.last_move,
                    )
                    .and_then(document::finish)
                    .map_err(|e| e.text())?,
                };
                Ok((
                    doc.id,
                    doc.game.sans.len(),
                    doc.label,
                    doc.slug_name,
                    bytes,
                ))
            })
        };
        let result = match built {
            Err(text) => failed(name, text.to_string()),
            Ok((id, plies, label, doc_slug_name, bytes)) => {
                // One game, one stem: the PDF and the PGN of the same game (same id, same
                // number of moves) take the time of the first of them.
                let now = match &self.export.stem {
                    Some((i, p, t)) if what == Kind::Game && *i == id && *p == plies => *t,
                    _ => now,
                };
                let slug = if what == Kind::Puzzle {
                    "puzzle".to_string()
                } else {
                    format!("{}-{label}", doc_slug_name)
                };
                match files::export(&self.settings.data_dir, what, ext, &slug, now, &bytes) {
                    Ok(path) => {
                        if what == Kind::Game {
                            self.export.stem = Some((id, plies, now));
                        }
                        let hint = if self.export.hint_shown {
                            ""
                        } else {
                            texts::EXPORT_HINT
                        };
                        self.export.hint_shown = true;
                        let path = path.display().to_string();
                        ExportResult {
                            kind: name,
                            ok: true,
                            text: texts::export_saved(&path),
                            path,
                            hint,
                        }
                    }
                    Err(files::Error::Full(text)) => failed(name, text),
                    Err(files::Error::Io(e)) => {
                        eprintln!("paperchess: export failed: {}", e.kind());
                        failed(name, texts::EXPORT_WRITE_FAILED.to_string())
                    }
                }
            }
        };
        self.export.result = Some(result);
    }

    fn strength(&self) -> Strength {
        match self.game.opponent() {
            crate::engine::Opponent::Stockfish => {
                Strength::from_number(self.game.strength()).unwrap_or(DEFAULT_STRENGTH)
            }
            crate::engine::Opponent::Maia => Strength::Elo(crate::engine::maia_level(
                self.game.strength(),
            )),
        }
    }

    /// The opponent's name and its label for the documents (`Maia` / `1500`).
    fn opponent_names(&self) -> (&'static str, String) {
        let label = self.strength().label();
        match self.game.opponent() {
            crate::engine::Opponent::Stockfish => (texts::STOCKFISH, label),
            crate::engine::Opponent::Maia => (texts::MAIA, label),
        }
    }

    /// The game or archived game the screen is about, as the documents take it.
    fn doc(&self, now: SystemTime) -> Option<Doc> {
        match (self.export.subject, &self.review) {
            (Subject::Game, _) => Some(self.live_doc(now)),
            (Subject::Archive, Some(r)) => Some(archive_doc(r, now)),
            _ => None,
        }
    }

    /// The running game.
    fn live_doc(&self, now: SystemTime) -> Doc {
        let g = &self.game;
        let user_white = g.user() == Color::White;
        let label = self.strength().label();
        let (opp_name, _) = self.opponent_names();
        let slug_name = self.game.opponent().as_str();
        let you = "You".to_string();
        // The documents name the opponent `Stockfish (1800)` or `Maia 1500`.
        let engine = match g.opponent() {
            crate::engine::Opponent::Stockfish => format!("{opp_name} ({label})"),
            crate::engine::Opponent::Maia => format!("{opp_name} {label}"),
        };
        let (outcome, termination) = match g.status() {
            Status::Playing => (Outcome::InProgress, None),
            Status::Checkmate { winner } => (
                if winner == Color::White {
                    Outcome::WhiteWins
                } else {
                    Outcome::BlackWins
                },
                Some("Checkmate"),
            ),
            Status::Resigned => (
                if user_white {
                    Outcome::BlackWins
                } else {
                    Outcome::WhiteWins
                },
                Some("Resignation"),
            ),
            Status::Stalemate => (Outcome::Draw, Some("Stalemate")),
            Status::ThreefoldRepetition => (Outcome::Draw, Some("Threefold repetition")),
            Status::FiftyMoveRule => (Outcome::Draw, Some("Fifty-move rule")),
            Status::InsufficientMaterial => (Outcome::Draw, Some("Insufficient material")),
            Status::MoveLimit => (Outcome::Draw, Some("Move limit")),
        };
        // A finished game has the date it ended on, from its archive entry; a game in progress
        // and a clock that was never set give the date of the export.
        let ended_at = self
            .recent
            .games
            .iter()
            .find(|e| g.status() != Status::Playing && e.id == g.id())
            .map_or(0, |e| e.ended_at);
        let (year, month, day, ..) = files::utc(game_time(ended_at, now));
        let start = g.start_fen();
        let ucis = g.uci_moves();
        Doc {
            game: GameData {
                start_fen: (start != fen_of(&Chess::default())).then_some(start),
                sans: g.moves().iter().map(|s| s.to_string()).collect(),
                outcome,
                termination: termination.map(str::to_string),
                white: if user_white {
                    you.clone()
                } else {
                    engine.clone()
                },
                black: if user_white { engine } else { you },
                date: (year, month, day),
                status_text: g.status_text().unwrap_or_default(),
                bottom: g.orientation(),
            },
            id: g.id().to_string(),
            fen: g.fen(),
            title: texts::export_position_title(ucis.len()),
            last_move: last_move_of(ucis.last().copied()),
            label,
            slug_name,
            marks: Vec::new(),
        }
    }

    /// The PDF of the puzzle on the screen.
    fn puzzle_bytes(&self) -> Result<Vec<u8>, &'static str> {
        let data = self.puzzles.export_data().ok_or(texts::EXPORT_CANNOT)?;
        document::puzzle_pages(&data.fen, &data.source, &data.solution, data.bottom)
            .and_then(document::finish)
            .map_err(|e| e.text())
    }

    /// The fields of the state for the export: whether it is offered here, and on its screen the
    /// subject, its line and the result area.
    pub(super) fn export_fields(&self, map: &mut Map<String, Value>) {
        map.insert("exportAvailable".into(), json!(self.export_available()));
        let export = if self.screen == Screen::Export {
            let r = self.export.result.as_ref();
            json!({
                "subject": self.export.subject.name(),
                "line": self.export_line(),
                "kind": r.map_or("", |r| r.kind),
                "ok": r.is_some_and(|r| r.ok),
                "path": r.map_or("", |r| r.path.as_str()),
                "text": r.map_or("", |r| r.text.as_str()),
                "hint": r.map_or("", |r| r.hint),
            })
        } else {
            Value::Null
        };
        map.insert("export".into(), export);
    }

    /// The subject line of the screen.
    fn export_line(&self) -> String {
        match (self.export.subject, &self.review) {
            (Subject::Archive, Some(r)) => {
                let label = match r.entry.source {
                    crate::archive::Source::Stockfish => Strength::from_number(r.entry.strength)
                        .unwrap_or(DEFAULT_STRENGTH)
                        .label(),
                    crate::archive::Source::Maia => {
                        crate::engine::maia_level(r.entry.strength).to_string()
                    }
                };
                texts::export_subject_archived(
                    r.entry.source.name(),
                    &label,
                    r.entry.moves.len(),
                    r.ply,
                )
            }
            (Subject::Puzzle, _) => texts::EXPORT_SUBJECT_PUZZLE.to_string(),
            _ => {
                let (name, label) = self.opponent_names();
                texts::export_subject(name, &label, self.game.moves().len())
            }
        }
    }
}

/// An archived game, shown at the ply the viewer is on (the position of `Position as PDF`).
fn archive_doc(r: &Review, now: SystemTime) -> Doc {
    let e = &r.entry;
    let user_white = e.colour.color() == Color::White;
    let label = match e.source {
        crate::archive::Source::Stockfish => Strength::from_number(e.strength)
            .unwrap_or(DEFAULT_STRENGTH)
            .label(),
        crate::archive::Source::Maia => crate::engine::maia_level(e.strength).to_string(),
    };
    let slug_name = match e.source {
        crate::archive::Source::Stockfish => "stockfish",
        crate::archive::Source::Maia => "maia",
    };
    let you = "You".to_string();
    // The documents name the opponent `Stockfish (1800)` or `Maia 1500`.
    let engine = match e.source {
        crate::archive::Source::Stockfish => format!("{} ({label})", e.source.name()),
        crate::archive::Source::Maia => format!("{} {label}", e.source.name()),
    };
    let outcome = match e.result {
        GameResult::White => Outcome::WhiteWins,
        GameResult::Black => Outcome::BlackWins,
        GameResult::Draw => Outcome::Draw,
        GameResult::Unfinished => Outcome::InProgress,
    };
    let termination = match e.reason {
        Reason::Checkmate => Some("Checkmate"),
        Reason::Stalemate => Some("Stalemate"),
        Reason::Repetition => Some("Threefold repetition"),
        Reason::FiftyMove => Some("Fifty-move rule"),
        Reason::Insufficient => Some("Insufficient material"),
        Reason::MoveLimit => Some("Move limit"),
        Reason::Resigned => Some("Resignation"),
        Reason::Left => None,
    };
    let (year, month, day, ..) = files::utc(game_time(e.ended_at, now));
    let ply = r.ply.min(r.positions.len().saturating_sub(1));
    Doc {
        game: GameData {
            start_fen: (e.start_fen != fen_of(&Chess::default())).then(|| e.start_fen.clone()),
            sans: r.sans.clone(),
            outcome,
            termination: termination.map(str::to_string),
            white: if user_white {
                you.clone()
            } else {
                engine.clone()
            },
            black: if user_white { engine } else { you },
            date: (year, month, day),
            status_text: texts::result_status(&e.summary())
                .unwrap_or_else(|| texts::EXPORT_NOT_FINISHED.to_string()),
            bottom: r.orientation,
        },
        id: e.id.clone(),
        fen: r.positions.get(ply).map(fen_of).unwrap_or_default(),
        title: texts::export_position_title(ply),
        last_move: ply
            .checked_sub(1)
            .and_then(|i| last_move_of(e.moves.get(i).map(String::as_str))),
        label,
        slug_name,
        marks: r.an.mistake_pages(),
    }
}

/// The two squares of a move in UCI.
fn last_move_of(uci: Option<&str>) -> Option<(Square, Square)> {
    let uci = uci?;
    let from = uci.get(0..2)?.parse::<Square>().ok()?;
    let to = uci.get(2..4)?.parse::<Square>().ok()?;
    Some((from, to))
}

fn failed(kind: &'static str, text: String) -> ExportResult {
    ExportResult {
        kind,
        ok: false,
        path: String::new(),
        text,
        hint: "",
    }
}

/// The time a game ended, or `now` when its clock was never set (or it has not ended).
fn game_time(ended_at: u64, now: SystemTime) -> SystemTime {
    if ended_at >= texts::FIRST_PLAUSIBLE_TIME {
        SystemTime::UNIX_EPOCH + Duration::from_secs(ended_at)
    } else {
        now
    }
}
