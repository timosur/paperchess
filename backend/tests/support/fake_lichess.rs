//! A local fake Lichess for the tests (design decision 17, task 1.3). Standard library only.
//!
//! A `TcpListener` on `127.0.0.1:0`, one thread per connection, HTTP/1.1 with `Connection: close`
//! and chunked bodies. A test scripts routes ([`FakeLichess::on`], [`FakeLichess::on_seq`],
//! [`FakeLichess::on_fn`]), reads the request log ([`FakeLichess::requests`]), and sees when the
//! client closed a stream ([`Request::closed_by_client`]). Built in: a `/oauth` page that returns
//! `redirect_uri` and `state` and remembers the PKCE challenge, and a `/api/token` that checks
//! PKCE (`S256`) and the `redirect_uri`.
//!
//! Use it from a test crate with `#[path = "support/fake_lichess.rs"] mod fake_lichess;`.

#![allow(dead_code)]

use std::collections::HashMap;
use std::io::{ErrorKind, Read, Write};
use std::net::{Shutdown, TcpListener, TcpStream};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

// ---- what a test scripts ----

/// One step of a streamed (chunked) body.
#[derive(Debug, Clone)]
pub enum Step {
    /// `text` and a newline, as one chunk.
    Line(String),
    /// An empty line (Lichess's keepalive).
    Keepalive,
    /// These bytes, as one chunk, with no newline added.
    Chunk(Vec<u8>),
    /// Wait. A client that closes meanwhile ends the stream.
    Pause(Duration),
    /// Wait until the client has closed its (first) connection for this path, up to 10 s: a
    /// trigger that does not depend on how long the test takes.
    AfterClose(String),
    /// Send these bytes (the start of a line), then drop the connection without ending the body.
    DropMidLine(String),
}

#[derive(Clone)]
enum Body {
    Bytes(Vec<u8>),
    Stream {
        steps: Vec<Step>,
        hold_open: bool,
    },
    /// `count` chunks made on the fly (a flood that cannot be held in memory).
    Generated {
        count: usize,
        make: Arc<dyn Fn(usize) -> Vec<u8> + Send + Sync>,
    },
}

/// A scripted answer.
#[derive(Clone)]
pub struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Body,
    /// Wait this long before the status line (a slow server).
    head_delay: Duration,
}

impl Reply {
    pub fn status(status: u16) -> Reply {
        Reply {
            status,
            headers: Vec::new(),
            body: Body::Bytes(Vec::new()),
            head_delay: Duration::ZERO,
        }
    }

    /// `200` with a JSON body.
    pub fn json(body: &str) -> Reply {
        Reply::status(200)
            .header("Content-Type", "application/json")
            .body(body.as_bytes().to_vec())
    }

    /// `302` to `location`.
    pub fn redirect(location: &str) -> Reply {
        Reply::status(302).header("Location", location)
    }

    /// `429` with `Retry-After`.
    pub fn too_many(retry_after_secs: u64) -> Reply {
        Reply::status(429).header("Retry-After", &retry_after_secs.to_string())
    }

    /// `200`, `application/x-ndjson`, chunked, the steps in order, then the end of the body.
    pub fn stream(steps: Vec<Step>) -> Reply {
        Reply {
            status: 200,
            headers: vec![("Content-Type".into(), "application/x-ndjson".into())],
            body: Body::Stream {
                steps,
                hold_open: false,
            },
            head_delay: Duration::ZERO,
        }
    }

    /// A stream of lines, one per step, with no delay.
    pub fn lines(lines: &[&str]) -> Reply {
        Reply::stream(lines.iter().map(|l| Step::Line((*l).to_string())).collect())
    }

    /// `200`, chunked, `count` chunks, chunk `i` being `make(i)` (a whole line, newline included).
    pub fn generated(
        count: usize,
        make: impl Fn(usize) -> Vec<u8> + Send + Sync + 'static,
    ) -> Reply {
        Reply {
            status: 200,
            headers: vec![("Content-Type".into(), "application/x-ndjson".into())],
            body: Body::Generated {
                count,
                make: Arc::new(make),
            },
            head_delay: Duration::ZERO,
        }
    }

    /// The status line comes after `d`.
    pub fn delay_head(mut self, d: Duration) -> Reply {
        self.head_delay = d;
        self
    }

    pub fn header(mut self, name: &str, value: &str) -> Reply {
        self.headers.push((name.into(), value.into()));
        self
    }

    pub fn body(mut self, bytes: Vec<u8>) -> Reply {
        self.body = Body::Bytes(bytes);
        self
    }

    /// After its steps a stream stays open, silent, until the client closes it (or 30 s).
    pub fn hold_open(mut self) -> Reply {
        if let Body::Stream { hold_open, .. } = &mut self.body {
            *hold_open = true;
        }
        self
    }
}

// ---- what a test reads ----

/// A request as the fake saw it.
#[derive(Debug, Clone)]
pub struct Request {
    pub id: u64,
    pub method: String,
    pub path: String,
    pub query: String,
    /// Header names in lower case.
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    pub received: Instant,
    /// When the client closed the connection while the fake was still streaming or holding it.
    pub closed_by_client: Option<Instant>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        let name = name.to_ascii_lowercase();
        self.headers
            .iter()
            .find(|(k, _)| *k == name)
            .map(|(_, v)| v.as_str())
    }

    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }

    /// The decoded value of a query or form parameter.
    pub fn param(&self, name: &str) -> Option<String> {
        param(&self.query, name).or_else(|| param(&self.body_text(), name))
    }
}

type Handler = Box<dyn Fn(&Request) -> Reply + Send + Sync>;

struct State {
    routes: Mutex<HashMap<(String, String), Handler>>,
    log: Mutex<Vec<Request>>,
    /// PKCE: code -> (code_challenge, redirect_uri).
    codes: Mutex<HashMap<String, (String, String)>>,
    next_code: AtomicU64,
    next_id: AtomicU64,
    stop: AtomicBool,
}

pub struct FakeLichess {
    addr: std::net::SocketAddr,
    state: Arc<State>,
    accept: Option<JoinHandle<()>>,
}

impl FakeLichess {
    pub fn start() -> FakeLichess {
        let listener = TcpListener::bind("127.0.0.1:0").expect("bind the fake Lichess");
        listener.set_nonblocking(true).expect("nonblocking");
        let addr = listener.local_addr().expect("addr");
        let state = Arc::new(State {
            routes: Mutex::new(HashMap::new()),
            log: Mutex::new(Vec::new()),
            codes: Mutex::new(HashMap::new()),
            next_code: AtomicU64::new(1),
            next_id: AtomicU64::new(1),
            stop: AtomicBool::new(false),
        });
        let st = state.clone();
        let accept = thread::spawn(move || {
            while !st.stop.load(Ordering::Relaxed) {
                match listener.accept() {
                    Ok((stream, _)) => {
                        let st = st.clone();
                        thread::spawn(move || {
                            let _ = handle(stream, &st);
                        });
                    }
                    Err(e) if e.kind() == ErrorKind::WouldBlock => {
                        thread::sleep(Duration::from_millis(5));
                    }
                    Err(_) => break,
                }
            }
        });
        FakeLichess {
            addr,
            state,
            accept: Some(accept),
        }
    }

    /// `http://127.0.0.1:<port>`, the base the client is given.
    pub fn url(&self) -> String {
        format!("http://127.0.0.1:{}", self.addr.port())
    }

    pub fn port(&self) -> u16 {
        self.addr.port()
    }

    /// Answer `method path` (the path without its query) always with `reply`.
    pub fn on(&self, method: &str, path: &str, reply: Reply) {
        self.on_fn(method, path, move |_| reply.clone());
    }

    /// Answer the first request with the first reply, and so on; the last reply repeats.
    pub fn on_seq(&self, method: &str, path: &str, replies: Vec<Reply>) {
        let n = AtomicU64::new(0);
        self.on_fn(method, path, move |_| {
            let i = n.fetch_add(1, Ordering::Relaxed) as usize;
            replies
                .get(i)
                .or(replies.last())
                .cloned()
                .unwrap_or_else(|| Reply::status(500))
        });
    }

    /// Answer with what `f` makes of the request.
    pub fn on_fn(
        &self,
        method: &str,
        path: &str,
        f: impl Fn(&Request) -> Reply + Send + Sync + 'static,
    ) {
        self.state
            .routes
            .lock()
            .expect("routes")
            .insert((method.to_string(), path.to_string()), Box::new(f));
    }

    /// Every request so far, in order.
    pub fn requests(&self) -> Vec<Request> {
        self.state.log.lock().expect("log").clone()
    }

    pub fn requests_for(&self, path: &str) -> Vec<Request> {
        self.requests()
            .into_iter()
            .filter(|r| r.path == path)
            .collect()
    }

    /// The first request for `path`, waiting up to `timeout` for it.
    pub fn wait_for_request(&self, path: &str, timeout: Duration) -> Option<Request> {
        wait_until(timeout, || self.requests_for(path).into_iter().next())
    }

    /// When the client closed the (first) connection for `path`, waiting up to `timeout`.
    pub fn wait_for_close(&self, path: &str, timeout: Duration) -> Option<Instant> {
        wait_until(timeout, || {
            self.requests_for(path)
                .into_iter()
                .find_map(|r| r.closed_by_client)
        })
    }
}

impl Drop for FakeLichess {
    fn drop(&mut self) {
        self.state.stop.store(true, Ordering::Relaxed);
        if let Some(h) = self.accept.take() {
            let _ = h.join();
        }
    }
}

fn wait_until<T>(timeout: Duration, mut f: impl FnMut() -> Option<T>) -> Option<T> {
    let end = Instant::now() + timeout;
    loop {
        if let Some(v) = f() {
            return Some(v);
        }
        if Instant::now() >= end {
            return None;
        }
        thread::sleep(Duration::from_millis(5));
    }
}

// ---- the HTTP side ----

fn handle(mut stream: TcpStream, st: &State) -> std::io::Result<()> {
    stream.set_read_timeout(Some(Duration::from_secs(5)))?;
    let Some(req) = read_request(&mut stream, st)? else {
        return Ok(());
    };
    let id = req.id;
    let reply = route(&req, st);
    let result = write_reply(&mut stream, &reply, st, id);
    let _ = stream.shutdown(Shutdown::Both);
    result
}

fn read_request(stream: &mut TcpStream, st: &State) -> std::io::Result<Option<Request>> {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let head_end = loop {
        if let Some(i) = find(&buf, b"\r\n\r\n") {
            break i;
        }
        if buf.len() > 64 * 1024 {
            return Ok(None);
        }
        let n = match stream.read(&mut chunk) {
            Ok(0) => return Ok(None),
            Ok(n) => n,
            Err(e) if matches!(e.kind(), ErrorKind::WouldBlock | ErrorKind::TimedOut) => {
                return Ok(None)
            }
            Err(e) => return Err(e),
        };
        buf.extend_from_slice(&chunk[..n]);
    };
    let head = String::from_utf8_lossy(&buf[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let request_line = lines.next().unwrap_or("");
    let mut parts = request_line.split(' ');
    let method = parts.next().unwrap_or("").to_string();
    let target = parts.next().unwrap_or("/");
    let (path, query) = target.split_once('?').unwrap_or((target, ""));
    let headers: Vec<(String, String)> = lines
        .filter_map(|l| l.split_once(':'))
        .map(|(k, v)| (k.trim().to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    let length = headers
        .iter()
        .find(|(k, _)| k == "content-length")
        .and_then(|(_, v)| v.parse::<usize>().ok())
        .unwrap_or(0);
    let mut body = buf[head_end + 4..].to_vec();
    while body.len() < length {
        let n = stream.read(&mut chunk)?;
        if n == 0 {
            break;
        }
        body.extend_from_slice(&chunk[..n]);
    }
    body.truncate(length);
    let req = Request {
        id: st.next_id.fetch_add(1, Ordering::Relaxed),
        method,
        path: path.to_string(),
        query: query.to_string(),
        headers,
        body,
        received: Instant::now(),
        closed_by_client: None,
    };
    st.log.lock().expect("log").push(req.clone());
    Ok(Some(req))
}

fn find(hay: &[u8], needle: &[u8]) -> Option<usize> {
    hay.windows(needle.len()).position(|w| w == needle)
}

fn route(req: &Request, st: &State) -> Reply {
    {
        let routes = st.routes.lock().expect("routes");
        if let Some(h) = routes.get(&(req.method.clone(), req.path.clone())) {
            return h(req);
        }
    }
    match (req.method.as_str(), req.path.as_str()) {
        ("GET", "/oauth") => oauth(req, st),
        ("POST", "/api/token") => token(req, st),
        _ => Reply::json("{\"error\":\"not found\"}")
            .header("X-Fake", "unrouted")
            .with_status(404),
    }
}

impl Reply {
    fn with_status(mut self, status: u16) -> Reply {
        self.status = status;
        self
    }
}

fn reason(status: u16) -> &'static str {
    match status {
        200 => "OK",
        204 => "No Content",
        302 => "Found",
        303 => "See Other",
        400 => "Bad Request",
        401 => "Unauthorized",
        403 => "Forbidden",
        404 => "Not Found",
        429 => "Too Many Requests",
        500 => "Internal Server Error",
        503 => "Service Unavailable",
        _ => "Status",
    }
}

fn write_reply(stream: &mut TcpStream, reply: &Reply, st: &State, id: u64) -> std::io::Result<()> {
    if !reply.head_delay.is_zero() {
        std::thread::sleep(reply.head_delay);
    }
    let mut head = format!(
        "HTTP/1.1 {} {}\r\nConnection: close\r\n",
        reply.status,
        reason(reply.status)
    );
    for (k, v) in &reply.headers {
        head.push_str(&format!("{k}: {v}\r\n"));
    }
    match &reply.body {
        Body::Bytes(b) => {
            head.push_str(&format!("Content-Length: {}\r\n\r\n", b.len()));
            stream.write_all(head.as_bytes())?;
            stream.write_all(b)?;
            stream.flush()
        }
        Body::Generated { count, make } => {
            head.push_str("Transfer-Encoding: chunked\r\n\r\n");
            stream.write_all(head.as_bytes())?;
            for i in 0..*count {
                chunk(stream, &make(i))?;
            }
            stream.write_all(b"0\r\n\r\n")?;
            stream.flush()
        }
        Body::Stream { steps, hold_open } => {
            head.push_str("Transfer-Encoding: chunked\r\n\r\n");
            stream.write_all(head.as_bytes())?;
            stream.flush()?;
            for step in steps {
                match step {
                    Step::Line(l) => chunk(stream, format!("{l}\n").as_bytes())?,
                    Step::Keepalive => chunk(stream, b"\n")?,
                    Step::Chunk(b) => chunk(stream, b)?,
                    Step::DropMidLine(partial) => {
                        chunk(stream, partial.as_bytes())?;
                        return Ok(());
                    }
                    Step::AfterClose(path) => {
                        let end = Instant::now() + Duration::from_secs(10);
                        while Instant::now() < end && !st.stop.load(Ordering::Relaxed) {
                            let closed = st
                                .log
                                .lock()
                                .expect("log")
                                .iter()
                                .any(|r| r.path == *path && r.closed_by_client.is_some());
                            if closed || pause(stream, Duration::from_millis(5), st, id) {
                                break;
                            }
                        }
                    }
                    Step::Pause(d) => {
                        if pause(stream, *d, st, id) {
                            return Ok(());
                        }
                    }
                }
            }
            if *hold_open {
                // Silent until the client closes (or a safety limit).
                pause(stream, Duration::from_secs(30), st, id);
                return Ok(());
            }
            stream.write_all(b"0\r\n\r\n")?;
            stream.flush()
        }
    }
}

fn chunk(stream: &mut TcpStream, bytes: &[u8]) -> std::io::Result<()> {
    stream.write_all(format!("{:x}\r\n", bytes.len()).as_bytes())?;
    stream.write_all(bytes)?;
    stream.write_all(b"\r\n")?;
    stream.flush()
}

/// Wait `d`, looking every few ms at whether the client closed. True when it did (the time is
/// logged).
fn pause(stream: &TcpStream, d: Duration, st: &State, id: u64) -> bool {
    let end = Instant::now() + d;
    while Instant::now() < end && !st.stop.load(Ordering::Relaxed) {
        if client_gone(stream) {
            let now = Instant::now();
            if let Some(r) = st.log.lock().expect("log").iter_mut().find(|r| r.id == id) {
                r.closed_by_client = Some(now);
            }
            return true;
        }
        thread::sleep(Duration::from_millis(5));
    }
    false
}

/// A non-blocking peek: `Ok(0)` is the client's FIN, an error other than `WouldBlock` a reset.
fn client_gone(stream: &TcpStream) -> bool {
    if stream.set_nonblocking(true).is_err() {
        return true;
    }
    let mut b = [0u8; 1];
    let gone = match stream.peek(&mut b) {
        Ok(0) => true,
        Ok(_) => false,
        Err(e) => e.kind() != ErrorKind::WouldBlock,
    };
    let _ = stream.set_nonblocking(false);
    gone
}

// ---- /oauth and /api/token ----

fn oauth(req: &Request, st: &State) -> Reply {
    let redirect_uri = req.param("redirect_uri").unwrap_or_default();
    let state = req.param("state").unwrap_or_default();
    let challenge = req.param("code_challenge").unwrap_or_default();
    let code = format!("fakecode{}", st.next_code.fetch_add(1, Ordering::Relaxed));
    st.codes
        .lock()
        .expect("codes")
        .insert(code.clone(), (challenge, redirect_uri.clone()));
    Reply::json(&format!(
        "{{\"redirect_uri\":{},\"state\":{},\"code\":{}}}",
        json_str(&redirect_uri),
        json_str(&state),
        json_str(&code)
    ))
}

fn token(req: &Request, st: &State) -> Reply {
    let bad = |why: &str| {
        Reply::json(&format!(
            "{{\"error\":\"invalid_grant\",\"why\":\"{why}\"}}"
        ))
        .with_status(400)
    };
    if req.param("grant_type").as_deref() != Some("authorization_code") {
        return bad("grant_type");
    }
    let code = req.param("code").unwrap_or_default();
    let Some((challenge, redirect_uri)) = st.codes.lock().expect("codes").remove(&code) else {
        return bad("code");
    };
    if req.param("redirect_uri").as_deref() != Some(redirect_uri.as_str()) {
        return bad("redirect_uri");
    }
    let verifier = req.param("code_verifier").unwrap_or_default();
    if base64url(&sha256(verifier.as_bytes())) != challenge {
        return bad("code_verifier");
    }
    Reply::json("{\"token_type\":\"Bearer\",\"access_token\":\"lip_fake0123456789\",\"expires_in\":31536000}")
}

fn json_str(s: &str) -> String {
    let mut out = String::from("\"");
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// A parameter of a query string or a form body, percent-decoded.
pub fn param(text: &str, name: &str) -> Option<String> {
    text.split('&').find_map(|kv| {
        let (k, v) = kv.split_once('=').unwrap_or((kv, ""));
        (percent_decode(k) == name).then(|| percent_decode(v))
    })
}

pub fn percent_decode(s: &str) -> String {
    let b = s.as_bytes();
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        match b[i] {
            b'+' => out.push(b' '),
            b'%' if i + 2 < b.len() => {
                let hex = std::str::from_utf8(&b[i + 1..i + 3]).unwrap_or("");
                match u8::from_str_radix(hex, 16) {
                    Ok(v) => {
                        out.push(v);
                        i += 2;
                    }
                    Err(_) => out.push(b'%'),
                }
            }
            c => out.push(c),
        }
        i += 1;
    }
    String::from_utf8_lossy(&out).into_owned()
}

// ---- SHA-256 and base64url, by hand (std only) ----

pub fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4,
        0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe,
        0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f,
        0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7,
        0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc,
        0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b,
        0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116,
        0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7,
        0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab,
        0x5be0cd19,
    ];
    let mut msg = data.to_vec();
    msg.push(0x80);
    while msg.len() % 64 != 56 {
        msg.push(0);
    }
    msg.extend_from_slice(&((data.len() as u64) * 8).to_be_bytes());
    for block in msg.chunks(64) {
        let mut w = [0u32; 64];
        for (i, c) in block.chunks(4).enumerate() {
            w[i] = u32::from_be_bytes([c[0], c[1], c[2], c[3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7]
                .wrapping_add(s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [
                t1.wrapping_add(t2),
                v[0],
                v[1],
                v[2],
                v[3].wrapping_add(t1),
                v[4],
                v[5],
                v[6],
            ];
        }
        for i in 0..8 {
            h[i] = h[i].wrapping_add(v[i]);
        }
    }
    let mut out = [0u8; 32];
    for (i, x) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&x.to_be_bytes());
    }
    out
}

/// Base64 with the URL alphabet and no padding (RFC 7636).
pub fn base64url(data: &[u8]) -> String {
    const A: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for c in data.chunks(3) {
        let n = (u32::from(c[0]) << 16)
            | (u32::from(*c.get(1).unwrap_or(&0)) << 8)
            | u32::from(*c.get(2).unwrap_or(&0));
        out.push(A[(n >> 18) as usize & 63] as char);
        out.push(A[(n >> 12) as usize & 63] as char);
        if c.len() > 1 {
            out.push(A[(n >> 6) as usize & 63] as char);
        }
        if c.len() > 2 {
            out.push(A[n as usize & 63] as char);
        }
    }
    out
}
