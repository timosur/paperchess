//! A Lichess game (`lichess-game`, tasks 5.2 and 5.3): the game stream, the user's moves, and the
//! clocks on the display. The engine never runs here (the mode is a Lichess mode), and the
//! positions of a Chessnut Air are not used for Lichess moves yet (section 7).
//!
//! Everything the stream says goes through `lichess::wire` and `LiveGame`. A move is applied on
//! the screen at once and sent with one request; it stays pending until a `gameState` has it.
//! Time comes in as arguments (`poll_game`), so tests need no waiting.

use std::time::{Duration, Instant, UNIX_EPOCH};

use serde_json::{json, Value};
use shakmaty::san::SanPlus;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Move, Position};

use super::resume::{Candidate, Resume};
use super::{Controller, Screen};
use crate::board::recognition::BoardStatus;
use crate::lichess::client::{ApiPath, NetError, Reply};
use crate::lichess::clock;
use crate::lichess::gate::{SleepDetector, SuspectSet};
use crate::lichess::live::{self, LiveError, LiveGame};
use crate::lichess::net::{Method, Priority, QueueFull, Request, StreamEvent, StreamKind};
use crate::lichess::wire::{self, GameEvent};
use crate::texts;

/// A move that failed on the way is sent again this long after, twice.
pub(super) const RETRY_MOVE: Duration = Duration::from_secs(1);
/// After a `400` that followed a transport error the next `gameState` is awaited this long.
pub(super) const JUDGE_WAIT: Duration = Duration::from_secs(3);
/// One move request and two retries.
const MOVE_TRIES: u32 = 3;
/// A full queue is looked at again after this.
const QUEUE_RETRY: Duration = Duration::from_millis(50);
/// Messages that do not fit the game, in a row, before the game is given up as unreadable.
const BAD_LIMIT: u32 = 3;
/// An open game stream that has sent no `gameFull` after this long is started again.
pub(super) const FULL_WAIT: Duration = Duration::from_secs(15);
/// At most this many move requests are tracked at once (one is ever pending; late answers of
/// dropped ones are swallowed).
const REQUESTS_MAX: usize = 8;

enum Stage {
    /// To be sent at `at`, when the rate gate is open.
    Waiting { at: Instant },
    /// The request is on its way.
    InFlight(u64),
    /// Lichess accepted it; a `gameState` has to confirm.
    Sent,
    /// A `400` came after a transport error: it is not known whether the first try was accepted.
    Judging { until: Instant },
    /// Three tries failed; the next `gameFull` decides.
    Unsent,
}

struct Pending {
    uci: String,
    mv: Move,
    /// The plies of the server's position before the move.
    before_plies: usize,
    /// The position with the move played, as the screen shows it.
    after: Chess,
    stage: Stage,
    /// An earlier try of this move failed on the way.
    transport_failed: bool,
    failures: u32,
}

/// What the user asked of the game besides a move.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Act {
    Resign,
    Abort,
    /// `draw/yes` while no offer of the opponent stands: the user offers a draw.
    Offer,
    /// `draw/yes` on the opponent's offer.
    Accept,
    Decline,
}

impl Act {
    fn path(self) -> &'static str {
        match self {
            Act::Resign => "resign",
            Act::Abort => "abort",
            Act::Offer | Act::Accept => "draw/yes",
            Act::Decline => "draw/no",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Notice {
    Refused,
    NotPlayed,
    /// Lichess said no to a resign or a draw request.
    ActionRefused,
    /// Lichess said no to an abort.
    AbortRefused,
    /// Resign or abort did not reach Lichess (a `5xx` or no answer).
    ActionFailed,
}

pub(super) struct Play {
    /// A game stream was started for this screen.
    active: bool,
    id: String,
    /// The user's side: from the `gameStart` event, or found by the name.
    user: Option<Color>,
    game: Option<LiveGame>,
    error: Option<LiveError>,
    /// The game stream is open.
    connected: bool,
    /// The stream failed at least once since the game opened.
    failed_once: bool,
    /// When the stream opened and no `gameFull` has come since.
    opened_at: Option<Instant>,
    bad: u32,
    pending: Option<Pending>,
    notice: Option<Notice>,
    unauthorized: bool,
    /// The ids of the move requests that have not answered yet.
    requests: Vec<u64>,
    /// The resign, abort and draw requests that have not answered yet.
    actions: Vec<(u64, Act)>,
    /// The user offered a draw and no `gameState` has come since.
    offered: bool,
    /// The plies of the game when the offer was sent: an offer made before a move has lapsed.
    offer_plies: Option<usize>,
    /// The user answered the opponent's offer and no `gameState` has come since.
    answered: bool,
    sleep: Option<SleepDetector>,
    /// After a sleep the game stream is suspect: it is restarted when it stays silent for 10 s.
    suspects: SuspectSet,
    /// The time slept when the last server event arrived.
    slept_base: Duration,
    /// What the clock boxes show: white, black.
    clocks: [String; 2],
    time_up: bool,
    /// The game was found again after a restart and has not shown its position yet.
    resuming: bool,
    /// A game that may be the seek of a `seeking` marker: its `gameFull` decides.
    candidate: Option<Candidate>,
    /// The lock ended while the game was on the screen: the text, and `Done`.
    released: Option<&'static str>,
    /// `Flip board`: the side at the bottom is the opponent's.
    flipped: bool,
    /// The candidate of a `seeking` marker was found but the `game` marker could not be written:
    /// the stream is opened again at this time, for a new `gameFull` to adopt.
    adopt_retry: Option<Instant>,
}

impl Play {
    pub fn new() -> Play {
        Play {
            active: false,
            id: String::new(),
            user: None,
            game: None,
            error: None,
            connected: false,
            failed_once: false,
            opened_at: None,
            bad: 0,
            pending: None,
            notice: None,
            unauthorized: false,
            requests: Vec::new(),
            actions: Vec::new(),
            offered: false,
            offer_plies: None,
            answered: false,
            sleep: None,
            suspects: SuspectSet::new(),
            slept_base: Duration::ZERO,
            clocks: [String::new(), String::new()],
            time_up: false,
            resuming: false,
            candidate: None,
            released: None,
            flipped: false,
            adopt_retry: None,
        }
    }

    fn begin(&mut self, id: &str, user: Option<Color>) {
        *self = Play::new();
        self.user = user;
        self.active = true;
        self.id = id.to_string();
    }

    pub fn reset(&mut self) {
        *self = Play::new();
    }

    fn slept(&self) -> Duration {
        self.sleep
            .as_ref()
            .map_or(Duration::ZERO, SleepDetector::slept)
    }

    /// The position the screen shows: the server's, with a pending move played.
    fn shown(&self) -> Option<&Chess> {
        match (&self.pending, &self.game) {
            (Some(p), _) => Some(&p.after),
            (None, Some(g)) => Some(g.position()),
            _ => None,
        }
    }

    /// The opponent's draw offer stands and the user has not answered it.
    fn opponent_offers(&self) -> bool {
        self.game.as_ref().is_some_and(|g| {
            !g.is_over()
                && !self.answered
                && if g.user == Color::White {
                    g.bdraw
                } else {
                    g.wdraw
                }
        })
    }

    /// The game stream is open and has sent the game.
    pub(super) fn is_connected(&self) -> bool {
        self.connected
    }

    /// A game stream was started (a game on the screen, or a candidate of a `seeking` marker found
    /// again, whatever the screen).
    pub(super) fn is_started(&self) -> bool {
        self.active
    }

    /// The `game` marker could not be written: try again with a new `gameFull` after a second.
    pub(super) fn adopt_failed(&mut self, now: Instant) {
        self.adopt_retry = Some(now + crate::lichess::seek::RETRY_WRITE);
    }

    /// The game stream is open and shows a game that is not over.
    pub(super) fn stream_runs(&self) -> bool {
        self.active && self.connected && self.game.as_ref().is_some_and(|g| !g.is_over())
    }

    /// A move of the user waits for the server.
    pub(super) fn has_pending(&self) -> bool {
        self.pending.is_some()
    }

    /// The user's side, once the game is known.
    pub(super) fn user_colour(&self) -> Option<Color> {
        self.game.as_ref().map(|g| g.user)
    }

    /// The token was rejected: the game is stopped until a new sign-in.
    pub(super) fn unauthorized(&self) -> bool {
        self.unauthorized
    }

    /// The user's own draw offer stands.
    fn user_offered(&self) -> bool {
        self.game.as_ref().is_some_and(|g| {
            !g.is_over()
                && (self.offered
                    || if g.user == Color::White {
                        g.wdraw
                    } else {
                        g.bdraw
                    })
        })
    }

    /// Resign, abort and draws are allowed: a live game that is not over.
    fn can_act(&self) -> bool {
        self.active
            && self.released.is_none()
            && self.error.is_none()
            && !self.unauthorized
            && self.game.as_ref().is_some_and(|g| !g.is_over())
    }

    /// A move of the user is allowed now.
    fn can_move(&self) -> bool {
        self.active
            && self.released.is_none()
            && self.connected
            && self.error.is_none()
            && !self.unauthorized
            && self.pending.is_none()
            && self.game.as_ref().is_some_and(LiveGame::user_to_move)
    }

    /// The text and the number of milliseconds of both boxes, white and black, at `now`.
    fn clock_ms(&self, now: Instant) -> [Option<u64>; 2] {
        let Some(g) = self.game.as_ref() else {
            return [None, None];
        };
        let running = !g.is_over() && g.plies() >= 2;
        let elapsed = now.saturating_duration_since(g.clocks.received_at);
        let slept = self.slept().saturating_sub(self.slept_base);
        let one = |colour: Color, server: u64| {
            Some(if running && g.turn() == colour {
                clock::interpolate(server, elapsed, slept)
            } else {
                server
            })
        };
        [
            one(Color::White, g.clocks.wtime),
            one(Color::Black, g.clocks.btime),
        ]
    }

    fn compute_clocks(&self, now: Instant) -> ([String; 2], bool) {
        let ms = self.clock_ms(now);
        let text = |m: Option<u64>| m.map(|m| clock::clock_display(m).0).unwrap_or_default();
        let time_up = self.game.as_ref().is_some_and(|g| {
            !g.is_over() && g.plies() >= 2 && ms[usize::from(g.turn() == Color::Black)] == Some(0)
        });
        ([text(ms[0]), text(ms[1])], time_up)
    }

    /// The milliseconds until the running box changes.
    fn clock_next(&self, now: Instant) -> Option<Duration> {
        let g = self.game.as_ref()?;
        if g.is_over() || g.plies() < 2 {
            return None;
        }
        let ms = self.clock_ms(now)[usize::from(g.turn() == Color::Black)]?;
        clock::clock_display(ms).1.map(Duration::from_millis)
    }
}

fn side(c: Color) -> &'static str {
    if c == Color::White {
        "white"
    } else {
        "black"
    }
}

/// What a move request's answer means.
enum Answer {
    Accepted,
    Unauthorized,
    Limited(Option<u64>),
    /// `4xx`: the server looked at the move and said no.
    Refused,
    /// Anything else: it is not known whether the server has the move.
    Failed,
}

fn classify(result: &Result<Reply, NetError>) -> Answer {
    match result {
        Ok(r) if r.is_success() => Answer::Accepted,
        Ok(r) => by_status(r.status, r.retry_after_secs),
        Err(NetError::Status(s)) => by_status(*s, None),
        Err(NetError::RateLimited { retry_after_secs }) => Answer::Limited(*retry_after_secs),
        Err(_) => Answer::Failed,
    }
}

fn by_status(status: u16, retry_after: Option<u64>) -> Answer {
    match status {
        401 => Answer::Unauthorized,
        429 => Answer::Limited(retry_after),
        400..=499 => Answer::Refused,
        _ => Answer::Failed,
    }
}

impl Controller {
    /// The game stream is open (a Game stream is running and has shown the game) and the game runs: a failed deadline check does not end the lock.
    pub(super) fn game_stream_runs(&self) -> bool {
        self.play.stream_runs()
            && self
                .net
                .as_ref()
                .is_some_and(|n| n.current_gen(StreamKind::Game).is_some())
    }

    // ---- starting ----

    /// A game was matched: its stream opens and the screen is the game's.
    pub(super) fn play_begin(&mut self, id: &str, user: Option<Color>) {
        self.play.begin(id, user);
        if let Some(net) = self.net.as_mut() {
            net.backoff(StreamKind::Game).started();
        }
        self.open_game_stream(id);
    }

    /// The game of a marker was found again: it says so until its position is known.
    pub(super) fn play_resuming(&mut self) {
        self.play.resuming = true;
    }

    /// The stream opened is of a game that may be the seek's.
    pub(super) fn play_candidate(&mut self, candidate: Candidate) {
        self.play.candidate = Some(candidate);
        self.play.resuming = true;
    }

    /// The candidate is the seek's game.
    pub(super) fn play_adopted(&mut self) {
        self.play.candidate = None;
    }

    /// The lock ended while the game was on the screen: the text takes the place of the status and
    /// `Done` leaves.
    pub(super) fn play_released(&mut self, text: &'static str) {
        self.play.released = Some(text);
        self.play.pending = None;
    }

    /// The game screen shows a live game (a stream was started for it).
    pub(super) fn play_active(&self) -> bool {
        self.screen == Screen::Game && self.play.active
    }

    /// `flip` on the game screen: the other side at the bottom. Nothing else changes.
    pub(super) fn play_flip(&mut self) {
        self.play.flipped = !self.play.flipped;
    }

    // ---- the stream ----

    pub(super) fn on_game_stream(&mut self, event: StreamEvent, now: Instant) {
        self.on_game_stream_inner(event, now);
        self.play_board_sync();
    }

    fn on_game_stream_inner(&mut self, event: StreamEvent, now: Instant) {
        if !self.play.active {
            return;
        }
        match event {
            StreamEvent::Opened => {
                // `connected` waits for the `gameFull`: this only tells the backoff.
                self.play.opened_at = Some(now);
                if let Some(net) = self.net.as_mut() {
                    net.backoff(StreamKind::Game).connected(now);
                }
                self.net_changed = true;
            }
            StreamEvent::Keepalive => self.play.suspects.alive(StreamKind::Game),
            StreamEvent::Line(line) => {
                self.play.suspects.alive(StreamKind::Game);
                self.on_game_line(&line, now)
            }
            StreamEvent::Closed => self.game_down(None, now),
            StreamEvent::Failed(e) => self.game_down(Some(e), now),
        }
    }

    fn on_game_line(&mut self, line: &Value, now: Instant) {
        // A line is at most 64 KiB (the reader's limit), so writing it again is cheap.
        match wire::game_event(&line.to_string()) {
            Ok(GameEvent::Full(full)) => self.on_full(&full, now),
            Ok(GameEvent::State(state)) => self.on_state(&state, now),
            Ok(GameEvent::OpponentGone(gone)) => {
                if let Some(g) = self.play.game.as_mut() {
                    g.apply_opponent_gone(gone);
                    self.net_changed = true;
                }
            }
            Ok(GameEvent::Other) => {}
            Err(_) if matches!(line["type"].as_str(), Some("gameFull" | "gameState")) => {
                self.bad_message(now);
            }
            Err(_) => eprintln!("paperchess: ignored a game line that is not valid"),
        }
    }

    fn on_full(&mut self, full: &wire::GameFull, now: Instant) {
        if full.id != self.play.id {
            return self.bad_message(now);
        }
        // A game that is tried as the seek's: its clock says whether it is.
        if let Some(candidate) = self.play.candidate {
            if !self.adopt_candidate(candidate, full) {
                return;
            }
        }
        // The name decides when it finds exactly one of the players; the `gameStart`'s side is the
        // hint for when it does not.
        let known = self
            .flow
            .name()
            .and_then(|n| full.colour_of(n))
            .or(self.play.user);
        let Some(user) = known else {
            if self.flow.name().is_none() {
                // The name is not known (yet): that is not the game's fault. Ask again and
                // read the game again after it.
                return self.name_unknown(now);
            }
            return self.bad_message(now);
        };
        self.play.user = Some(user);
        match LiveGame::from_full(full, user, now) {
            Ok(game) => {
                self.play.resuming = false;
                self.play.offered = false;
                self.play.answered = false;
                if self.play.game.as_ref().map(LiveGame::plies) != Some(game.plies()) {
                    self.play.notice = None;
                }
                self.play.error = None;
                self.play.game = Some(game);
                self.play.connected = true;
                self.play.opened_at = None;
                self.play.slept_base = self.play.slept();
                self.resolve_pending(true, now);
                self.refresh_clocks(now);
                self.play_end_check();
                self.net_changed = true;
            }
            Err(LiveError::Unsupported) => {
                self.play.error = Some(LiveError::Unsupported);
                self.give_up_stream();
            }
            Err(LiveError::Unreadable) => self.bad_message(now),
        }
    }

    fn on_state(&mut self, state: &wire::GameState, now: Instant) {
        let Some(game) = self.play.game.as_mut() else {
            return;
        };
        let plies = game.plies();
        if game.apply_state(state, now).is_err() {
            return self.bad_message(now);
        }
        let changed_plies = game.plies() != plies;
        self.play.offered = false;
        self.play.answered = false;
        self.play.bad = 0;
        self.play.slept_base = self.play.slept();
        if changed_plies {
            self.play.notice = None;
        }
        self.resolve_pending(false, now);
        self.refresh_clocks(now);
        self.play_end_check();
        self.net_changed = true;
    }

    /// Close the game stream and open it again after the backoff, for a fresh `gameFull`.
    fn restart_game_stream(&mut self, now: Instant) {
        self.play.connected = false;
        self.play.failed_once = true;
        self.play.opened_at = None;
        self.net_changed = true;
        if let Some(net) = self.net.as_mut() {
            net.stop_stream(StreamKind::Game);
            net.schedule_retry(StreamKind::Game, now);
        }
    }

    /// The user's side is not known and the name is not either: ask for the name, and open the
    /// stream again later (not a bad message).
    fn name_unknown(&mut self, now: Instant) {
        if let Some(token) = self.flow.name_wanted() {
            if let Some(net) = self.net.as_ref() {
                self.flow.ask_name(net, token);
            }
        }
        self.restart_game_stream(now);
    }

    /// A message that does not fit the game: the stream starts again for a fresh `gameFull`,
    /// and after [`BAD_LIMIT`] in a row the game is given up.
    fn bad_message(&mut self, now: Instant) {
        self.play.bad += 1;
        self.net_changed = true;
        if self.play.bad >= BAD_LIMIT {
            self.play.error = Some(LiveError::Unreadable);
            self.give_up_stream();
            return;
        }
        if let Some(net) = self.net.as_mut() {
            net.stop_stream(StreamKind::Game);
            net.schedule_retry(StreamKind::Game, now);
        }
        self.play.opened_at = None;
        self.play.connected = false;
        self.play.failed_once = true;
    }

    /// No more attempts: the text is on the screen.
    fn give_up_stream(&mut self) {
        self.play.opened_at = None;
        self.play.connected = false;
        self.play.pending = None;
        if let Some(net) = self.net.as_mut() {
            net.stop_stream(StreamKind::Game);
            net.backoff(StreamKind::Game).started();
        }
        self.net_changed = true;
    }

    /// The game stream closed or failed.
    fn game_down(&mut self, error: Option<NetError>, now: Instant) {
        // The game of the marker is not there: nothing runs.
        if matches!(error, Some(NetError::Status(404))) && self.lock.is_some() {
            self.play.reset();
            return self.release_lock_with(Some(texts::GAME_NOT_RUNNING));
        }
        self.play.opened_at = None;
        self.play.connected = false;
        self.play.failed_once = true;
        self.net_changed = true;
        match &error {
            Some(NetError::Status(401)) => return self.play_unauthorized(),
            Some(NetError::RateLimited { retry_after_secs }) => {
                self.flow.rate_limited(now, *retry_after_secs);
            }
            _ => {}
        }
        let over = self.play.game.as_ref().is_some_and(LiveGame::is_over);
        if over || self.play.error.is_some() || self.play.unauthorized {
            return;
        }
        let Some(net) = self.net.as_mut() else { return };
        let backoff = net.backoff(StreamKind::Game);
        if error.is_none() && backoff.attempts() == 0 {
            // The server ended it: the first retry is at once.
            backoff.failed(now, Duration::ZERO, 0.0);
        } else {
            net.schedule_retry(StreamKind::Game, now);
        }
    }

    /// Lichess answered `401`: the token is dead. Everything stops; the game's marker stays.
    fn play_unauthorized(&mut self) {
        let reaction = self.flow.token_rejected();
        self.net_changed |= reaction.changed;
        self.play_unauthorized_applied();
    }

    /// The token was rejected (the flow knows): the game stops.
    pub(super) fn play_unauthorized_applied(&mut self) {
        self.play.opened_at = None;
        self.stop_all_streams();
        self.play.unauthorized = true;
        self.play.connected = false;
        self.play.pending = None;
        // `Sign in again` of the game screen is the sign-in of a locked game: a new token goes back
        // to this game (`resume_signed_in`). The marker stays as it is.
        if let Some(lock) = self.lock.as_mut() {
            lock.resume = Resume::SignIn;
        }
        self.net_changed = true;
    }

    // ---- the moves ----

    /// `move` on the game screen: checked against the live position, shown at once, sent once.
    pub(super) fn play_move(
        &mut self,
        from: Option<&str>,
        to: Option<&str>,
        promotion: Option<&str>,
    ) {
        let (Some(from), Some(to)) = (from, to) else {
            eprintln!("paperchess: ignored a move without `from` and `to`");
            return;
        };
        if from.len() != 2 || to.len() != 2 || promotion.is_some_and(|p| p.len() != 1) {
            eprintln!("paperchess: ignored a malformed move");
            return;
        }
        let Some(game) = self.play.game.as_ref().filter(|_| self.play.can_move()) else {
            eprintln!("paperchess: refused the move: not allowed now");
            return;
        };
        let text = format!("{from}{to}{}", promotion.unwrap_or(""));
        let Some(mv) = live::find_move(game.position(), &text) else {
            eprintln!("paperchess: refused the move: not legal");
            return;
        };
        let mut after = game.position().clone();
        after.play_unchecked(mv);
        let now = Instant::now();
        self.play.pending = Some(Pending {
            uci: UciMove::from_move(mv, CastlingMode::Standard).to_string(),
            mv,
            before_plies: game.plies(),
            after,
            stage: Stage::Waiting { at: now },
            transport_failed: false,
            failures: 0,
        });
        self.play.notice = None;
        self.net_changed = true;
        self.send_pending(now);
    }

    /// Submit the pending move when it is due and Lichess has not asked the app to wait.
    fn send_pending(&mut self, now: Instant) {
        let Some(p) = self.play.pending.as_ref() else {
            return;
        };
        let Stage::Waiting { at } = p.stage else {
            return;
        };
        if now < at || !self.flow.gate_open(now) {
            return;
        }
        let Some(token) = self.flow.token().cloned() else {
            return self.play_unauthorized();
        };
        let path = ApiPath::new(&format!("/api/board/game/{}/move/{}", self.play.id, p.uci));
        let Ok(path) = path else {
            self.play.pending = None;
            return;
        };
        let Ok(net) = self.ensure_net() else {
            return self.move_failed(now);
        };
        let sent = net.submit(Request {
            priority: Priority::Move,
            method: Method::PostForm(Vec::new()),
            path,
            token: Some(token),
        });
        match sent {
            Ok(id) => {
                if self.play.requests.len() >= REQUESTS_MAX {
                    self.play.requests.remove(0);
                }
                self.play.requests.push(id);
                if let Some(p) = self.play.pending.as_mut() {
                    p.stage = Stage::InFlight(id);
                }
            }
            Err(QueueFull) => {
                if let Some(p) = self.play.pending.as_mut() {
                    p.stage = Stage::Waiting {
                        at: now + QUEUE_RETRY,
                    };
                }
            }
        }
    }

    /// The answer to a move request. `true` when the request was one of ours.
    pub(super) fn on_play_response(&mut self, id: u64, result: &Result<Reply, NetError>) -> bool {
        let handled = self.on_play_response_inner(id, result);
        self.play_board_sync();
        handled
    }

    fn on_play_response_inner(&mut self, id: u64, result: &Result<Reply, NetError>) -> bool {
        if let Some(at) = self.play.actions.iter().position(|(i, _)| *i == id) {
            let (_, act) = self.play.actions.remove(at);
            self.on_action_response(act, result);
            return true;
        }
        let Some(at) = self.play.requests.iter().position(|r| *r == id) else {
            return false;
        };
        self.play.requests.remove(at);
        let now = Instant::now();
        let answer = classify(result);
        match answer {
            Answer::Unauthorized => return self.play_unauthorized_answer(),
            Answer::Limited(secs) => self.flow.rate_limited(now, secs),
            _ => {}
        }
        let ours = self
            .play
            .pending
            .as_ref()
            .is_some_and(|p| matches!(p.stage, Stage::InFlight(i) if i == id));
        if !ours {
            return true;
        }
        self.net_changed = true;
        match answer {
            Answer::Accepted => self.set_stage(Stage::Sent),
            // The wait passes, then the move is sent once (it does not count as a failure).
            Answer::Limited(_) => self.set_stage(Stage::Waiting { at: now }),
            Answer::Refused => {
                if self
                    .play
                    .pending
                    .as_ref()
                    .is_some_and(|p| p.transport_failed)
                {
                    self.set_stage(Stage::Judging {
                        until: now + JUDGE_WAIT,
                    });
                } else {
                    self.revert(Notice::Refused);
                }
            }
            Answer::Failed => self.move_failed(now),
            Answer::Unauthorized => {}
        }
        true
    }

    /// The answer to a resign, abort or draw request. The state comes with the next `gameState`.
    fn on_action_response(&mut self, act: Act, result: &Result<Reply, NetError>) {
        let now = Instant::now();
        self.net_changed = true;
        match classify(result) {
            Answer::Unauthorized => {
                self.play_unauthorized();
            }
            Answer::Limited(secs) => {
                self.flow.rate_limited(now, secs);
                self.play.answered = false;
            }
            Answer::Accepted => {
                if act == Act::Offer {
                    let plies = self.play.game.as_ref().map(LiveGame::plies);
                    self.play.offered = plies.is_some() && plies == self.play.offer_plies;
                }
            }
            Answer::Refused | Answer::Failed => {
                self.play.answered = false;
                if matches!(classify(result), Answer::Refused) {
                    self.play.notice = Some(if act == Act::Abort {
                        Notice::AbortRefused
                    } else {
                        Notice::ActionRefused
                    });
                } else if matches!(act, Act::Resign | Act::Abort) {
                    self.play.notice = Some(Notice::ActionFailed);
                }
            }
        }
    }

    fn play_unauthorized_answer(&mut self) -> bool {
        self.play_unauthorized();
        true
    }

    fn set_stage(&mut self, stage: Stage) {
        if let Some(p) = self.play.pending.as_mut() {
            p.stage = stage;
        }
    }

    /// A try failed on the way: again after a second, twice; then it waits for the next `gameFull`.
    fn move_failed(&mut self, now: Instant) {
        let Some(p) = self.play.pending.as_mut() else {
            return;
        };
        p.transport_failed = true;
        p.failures += 1;
        p.stage = if p.failures < MOVE_TRIES {
            Stage::Waiting {
                at: now + RETRY_MOVE,
            }
        } else {
            Stage::Unsent
        };
        // Nothing asks for a `gameFull` while the stream is up: open it again, with the backoff.
        if matches!(p.stage, Stage::Unsent) && self.play.connected {
            self.restart_game_stream(now);
        }
        self.net_changed = true;
    }

    /// The move is not on the server: the position goes back to the server's.
    fn revert(&mut self, notice: Notice) {
        self.play.pending = None;
        self.play.notice = Some(notice);
        self.net_changed = true;
    }

    /// The server's position has changed (`full`: it is a `gameFull`): decide what the pending
    /// move has become.
    fn resolve_pending(&mut self, full: bool, now: Instant) {
        let (Some(game), Some(p)) = (self.play.game.as_ref(), self.play.pending.as_ref()) else {
            return;
        };
        if game.is_over() {
            self.play.pending = None;
            return;
        }
        if game.plies() > p.before_plies {
            // The server has moved on: ours is in, or it was never going to be.
            let ours = game.uci_at(p.before_plies).as_deref() == Some(p.uci.as_str());
            self.play.pending = None;
            if !ours {
                self.play.notice = Some(Notice::NotPlayed);
            }
            return;
        }
        if game.plies() < p.before_plies {
            self.play.pending = None;
            self.play.notice = Some(Notice::NotPlayed);
            return;
        }
        // The server still has the position before the move.
        match p.stage {
            Stage::Judging { .. } => self.revert(Notice::Refused),
            Stage::Unsent if full => {
                // The position is the one before the move, so the user is to move: once more.
                if let Some(p) = self.play.pending.as_mut() {
                    p.failures = MOVE_TRIES - 1;
                    p.stage = Stage::Waiting { at: now };
                }
                self.send_pending(now);
            }
            Stage::Sent if full => self.revert(Notice::NotPlayed),
            _ => {}
        }
    }

    // ---- resign, abort, draws, the end ----

    /// `resign`, `abort`, `drawOffer`, `drawAccept`, `drawDecline` on the game screen: one request
    /// each, tracked by its id. What the game becomes comes with the next `gameState`.
    pub(super) fn play_act(&mut self, act: Act) {
        let allowed = self.play.can_act()
            && match act {
                Act::Resign | Act::Abort => true,
                Act::Offer => !self.play.user_offered() && !self.play.opponent_offers(),
                Act::Accept | Act::Decline => self.play.opponent_offers(),
            };
        if !allowed {
            eprintln!("paperchess: refused a game request: not allowed now");
            return;
        }
        if self.play.actions.iter().any(|(_, a)| *a == act) {
            eprintln!("paperchess: refused a game request: the same one is on its way");
            return;
        }
        let now = Instant::now();
        if !self.flow.gate_open(now) {
            eprintln!("paperchess: refused a game request: Lichess asked the app to wait");
            return;
        }
        let Some(token) = self.flow.token().cloned() else {
            return self.play_unauthorized();
        };
        let path = ApiPath::new(&format!("/api/board/game/{}/{}", self.play.id, act.path()));
        let Ok(path) = path else { return };
        let Ok(net) = self.ensure_net() else { return };
        let sent = net.submit(Request {
            priority: Priority::Action,
            method: Method::PostForm(Vec::new()),
            path,
            token: Some(token),
        });
        let Ok(id) = sent else {
            eprintln!("paperchess: refused a game request: the queue is full");
            return;
        };
        if self.play.actions.len() >= REQUESTS_MAX {
            self.play.actions.remove(0);
        }
        self.play.actions.push((id, act));
        if act == Act::Offer {
            self.play.offer_plies = self.play.game.as_ref().map(LiveGame::plies);
        }
        self.play.notice = None;
        if matches!(act, Act::Accept | Act::Decline) {
            self.play.answered = true;
        }
        self.net_changed = true;
    }

    /// The final state of the game has come (Lichess's `status`): the marker goes and the lock
    /// with it. The screen stays on the result until `Done`.
    fn play_end_check(&mut self) {
        if !self.play.game.as_ref().is_some_and(LiveGame::is_over) {
            return;
        }
        // No further requests for a finished game: what the stream says later is not read, so a
        // stray `started` cannot bring it back to life.
        if let Some(net) = self.net.as_mut() {
            net.stop_stream(StreamKind::Game);
        }
        if self.lock.is_some() {
            self.drop_lock();
            self.net_changed = true;
        }
    }

    /// `back` after the end of a Lichess game (or one the app cannot play): leave for `New game`
    /// with Lichess chosen (`done` of `lichess-play` is the same way out). The marker of a game
    /// that cannot be played goes here; the engine may run again.
    /// The game on the screen is over, unsupported or released: Back may leave it.
    pub(super) fn play_finished(&self) -> bool {
        self.play.game.as_ref().is_some_and(LiveGame::is_over)
            || self.play.error == Some(LiveError::Unsupported)
            || self.play.released.is_some()
    }

    pub(super) fn play_done(&mut self) {
        let over = self.play.game.as_ref().is_some_and(LiveGame::is_over);
        let unsupported = self.play.error == Some(LiveError::Unsupported);
        let released = self.play.released.is_some();
        if !self.play_active() || !(over || unsupported || released) {
            return;
        }
        if self.lock.is_some() {
            self.drop_lock();
        }
        self.seek_abandon();
        self.stop_streams_after_lock();
        self.play.reset();
        self.flow.menu_opened();
        self.screen = Screen::Setup;
        self.setup_lichess = true;
        self.net_changed = true;
        self.settle();
    }

    // ---- time ----

    /// Recompute the clock boxes; `true` when a text changed.
    fn refresh_clocks(&mut self, now: Instant) -> bool {
        let (texts, time_up) = self.play.compute_clocks(now);
        let changed = texts != self.play.clocks || time_up != self.play.time_up;
        self.play.clocks = texts;
        self.play.time_up = time_up;
        changed
    }

    /// One look at the game's clocks (tests pass their own): the sleep of the tablet, the move
    /// that is due or being judged, a reconnect that is due, the clock boxes. `true` when what the
    /// screen shows changed.
    pub fn poll_game(&mut self, mono: Instant, wall_ms: u64) -> bool {
        let changed = self.poll_game_inner(mono, wall_ms);
        self.play_board_sync() | changed
    }

    fn poll_game_inner(&mut self, mono: Instant, wall_ms: u64) -> bool {
        if !self.play.active {
            return false;
        }
        let mut changed_by_restart = false;
        let wall = UNIX_EPOCH + Duration::from_millis(wall_ms);
        let slept = self
            .play
            .sleep
            .get_or_insert_with(|| SleepDetector::new(wall, mono))
            .observe(wall, mono)
            .is_some();
        if slept {
            self.play.suspects.mark([StreamKind::Game], mono);
        }
        if !self.play.suspects.expired(mono).is_empty() && self.play.connected {
            self.restart_game_stream(mono);
            changed_by_restart = true;
        }
        if self.play.adopt_retry.is_some_and(|at| mono >= at) {
            self.play.adopt_retry = None;
            if self.play.connected {
                self.restart_game_stream(mono);
                changed_by_restart = true;
            }
        }
        let mut changed = changed_by_restart || (slept && self.play.game.is_some());
        let judged = self.play.connected
            && matches!(
                self.play.pending.as_ref().map(|p| &p.stage),
                Some(Stage::Judging { until }) if mono >= *until
            );
        if judged {
            self.revert(Notice::Refused);
        }
        if self
            .play
            .opened_at
            .is_some_and(|at| mono.saturating_duration_since(at) >= FULL_WAIT)
        {
            // The stream is open and says nothing: it is started again, with the backoff.
            self.restart_game_stream(mono);
            changed = true;
        }
        self.send_pending(mono);
        self.reconnect_game(mono);
        changed |= self.refresh_clocks(mono);
        changed
    }

    /// The game stream's backoff is due: start it again, unless the game cannot go on or Lichess
    /// has asked the app to wait.
    fn reconnect_game(&mut self, now: Instant) {
        let wanted = !self.play.connected
            && self.play.error.is_none()
            && !self.play.unauthorized
            && !self.play.game.as_ref().is_some_and(LiveGame::is_over);
        let wait = self.flow.gate_remaining(now);
        let Some(net) = self.net.as_mut() else { return };
        if !net.backoff(StreamKind::Game).is_due(now) {
            return;
        }
        match (wanted, wait) {
            (false, _) => net.backoff(StreamKind::Game).started(),
            (true, Some(wait)) => {
                net.schedule_retry(StreamKind::Game, now + wait);
            }
            (true, None) => {
                net.backoff(StreamKind::Game).started();
                let id = self.play.id.clone();
                self.open_game_stream(&id);
            }
        }
    }

    /// How long the loop may wait for the game: until the running clock box changes, a move is
    /// due or its judgement ends.
    pub(super) fn play_due(&self, now: Instant) -> Option<Duration> {
        if !self.play.active {
            return None;
        }
        let from_pending = match self.play.pending.as_ref().map(|p| &p.stage) {
            Some(Stage::Waiting { at }) => {
                let gate = self.flow.gate_remaining(now).unwrap_or(Duration::ZERO);
                Some(at.saturating_duration_since(now).max(gate))
            }
            Some(Stage::Judging { until }) if self.play.connected => {
                Some(until.saturating_duration_since(now))
            }
            _ => None,
        };
        let from_open = self
            .play
            .opened_at
            .map(|at| (at + FULL_WAIT).saturating_duration_since(now));
        [
            self.play.clock_next(now),
            from_pending,
            from_open,
            self.play.suspects.next_due(now),
            self.play
                .adopt_retry
                .map(|at| at.saturating_duration_since(now)),
        ]
        .into_iter()
        .flatten()
        .min()
    }

    // ---- the screen ----

    /// The status line of the game screen (design 13, "Status priority"; the board's texts come
    /// with section 7).
    pub(super) fn play_status(&self) -> String {
        let now = Instant::now();
        let play = &self.play;
        if let Some(text) = play.game.as_ref().and_then(LiveGame::result_text) {
            return text;
        }
        if let Some(text) = play.released {
            return text.to_string();
        }
        if let Some(e) = play.error {
            return e.text().to_string();
        }
        if play.unauthorized {
            return texts::TOKEN_INVALID.to_string();
        }
        if play.time_up {
            return texts::TIME_UP_WAITING.to_string();
        }
        if matches!(play.pending.as_ref().map(|p| &p.stage), Some(Stage::Unsent)) {
            return texts::MOVE_NOT_SENT.to_string();
        }
        if !play.connected && (play.game.is_some() || play.failed_once) {
            return texts::GAME_RECONNECTING.to_string();
        }
        if let Some(text) = self.flow.gate_text(now) {
            return text;
        }
        match play.notice {
            // With a board, the text asks for the pieces back, and goes once the board shows the
            // game again.
            Some(Notice::Refused)
                if self.board.phase() == crate::board::link::Phase::Connected
                    && self.lichess_board.is_some() =>
            {
                if !self.users_turn_on_the_lichess_board() {
                    return texts::MOVE_REFUSED_BOARD.to_string();
                }
            }
            Some(Notice::Refused) => return texts::MOVE_REFUSED.to_string(),
            Some(Notice::NotPlayed) => return texts::MOVE_NOT_PLAYED.to_string(),
            Some(Notice::ActionRefused) => return texts::ACTION_REFUSED.to_string(),
            Some(Notice::AbortRefused) => return texts::ABORT_REFUSED.to_string(),
            Some(Notice::ActionFailed) => return texts::ACTION_FAILED.to_string(),
            None => {}
        }
        if let Some(text) = self.play_board_status() {
            return text;
        }
        if let Some(g) = play
            .game
            .as_ref()
            .filter(|g| g.opponent_gone.is_some() && !g.is_over())
        {
            return texts::has_left(&g.opponent().name);
        }
        match play.game.as_ref() {
            Some(g) if play.pending.is_some() => texts::waiting_for(&g.opponent().name),
            Some(_) if play.can_move() && self.users_turn_on_the_lichess_board() => {
                texts::YOUR_MOVE_ON_BOARD.to_string()
            }
            Some(g) => g.status_line(),
            None if play.resuming => texts::RESUMING.to_string(),
            None => self.board_notice.unwrap_or_default().to_string(),
        }
    }

    /// The board shows the game again: the ask to move the pieces back is done. `true` when it
    /// was on the screen.
    pub(super) fn clear_refused_notice_when_in_sync(&mut self) -> bool {
        if self.play.notice == Some(Notice::Refused) && self.users_turn_on_the_lichess_board() {
            self.play.notice = None;
            return true;
        }
        false
    }

    /// A board is connected and has matched the game since the last change: a move can be made
    /// on it (the prompt of the move says so).
    fn users_turn_on_the_lichess_board(&self) -> bool {
        self.lichess_board.is_some()
            && self.recognizer.as_ref().is_some_and(|r| {
                r.is_synced() && *r.status() == BoardStatus::Synced && !r.awaiting_engine_move()
            })
    }

    /// The board's part of the status: the promotion text, the mismatch text and the opponent's
    /// move that waits to be made on it (design 13, priorities 5, 6 and 7). `None` where the
    /// board says nothing.
    fn play_board_status(&self) -> Option<String> {
        let recognizer = self
            .recognizer
            .as_ref()
            .filter(|_| self.lichess_board.is_some())?;
        let game = self.play.game.as_ref()?;
        match recognizer.status() {
            BoardStatus::PromotionNeeded { .. } => Some(texts::PROMOTION_PROMPT.to_string()),
            BoardStatus::Mismatch(squares) => {
                // The user's clock runs on their turn, also while the opponent's move is still to
                // be made on the board.
                let clock = !game.is_over() && game.plies() >= 2 && game.turn() == game.user;
                Some(if clock {
                    texts::board_differs_clock(squares)
                } else {
                    texts::board_differs(squares)
                })
            }
            _ if recognizer.awaiting_engine_move() => Some(texts::MAKE_OPPONENT_MOVE.to_string()),
            _ => None,
        }
    }

    /// The fields of the state that describe the Lichess game instead of the offline one.
    pub(super) fn play_fields(&self) -> Vec<(&'static str, Value)> {
        let play = &self.play;
        let start = Chess::default();
        let pos = play.shown().unwrap_or(&start);
        let user = play.game.as_ref().map_or(Color::White, |g| g.user);
        let mut moves = play.game.as_ref().map(LiveGame::sans).unwrap_or_default();
        let mut last = play.game.as_ref().and_then(LiveGame::last_move);
        if let (Some(p), Some(g)) = (play.pending.as_ref(), play.game.as_ref()) {
            let mut before = g.position().clone();
            moves.push(SanPlus::from_move_and_play_unchecked(&mut before, p.mv).to_string());
            last = Some(p.uci.clone());
        }
        let legal: Vec<String> = if play.can_move() {
            pos.legal_moves()
                .iter()
                .map(|m| UciMove::from_move(*m, CastlingMode::Standard).to_string())
                .collect()
        } else {
            Vec::new()
        };
        let check = pos
            .is_check()
            .then(|| pos.board().king_of(pos.turn()))
            .flatten();
        let over = play.game.as_ref().is_some_and(LiveGame::is_over);
        let opponent = play
            .game
            .as_ref()
            .map(|g| g.opponent().name.clone())
            .unwrap_or_default();
        vec![
            (
                "fen",
                json!(shakmaty::fen::Fen::from_position(pos, EnPassantMode::Legal).to_string()),
            ),
            (
                "orientation",
                json!(side(if play.flipped { !user } else { user })),
            ),
            ("turn", json!(side(pos.turn()))),
            ("userColour", json!(side(user))),
            ("legalMoves", json!(legal)),
            ("view", Value::Null),
            ("moves", json!(moves)),
            (
                "lastMove",
                last.map_or(
                    Value::Null,
                    |u| json!({ "from": u.get(0..2), "to": u.get(2..4) }),
                ),
            ),
            ("status", json!(self.play_status())),
            ("players", self.play_players()),
            ("opponent", json!(opponent)),
            ("gameOver", json!(over)),
            ("check", json!(check.map(|sq| sq.to_string()))),
            ("engine", json!("idle")),
            ("gameInProgress", json!(play.game.is_some() && !over)),
            ("promotionCorrection", Value::Null),
            ("boardWait", json!(self.board_wait())),
            ("mismatchSquares", json!(self.mismatch_squares())),
        ]
    }

    /// The `players` object for a Lichess game: names (the opponent's sanitised by the wire
    /// layer), ratings as numbers, captures and lead of the position shown, and the clock texts
    /// (the same strings as `lichess.clocks`); `clockRunning` for the side whose clock runs.
    fn play_players(&self) -> Value {
        let play = &self.play;
        let Some(g) = play.game.as_ref() else {
            return no_game_players();
        };
        let material = g.material(play.pending.as_ref().map(|p| p.mv));
        let running = (!g.is_over() && g.plies() >= 2).then(|| g.turn());
        let one = |c: Color| {
            let player = if c == Color::White {
                &g.white
            } else {
                &g.black
            };
            let name = if c == g.user {
                texts::YOU
            } else {
                player.name.as_str()
            };
            let rating = player.rating.map(|r| r.to_string()).unwrap_or_default();
            let clock = play.clocks[usize::from(c == Color::Black)].as_str();
            super::player_json(
                name,
                "person",
                &rating,
                &material,
                c,
                clock,
                running == Some(c),
            )
        };
        json!({ "white": one(Color::White), "black": one(Color::Black) })
    }

    /// The info strip: a draw offer, or the kind of game.
    fn play_info(&self, g: &LiveGame) -> String {
        if self.play.opponent_offers() {
            texts::offers_draw(&g.opponent().name)
        } else if self.play.user_offered() {
            texts::DRAW_OFFERED.to_string()
        } else {
            g.info_line()
        }
    }

    /// The `lichess` object of the game screen: the players, the two clock boxes, the info strip.
    pub(super) fn play_lichess_state(&self) -> Value {
        let play = &self.play;
        let Some(g) = play.game.as_ref() else {
            // No game yet, or one the app cannot play: the frontend still has to learn that `Done`
            // leaves it.
            return match play.error {
                Some(error) => json!({
                    "info": self.play_status(),
                    "canDone": play.released.is_some() || error == LiveError::Unsupported,
                }),
                None if self.resume_sign_in_wanted() => json!({
                    "info": self.play_status(),
                    "signInAgain": true,
                    "canDone": false,
                }),
                None => Value::Null,
            };
        };
        let running = (!g.is_over() && g.plies() >= 2).then(|| g.turn());
        let act = play.can_act();
        let own = usize::from(g.user == Color::Black);
        json!({
            "opponent": g.player_line(!g.user),
            "own": g.player_line(g.user),
            "clocks": { "opponent": play.clocks[1 - own], "own": play.clocks[own] },
            "running": running.map(|c| if c == g.user { "own" } else { "opponent" }),
            "info": self.play_info(g),
            "connected": play.connected,
            "pending": play.pending.is_some(),
            "timeUp": play.time_up,
            "canAbort": act && g.plies() < 2,
            "canResign": act && g.plies() >= 2,
            "canOfferDraw": act && !play.user_offered() && !play.opponent_offers(),
            "drawOffered": play.user_offered(),
            "opponentOffersDraw": act && play.opponent_offers(),
            "opponentGone": act && g.opponent_gone.is_some(),
            "signInAgain": (play.unauthorized && !self.flow.is_signed_in()) || self.resume_sign_in_wanted(),
            "promotion": self.promotion_needed().map(|(from, to)| json!({ "from": from, "to": to })),
            "canDone": g.is_over() || play.released.is_some() || play.error == Some(LiveError::Unsupported),
        })
    }
}

impl Controller {
    /// The live game as the board is compared with it: the server's position with a pending move
    /// played, whether the user may move now, whether the game is over. `None` without a game.
    pub(super) fn play_target(&self) -> Option<BoardTarget> {
        let position = self.play.shown()?.clone();
        Some(BoardTarget {
            position,
            user_may_move: self.play.can_move(),
            over: self.play.game.as_ref().is_some_and(LiveGame::is_over),
        })
    }
}

/// The position the board is compared with, and who may move.
pub(super) struct BoardTarget {
    pub position: Chess,
    pub user_may_move: bool,
    pub over: bool,
}

/// The `players` of the Lichess game screen while no game is shown on it (none yet, or a locked
/// game that waits for its stream or a new sign-in): `Opponent` and `You`, nothing captured.
pub(super) fn no_game_players() -> Value {
    let none = crate::material::Material::default();
    let one = |name: &str, c: Color| super::player_json(name, "person", "", &none, c, "", false);
    json!({
        "white": one(wire::OPPONENT, Color::White),
        "black": one(texts::YOU, Color::Black),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn play_with(moves: &str, wtime: u64, now: Instant) -> Play {
        let line = json!({"id":"5IrD6Gzz","variant":{"key":"standard"},"speed":"rapid",
            "white":{"id":"me","name":"me","rating":1500},"black":{"id":"bob","name":"Bob"},
            "initialFen":"startpos","type":"gameFull",
            "state":{"type":"gameState","moves":moves,"wtime":wtime,"btime":60_000,
                "winc":0,"binc":0,"status":"started"}});
        let full = wire::game_full(&line.to_string()).expect("a game");
        let mut play = Play::new();
        play.game = Some(LiveGame::from_full(&full, Color::White, now).expect("a live game"));
        play
    }

    /// `wait()` includes the next change of the running box.
    #[test]
    fn the_next_clock_change_is_when_the_running_text_changes() {
        let t0 = Instant::now();
        let play = play_with("e2e4 e7e5", 97_000, t0);
        // 97 s shows 1:35 until 94.999 s.
        assert_eq!(play.clock_next(t0), Some(Duration::from_millis(2001)));
        assert_eq!(
            play.clock_next(t0 + Duration::from_secs(2)),
            Some(Duration::from_millis(1))
        );
        // Not running before both sides moved, and not when it is over.
        assert_eq!(play_with("e2e4", 97_000, t0).clock_next(t0), None);
        // At zero the text stays.
        assert_eq!(play.clock_next(t0 + Duration::from_secs(100)), None);
    }
}
