//! The seek (`lichess-seek`, task 4.3): choosing a time control, the event stream and the seek
//! request, cancelling, the late-match guard, the match, and every way a seek can end. Time comes
//! in as arguments (`poll_seek`) so tests need no waiting; the loop passes the real clocks.
//!
//! Order of a seek: the `seeking` marker is written, the event stream is opened and must answer
//! `200`, then `POST /api/board/seek` is sent and its connection stays open. Closing that
//! connection cancels the seek. `seekBack` works only while nothing was sent (`Step::Choosing`),
//! `seekCancel` after that.

use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{json, Value};

use super::lock::wall_now;
use super::{Controller, Screen};
use crate::lichess::client::{ApiPath, NetError, Reply};
use crate::lichess::gate::SleepDetector;
use crate::lichess::marker::Marker;
use crate::lichess::net::{Method, Priority, Request, StreamEvent, StreamKind, StreamSpec};
use crate::lichess::seek::{self as rules, Control};
use crate::lichess::wire::{self, PlayingGame};
use crate::texts;
use shakmaty::Color;

/// At most this many game ids are remembered as aborted.
const ABORTED_MAX: usize = 8;

#[derive(Clone, Copy)]
pub(super) struct Pick {
    control: &'static Control,
    rated: bool,
}

impl Pick {
    /// A `gameStart` that can be the game of this pick: a lobby game with its `rated`, its speed
    /// and, when the event says, no more clock than the control gives.
    fn fits(&self, start: &PlayingGame) -> bool {
        start.source.as_deref() == Some("lobby")
            && start.rated == Some(self.rated)
            && start.speed.as_deref() == Some(self.control.speed())
            && start
                .seconds_left
                .is_none_or(|s| u64::from(s) <= u64::from(self.control.time) * 60)
    }
}

pub(super) enum Step {
    /// The choices; nothing was sent.
    Choosing,
    /// The marker is written and the event stream is opening; the seek is not sent yet.
    Opening(Pick),
    /// The seek request is open. `opened` is set when it answered `200`.
    Waiting {
        pick: Pick,
        since: Instant,
        opened: bool,
    },
    /// The server closed the seek; a `gameStart` may still follow until `until`.
    Closing { pick: Pick, until: Instant },
    /// The event stream failed (or the tablet slept): the seek is closed, the marker stays. When
    /// the stream is back a game that did start arrives as `gameStart`; `resolve` is the end of
    /// that wait, after which the marker goes.
    Lost {
        pick: Pick,
        resolve: Option<Instant>,
    },
    /// A `seeking` marker found at start: the lock rules of section 6 decide.
    Resumed,
}

/// A match whose `game` marker could not be written yet.
struct Match {
    id: String,
    /// The user's side, from the `gameStart` event.
    colour: Option<Color>,
    pick: Pick,
    next_try: Instant,
}

pub(super) struct Seek {
    step: Step,
    /// The text under the title (why the last seek ended).
    status: Option<&'static str>,
    sign_in_again: bool,
    events_open: bool,
    /// A `gameStart` of a lobby game without moves is aborted until then (after a cancel).
    guard_until: Option<Instant>,
    /// The pick of the seek that was cancelled: only its game is aborted by the guard.
    guard_pick: Option<Pick>,
    pending: Option<Match>,
    /// The abort requests that are on their way: request id, game id, whether it is the retry.
    aborts: Vec<(u64, String, bool)>,
    aborted: Vec<String>,
    sleep: Option<SleepDetector>,
}

impl Seek {
    pub fn new() -> Seek {
        Seek {
            step: Step::Choosing,
            status: None,
            sign_in_again: false,
            events_open: false,
            guard_until: None,
            guard_pick: None,
            pending: None,
            aborts: Vec::new(),
            aborted: Vec::new(),
            sleep: None,
        }
    }

    /// The seek is still running or being resolved: it, not the lock's limit, ends it.
    /// A seek that is still open decides until its own clock says (the next `poll_seek` sees a
    /// sleep or the 20 minutes); one that is being resolved after a loss decides until the
    /// grace is over (`over_grace`), so that it cannot keep the lock for good.
    pub fn owns_lock(&self, over_grace: bool) -> bool {
        match self.step {
            Step::Opening(_) | Step::Waiting { .. } | Step::Closing { .. } => true,
            Step::Lost { .. } => !self.sign_in_again && !over_grace,
            Step::Choosing | Step::Resumed => false,
        }
    }

    pub fn resumed(&mut self) {
        self.step = Step::Resumed;
    }

    /// The restart found the seek's game: the seek is over.
    pub fn adopted(&mut self) {
        self.step = Step::Choosing;
        self.guard_until = None;
        self.guard_pick = None;
        self.pending = None;
    }

    /// The seek screen is entered.
    pub fn enter(&mut self) {
        self.step = Step::Choosing;
        self.status = None;
        self.sign_in_again = false;
        self.pending = None;
    }

    /// The events stream is needed: a seek that was sent, a cancel that may still be raced, a
    /// match to store.
    fn wants_events(&self, now: Instant) -> bool {
        matches!(
            self.step,
            Step::Opening(_) | Step::Waiting { .. } | Step::Closing { .. } | Step::Lost { .. }
        ) || self.guard_until.is_some_and(|g| now < g)
            || self.pending.is_some()
    }

    /// Something has a deadline: the loop looks again within a second.
    pub fn ticking(&self) -> bool {
        !matches!(self.step, Step::Choosing | Step::Resumed)
            || self.guard_until.is_some()
            || self.pending.is_some()
    }

    pub fn clear_sign_in_again(&mut self) {
        self.sign_in_again = false;
        self.status = None;
    }

    pub fn sign_in_again(&self) -> bool {
        self.sign_in_again
    }

    /// The choices are shown: no seek request was sent (Back may leave then).
    pub fn choosing(&self) -> bool {
        matches!(self.step, Step::Choosing)
    }

    fn pick(&self) -> Option<Pick> {
        match &self.step {
            Step::Opening(p)
            | Step::Waiting { pick: p, .. }
            | Step::Closing { pick: p, .. }
            | Step::Lost { pick: p, .. } => Some(*p),
            Step::Choosing | Step::Resumed => None,
        }
    }
}

/// The text for a failed request; `None` when the `429` text of the gate says it.
fn error_text(e: &NetError, seek_request: bool) -> Option<&'static str> {
    match e {
        NetError::RateLimited { .. } => None,
        NetError::ClockWrong => Some(texts::LICHESS_CLOCK_WRONG),
        NetError::Status(s) if seek_request && (400..500).contains(s) => Some(texts::SEEK_REFUSED),
        _ => Some(texts::SEEK_COULD_NOT_START),
    }
}

impl Controller {
    /// `seek {"control":"10+5","rated":false}`: the choice was made.
    pub(super) fn seek_command(&mut self, control: Option<&str>, rated: Option<bool>) {
        // `Lost` leaves only through its own resolution (`fail_seek`): its marker is unresolved.
        let startable = matches!(self.seek.step, Step::Choosing);
        let Some(control) = control.and_then(Control::find) else {
            eprintln!("paperchess: ignored a seek without a known time control");
            return;
        };
        if self.screen != Screen::Seek || !startable || !self.flow.is_signed_in() {
            eprintln!("paperchess: refused `seek`");
            return;
        }
        let now = Instant::now();
        if !self.flow.gate_open(now) {
            // The screen says why (`state`); no request starts.
            self.net_changed = true;
            return;
        }
        let pick = Pick {
            control,
            rated: rated.unwrap_or(false),
        };
        let marker = Marker::seeking(control.time, control.increment, pick.rated, wall_now());
        if self.replace_lock(marker).is_err() {
            self.seek.status = Some(texts::GAME_NOT_STARTED);
            self.net_changed = true;
            return;
        }
        self.seek.status = None;
        self.seek.pending = None;
        self.seek.step = Step::Opening(pick);
        self.net_changed = true;
        if self.seek.events_open
            && self
                .net
                .as_ref()
                .is_some_and(|n| n.current_gen(StreamKind::Events).is_some())
        {
            self.send_seek(pick, now);
        } else if !self.start_events() {
            self.end_seek(Some(texts::SEEK_COULD_NOT_START));
        }
    }

    /// `Cancel seek`: the seek connection closes, the marker goes, the choices come back.
    pub(super) fn seek_cancel(&mut self) {
        if self.screen != Screen::Seek {
            return;
        }
        let now = Instant::now();
        let pick = self.seek.pick();
        match self.seek.step {
            Step::Opening(_) => {
                // Nothing was sent: nothing can match.
                self.stop_events();
                self.end_seek(Some(texts::SEEK_CANCELLED));
            }
            Step::Waiting { .. } | Step::Closing { .. } => {
                self.abort_pending();
                self.end_seek(Some(texts::SEEK_CANCELLED));
                self.seek.guard_until = Some(now + rules::LATE_GUARD);
                self.seek.guard_pick = pick;
            }
            _ => {}
        }
    }

    pub(super) fn seek_owns_lock(&self, over_grace: bool) -> bool {
        self.seek.owns_lock(over_grace)
    }

    pub(super) fn seek_adopted(&mut self) {
        self.seek.adopted();
    }

    /// `Back` from the choices: only while no seek request was sent (and none is waiting to be
    /// resolved).
    pub(super) fn leave_seek(&mut self) {
        if self.screen != Screen::Seek
            || !matches!(self.seek.step, Step::Choosing)
            || self.lock.as_ref().is_some_and(|l| l.resumed)
        {
            return;
        }
        self.drop_lock();
        self.seek.status = None;
        self.screen = Screen::Setup;
        self.setup_lichess = true;
        self.settle();
    }

    /// A game was matched whose marker could not be written: it is not abandoned.
    fn abort_pending(&mut self) {
        if let Some(m) = self.seek.pending.take() {
            self.abort_game(&m.id);
        }
    }

    // ---- starting ----

    /// (Re)start the event stream with the token. `false` when it cannot be started.
    fn start_events(&mut self) -> bool {
        let Some(token) = self.flow.token().cloned() else {
            return false;
        };
        let Ok(path) = ApiPath::new("/api/stream/event") else {
            return false;
        };
        let idle = self.settings.lichess.idle_limit;
        let Ok(net) = self.ensure_net() else {
            return false;
        };
        net.backoff(StreamKind::Events).started();
        net.start_stream(
            StreamKind::Events,
            StreamSpec {
                path,
                form: None,
                token: Some(token),
                idle_limit: Some(idle),
            },
        );
        self.seek.events_open = false;
        true
    }

    fn stop_events(&mut self) {
        if let Some(net) = self.net.as_mut() {
            net.stop_stream(StreamKind::Events);
            net.backoff(StreamKind::Events).started();
        }
        self.seek.events_open = false;
    }

    fn stop_seek_stream(&mut self) {
        if let Some(net) = self.net.as_mut() {
            net.stop_stream(StreamKind::Seek);
        }
    }

    /// The event stream answered `200`: send the seek.
    fn send_seek(&mut self, pick: Pick, now: Instant) {
        if !self.flow.gate_open(now) {
            // Lichess asked the app to wait meanwhile: the screen shows the gate's text.
            self.fail_seek(None);
            return;
        }
        let Some(token) = self.flow.token().cloned() else {
            self.end_seek(Some(texts::SEEK_COULD_NOT_START));
            return;
        };
        let Ok(path) = ApiPath::new(rules::SEEK_PATH) else {
            self.end_seek(Some(texts::SEEK_COULD_NOT_START));
            return;
        };
        let Ok(net) = self.ensure_net() else {
            self.end_seek(Some(texts::SEEK_COULD_NOT_START));
            return;
        };
        net.start_stream(
            StreamKind::Seek,
            StreamSpec {
                path,
                form: Some(pick.control.form(pick.rated)),
                token: Some(token),
                idle_limit: None,
            },
        );
        self.seek.step = Step::Waiting {
            pick,
            since: now,
            opened: false,
        };
        self.net_changed = true;
    }

    // ---- ending ----

    /// The seek is over without a match: the seek connection closes, the marker goes, the
    /// choices come back with `text`.
    fn end_seek(&mut self, text: Option<&'static str>) {
        self.stop_seek_stream();
        self.drop_lock();
        self.seek.step = Step::Choosing;
        self.seek.status = text;
        self.seek.pending = None;
        self.net_changed = true;
    }

    /// A seek that failed for good: also the event stream, which nothing needs any more.
    fn fail_seek(&mut self, text: Option<&'static str>) {
        self.stop_events();
        self.end_seek(text);
    }

    /// The lock ended by its own rules (`release_lock`): the seek is gone with it.
    pub(super) fn seek_abandon(&mut self) {
        self.stop_seek_stream();
        self.seek.step = Step::Choosing;
        self.seek.pending = None;
    }

    /// Lichess answered `401`: the token is dead. Everything stops, the marker goes and the screen
    /// offers `Sign in again`.
    fn unauthorized(&mut self) {
        let reaction = self.flow.token_rejected();
        self.net_changed |= reaction.changed;
        self.seek_unauthorized();
    }

    /// The seek's side of a `401`. The marker goes only when nothing can be running: before the
    /// seek was sent or accepted. Otherwise a game may exist, and its marker stays until the user
    /// signs in again or out.
    pub(super) fn seek_unauthorized(&mut self) {
        if self.play_active() {
            // A game is on the screen: it shows the state, whatever request was rejected.
            return self.play_unauthorized_applied();
        }
        self.stop_all_streams();
        match self.seek.step {
            Step::Opening(_) | Step::Waiting { opened: false, .. } => {
                self.drop_lock();
                self.seek.step = Step::Choosing;
            }
            // A game may exist: the marker stays and the seek stays unresolved (`Back` and a
            // new seek are refused) until the new sign-in re-opens the event stream.
            Step::Waiting { pick, .. } | Step::Closing { pick, .. } | Step::Lost { pick, .. } => {
                self.seek.step = Step::Lost {
                    pick,
                    resolve: None,
                };
            }
            Step::Resumed | Step::Choosing => {}
        }
        self.seek.pending = None;
        self.seek.guard_until = None;
        self.seek.status = Some(texts::TOKEN_INVALID);
        self.seek.sign_in_again = true;
        self.net_changed = true;
    }

    /// The user signed in again on the seek screen: a seek left unresolved by the `401` looks for its
    /// game with a new event stream, which runs the normal resolution of `Lost`.
    pub(super) fn seek_signed_in_again(&mut self) {
        self.seek.clear_sign_in_again();
        if matches!(self.seek.step, Step::Lost { .. }) {
            self.seek.status = Some(texts::SEEK_LOST);
            if !self.start_events() {
                self.fail_seek(Some(texts::SEEK_LOST));
            }
        }
        self.net_changed = true;
    }

    /// The lock ended (`release_lock`): the streams stop, unless the late-match guard or a match
    /// still to store needs the event stream.
    pub(super) fn stop_streams_after_lock(&mut self) {
        // Kept for a lock that is released while the guard still runs (a wall-clock jump can end the
        // lock within 30 s of a cancel).
        let keep_events = self.seek.wants_events(Instant::now());
        let Some(net) = self.net.as_mut() else { return };
        for kind in net.active_streams() {
            if keep_events && kind == StreamKind::Events {
                continue;
            }
            net.stop_stream(kind);
        }
        if !keep_events {
            net.backoff(StreamKind::Events).started();
            self.seek.events_open = false;
        }
    }

    pub(super) fn stop_all_streams(&mut self) {
        if let Some(net) = self.net.as_mut() {
            for kind in net.active_streams() {
                net.stop_stream(kind);
            }
            net.backoff(StreamKind::Events).started();
        }
        self.seek.events_open = false;
    }

    // ---- what the network says ----

    /// A line, an end or a failure of one of the streams. The game stream is the game's
    /// (section 5).
    pub(super) fn on_stream(&mut self, kind: StreamKind, event: StreamEvent) {
        let now = Instant::now();
        match kind {
            StreamKind::Events => self.on_events(event, now),
            StreamKind::Seek => self.on_seek_stream(event, now),
            StreamKind::Game => self.on_game_stream(event, now),
        }
    }

    fn on_events(&mut self, event: StreamEvent, now: Instant) {
        match event {
            StreamEvent::Opened => {
                self.seek.events_open = true;
                if let Some(net) = self.net.as_mut() {
                    net.backoff(StreamKind::Events).connected(now);
                }
                match self.seek.step {
                    Step::Opening(pick) => self.send_seek(pick, now),
                    Step::Lost {
                        pick,
                        resolve: None,
                    } => {
                        self.seek.step = Step::Lost {
                            pick,
                            resolve: Some(now + rules::CLOSE_GRACE),
                        };
                    }
                    _ => {}
                }
            }
            StreamEvent::Keepalive => {}
            StreamEvent::Line(line) => {
                if let Ok(Some(start)) = wire::game_start(&line) {
                    self.on_game_start(start, now);
                }
            }
            StreamEvent::Closed => self.events_down(None, now),
            StreamEvent::Failed(e) => self.events_down(Some(e), now),
        }
    }

    /// The event stream is gone (closed, failed, silent for too long).
    fn events_down(&mut self, error: Option<NetError>, now: Instant) {
        self.seek.events_open = false;
        match &error {
            Some(NetError::Status(401)) => return self.unauthorized(),
            Some(NetError::RateLimited { retry_after_secs }) => {
                self.flow.rate_limited(now, *retry_after_secs);
            }
            _ => {}
        }
        self.net_changed = true;
        match self.seek.step {
            Step::Opening(_) => {
                let text = error.as_ref().and_then(|e| error_text(e, false));
                let text = text.or(error.is_none().then_some(texts::SEEK_COULD_NOT_START));
                self.fail_seek(text);
                return;
            }
            Step::Waiting { pick, .. } | Step::Closing { pick, .. } => {
                // The seek is lost with the stream: a match may have happened unseen.
                self.stop_seek_stream();
                self.seek.status = Some(texts::SEEK_LOST);
                self.seek.step = Step::Lost {
                    pick,
                    resolve: None,
                };
            }
            Step::Lost { pick, .. } => {
                self.seek.step = Step::Lost {
                    pick,
                    resolve: None,
                };
            }
            Step::Choosing | Step::Resumed => {}
        }
        if self.seek.wants_events(now) {
            if let Some(net) = self.net.as_mut() {
                net.schedule_retry(StreamKind::Events, now);
            }
        }
    }

    fn on_seek_stream(&mut self, event: StreamEvent, now: Instant) {
        match event {
            StreamEvent::Opened => {
                if let Step::Waiting { opened, .. } = &mut self.seek.step {
                    *opened = true;
                }
            }
            StreamEvent::Keepalive | StreamEvent::Line(_) => {}
            StreamEvent::Closed => {
                if let Step::Waiting { pick, .. } = self.seek.step {
                    self.seek.step = Step::Closing {
                        pick,
                        until: now + rules::CLOSE_GRACE,
                    };
                    self.net_changed = true;
                }
            }
            StreamEvent::Failed(e) => {
                let Step::Waiting { pick, opened, .. } = self.seek.step else {
                    return;
                };
                if opened {
                    // The connection broke after the seek was accepted: it may have matched.
                    self.seek.status = Some(texts::SEEK_LOST);
                    self.seek.step = Step::Lost {
                        pick,
                        resolve: self.seek.events_open.then_some(now + rules::CLOSE_GRACE),
                    };
                    self.net_changed = true;
                    return;
                }
                match e {
                    NetError::Status(401) => self.unauthorized(),
                    NetError::RateLimited { retry_after_secs } => {
                        self.flow.rate_limited(now, retry_after_secs);
                        self.fail_seek(None);
                    }
                    other => self.fail_seek(error_text(&other, true)),
                }
            }
        }
    }

    /// An answer to a request of the seek (an abort). `true` when it was one of ours.
    pub(super) fn on_seek_response(&mut self, id: u64, result: &Result<Reply, NetError>) -> bool {
        let Some(at) = self.seek.aborts.iter().position(|a| a.0 == id) else {
            return false;
        };
        let (_, game, retried) = self.seek.aborts.remove(at);
        // A request that failed on the way (not a refusal) is sent once more.
        let failed = match result {
            Ok(r) => r.status >= 500,
            Err(NetError::RateLimited { .. }) => false,
            Err(_) => true,
        };
        if failed && !retried {
            self.send_abort(&game, true);
        }
        match result {
            Ok(r) if r.status == 401 => self.unauthorized(),
            Err(NetError::RateLimited { retry_after_secs }) => {
                self.flow.rate_limited(Instant::now(), *retry_after_secs);
            }
            Ok(r) if r.status == 429 => {
                self.flow.rate_limited(Instant::now(), r.retry_after_secs);
            }
            _ => {}
        }
        true
    }

    fn on_game_start(&mut self, start: PlayingGame, now: Instant) {
        if self.seek.pending.is_some() {
            return;
        }
        match self.seek.step {
            Step::Waiting { pick, .. } | Step::Closing { pick, .. }
                if !start.has_moved && pick.fits(&start) =>
            {
                self.adopt(start, pick, now);
            }
            // A game that did start while the stream was down may have moved already.
            Step::Lost { pick, .. } if pick.fits(&start) => {
                self.adopt(start, pick, now);
            }
            Step::Choosing
                if !start.has_moved
                    && self.seek.guard_until.is_some_and(|g| now < g)
                    && self.seek.guard_pick.is_some_and(|p| p.fits(&start)) =>
            {
                self.abort_game(&start.id);
            }
            _ => {}
        }
    }

    fn adopt(&mut self, start: PlayingGame, pick: Pick, now: Instant) {
        self.seek.pending = Some(Match {
            id: start.id,
            colour: start.colour,
            pick,
            next_try: now,
        });
        self.try_match(now);
    }

    /// Store the `game` marker and open the game. A marker that cannot be written leaves the
    /// `seeking` one in place and is tried again.
    fn try_match(&mut self, now: Instant) {
        let Some(m) = self.seek.pending.as_ref() else {
            return;
        };
        let (pick, id, colour) = (m.pick, m.id.clone(), m.colour);
        let marker = Marker::game(
            &id,
            pick.control.time,
            pick.control.increment,
            pick.rated,
            wall_now(),
        );
        if self.replace_lock(marker).is_err() {
            if let Some(m) = self.seek.pending.as_mut() {
                m.next_try = now + rules::RETRY_WRITE;
            }
            return;
        }
        self.seek.pending = None;
        self.stop_seek_stream();
        self.play_begin(&id, colour);
        self.seek.step = Step::Choosing;
        self.seek.guard_until = None;
        self.seek.guard_pick = None;
        self.screen = Screen::Game;
        self.net_changed = true;
    }

    /// Ask for the game stream. Its lines are the game's (section 5).
    pub(super) fn open_game_stream(&mut self, id: &str) {
        let Some(token) = self.flow.token().cloned() else {
            return;
        };
        let Ok(path) = ApiPath::new(&format!("/api/board/game/stream/{id}")) else {
            return;
        };
        let idle = self.settings.lichess.idle_limit;
        if let Ok(net) = self.ensure_net() {
            net.start_stream(
                StreamKind::Game,
                StreamSpec {
                    path,
                    form: None,
                    token: Some(token),
                    idle_limit: Some(idle),
                },
            );
        }
    }

    /// `POST /api/board/game/<id>/abort` for a game nobody asked for.
    fn abort_game(&mut self, id: &str) {
        if self.seek.aborted.iter().any(|a| a == id)
            || self.seek.aborts.len() >= ABORTED_MAX
            || !self.flow.gate_open(Instant::now())
        {
            return;
        }
        if self.send_abort(id, false) {
            if self.seek.aborted.len() >= ABORTED_MAX {
                self.seek.aborted.remove(0);
            }
            self.seek.aborted.push(id.to_string());
        }
    }

    /// Submit the abort request; `true` when it is on its way.
    fn send_abort(&mut self, id: &str, retried: bool) -> bool {
        let Some(token) = self.flow.token().cloned() else {
            return false;
        };
        let Ok(path) = ApiPath::new(&format!("/api/board/game/{id}/abort")) else {
            return false;
        };
        let Ok(net) = self.ensure_net() else {
            return false;
        };
        let sent = net.submit(Request {
            priority: Priority::Action,
            method: Method::PostForm(Vec::new()),
            path,
            token: Some(token),
        });
        match sent {
            Ok(request) => {
                self.seek.aborts.push((request, id.to_string(), retried));
                true
            }
            Err(_) => false,
        }
    }

    // ---- time ----

    /// One look at the seek's clocks (tests pass their own): the sleep of the tablet, the 20
    /// minutes, the 5 s after the server closed the seek, the end of the late-match guard, a
    /// marker write to retry, a reconnect that is due. `true` when the screen changed.
    pub fn poll_seek(&mut self, mono: Instant, wall_ms: u64) -> bool {
        let wall = UNIX_EPOCH + Duration::from_millis(wall_ms);
        let slept = self
            .seek
            .sleep
            .get_or_insert_with(|| SleepDetector::new(wall, mono))
            .observe(wall, mono)
            .is_some();
        if slept {
            self.seek_slept();
        }
        match self.seek.step {
            Step::Waiting { since, pick, .. }
                if mono.saturating_duration_since(since) >= rules::SEEK_LIMIT =>
            {
                self.abort_pending();
                self.end_seek(Some(texts::SEEK_NO_OPPONENT_20));
                self.seek.guard_until = Some(mono + rules::LATE_GUARD);
                self.seek.guard_pick = Some(pick);
            }
            Step::Closing { until, .. } if mono >= until && self.seek.pending.is_none() => {
                self.fail_seek(Some(texts::SEEK_NO_OPPONENT));
            }
            Step::Lost {
                resolve: Some(at), ..
            } if mono >= at && self.seek.pending.is_none() => {
                // No game came with the new stream: the marker goes, the status stays.
                let text = self.seek.status;
                self.fail_seek(text);
            }
            _ => {}
        }
        if self.seek.guard_until.is_some_and(|g| mono >= g) {
            self.seek.guard_until = None;
            if !self.seek.wants_events(mono) && self.screen != Screen::Game {
                self.stop_events();
            }
            self.net_changed = true;
        }
        if self
            .seek
            .pending
            .as_ref()
            .is_some_and(|m| mono >= m.next_try)
        {
            self.try_match(mono);
        }
        self.retry_events(mono);
        std::mem::take(&mut self.net_changed)
    }

    /// The tablet slept: a seek that is open is closed, with the marker kept if it was sent.
    fn seek_slept(&mut self) {
        match self.seek.step {
            Step::Opening(_) => self.fail_seek(Some(texts::SEEK_ASLEEP)),
            Step::Waiting { pick, .. } | Step::Closing { pick, .. } => {
                self.stop_seek_stream();
                self.seek.status = Some(texts::SEEK_ASLEEP);
                self.seek.step = Step::Lost {
                    pick,
                    resolve: None,
                };
                // The old event connection is probably dead: a new one reports a game that
                // started meanwhile.
                if !self.start_events() {
                    self.fail_seek(Some(texts::SEEK_ASLEEP));
                }
                self.net_changed = true;
            }
            _ => {}
        }
    }

    /// The event stream's backoff is due: start it again when something needs it and Lichess has
    /// not asked the app to wait.
    fn retry_events(&mut self, now: Instant) {
        let wanted = self.seek.wants_events(now) || self.screen == Screen::Game;
        let wait = self.flow.gate_remaining(now);
        let Some(net) = self.net.as_mut() else { return };
        if !net.backoff(StreamKind::Events).is_due(now) {
            return;
        }
        if let (Some(wait), true) = (wait, wanted) {
            // Not before the gate opens.
            net.schedule_retry(StreamKind::Events, now + wait);
        } else if wanted {
            let _ = self.start_events();
        } else {
            net.backoff(StreamKind::Events).started();
        }
    }

    /// The loop looks again within a second while a seek has a deadline.
    pub(super) fn seek_due(&self) -> Option<Duration> {
        self.seek.ticking().then_some(Duration::from_secs(1))
    }

    /// The streams of the seek keep the network handle alive, also while a reconnect waits.
    pub(super) fn seek_needs_net(&self) -> bool {
        self.seek.wants_events(Instant::now())
            || !self.seek.aborts.is_empty()
            || self.seek.events_open
            || self.screen == Screen::Game
            || self.play.is_started()
    }

    // ---- the screen ----

    pub(super) fn seek_state(&self) -> Value {
        let now = Instant::now();
        let pick = self.seek.pick();
        let waiting = matches!(
            self.seek.step,
            Step::Opening(_) | Step::Waiting { .. } | Step::Closing { .. }
        );
        let phase = match self.seek.step {
            Step::Resumed | Step::Lost { .. } => "locked",
            _ if waiting => "waiting",
            _ => "choose",
        };
        let status = match self.seek.step {
            Step::Resumed => self.resume_text().to_string(),
            _ => self
                .flow
                .gate_text(now)
                .or_else(|| self.seek.status.map(str::to_string))
                .unwrap_or_default(),
        };
        let controls: Vec<Value> = rules::CONTROLS
            .iter()
            .map(|c| json!({ "key": c.key, "label": c.label }))
            .collect();
        json!({
            "phase": phase,
            "status": status,
            "controls": controls,
            "label": pick.filter(|_| waiting).map(|p| p.control.label),
            "rated": pick.is_some_and(|p| p.rated),
            "back": matches!(self.seek.step, Step::Choosing),
            "signInAgain": (self.seek.sign_in_again && !self.flow.is_signed_in()) || self.resume_sign_in_wanted(),
        })
    }
}
