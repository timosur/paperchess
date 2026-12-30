//! The network inbox (design decision 3): reader threads parse lines and hand them to the
//! controller loop through a bounded queue (256 events and 1 MiB), and a pipe wakes the loop. The
//! loop owns everything else. One `Net` exists only after sign-in (or a stored marker); the
//! controller counts the handles it created.
//!
//! The name resolution is the one of `ureq` (the system's). A resolver of our own (task 2.1) would
//! be handed to [`client::Client`], not to this module.

use std::collections::{HashMap, VecDeque};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};
use std::sync::mpsc::{sync_channel, Receiver, SyncSender, TrySendError};
use std::sync::{Arc, Condvar, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::auth::AuthEvent;
use super::backoff::{random_unit, Backoff};
use super::client::{ApiPath, Base, Client, NetError, Reply, Token};
use super::ndjson::Item;
use super::token::{SignInError, SignedIn};
use super::LichessTimings;

/// At most this many events wait in the inbox.
pub const MAX_EVENTS: usize = 256;
/// … and at most this many bytes of lines.
pub const MAX_BYTES: usize = 1024 * 1024;
/// The loop handles at most this many events per turn.
pub const EVENTS_PER_TURN: usize = 64;
/// At most this many one-shot requests wait (one runs).
pub const API_QUEUE: usize = 4;

/// How often a thread blocked on a full inbox looks at its stop flag.
const FULL_RETRY: Duration = Duration::from_millis(10);

/// The long-lived streams, one connection each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum StreamKind {
    /// `GET /api/stream/event`.
    Events,
    /// `GET /api/board/game/stream/{id}`.
    Game,
    /// `POST /api/board/seek`.
    Seek,
}

impl StreamKind {
    fn thread_name(self) -> &'static str {
        match self {
            StreamKind::Events => "li-events",
            StreamKind::Game => "li-game",
            StreamKind::Seek => "li-seek",
        }
    }
}

#[derive(Debug)]
pub enum StreamEvent {
    /// The response came with `200`.
    Opened,
    /// An empty line.
    Keepalive,
    /// A line that is a JSON object.
    Line(Value),
    /// The server ended the stream.
    Closed,
    /// The stream could not be opened or broke. The thread has ended.
    Failed(NetError),
}

#[derive(Debug)]
pub enum NetEvent {
    /// From a stream; `gen` is the generation it was started with.
    Stream {
        kind: StreamKind,
        gen: u64,
        event: StreamEvent,
    },
    /// The answer of a one-shot request.
    Response {
        id: u64,
        result: Result<Reply, NetError>,
    },
    /// An event of the sign-in listener; `session` is the number the controller gave that sign-in.
    Auth { session: u64, event: AuthEvent },
    /// The token exchange of that sign-in ended (it runs off the loop thread).
    SignedIn {
        session: u64,
        result: Result<SignedIn, SignInError>,
    },
}

// ---- the inbox ----

struct Queued {
    event: NetEvent,
    bytes: usize,
}

struct Shared {
    queued_events: AtomicUsize,
    queued_bytes: AtomicUsize,
    shutdown: AtomicBool,
    wake_tx: OwnedFd,
}

impl Shared {
    fn wake(&self) {
        let byte = 1u8;
        // SAFETY: a valid descriptor and a one-byte buffer. A full pipe (EAGAIN) is fine: a wake
        // is already pending.
        unsafe {
            libc::write(self.wake_tx.as_raw_fd(), (&byte as *const u8).cast(), 1);
        }
    }
}

/// What a thread uses to hand events over.
#[derive(Clone)]
struct Outbox {
    tx: SyncSender<Queued>,
    shared: Arc<Shared>,
}

impl Outbox {
    /// Hand an event over. When the inbox is full (256 events or 1 MiB) it waits, so a slow loop
    /// slows the reader down instead of growing memory. False when `stop` or the shutdown ended
    /// the wait: the event is dropped.
    fn send(&self, event: NetEvent, bytes: usize, stop: &AtomicBool) -> bool {
        let sh = &self.shared;
        let gone = || stop.load(Ordering::Relaxed) || sh.shutdown.load(Ordering::Relaxed);
        // The byte budget. An empty inbox always takes one event, whatever its size.
        loop {
            if gone() {
                return false;
            }
            let q = sh.queued_bytes.load(Ordering::SeqCst);
            if (q == 0 || q.saturating_add(bytes) <= MAX_BYTES)
                && sh
                    .queued_bytes
                    .compare_exchange(
                        q,
                        q.saturating_add(bytes),
                        Ordering::SeqCst,
                        Ordering::SeqCst,
                    )
                    .is_ok()
            {
                break;
            }
            thread::sleep(FULL_RETRY);
        }
        let mut item = Queued { event, bytes };
        loop {
            sh.queued_events.fetch_add(1, Ordering::SeqCst);
            match self.tx.try_send(item) {
                Ok(()) => {
                    sh.wake();
                    return true;
                }
                Err(TrySendError::Full(back)) => {
                    sh.queued_events.fetch_sub(1, Ordering::SeqCst);
                    if gone() {
                        sh.queued_bytes.fetch_sub(bytes, Ordering::SeqCst);
                        return false;
                    }
                    item = back;
                    thread::sleep(FULL_RETRY);
                }
                Err(TrySendError::Disconnected(_)) => {
                    sh.queued_events.fetch_sub(1, Ordering::SeqCst);
                    sh.queued_bytes.fetch_sub(bytes, Ordering::SeqCst);
                    return false;
                }
            }
        }
    }
}

/// See [`Net::sender`].
#[derive(Clone)]
pub struct EventSender {
    out: Outbox,
    stop: Arc<AtomicBool>,
}

impl EventSender {
    /// False when the event was dropped (stopped, or the handle is gone).
    pub fn send(&self, event: NetEvent) -> bool {
        self.out.send(event, 0, &self.stop)
    }
}

// ---- one-shot requests ----

/// Which request goes first: the moves of the game before draw offers, resigns and aborts, and
/// those before everything else.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Priority {
    Move,
    Action,
    Normal,
}

#[derive(Clone)]
pub enum Method {
    Get,
    PostForm(Vec<(String, String)>),
    /// `DELETE` (revoking the token).
    Delete,
}

// A form can hold a code or a verifier: only its field names are printed.
impl std::fmt::Debug for Method {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Method::Get => f.write_str("Get"),
            Method::Delete => f.write_str("Delete"),
            Method::PostForm(form) => {
                let names: Vec<&str> = form.iter().map(|(k, _)| k.as_str()).collect();
                write!(f, "PostForm({names:?})")
            }
        }
    }
}

#[derive(Debug, Clone)]
pub struct Request {
    pub priority: Priority,
    pub method: Method,
    pub path: ApiPath,
    pub token: Option<Token>,
}

/// The queue of one-shot requests is full.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QueueFull;

struct Pending {
    id: u64,
    request: Request,
}

#[derive(Default)]
struct ApiState {
    queue: VecDeque<Pending>,
    closed: bool,
}

struct ApiQueue {
    state: Mutex<ApiState>,
    wake: Condvar,
}

fn lock<T>(m: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    // A poisoned lock only means another thread panicked; the data is still a valid queue.
    m.lock().unwrap_or_else(std::sync::PoisonError::into_inner)
}

// ---- streams ----

/// What a stream asks for. A form makes it a `POST` (the seek).
#[derive(Clone)]
pub struct StreamSpec {
    pub path: ApiPath,
    pub form: Option<Vec<(String, String)>>,
    pub token: Option<Token>,
    /// No byte for this long fails the stream (`Failed(Idle)`); `None` for no watchdog.
    pub idle_limit: Option<Duration>,
}

impl std::fmt::Debug for StreamSpec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let names: Option<Vec<&str>> = self
            .form
            .as_ref()
            .map(|form| form.iter().map(|(k, _)| k.as_str()).collect());
        f.debug_struct("StreamSpec")
            .field("path", &self.path)
            .field("form_fields", &names)
            .field("token", &self.token)
            .field("idle_limit", &self.idle_limit)
            .finish()
    }
}

struct Slot {
    gen: u64,
    stop: Arc<AtomicBool>,
}

// ---- Net ----

pub struct Net {
    client: Arc<Client>,
    rx: Receiver<Queued>,
    out: Outbox,
    wake_rx: OwnedFd,
    next_gen: u64,
    slots: HashMap<StreamKind, Slot>,
    backoffs: HashMap<StreamKind, Backoff>,
    api: Arc<ApiQueue>,
    next_request: AtomicU64,
}

impl Net {
    /// A handle for `base_url` (`https://lichess.org`, or `http://127.0.0.1:<port>` in tests).
    /// Starts the thread of the one-shot requests; nothing else runs until a stream is started.
    pub fn new(base_url: &str, timings: LichessTimings) -> Result<Net, NetError> {
        let base = Base::parse(base_url)?;
        let (rx_fd, tx_fd) = pipe().map_err(|_| NetError::Io)?;
        let (tx, rx) = sync_channel(MAX_EVENTS);
        let shared = Arc::new(Shared {
            queued_events: AtomicUsize::new(0),
            queued_bytes: AtomicUsize::new(0),
            shutdown: AtomicBool::new(false),
            wake_tx: tx_fd,
        });
        let out = Outbox { tx, shared };
        let client = Arc::new(Client::new(base, timings));
        let api = Arc::new(ApiQueue {
            state: Mutex::new(ApiState::default()),
            wake: Condvar::new(),
        });
        {
            let (client, api, out) = (client.clone(), api.clone(), out.clone());
            thread::Builder::new()
                .name("li-api".into())
                .spawn(move || run_api(&client, &api, &out))
                .map_err(|_| NetError::Io)?;
        }
        Ok(Net {
            client,
            rx,
            out,
            wake_rx: rx_fd,
            next_gen: 1,
            slots: HashMap::new(),
            backoffs: HashMap::new(),
            api,
            next_request: AtomicU64::new(1),
        })
    }

    /// The descriptor that becomes readable when events wait (for the loop's `poll`).
    pub fn wake_fd(&self) -> RawFd {
        self.wake_rx.as_raw_fd()
    }

    pub fn client(&self) -> &Arc<Client> {
        &self.client
    }

    pub fn timings(&self) -> &LichessTimings {
        self.client.timings()
    }

    /// Start (or replace) the stream of `kind`. The old thread, if any, is told to stop and its
    /// later events are dropped by [`Net::drain`]. Returns the new generation.
    pub fn start_stream(&mut self, kind: StreamKind, spec: StreamSpec) -> u64 {
        self.stop_stream(kind);
        let gen = self.next_gen;
        self.next_gen += 1;
        let stop = Arc::new(AtomicBool::new(false));
        self.slots.insert(
            kind,
            Slot {
                gen,
                stop: stop.clone(),
            },
        );
        let (client, out) = (self.client.clone(), self.out.clone());
        let spawned = thread::Builder::new()
            .name(kind.thread_name().into())
            .spawn({
                let (out, stop) = (out.clone(), stop.clone());
                move || run_stream(&client, &out, kind, gen, spec, &stop)
            });
        if spawned.is_err() {
            // No thread: the stream failed at once.
            out.send(
                NetEvent::Stream {
                    kind,
                    gen,
                    event: StreamEvent::Failed(NetError::Io),
                },
                0,
                &AtomicBool::new(false),
            );
        }
        gen
    }

    /// Stop the stream of `kind`: its thread ends within the read timeout and closes the
    /// connection; events it still delivers are dropped.
    pub fn stop_stream(&mut self, kind: StreamKind) {
        if let Some(slot) = self.slots.remove(&kind) {
            slot.stop.store(true, Ordering::Relaxed);
        }
    }

    /// The generation of the stream of `kind` that is current, if any.
    pub fn current_gen(&self, kind: StreamKind) -> Option<u64> {
        self.slots.get(&kind).map(|s| s.gen)
    }

    /// The kinds of the streams that are running (started and not stopped).
    pub fn active_streams(&self) -> Vec<StreamKind> {
        self.slots.keys().copied().collect()
    }

    /// Queue a one-shot request; its answer comes as [`NetEvent::Response`] with the id returned.
    pub fn submit(&self, request: Request) -> Result<u64, QueueFull> {
        let mut st = lock(&self.api.state);
        if st.queue.len() >= API_QUEUE {
            return Err(QueueFull);
        }
        let id = self.next_request.fetch_add(1, Ordering::Relaxed);
        // After the last request of the same or a higher priority.
        let at = st
            .queue
            .iter()
            .rposition(|p| p.request.priority <= request.priority)
            .map_or(0, |i| i + 1);
        st.queue.insert(at, Pending { id, request });
        drop(st);
        self.api.wake.notify_one();
        Ok(id)
    }

    /// Take up to `max` events (the loop passes [`EVENTS_PER_TURN`]) in the order they arrived.
    /// Events of a generation that is no longer current are dropped here. The wake pipe is
    /// emptied, and written once more when events remain, so the loop's next `poll` returns at once.
    pub fn drain(&mut self, max: usize) -> Vec<NetEvent> {
        self.empty_pipe();
        let mut out = Vec::new();
        for _ in 0..max {
            let Ok(q) = self.rx.try_recv() else { break };
            let sh = &self.out.shared;
            sh.queued_events.fetch_sub(1, Ordering::SeqCst);
            sh.queued_bytes.fetch_sub(q.bytes, Ordering::SeqCst);
            if self.is_current(&q.event) {
                out.push(q.event);
            }
        }
        if self.out.shared.queued_events.load(Ordering::SeqCst) > 0 {
            self.out.shared.wake();
        }
        out
    }

    fn is_current(&self, event: &NetEvent) -> bool {
        match event {
            NetEvent::Stream { kind, gen, .. } => {
                self.slots.get(kind).is_some_and(|s| s.gen == *gen)
            }
            NetEvent::Response { .. } | NetEvent::Auth { .. } | NetEvent::SignedIn { .. } => true,
        }
    }

    fn empty_pipe(&self) {
        let mut buf = [0u8; 64];
        // SAFETY: a valid descriptor and a buffer of the length given; the pipe is non-blocking.
        while unsafe { libc::read(self.wake_rx.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) }
            > 0
        {}
    }

    /// A handle for a thread of ours (the sign-in listener, the token exchange) to hand events to
    /// the loop. `stop` ends a wait on a full inbox.
    pub fn sender(&self, stop: Arc<AtomicBool>) -> EventSender {
        EventSender {
            out: self.out.clone(),
            stop,
        }
    }

    /// Put an event into the inbox as if a thread had sent it (tests of stale events).
    #[doc(hidden)]
    pub fn inject_for_test(&self, event: NetEvent) {
        self.out.send(event, 0, &AtomicBool::new(false));
    }

    /// Events wait in the inbox.
    pub fn has_pending(&self) -> bool {
        self.out.shared.queued_events.load(Ordering::SeqCst) > 0
    }

    pub fn queued_events(&self) -> usize {
        self.out.shared.queued_events.load(Ordering::SeqCst)
    }

    pub fn queued_bytes(&self) -> usize {
        self.out.shared.queued_bytes.load(Ordering::SeqCst)
    }

    // ---- reconnecting ----

    /// A stream's backoff (created on first use).
    pub fn backoff(&mut self, kind: StreamKind) -> &mut Backoff {
        self.backoffs.entry(kind).or_default()
    }

    /// The stream failed or closed at `now`: when to start it again (backoff with ±20 % jitter).
    pub fn schedule_retry(&mut self, kind: StreamKind, now: Instant) -> Instant {
        let base = self.client.timings().backoff_base;
        self.backoff(kind).failed(now, base, random_unit())
    }

    /// The streams whose retry is due; their waiting state is cleared.
    pub fn due_retries(&mut self, now: Instant) -> Vec<StreamKind> {
        let mut due = Vec::new();
        for (kind, b) in &mut self.backoffs {
            if b.is_due(now) {
                b.started();
                due.push(*kind);
            }
        }
        due
    }

    /// How long until the next retry, for the loop's `poll` timeout.
    pub fn next_due(&self, now: Instant) -> Option<Duration> {
        self.backoffs.values().filter_map(|b| b.due_in(now)).min()
    }
}

impl Drop for Net {
    fn drop(&mut self) {
        self.out.shared.shutdown.store(true, Ordering::Relaxed);
        for slot in self.slots.values() {
            slot.stop.store(true, Ordering::Relaxed);
        }
        lock(&self.api.state).closed = true;
        self.api.wake.notify_all();
    }
}

fn pipe() -> std::io::Result<(OwnedFd, OwnedFd)> {
    let mut fds = [0 as libc::c_int; 2];
    // SAFETY: `fds` has room for the two descriptors `pipe2` writes.
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both descriptors are new and owned by nobody else.
    Ok(unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) })
}

// ---- the threads ----

fn run_stream(
    client: &Client,
    out: &Outbox,
    kind: StreamKind,
    gen: u64,
    spec: StreamSpec,
    stop: &Arc<AtomicBool>,
) {
    let send = |event: StreamEvent, bytes: usize| {
        out.send(NetEvent::Stream { kind, gen, event }, bytes, stop)
    };
    let form: Option<Vec<(&str, &str)>> = spec
        .form
        .as_ref()
        .map(|f| f.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect());
    let mut reader = match client.stream(
        &spec.path,
        form.as_deref(),
        spec.token.as_ref(),
        stop.clone(),
        spec.idle_limit,
    ) {
        Ok(r) => r,
        Err(NetError::Cancelled) => return,
        Err(e) => {
            send(StreamEvent::Failed(e), 0);
            return;
        }
    };
    if !send(StreamEvent::Opened, 0) {
        return;
    }
    loop {
        let (event, bytes) = match reader.next_item() {
            Ok(Item::Line(v)) => (StreamEvent::Line(v), reader.last_line_len()),
            Ok(Item::Keepalive) => (StreamEvent::Keepalive, 0),
            Ok(Item::Tick) => continue,
            Ok(Item::Closed) => (StreamEvent::Closed, 0),
            Err(NetError::Cancelled) => return,
            Err(e) => (StreamEvent::Failed(e), 0),
        };
        let last = matches!(event, StreamEvent::Closed | StreamEvent::Failed(_));
        if !send(event, bytes) || last {
            return;
        }
    }
}

fn run_api(client: &Client, api: &ApiQueue, out: &Outbox) {
    let never = AtomicBool::new(false);
    loop {
        let pending = {
            let mut st = lock(&api.state);
            loop {
                if st.closed {
                    return;
                }
                if let Some(p) = st.queue.pop_front() {
                    break p;
                }
                st = api
                    .wake
                    .wait(st)
                    .unwrap_or_else(std::sync::PoisonError::into_inner);
            }
        };
        let Request {
            method,
            path,
            token,
            ..
        } = pending.request;
        let result = match &method {
            Method::Get => client.get(&path, token.as_ref()),
            Method::Delete => client.delete(&path, token.as_ref()),
            Method::PostForm(form) => {
                let form: Vec<(&str, &str)> =
                    form.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
                client.post_form(&path, &form, token.as_ref())
            }
        };
        let bytes = result.as_ref().map_or(0, |r| r.body.len());
        if !out.send(
            NetEvent::Response {
                id: pending.id,
                result,
            },
            bytes,
            &never,
        ) {
            return;
        }
    }
}
