//! The HTTP client for Lichess: one base fixed at construction, paths instead of URLs, no proxy,
//! no redirects, bounded bodies, and errors that never carry a URL, a header or a body.

use std::io;
use std::sync::atomic::AtomicBool;
use std::sync::Arc;
use std::time::Duration;

use ureq::unversioned::resolver::DefaultResolver;
use ureq::unversioned::transport::{
    Buffers, ConnectionDetails, Connector, DefaultConnector, NextTimeout, Transport,
};

use super::ndjson::NdjsonReader;
use super::LichessTimings;
use crate::texts;

/// A one-shot response body is read up to this many bytes.
pub const MAX_BODY_BYTES: u64 = 256 * 1024;

/// The project's public address, named in the `User-Agent` (the API requires one). It is the
/// repository the Makefile names, not a person.
const REPO_URL: &str = match option_env!("PAPERCHESS_REPO_URL") {
    Some(url) => url,
    None => "https://github.com/timosur/paperchess",
};

/// `Paperchess/<version> (<repository URL>)`.
pub fn user_agent() -> String {
    format!("Paperchess/{} ({})", env!("CARGO_PKG_VERSION"), REPO_URL)
}

// ---- errors ----

/// Why a request failed, as a class. The `Display` text is what the user may read: it holds no
/// URL, header, body or token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NetError {
    /// The base URL or a path is not acceptable (a bug or a hostile setting, never user input).
    BadRequest,
    /// No connection, or the name did not resolve.
    Unreachable,
    /// The TLS handshake failed because the tablet's date is outside the certificate's dates.
    ClockWrong,
    /// The TLS handshake failed for another reason.
    Tls,
    /// A `3xx`. The `Location` is never followed or kept.
    Redirect,
    /// An HTTP status that is not a success (`429` is [`NetError::RateLimited`]).
    Status(u16),
    /// `429`, with the `Retry-After` seconds when Lichess sent them.
    RateLimited { retry_after_secs: Option<u64> },
    /// A body or a stream line over its limit.
    TooLarge,
    /// A read or the whole request took too long.
    Timeout,
    /// A stream delivered no byte for the idle limit.
    Idle,
    /// Ten bad lines in a row.
    Malformed,
    /// The caller's `stop` flag ended the stream.
    Cancelled,
    /// Another I/O error or a protocol error.
    Io,
}

impl std::fmt::Display for NetError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            NetError::ClockWrong => texts::LICHESS_CLOCK_WRONG,
            _ => texts::LICHESS_UNREACHABLE,
        })
    }
}

impl std::error::Error for NetError {}

impl NetError {
    /// The error class of a rustls error: a certificate that is not yet valid or has expired means
    /// the tablet's clock is wrong (the dates of the certificate are right, the tablet's are not).
    pub fn from_rustls(e: &rustls::Error) -> NetError {
        use rustls::{CertificateError as C, Error as E};
        match e {
            E::InvalidCertificate(
                C::NotValidYet
                | C::Expired
                | C::NotValidYetContext { .. }
                | C::ExpiredContext { .. },
            ) => NetError::ClockWrong,
            _ => NetError::Tls,
        }
    }

    fn from_io(e: &io::Error) -> NetError {
        if let Some(inner) = e.get_ref() {
            if let Some(u) = inner.downcast_ref::<ureq::Error>() {
                return NetError::from_ureq(u);
            }
            if let Some(r) = inner.downcast_ref::<rustls::Error>() {
                return NetError::from_rustls(r);
            }
        }
        match e.kind() {
            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => NetError::Timeout,
            io::ErrorKind::ConnectionRefused
            | io::ErrorKind::ConnectionReset
            | io::ErrorKind::ConnectionAborted
            | io::ErrorKind::NotConnected
            | io::ErrorKind::AddrNotAvailable => NetError::Unreachable,
            _ => NetError::Io,
        }
    }

    /// The class of an error from `ureq`.
    pub fn from_ureq(e: &ureq::Error) -> NetError {
        use ureq::Error as U;
        match e {
            U::Rustls(r) => NetError::from_rustls(r),
            U::Timeout(_) => NetError::Timeout,
            U::Io(io) => NetError::from_io(io),
            U::TooManyRedirects | U::RedirectFailed => NetError::Redirect,
            U::BodyExceedsLimit(_) | U::LargeResponseHeader(..) => NetError::TooLarge,
            U::HostNotFound | U::ConnectionFailed => NetError::Unreachable,
            U::Tls(_) | U::Pem(_) => NetError::Tls,
            U::BadUri(_) | U::InvalidProxyUrl | U::Http(_) => NetError::BadRequest,
            _ => NetError::Io,
        }
    }

    /// The class of an I/O error read from a stream body.
    pub fn from_stream_io(e: &io::Error) -> NetError {
        NetError::from_io(e)
    }

    /// The error for a status that is not a success.
    pub fn from_status(status: u16, retry_after_secs: Option<u64>) -> NetError {
        match status {
            429 => NetError::RateLimited { retry_after_secs },
            300..=399 => NetError::Redirect,
            s => NetError::Status(s),
        }
    }
}

// ---- the token ----

/// An access token. `Debug` hides it and there is no `Display`, so it cannot reach a log or an
/// error text by accident. It is checked against the format Lichess documents before use.
#[derive(Clone, PartialEq, Eq)]
pub struct Token(String);

impl Token {
    /// `^[A-Za-z0-9_]{1,1024}$`.
    pub fn new(s: &str) -> Option<Token> {
        let ok = !s.is_empty()
            && s.len() <= 1024
            && s.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        ok.then(|| Token(s.to_string()))
    }

    /// The text of the token, for the token file only.
    pub fn expose(&self) -> &str {
        &self.0
    }

    fn header(&self) -> String {
        format!("Bearer {}", self.0)
    }
}

impl std::fmt::Debug for Token {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Token(<redacted>)")
    }
}

// ---- the base and the paths ----

/// The one place requests go: `https://<host>`, or `http://127.0.0.1:<port>` for the tests.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    origin: String,
    loopback: bool,
}

impl Base {
    /// Parse a base. Anything with a path, query, user info, a name other than plain host
    /// characters, or plain `http` to something other than `127.0.0.1:<port>` is refused.
    pub fn parse(url: &str) -> Result<Base, NetError> {
        if let Some(port) = url.strip_prefix("http://127.0.0.1:") {
            let ok = (1..=5).contains(&port.len())
                && port.bytes().all(|b| b.is_ascii_digit())
                && port.parse::<u16>().is_ok_and(|p| p != 0);
            return if ok {
                Ok(Base {
                    origin: url.to_string(),
                    loopback: true,
                })
            } else {
                Err(NetError::BadRequest)
            };
        }
        if let Some(host) = url.strip_prefix("https://") {
            let ok = !host.is_empty()
                && host.len() <= 253
                && host.bytes().all(|b| {
                    b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'.' || b == b'-'
                })
                && !host.starts_with(['.', '-'])
                && !host.ends_with(['.', '-']);
            if ok {
                return Ok(Base {
                    origin: url.to_string(),
                    loopback: false,
                });
            }
        }
        Err(NetError::BadRequest)
    }

    pub fn is_loopback(&self) -> bool {
        self.loopback
    }

    /// The base as text (`https://lichess.org`), for the authorize URL.
    pub fn origin(&self) -> &str {
        &self.origin
    }
}

/// A path on the base, with its query: `/api/stream/event`, `/api/puzzle/next?difficulty=normal`.
/// It is how the client makes it impossible to name another host: there is no function that
/// takes a URL.
///
/// ```compile_fail
/// let base = paperchess::lichess::client::Base::parse("https://lichess.org").unwrap();
/// let client = paperchess::lichess::client::Client::new(base, Default::default());
/// // a string is not a path: this does not compile
/// let _ = client.get("https://evil.example/", None);
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApiPath(String);

impl ApiPath {
    /// A path must start with a single `/`, hold no space, control character, backslash, `@`,
    /// `#`, and no `//` before the query.
    pub fn new(path: &str) -> Result<ApiPath, NetError> {
        let before_query = path.split('?').next().unwrap_or("");
        let ok = path.starts_with('/')
            && !path.starts_with("//")
            && path.len() <= 2048
            && !before_query.contains("//")
            && path
                .bytes()
                .all(|b| b.is_ascii_graphic() && !matches!(b, b'\\' | b'@' | b'#'));
        ok.then(|| ApiPath(path.to_string()))
            .ok_or(NetError::BadRequest)
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

/// Percent-encode a form value (RFC 3986 unreserved characters stay).
pub fn form_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for b in s.bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'.' | b'_' | b'~') {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

fn form_body(pairs: &[(&str, &str)]) -> String {
    pairs
        .iter()
        .map(|(k, v)| format!("{}={}", form_encode(k), form_encode(v)))
        .collect::<Vec<_>>()
        .join("&")
}

// ---- the client ----

/// What a one-shot request returned: any status that is not a redirect, with a bounded body.
#[derive(Clone, PartialEq, Eq)]
pub struct Reply {
    pub status: u16,
    pub retry_after_secs: Option<u64>,
    pub body: Vec<u8>,
}

// The body is not shown: the answer of `/api/token` holds the token.
impl std::fmt::Debug for Reply {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reply")
            .field("status", &self.status)
            .field("retry_after_secs", &self.retry_after_secs)
            .field("body", &format_args!("<{} bytes>", self.body.len()))
            .finish()
    }
}

impl Reply {
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The reply when it is a success; else the error class of its status. The body is dropped.
    pub fn success(self) -> Result<Reply, NetError> {
        if self.is_success() {
            Ok(self)
        } else {
            Err(NetError::from_status(self.status, self.retry_after_secs))
        }
    }
}

enum Method {
    Get,
    Post,
    Delete,
}

pub struct Client {
    base: Base,
    one_shot: ureq::Agent,
    streaming: ureq::Agent,
    timings: LichessTimings,
}

impl std::fmt::Debug for Client {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Client")
            .field("base", &self.base)
            .finish_non_exhaustive()
    }
}

fn agent(
    base: &Base,
    per_read: Option<Duration>,
    global: Option<Duration>,
    slice: Option<Duration>,
) -> ureq::Agent {
    // rustls deprecates this provider only because `ring` has no post-quantum key exchange; Lichess
    // needs none, and `aws-lc-rs` (which has it) needs a C build per target.
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = ureq::tls::TlsConfig::builder()
        .provider(ureq::tls::TlsProvider::Rustls)
        .root_certs(ureq::tls::RootCerts::WebPki)
        .unversioned_rustls_crypto_provider(provider)
        .build();
    let config = ureq::Agent::config_builder()
        .proxy(None)
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .https_only(!base.is_loopback())
        .tls_config(tls)
        .user_agent(user_agent())
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_per_read(per_read)
        .timeout_global(global)
        .build();
    match slice {
        None => {
            ureq::Agent::with_parts(config, DefaultConnector::new(), DefaultResolver::default())
        }
        Some(read) => ureq::Agent::with_parts(
            config,
            DefaultConnector::new().chain(Slice { read }),
            DefaultResolver::default(),
        ),
    }
}

// ---- short reads once the body has begun ----

/// `timeout_per_read` of ureq 3.6.1 applies to every transport read of a call: the TLS handshake,
/// the response headers and the body alike. A stream must wake up every `read_timeout` (500 ms) to
/// look at its `stop` flag, but opening one on slow Wi-Fi needs far more than that. So the agent of
/// the streams has the long per-read timeout (`open_timeout`), and this layer, on top of the TLS
/// one, passes the short one down to the transport from the first byte of the response on.
#[derive(Debug)]
struct Slice {
    read: Duration,
}

impl Connector<Box<dyn Transport>> for Slice {
    type Out = SliceTransport;

    fn connect(
        &self,
        _details: &ConnectionDetails,
        chained: Option<Box<dyn Transport>>,
    ) -> Result<Option<SliceTransport>, ureq::Error> {
        Ok(chained.map(|inner| SliceTransport {
            inner,
            read: self.read,
            answered: false,
        }))
    }
}

#[derive(Debug)]
struct SliceTransport {
    inner: Box<dyn Transport>,
    read: Duration,
    /// A byte of the response of the current request has arrived.
    answered: bool,
}

impl Transport for SliceTransport {
    fn buffers(&mut self) -> &mut dyn Buffers {
        self.inner.buffers()
    }

    fn transmit_output(&mut self, amount: usize, timeout: NextTimeout) -> Result<(), ureq::Error> {
        // A new request on a pooled connection waits for its headers again.
        self.answered = false;
        self.inner.transmit_output(amount, timeout)
    }

    fn await_input(&mut self, mut timeout: NextTimeout) -> Result<bool, ureq::Error> {
        if self.answered {
            timeout.per_read = Some(self.read.into());
        }
        let progress = self.inner.await_input(timeout)?;
        self.answered |= progress;
        Ok(progress)
    }

    fn is_open(&mut self) -> bool {
        self.inner.is_open()
    }

    fn is_tls(&self) -> bool {
        self.inner.is_tls()
    }
}

impl Client {
    pub fn new(base: Base, timings: LichessTimings) -> Client {
        let one_shot = agent(&base, None, Some(timings.request_timeout), None);
        let streaming = agent(
            &base,
            Some(timings.open_timeout),
            None,
            Some(timings.read_timeout),
        );
        Client {
            base,
            one_shot,
            streaming,
            timings,
        }
    }

    pub fn base(&self) -> &Base {
        &self.base
    }

    pub fn timings(&self) -> &LichessTimings {
        &self.timings
    }

    /// `GET path`, the body read up to [`MAX_BODY_BYTES`].
    pub fn get(&self, path: &ApiPath, token: Option<&Token>) -> Result<Reply, NetError> {
        let (resp, status, retry) =
            self.send(&self.one_shot, Method::Get, path, token, None, None)?;
        read_reply(resp, status, retry)
    }

    /// `GET path` that gives up after `limit` for the whole request, whatever the one-shot
    /// timeout is.
    pub fn get_within(
        &self,
        path: &ApiPath,
        token: Option<&Token>,
        limit: Duration,
    ) -> Result<Reply, NetError> {
        let (resp, status, retry) =
            self.send(&self.one_shot, Method::Get, path, token, None, Some(limit))?;
        read_reply(resp, status, retry)
    }

    /// `DELETE path` (revoking the token), the reply body read up to [`MAX_BODY_BYTES`].
    pub fn delete(&self, path: &ApiPath, token: Option<&Token>) -> Result<Reply, NetError> {
        let (resp, status, retry) =
            self.send(&self.one_shot, Method::Delete, path, token, None, None)?;
        read_reply(resp, status, retry)
    }

    /// `POST path` with a form body, the reply body read up to [`MAX_BODY_BYTES`].
    pub fn post_form(
        &self,
        path: &ApiPath,
        form: &[(&str, &str)],
        token: Option<&Token>,
    ) -> Result<Reply, NetError> {
        let body = form_body(form);
        let (resp, status, retry) =
            self.send(&self.one_shot, Method::Post, path, token, Some(body), None)?;
        read_reply(resp, status, retry)
    }

    /// Open a stream (`GET`, or `POST` with a form) and read it as NDJSON. A status other than
    /// `200` is an error and the connection is closed. The reader returns each read timeout
    /// (`timings.read_timeout`) so that `stop` is looked at; setting `stop` ends the stream within
    /// that time and drops the connection.
    pub fn stream(
        &self,
        path: &ApiPath,
        form: Option<&[(&str, &str)]>,
        token: Option<&Token>,
        stop: Arc<AtomicBool>,
        idle_limit: Option<Duration>,
    ) -> Result<NdjsonReader<ureq::BodyReader<'static>>, NetError> {
        let method = if form.is_some() {
            Method::Post
        } else {
            Method::Get
        };
        let (resp, status, retry) = self.send(
            &self.streaming,
            method,
            path,
            token,
            form.map(form_body),
            None,
        )?;
        if status != 200 {
            return Err(NetError::from_status(status, retry));
        }
        let (_, body) = resp.into_parts();
        Ok(NdjsonReader::new(body.into_reader(), stop, idle_limit))
    }

    fn send(
        &self,
        agent: &ureq::Agent,
        method: Method,
        path: &ApiPath,
        token: Option<&Token>,
        form: Option<String>,
        limit: Option<Duration>,
    ) -> Result<(ureq::http::Response<ureq::Body>, u16, Option<u64>), NetError> {
        let url = format!("{}{}", self.base.origin(), path.as_str());
        let result = match method {
            Method::Get => {
                let mut req = agent.get(&url);
                if let Some(t) = token {
                    req = req.header("Authorization", t.header());
                }
                match limit {
                    Some(d) => req.config().timeout_global(Some(d)).build().call(),
                    None => req.call(),
                }
            }
            Method::Delete => {
                let mut req = agent.delete(&url);
                if let Some(t) = token {
                    req = req.header("Authorization", t.header());
                }
                req.call()
            }
            Method::Post => {
                let mut req = agent.post(&url);
                if let Some(t) = token {
                    req = req.header("Authorization", t.header());
                }
                match form {
                    Some(body) => req
                        .content_type("application/x-www-form-urlencoded")
                        .send(body),
                    None => req.send_empty(),
                }
            }
        };
        let resp = result.map_err(|e| NetError::from_ureq(&e))?;
        let status = resp.status().as_u16();
        if (300..400).contains(&status) {
            return Err(NetError::Redirect);
        }
        let retry = resp
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse::<u64>().ok());
        Ok((resp, status, retry))
    }
}

fn read_reply(
    mut resp: ureq::http::Response<ureq::Body>,
    status: u16,
    retry_after_secs: Option<u64>,
) -> Result<Reply, NetError> {
    let body = resp
        .body_mut()
        .with_config()
        .limit(MAX_BODY_BYTES)
        .read_to_vec()
        .map_err(|e| NetError::from_ureq(&e))?;
    Ok(Reply {
        status,
        retry_after_secs,
        body,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustls::{CertificateError, Error as RE};

    #[test]
    fn a_certificate_outside_its_dates_means_the_clock_is_wrong() {
        for c in [CertificateError::Expired, CertificateError::NotValidYet] {
            assert_eq!(
                NetError::from_rustls(&RE::InvalidCertificate(c)),
                NetError::ClockWrong
            );
        }
        assert_eq!(
            NetError::from_rustls(&RE::InvalidCertificate(CertificateError::UnknownIssuer)),
            NetError::Tls
        );
        assert_eq!(
            NetError::ClockWrong.to_string(),
            "The tablet's date or time looks wrong. Lichess cannot be reached."
        );
    }

    #[test]
    fn the_clock_error_is_found_inside_ureq_and_io_errors() {
        let tls = RE::InvalidCertificate(CertificateError::Expired);
        assert_eq!(
            NetError::from_ureq(&ureq::Error::Rustls(tls.clone())),
            NetError::ClockWrong
        );
        let wrapped = io::Error::other(tls);
        assert_eq!(NetError::from_stream_io(&wrapped), NetError::ClockWrong);
        let wrapped = io::Error::other(ureq::Error::Rustls(RE::InvalidCertificate(
            CertificateError::NotValidYet,
        )));
        assert_eq!(NetError::from_stream_io(&wrapped), NetError::ClockWrong);
    }

    #[test]
    fn timeouts_are_recognised_by_downcasting() {
        let e = io::Error::other(ureq::Error::Timeout(ureq::Timeout::PerRead));
        assert_eq!(NetError::from_stream_io(&e), NetError::Timeout);
        let e = io::Error::from(io::ErrorKind::TimedOut);
        assert_eq!(NetError::from_stream_io(&e), NetError::Timeout);
    }

    #[test]
    fn statuses_map_to_classes() {
        assert_eq!(
            NetError::from_status(429, Some(180)),
            NetError::RateLimited {
                retry_after_secs: Some(180)
            }
        );
        assert_eq!(NetError::from_status(302, None), NetError::Redirect);
        assert_eq!(NetError::from_status(401, None), NetError::Status(401));
    }

    #[test]
    fn display_never_holds_a_token_or_url() {
        for e in [
            NetError::Unreachable,
            NetError::Redirect,
            NetError::Status(500),
            NetError::Io,
        ] {
            assert_eq!(e.to_string(), "Could not reach Lichess.");
        }
    }

    #[test]
    fn the_token_is_redacted_and_checked() {
        let t = Token::new("lip_abc123").expect("valid");
        assert_eq!(format!("{t:?}"), "Token(<redacted>)");
        assert!(!format!("{t:#?}").contains("abc123"));
        for bad in ["", "a b", "a\nb", "tok\u{e9}n", &"a".repeat(1025)] {
            assert!(Token::new(bad).is_none(), "{bad:?}");
        }
        assert!(Token::new(&"a".repeat(1024)).is_some());
    }

    #[test]
    fn a_base_is_https_or_the_loopback_ip() {
        assert!(Base::parse("https://lichess.org").is_ok());
        assert!(Base::parse("http://127.0.0.1:8080").is_ok_and(|b| b.is_loopback()));
        for bad in [
            "http://lichess.org",
            "http://localhost:8080",
            "http://10.0.0.5:8080",
            "http://127.0.0.1.evil.example",
            "https://lichess.org/path",
            "https://user@lichess.org",
            "https://lichess.org:443@evil.example",
            "https://",
            "ftp://lichess.org",
            "lichess.org",
        ] {
            assert!(Base::parse(bad).is_err(), "{bad}");
        }
    }

    #[test]
    fn paths_cannot_name_another_host() {
        assert!(ApiPath::new("/api/stream/event").is_ok());
        assert!(ApiPath::new("/api/puzzle/next?difficulty=normal").is_ok());
        for bad in [
            "https://evil.example/",
            "//evil.example/x",
            "api/x",
            "/a b",
            "/a\\b",
            "/x@evil",
            "/a//b",
            "",
            "/a\r\nHost: evil",
        ] {
            assert!(ApiPath::new(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn form_values_are_percent_encoded() {
        assert_eq!(form_encode("a b&c=d~"), "a%20b%26c%3Dd~");
        assert_eq!(
            form_body(&[("time", "10"), ("rated", "false")]),
            "time=10&rated=false"
        );
    }

    #[test]
    fn the_user_agent_names_the_app_and_the_repository() {
        let ua = user_agent();
        assert!(ua.starts_with("Paperchess/"), "{ua}");
        assert!(ua.contains("(http"), "{ua}");
    }
}
