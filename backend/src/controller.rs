//! The controller: one loop that owns the game and the engine, answers the frontend over the
//! AppLoad endpoint, saves after every change and restores the game at start (design
//! decision 9).
//!
//! It runs on one thread, the one that starts the engine (the engine's owner rule), and uses no
//! async runtime: it waits on the socket with `poll`, for at most the time the engine is next
//! due (or [`MAX_WAIT`]), then looks at the engine without waiting. A search therefore never
//! blocks a command: the frontend's requests are answered within one wait.
//!
//! Everything from the frontend is untrusted: a bad command is logged and ignored, and the
//! current state is sent anyway. After **every** command, refused ones too, a full state goes
//! out (design decision 9).

use std::borrow::Cow::{self, Borrowed, Owned};
use std::ffi::OsString;
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::{Duration, Instant};

use serde_json::{json, Value};
use shakmaty::{Chess, Color, Position, Square};

use crate::appload::{Endpoint, Error as AppError, Event};
use crate::archive::{self, Entry};
use crate::board::device::{DeviceOpener, UsbPaths, UsbfsOpener};
use crate::board::link::{BoardLink, Phase, DEFAULT_BOARD_WAIT};
use crate::board::position::encode_leds;
use crate::board::recognition::{self, BoardStatus, Params, Recognizer};
use crate::engine::{
    apply_event, available_engine, cleanup_if_over, request_pending, Applied, Engine, EngineConfig,
    EngineKind, Opponent, Strength, DEFAULT_ENGINE_PATH, DEFAULT_STRENGTH,
};
use crate::game::{EngineState, Game, Status};
use crate::lichess::client::NetError;
use crate::lichess::flow::{Flow, SignInSettings};
use crate::lichess::net::{Net, NetEvent, EVENTS_PER_TURN};
use crate::lichess::LichessTimings;
use crate::puzzle::check::Step;
use crate::puzzle::session::Puzzles;
use crate::save::{self, Loaded};
use crate::signals::{self, Signals};
use crate::texts;
use crate::usb_role::UsbRole;
use play::BoardTarget;

mod analysis;
mod export;
mod lock;
mod play;
mod play_board;
mod resume;
mod seek;
#[cfg(test)]
mod tests;

/// Message type of a command (frontend → backend).
pub const TYPE_COMMAND: i32 = 1;
/// Message type of a state (backend → frontend).
pub const TYPE_STATE: i32 = 2;
/// Message type of an event (backend → frontend): `boardMoved`, `engineMoved`, `gameOver`. They
/// follow the state they belong to; the move comes before the `gameOver` it ends, and `gameOver`
/// is sent once per game.
pub const TYPE_EVENT: i32 = 3;

/// The longest the loop waits for the socket before it looks at the engine.
const MAX_WAIT: Duration = Duration::from_millis(100);
/// The range `PAPERCHESS_MOVETIME_MS` is clamped to.
pub const MIN_MOVETIME_MS: u64 = 50;
pub const MAX_MOVETIME_MS: u64 = 10_000;
/// The range `PAPERCHESS_BOARD_WAIT_MS` is clamped to.
pub const MIN_BOARD_WAIT_MS: u64 = 50;
pub const MAX_BOARD_WAIT_MS: u64 = 60_000;

/// Commands are short; anything longer is not one.
const MAX_COMMAND_BYTES: usize = 4096;

/// Where things are. The defaults are for the tablet. The environment variables only override
/// those defaults (nothing else reads them) and stay in release builds: the tests use them, and a
/// support person may need `PAPERCHESS_DATA_DIR` on the tablet:
///
/// - `PAPERCHESS_DATA_DIR`: the folder of the saved game (default
///   [`save::DEFAULT_DATA_DIR`]);
/// - `PAPERCHESS_ENGINE`: the engine program (default: `../stockfish/stockfish` from the backend's
///   own folder when it exists, else [`DEFAULT_ENGINE_PATH`]);
/// - `PAPERCHESS_ENGINE_ARG`: one argument for it, such as the script of a fake engine run by
///   `bash`;
/// - `PAPERCHESS_LC0_ENGINE`: lc0, the engine of Maia games (default: `../lc0/lc0` from the
///   backend's own folder when it exists, else [`DEFAULT_LC0_PATH`]);
/// - `PAPERCHESS_LC0_ENGINE_ARG`: one argument for it, as for `PAPERCHESS_ENGINE_ARG`;
/// - `PAPERCHESS_WEIGHTS_DIR`: where the `maia-<level>.pb.gz` files are (default: `../weights`
///   from the backend's own folder when it exists, else the folder of `PAPERCHESS_LC0_ENGINE`);
/// - `PAPERCHESS_MOVETIME_MS`: the engine's time per move, in milliseconds (default 3000), clamped
///   to 50–10000.
///   to 50–10000;
/// - `PAPERCHESS_USB_ROLE`: the role file of the USB port (default [`crate::usb_role::DEFAULT_ROLE_PATH`]);
/// - `PAPERCHESS_USB_SYSFS`, `PAPERCHESS_USB_DEVFS`: where the board is looked for (defaults
///   `/sys/bus/usb/devices` and `/dev/bus/usb`);
/// - `PAPERCHESS_BOARD_WAIT_MS`: how long the board has to appear after `connectBoard` (default
///   10000), clamped to 50–60000;
/// - `PAPERCHESS_LICHESS_URL`: the base of Lichess requests, taken only as `http://127.0.0.1:<port>`
///   (a fake Lichess in tests); anything else is ignored and `https://lichess.org` stays.
#[derive(Debug, Clone)]
pub struct Settings {
    pub data_dir: PathBuf,
    pub engine_path: PathBuf,
    pub engine_args: Vec<OsString>,
    /// lc0 (Maia's engine) and its weight files, for games against Maia.
    pub lc0_path: PathBuf,
    pub lc0_args: Vec<OsString>,
    pub weights_dir: PathBuf,
    pub movetime_ms: Option<u64>,
    pub role_path: PathBuf,
    /// The role file exists, learnt once at start (`from_env`): the only test of "the board can
    /// work here". Without it no role is written and the board is not offered.
    pub role_available: bool,
    pub usb: UsbPaths,
    pub board_wait: Duration,
    /// The bundled puzzle file (`PAPERCHESS_PUZZLES`, else `puzzles/bundled.tsv` of the package).
    pub puzzles_path: PathBuf,
    /// The base of every Lichess request (default `https://lichess.org`); see
    /// [`crate::lichess::url_from_override`].
    pub lichess_url: String,
    pub lichess: LichessTimings,
    /// How the sign-in listens and what it shows.
    pub sign_in: SignInSettings,
}

impl Settings {
    pub fn from_env() -> Settings {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        let role = UsbRole::from_env();
        Settings {
            data_dir: var("PAPERCHESS_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(save::DEFAULT_DATA_DIR)),
            engine_path: var("PAPERCHESS_ENGINE")
                .map(PathBuf::from)
                .unwrap_or_else(default_engine),
            engine_args: var("PAPERCHESS_ENGINE_ARG").into_iter().collect(),
            lc0_path: var("PAPERCHESS_LC0_ENGINE")
                .map(PathBuf::from)
                .unwrap_or_else(default_lc0),
            lc0_args: var("PAPERCHESS_LC0_ENGINE_ARG").into_iter().collect(),
            weights_dir: var("PAPERCHESS_WEIGHTS_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(default_weights_dir),
            movetime_ms: var("PAPERCHESS_MOVETIME_MS")
                .and_then(|v| v.to_str().and_then(|s| s.parse::<u64>().ok()))
                .map(|ms| ms.clamp(MIN_MOVETIME_MS, MAX_MOVETIME_MS)),
            role_path: role.path().to_path_buf(),
            role_available: role.path().exists(),
            usb: UsbPaths::from_env(),
            board_wait: var("PAPERCHESS_BOARD_WAIT_MS")
                .and_then(|v| v.to_str().and_then(|s| s.parse::<u64>().ok()))
                .map(|ms| Duration::from_millis(ms.clamp(MIN_BOARD_WAIT_MS, MAX_BOARD_WAIT_MS)))
                .unwrap_or(DEFAULT_BOARD_WAIT),
            puzzles_path: crate::puzzle::bundled::default_path(),
            lichess_url: crate::lichess::url_from_override(
                std::env::var(crate::lichess::URL_ENV).ok().as_deref(),
            ),
            lichess: LichessTimings::default(),
            sign_in: SignInSettings::default(),
        }
    }
}

/// The engine when `PAPERCHESS_ENGINE` is not set: the Stockfish of the package, which sits at
/// `../stockfish/stockfish` from the folder of the backend binary (`backend/` of the AppLoad
/// folder), else the system one.
fn default_engine() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| packaged_engine(exe.parent()?))
        .unwrap_or_else(|| PathBuf::from(DEFAULT_ENGINE_PATH))
}

/// The package's Stockfish for a backend binary in `backend_dir`, when it is there.
fn packaged_engine(backend_dir: &std::path::Path) -> Option<PathBuf> {
    let engine = backend_dir.parent()?.join("stockfish").join("stockfish");
    engine.is_file().then_some(engine)
}

/// The package's lc0 for a backend binary in `backend_dir`, when it is there.
fn default_lc0() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            let lc0 = exe.parent()?.parent()?.join("lc0").join("lc0");
            lc0.is_file().then_some(lc0)
        })
        .unwrap_or_else(|| PathBuf::from(crate::engine::DEFAULT_LC0_PATH))
}

/// The package's Maia weight files for a backend binary in `backend_dir`, when there.
fn default_weights_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|exe| {
            let w = exe.parent()?.parent()?.join("weights");
            w.is_dir().then_some(w)
        })
        .unwrap_or_else(|| PathBuf::from("/usr/share/paperchess/weights"))
}

/// Which screen the frontend shows (start-menu design decision 1). The game, the engine and the
/// save work the same in both.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Screen {
    Menu,
    Offline,
    /// The list of archived games.
    Recent,
    /// One archived game in the viewer.
    Review,
    /// The list of the marked moves of the game in the viewer.
    Marks,
    /// The opening catalogue: the list, and one opening on a board.
    Openings,
    Opening,
    /// The choices of the puzzles (`local-puzzles`).
    Puzzles,
    /// A puzzle being solved.
    LocalPuzzle,
    /// The Lichess menu: sign in, sign out (sections 3 and later of `lichess-play`).
    LichessMenu,
    /// The sign-in screen with the QR code.
    SignIn,
    /// The seek screen (a `seeking` marker is open).
    Seek,
    /// The Lichess game screen (a `game` marker is open).
    Game,
    /// The export of the game or its position (`pdf-export`).
    Export,
}

pub struct Controller {
    settings: Settings,
    game: Game,
    /// The screen shown; every start is on the menu.
    screen: Screen,
    engine: Option<Engine>,
    /// The text of the damaged-save fallback, until the game changes.
    startup_notice: Option<&'static str>,
    /// Why a lock ended (`texts::SEEK_ENDED` and the like); kept apart from the save notice.
    lock_ended: Option<&'static str>,
    /// The last save failed; cleared by the next one that works.
    save_failed: bool,
    /// The user's last move came from the board as a queen promotion by default: the square of
    /// the queen and its piece, until the game changes (or the screen corrects it).
    correction: Option<(String, char)>,
    /// The USB role, the board device and where the connection stands.
    board: BoardLink,
    /// Reads the board's positions; there while a board is connected.
    recognizer: Option<Recognizer>,
    /// In a Lichess game: the live position the recognizer was last aligned with. `Some` means
    /// the recognizer is the game's (`Params::LICHESS`), not the offline game's.
    lichess_board: Option<Chess>,
    /// The game stream was down when the board was last looked at.
    lichess_down: bool,
    /// The engine's move is lit on the board, waiting to be made.
    lights_on: bool,
    /// Events for the frontend (type 3), sent after the next state.
    events: Vec<Value>,
    /// `gameOver` went out for the game as it stands.
    game_over_sent: bool,
    /// What the board's connection looked like at the last look (see `watch_board`).
    seen_board: Seen,
    /// The text of a connection the user did not end, until the user acts: a move on the screen,
    /// a new game, connecting or disconnecting the board.
    board_notice: Option<&'static str>,
    /// The entry of the game that ended could not be written (or the old game of a new game
    /// could not be kept); cleared when the game goes on or a write works.
    archive_failed: bool,
    /// A new game waits for the answer to `Start without keeping the old game?`.
    pending_new: Option<(Color, Opponent, u16)>,
    /// The ply of the running game the user looks at (`Moves`); memory only, never saved. The game
    /// goes on behind it.
    look: Option<usize>,
    /// The archived games, newest first, read at start and after each archive write.
    recent: archive::Listing,
    /// The page of the list (1 is the newest games).
    recent_page: usize,
    /// The text under the list after a row that could not be opened.
    recent_notice: Option<&'static str>,
    /// The archived game open in the viewer.
    review: Option<Review>,
    /// The puzzles: choices, progress, the puzzle on the screen. Never the game.
    puzzles: Puzzles,
    /// A wrong puzzle move was made on the board: the status says so until the pieces are back.
    puzzle_board_wrong: bool,
    /// The analysis engine and run of the game in the viewer.
    analysis: analysis::Session,
    /// The opening catalogue (screens `Openings` and `Opening`).
    catalogue: crate::openings::Catalogue,
    /// The network handle: created when the user signs in (or a stored marker is found), never
    /// before (the app is offline until then).
    net: Option<Net>,
    /// How many handles were ever created (tests read it to show that nothing starts early).
    nets_created: usize,
    /// The account side of the Lichess screens.
    flow: Flow,
    /// An event of the network changed what the screens show; `serve` sends a state.
    net_changed: bool,
    /// The locking marker of a Lichess game or seek, while there is one (`controller/lock.rs`).
    lock: Option<lock::Lock>,
    /// The seek screen and its seek (`controller/seek.rs`).
    seek: seek::Seek,
    /// The sign-in screen was opened from the seek screen (`Sign in again`) and returns there.
    sign_in_from_seek: bool,
    /// The sign-in screen was opened for a locked game that waits for a new token.
    sign_in_from_game: bool,
    /// The offline game changed or its last save failed: the next save has to write it.
    dirty: bool,
    /// The Lichess game of the game screen (`controller/play.rs`).
    play: play::Play,
    /// The export screen: where it was opened from, the result shown, the session's hint.
    export: export::ExportState,
}

/// The rows of one page of `Recent games`.
const RECENT_PAGE_SIZE: usize = 8;

/// An archived game in the viewer: its positions are worked out once, when it is opened.
struct Review {
    entry: Entry,
    /// `positions[i]` is the position after `i` plies.
    positions: Vec<Chess>,
    /// The moves in SAN, for the move list.
    sans: Vec<String>,
    ply: usize,
    orientation: Color,
    /// What is known of the analysis of the game.
    an: analysis::ReviewAnalysis,
}

/// The connection as `watch_board` last saw it.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Seen {
    Off,
    Connecting,
    Connected,
}

/// Why the board has to follow the game.
enum Cause {
    /// A new game, a take back, a corrected promotion, a resignation.
    Reset,
    /// A move played on the screen.
    Screen,
    /// The engine played its move; this is the game before it.
    Engine(Chess),
}

impl Controller {
    /// Restore the saved game (or start a new one) and start the engine when the game needs it.
    /// Call it on the thread that will run the loop.
    pub fn new(settings: Settings) -> Controller {
        let opener: Box<dyn DeviceOpener> = match crate::board::device::FileOpener::from_env() {
            Some(file) => Box::new(file),
            None => Box::new(UsbfsOpener {
                paths: settings.usb.clone(),
            }),
        };
        Controller::with_opener(settings, opener)
    }

    /// [`Controller::new`] with another way to open the board (tests). The port is put in
    /// `gadget` before anything else.
    pub fn with_opener(settings: Settings, opener: Box<dyn DeviceOpener>) -> Controller {
        let board = BoardLink::new(
            UsbRole::new(&settings.role_path),
            opener,
            settings.board_wait,
            settings.role_available,
        );
        let settings_puzzles = settings.puzzles_path.clone();
        let settings_dir = settings.data_dir.clone();
        let (game, notice, dirty) = match save::load(&settings.data_dir) {
            Loaded::Restored { game, message } => (game, message, false),
            Loaded::NewGame { message } => (save::default_game(), message, false),
        };
        let flow = Flow::load(
            settings.data_dir.clone(),
            settings.lichess,
            settings.sign_in.clone(),
        );
        let mut c = Controller {
            settings,
            game,
            screen: Screen::Menu,
            engine: None,
            startup_notice: notice,
            lock_ended: None,
            save_failed: false,
            correction: None,
            board,
            recognizer: None,
            lichess_board: None,
            lichess_down: false,
            lights_on: false,
            events: Vec::new(),
            game_over_sent: false,
            seen_board: Seen::Off,
            board_notice: None,
            archive_failed: false,
            pending_new: None,
            look: None,
            recent: archive::Listing::default(),
            recent_page: 1,
            recent_notice: None,
            review: None,
            puzzles: Puzzles::new(settings_puzzles, &settings_dir),
            puzzle_board_wrong: false,
            analysis: analysis::Session::default(),
            catalogue: Default::default(),
            net: None,
            nets_created: 0,
            flow,
            net_changed: false,
            lock: None,
            seek: seek::Seek::new(),
            sign_in_from_seek: false,
            sign_in_from_game: false,
            dirty,
            play: play::Play::new(),
            export: Default::default(),
        };
        archive::remove_leftovers(&c.settings.data_dir);
        c.recent = archive::list(&c.settings.data_dir);
        c.clean_analysis();
        c.load_lock();
        // The crash-after-the-user's-move case: the engine's turn after a restore. Not while a
        // Lichess game may be running: the engine stays off until the lock ends.
        c.settle();
        c
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    /// The strength of the game in hand (a game always holds a valid number). For a Maia game the
    /// number is the level, carried as an `Elo`.
    fn game_strength(&self) -> Strength {
        match self.game.opponent() {
            Opponent::Stockfish => {
                Strength::from_number(self.game.strength()).unwrap_or(DEFAULT_STRENGTH)
            }
            Opponent::Maia => Strength::Elo(crate::engine::maia_level(self.game.strength())),
        }
    }

    /// The engine config for the game in hand: lc0 for a Maia game, Stockfish otherwise (and for
    /// every analysis, which always uses [`crate::engine::analysis_config`]).
    fn engine_config(&self) -> EngineConfig {
        let mut cfg = match self.game.opponent() {
            Opponent::Stockfish => {
                let mut c = EngineConfig::new(self.settings.engine_path.clone(), self.game_strength());
                c.args = self.settings.engine_args.clone();
                c
            }
            Opponent::Maia => EngineConfig::lc0(
                self.settings.lc0_path.clone(),
                self.settings.lc0_args.clone(),
                self.game_strength().number(),
                self.settings.weights_dir.clone(),
            ),
        };
        if let Some(ms) = self.settings.movetime_ms {
            cfg.movetime_ms = ms;
        }
        cfg
    }

    /// The engine binary of the game's opponent, for the availability check.
    fn engine_binary(&self) -> (&std::path::Path, &[OsString]) {
        match self.game.opponent() {
            Opponent::Stockfish => (&self.settings.engine_path, &self.settings.engine_args),
            Opponent::Maia => (&self.settings.lc0_path, &self.settings.lc0_args),
        }
    }

    /// Make sure a running engine exists; `false` when it cannot be started. At most one engine
    /// process exists: a running one of the other kind is replaced, never joined.
    fn ensure_engine(&mut self) -> bool {
        // No engine help in a Lichess game: neither kind is started in a Lichess mode.
        if self.lichess_mode() {
            return false;
        }
        if self
            .engine
            .as_ref()
            .is_some_and(|e| e.is_alive() && e.kind() == EngineKind::of(self.game.opponent()))
        {
            return true;
        }
        let (path, args) = self.engine_binary();
        if available_engine(&path.to_string_lossy()).is_none() && args.is_empty() {
            self.engine = None;
            return false;
        }
        // A running engine of the other kind is stopped first: never two processes.
        if let Some(engine) = self.engine.as_mut() {
            engine.quit();
        }
        self.engine = Engine::start(self.engine_config()).ok();
        self.engine.as_ref().is_some_and(|e| e.is_alive())
    }

    /// After a change of the game: end the engine when the game is over, and ask it for its move
    /// when a reply is pending. An engine that cannot be reached stops the game's engine.
    fn settle(&mut self) {
        // The offline reply stays pending until offline play is back.
        if self.lichess_mode() {
            return;
        }
        // The analysis owns the engine: nothing of the game can need it meanwhile (the viewer
        // ignores game commands), and a second process must never start.
        if self.analysis.owns_engine() {
            return;
        }
        if self.game.status() != Status::Playing {
            if let Some(engine) = self.engine.as_mut() {
                cleanup_if_over(&self.game, engine);
            }
            return;
        }
        if self.game.engine() == EngineState::Stopped {
            return;
        }
        if !self.ensure_engine() {
            self.game.engine_stopped();
            return;
        }
        let asked = match self.engine.as_mut() {
            Some(engine) => request_pending(&self.game, engine).is_ok(),
            None => false,
        };
        if !asked {
            self.game.engine_stopped();
        }
    }

    /// Save after a change of the game. A failure does not stop play: it is shown.
    fn changed(&mut self) {
        self.correction = None;
        self.startup_notice = None;
        // Once per game, after the move that ended it. The entry of the archive is written
        // first, then the save: a crash between the two leaves the game in the save as it was,
        // and the same id makes the second try replace the entry.
        self.lock_ended = None;
        match self.game.status_text() {
            Some(text) if !self.game_over_sent => {
                self.game_over_sent = true;
                self.archive_failed = !self.archive_game();
                self.events
                    .push(json!({ "event": "gameOver", "text": text }));
            }
            Some(_) => {}
            None => {
                self.game_over_sent = false;
                self.archive_failed = false;
            }
        }
        self.dirty = true;
        match save::save(&self.settings.data_dir, &self.game) {
            Ok(()) => {
                self.save_failed = false;
                self.dirty = false;
            }
            Err(e) => {
                eprintln!("paperchess: saving failed: {}", e.kind());
                self.save_failed = true;
            }
        }
        self.settle();
    }

    /// Write the entry of the game as it stands (an ended game, or one left behind with at least
    /// one move). `true` when it is written or there is nothing to keep.
    fn archive_game(&mut self) -> bool {
        let Some(entry) = Entry::from_game(&self.game, now_secs()) else {
            return true;
        };
        match archive::store(&self.settings.data_dir, &entry) {
            Ok(()) => {
                self.recent = archive::list(&self.settings.data_dir);
                self.clean_analysis();
                true
            }
            Err(e) => {
                eprintln!("paperchess: archiving failed: {}", e.kind());
                false
            }
        }
    }

    /// Save once more at the end; the same rules as after a change.
    pub fn save_now(&mut self) {
        // A Lichess game saves nothing offline; the offline game is written only when it has
        // something the file does not (a change, or a save that failed).
        if !self.offline_mode() || !self.dirty {
            return;
        }
        match save::save(&self.settings.data_dir, &self.game) {
            Ok(()) => self.dirty = false,
            Err(e) => eprintln!("paperchess: saving failed: {}", e.kind()),
        }
    }

    /// The user's move as the board recognised it (`board::recognition`). Plays it, saves, and
    /// asks the engine, like a move from the screen. A pawn left on the last rank is a queen by
    /// default: then `promotionCorrection` is set and the status line says so, until the game
    /// changes or the screen corrects it. Returns whether the game accepted the move (the board
    /// code only offers legal ones; a refusal changes nothing).
    pub fn board_move(&mut self, found: &crate::board::recognition::BoardMove) -> bool {
        if self.game.user_move_uci(&found.uci).is_err() {
            return false;
        }
        if let Some(san) = self.game.moves().last() {
            self.events
                .push(json!({ "event": "boardMoved", "move": san }));
        }
        self.changed();
        if found.queen_by_default {
            if let Some(square) = found.uci.get(2..4) {
                self.correction = Some((square.to_string(), 'q'));
            }
        }
        true
    }

    /// Handle one command message. Bad input is logged and changes nothing.
    pub fn handle_command(&mut self, contents: &str) {
        if contents.len() > MAX_COMMAND_BYTES {
            eprintln!("paperchess: ignored a command of {} bytes", contents.len());
            return;
        }
        let Ok(Value::Object(command)) = serde_json::from_str::<Value>(contents) else {
            eprintln!("paperchess: ignored a command that is not a JSON object");
            return;
        };
        let text = |key: &str| command.get(key).and_then(Value::as_str);
        let Some(cmd) = text("cmd") else {
            eprintln!("paperchess: ignored a command without `cmd`");
            return;
        };
        // While the user looks at an earlier move, only stepping and flipping do anything: the
        // taps, `takeBack`, `resign`, `newGame` and `menu` are not reachable on that screen.
        if self.look.is_some() && !matches!(cmd, "state" | "look" | "flip") {
            eprintln!("paperchess: ignored {:?} while looking back", short(cmd));
            self.watch_board();
            return;
        }
        // The list, the viewer and the list of marks take their own commands, and `menu`; nothing
        // of the game.
        if matches!(self.screen, Screen::Recent | Screen::Review | Screen::Marks)
            && !matches!(
                cmd,
                "state"
                    | "menu"
                    | "recent"
                    | "recentPage"
                    | "openGame"
                    | "look"
                    | "flip"
                    | "analyse"
                    | "analysisStop"
                    | "marksList"
                    | "marksPage"
                    | "marksOpen"
                    | "marksStep"
                    | "marksClose"
                    | "exportOpen"
            )
        {
            eprintln!("paperchess: ignored {:?} outside the game", short(cmd));
            return;
        }
        // The export screen takes its own commands and nothing of the game.
        if self.screen == Screen::Export && !matches!(cmd, "state" | "export" | "exportBack") {
            eprintln!("paperchess: ignored {:?} on the export screen", short(cmd));
            return;
        }
        // The puzzle screens take their own commands; the puzzle commands work nowhere else.
        let puzzle_cmd = matches!(
            cmd,
            "puzzles"
                | "puzzleChoose"
                | "puzzleStart"
                | "puzzleNext"
                | "puzzleRetry"
                | "puzzleHint"
                | "puzzleBack"
        );
        let allowed = match self.screen {
            Screen::Puzzles => matches!(cmd, "state" | "menu" | "puzzleChoose" | "puzzleStart"),
            Screen::LocalPuzzle => matches!(
                cmd,
                "state"
                    | "move"
                    | "puzzleNext"
                    | "puzzleRetry"
                    | "puzzleHint"
                    | "puzzleBack"
                    | "flip"
                    | "exportOpen"
            ),
            Screen::Menu => !puzzle_cmd || cmd == "puzzles",
            _ => !puzzle_cmd,
        };
        if !allowed {
            eprintln!("paperchess: ignored {:?} on this screen", short(cmd));
            return;
        }
        // The catalogue takes its own commands, and `menu`; nothing of the game.
        if matches!(self.screen, Screen::Openings | Screen::Opening)
            && !matches!(
                cmd,
                "state" | "menu" | "openings" | "openingsSide" | "openOpening" | "openingPly"
            )
        {
            eprintln!("paperchess: ignored {:?} in the catalogue", short(cmd));
            return;
        }
        if cmd != "state" {
            self.recent_notice = None;
        }
        // The question about a new game is answered by the next command that is not a request
        // for the state; only `confirmNewGame` uses it.
        if cmd != "state" && cmd != "confirmNewGame" {
            self.pending_new = None;
        }
        match cmd {
            "state" => {}
            "move" if self.screen == Screen::LocalPuzzle && self.offline_mode() => {
                self.puzzle_move(text("from"), text("to"), text("promotion"))
            }
            "exportOpen" => self.export_open(),
            "export" => self.export_run(text("kind")),
            "exportBack" => self.export_back(),
            "puzzles" => self.open_puzzles(),
            "puzzleChoose" | "puzzleStart" | "puzzleNext" | "puzzleRetry" | "puzzleHint"
            | "puzzleBack"
                if !self.offline_mode() =>
            {
                eprintln!("paperchess: ignored `{cmd}` while a Lichess game or seek is open");
            }
            "puzzleChoose" => self.puzzle_choose(&command),
            "puzzleStart" | "puzzleNext" => {
                if self.puzzles.start() {
                    self.screen = Screen::LocalPuzzle;
                    self.puzzle_board_start();
                }
            }
            "puzzleRetry" => {
                self.puzzles.retry();
                self.puzzle_board_follow();
            }
            "puzzleHint" => self.puzzles.hint(),
            "puzzleBack" => {
                self.puzzles.leave();
                self.screen = Screen::Puzzles;
                self.puzzle_board_leave();
            }
            "move" if self.offline_mode() => {
                self.user_move(text("from"), text("to"), text("promotion"))
            }
            "promote" if self.offline_mode() => self.promote(text("piece")),
            "move" if self.play_active() => {
                self.play_move(text("from"), text("to"), text("promotion"));
                // A move by touch (or the picker's) is the game's new position for the board.
                self.play_board_sync();
            }
            "menu"
                if matches!(
                    self.screen,
                    Screen::Menu
                        | Screen::Offline
                        | Screen::Recent
                        | Screen::Review
                        | Screen::Openings
                        | Screen::Opening
                        | Screen::Puzzles
                        | Screen::LocalPuzzle
                ) =>
            {
                self.screen = Screen::Menu;
                self.leave_review();
                self.puzzles.leave();
                self.catalogue.close();
            }
            "analyse" => self.analyse_command(),
            "analysisStop" => self.analysis_stop(),
            "marksList" | "marksPage" | "marksOpen" | "marksStep" | "marksClose" => {
                self.marks_command(cmd, &command)
            }
            "openings" => self.open_openings(),
            "openingsSide" if self.screen == Screen::Openings => {
                self.catalogue.choose_side(text("side"))
            }
            "openOpening" if self.screen == Screen::Openings => {
                if self.catalogue.open(text("id")) {
                    self.screen = Screen::Opening;
                }
            }
            "openingPly" if self.screen == Screen::Opening => {
                self.catalogue.set_ply(command.get("ply"))
            }
            "openingsSide" | "openOpening" | "openingPly" => {
                eprintln!("paperchess: ignored {:?} on this screen", short(cmd))
            }
            "recent" if self.offline_mode() => self.open_recent(),
            "recentPage" if self.offline_mode() => self.recent_page_command(command.get("page")),
            "openGame" if self.offline_mode() => self.open_game(text("id")),
            "lichess" => self.open_lichess(),
            "lichessBack" if self.screen == Screen::LichessMenu => self.screen = Screen::Menu,
            "signIn" => self.sign_in(),
            "signInCancel" => self.sign_in_cancel(),
            "signOut" => self.sign_out(),
            "play" => self.enter_seek(),
            "seek" => self.seek_command(
                text("control"),
                command.get("rated").and_then(Value::as_bool),
            ),
            "seekCancel" => self.seek_cancel(),
            "seekBack" => self.leave_seek(),
            "continueGame" if self.offline_mode() => self.continue_game(),
            "newGame" if self.offline_mode() => {
                self.new_game(text("colour"), command.get("strength"), text("opponent"))
            }
            "confirmNewGame" if self.offline_mode() => {
                if let Some((colour, opponent, strength)) = self.pending_new.take() {
                    self.begin_game(colour, opponent, strength);
                }
            }
            "cancelNewGame" => {}
            "takeBack" if self.offline_mode() => self.take_back(),
            "resign" if self.play_active() => self.play_act(play::Act::Resign),
            "abort" if self.play_active() => self.play_act(play::Act::Abort),
            "drawOffer" if self.play_active() => self.play_act(play::Act::Offer),
            "drawAccept" if self.play_active() => self.play_act(play::Act::Accept),
            "drawDecline" if self.play_active() => self.play_act(play::Act::Decline),
            "done" => self.play_done(),
            "resign" if self.offline_mode() => {
                if self.game.resign().is_ok() {
                    self.changed();
                    self.follow_with_board(Cause::Reset);
                }
            }
            "flip" if self.play_active() => self.play_flip(),
            "flip" => match self.review.as_mut() {
                Some(r) if self.screen == Screen::Review => r.orientation = !r.orientation,
                _ if self.screen == Screen::Offline => self.game.flip(),
                _ if self.screen == Screen::LocalPuzzle => self.puzzles.flip(),
                _ => {}
            },
            "look" if self.screen == Screen::Review => self.review_look(command.get("to")),
            "look" if self.offline_mode() => self.look_command(command.get("to")),
            "restartEngine" if self.offline_mode() => self.restart_engine(),
            "move" | "promote" | "continueGame" | "newGame" | "confirmNewGame" | "takeBack"
            | "resign" | "restartEngine" | "recent" | "recentPage" | "openGame" => {
                eprintln!("paperchess: refused `{cmd}`: a Lichess game or seek is open");
            }
            "connectBoard" => {
                self.board_notice = None;
                self.board.connect();
            }
            "disconnectBoard" => self.disconnect_board(),
            other => eprintln!("paperchess: ignored the unknown command {:?}", short(other)),
        }
        self.release_net();
        self.watch_board();
    }

    /// Note a connection that ended without the user asking (unplugged, device error, no answer
    /// in time, a failing light write): its text stays in the notice line until the user acts.
    /// Called wherever the connection can change.
    fn watch_board(&mut self) {
        let now = match self.board.phase() {
            Phase::Disconnected => Seen::Off,
            Phase::Connecting { .. } => Seen::Connecting,
            Phase::Connected => Seen::Connected,
        };
        if now == Seen::Off {
            match self.seen_board {
                Seen::Connecting => self.board_notice = Some(texts::BOARD_NOT_FOUND),
                Seen::Connected => self.board_notice = Some(texts::BOARD_DISCONNECTED),
                Seen::Off => {}
            }
        }
        self.seen_board = now;
    }

    fn user_move(&mut self, from: Option<&str>, to: Option<&str>, promotion: Option<&str>) {
        let (Some(from), Some(to)) = (from, to) else {
            eprintln!("paperchess: ignored a move without `from` and `to`");
            return;
        };
        if from.len() != 2 || to.len() != 2 || promotion.is_some_and(|p| p.len() != 1) {
            eprintln!("paperchess: ignored a malformed move");
            return;
        }
        let uci = format!("{from}{to}{}", promotion.unwrap_or(""));
        match self.game.user_move_uci(&uci) {
            Ok(()) => {
                self.board_notice = None;
                self.changed();
                self.follow_with_board(Cause::Screen);
            }
            Err(e) => eprintln!("paperchess: refused the move: {e:?}"),
        }
    }

    /// `puzzles` from the menu: the choices screen, and the bundled file is read now (its first
    /// need). Not while a Lichess game is open: then nothing is read.
    fn open_puzzles(&mut self) {
        if self.lichess_open() {
            eprintln!("paperchess: ignored `puzzles` while a Lichess game is open");
            return;
        }
        self.puzzles.ensure_loaded();
        self.screen = Screen::Puzzles;
    }

    /// `puzzleChoose {source, difficulty, theme}`: any of the three, each one of its names. A
    /// command with a name that is not one changes nothing at all.
    fn puzzle_choose(&mut self, command: &serde_json::Map<String, Value>) {
        let before = self.puzzles.choices;
        let mut ok = true;
        for (key, set) in [
            (
                "source",
                Puzzles::set_source as fn(&mut Puzzles, &str) -> bool,
            ),
            ("difficulty", Puzzles::set_difficulty),
            ("theme", Puzzles::set_theme),
        ] {
            if let Some(value) = command.get(key) {
                ok &= value
                    .as_str()
                    .is_some_and(|name| set(&mut self.puzzles, name));
            }
        }
        if !ok {
            self.puzzles.choices = before;
            eprintln!("paperchess: ignored `puzzleChoose` with a bad choice");
        }
    }

    /// A move on the screen in a puzzle: judged against the stored solution; the game, the
    /// engine and the save are not touched.
    fn puzzle_move(&mut self, from: Option<&str>, to: Option<&str>, promotion: Option<&str>) {
        let (Some(from), Some(to)) = (from, to) else {
            eprintln!("paperchess: ignored a puzzle move without `from` and `to`");
            return;
        };
        if from.len() != 2 || to.len() != 2 || promotion.is_some_and(|p| p.len() != 1) {
            eprintln!("paperchess: ignored a malformed puzzle move");
            return;
        }
        self.puzzles
            .play(&format!("{from}{to}{}", promotion.unwrap_or("")));
        // A move on the screen never changes the board: it is a mismatch until the pieces
        // follow, and nothing is lit.
        self.puzzle_board_follow();
    }

    /// A puzzle was chosen: a connected board is compared with its position (new recognizer
    /// with the puzzle's parameters).
    fn puzzle_board_start(&mut self) {
        self.clear_lights();
        self.puzzle_board_wrong = false;
        self.recognizer = self.puzzle_recognizer();
    }

    /// The puzzle changed by something other than a board move (the screen, `Try again`): the
    /// board has to match it again, and nothing is lit.
    fn puzzle_board_follow(&mut self) {
        self.clear_lights();
        self.puzzle_board_wrong = false;
        let Some((pos, _)) = self.puzzles.solver_position() else {
            return;
        };
        if let Some(r) = self.recognizer.as_mut() {
            r.reanchor(pos.board().clone());
        }
    }

    /// Back from a puzzle: the board is compared with the saved game again, not the puzzle; the
    /// game itself was never touched.
    fn puzzle_board_leave(&mut self) {
        self.clear_lights();
        self.puzzle_board_wrong = false;
        if self.board.phase() == Phase::Connected {
            self.recognizer = Some(Recognizer::new(self.game.position().board().clone()));
        }
    }

    /// A recognizer for the puzzle on the screen, when a board is connected.
    fn puzzle_recognizer(&self) -> Option<Recognizer> {
        if self.board.phase() != Phase::Connected {
            return None;
        }
        let (pos, _) = self.puzzles.solver_position()?;
        Some(Recognizer::with_params(pos.board().clone(), Params::PUZZLE))
    }

    fn promote(&mut self, piece: Option<&str>) {
        let Some(piece) = piece.and_then(|p| p.chars().next().filter(|_| p.len() == 1)) else {
            eprintln!("paperchess: ignored `promote` without a piece");
            return;
        };
        // The search for the old move is dropped before the game changes.
        let was_thinking = self.game.engine() == EngineState::Thinking;
        match self.game.change_last_promotion(piece) {
            Ok(()) => {
                if was_thinking {
                    if let Some(engine) = self.engine.as_mut() {
                        let _ = engine.abort_search();
                    }
                }
                self.changed();
                self.follow_with_board(Cause::Reset);
            }
            Err(e) => eprintln!("paperchess: refused the promotion: {e:?}"),
        }
    }

    fn new_game(&mut self, colour: Option<&str>, strength: Option<&Value>, opponent: Option<&str>) {
        let colour = match colour {
            Some("white") => Color::White,
            Some("black") => Color::Black,
            _ => {
                eprintln!("paperchess: ignored `newGame` with a bad colour");
                return;
            }
        };
        let opponent = match opponent {
            None | Some("stockfish") => Opponent::Stockfish,
            Some("maia") => Opponent::Maia,
            _ => {
                eprintln!("paperchess: ignored `newGame` with a bad opponent");
                return;
            }
        };
        let number = strength
            .and_then(Value::as_u64)
            .and_then(|s| u16::try_from(s).ok());
        let Some(number) = number else {
            eprintln!("paperchess: ignored `newGame` with a bad strength");
            return;
        };
        // A new game takes only a number of its own kind: an Elo strength (or `Max`) for
        // Stockfish, a shipped Maia level for Maia.
        let ok = match opponent {
            Opponent::Stockfish => Strength::from_number(number).is_some(),
            Opponent::Maia => crate::engine::MAIA_LEVELS.contains(&number),
        };
        if !ok {
            eprintln!("paperchess: ignored `newGame` with a bad strength for {opponent:?}");
            return;
        }
        if !self.keep_old_game() {
            // The user is asked; the old game stays where it is until they say so.
            self.pending_new = Some((colour, opponent, number));
            return;
        }
        self.begin_game(colour, opponent, number);
    }

    /// The old game goes into the archive before a new one replaces it: an ended game that is
    /// not there yet (its write failed, or the app died first), or one in progress with at least
    /// one move (`Not finished`). A game that ended and whose entry says the same writes nothing.
    /// `false` when the entry could not be written.
    fn keep_old_game(&mut self) -> bool {
        let ended = self.game.status() != Status::Playing;
        // Only an entry that says what the game says counts: an older one of the same game (before
        // a take back) does not.
        let there = ended && !self.archive_failed && self.stored_entry_matches_game();
        if there || self.archive_game() {
            self.archive_failed = false;
            return true;
        }
        self.archive_failed = true;
        false
    }

    /// The archive holds an entry of this game with the same moves, result and reason.
    fn stored_entry_matches_game(&self) -> bool {
        let (Some(mut mine), Some(mut stored)) = (
            Entry::from_game(&self.game, 0),
            archive::load(&self.settings.data_dir, self.game.id()),
        ) else {
            return false;
        };
        stored.ended_at = 0;
        mine.ended_at = 0;
        mine == stored
    }

    /// Replace the game by a new one against `opponent` at `strength` (an Elo number or `Max`
    /// for Stockfish, a shipped level for Maia).
    fn begin_game(&mut self, colour: Color, opponent: Opponent, strength: u16) {
        self.board_notice = None;
        self.pending_new = None;
        self.archive_failed = false;
        self.look = None;
        self.screen = Screen::Offline;
        self.game = Game::new(colour, strength);
        self.game.set_opponent(opponent);
        // A running engine of the same kind starts the game over; one of the other kind, a
        // stopped or an ended one is replaced (at most one engine process at a time).
        let strength = match opponent {
            Opponent::Stockfish => Strength::from_number(strength).unwrap_or(DEFAULT_STRENGTH),
            Opponent::Maia => Strength::Elo(strength),
        };
        let reused = match self.engine.as_mut() {
            Some(engine)
                if engine.is_alive() && engine.kind() == EngineKind::of(opponent) =>
            {
                engine.new_game(strength).is_ok()
            }
            _ => false,
        };
        if !reused {
            // An engine of the other kind says `quit` before it is replaced.
            if let Some(engine) = self.engine.as_mut() {
                engine.quit();
            }
            self.engine = None;
        }
        self.changed();
        self.follow_with_board(Cause::Reset);
    }

    /// `look {to}` in the running game: `"back"` (enters, one move before the end), `"start"`,
    /// `"forward"`, `"end"` and `"close"` (both leave), or the number of a ply. Anything else, and
    /// a ply outside the game, changes nothing. The game, the engine and the save are not touched.
    fn look_command(&mut self, to: Option<&Value>) {
        if self.screen != Screen::Offline {
            return;
        }
        let total = self.game.uci_moves().len();
        let target = match (to, self.look) {
            (Some(Value::String(s)), cur) => match (s.as_str(), cur) {
                ("back", cur) => cur.unwrap_or(total).checked_sub(1).map(Some),
                ("start", Some(_)) => Some(Some(0)),
                ("forward", Some(c)) => Some(Some((c + 1).min(total))),
                ("end" | "close", Some(_)) => Some(None),
                _ => None,
            },
            (Some(n @ Value::Number(_)), _) => n
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| *n <= total && total > 0)
                .map(Some),
            _ => None,
        };
        match target {
            Some(Some(ply)) => self.look = Some(ply),
            Some(None) => self.leave_look(),
            None => eprintln!("paperchess: ignored a `look` outside the game"),
        }
    }

    /// `openings`: the catalogue's list, from the menu or back from an opening; nothing from the
    /// game or the archive screens.
    fn open_openings(&mut self) {
        if matches!(self.screen, Screen::Menu | Screen::Opening) {
            self.catalogue.show_list();
            self.screen = Screen::Openings;
        }
    }

    /// `recent`: the list, from the menu (first page) or back from the viewer (the page it was
    /// on).
    fn open_recent(&mut self) {
        match self.screen {
            Screen::Menu => self.recent_page = 1,
            Screen::Review | Screen::Recent | Screen::Marks => {}
            Screen::Offline
            | Screen::Openings
            | Screen::Opening
            | Screen::Puzzles
            | Screen::LocalPuzzle
            | Screen::LichessMenu
            | Screen::SignIn
            | Screen::Seek
            | Screen::Game
            | Screen::Export => return,
        }
        self.leave_review();
        self.recent_page = self.recent_page.clamp(1, self.recent_pages());
        self.screen = Screen::Recent;
    }

    /// `recentPage {page}`: a page number from 1 to the last; anything else changes nothing.
    fn recent_page_command(&mut self, page: Option<&Value>) {
        if self.screen != Screen::Recent {
            return;
        }
        let page = page
            .and_then(Value::as_u64)
            .and_then(|p| usize::try_from(p).ok())
            .filter(|p| (1..=self.recent_pages()).contains(p));
        match page {
            Some(p) => self.recent_page = p,
            None => eprintln!("paperchess: ignored `recentPage` outside the list"),
        }
    }

    /// `openGame {id}`: a listed game is read again from its file, strictly. A file that has
    /// become unreadable leaves the list, with a notice.
    fn open_game(&mut self, id: Option<&str>) {
        if self.screen != Screen::Recent {
            return;
        }
        let Some(id) = id.filter(|id| self.recent.games.iter().any(|g| g.id == *id)) else {
            eprintln!("paperchess: ignored `openGame` for a game that is not listed");
            return;
        };
        match open_review(&self.settings.data_dir, id) {
            Some(review) => {
                self.review = Some(review);
                self.screen = Screen::Review;
            }
            None => {
                self.recent.games.retain(|g| g.id != id);
                self.recent_page = self.recent_page.clamp(1, self.recent_pages());
                self.recent_notice = Some(texts::GAME_UNREADABLE);
            }
        }
    }

    /// `look {to}` in the viewer: `"start"`, `"back"`, `"forward"`, `"end"` or a ply number. A
    /// step outside the game, a ply outside it and anything else change nothing.
    fn review_look(&mut self, to: Option<&Value>) {
        let Some(r) = self.review.as_mut() else {
            return;
        };
        let total = r.entry.moves.len();
        let target = match to {
            Some(Value::String(s)) => match s.as_str() {
                "start" => Some(0),
                "back" => r.ply.checked_sub(1),
                "forward" => Some(r.ply + 1).filter(|p| *p <= total),
                "end" => Some(total),
                _ => None,
            },
            Some(n @ Value::Number(_)) => n
                .as_u64()
                .and_then(|n| usize::try_from(n).ok())
                .filter(|n| *n <= total),
            _ => None,
        };
        match target {
            Some(ply) => r.ply = ply,
            None => eprintln!("paperchess: ignored a `look` outside the game"),
        }
    }

    /// Back to the live position. The board has to match the game once before a move is read
    /// from it, unless the engine's move still waits to be made on it.
    fn leave_look(&mut self) {
        self.look = None;
        self.reanchor_board();
    }

    fn reanchor_board(&mut self) {
        let board = if self.board_on_puzzle() {
            match self.puzzles.solver_position() {
                Some((pos, _)) => pos.board().clone(),
                None => return,
            }
        } else {
            self.game.position().board().clone()
        };
        if let Some(r) = self.recognizer.as_mut() {
            if !r.awaiting_engine_move() {
                r.reanchor(board);
            }
        }
    }

    /// Show the game screen. A board that was left alone in the menu must match the game once
    /// before a move is read from it, unless the engine's move still waits to be made on it.
    fn continue_game(&mut self) {
        self.screen = Screen::Offline;
        self.reanchor_board();
    }

    fn take_back(&mut self) {
        if self.game.take_back().is_ok() {
            if let Some(engine) = self.engine.as_mut() {
                let _ = engine.abort_search();
            }
            self.changed();
            self.follow_with_board(Cause::Reset);
        }
    }

    fn restart_engine(&mut self) {
        if self.game.engine() != EngineState::Stopped {
            return;
        }
        self.engine = None;
        if self.ensure_engine() {
            self.game.engine_restarted();
            self.settle();
        }
    }

    /// Hand every engine event that is ready to the game; `true` when the state changed.
    pub fn poll_engine(&mut self) -> bool {
        let changed = self.poll_game_engine();
        self.pump_analysis() || changed
    }

    fn poll_game_engine(&mut self) -> bool {
        let mut changed = false;
        loop {
            let Some(engine) = self.engine.as_mut() else {
                return changed;
            };
            let Some(event) = engine.next_event(Duration::ZERO) else {
                return changed;
            };
            changed = true;
            let before = self.game.position().clone();
            match apply_event(&mut self.game, engine, event) {
                Applied::Played => {
                    if let Some(san) = self.game.moves().last() {
                        self.events
                            .push(json!({ "event": "engineMoved", "move": san }));
                    }
                    self.changed();
                    self.follow_with_board(Cause::Engine(before));
                }
                Applied::Stopped(_) | Applied::Dropped => {}
            }
        }
    }

    /// The position the board is compared with (the offline game, or the live Lichess game), and
    /// whether the user may move now. `read_position`, `follow_with_board` and the anchoring of a
    /// new recognizer use it instead of `self.game` directly (design 13).
    fn board_target(&self) -> BoardTarget {
        if self.play_active() {
            if let Some(target) = self.play_target() {
                return target;
            }
        }
        BoardTarget {
            position: self.game.position().clone(),
            user_may_move: self.game.status() == Status::Playing
                && self.game.turn() == self.game.user()
                && self.game.engine() == EngineState::Idle,
            over: self.game.status() != Status::Playing,
        }
    }

    /// Look at the board: its connection, and the positions it reported, which the recognizer
    /// reads. `true` when something changed that the screen shows.
    pub fn poll_board(&mut self) -> bool {
        let changed = self.poll_board_inner();
        self.watch_board();
        changed
    }

    fn poll_board_inner(&mut self) -> bool {
        let mut changed = self.board.poll();
        if self.board.phase() == Phase::Disconnected {
            // Unplugged, timed out or failed: touch play goes on, nothing is lit any more.
            changed |= self.recognizer.take().is_some();
            self.lichess_board = None;
            changed |= std::mem::take(&mut self.puzzle_board_wrong);
            self.lights_on = false;
            return changed;
        }
        let positions = self.board.take_positions();
        if self.play_active() {
            return changed | self.poll_lichess_board(positions);
        }
        changed |= self.leave_lichess_board();
        if self.board.phase() == Phase::Connected && self.recognizer.is_none() {
            self.recognizer = if self.board_on_puzzle() {
                self.puzzle_recognizer()
            } else {
                Some(Recognizer::new(
                    self.board_target().position.board().clone(),
                ))
            };
        }
        // A puzzle is compared with its own position; the game and the engine are not involved.
        if self.screen == Screen::LocalPuzzle {
            for position in positions {
                changed |= self.read_puzzle_position(position);
            }
            return changed;
        }
        // In the menu, or while looking back, the pieces may be set up for something else: no
        // position is a move, and the lights stay as they are. Nor in a Lichess game or seek: the
        // offline game is not touched.
        if self.screen != Screen::Offline || self.look.is_some() || self.lichess_mode() {
            return changed;
        }
        for position in positions {
            changed |= self.read_position(position);
        }
        changed
    }

    /// One position from the board: a move of the user, the engine's move made, or a change of
    /// what the board shows compared with the game.
    fn read_position(&mut self, report: shakmaty::Board) -> bool {
        let Some(mut recognizer) = self.recognizer.take() else {
            return false;
        };
        let before = (
            recognizer.status().clone(),
            recognizer.awaiting_engine_move(),
        );
        let target = self.board_target();
        let found = recognizer.feed(report, target.user_may_move.then_some(&target.position));
        let mut changed = false;
        if let Some(found) = found {
            if self.board_move(&found) {
                changed = true;
            } else {
                // The game refused it (it cannot happen for a move found in its position).
                recognizer.reanchor(self.game.position().board().clone());
            }
        }
        if recognizer.take_engine_move_made() {
            self.clear_lights();
            changed = true;
        }
        changed |= before
            != (
                recognizer.status().clone(),
                recognizer.awaiting_engine_move(),
            );
        self.recognizer = Some(recognizer);
        changed
    }

    /// One position from the board while a puzzle is on the screen: a move of the user is judged
    /// like one made on the screen; a correct one lights the reply to be made, a wrong one is a
    /// mismatch until the pieces are back (and the mark is already `f`).
    fn read_puzzle_position(&mut self, report: shakmaty::Board) -> bool {
        let Some(mut recognizer) = self.recognizer.take() else {
            return false;
        };
        let before = (
            recognizer.status().clone(),
            recognizer.awaiting_engine_move(),
        );
        let was_wrong = self.puzzle_board_wrong;
        let position = self.puzzles.solver_position();
        let wanted = position.as_ref().filter(|(_, open)| *open).map(|(p, _)| p);
        let found = recognizer.feed(report, wanted);
        let mut changed = false;
        if let Some(found) = found {
            changed = true;
            let outcome = self.puzzles.play(&found.uci);
            match outcome {
                Some(o) if o.step == Step::Wrong => {
                    self.puzzle_board_wrong = true;
                    if let Some((pos, _)) = &position {
                        recognizer.reanchor(pos.board().clone());
                    }
                }
                Some(o) => {
                    if let Some(reply) = o.reply {
                        recognizer.expect_engine_move(reply.before, reply.after.board().clone());
                        self.light_uci(&reply.uci);
                    }
                }
                None => {
                    if let Some((pos, _)) = &position {
                        recognizer.reanchor(pos.board().clone());
                    }
                }
            }
        }
        if recognizer.take_engine_move_made() {
            self.clear_lights();
            changed = true;
        }
        if self.puzzle_board_wrong
            && recognizer.is_synced()
            && *recognizer.status() == BoardStatus::Synced
        {
            self.puzzle_board_wrong = false;
        }
        changed |= was_wrong != self.puzzle_board_wrong
            || before
                != (
                    recognizer.status().clone(),
                    recognizer.awaiting_engine_move(),
                );
        self.recognizer = Some(recognizer);
        changed
    }

    /// Light the two squares of a move in UCI (the opponent's reply in a puzzle).
    fn light_uci(&mut self, uci: &str) {
        let squares: Vec<Square> = [uci.get(0..2), uci.get(2..4)]
            .into_iter()
            .flatten()
            .filter_map(|s| s.parse().ok())
            .collect();
        self.lights_on = self.board.write(&encode_leds(&squares));
        self.watch_board();
    }

    /// The game changed by something other than a board move: the board follows it. A board that
    /// shows another position is a mismatch until the pieces are moved (a move made by touch
    /// never changes the board). The engine's move is lit and waits to be made.
    fn follow_with_board(&mut self, cause: Cause) {
        // In a puzzle the recognizer and the lights belong to the puzzle; `puzzle_board_leave`
        // compares the board with the game again.
        if self.board_on_puzzle() {
            return;
        }
        let BoardTarget { position, over, .. } = self.board_target();
        let board = position.board().clone();
        let Some(mut recognizer) = self.recognizer.take() else {
            return;
        };
        match cause {
            Cause::Engine(before) => {
                if over {
                    self.clear_lights();
                    recognizer.reanchor(board);
                } else {
                    recognizer.expect_engine_move(before, board);
                    self.light_last_move();
                }
            }
            Cause::Screen => {
                self.clear_lights();
                recognizer.reanchor(board);
            }
            Cause::Reset => {
                self.clear_lights();
                recognizer.forget_default_queens();
                recognizer.reanchor(board);
            }
        }
        self.recognizer = Some(recognizer);
    }

    /// Light the from and to squares of the game's last move.
    fn light_last_move(&mut self) {
        let squares: Vec<Square> = self
            .game
            .uci_moves()
            .last()
            .map(|uci| [uci.get(0..2), uci.get(2..4)])
            .into_iter()
            .flatten()
            .flatten()
            .filter_map(|s| s.parse().ok())
            .collect();
        self.lights_on = self.board.write(&encode_leds(&squares));
        self.watch_board();
    }

    /// Put the lights out, when they are on and a board is there.
    fn clear_lights(&mut self) {
        if self.lights_on {
            self.lights_on = false;
            self.board.write(&encode_leds(&[]));
            self.watch_board();
        }
    }

    fn disconnect_board(&mut self) {
        self.clear_lights();
        self.board.disconnect();
        self.recognizer = None;
        self.lichess_board = None;
        self.seen_board = Seen::Off;
        self.board_notice = None;
    }

    /// The events for the frontend since the last call (message type 3).
    pub fn take_events(&mut self) -> Vec<Value> {
        std::mem::take(&mut self.events)
    }

    /// How many network handles this controller created. Zero until sign-in.
    pub fn net_created(&self) -> usize {
        self.nets_created
    }

    /// The network handle, created on first use from `Settings::lichess_url` and the timings.
    /// Only the sign-in and the stored-marker paths call it.
    pub fn ensure_net(&mut self) -> Result<&mut Net, NetError> {
        if self.net.is_none() {
            let net = Net::new(&self.settings.lichess_url, self.settings.lichess)?;
            self.nets_created += 1;
            self.net = Some(net);
        }
        self.net.as_mut().ok_or(NetError::Io)
    }

    pub fn net(&self) -> Option<&Net> {
        self.net.as_ref()
    }

    /// `Play on Lichess`: the Lichess menu. A signed-out menu opens nothing; a signed-in one
    /// asks for the name when it has none.
    fn open_lichess(&mut self) {
        if self.screen != Screen::Menu {
            return;
        }
        self.screen = Screen::LichessMenu;
        self.flow.menu_opened();
        if let Some(token) = self.flow.name_wanted() {
            if self.ensure_net().is_ok() {
                if let Some(net) = self.net.as_ref() {
                    self.flow.ask_name(net, token);
                }
            }
        }
    }

    /// `Sign in to Lichess`, `Sign in again` or `Try again`: the listener and the QR code. The
    /// network handle is made here, and nothing connects to Lichess before the callback.
    fn sign_in(&mut self) {
        let from_menu = self.screen == Screen::LichessMenu && !self.flow.is_signed_in();
        let from_seek =
            self.screen == Screen::Seek && self.seek.sign_in_again() && !self.flow.is_signed_in();
        let again = self.screen == Screen::SignIn && self.flow.sign_in_failed();
        let from_game = matches!(self.screen, Screen::Game | Screen::Seek)
            && self
                .lock
                .as_ref()
                .is_some_and(|l| l.resume == resume::Resume::SignIn)
            && !self.flow.is_signed_in();
        if from_game {
            return self.open_resume_sign_in();
        }
        if !(from_menu || from_seek || again) {
            return;
        }
        if from_menu {
            self.sign_in_from_seek = false;
        } else if from_seek {
            self.sign_in_from_seek = true;
        }
        self.screen = Screen::SignIn;
        let origin = self.settings.lichess_url.clone();
        if self.ensure_net().is_err() {
            self.flow.sign_in_unavailable();
        } else if let Some(net) = self.net.as_ref() {
            self.flow.start_sign_in(net, &origin);
        }
    }

    /// `Cancel` on the sign-in screen (refused while the code is being exchanged).
    fn sign_in_cancel(&mut self) {
        if self.screen == Screen::SignIn && self.flow.cancel_sign_in() {
            self.screen = if self.sign_in_from_game {
                self.resume_sign_in_cancelled()
            } else {
                self.sign_in_return()
            };
        }
    }

    /// Where a sign-in that ended returns to: the Lichess menu, or the seek screen it came from.
    fn sign_in_return(&mut self) -> Screen {
        if self.sign_in_from_game {
            return self.resume_signed_in();
        }
        if std::mem::take(&mut self.sign_in_from_seek) && self.return_to_seek() {
            Screen::Seek
        } else {
            Screen::LichessMenu
        }
    }

    /// `Sign out` in the Lichess menu: the file goes at once, the revoke request after it.
    fn sign_out(&mut self) {
        if self.screen != Screen::LichessMenu || !self.flow.can_sign_out() {
            return;
        }
        if self.flow.is_signed_in() && self.ensure_net().is_ok() {
            self.flow.sign_out(self.net.as_ref());
        } else {
            self.flow.sign_out(None);
        }
    }

    /// Drop the network handle when nothing needs it: no sign-in in progress, no request on its
    /// way, no stream. The threads end with it.
    fn release_net(&mut self) {
        let idle = self
            .net
            .as_ref()
            .is_some_and(|n| n.active_streams().is_empty());
        let checking = self.lock.as_ref().is_some_and(|l| l.check.is_some());
        if idle && !self.flow.busy() && !checking && !self.seek_needs_net() {
            self.net = None;
        }
    }

    /// The inbox's wake descriptor for the loop's `poll`, when a handle exists.
    pub fn net_fd(&self) -> Option<std::os::fd::RawFd> {
        self.net.as_ref().map(Net::wake_fd)
    }

    /// One loop turn of the network: take at most [`EVENTS_PER_TURN`] events from the inbox (the
    /// rest wait for the next turn, so the socket, the signals and the board are looked at
    /// between). Nothing routes them yet: the sign-in and the games (sections 3 and 4) do.
    pub fn poll_net(&mut self) -> Vec<NetEvent> {
        let Some(net) = self.net.as_mut() else {
            return Vec::new();
        };
        let events = net.drain(EVENTS_PER_TURN);
        let mut left = Vec::new();
        let mut check_answer = None;
        let check_id = self
            .lock
            .as_ref()
            .and_then(|l| l.check.as_ref())
            .map(|c| c.id);
        for event in events {
            // The deadline check of a lock is the controller's, not the account flow's.
            if matches!(&event, NetEvent::Response { id, .. } if Some(*id) == check_id) {
                if let NetEvent::Response { result, .. } = event {
                    if matches!(&result, Ok(r) if r.status == 401) {
                        // The token is dead: the account flow learns it too.
                        let reaction = self.flow.token_rejected();
                        self.net_changed |= reaction.changed;
                        self.stop_all_streams();
                        check_answer = Some(Err(NetError::Status(401)));
                    } else {
                        check_answer = Some(result);
                    }
                }
                continue;
            }
            match event {
                // The streams belong to the seek and the game.
                NetEvent::Stream { kind, event, gen } => {
                    // `drain` checked the generation once for the whole batch: an event of a stream
                    // that an earlier event of the batch stopped is dropped here.
                    if self.net.as_ref().and_then(|n| n.current_gen(kind)) == Some(gen) {
                        self.on_stream(kind, event);
                    }
                    continue;
                }
                NetEvent::Response { id, result } if self.on_seek_response(id, &result) => {
                    continue;
                }
                NetEvent::Response { id, result } if self.on_play_response(id, &result) => {
                    continue;
                }
                event @ (NetEvent::Auth { .. }
                | NetEvent::SignedIn { .. }
                | NetEvent::Response { .. }) => {
                    let Some(net) = self.net.as_ref() else {
                        left.push(event);
                        continue;
                    };
                    let reaction = self.flow.on_event(net, event);
                    self.net_changed |= reaction.changed;
                    if reaction.to_menu {
                        self.screen = self.sign_in_return();
                        if self.screen == Screen::Seek {
                            self.seek_signed_in_again();
                        }
                    }
                    if reaction.unauthorized {
                        if self.screen == Screen::Seek || self.play_active() {
                            self.seek_unauthorized();
                        } else {
                            self.stop_all_streams();
                        }
                    }
                }
            }
        }
        if let Some(answer) = check_answer {
            self.finish_check(&answer);
        }
        self.release_net();
        left
    }

    /// The network changed what a screen shows since the last call.
    pub fn take_net_changed(&mut self) -> bool {
        std::mem::take(&mut self.net_changed)
    }

    /// The board device's descriptor for the loop's `poll`, when one is open.
    pub fn board_fd(&self) -> Option<std::os::fd::RawFd> {
        self.board.poll_fd()
    }

    /// The one exit path (signal, socket closed, terminate message, a failing socket), in this
    /// order: the USB port to `gadget`, the board released, the engine killed, the game saved.
    /// Safe to call again.
    pub fn shutdown(&mut self) {
        self.board.shutdown();
        // A running analysis is stopped and its finished positions are written.
        self.end_run_for_shutdown();
        if let Some(mut engine) = self.engine.take() {
            engine.kill();
        }
        self.count_lock(Instant::now(), lock::wall_now_ms());
        let _ = self.write_marker();
        self.save_now();
    }

    /// How long the loop may wait for the socket.
    pub fn wait(&self) -> Duration {
        if self.analysis.busy() {
            return analysis::SEARCH_WAIT;
        }
        let mut wait = match self
            .engine
            .as_ref()
            .and_then(Engine::due_in)
            .or_else(|| self.analysis.due_in())
        {
            Some(due) => due.min(MAX_WAIT),
            None => MAX_WAIT,
        };
        if let Some(net) = &self.net {
            if net.has_pending() {
                return Duration::ZERO;
            }
            if let Some(due) = net.next_due(Instant::now()) {
                wait = wait.min(due);
            }
        }
        let now = Instant::now();
        for due in [
            self.lock_due(now),
            self.resume_due(now),
            self.seek_due(),
            self.play_due(now),
        ]
        .into_iter()
        .flatten()
        {
            wait = wait.min(due);
        }
        wait
    }

    /// The status line: what the screen shows (design decision 9, "Status priority").
    pub fn status_text(&self) -> String {
        self.status_str().to_string()
    }

    fn status_str(&self) -> Cow<'static, str> {
        if self.lock.is_some() {
            return Borrowed(self.resume_text());
        }
        if let Some(ply) = self.look {
            return Owned(texts::looking_at(ply, self.game.uci_moves().len()));
        }
        if let Some(over) = self.game.status_text() {
            return Owned(over);
        }
        let opponent_name = self.game.opponent().name();
        if self.game.engine() == EngineState::Stopped {
            return Borrowed(match self.game.opponent() {
                Opponent::Stockfish => texts::ENGINE_STOPPED,
                Opponent::Maia => texts::MAIA_STOPPED,
            });
        }
        if self.correction.is_some() {
            return Borrowed(texts::PROMOTED_TO_QUEEN);
        }
        if let Some(text) = self
            .recognizer
            .as_ref()
            .and_then(|r| recognition::status_text(r.status()))
        {
            return Owned(text);
        }
        if self
            .recognizer
            .as_ref()
            .is_some_and(Recognizer::awaiting_engine_move)
        {
            return Owned(texts::make_engine_move(opponent_name));
        }
        if self.game.engine() == EngineState::Thinking {
            return Borrowed(match self.game.opponent() {
                Opponent::Stockfish => texts::THINKING,
                Opponent::Maia => texts::MAIA_THINKING,
            });
        }
        if self.users_turn_on_the_board() {
            return Borrowed(texts::YOUR_MOVE_ON_BOARD);
        }
        Borrowed(texts::YOUR_MOVE)
    }

    /// The notice line: at most two of the lock notice, a failed save, a damaged save, the text of
    /// a lock that ended (or a game that did not start), the USB port and the board's connection,
    /// in this order.
    fn notice_text(&self) -> String {
        if self.look.is_some() {
            return self.look_notice();
        }
        let connection = match self.board.phase() {
            Phase::Connecting { .. } => Some(texts::BOARD_CONNECTING),
            _ => self.board_notice,
        };
        let usb = (self.board.gadget_pending() || self.board.host_failed())
            .then_some(texts::USB_NOT_SWITCHED);
        let locked = self.lock_notice();
        let all = [
            locked.as_deref(),
            self.save_failed.then_some(texts::SAVE_FAILED),
            self.archive_failed.then_some(texts::ARCHIVE_FAILED),
            self.startup_notice,
            self.lock_ended,
            usb,
            connection,
        ];
        all.into_iter()
            .flatten()
            .take(2)
            .collect::<Vec<_>>()
            .join(texts::NOTICE_SEPARATOR)
    }

    /// The notice line while looking back: what waits in the live game, then a failed save or
    /// archive write (the board's own notices come back after `Close`).
    fn look_notice(&self) -> String {
        let waiting = if self.lights_on && self.board.phase() == Phase::Connected {
            Some(texts::waiting_engine_move(self.game.opponent().name()))
        } else if self.game.status() == Status::Playing && self.game.turn() == self.game.user() {
            Some(texts::WAITING_YOUR_MOVE.to_string())
        } else {
            None
        };
        [
            waiting,
            self.save_failed.then_some(texts::SAVE_FAILED.to_string()),
            self.archive_failed.then_some(texts::ARCHIVE_FAILED.to_string()),
        ]
        .into_iter()
        .flatten()
        .take(2)
        .collect::<Vec<_>>()
        .join(texts::NOTICE_SEPARATOR)
    }

    /// The user can move now, and the board has matched the game. Until it has (right after connect,
    /// after a take back) the status stays empty: no text of the spec fits, and the mismatch text
    /// comes by itself if the board does not match.
    fn users_turn_on_the_board(&self) -> bool {
        self.game.status() == Status::Playing
            && self.game.turn() == self.game.user()
            && self.game.engine() == EngineState::Idle
            && self.recognizer.as_ref().is_some_and(|r| {
                // Synced: the board has matched the game since the last re-anchor, so a move can
                // be read. A piece in the air (settling) changes nothing after that.
                r.is_synced()
                    && !r.awaiting_engine_move()
                    && !matches!(r.status(), BoardStatus::Mismatch(_))
            })
    }

    /// `"mismatch"` when the board shows what the game does not, `"makeMove"` while the engine's
    /// move waits to be made on it, else `"none"`.
    fn board_wait(&self) -> &'static str {
        match &self.recognizer {
            Some(r) if matches!(r.status(), BoardStatus::Mismatch(_)) => "mismatch",
            Some(r) if r.awaiting_engine_move() => "makeMove",
            _ => "none",
        }
    }

    fn mismatch_squares(&self) -> Vec<String> {
        match self.recognizer.as_ref().map(Recognizer::status) {
            Some(BoardStatus::Mismatch(squares)) => squares.clone(),
            _ => Vec::new(),
        }
    }

    /// The state message (design decision 9).
    pub fn state(&self) -> Value {
        let mut state = self.game_state();
        let Some(map) = state.as_object_mut() else {
            return state;
        };
        let screen = match self.screen {
            Screen::Menu => "menu",
            Screen::Offline => "offline",
            Screen::Recent => "recent",
            Screen::LichessMenu => "lichessMenu",
            Screen::SignIn => "signIn",
            Screen::Seek => "seek",
            Screen::Game => "game",
            Screen::Review => "review",
            Screen::Puzzles => "puzzles",
            Screen::LocalPuzzle => "localPuzzle",
            Screen::Export => "export",
            Screen::Marks => "marks",
            Screen::Openings => "openings",
            Screen::Opening => "opening",
        };
        map.insert("screen".into(), json!(screen));
        if self.play_active() {
            for (key, value) in self.play_fields() {
                map.insert(key.into(), value);
            }
        } else if self.screen == Screen::Game {
            // A locked Lichess game before its stream (`Screen::Game` is only the Lichess game
            // screen; the offline game is `Screen::Offline`): not the offline game's players.
            map.insert("players".into(), play::no_game_players());
        }
        for (key, value) in self.catalogue.state(self.screen == Screen::Openings) {
            map.insert(key.into(), value);
        }
        let (solved, failed) = self.puzzles.menu_counts();
        map.insert(
            "puzzleMenu".into(),
            json!({
                "available": !self.lichess_open(),
                "notice": if self.lichess_open() { texts::PUZZLES_NOT_AVAILABLE } else { "" },
                "progress": texts::puzzle_progress(solved, failed),
            }),
        );
        map.insert(
            "puzzles".into(),
            if self.screen == Screen::Puzzles {
                self.puzzles.screen_state()
            } else {
                Value::Null
            },
        );
        if self.screen == Screen::LocalPuzzle {
            for (key, value) in self.puzzles.puzzle_fields().unwrap_or_default() {
                map.insert(key.into(), value);
            }
            if let Some(text) = self.puzzle_board_status() {
                map.insert("status".into(), json!(text));
            }
        }
        map.insert(
            "lichess".into(),
            match self.screen {
                Screen::LichessMenu => self.flow.menu_state(),
                Screen::SignIn => self.flow.sign_in_state(),
                Screen::Seek => self.seek_state(),
                Screen::Game if self.play_active() => self.play_lichess_state(),
                Screen::Game if self.resume_sign_in_wanted() => {
                    json!({ "info": self.status_text(), "signInAgain": true, "canDone": false })
                }
                _ => Value::Null,
            },
        );
        map.insert("recentCount".into(), json!(self.recent.games.len()));
        map.insert("recentUnreadable".into(), json!(self.recent.unreadable));
        map.insert(
            "recent".into(),
            if self.screen == Screen::Recent {
                self.recent_state()
            } else {
                Value::Null
            },
        );
        if self.screen == Screen::Recent {
            map.insert("notice".into(), json!(self.recent_notice.unwrap_or("")));
        }
        if let (Screen::Review | Screen::Marks, Some(r)) = (self.screen, &self.review) {
            for (key, value) in self.review_fields(r) {
                map.insert(key.into(), value);
            }
        }
        self.export_fields(map);
        self.analysis_fields(map);
        state
    }

    /// The status line of a puzzle when the board has something to say: a wrong move made on it,
    /// or a position that is not the puzzle's. The screen's own status comes through otherwise.
    fn puzzle_board_status(&self) -> Option<String> {
        if self.puzzle_board_wrong {
            return Some(texts::NOT_THE_SOLUTION_ON_BOARD.to_string());
        }
        let solved = self
            .puzzles
            .solver_position()
            .is_some_and(|(_, open)| !open);
        if solved {
            return None;
        }
        self.recognizer
            .as_ref()
            .and_then(|r| recognition::status_text(r.status()))
    }

    /// What the viewer shows instead of the running game's fields.
    fn review_fields(&self, r: &Review) -> Vec<(&'static str, Value)> {
        let side = |c: Color| if c == Color::White { "white" } else { "black" };
        let pos = &r.positions[r.ply];
        let plies = r.entry.moves.len();
        let result = (r.ply == plies)
            .then(|| texts::result_status(&r.entry.summary()))
            .flatten();
        // The result comes first, also for a game resigned before its first move.
        let status = match result {
            Some(text) => text.to_string(),
            None if r.ply == 0 => texts::START_POSITION.to_string(),
            None => texts::move_of(r.ply, plies),
        };
        let last_move = r
            .ply
            .checked_sub(1)
            .and_then(|i| r.entry.moves.get(i))
            .map(|uci| json!({ "from": uci.get(0..2), "to": uci.get(2..4) }));
        let check = pos
            .is_check()
            .then(|| pos.board().king_of(pos.turn()))
            .flatten();
        let source = r.entry.source;
        vec![
            ("fen", json!(fen_of(pos))),
            ("orientation", json!(side(r.orientation))),
            ("turn", json!(side(pos.turn()))),
            ("userColour", json!(side(r.entry.colour.color()))),
            ("legalMoves", json!(Vec::<String>::new())),
            ("moves", json!(r.sans)),
            ("lastMove", json!(last_move)),
            ("status", json!(status)),
            ("notice", json!("")),
            (
                "opponent",
                json!(texts::opponent_played(
                    source.name(),
                    &strength_label(
                        match source {
                            crate::archive::Source::Stockfish => Opponent::Stockfish,
                            crate::archive::Source::Maia => Opponent::Maia,
                        },
                        r.entry.strength
                    ),
                    r.entry.colour.color() == Color::White
                )),
            ),
            (
                "players",
                opponent_players_by_source(
                    source,
                    r.entry.colour.color(),
                    r.entry.strength,
                    &crate::material::at_ply(
                        &r.positions,
                        r.entry.moves.iter().map(String::as_str),
                        r.ply,
                    ),
                ),
            ),
            ("strength", json!(r.entry.strength)),
            ("gameOver", json!(false)),
            ("check", json!(check.map(|sq| sq.to_string()))),
            ("engine", json!("idle")),
            ("boardWait", json!("none")),
            ("mismatchSquares", json!(Vec::<String>::new())),
            ("promotionCorrection", Value::Null),
            (
                "view",
                json!({ "kind": "archive", "ply": r.ply, "plies": plies }),
            ),
        ]
    }

    /// The page of the list that is shown.
    fn recent_state(&self) -> Value {
        let now = now_secs();
        let pages = self.recent_pages();
        let page = self.recent_page.clamp(1, pages);
        let rows: Vec<Value> = self
            .recent
            .games
            .iter()
            .skip((page - 1) * RECENT_PAGE_SIZE)
            .take(RECENT_PAGE_SIZE)
            .map(|s| {
                json!({
                    "id": s.id,
                    "title": texts::row_result(s),
                    "detail": texts::row_detail(s, now),
                })
            })
            .collect();
        json!({
            "count": self.recent.games.len(),
            "page": page,
            "pages": pages,
            "unreadable": self.recent.unreadable,
            "rows": rows,
        })
    }

    fn recent_pages(&self) -> usize {
        self.recent.games.len().div_ceil(RECENT_PAGE_SIZE).max(1)
    }

    /// The running game's fields (the menu, the game screen, and the base of the others).
    fn game_state(&self) -> Value {
        let g = &self.game;
        let side = |c: Color| if c == Color::White { "white" } else { "black" };
        let playing = g.status() == Status::Playing;
        let thinking = g.engine() == EngineState::Thinking;
        let in_progress = playing && (!g.moves().is_empty() || thinking);
        let ucis = g.uci_moves();
        let look = self.look.filter(|l| *l <= ucis.len());
        let shown = look.unwrap_or(ucis.len());
        let last_move = shown
            .checked_sub(1)
            .and_then(|i| ucis.get(i))
            .map(|uci| json!({ "from": uci.get(0..2), "to": uci.get(2..4) }));
        let opponent = texts::opponent(
            g.opponent().name(),
            &strength_label(g.opponent(), g.strength()),
            g.user() == Color::White,
        );
        let pos = g.position_at(shown).unwrap_or_else(|| g.position());
        let check = pos
            .is_check()
            .then(|| pos.board().king_of(pos.turn()))
            .flatten();
        let material = g.material_at(shown);
        let players = opponent_players(g.user(), g.opponent(), g.strength(), &material);
        json!({
            "fen": if look.is_some() { fen_of(pos) } else { g.fen() },
            "players": players,
            "orientation": side(g.orientation()),
            "turn": side(pos.turn()),
            "userColour": side(g.user()),
            "legalMoves": if look.is_some() { Vec::new() } else { g.legal_uci_moves() },
            "view": look.map(|ply| json!({ "kind": "live", "ply": ply, "plies": ucis.len() })),
            "moves": g.moves(),
            "lastMove": last_move,
            "status": self.status_text(),
            "notice": self.notice_text(),
            "opponent": opponent,
            "strength": g.strength(),
            "gameOver": !playing && look.is_none(),
            "check": check.map(|sq| sq.to_string()),
            "engine": match g.engine() {
                EngineState::Idle => "idle",
                EngineState::Thinking => "thinking",
                EngineState::Stopped => "stopped",
            },
            "board": match self.board.phase() {
                Phase::Disconnected => "disconnected",
                Phase::Connecting { .. } => "connecting",
                Phase::Connected => "connected",
            },
            "boardAvailable": self.board.available(),
            "boardWait": self.board_wait(),
            "mismatchSquares": self.mismatch_squares(),
            "battery": self.board.battery().map(|b| json!({ "percent": b.percent, "charging": b.charging })),
            "keepFailed": self.pending_new.is_some(),
            "gameInProgress": in_progress,
            "promotionCorrection": self
                .correction
                .as_ref()
                .map(|(square, piece)| json!({ "square": square, "piece": piece.to_string() })),
        })
    }
}

/// Read an archived game again from its file and work out its positions. `None` when the file
/// is not a good entry any more.
fn open_review(dir: &std::path::Path, id: &str) -> Option<Review> {
    let entry = archive::load(dir, id)?;
    let positions = entry.positions().ok()?;
    let mut sans = Vec::with_capacity(entry.moves.len());
    for (m, pos) in entry.moves.iter().zip(&positions) {
        let uci: shakmaty::uci::UciMove = m.parse().ok()?;
        let mv = uci.to_move(pos).ok()?;
        let mut next = pos.clone();
        sans.push(shakmaty::san::SanPlus::from_move_and_play_unchecked(&mut next, mv).to_string());
    }
    Some(Review {
        ply: entry.moves.len(),
        orientation: entry.colour.color(),
        an: analysis::ReviewAnalysis::load(dir, &entry),
        entry,
        positions,
        sans,
    })
}

/// The FEN of a position.
fn fen_of(pos: &Chess) -> String {
    shakmaty::fen::Fen::from_position(pos, shakmaty::EnPassantMode::Legal).to_string()
}

fn now_secs() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn short(text: &str) -> String {
    text.chars().take(40).collect()
}

fn send_state(endpoint: &mut Endpoint, controller: &Controller) -> Result<(), AppError> {
    endpoint.send(TYPE_STATE, &controller.state().to_string())
}

/// Entry point of the backend: `socket_path` is argv[1], given by AppLoad.
///
/// The order is the safety of the USB port: the signal handlers and the request to die with the
/// parent come first (on the main thread, before any other thread), then `gadget` is written,
/// before anything else that could fail.
pub fn run(socket_path: Option<String>) -> ExitCode {
    let signals = match Signals::install() {
        Ok(s) => Some(s),
        Err(e) => {
            eprintln!("paperchess: signal handlers not installed: {e}");
            None
        }
    };
    let parent_gone = signals::die_with_parent();
    let settings = Settings::from_env();
    // Without the role file (not a reMarkable 2) nothing is written; `BoardLink` uses the same value.
    let role = UsbRole::new(&settings.role_path);
    if settings.role_available {
        if let Err(e) = role.gadget() {
            eprintln!(
                "paperchess: could not write gadget to the USB role: {}",
                e.kind()
            );
        }
    }
    // For the wrapper's test: a backend that panics at start. Set by hand it only makes the app
    // stop at once, which the wrapper then covers.
    if std::env::var_os("PAPERCHESS_TEST_PANIC").is_some() {
        panic!("PAPERCHESS_TEST_PANIC is set");
    }
    if parent_gone {
        // The wrapper is gone: nobody is there to talk to, and no game is loaded yet.
        eprintln!("paperchess: the parent process is gone; exiting");
        return ExitCode::SUCCESS;
    }
    let Some(path) = socket_path else {
        eprintln!("usage: entry <socket path>");
        return ExitCode::from(2);
    };
    let mut endpoint = match Endpoint::connect(&path) {
        Ok(e) => e,
        Err(e) => {
            eprintln!("cannot connect to {path}: {e}");
            return ExitCode::FAILURE;
        }
    };
    let mut controller = Controller::new(settings);
    let code = serve(&mut endpoint, &mut controller, signals.as_ref());
    controller.shutdown();
    code
}

/// What one wait found.
#[derive(Default)]
struct Ready {
    socket: bool,
    signal: bool,
}

/// Wait for the socket, the signal pipe and the board device (a completed transfer makes a usbfs
/// descriptor writable), at most `timeout`. The board needs no answer here: it only wakes the
/// loop, which looks at the board every round.
fn wait_for(
    socket: RawFd,
    signal: Option<RawFd>,
    device: Option<RawFd>,
    net: Option<RawFd>,
    timeout: Duration,
) -> io::Result<Ready> {
    let mut fds = vec![libc::pollfd {
        fd: socket,
        events: libc::POLLIN,
        revents: 0,
    }];
    if let Some(fd) = signal {
        fds.push(libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
    }
    if let Some(fd) = device {
        fds.push(libc::pollfd {
            fd,
            events: libc::POLLOUT,
            revents: 0,
        });
    }
    if let Some(fd) = net {
        fds.push(libc::pollfd {
            fd,
            events: libc::POLLIN,
            revents: 0,
        });
    }
    let ms = timeout.as_millis().min(i32::MAX as u128) as libc::c_int;
    // SAFETY: `fds` is a valid array of `fds.len()` pollfds.
    let r = unsafe { libc::poll(fds.as_mut_ptr(), fds.len() as libc::nfds_t, ms) };
    if r >= 0 {
        return Ok(Ready {
            socket: fds[0].revents != 0,
            signal: signal.is_some() && fds[1].revents != 0,
        });
    }
    let e = io::Error::last_os_error();
    if e.kind() == io::ErrorKind::Interrupted {
        // A signal came in: back to the loop, which looks at the signal pipe first.
        return Ok(Ready::default());
    }
    Err(e)
}

/// The loop; returns when the socket closes, AppLoad says terminate, a signal arrives or the
/// socket fails. The caller runs [`Controller::shutdown`] after it, so every way out is one
/// path.
pub fn serve(
    endpoint: &mut Endpoint,
    controller: &mut Controller,
    signals: Option<&Signals>,
) -> ExitCode {
    loop {
        let ready = match wait_for(
            endpoint.as_raw_fd(),
            signals.map(Signals::fd),
            controller.board_fd(),
            controller.net_fd(),
            controller.wait(),
        ) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("appload: {e}");
                return ExitCode::FAILURE;
            }
        };
        if ready.signal && signals.is_some_and(Signals::take) {
            return ExitCode::SUCCESS;
        }
        // Whatever the socket brings, the engine and the board get their look; one state
        // goes out if anything changed or a command came.
        let mut send = false;
        if ready.socket {
            match endpoint.try_recv() {
                Ok(None) => {}
                Ok(Some(Event::Message { kind, contents })) => {
                    if kind == TYPE_COMMAND {
                        controller.handle_command(&contents);
                    } else {
                        eprintln!("paperchess: ignored a message of type {kind}");
                    }
                    send = true;
                }
                Ok(Some(Event::Terminate)) | Ok(Some(Event::Closed)) => return ExitCode::SUCCESS,
                Ok(Some(Event::Log { kind, .. })) => eprintln!("appload: system message {kind}"),
                Err(AppError::Malformed(why)) => eprintln!("appload: ignored frame: {why}"),
                Err(e) => {
                    eprintln!("appload: {e}");
                    return ExitCode::FAILURE;
                }
            }
        }
        send |= controller.poll_engine();
        send |= controller.poll_lock(Instant::now(), lock::wall_now_ms());
        send |= controller.poll_seek(Instant::now(), lock::wall_now_ms());
        send |= controller.poll_game(Instant::now(), lock::wall_now_ms());
        send |= controller.poll_board();
        // The account events and the seek's are handled in `poll_net`.
        drop(controller.poll_net());
        send |= controller.take_net_changed();
        debug_assert!(
            !(controller.lichess_mode() && controller.engine_running()),
            "an engine runs in a Lichess mode"
        );
        if send && send_state(endpoint, controller).is_err() {
            return ExitCode::SUCCESS;
        }
        // The events come after the state they belong to.
        for event in controller.take_events() {
            if endpoint.send(TYPE_EVENT, &event.to_string()).is_err() {
                return ExitCode::SUCCESS;
            }
        }
    }
}

/// The label of a strength number: the Elo/`Max` label for Stockfish, the (shipped) level for
/// Maia.
fn strength_label(opponent: Opponent, number: u16) -> String {
    match opponent {
        Opponent::Stockfish => Strength::from_number(number)
            .unwrap_or(DEFAULT_STRENGTH)
            .label(),
        Opponent::Maia => crate::engine::maia_level(number).to_string(),
    }
}

/// The `players` of an offline game: `You` for the user's colour, the opponent's name with its
/// strength label for the other (`Stockfish` `1800`, `Maia` `1500`), both with what they
/// captured and their lead, and no clocks.
pub(crate) fn opponent_players(
    user: Color,
    opponent: Opponent,
    strength: u16,
    material: &crate::material::Material,
) -> Value {
    let (name, label) = (opponent.name(), strength_label(opponent, strength));
    let side = |c: Color| {
        let (name, kind, rating) = if c == user {
            (texts::YOU, "person", "")
        } else {
            (name, "engine", label.as_str())
        };
        player_json(name, kind, rating, material, c, "", false)
    };
    json!({ "white": side(Color::White), "black": side(Color::Black) })
}

/// [`opponent_players`] for an archived game, whose opponent kind is its `source`.
pub(crate) fn opponent_players_by_source(
    source: crate::archive::Source,
    user: Color,
    strength: u16,
    material: &crate::material::Material,
) -> Value {
    let opponent = match source {
        crate::archive::Source::Stockfish => Opponent::Stockfish,
        crate::archive::Source::Maia => Opponent::Maia,
    };
    opponent_players(user, opponent, strength, material)
}

/// One side of the `players` object of the state message (design decision 3 of
/// `game-screen-players`): who it is, what it has captured, its lead and its clock.
pub(crate) fn player_json(
    name: &str,
    kind: &str,
    rating: &str,
    material: &crate::material::Material,
    colour: Color,
    clock: &str,
    clock_running: bool,
) -> Value {
    json!({
        "name": name,
        "kind": kind,
        "rating": rating,
        "captured": material.captured(colour),
        "lead": material.lead(colour),
        "clock": clock,
        "clockRunning": clock_running,
    })
}
