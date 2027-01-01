//! The lock of a running Lichess game: while a marker (`lichess.json`) says a game or a seek is
//! open, the controller is in a Lichess mode, the local engine is off and the offline game and its
//! save stay as they were (design decisions 9 and 10 of `lichess-play`). The marker is written at
//! creation, every five minutes of lock time and at shutdown. At the limit one deadline check
//! (`GET /api/account/playing`, 5 s) decides: a game that is still listed keeps the lock and is
//! looked at again every 10 minutes; anything else releases it.

use std::io;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use serde_json::Value;

use super::resume::Resume;
use super::{Controller, Screen};
use crate::lichess::client::{ApiPath, NetError, Reply};
use crate::lichess::marker::{self, LockClock, Marker, Phase};
use crate::lichess::net::{Method, Priority, Request};
use crate::lichess::wire::PlayingList;
use crate::texts;

/// How long a game that is still listed keeps the lock before the next look.
const RECHECK: Duration = Duration::from_secs(10 * 60);
/// `GET /api/account/playing` lists the games in progress.
/// It lists 9 games by default and at most 50.
const PLAYING_PATH: &str = "/api/account/playing?nb=50";
/// A list this long may have left the game out.
const PLAYING_MAX: usize = 50;
/// A seek keeps deciding about its own lock for this long past the limit.
const SEEK_GRACE_SECS: u64 = 10 * 60;

/// The deadline check on its way.
pub(super) struct Check {
    pub id: u64,
    pub deadline: Instant,
    /// The check of a restart (finds the game again) rather than the check at the limit.
    pub resume: bool,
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
    pub resume: Resume,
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
            resume: Resume::Idle,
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

/// Why the list of running games could not be read.
pub(super) enum Failure {
    /// `401`: the token is dead.
    Unauthorized,
    /// No answer, an error status, or a body that is not a list.
    Other,
}

/// The list of running games, read leniently (the answer is untrusted).
pub(super) fn playing(result: &Result<Reply, NetError>) -> Result<PlayingList, Failure> {
    match result {
        Err(NetError::Status(401)) => Err(Failure::Unauthorized),
        Ok(r) if r.status == 401 => Err(Failure::Unauthorized),
        Ok(r) if r.is_success() => {
            crate::lichess::wire::account_playing(&r.body).map_err(|_| Failure::Other)
        }
        _ => Err(Failure::Other),
    }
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
        // The list of running games is asked for after the first state (the request is only
        // queued here): the game is found again, or the lock ends by its own rules.
        if self.lock.as_ref().is_some_and(|l| l.check.is_none()) {
            self.resume_ask(now);
        }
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
    /// too long, ask again after a restart that found no network. `true` when what the screen
    /// shows changed.
    pub fn poll_lock(&mut self, mono: Instant, wall_ms: u64) -> bool {
        let timeout = self.settings.lichess.check_timeout;
        if self.lock.is_none() {
            return false;
        }
        let changed = self.count_lock(mono, wall_ms);
        let Some(lock) = self.lock.as_ref() else {
            return changed;
        };
        if lock.clock.locked_for.saturating_sub(lock.written_at) >= marker::WRITE_EVERY_SECS {
            let _ = self.write_marker();
        }
        let Some(lock) = self.lock.as_ref() else {
            return changed;
        };
        let phase = lock.marker.phase;
        if let Some(check) = &lock.check {
            if mono >= check.deadline {
                if check.resume {
                    // No answer in time: the list is asked for again later.
                    if let Some(lock) = self.lock.as_mut() {
                        lock.check = None;
                    }
                    self.resume_retry(mono);
                } else if phase == Phase::Game && self.game_stream_runs() {
                    // No answer in time, but the game stream is open and the game runs: the lock
                    // stays and the check is made again (design 9). A late answer is ignored by id.
                    if let Some(lock) = self.lock.as_mut() {
                        lock.check = None;
                        lock.recheck = Some(mono + RECHECK);
                    }
                } else {
                    // No answer in time: it cannot be confirmed. A late answer is ignored by id.
                    self.release_lock();
                }
                return true;
            }
            return changed;
        }
        // A seek that is still running owns its lock: the event stream may be about to report a
        // match (a sleep longer than the limit is seen by `poll_seek`, which runs after this),
        // and the seek's own rules end it. Only so long, though: the lock never outlives its
        // limit by more than a grace (for a seek that is being resolved after a loss).
        let over_grace = lock.clock.locked_for >= lock.limit() + SEEK_GRACE_SECS;
        let seek_decides = self.seek_owns_lock(over_grace);
        let due = lock.reached() && !seek_decides && lock.recheck.is_none_or(|at| mono >= at);
        if due {
            return changed | self.start_check(mono, timeout);
        }
        if let Resume::Retry { at, .. } = lock.resume {
            if mono >= at {
                self.resume_ask(mono);
            }
        }
        changed
    }

    /// Ask `account/playing` for the deadline check. No token or no way to ask: the lock ends.
    fn start_check(&mut self, mono: Instant, timeout: Duration) -> bool {
        if self.submit_check(mono, timeout, false) {
            false
        } else {
            self.release_lock();
            true
        }
    }

    /// `GET /api/account/playing?nb=50`, tracked on the lock. `false` when no request could be
    /// made (no token, no handle, a full queue).
    pub(super) fn submit_check(&mut self, mono: Instant, timeout: Duration, resume: bool) -> bool {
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
        let Some(id) = id else {
            return false;
        };
        if let Some(lock) = self.lock.as_mut() {
            lock.recheck = None;
            lock.check = Some(Check {
                id,
                deadline: mono + timeout,
                resume,
            });
        }
        true
    }

    /// The deadline check's, or the restart's, answer.
    pub(super) fn finish_check(&mut self, result: &Result<Reply, NetError>) {
        let Some(lock) = self.lock.as_mut() else {
            return;
        };
        let resume = lock.check.take().is_some_and(|c| c.resume);
        let game = lock.marker.game_id.clone();
        let phase = lock.marker.phase;
        let capped = lock.clock.locked_for >= marker::MAX_LOCK_SECS;
        let list = playing(result);
        if resume {
            match &list {
                Err(Failure::Unauthorized) => return self.resume_sign_in(),
                Err(Failure::Other) => return self.resume_retry(Instant::now()),
                Ok(_) => lock.resume = Resume::Idle,
            }
        }
        // The token is dead (the account flow knows) and a game is on the screen: it shows it and offers `Sign in again`;
        // the lock and the marker stay.
        if !resume
            && phase == Phase::Game
            && self.play_active()
            && matches!(list, Err(Failure::Unauthorized))
        {
            self.play_unauthorized_applied();
            // Not asked again at once (there is no token): the lock ends at the next check if no
            // new sign-in came.
            if let Some(lock) = self.lock.as_mut() {
                lock.recheck = Some(Instant::now() + RECHECK);
            }
            return;
        }
        match phase {
            Phase::Game => {
                let colour = list.as_ref().ok().and_then(|l| {
                    l.games
                        .iter()
                        .find(|g| Some(g.id.as_str()) == game.as_deref())
                        .and_then(|g| g.colour)
                });
                let id = game.clone().unwrap_or_default();
                match classify(result, game.as_deref()) {
                    // A full list without the game keeps the lock only until the 6 h cap.
                    Outcome::Unconfirmed if capped => self.release_lock(),
                    Outcome::Listed | Outcome::Unconfirmed => {
                        if !resume {
                            if let Some(lock) = self.lock.as_mut() {
                                lock.recheck = Some(Instant::now() + RECHECK);
                            }
                        }
                        self.resume_game(&id, colour);
                    }
                    // A restart that got an answer: the game may have ended while the app was
                    // closed. Its stream tells (the result, `404`, or a game that runs).
                    Outcome::Released if resume => self.resume_game(&id, None),
                    // The check did not confirm the game, but its stream is open and the game runs: the
                    // lock stays and the check is made again (design 9).
                    Outcome::Released if self.game_stream_runs() => {
                        if let Some(lock) = self.lock.as_mut() {
                            lock.recheck = Some(Instant::now() + RECHECK);
                        }
                    }
                    Outcome::Released => self.release_lock(),
                }
            }
            Phase::Seeking => match list {
                Ok(list) => {
                    self.resume_seek(&list);
                    // A candidate game keeps the lock under its stream: the list is not asked for
                    // again at once if the stream fails.
                    if self.play.is_started() {
                        if let Some(lock) = self.lock.as_mut() {
                            lock.recheck = Some(Instant::now() + RECHECK);
                        }
                    }
                }
                Err(_) => self.release_lock(),
            },
        }
        self.net_changed = true;
    }

    /// The lock ends: the marker goes, the start menu shows what happened, and the engine is
    /// asked for the offline reply that was waiting.
    pub(super) fn release_lock(&mut self) {
        self.release_lock_with(None);
    }

    /// [`Controller::release_lock`] with the text of the reason, when it is not the usual one.
    pub(super) fn release_lock_with(&mut self, text: Option<&'static str>) {
        let Some(lock) = self.lock.take() else {
            return;
        };
        if let Err(e) = marker::delete(&self.settings.data_dir) {
            eprintln!("paperchess: deleting lichess.json failed: {}", e.kind());
        }
        self.sign_in_from_seek = false;
        self.sign_in_from_game = false;
        // A game on the screen stays there with the text and `Done`: the user sees why.
        if lock.marker.phase == Phase::Game && self.play_active() && self.screen == Screen::Game {
            self.stop_streams_after_lock();
            self.play_released(text.unwrap_or(texts::GAME_MUST_HAVE_ENDED));
            self.net_changed = true;
            return;
        }
        self.seek_abandon();
        self.play.reset();
        self.stop_streams_after_lock();
        self.lock_ended = Some(text.unwrap_or(match lock.marker.phase {
            Phase::Game => texts::GAME_MUST_HAVE_ENDED,
            Phase::Seeking => texts::SEEK_ENDED,
        }));
        // A sign-in that is open goes on: it ends at the Lichess menu, not at the seek screen.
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

    /// `play` on `New game`: the seek screen. The offline engine ends and the offline reply stays
    /// pending, so the engine is off from here on; a placeholder `seeking` marker is written (the
    /// choice replaces it). `Back` takes both away again.
    pub(super) fn enter_seek(&mut self) {
        if self.screen != Screen::Setup || !self.flow.is_signed_in() || self.lock.is_some() {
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
