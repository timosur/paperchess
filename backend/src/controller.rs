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

use std::ffi::OsString;
use std::io;
use std::os::fd::{AsRawFd, RawFd};
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Duration;

use serde_json::{json, Value};
use shakmaty::Color;

use crate::appload::{Endpoint, Error as AppError, Event};
use crate::board::device::{DeviceOpener, UsbPaths, UsbfsOpener};
use crate::board::link::{BoardLink, Phase, DEFAULT_BOARD_WAIT};
use crate::engine::{
    apply_event, available_engine, cleanup_if_over, request_pending, Applied, Engine, EngineConfig,
    Level, DEFAULT_ENGINE_PATH,
};
use crate::game::{EngineState, Game, Status};
use crate::save::{self, Loaded};
use crate::signals::{self, Signals};
use crate::texts;
use crate::usb_role::UsbRole;

#[cfg(test)]
mod tests;

/// Message type of a command (frontend → backend).
pub const TYPE_COMMAND: i32 = 1;
/// Message type of a state (backend → frontend).
pub const TYPE_STATE: i32 = 2;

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
/// - `PAPERCHESS_ENGINE`: the engine program (default [`DEFAULT_ENGINE_PATH`]);
/// - `PAPERCHESS_ENGINE_ARG`: one argument for it, such as the script of a fake engine run by
///   `bash`;
/// - `PAPERCHESS_MOVETIME_MS`: the engine's time per move, in milliseconds (default 3000), clamped
///   to 50–10000.
///   to 50–10000;
/// - `PAPERCHESS_USB_ROLE`: the role file of the USB port (default [`crate::usb_role::DEFAULT_ROLE_PATH`]);
/// - `PAPERCHESS_USB_SYSFS`, `PAPERCHESS_USB_DEVFS`: where the board is looked for (defaults
///   `/sys/bus/usb/devices` and `/dev/bus/usb`);
/// - `PAPERCHESS_BOARD_WAIT_MS`: how long the board has to appear after `connectBoard` (default
///   10000), clamped to 50–60000.
#[derive(Debug, Clone)]
pub struct Settings {
    pub data_dir: PathBuf,
    pub engine_path: PathBuf,
    pub engine_args: Vec<OsString>,
    pub movetime_ms: Option<u64>,
    pub role_path: PathBuf,
    pub usb: UsbPaths,
    pub board_wait: Duration,
}

impl Settings {
    pub fn from_env() -> Settings {
        let var = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
        Settings {
            data_dir: var("PAPERCHESS_DATA_DIR")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(save::DEFAULT_DATA_DIR)),
            engine_path: var("PAPERCHESS_ENGINE")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from(DEFAULT_ENGINE_PATH)),
            engine_args: var("PAPERCHESS_ENGINE_ARG").into_iter().collect(),
            movetime_ms: var("PAPERCHESS_MOVETIME_MS")
                .and_then(|v| v.to_str().and_then(|s| s.parse::<u64>().ok()))
                .map(|ms| ms.clamp(MIN_MOVETIME_MS, MAX_MOVETIME_MS)),
            role_path: UsbRole::from_env().path().to_path_buf(),
            usb: UsbPaths::from_env(),
            board_wait: var("PAPERCHESS_BOARD_WAIT_MS")
                .and_then(|v| v.to_str().and_then(|s| s.parse::<u64>().ok()))
                .map(|ms| Duration::from_millis(ms.clamp(MIN_BOARD_WAIT_MS, MAX_BOARD_WAIT_MS)))
                .unwrap_or(DEFAULT_BOARD_WAIT),
        }
    }
}

pub struct Controller {
    settings: Settings,
    game: Game,
    engine: Option<Engine>,
    /// The text of the damaged-save fallback, until the game changes.
    startup_notice: Option<&'static str>,
    /// The last save failed; cleared by the next one that works.
    save_failed: bool,
    /// The user's last move came from the board as a queen promotion by default: the square of
    /// the queen and its piece, until the game changes (or the screen corrects it).
    correction: Option<(String, char)>,
    /// The USB role, the board device and where the connection stands.
    board: BoardLink,
}

impl Controller {
    /// Restore the saved game (or start a new one) and start the engine when the game needs it.
    /// Call it on the thread that will run the loop.
    pub fn new(settings: Settings) -> Controller {
        let opener = Box::new(UsbfsOpener {
            paths: settings.usb.clone(),
        });
        Controller::with_opener(settings, opener)
    }

    /// [`Controller::new`] with another way to open the board (tests). The port is put in
    /// `gadget` before anything else.
    pub fn with_opener(settings: Settings, opener: Box<dyn DeviceOpener>) -> Controller {
        let board = BoardLink::new(
            UsbRole::new(&settings.role_path),
            opener,
            settings.board_wait,
        );
        let (game, notice) = match save::load(&settings.data_dir) {
            Loaded::Restored { game, message } => (game, message),
            Loaded::NewGame { message } => (save::default_game(), message),
        };
        let mut c = Controller {
            settings,
            game,
            engine: None,
            startup_notice: notice,
            save_failed: false,
            correction: None,
            board,
        };
        // The crash-after-the-user's-move case: the engine's turn after a restore.
        c.settle();
        c
    }

    pub fn game(&self) -> &Game {
        &self.game
    }

    fn engine_config(&self) -> EngineConfig {
        let mut cfg = EngineConfig::new(self.settings.engine_path.clone(), self.game.strength());
        cfg.args = self.settings.engine_args.clone();
        if let Some(ms) = self.settings.movetime_ms {
            cfg.movetime_ms = ms;
        }
        cfg
    }

    /// Make sure a running engine exists; `false` when it cannot be started.
    fn ensure_engine(&mut self) -> bool {
        if self.engine.as_ref().is_some_and(|e| e.is_alive()) {
            return true;
        }
        if available_engine(&self.settings.engine_path.to_string_lossy()).is_none()
            && self.settings.engine_args.is_empty()
        {
            self.engine = None;
            return false;
        }
        self.engine = Engine::start(self.engine_config()).ok();
        self.engine.as_ref().is_some_and(|e| e.is_alive())
    }

    /// After a change of the game: end the engine when the game is over, and ask it for its move
    /// when a reply is pending. An engine that cannot be reached stops the game's engine.
    fn settle(&mut self) {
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
        match save::save(&self.settings.data_dir, &self.game) {
            Ok(()) => self.save_failed = false,
            Err(e) => {
                eprintln!("paperchess: saving failed: {}", e.kind());
                self.save_failed = true;
            }
        }
        self.settle();
    }

    /// Save once more at the end; the same rules as after a change.
    pub fn save_now(&mut self) {
        if let Err(e) = save::save(&self.settings.data_dir, &self.game) {
            eprintln!("paperchess: saving failed: {}", e.kind());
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
        match cmd {
            "state" => {}
            "move" => self.user_move(text("from"), text("to"), text("promotion")),
            "promote" => self.promote(text("piece")),
            "newGame" => self.new_game(text("colour"), command.get("strength")),
            "takeBack" => self.take_back(),
            "resign" => {
                if self.game.resign().is_ok() {
                    self.changed();
                }
            }
            "flip" => self.game.flip(),
            "restartEngine" => self.restart_engine(),
            "connectBoard" => self.board.connect(),
            "disconnectBoard" => self.board.disconnect(),
            other => eprintln!("paperchess: ignored the unknown command {:?}", short(other)),
        }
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
            Ok(()) => self.changed(),
            Err(e) => eprintln!("paperchess: refused the move: {e:?}"),
        }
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
            }
            Err(e) => eprintln!("paperchess: refused the promotion: {e:?}"),
        }
    }

    fn new_game(&mut self, colour: Option<&str>, strength: Option<&Value>) {
        let colour = match colour {
            Some("white") => Color::White,
            Some("black") => Color::Black,
            _ => {
                eprintln!("paperchess: ignored `newGame` with a bad colour");
                return;
            }
        };
        let level = strength
            .and_then(Value::as_u64)
            .and_then(|s| u8::try_from(s).ok())
            .and_then(Level::from_skill);
        let Some(level) = level else {
            eprintln!("paperchess: ignored `newGame` with a bad strength");
            return;
        };
        self.game = Game::new(colour, level.skill());
        // A running engine starts the game over; a stopped or ended one is started fresh.
        let reused = match self.engine.as_mut() {
            Some(engine) if engine.is_alive() => engine.new_game(level).is_ok(),
            _ => false,
        };
        if !reused {
            self.engine = None;
        }
        self.changed();
    }

    fn take_back(&mut self) {
        if self.game.take_back().is_ok() {
            if let Some(engine) = self.engine.as_mut() {
                let _ = engine.abort_search();
            }
            self.changed();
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
        let mut changed = false;
        loop {
            let Some(engine) = self.engine.as_mut() else {
                return changed;
            };
            let Some(event) = engine.next_event(Duration::ZERO) else {
                return changed;
            };
            changed = true;
            match apply_event(&mut self.game, engine, event) {
                Applied::Played => self.changed(),
                Applied::Stopped(_) | Applied::Dropped => {}
            }
        }
    }

    /// Look at the board; `true` when the connection changed.
    pub fn poll_board(&mut self) -> bool {
        self.board.poll()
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
        if let Some(mut engine) = self.engine.take() {
            engine.kill();
        }
        self.save_now();
    }

    /// How long the loop may wait for the socket.
    pub fn wait(&self) -> Duration {
        match self.engine.as_ref().and_then(Engine::due_in) {
            Some(due) => due.min(MAX_WAIT),
            None => MAX_WAIT,
        }
    }

    /// The status line: what the screen shows (design decision 9, "Status priority").
    pub fn status_text(&self) -> &'static str {
        if let Some(over) = self.game.status_text() {
            return over;
        }
        match self.game.engine() {
            EngineState::Stopped => return texts::ENGINE_STOPPED,
            EngineState::Idle | EngineState::Thinking => {}
        }
        if let Some(notice) = self.startup_notice {
            return notice;
        }
        if self.correction.is_some() {
            return texts::PROMOTED_TO_QUEEN;
        }
        if self.game.engine() == EngineState::Thinking {
            return texts::THINKING;
        }
        if self.board.host_failed() {
            return texts::USB_NOT_SWITCHED;
        }
        match self.board.phase() {
            Phase::Connecting { .. } => texts::BOARD_CONNECTING,
            // 8.6 adds the board texts of a connected board; until then there is none.
            Phase::Connected => "",
            Phase::Disconnected => texts::BOARD_DISCONNECTED,
        }
    }

    /// The state message (design decision 9).
    pub fn state(&self) -> Value {
        let g = &self.game;
        let side = |c: Color| if c == Color::White { "white" } else { "black" };
        let playing = g.status() == Status::Playing;
        let thinking = g.engine() == EngineState::Thinking;
        let in_progress = playing && (!g.moves().is_empty() || thinking);
        let last_move = g
            .uci_moves()
            .last()
            .map(|uci| json!({ "from": uci.get(0..2), "to": uci.get(2..4) }));
        // Shown next to the status, so a failed save is visible with any status (game over,
        // engine stopped...).
        let notice = match (self.save_failed, self.board.gadget_pending()) {
            (true, true) => format!("{}  ·  {}", texts::SAVE_FAILED, texts::USB_NOT_SWITCHED),
            (true, false) => texts::SAVE_FAILED.to_string(),
            (false, true) => texts::USB_NOT_SWITCHED.to_string(),
            (false, false) => String::new(),
        };
        json!({
            "fen": g.fen(),
            "orientation": side(g.orientation()),
            "turn": side(g.turn()),
            "userColour": side(g.user()),
            "legalMoves": g.legal_uci_moves(),
            "moves": g.moves(),
            "lastMove": last_move,
            "status": self.status_text(),
            "notice": notice,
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
            "boardWait": "none",
            "mismatchSquares": [],
            "gameInProgress": in_progress,
            "promotionCorrection": self
                .correction
                .as_ref()
                .map(|(square, piece)| json!({ "square": square, "piece": piece.to_string() })),
        })
    }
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
    if let Err(e) = UsbRole::new(&settings.role_path).gadget() {
        eprintln!(
            "paperchess: could not write gadget to the USB role: {}",
            e.kind()
        );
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
        send |= controller.poll_board();
        if send && send_state(endpoint, controller).is_err() {
            return ExitCode::SUCCESS;
        }
    }
}
