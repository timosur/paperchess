//! Finding a locked game again after the app was closed, the tablet slept or the app crashed
//! (`lichess-play` design decision 9, "Resume after close, sleep or crash").
//!
//! At start a locking marker puts the controller in the Lichess mode with `Resuming your Lichess
//! game…`; the engine stays off. After the first state one `GET /api/account/playing?nb=50` asks
//! which games run:
//!
//! - a `game` marker whose game is listed opens the game stream and goes on; one that is not
//!   listed opens the stream once all the same, which shows the result of a game that ended
//!   (`gameFull` with its status), or says `404`;
//! - a `seeking` marker adopts the one lobby game that fits the seek, as a candidate: its stream
//!   must show the seek's clock, else the seek is over;
//! - no token or `401` opens the sign-in screen, the marker stays; no network asks again after a
//!   backoff, the lock runs meanwhile.

use std::time::{Duration, Instant};

use shakmaty::Color;

use super::lock::wall_now;
use super::{Controller, Screen};
use crate::lichess::marker::{Marker, Phase};
use crate::lichess::seek::speed_of;
use crate::lichess::wire::{GameFull, PlayingList};
use crate::texts;

/// The longest wait between two tries.
const RETRY_MAX: Duration = Duration::from_secs(30);
/// A game that began longer ago than this is not trusted to have begun then.
const CREATED_MAX_AGE_SECS: u64 = 7 * 24 * 3600;
/// A game that begins later than this ahead of the clock is not trusted either.
const CREATED_MAX_AHEAD_SECS: u64 = 5 * 60;

/// Where the restart of a locked game stands.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Resume {
    /// Nothing is wanted: the check runs, or the game is on.
    Idle,
    /// The list could not be fetched: asked again at `at`.
    Retry { at: Instant, tries: u32 },
    /// The token is gone or dead: the sign-in screen waits for a new one.
    SignIn,
}

/// The seek a game stream is tried against: the marker's own clock and mode.
#[derive(Clone, Copy)]
pub(super) struct Candidate {
    pub time: u32,
    pub increment: u32,
    pub rated: bool,
}

impl Candidate {
    /// Does the game's own clock say that it was this seek's?
    fn fits(&self, full: &GameFull) -> bool {
        full.rated == self.rated
            && full.clock.as_ref().is_some_and(|c| {
                c.initial_ms == u64::from(self.time) * 60_000
                    && c.increment_ms == u64::from(self.increment) * 1000
            })
    }
}

/// The time a game began, for the lock: Lichess's `createdAt` when it is a plausible time, else
/// now. Never the seek's time.
fn started_at(created_ms: Option<u64>, now: u64) -> u64 {
    created_ms
        .map(|ms| ms / 1000)
        .filter(|s| s + CREATED_MAX_AGE_SECS >= now && *s <= now + CREATED_MAX_AHEAD_SECS)
        .unwrap_or(now)
}

impl Controller {
    /// Ask which games run, or open the sign-in screen when there is no token. Never waits.
    pub(super) fn resume_ask(&mut self, mono: Instant) {
        let timeout = self.settings.lichess.check_timeout;
        if self.lock.as_ref().is_none_or(|l| l.check.is_some()) {
            return;
        }
        if self.flow.token().is_none() {
            return self.resume_sign_in();
        }
        if !self.submit_check(mono, timeout, true) {
            self.resume_retry(mono);
        }
    }

    /// The list could not be had: again after the backoff, doubling up to 30 s. The lock runs on.
    pub(super) fn resume_retry(&mut self, now: Instant) {
        let base = self.settings.lichess.backoff_base;
        let Some(lock) = self.lock.as_mut() else {
            return;
        };
        let tries = match lock.resume {
            Resume::Retry { tries, .. } => tries.saturating_add(1),
            _ => 0,
        };
        let delay = base.saturating_mul(1 << tries.min(5)).min(RETRY_MAX);
        lock.resume = Resume::Retry {
            at: now + delay,
            tries,
        };
        lock.check = None;
        self.net_changed = true;
    }

    /// The token is gone or dead: the sign-in screen, with the reason. The marker stays.
    pub(super) fn resume_sign_in(&mut self) {
        let Some(lock) = self.lock.as_mut() else {
            return;
        };
        lock.resume = Resume::SignIn;
        lock.check = None;
        self.open_resume_sign_in();
        self.net_changed = true;
    }

    /// The sign-in screen for a locked game, from the restart or from the game screen.
    pub(super) fn open_resume_sign_in(&mut self) {
        self.sign_in_from_game = true;
        self.sign_in_from_seek = false;
        self.screen = Screen::SignIn;
        let origin = self.settings.lichess_url.clone();
        if self.ensure_net().is_err() {
            self.flow.sign_in_unavailable();
        } else if let Some(net) = self.net.as_ref() {
            self.flow.start_sign_in(net, &origin);
        }
        self.flow.set_sign_in_status(texts::SIGNIN_AGAIN_GAME);
    }

    /// The sign-in ended well while a game waited for it: back to the game's screen, and the
    /// list is asked for again.
    pub(super) fn resume_signed_in(&mut self) -> Screen {
        self.sign_in_from_game = false;
        let Some(lock) = self.lock.as_mut() else {
            return Screen::LichessMenu;
        };
        lock.resume = Resume::Idle;
        let screen = match lock.marker.phase {
            Phase::Seeking => Screen::Seek,
            Phase::Game => Screen::Game,
        };
        self.resume_ask(Instant::now());
        screen
    }

    /// `Cancel` on the sign-in of a locked game: the game screen stays, the lock runs on.
    pub(super) fn resume_sign_in_cancelled(&mut self) -> Screen {
        self.sign_in_from_game = false;
        match self.lock.as_ref().map(|l| l.marker.phase) {
            Some(Phase::Seeking) => Screen::Seek,
            Some(Phase::Game) => Screen::Game,
            None => Screen::LichessMenu,
        }
    }

    /// A locked game waits for a new sign-in and the user is not signed in: `Sign in again` is
    /// offered on the game and the seek screens (also after `Cancel` on the sign-in screen).
    pub(super) fn resume_sign_in_wanted(&self) -> bool {
        self.lock
            .as_ref()
            .is_some_and(|l| l.resume == Resume::SignIn)
            && !self.flow.is_signed_in()
    }

    /// The text of the screen of a locked game that is not on yet.
    pub(super) fn resume_text(&self) -> &'static str {
        match self.lock.as_ref().map(|l| l.resume) {
            Some(Resume::Retry { .. }) => texts::RESUME_NO_CONNECTION,
            Some(Resume::SignIn) => texts::SIGNIN_AGAIN_GAME,
            _ => texts::RESUMING,
        }
    }

    /// When the loop has to ask again.
    pub(super) fn resume_due(&self, now: Instant) -> Option<Duration> {
        match self.lock.as_ref()?.resume {
            Resume::Retry { at, .. } => Some(at.saturating_duration_since(now)),
            _ => None,
        }
    }

    /// Open the stream of the game of the marker (or any listed game of it). A game that is
    /// open already is left alone.
    pub(super) fn resume_game(&mut self, id: &str, colour: Option<Color>) {
        // A game stopped by a `401` is opened again after the new sign-in.
        if self.play_active() && !self.play.unauthorized() {
            return;
        }
        self.play_begin(id, colour);
        self.play_resuming();
        self.screen = Screen::Game;
        self.net_changed = true;
    }

    /// A `seeking` marker and the list of running games: the one lobby game that fits the seek
    /// is tried (its stream must show the seek's clock); none, or several, end the seek.
    pub(super) fn resume_seek(&mut self, list: &PlayingList) {
        let Some(lock) = self.lock.as_ref() else {
            return;
        };
        let m = &lock.marker;
        let candidate = Candidate {
            time: m.time,
            increment: m.increment,
            rated: m.rated,
        };
        let speed = speed_of(m.time, m.increment);
        let mut fits = list.games.iter().filter(|g| {
            g.source.as_deref() == Some("lobby")
                && g.rated == Some(m.rated)
                && g.speed.as_deref() == Some(speed)
        });
        match (fits.next(), fits.next()) {
            (Some(game), None) if !self.play.is_started() || self.play.unauthorized() => {
                let (id, colour) = (game.id.clone(), game.colour);
                self.play_begin(&id, colour);
                self.play_candidate(candidate);
                self.net_changed = true;
            }
            (Some(_), None) => {}
            _ => self.release_lock(),
        }
    }

    /// The candidate's `gameFull` has come: is it the seek's game? `true` when the game goes on.
    /// Adopted, the marker becomes a `game` marker with the game's own start; not adopted, the
    /// seek is over.
    pub(super) fn adopt_candidate(&mut self, candidate: Candidate, full: &GameFull) -> bool {
        if !candidate.fits(full) {
            self.release_lock();
            return false;
        }
        let now = wall_now();
        let started = started_at(full.created_at, now);
        let mut marker = Marker::game(
            &full.id,
            candidate.time,
            candidate.increment,
            candidate.rated,
            started,
        );
        marker.locked_for = now.saturating_sub(started).min(marker.limit());
        marker.seen_at = now.max(1);
        if self.replace_lock(marker).is_err() {
            // A game that is over has no next `gameFull`: nothing is left to lock, the seek ends.
            if full.state.status.is_over() {
                self.release_lock();
                return false;
            }
            // The game goes on under the `seeking` marker; the next `gameFull` tries again.
            self.play.adopt_failed(Instant::now());
            return true;
        }
        self.play_adopted();
        self.seek_adopted();
        self.screen = Screen::Game;
        self.net_changed = true;
        true
    }
}
