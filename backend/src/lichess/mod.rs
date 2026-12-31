//! Everything that talks to Lichess. Nothing here runs before the user signs in (the controller
//! creates the network handle then, not at start), and everything that comes back is untrusted:
//! the lines are parsed without panics, which the two lints below enforce for this whole module.
#![deny(clippy::unwrap_used, clippy::indexing_slicing)]

pub mod auth;
pub mod backoff;
pub mod client;
pub mod clock;
pub mod flow;
pub mod gate;
pub mod live;
pub mod marker;
pub mod ndjson;
pub mod net;
pub mod oauth;
pub mod qr;
pub mod seek;
pub mod token;
pub mod wire;

use std::time::Duration;

/// The only host the app talks to.
pub const DEFAULT_URL: &str = "https://lichess.org";

/// The environment variable that points the app to a local fake Lichess (tests only; see
/// [`url_from_override`]).
pub const URL_ENV: &str = "PAPERCHESS_LICHESS_URL";

/// The timings of the network code, in one place so that tests can make them short.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LichessTimings {
    /// How long a stream read waits before it hands control back (to look at the `stop` flag).
    pub read_timeout: Duration,
    /// Opening a stream (TLS handshake, response headers) and each read before the first byte of
    /// the answer: ureq's per-read timeout. Much longer than `read_timeout`, for slow Wi-Fi.
    pub open_timeout: Duration,
    /// A stream that delivers no byte for this long has failed.
    pub idle_limit: Duration,
    /// The first reconnect delay; it doubles up to 16 times this, then stays at 30 s (task 2.x).
    pub backoff_base: Duration,
    /// The whole of a one-shot request.
    pub request_timeout: Duration,
    /// How long the sign-in listener stays open (section 3).
    pub auth_session: Duration,
    /// How long a sign-in connection has to send its request line (section 3).
    pub auth_request_deadline: Duration,
    /// After this long without any request the sign-in screen adds the "not on the same network" hint.
    pub auth_hint_after: Duration,
    /// The deadline check of a lock that reached its limit (`GET /api/account/playing`).
    pub check_timeout: Duration,
}

impl Default for LichessTimings {
    fn default() -> Self {
        LichessTimings {
            read_timeout: Duration::from_millis(500),
            open_timeout: Duration::from_secs(15),
            idle_limit: Duration::from_secs(20),
            backoff_base: Duration::from_secs(1),
            request_timeout: Duration::from_secs(20),
            auth_session: Duration::from_secs(5 * 60),
            auth_request_deadline: Duration::from_secs(2),
            auth_hint_after: Duration::from_secs(60),
            check_timeout: Duration::from_secs(5),
        }
    }
}

/// The base URL for the value of `PAPERCHESS_LICHESS_URL` (`None` when the variable is not set).
/// Only `http://127.0.0.1:<port>` is taken: a base chosen through the environment must never be a
/// host that could receive the token. Anything else is ignored with a log line.
pub fn url_from_override(value: Option<&str>) -> String {
    match value {
        None => DEFAULT_URL.to_string(),
        Some(v) if client::Base::parse(v).is_ok_and(|b| b.is_loopback()) => v.to_string(),
        Some(_) => {
            eprintln!("paperchess: ignoring {URL_ENV}: only http://127.0.0.1:<port> is accepted");
            DEFAULT_URL.to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn override_accepts_only_the_loopback_ip_literal() {
        assert_eq!(url_from_override(None), DEFAULT_URL);
        assert_eq!(
            url_from_override(Some("http://127.0.0.1:8080")),
            "http://127.0.0.1:8080"
        );
        for bad in [
            "http://example.com",
            "http://localhost:8080",
            "http://10.0.0.5:8080",
            "http://127.0.0.1.evil.example",
            "http://127.0.0.1.evil.example:80",
            "http://127.0.0.1:8080/",
            "http://127.0.0.1:8080@evil.example",
            "http://127.0.0.1",
            "http://127.0.0.1:0",
            "http://127.0.0.1:99999",
            "https://127.0.0.1:8080",
            "",
        ] {
            assert_eq!(url_from_override(Some(bad)), DEFAULT_URL, "{bad}");
        }
    }
}
