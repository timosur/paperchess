//! The lock of a running Lichess game: while a marker (`lichess.json`) says a game or a seek is
//! open, the controller is in a Lichess mode, the local engine is off and the offline game and its
//! save stay as they were (design decisions 9 and 10 of `lichess-play`). The marker is written at
//! creation, every five minutes of lock time and at shutdown. At the limit one deadline check
//! (`GET /api/account/playing`, 5 s) decides: a game that is still listed keeps the lock and is
//! looked at again every 10 minutes; anything else releases it.

use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::{Controller, Screen};
use crate::lichess::client::{ApiPath, NetError, Reply};
use crate::lichess::marker::{self, LockClock, Marker, Phase};
use crate::lichess::net::{Method, Priority, Request};
use crate::texts;

/// How long a game that is still listed keeps the lock before the next look.
const RECHECK: Duration = Duration::from_secs(10 * 60);
/// `GET /api/account/playing` lists the games in progress.
/// It lists 9 games by default and at most 50.
const PLAYING_PATH: &str = "/api/account/playing?nb=50";
/// A list this long may have left the game out.
const PLAYING_MAX: usize = 50;

/// The deadline check on its way.
pub(super) struct Check {
    pub id: u64,
    pub deadline: Instant,
}

/// What the deadline check found.
pub(super) enum Outcome {
    /// The marker's game is still listed.
    Listed,
    /// A full list without the game: the game may be beyond it, so nothing is confirmed.
    Unconfirmed,
    /// Not listed, an error, or a time-out: the lock cannot be confirmed.
    Released,
}

pub(super) struct Lock {
    pub marker: Marker,
    pub clock: LockClock,
    /// The monotonic time up to which the clock has counted.
    pub counted_to: Instant,
    /// `locked_for` at the last write of the marker.
    pub written_at: u64,
    pub check: Option<Check>,
    /// A listed game is looked at again then.
    pub recheck: Option<Instant>,
    /// Restored from the marker at start: it ends only by the rules of design 9 and by
    /// `account/playing`, never by `seekBack`.
    pub resumed: bool,
}

impl Lock {
    pub fn new(marker: Marker, clock: LockClock, now: Instant) -> Lock {
        Lock {
            written_at: clock.locked_for,
            marker,
            clock,
            counted_to: now,
            check: None,
            recheck: None,
            resumed: false,
        }
    }

    pub fn limit(&self) -> u64 {
        self.marker.limit()
    }

    fn reached(&self) -> bool {
        self.clock.reached(self.limit())
    }
}

/// Unix seconds, at least 1.
pub fn wall_now() -> u64 {
    wall_now_ms() / 1000
}

/// Unix milliseconds, at least 1.
pub fn wall_now_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| {
        u64::try_from(d.as_millis()).unwrap_or(u64::MAX).max(1)
    })
}

/// Is the marker's game in the list? The answer is untrusted: anything unexpected is "no".
fn classify(result: &Result<Reply, NetError>, game_id: Option<&str>) -> Outcome {
    let Ok(reply) = result else {
        return Outcome::Released;
    };
    if !reply.is_success() {
        return Outcome::Released;
    }
    let body = serde_json::from_slice::<Value>(&reply.body).ok();
    let Some(games) = body.as_ref().and_then(|v| v.get("nowPlaying")?.as_array()) else {
        return Outcome::Released;
    };
    let full = crate::lichess::wire::account_playing(&reply.body)
        .is_ok_and(|list| list.entries >= PLAYING_MAX);
    let listed = game_id.is_some()
        && games
            .iter()
            .any(|g| g.get("gameId").and_then(Value::as_str) == game_id);
    if listed {
        Outcome::Listed
    } else if full {
        Outcome::Unconfirmed
    } else {
        Outcome::Released
    }
}

impl Controller {
    /// A locking marker exists, or a seek or a game screen is open: the engine stays off and the
    /// offline game is not touched.
    pub fn lichess_mode(&self) -> bool {
        self.lock.is_some() || matches!(self.screen, Screen::Seek | Screen::Game)
    }

    /// The offline game can be played and saved.
    pub(super) fn offline_mode(&self) -> bool {
        !self.lichess_mode()
    }

    /// Whether an engine process is running (tests, and the loop's debug assertion).
    pub fn engine_running(&self) -> bool {
        self.engine.is_some()
    }

    /// Start-up: read the marker. A locking marker keeps the controller out of offline mode.
    pub(super) fn load_lock(&mut self) {
        let marker = match marker::load(&self.settings.data_dir) {
            marker::Loaded::Marker(m) => m,
            marker::Loaded::None => return,
            marker::Loaded::Damaged => {
                eprintln!("paperchess: deleted a damaged lichess.json");
                return;
            }
        };
        let now = Instant::now();
        let mut clock = LockClock::from_marker(&marker);
        clock.restart(wall_now_ms());
        self.screen = match marker.phase {
            Phase::Seeking => Screen::Seek,
            Phase::Game => Screen::Game,
        };
        if marker.phase == Phase::Seeking {
            self.seek.resumed();
        }
        let mut lock = Lock::new(marker, clock, now);
        lock.resumed = true;
        self.lock = Some(lock);
        // The clock moved at start: the next write is due after another five minutes at most.
        self.poll_lock(now, wall_now_ms());
    }

    /// Count the lock time that passed (whole seconds of the monotonic clock, or more when the
    /// wall clock moved forward by more). `true` when the minutes shown changed.
    pub(super) fn count_lock(&mut self, mono: Instant, wall_ms: u64) -> bool {
        let Some(lock) = self.lock.as_mut() else {
            return false;
        };
        let secs = mono.saturating_duration_since(lock.counted_to).as_secs();
        if secs == 0 {
            return false;
        }
        lock.counted_to += Duration::from_secs(secs);
        let before = marker::minutes_left(lock.limit(), lock.clock.locked_for);
        lock.clock.advance(secs, wall_ms);
        before != marker::minutes_left(lock.limit(), lock.clock.locked_for)
    }

    /// Write the marker with the clock as it stands.
    pub(super) fn write_marker(&mut self) -> io::Result<()> {
        let Some(lock) = self.lock.as_mut() else {
            return Ok(());
        };
        let stamped = lock.clock.stamp(&lock.marker);
        let result = marker::save(&self.settings.data_dir, &stamped);
        match &result {
            Ok(()) => lock.written_at = lock.clock.locked_for,
            Err(e) => eprintln!("paperchess: writing lichess.json failed: {}", e.kind()),
        }
        result
    }

    /// Start a lock with a new marker (written at once). When it cannot be written no lock is
    /// set.
    pub(super) fn begin_lock(&mut self, marker: Marker) -> io::Result<()> {
        let clock = LockClock::from_marker(&marker);
        self.lock = Some(Lock::new(marker, clock, Instant::now()));
        let written = self.write_marker();
        if written.is_err() {
            self.lock = None;
        }
        written
    }

    /// Change the marker of the lock (the seek's choice, then the match): the new file is written
    /// first, and when that fails the old marker and lock stay as they were, for the caller to
    /// try again. The lock clock starts over with the new marker.
    pub(super) fn replace_lock(&mut self, marker: Marker) -> io::Result<()> {
        let clock = LockClock::from_marker(&marker);
        let new = Lock::new(marker, clock, Instant::now());
        let stamped = new.clock.stamp(&new.marker);
        if let Err(e) = marker::save(&self.settings.data_dir, &stamped) {
            eprintln!("paperchess: writing lichess.json failed: {}", e.kind());
            return Err(e);
        }
        self.lock = Some(new);
        Ok(())
    }

    /// The lock ends without leaving the screen: the marker goes.
    pub(super) fn drop_lock(&mut self) {
        if let Err(e) = marker::delete(&self.settings.data_dir) {
            eprintln!("paperchess: deleting lichess.json failed: {}", e.kind());
        }
        self.lock = None;
    }

    /// One look at the lock, with the clocks as arguments (tests inject them): count the time,
    /// write the marker when due, start the deadline check at the limit, end a check that took
    /// too long. `true` when what the screen shows changed.
    pub fn poll_lock(&mut self, mono: Instant, wall_ms: u64) -> bool {
        let timeout = self.settings.lichess.check_timeout;
        if self.lock.is_none() {
            return false;
        }
        let mut changed = self.count_lock(mono, wall_ms);
        let Some(lock) = self.lock.as_ref() else {
            return changed;
        };
        if lock.clock.locked_for.saturating_sub(lock.written_at) >= marker::WRITE_EVERY_SECS {
            let _ = self.write_marker();
        }
        let Some(lock) = self.lock.as_ref() else {
            return changed;
        };
        if let Some(check) = &lock.check {
            if mono >= check.deadline {
                // No answer in time: it cannot be confirmed. A late answer is ignored by id.
                self.release_lock();
                return true;
            }
            return changed;
        }
        let due = lock.reached() && lock.recheck.is_none_or(|at| mono >= at);
        if due {
            changed |= self.start_check(mono, timeout);
        }
        changed
    }

    /// Ask `account/playing`. No token or no way to ask: the lock ends.
    fn start_check(&mut self, mono: Instant, timeout: Duration) -> bool {
        let token = self.flow.token().cloned();
        let path = ApiPath::new(PLAYING_PATH).ok();
        let id = match (token, path) {
            (Some(token), Some(path)) => match self.ensure_net() {
                Ok(net) => net
                    .submit(Request {
                        priority: Priority::Action,
                        method: Method::Get,
                        path,
                        token: Some(token),
                    })
                    .ok(),
                Err(_) => None,
            },
            _ => None,
        };
        match id {
            Some(id) => {
                if let Some(lock) = self.lock.as_mut() {
                    lock.recheck = None;
                    lock.check = Some(Check {
                        id,
                        deadline: mono + timeout,
                    });
                }
                false
            }
            None => {
                self.release_lock();
                true
            }
        }
    }

    /// The deadline check's answer.
    pub(super) fn finish_check(&mut self, result: &Result<Reply, NetError>) {
        let Some(lock) = self.lock.as_mut() else {
            return;
        };
        lock.check = None;
        let game = lock.marker.game_id.as_deref();
        let phase = lock.marker.phase;
        // A seek that is still open is adopted in section 6; here it ends with its lock.
        let capped = lock.clock.locked_for >= marker::MAX_LOCK_SECS;
        match (classify(result, game), phase) {
            // A full list without the game keeps the lock only until the 6 h cap.
            (Outcome::Unconfirmed, Phase::Game) if capped => self.release_lock(),
            (Outcome::Listed | Outcome::Unconfirmed, Phase::Game) => {
                lock.recheck = Some(Instant::now() + RECHECK);
                self.net_changed = true;
            }
            _ => self.release_lock(),
        }
    }

    /// The lock ends: the marker goes, the start menu shows what happened, and the engine is
    /// asked for the offline reply that was waiting.
    pub(super) fn release_lock(&mut self) {
        let Some(lock) = self.lock.take() else {
            return;
        };
        if let Err(e) = marker::delete(&self.settings.data_dir) {
            eprintln!("paperchess: deleting lichess.json failed: {}", e.kind());
        }
        self.seek_abandon();
        self.play.reset();
        self.stop_streams_after_lock();
        self.lock_ended = Some(match lock.marker.phase {
            Phase::Game => texts::GAME_MUST_HAVE_ENDED,
            Phase::Seeking => texts::SEEK_ENDED,
        });
        // A sign-in that is open goes on: it ends at the Lichess menu, not at the seek screen.
        self.sign_in_from_seek = false;
        if self.screen != Screen::SignIn {
            self.screen = Screen::Menu;
        }
        self.net_changed = true;
        self.settle();
    }

    /// The notice that offline play is off, while the lock lasts.
    pub(super) fn lock_notice(&self) -> Option<String> {
        let lock = self.lock.as_ref()?;
        Some(texts::offline_locked(marker::minutes_left(
            lock.limit(),
            lock.clock.locked_for,
        )))
    }

    /// When the loop has to look at the lock again.
    pub(super) fn lock_due(&self, now: Instant) -> Option<Duration> {
        let lock = self.lock.as_ref()?;
        let tick = (lock.counted_to + Duration::from_secs(1)).saturating_duration_since(now);
        let check = lock
            .check
            .as_ref()
            .map(|c| c.deadline.saturating_duration_since(now));
        Some(check.map_or(tick, |c| c.min(tick)))
    }

    /// `play`: the seek screen. The offline engine ends and the offline reply stays pending, so the
    /// engine is off from here on; a placeholder `seeking` marker is written (the choice replaces
    /// it). `seekBack` takes both away again.
    pub(super) fn enter_seek(&mut self) {
        if self.screen != Screen::LichessMenu || !self.flow.is_signed_in() || self.lock.is_some() {
            return;
        }
        if self.begin_seek_mode() {
            self.seek.enter();
            self.screen = Screen::Seek;
        }
    }

    /// The steps into the Lichess seek mode: the game is on disk, the engine is gone, the
    /// placeholder marker is written. `false` when a step failed (the menu says so).
    pub(super) fn begin_seek_mode(&mut self) -> bool {
        if !self.save_before_lichess() {
            return false;
        }
        // One engine at a time, and none for the game: a running analysis ends first, its
        // positions saved, and its engine goes.
        self.analysis_stop();
        self.analysis.kill();
        if let Some(mut engine) = self.engine.take() {
            engine.kill();
        }
        if self
            .begin_lock(Marker::seeking(10, 0, false, wall_now()))
            .is_err()
        {
            // The write may have failed after the rename: no lock means no marker on disk.
            if let Err(e) = marker::delete(&self.settings.data_dir) {
                eprintln!("paperchess: deleting lichess.json failed: {}", e.kind());
            }
            self.lock_ended = Some(texts::GAME_NOT_STARTED);
            self.net_changed = true;
            self.settle();
            return false;
        }
        self.lock_ended = None;
        true
    }

    /// The sign-in that was opened from the seek screen ended: back to the seek screen, through
    /// the same steps as entering it (the sign-in screen is offline mode, where the engine may
    /// have started). A marker that is still there (a seek that may be running) is kept. `false`
    /// when the steps failed: the Lichess menu shows the text.
    pub(super) fn return_to_seek(&mut self) -> bool {
        self.lock.is_some() || self.begin_seek_mode()
    }

    /// Before a Lichess mode starts (a seek, later puzzles): the offline game is on disk, or the
    /// mode is not entered. A save that still fails shows the save-failed notice. `true` when the
    /// game is safe.
    pub(super) fn save_before_lichess(&mut self) -> bool {
        self.save_now();
        self.save_failed = self.dirty;
        self.net_changed = true;
        !self.dirty
    }
}
