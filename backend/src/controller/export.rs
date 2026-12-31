//! Export in the controller (change `pdf-export`, section 4): the screen `export`, the commands
//! `exportOpen`, `export {kind}` and `exportBack`, and the `export` fields of the state. The
//! files are written by `crate::export`; this file only joins them to the loop. The file work is
//! short and runs on the controller thread. Nothing here changes the saved game, the engine,
//! the board or the archive, and nothing is sent anywhere.

use std::time::SystemTime;

use serde_json::{json, Map, Value};
use shakmaty::{Chess, Square};

use super::{fen_of, Controller, Screen};
use crate::engine::{Strength, DEFAULT_STRENGTH};
use crate::export::document;
use crate::export::files::{self, Ext, Kind};
use crate::export::{pgn, GameData, Outcome};
use crate::game::Status;
use crate::texts;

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
    /// The screen `Back` returns to: the menu or the game screen (with its game-over panel).
    from: Option<Screen>,
    result: Option<ExportResult>,
    /// The hint has been shown once in this run of the app.
    hint_shown: bool,
    /// The time of the last game export, so that the PDF and the PGN of one game share a stem:
    /// the game id, its number of plies and the time.
    stem: Option<(String, usize, SystemTime)>,
}

impl Controller {
    /// A game exists: it has a move, an engine reply pending, or it is over.
    fn game_exists(&self) -> bool {
        self.game.status() != Status::Playing
            || !self.game.moves().is_empty()
            || self.game.engine() == crate::game::EngineState::Thinking
    }

    /// The export may be offered: a game exists and no Lichess game, seek or puzzle is open.
    pub(super) fn export_available(&self) -> bool {
        self.game_exists() && !self.lichess_open()
    }

    /// `exportOpen` from the menu or the game screen (its game-over panel).
    pub(super) fn export_open(&mut self) {
        if !matches!(self.screen, Screen::Menu | Screen::Offline) || !self.export_available() {
            eprintln!("paperchess: ignored `exportOpen` here");
            return;
        }
        self.export.from = Some(self.screen);
        self.export.result = None;
        self.screen = Screen::Export;
    }

    /// `exportBack`: where the screen was opened from; the game is as it was.
    pub(super) fn export_back(&mut self) {
        if self.screen != Screen::Export {
            return;
        }
        self.screen = self.export.from.take().unwrap_or(Screen::Menu);
        self.export.result = None;
        if self.screen == Screen::Offline {
            self.reanchor_board();
        }
    }

    /// `export {kind}`: build the file, write it, and put the outcome in the result area.
    pub(super) fn export_run(&mut self, kind: Option<&str>) {
        if self.screen != Screen::Export || !self.export_available() {
            eprintln!("paperchess: ignored `export` here");
            return;
        }
        let (name, what, ext) = match kind {
            Some("gamePdf") => ("gamePdf", Kind::Game, Ext::Pdf),
            Some("gamePgn") => ("gamePgn", Kind::Game, Ext::Pgn),
            Some("positionPdf") => ("positionPdf", Kind::Position, Ext::Pdf),
            // The puzzle document comes with the puzzle screen's button (section 5).
            _ => {
                eprintln!("paperchess: ignored an `export` of an unknown kind");
                return;
            }
        };
        let now = SystemTime::now();
        let built = match name {
            "gamePdf" => document::game_pdf(&self.game_data(now)).map_err(|e| e.text()),
            "gamePgn" => pgn::build(&self.game_data(now))
                .map(String::into_bytes)
                .map_err(|_| texts::EXPORT_CANNOT),
            _ => self.position_bytes(),
        };
        let result = match built {
            Err(text) => failed(name, text.to_string()),
            Ok(bytes) => {
                // One game, one stem: the PDF and the PGN of the same game (same id, same
                // number of moves) take the time of the first of them.
                let id = self.game.id().to_string();
                let plies = self.game.moves().len();
                let now = match &self.export.stem {
                    Some((i, p, t)) if what == Kind::Game && *i == id && *p == plies => *t,
                    _ => now,
                };
                let slug = format!("stockfish-{}", self.strength().label());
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
        Strength::from_number(self.game.strength()).unwrap_or(DEFAULT_STRENGTH)
    }

    /// The running game as the documents take it.
    fn game_data(&self, now: SystemTime) -> GameData {
        let g = &self.game;
        let standard = fen_of(&Chess::default());
        let start = g.start_fen();
        let user_white = g.user() == shakmaty::Color::White;
        let label = self.strength().label();
        let you = "You".to_string();
        let engine = format!("Stockfish ({label})");
        let (outcome, termination) = match g.status() {
            Status::Playing => (Outcome::InProgress, None),
            Status::Checkmate { winner } => (
                if winner == shakmaty::Color::White {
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
        let (year, month, day, ..) = files::utc(now);
        GameData {
            start_fen: (start != standard).then_some(start),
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
            status_text: g.status_text().unwrap_or("").to_string(),
            bottom: g.orientation(),
        }
    }

    /// The PDF of the position on the board, after the last move made.
    fn position_bytes(&self) -> Result<Vec<u8>, &'static str> {
        let g = &self.game;
        let ucis = g.uci_moves();
        let last = ucis.last().and_then(|uci| {
            let from = uci.get(0..2)?.parse::<Square>().ok()?;
            let to = uci.get(2..4)?.parse::<Square>().ok()?;
            Some((from, to))
        });
        let title = texts::export_position_title(ucis.len());
        document::position_pages(&title, &g.fen(), g.orientation(), last)
            .and_then(document::finish)
            .map_err(|e| e.text())
    }

    /// The fields of the state for the export: whether it is offered, and on its screen the
    /// subject line and the result area.
    pub(super) fn export_fields(&self, map: &mut Map<String, Value>) {
        map.insert("exportAvailable".into(), json!(self.export_available()));
        let export = if self.screen == Screen::Export {
            let r = self.export.result.as_ref();
            json!({
                "subject": texts::export_subject(&self.strength().label(), self.game.moves().len()),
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
