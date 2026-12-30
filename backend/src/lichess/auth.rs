//! The sign-in listener (design decision 6): a tiny HTTP server on `0.0.0.0:<port>` that serves
//! two routes for a few minutes, `GET /s/<nonce>` (a redirect to the Lichess authorize page) and
//! `GET /callback` (where Lichess sends the browser back), and then closes.
//!
//! Everything a client sends is untrusted: sizes and times are limited, at most four connections
//! are served at once (a new one evicts the oldest that has not sent a request line), nothing
//! from a request is logged, and `state` and the nonce are compared without stopping at the first
//! difference. The thread is `li-auth`; it is polled (non-blocking sockets, a few milliseconds
//! per round), so one thread serves all connections and eviction needs no coordination.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Ipv4Addr, SocketAddr, TcpListener, TcpStream, UdpSocket};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use super::oauth::{same_secret, Session};
use super::LichessTimings;
use crate::texts;

/// The tablet's address on the USB cable.
pub const USB_ADDRESS: Ipv4Addr = Ipv4Addr::new(10, 11, 99, 1);
/// Connections served at the same time.
pub const MAX_CONNECTIONS: usize = 4;
/// The request line is at most this long (`414` beyond).
pub const MAX_REQUEST_LINE: usize = 2 * 1024;
/// The request line and the headers together are at most this long (`431` beyond).
pub const MAX_HEAD: usize = 8 * 1024;
/// A `code`, `state` or `error` value is at most this long.
pub const MAX_VALUE: usize = 512;

const POLL: Duration = Duration::from_millis(5);

/// What the listener tells the controller.
#[derive(Clone, PartialEq, Eq)]
pub enum AuthEvent {
    /// The first valid `/s/<nonce>`: a browser has reached the tablet.
    Reached,
    /// 60 s (timings) passed and nothing has reached the listener.
    NothingReached,
    /// A valid callback with a code. The listener has closed. `redirect_uri` is the pinned one,
    /// the one for `POST /api/token`.
    Callback { code: Code, redirect_uri: String },
    /// The user cancelled on Lichess (`error=access_denied`). The listener has closed.
    Denied,
    /// Another `error=` with the right state. The listener has closed; the text is dropped.
    Refused,
    /// The session ended without a callback. The listener has closed.
    TimedOut,
}

impl std::fmt::Debug for AuthEvent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            AuthEvent::Reached => f.write_str("Reached"),
            AuthEvent::NothingReached => f.write_str("NothingReached"),
            AuthEvent::Callback { .. } => f.write_str("Callback(<redacted>)"),
            AuthEvent::Denied => f.write_str("Denied"),
            AuthEvent::Refused => f.write_str("Refused"),
            AuthEvent::TimedOut => f.write_str("TimedOut"),
        }
    }
}

/// The authorization code. It is useless without the verifier but is still never printed.
#[derive(Clone, PartialEq, Eq)]
pub struct Code(String);

impl Code {
    /// The text, for the one request that sends it.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Code {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Code(<redacted>)")
    }
}

/// Why the listener did not start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartError {
    /// The tablet has no default route: no address to show.
    NoAddress,
    /// Binding (or setting up) the listener failed.
    Bind,
}

impl StartError {
    /// The status text for the screen.
    pub fn text(self) -> &'static str {
        match self {
            StartError::NoAddress => texts::SIGNIN_NO_ADDRESS,
            StartError::Bind => texts::SIGNIN_COULD_NOT_START,
        }
    }
}

/// The text of the status line for an event that ends or advances the session (`None` for the
/// callback, whose next step is the token exchange).
pub fn status_text(event: &AuthEvent) -> Option<&'static str> {
    match event {
        AuthEvent::Reached => Some(texts::SIGNIN_LOG_IN),
        AuthEvent::NothingReached => Some(texts::SIGNIN_NOTHING_REACHED),
        AuthEvent::Callback { .. } => Some(texts::SIGNING_IN),
        AuthEvent::Denied => Some(texts::SIGNIN_DENIED),
        AuthEvent::Refused => Some(texts::SIGNIN_REFUSED),
        AuthEvent::TimedOut => Some(texts::SIGNIN_TIMED_OUT),
    }
}

/// The address of the default route, found by connecting a UDP socket to a public address (this
/// sends no packet) and reading its local address.
pub fn lan_address() -> Option<IpAddr> {
    let s = UdpSocket::bind("0.0.0.0:0").ok()?;
    s.connect("192.0.2.1:9").ok()?;
    let ip = s.local_addr().ok()?.ip();
    (!ip.is_unspecified() && !ip.is_loopback()).then_some(ip)
}

/// What a sign-in needs from the outside. The controller fills it with the real thing; tests
/// fill it with a loopback bind and a chosen address.
pub struct Params {
    /// Where to bind (`0.0.0.0:0` on the tablet).
    pub bind: String,
    /// The tablet's LAN address (`None`: no default route).
    pub lan_ip: Option<IpAddr>,
    /// The base of Lichess for the authorize redirect (`https://lichess.org`).
    pub origin: String,
    pub timings: LichessTimings,
}

/// A running listener.
pub struct Listener {
    port: u16,
    lan_url: String,
    usb_url: String,
    stop: Arc<AtomicBool>,
}

impl Listener {
    /// Bind and start `li-auth`. `session` stays with the caller except for what the redirect
    /// needs (nonce, state, challenge); `emit` receives the events, from the listener's thread.
    pub fn start(
        params: Params,
        session: &Session,
        emit: impl Fn(AuthEvent) + Send + 'static,
    ) -> Result<Listener, StartError> {
        let Some(lan_ip) = params.lan_ip else {
            return Err(StartError::NoAddress);
        };
        let listener = TcpListener::bind(&params.bind).map_err(|_| StartError::Bind)?;
        listener
            .set_nonblocking(true)
            .map_err(|_| StartError::Bind)?;
        let port = listener.local_addr().map_err(|_| StartError::Bind)?.port();
        let nonce = session.nonce().to_string();
        let lan_url = format!("http://{lan_ip}:{port}/s/{nonce}");
        let usb_url = format!("http://{USB_ADDRESS}:{port}/s/{nonce}");
        let stop = Arc::new(AtomicBool::new(false));
        let mut core = Core {
            session: session.clone(),
            origin: params.origin,
            pinned: None,
            reached: false,
        };
        let (flag, timings) = (stop.clone(), params.timings);
        thread::Builder::new()
            .name("li-auth".into())
            .spawn(move || serve(listener, &mut core, &timings, &flag, &emit))
            .map_err(|_| StartError::Bind)?;
        Ok(Listener {
            port,
            lan_url,
            usb_url,
            stop,
        })
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    /// `http://<LAN IP>:<port>/s/<nonce>`: the text of the QR code and the first address line.
    pub fn lan_url(&self) -> &str {
        &self.lan_url
    }

    /// `http://10.11.99.1:<port>/s/<nonce>`.
    pub fn usb_url(&self) -> &str {
        &self.usb_url
    }

    /// Close the listener (Cancel, leaving the screen, exit). The thread ends within a few
    /// milliseconds and the port stops accepting.
    pub fn close(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.close();
    }
}

impl std::fmt::Debug for Listener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Listener")
            .field("port", &self.port)
            .finish_non_exhaustive()
    }
}

// ---- the routes (no sockets: a request line and the address it arrived on go in, an answer
// ---- and maybe an event come out) ----

struct Core {
    session: Session,
    origin: String,
    /// The local address of the latest valid `/s/<nonce>` request.
    pinned: Option<SocketAddr>,
    reached: bool,
}

struct Answer {
    status: u16,
    location: Option<String>,
    body: &'static str,
}

impl Answer {
    fn plain(status: u16, body: &'static str) -> Answer {
        Answer {
            status,
            location: None,
            body,
        }
    }
}

const PAGE_DONE: &str = "<!doctype html><meta charset=utf-8><title>Paperchess</title><p>Paperchess is signed in. You can close this page.</p>";
const PAGE_ENDED: &str = "<!doctype html><meta charset=utf-8><title>Paperchess</title><p>Paperchess: the sign-in ended. You can close this page.</p>";
const PAGE_NO: &str =
    "<!doctype html><meta charset=utf-8><title>Paperchess</title><p>Not found.</p>";

/// A value of the query: `[A-Za-z0-9_-]`, at most [`MAX_VALUE`] characters.
fn clean(v: &str) -> bool {
    v.len() <= MAX_VALUE
        && v.bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

impl Core {
    /// Handle one request line. `local` is the address the connection arrived on. Returns the
    /// answer, the event to emit after it was sent, and whether the listener closes.
    fn handle(&mut self, line: &str, local: SocketAddr) -> (Answer, Option<AuthEvent>, bool) {
        let mut parts = line.split(' ');
        let (method, target, version) = (parts.next(), parts.next(), parts.next());
        let (Some(method), Some(target), Some(version), None) =
            (method, target, version, parts.next())
        else {
            return (Answer::plain(400, PAGE_NO), None, false);
        };
        if !version.starts_with("HTTP/1.") {
            return (Answer::plain(400, PAGE_NO), None, false);
        }
        if method != "GET" {
            return (Answer::plain(405, PAGE_NO), None, false);
        }
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        if let Some(nonce) = path.strip_prefix("/s/") {
            return self.short_address(nonce, local);
        }
        if path == "/callback" {
            return self.callback(query, local);
        }
        (Answer::plain(404, PAGE_NO), None, false)
    }

    fn short_address(
        &mut self,
        nonce: &str,
        local: SocketAddr,
    ) -> (Answer, Option<AuthEvent>, bool) {
        if !same_secret(nonce, self.session.nonce()) {
            return (Answer::plain(404, PAGE_NO), None, false);
        }
        // The browser will redirect to the address of its own last request.
        self.pinned = Some(local);
        let redirect_uri = format!("http://{local}/callback");
        let answer = Answer {
            status: 302,
            location: Some(self.session.authorize_url(&self.origin, &redirect_uri)),
            body: PAGE_ENDED,
        };
        let event = (!self.reached).then_some(AuthEvent::Reached);
        self.reached = true;
        (answer, event, false)
    }

    fn callback(&mut self, query: &str, local: SocketAddr) -> (Answer, Option<AuthEvent>, bool) {
        let bad = || (Answer::plain(400, PAGE_NO), None, false);
        let (mut code, mut state, mut error) = (None, None, None);
        for pair in query.split('&').filter(|p| !p.is_empty()) {
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            // Only the keys that are used are checked (strictly). Any other key, such as
            // `error_description=The+resource+owner...`, is ignored: the request line is
            // already limited in length.
            let slot = match k {
                "code" => &mut code,
                "state" => &mut state,
                "error" => &mut error,
                _ => continue,
            };
            if !clean(v) {
                return bad();
            }
            *slot = Some(v);
        }
        // The state first, then the address it must arrive on.
        if !state.is_some_and(|s| same_secret(s, self.session.state())) {
            return bad();
        }
        let Some(pinned) = self.pinned.filter(|p| *p == local) else {
            return bad();
        };
        if let Some(error) = error {
            let event = if error == "access_denied" {
                AuthEvent::Denied
            } else {
                AuthEvent::Refused
            };
            return (Answer::plain(200, PAGE_ENDED), Some(event), true);
        }
        match code.filter(|c| !c.is_empty()) {
            Some(code) => (
                Answer::plain(200, PAGE_DONE),
                Some(AuthEvent::Callback {
                    code: Code(code.to_string()),
                    redirect_uri: format!("http://{pinned}/callback"),
                }),
                true,
            ),
            None => bad(),
        }
    }
}

// ---- the sockets ----

struct Conn {
    stream: TcpStream,
    local: SocketAddr,
    accepted: Instant,
    buf: Vec<u8>,
}

impl Conn {
    /// A request line has arrived completely.
    fn has_request_line(&self) -> bool {
        self.buf.windows(2).any(|w| w == b"\r\n")
    }

    fn head_complete(&self) -> bool {
        self.buf.windows(4).any(|w| w == b"\r\n\r\n")
    }
}

fn serve(
    listener: TcpListener,
    core: &mut Core,
    timings: &LichessTimings,
    stop: &AtomicBool,
    emit: &impl Fn(AuthEvent),
) {
    let started = Instant::now();
    let mut conns: Vec<Conn> = Vec::new();
    let mut any_request = false;
    let mut hinted = false;
    loop {
        if stop.load(Ordering::Relaxed) {
            return;
        }
        let now = Instant::now();
        if now.duration_since(started) >= timings.auth_session {
            drop(listener);
            emit(AuthEvent::TimedOut);
            return;
        }
        if !any_request && !hinted && now.duration_since(started) >= timings.auth_hint_after {
            hinted = true;
            emit(AuthEvent::NothingReached);
        }
        // New connections; a full house evicts the oldest that has not sent a request line.
        while let Ok((stream, _)) = listener.accept() {
            any_request = true;
            let Ok(local) = stream.local_addr() else {
                continue;
            };
            if stream.set_nonblocking(true).is_err() {
                continue;
            }
            if conns.len() >= MAX_CONNECTIONS {
                let victim = conns
                    .iter()
                    .enumerate()
                    .filter(|(_, c)| !c.has_request_line())
                    .min_by_key(|(_, c)| c.accepted)
                    .map(|(i, _)| i);
                match victim {
                    Some(i) => {
                        conns.swap_remove(i);
                    }
                    None => continue, // all four are busy with real requests: refuse the new one
                }
            }
            conns.push(Conn {
                stream,
                local,
                accepted: now,
                buf: Vec::new(),
            });
        }
        // Read what has come; answer what is complete; drop what is late or too big.
        let mut i = 0;
        while i < conns.len() {
            match step(conns.get_mut(i), core, timings, now) {
                Step::Wait => i += 1,
                Step::Drop => {
                    conns.swap_remove(i);
                }
                Step::Close(event) => {
                    drop(listener);
                    drop(conns);
                    if let Some(e) = event {
                        emit(e);
                    }
                    return;
                }
                Step::Emit(event) => {
                    conns.swap_remove(i);
                    emit(event);
                }
            }
        }
        thread::sleep(POLL);
    }
}

enum Step {
    Wait,
    Drop,
    Emit(AuthEvent),
    Close(Option<AuthEvent>),
}

fn step(conn: Option<&mut Conn>, core: &mut Core, timings: &LichessTimings, now: Instant) -> Step {
    let Some(conn) = conn else { return Step::Drop };
    if now.duration_since(conn.accepted) >= timings.auth_request_deadline {
        return Step::Drop;
    }
    let mut chunk = [0u8; 2048];
    loop {
        match conn.stream.read(&mut chunk) {
            Ok(0) => return Step::Drop,
            Ok(n) => {
                conn.buf.extend_from_slice(chunk.get(..n).unwrap_or(&[]));
                if conn.buf.len() > MAX_HEAD + chunk.len() {
                    return reply(conn, &Answer::plain(431, PAGE_NO), None, false);
                }
            }
            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            Err(_) => return Step::Drop,
        }
    }
    // Size limits before anything is parsed.
    let line_end = conn.buf.windows(2).position(|w| w == b"\r\n");
    match line_end {
        None if conn.buf.len() > MAX_REQUEST_LINE => {
            return reply(conn, &Answer::plain(414, PAGE_NO), None, false)
        }
        Some(end) if end > MAX_REQUEST_LINE => {
            return reply(conn, &Answer::plain(414, PAGE_NO), None, false)
        }
        _ => {}
    }
    if !conn.head_complete() {
        if conn.buf.len() > MAX_HEAD {
            return reply(conn, &Answer::plain(431, PAGE_NO), None, false);
        }
        return Step::Wait;
    }
    let head_len = conn
        .buf
        .windows(4)
        .position(|w| w == b"\r\n\r\n")
        .unwrap_or(0);
    if head_len > MAX_HEAD {
        return reply(conn, &Answer::plain(431, PAGE_NO), None, false);
    }
    let Some(line) = line_end
        .and_then(|e| conn.buf.get(..e))
        .and_then(|l| std::str::from_utf8(l).ok())
    else {
        return reply(conn, &Answer::plain(400, PAGE_NO), None, false);
    };
    let (answer, event, close) = core.handle(line, conn.local);
    reply(conn, &answer, event, close)
}

fn reply(conn: &mut Conn, answer: &Answer, event: Option<AuthEvent>, close: bool) -> Step {
    let reason = match answer.status {
        200 => "OK",
        302 => "Found",
        400 => "Bad Request",
        404 => "Not Found",
        405 => "Method Not Allowed",
        414 => "URI Too Long",
        431 => "Request Header Fields Too Large",
        _ => "Error",
    };
    let mut head = format!("HTTP/1.1 {} {reason}\r\n", answer.status);
    if let Some(l) = &answer.location {
        head.push_str(&format!("Location: {l}\r\n"));
    }
    head.push_str(&format!(
        "Content-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\n\
         Referrer-Policy: no-referrer\r\nX-Content-Type-Options: nosniff\r\nConnection: close\r\n\r\n",
        answer.body.len()
    ));
    // The answers are tiny: a short blocking write, then the connection is closed.
    let _ = conn.stream.set_nonblocking(false);
    let _ = conn
        .stream
        .set_write_timeout(Some(Duration::from_millis(200)));
    let _ = conn.stream.write_all(head.as_bytes());
    let _ = conn.stream.write_all(answer.body.as_bytes());
    let _ = conn.stream.flush();
    let _ = conn.stream.shutdown(std::net::Shutdown::Both);
    match (close, event) {
        (true, e) => Step::Close(e),
        (false, Some(e)) => Step::Emit(e),
        (false, None) => Step::Drop,
    }
}
