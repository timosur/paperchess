//! The Stockfish process: spawn, UCI handshake, searches, crash and hang handling.
//!
//! **Threads.** An [`Engine`] is created, restarted and used on one long-lived thread, the
//! controller thread (section 6; the main thread until then). `PR_SET_PDEATHSIG` fires when
//! the *thread that spawned* the child exits, not when the process exits, so spawning from a
//! short-lived helper thread would kill the engine as soon as that thread ends. Stdout is read
//! on a separate reader thread of the engine that sends the few lines we need over a channel,
//! so the owner never blocks on the engine: [`Engine::next_event`] takes a timeout, and `0`
//! makes it a poll.
//!
//! Everything the engine prints is untrusted: lines are length-capped, only `uciok`, `readyok`, the `UCI_Elo` option line
//! and `bestmove` lines are kept (the stream of `info` lines is dropped in the reader), and a
//! `bestmove` that is not a plausible move is a failure. Whether the move is legal is decided
//! by the game ([`apply_event`]).

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, SyncSender};
use std::thread::ThreadId;
use std::time::{Duration, Instant};

use std::os::unix::process::CommandExt;

use crate::game::{EngineState, Game, MoveError, Status};

/// The status line while the engine is stopped (crashed, hung or refused).
pub const STOPPED_TEXT: &str = crate::texts::ENGINE_STOPPED;
/// The label of the button that restarts it.
pub const RESTART_LABEL: &str = crate::texts::RESTART_ENGINE;

/// Where the Debian package puts Stockfish (the sandbox and CI); the tablet uses the binary in
/// the app folder instead (section 9).
pub const DEFAULT_ENGINE_PATH: &str = "/usr/games/stockfish";
/// Longest engine line we look at; longer lines are dropped.
const MAX_LINE: usize = 8192;
/// Longest `bestmove` token that can be a move (`e7e8q`).
const MAX_MOVE_TOKEN: usize = 5;

/// Stockfish's own `UCI_Elo` range (17.1); used until the engine reports another one.
const DEFAULT_ELO_RANGE: (u16, u16) = (1320, 3190);
/// The `Skill Level` that `Under 1320` sends (design 1 of `engine-elo`; task 1.3 found that
/// skill 2 plays about 1550 and skill 0 is the same as `UCI_Elo` 1320, a question is open).
const UNDER_1320_SKILL: u8 = 2;
/// The `Skill Level` that `Max` sends.
const MAX_SKILL: u8 = 20;

/// How strong the engine plays in a game: `Under 1320` (`Skill Level`), a number of Elo points
/// (`UCI_LimitStrength` and `UCI_Elo`, Stockfish's own scale) or `Max` (no limit). The number
/// ([`Strength::number`]) is what the save file and the messages carry: 2 is `Under 1320`, 20
/// is `Max`, 1320 to 3190 is an Elo number.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strength {
    Under1320,
    Elo(u16),
    Max,
}

impl Strength {
    /// The strength a number stands for, or `None` for any other number.
    pub fn from_number(n: u16) -> Option<Strength> {
        match n {
            2 => Some(Strength::Under1320),
            20 => Some(Strength::Max),
            1320..=3190 => Some(Strength::Elo(n)),
            _ => None,
        }
    }

    pub fn number(self) -> u16 {
        match self {
            Strength::Under1320 => 2,
            Strength::Elo(n) => n,
            Strength::Max => 20,
        }
    }

    /// The text the screens show.
    pub fn label(self) -> String {
        match self {
            Strength::Under1320 => "Under 1320".to_string(),
            Strength::Elo(n) => n.to_string(),
            Strength::Max => "Max".to_string(),
        }
    }

    /// The two `setoption` lines for this strength, `UCI_LimitStrength` first. A number is
    /// clamped into the engine's `UCI_Elo` range (`min <= max`).
    fn uci_options(self, (min, max): (u16, u16)) -> [String; 2] {
        match self {
            Strength::Under1320 => [
                "setoption name UCI_LimitStrength value false".to_string(),
                format!("setoption name Skill Level value {UNDER_1320_SKILL}"),
            ],
            Strength::Elo(n) => [
                "setoption name UCI_LimitStrength value true".to_string(),
                format!("setoption name UCI_Elo value {}", n.clamp(min, max)),
            ],
            Strength::Max => [
                "setoption name UCI_LimitStrength value false".to_string(),
                format!("setoption name Skill Level value {MAX_SKILL}"),
            ],
        }
    }
}

/// `min` and `max` of the `option name UCI_Elo type spin ...` line, or `None` when the line is
/// not readable or the range is empty (the caller then uses the default range).
fn parse_elo_range(line: &str) -> Option<(u16, u16)> {
    let mut words = line.split_whitespace();
    let mut min = None;
    let mut max = None;
    while let Some(w) = words.next() {
        match w {
            "min" => min = words.next().and_then(|v| v.parse::<u16>().ok()),
            "max" => max = words.next().and_then(|v| v.parse::<u16>().ok()),
            _ => {}
        }
    }
    match (min, max) {
        (Some(min), Some(max)) if min <= max => Some((min, max)),
        _ => None,
    }
}

/// The five old strength levels. Legacy until sections 3 and 4 of `engine-elo`: the save file and
/// the controller still carry their skill numbers; [`Level::strength`] is the bridge to the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Level {
    Gentle,
    Easy,
    Normal,
    Strong,
    Max,
}

impl Level {
    pub const ALL: [Level; 5] = [
        Level::Gentle,
        Level::Easy,
        Level::Normal,
        Level::Strong,
        Level::Max,
    ];

    /// The value of Stockfish's `Skill Level` option.
    pub fn skill(self) -> u8 {
        match self {
            Level::Gentle => 2,
            Level::Easy => 6,
            Level::Normal => 11,
            Level::Strong => 16,
            Level::Max => 20,
        }
    }

    /// The name the screens show.
    pub fn name(self) -> &'static str {
        match self {
            Level::Gentle => "Gentle",
            Level::Easy => "Easy",
            Level::Normal => "Normal",
            Level::Strong => "Strong",
            Level::Max => "Max",
        }
    }

    /// The strength the old level corresponds to (design 6 of `engine-elo`).
    pub fn strength(self) -> Strength {
        match self {
            Level::Gentle => Strength::Under1320,
            Level::Easy => Strength::Elo(1500),
            Level::Normal => Strength::Elo(1800),
            Level::Strong => Strength::Elo(2100),
            Level::Max => Strength::Max,
        }
    }

    pub fn from_skill(skill: u8) -> Option<Level> {
        Level::ALL.into_iter().find(|l| l.skill() == skill)
    }
}

/// The engine binary to use, or `None` (the caller says so and skips) when it is missing or
/// hidden with `PAPERCHESS_NO_ENGINE=1`.
pub fn available_engine(path: &str) -> Option<PathBuf> {
    if std::env::var_os("PAPERCHESS_NO_ENGINE").is_some() {
        return None;
    }
    let p = Path::new(path);
    p.exists().then(|| p.to_path_buf())
}

#[derive(Debug, Clone)]
pub struct EngineConfig {
    pub path: PathBuf,
    /// Extra arguments (none for Stockfish; the tests run fake engines through `bash`).
    pub args: Vec<OsString>,
    /// The strength options, set before the first move of every start.
    pub strength: Strength,
    /// `go movetime`, in milliseconds.
    pub movetime_ms: u64,
    /// No `bestmove` this long after `go`: the engine is killed (spec: 20 seconds).
    pub hang_timeout: Duration,
    /// The handshake (`uciok`, `readyok`) must finish within this time.
    pub startup_timeout: Duration,
}

impl EngineConfig {
    pub fn new(path: impl Into<PathBuf>, strength: Strength) -> Self {
        EngineConfig {
            path: path.into(),
            args: Vec::new(),
            strength,
            movetime_ms: 3000,
            hang_timeout: Duration::from_secs(20),
            startup_timeout: Duration::from_secs(10),
        }
    }
}

#[derive(Debug)]
pub enum StartError {
    /// The process could not be started (or `restart` was called from the wrong thread).
    Spawn(io::Error),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Spawn(e) => write!(f, "cannot start the engine: {e}"),
        }
    }
}

impl std::error::Error for StartError {}

/// Why the engine counts as failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The process exited (or its pipe broke) without a `bestmove`.
    Crashed,
    /// No `bestmove` within the hang timeout, or no `readyok` within the startup timeout.
    Hung,
    /// A `bestmove` that is not a move, or an illegal one.
    BadMove,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EngineEvent {
    /// The engine's `bestmove` (not yet checked against the rules) for the search of `token`.
    BestMove { token: u64, uci: String },
    /// The search of `token` failed; the process has been killed.
    Failed { token: u64, failure: Failure },
    /// The engine died while no search was in flight (it exited, or the handshake timed out);
    /// the process has been killed. Mark the game "engine stopped" ([`apply_event`] does).
    Died { failure: Failure },
}

enum Msg {
    Line(String),
    Eof,
}

/// What the owner's receive got: a message, the end of the stream, or nothing yet.
enum Recv {
    Msg(Msg),
    Closed,
    Nothing,
}

/// Lines the reader may have queued before it drops new ones. Only `uciok`, `readyok` and
/// `bestmove` lines get here, so this is far more than a healthy engine ever queues; a
/// misbehaving one that floods `bestmove` lines cannot make us hold more.
const CHANNEL_CAPACITY: usize = 256;
/// The longest wait honoured, so `Instant + wait` cannot overflow.
const MAX_WAIT: Duration = Duration::from_secs(365 * 24 * 3600);

struct Search {
    token: u64,
    deadline: Instant,
}

/// A Stockfish process.
///
/// **Starting is not blocking.** [`Engine::start`], [`Engine::restart`] and
/// [`Engine::new_game`] only send commands; the replies (`uciok`, `readyok`) are handled inside
/// [`Engine::next_event`]. A search asked for before the engine is ready is queued and sent at
/// `readyok`. So the controller keeps answering frontend messages while the engine starts, as
/// long as it calls `next_event` regularly. A handshake that takes longer than
/// `startup_timeout` kills the process like a hang.
pub struct Engine {
    cfg: EngineConfig,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    rx: Receiver<Msg>,
    /// The thread that spawned the process (see the module docs).
    owner: ThreadId,
    awaiting_uciok: bool,
    /// `isready` commands sent whose `readyok` has not come yet.
    awaiting_ready: u32,
    /// The handshake (or the `isready` of a new game) must finish by then.
    init_deadline: Instant,
    /// A `go` asked for before the engine was ready: the FEN of its position.
    queued_fen: Option<String>,
    search: Option<Search>,
    /// `bestmove` lines still to come from searches that were stopped; they are dropped.
    stale: u32,
    /// The process was killed by us after a write error: reported once by `next_event`.
    died: Option<Failure>,
    /// The `UCI_Elo` range the engine reported in the handshake (or the default).
    elo_range: (u16, u16),
}

impl Engine {
    /// Spawn the engine and begin the UCI handshake (`uci`; at `uciok` the options `Hash` 16,
    /// `Threads` 1 and `Skill Level`, then `isready`). Returns at once: it does not wait for
    /// the engine. Call it on the controller thread (see the module docs).
    pub fn start(cfg: EngineConfig) -> Result<Engine, StartError> {
        let (mut child, stdout) = spawn(&cfg).map_err(StartError::Spawn)?;
        let stdin = child.stdin.take();
        let (tx, rx) = mpsc::sync_channel(CHANNEL_CAPACITY);
        std::thread::spawn(move || read_lines(stdout, tx));
        let init_deadline = Instant::now() + cfg.startup_timeout.min(MAX_WAIT);
        let mut engine = Engine {
            cfg,
            child: Some(child),
            stdin,
            rx,
            owner: std::thread::current().id(),
            awaiting_uciok: true,
            awaiting_ready: 0,
            init_deadline,
            queued_fen: None,
            search: None,
            stale: 0,
            died: None,
            elo_range: DEFAULT_ELO_RANGE,
        };
        if engine.send("uci").is_err() {
            engine.die(Failure::Crashed);
        }
        Ok(engine)
    }

    fn check_thread(&self) -> io::Result<()> {
        if std::thread::current().id() == self.owner {
            Ok(())
        } else {
            Err(io::Error::other(
                "the engine must be used from the thread that started it",
            ))
        }
    }

    fn is_ready(&self) -> bool {
        !self.awaiting_uciok && self.awaiting_ready == 0
    }

    /// The handshake is done: the engine takes searches at once.
    pub fn ready(&self) -> bool {
        self.child.is_some() && self.is_ready()
    }

    fn send(&mut self, line: &str) -> io::Result<()> {
        let stdin = self
            .stdin
            .as_mut()
            .ok_or_else(|| io::Error::new(io::ErrorKind::BrokenPipe, "engine is not running"))?;
        stdin.write_all(line.as_bytes())?;
        stdin.write_all(b"\n")?;
        stdin.flush()
    }

    /// Send several lines; on a write error the process is killed (it is gone or going), so
    /// that `next_event` sees the end of its output.
    fn send_all(&mut self, lines: &[&str]) -> bool {
        for line in lines {
            if self.send(line).is_err() {
                self.die(Failure::Crashed);
                return false;
            }
        }
        true
    }

    /// The process is gone or going (a write failed): kill it, and let `next_event` report it.
    fn die(&mut self, failure: Failure) {
        if self.child.is_some() {
            self.died = Some(failure);
        }
        self.kill_process();
    }

    /// The `UCI_LimitStrength` line and the line for the strength, clamped to the engine's range.
    fn strength_options(&self) -> [String; 2] {
        let range = self.elo_range;
        if let Strength::Elo(n) = self.cfg.strength {
            if n.clamp(range.0, range.1) != n {
                eprintln!(
                    "paperchess: UCI_Elo {n} is outside the engine's range {range:?}, clamped"
                );
            }
        }
        self.cfg.strength.uci_options(range)
    }

    fn send_options(&mut self) {
        let [limit, other] = self.strength_options();
        if self.send_all(&[
            "setoption name Hash value 16",
            "setoption name Threads value 1",
            &limit,
            &other,
            "isready",
        ]) {
            self.awaiting_ready += 1;
        }
    }

    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(|c| c.id())
    }

    pub fn is_alive(&self) -> bool {
        self.child.is_some()
    }

    /// A search is in flight (or queued until the engine is ready).
    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    pub fn config(&self) -> &EngineConfig {
        &self.cfg
    }

    /// Ask for the best move in `fen`; the answer comes from [`Engine::next_event`] tagged with
    /// `token`. Any search still in flight is stopped and its answer dropped. When the engine is
    /// not ready yet the search is queued. A dead engine, or a failure to write, shows up as
    /// `Failed { Crashed }` from `next_event`. Errors when called from another thread than the
    /// one that started the engine, or with a line break in `fen`.
    pub fn go(&mut self, token: u64, fen: &str) -> io::Result<()> {
        self.check_thread()?;
        if fen.contains(['\n', '\r']) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "line break in FEN",
            ));
        }
        self.abort_search()?;
        if self.is_ready() {
            self.send_go(fen);
            self.search = Some(Search {
                token,
                deadline: Instant::now() + self.cfg.hang_timeout.min(MAX_WAIT),
            });
        } else {
            self.queued_fen = Some(fen.to_string());
            self.search = Some(Search {
                token,
                deadline: self.init_deadline + self.cfg.hang_timeout.min(MAX_WAIT),
            });
        }
        Ok(())
    }

    fn send_go(&mut self, fen: &str) {
        let go = format!("go movetime {}", self.cfg.movetime_ms);
        self.send_all(&[&format!("position fen {fen}"), &go]);
    }

    /// Prepare for a new game at `strength`: `ucinewgame`, `UCI_LimitStrength` and the option of
    /// the strength (always both, so a reused engine keeps nothing of the last game), `isready`. A search in flight is stopped first. Searches asked for meanwhile wait for the
    /// `readyok`. (While the engine is still starting, the new level is simply used for the
    /// options it sends at `uciok`.)
    pub fn new_game(&mut self, strength: Strength) -> io::Result<()> {
        self.check_thread()?;
        self.abort_search()?;
        self.cfg.strength = strength;
        if self.awaiting_uciok {
            return Ok(());
        }
        let [limit, other] = self.strength_options();
        if self.send_all(&["ucinewgame", &limit, &other, "isready"]) {
            self.awaiting_ready += 1;
            self.init_deadline = Instant::now() + self.cfg.startup_timeout.min(MAX_WAIT);
            Ok(())
        } else {
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "engine is not running",
            ))
        }
    }

    /// Stop the search in flight, if any, and drop its answer. The engine keeps running.
    pub fn abort_search(&mut self) -> io::Result<()> {
        self.check_thread()?;
        if self.search.take().is_some() {
            if self.queued_fen.take().is_some() {
                // Not sent yet: nothing to stop.
            } else if self.send("stop").is_ok() {
                self.stale += 1;
            } else {
                self.die(Failure::Crashed);
            }
        }
        Ok(())
    }

    /// Wait up to `wait` for the result of the search in flight: `None` when it is not there
    /// yet (also when no search is running). This also drives the handshake, so call it
    /// regularly. Checks the deadlines and the process, so a crash or a hang comes back as
    /// `Failed`. `Duration::ZERO` polls. Lines that are already queued are handled before any
    /// deadline is looked at, so an answer that arrived in time is never lost to a late poll.
    pub fn next_event(&mut self, wait: Duration) -> Option<EngineEvent> {
        let end = Instant::now() + wait.min(MAX_WAIT);
        if let Some(failure) = self.died.take() {
            return Some(match self.search.take() {
                Some(s) => EngineEvent::Failed {
                    token: s.token,
                    failure,
                },
                None => EngineEvent::Died { failure },
            });
        }
        loop {
            let got = match self.rx.try_recv() {
                Ok(m) => Recv::Msg(m),
                Err(mpsc::TryRecvError::Disconnected) => Recv::Closed,
                Err(mpsc::TryRecvError::Empty) => Recv::Nothing,
            };
            let got = if let Recv::Nothing = got {
                let now = Instant::now();
                let deadline = self.deadline();
                if deadline.is_some_and(|d| now >= d) {
                    return self.fail(Failure::Hung);
                }
                let limit = deadline.map_or(end, |d| d.min(end));
                match self.rx.recv_timeout(limit.saturating_duration_since(now)) {
                    Ok(m) => Recv::Msg(m),
                    Err(RecvTimeoutError::Disconnected) => Recv::Closed,
                    Err(RecvTimeoutError::Timeout) => {
                        let now = Instant::now();
                        if now >= end && self.deadline().is_none_or(|d| now < d) {
                            return None;
                        }
                        continue;
                    }
                }
            } else {
                got
            };
            if let Some(result) = self.handle(got) {
                return result;
            }
        }
    }

    /// How long until the engine next needs a look (the handshake or the search in flight
    /// is due), or `None` when nothing is pending. Zero when it is overdue.
    pub fn due_in(&self) -> Option<Duration> {
        self.deadline()
            .map(|d| d.saturating_duration_since(Instant::now()))
    }

    /// The time the engine is next due: the handshake, or the search in flight.
    fn deadline(&self) -> Option<Instant> {
        self.child.as_ref()?;
        if !self.is_ready() {
            return Some(self.init_deadline);
        }
        self.search.as_ref().map(|s| s.deadline)
    }

    /// Handle one message. `Some(x)` means `next_event` returns `x`; `None` means go on.
    fn handle(&mut self, got: Recv) -> Option<Option<EngineEvent>> {
        let line = match got {
            Recv::Msg(Msg::Line(line)) => line,
            Recv::Msg(Msg::Eof) | Recv::Closed => {
                // An end of output after our own kill is no news.
                let was_alive = self.child.is_some();
                self.reap();
                return Some(match self.search.take() {
                    Some(s) => Some(EngineEvent::Failed {
                        token: s.token,
                        failure: Failure::Crashed,
                    }),
                    None if was_alive => Some(EngineEvent::Died {
                        failure: Failure::Crashed,
                    }),
                    None => None,
                });
            }
            Recv::Nothing => return None,
        };
        if line.starts_with("option name UCI_Elo ") {
            // Comes before `uciok`; an unreadable line leaves the default range.
            if self.awaiting_uciok {
                self.elo_range = parse_elo_range(&line).unwrap_or(DEFAULT_ELO_RANGE);
            }
        } else if line == "uciok" {
            if self.awaiting_uciok {
                self.awaiting_uciok = false;
                self.send_options();
            }
        } else if line == "readyok" {
            if self.awaiting_ready > 0 {
                self.awaiting_ready -= 1;
                if self.is_ready() {
                    if let Some(fen) = self.queued_fen.take() {
                        self.send_go(&fen);
                        if let Some(s) = self.search.as_mut() {
                            s.deadline = Instant::now() + self.cfg.hang_timeout.min(MAX_WAIT);
                        }
                    }
                }
            }
        } else if let Some(rest) = line.strip_prefix("bestmove") {
            if self.stale > 0 {
                self.stale -= 1;
            } else if self.queued_fen.is_none() {
                if let Some(s) = self.search.take() {
                    return Some(Some(parse_bestmove(s.token, rest)));
                }
            }
        }
        None
    }

    /// Kill the process and report the search in flight as failed.
    fn fail(&mut self, failure: Failure) -> Option<EngineEvent> {
        let was_alive = self.child.is_some();
        let search = self.search.take();
        self.kill_process();
        match search {
            Some(s) => Some(EngineEvent::Failed {
                token: s.token,
                failure,
            }),
            None if was_alive => Some(EngineEvent::Died { failure }),
            None => None,
        }
    }

    /// Kill the process and wait for it; the answer of a search in flight is dropped. Safe to
    /// call again, from any thread.
    pub fn kill(&mut self) {
        self.search = None;
        self.died = None;
        self.kill_process();
    }

    fn kill_process(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.queued_fen = None;
        self.stale = 0;
    }

    /// The stream ended: collect the exit status so no zombie stays.
    fn reap(&mut self) {
        self.kill_process();
    }

    /// Replace the process by a new one (after a crash, a hang or a refused move). Does not
    /// wait for the new engine; ask for the move again with [`Engine::go`]. Call it on the
    /// controller thread.
    pub fn restart(&mut self) -> Result<(), StartError> {
        self.check_thread().map_err(StartError::Spawn)?;
        self.kill();
        let fresh = Engine::start(self.cfg.clone())?;
        *self = fresh;
        Ok(())
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.kill();
    }
}

fn parse_bestmove(token: u64, rest: &str) -> EngineEvent {
    // `bestmove e2e4 ponder e7e5`: the move is the first word.
    let word = rest.split_whitespace().next().unwrap_or("");
    let plausible = (4..=MAX_MOVE_TOKEN).contains(&word.len())
        && word.bytes().all(|b| b.is_ascii_alphanumeric());
    if plausible {
        EngineEvent::BestMove {
            token,
            uci: word.to_string(),
        }
    } else {
        EngineEvent::Failed {
            token,
            failure: Failure::BadMove,
        }
    }
}

/// What [`apply_event`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Applied {
    /// The engine's move was legal and has been played.
    Played,
    /// The event belongs to a search that is no longer pending (taken back, resigned, new
    /// game, restarted): nothing changed.
    Dropped,
    /// The engine failed; the game is marked "engine stopped" (status `Stockfish stopped.`,
    /// button `Restart engine`), the position is unchanged and the process is killed.
    Stopped(Failure),
}

/// Hand an engine event to the game. An illegal or malformed move is refused, treated as an
/// engine failure and leaves the game unchanged.
pub fn apply_event(game: &mut Game, engine: &mut Engine, event: EngineEvent) -> Applied {
    match event {
        EngineEvent::BestMove { token, uci } => match game.engine_move_uci(token, &uci) {
            Ok(()) => Applied::Played,
            Err(MoveError::NoPendingReply) => Applied::Dropped,
            // The game has ended (or hit the move limit) under the reply: it is not wanted, and
            // it is no engine failure, so nothing is marked stopped and no restart follows.
            Err(MoveError::GameOver | MoveError::TooManyMoves) => {
                engine.kill();
                Applied::Dropped
            }
            Err(_) => {
                game.engine_stopped();
                engine.kill();
                Applied::Stopped(Failure::BadMove)
            }
        },
        EngineEvent::Failed { token, failure } => {
            if game.pending_reply() == Some(token) {
                game.engine_stopped();
                engine.kill();
                Applied::Stopped(failure)
            } else {
                Applied::Dropped
            }
        }
        // The engine died with no search in flight (a failed start, an exit while idle): the
        // game shows "engine stopped" at once, so the restart button is there before the user
        // finds out the hard way. Nothing to do once the game is over.
        EngineEvent::Died { failure } => {
            if game.status() == Status::Playing && game.engine() != EngineState::Stopped {
                game.engine_stopped();
                engine.kill();
                Applied::Stopped(failure)
            } else {
                Applied::Dropped
            }
        }
    }
}

/// Call after every change of the game: when the game is over (mate, draw, resignation) no
/// move is wanted any more, so a reply in flight is discarded and the process is killed.
/// Returns whether it killed the engine.
pub fn cleanup_if_over(game: &Game, engine: &mut Engine) -> bool {
    if game.status() != Status::Playing && engine.is_alive() {
        engine.kill();
        return true;
    }
    false
}

/// Ask the engine for the game's pending reply, if one is pending. Returns whether a search
/// was started.
pub fn request_pending(game: &Game, engine: &mut Engine) -> io::Result<bool> {
    match (game.engine(), game.pending_reply()) {
        (EngineState::Thinking, Some(token)) => {
            engine.go(token, &game.fen())?;
            Ok(true)
        }
        _ => Ok(false),
    }
}

fn spawn(cfg: &EngineConfig) -> io::Result<(Child, ChildStdout)> {
    let mut cmd = Command::new(&cfg.path);
    cmd.args(&cfg.args)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null());
    // SAFETY: `getpid` has no preconditions.
    let parent = unsafe { libc::getpid() };
    // NOTE: the `getppid` branch below (the parent died between `fork` and `prctl`) is not
    // covered by a test: the window is a few microseconds and cannot be hit on purpose without
    // hooking `fork`. It is two system calls and a comparison, and a wrong result could only
    // fail the spawn, which the caller handles.
    // SAFETY: the closure runs in the forked child before `exec`, where only
    // async-signal-safe calls are allowed. It makes two raw system calls (`prctl`, `getppid`)
    // and builds an `io::Error` from an errno value, which does not allocate; it takes no
    // locks and touches no memory shared with other threads.
    unsafe {
        cmd.pre_exec(move || {
            // The kernel kills the engine when the thread that spawned it ends (see the module
            // docs): no engine outlives the backend, however it ends.
            if libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL as libc::c_ulong) != 0 {
                return Err(io::Error::last_os_error());
            }
            // The parent may have died between `fork` and `prctl`; then nobody would signal.
            if libc::getppid() != parent {
                return Err(io::Error::from_raw_os_error(libc::ESRCH));
            }
            Ok(())
        });
    }
    let mut child = cmd.spawn()?;
    let stdout = child
        .stdout
        .take()
        .ok_or_else(|| io::Error::other("no stdout"))?;
    Ok((child, stdout))
}

/// The reader thread: capped lines in, the three kinds we need out.
fn read_lines(stdout: ChildStdout, tx: SyncSender<Msg>) {
    let mut reader = BufReader::new(stdout);
    loop {
        match read_line_capped(&mut reader, MAX_LINE) {
            Ok(Some(line)) => {
                if !line.truncated && wanted(&line.text) {
                    // Never block on a full channel; a line over capacity is dropped.
                    if let Err(mpsc::TrySendError::Disconnected(_)) =
                        tx.try_send(Msg::Line(line.text))
                    {
                        return;
                    }
                }
            }
            Ok(None) | Err(_) => {
                let _ = tx.send(Msg::Eof);
                return;
            }
        }
    }
}

fn wanted(line: &str) -> bool {
    line == "uciok"
        || line == "readyok"
        || line.starts_with("bestmove")
        || line.starts_with("option name UCI_Elo ")
}

#[derive(Debug, PartialEq, Eq)]
struct Line {
    text: String,
    /// The line was longer than the cap; `text` holds only its start.
    truncated: bool,
}

/// Read one line of at most `cap` bytes into memory. The rest of a longer line is read and
/// dropped, so memory stays bounded whatever the engine prints. Invalid UTF-8 is replaced.
/// `None` at the end of the stream.
fn read_line_capped(reader: &mut impl BufRead, cap: usize) -> io::Result<Option<Line>> {
    let mut buf: Vec<u8> = Vec::new();
    let mut truncated = false;
    let mut any = false;
    loop {
        let chunk = reader.fill_buf()?;
        if chunk.is_empty() {
            break;
        }
        any = true;
        let (take, found) = match chunk.iter().position(|b| *b == b'\n') {
            Some(i) => (i + 1, true),
            None => (chunk.len(), false),
        };
        let room = cap.saturating_sub(buf.len());
        let keep = take.min(room);
        buf.extend_from_slice(&chunk[..keep]);
        if keep < take {
            truncated = true;
        }
        reader.consume(take);
        if found {
            break;
        }
    }
    if !any {
        return Ok(None);
    }
    let mut text = String::from_utf8_lossy(&buf).into_owned();
    while text.ends_with(['\n', '\r']) {
        text.pop();
    }
    Ok(Some(Line { text, truncated }))
}

#[cfg(test)]
mod tests;
