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
//! Everything the engine prints is untrusted: lines are length-capped, only `uciok`, `readyok`
//! and `bestmove` lines are kept (the stream of `info` lines is dropped in the reader), and a
//! `bestmove` that is not a plausible move is a failure. Whether the move is legal is decided
//! by the game ([`apply_event`]).

use std::ffi::OsString;
use std::io::{self, BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, ChildStdout, Command, Stdio};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::time::{Duration, Instant};

use std::os::unix::process::CommandExt;

use crate::game::{EngineState, Game, MoveError, Status};

/// The status line while the engine is stopped (crashed, hung or refused).
pub const STOPPED_TEXT: &str = "Stockfish stopped.";
/// The label of the button that restarts it.
pub const RESTART_LABEL: &str = "Restart engine";

/// Where the Debian package puts Stockfish (the sandbox and CI); the tablet uses the binary in
/// the app folder instead (section 9).
pub const DEFAULT_ENGINE_PATH: &str = "/usr/games/stockfish";
/// Longest engine line we look at; longer lines are dropped.
const MAX_LINE: usize = 8192;
/// Longest `bestmove` token that can be a move (`e7e8q`).
const MAX_MOVE_TOKEN: usize = 5;

/// The five strength levels of the game screen and the `Skill Level` each one sends.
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
    /// `Skill Level`, set before the first move of every start.
    pub skill: u8,
    /// `go movetime`, in milliseconds.
    pub movetime_ms: u64,
    /// No `bestmove` this long after `go`: the engine is killed (spec: 20 seconds).
    pub hang_timeout: Duration,
    /// The handshake (`uciok`, `readyok`) must finish within this time.
    pub startup_timeout: Duration,
}

impl EngineConfig {
    pub fn new(path: impl Into<PathBuf>, skill: u8) -> Self {
        EngineConfig {
            path: path.into(),
            args: Vec::new(),
            skill,
            movetime_ms: 3000,
            hang_timeout: Duration::from_secs(20),
            startup_timeout: Duration::from_secs(10),
        }
    }
}

#[derive(Debug)]
pub enum StartError {
    /// The process could not be started.
    Spawn(io::Error),
    /// It started but did not complete the handshake.
    Handshake(String),
}

impl std::fmt::Display for StartError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StartError::Spawn(e) => write!(f, "cannot start the engine: {e}"),
            StartError::Handshake(why) => write!(f, "engine handshake failed: {why}"),
        }
    }
}

impl std::error::Error for StartError {}

/// Why the engine counts as failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Failure {
    /// The process exited (or its pipe broke) without a `bestmove`.
    Crashed,
    /// No `bestmove` within the hang timeout.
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
}

enum Msg {
    Line(String),
    Eof,
}

struct Search {
    token: u64,
    deadline: Instant,
}

pub struct Engine {
    cfg: EngineConfig,
    child: Option<Child>,
    stdin: Option<ChildStdin>,
    rx: Receiver<Msg>,
    search: Option<Search>,
    /// `bestmove` lines still to come from searches that were stopped; they are dropped.
    stale: u32,
}

impl Engine {
    /// Start the engine and complete the UCI handshake: `uci`, the options (`Hash` 16,
    /// `Threads` 1, `Skill Level`), `isready`. Call it on the controller thread (see the
    /// module docs).
    pub fn start(cfg: EngineConfig) -> Result<Engine, StartError> {
        let (mut child, stdout) = spawn(&cfg).map_err(StartError::Spawn)?;
        let stdin = child.stdin.take();
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || read_lines(stdout, tx));
        let mut engine = Engine {
            cfg,
            child: Some(child),
            stdin,
            rx,
            search: None,
            stale: 0,
        };
        if let Err(why) = engine.handshake() {
            engine.kill();
            return Err(StartError::Handshake(why));
        }
        Ok(engine)
    }

    fn handshake(&mut self) -> Result<(), String> {
        let skill = self.cfg.skill;
        self.send("uci").map_err(|e| e.to_string())?;
        self.wait_for("uciok")?;
        self.send("setoption name Hash value 16")
            .and_then(|_| self.send("setoption name Threads value 1"))
            .and_then(|_| self.send(&format!("setoption name Skill Level value {skill}")))
            .and_then(|_| self.send("isready"))
            .map_err(|e| e.to_string())?;
        self.wait_for("readyok")
    }

    fn wait_for(&mut self, want: &str) -> Result<(), String> {
        let end = Instant::now() + self.cfg.startup_timeout;
        loop {
            let left = end.saturating_duration_since(Instant::now());
            match self.rx.recv_timeout(left) {
                Ok(Msg::Line(l)) if l == want => return Ok(()),
                Ok(Msg::Line(_)) => {}
                Ok(Msg::Eof) | Err(RecvTimeoutError::Disconnected) => {
                    return Err(format!("the engine exited before `{want}`"))
                }
                Err(RecvTimeoutError::Timeout) => return Err(format!("no `{want}` in time")),
            }
        }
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

    pub fn pid(&self) -> Option<u32> {
        self.child.as_ref().map(|c| c.id())
    }

    pub fn is_alive(&self) -> bool {
        self.child.is_some()
    }

    /// A search is in flight.
    pub fn is_searching(&self) -> bool {
        self.search.is_some()
    }

    pub fn config(&self) -> &EngineConfig {
        &self.cfg
    }

    /// Ask for the best move in `fen`; the answer comes from [`Engine::next_event`] tagged with
    /// `token`. Any search still in flight is stopped and its answer dropped. A dead engine, or
    /// a failure to write, shows up as `Failed { Crashed }` from `next_event`.
    pub fn go(&mut self, token: u64, fen: &str) -> io::Result<()> {
        if fen.contains(['\n', '\r']) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "line break in FEN",
            ));
        }
        self.abort_search();
        let movetime = self.cfg.movetime_ms;
        let written = self
            .send(&format!("position fen {fen}"))
            .and_then(|_| self.send(&format!("go movetime {movetime}")));
        self.search = Some(Search {
            token,
            deadline: Instant::now() + self.cfg.hang_timeout,
        });
        if written.is_err() {
            // The pipe is broken: the process is gone or going. Make sure of it, so that
            // `next_event` sees the end of the stream and reports the crash.
            self.kill_process();
        }
        Ok(())
    }

    /// Stop the search in flight, if any, and drop its answer. The engine keeps running.
    pub fn abort_search(&mut self) {
        if self.search.take().is_some() {
            if self.send("stop").is_ok() {
                self.stale += 1;
            } else {
                self.kill_process();
            }
        }
    }

    /// Wait up to `wait` for the result of the search in flight: `None` when it is not there
    /// yet (also when no search is running). Checks the hang deadline and the process, so a
    /// crash or a hang comes back as `Failed`. `Duration::ZERO` polls.
    pub fn next_event(&mut self, wait: Duration) -> Option<EngineEvent> {
        let end = Instant::now() + wait;
        loop {
            let now = Instant::now();
            let deadline = self.search.as_ref().map(|s| s.deadline);
            if let Some(d) = deadline {
                if now >= d {
                    return self.fail(Failure::Hung);
                }
            }
            let limit = deadline.map_or(end, |d| d.min(end));
            match self.rx.recv_timeout(limit.saturating_duration_since(now)) {
                Ok(Msg::Line(line)) => {
                    if let Some(rest) = line.strip_prefix("bestmove") {
                        if self.stale > 0 {
                            self.stale -= 1;
                            continue;
                        }
                        if let Some(s) = self.search.take() {
                            return Some(parse_bestmove(s.token, rest));
                        }
                    }
                }
                Ok(Msg::Eof) | Err(RecvTimeoutError::Disconnected) => {
                    self.reap();
                    return self.search.take().map(|s| EngineEvent::Failed {
                        token: s.token,
                        failure: Failure::Crashed,
                    });
                }
                Err(RecvTimeoutError::Timeout) => {
                    if Instant::now() >= end && !self.deadline_passed() {
                        return None;
                    }
                }
            }
        }
    }

    fn deadline_passed(&self) -> bool {
        self.search
            .as_ref()
            .is_some_and(|s| Instant::now() >= s.deadline)
    }

    /// Kill the process and report the search in flight as failed.
    fn fail(&mut self, failure: Failure) -> Option<EngineEvent> {
        let search = self.search.take();
        self.kill_process();
        search.map(|s| EngineEvent::Failed {
            token: s.token,
            failure,
        })
    }

    /// Kill the process and wait for it; the answer of a search in flight is dropped. Safe to
    /// call again.
    pub fn kill(&mut self) {
        self.search = None;
        self.kill_process();
    }

    fn kill_process(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
        self.stale = 0;
    }

    /// The stream ended: collect the exit status so no zombie stays.
    fn reap(&mut self) {
        self.stdin = None;
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }

    /// Replace the process by a new one (after a crash, a hang or a refused move). Call it on
    /// the controller thread; ask for the move again with [`Engine::go`].
    pub fn restart(&mut self) -> Result<(), StartError> {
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
fn read_lines(stdout: ChildStdout, tx: Sender<Msg>) {
    let mut reader = BufReader::new(stdout);
    loop {
        match read_line_capped(&mut reader, MAX_LINE) {
            Ok(Some(line)) => {
                if !line.truncated && wanted(&line.text) && tx.send(Msg::Line(line.text)).is_err() {
                    return;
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
    line == "uciok" || line == "readyok" || line.starts_with("bestmove")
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
