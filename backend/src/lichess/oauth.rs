//! OAuth2 with PKCE (RFC 7636) for the sign-in: the verifier, its S256 challenge, the `state` and
//! the `nonce` of the short address, and the authorize URL. The random values come from `ring`.
//! Nothing here prints a secret: `Session`'s `Debug` hides all four.

use ring::digest::{digest, SHA256};
use ring::rand::{SecureRandom, SystemRandom};

use super::client::form_encode;

/// The client id of the app (Lichess takes any unique id for a public client).
pub const CLIENT_ID: &str = "paperchess";
/// The scopes asked for, exactly.
pub const SCOPES: &str = "board:play";

const URL_SAFE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";

/// Base64 with the URL alphabet and no padding (RFC 7636, appendix A).
pub fn base64url(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let b = |i: usize| u32::from(c.get(i).copied().unwrap_or(0));
        let n = (b(0) << 16) | (b(1) << 8) | b(2);
        let mut push = |shift: u32| {
            if let Some(&ch) = URL_SAFE.get(((n >> shift) & 63) as usize) {
                out.push(ch as char);
            }
        };
        push(18);
        push(12);
        if c.len() > 1 {
            push(6);
        }
        if c.len() > 2 {
            push(0);
        }
    }
    out
}

/// `base64url(SHA-256(verifier))`.
pub fn challenge_of(verifier: &str) -> String {
    base64url(digest(&SHA256, verifier.as_bytes()).as_ref())
}

/// `n` random bytes as base64url. `None` if the system's generator fails.
fn random_text(n: usize) -> Option<String> {
    let mut buf = vec![0u8; n];
    SystemRandom::new().fill(&mut buf).ok()?;
    Some(base64url(&buf))
}

/// Equal strings, compared without stopping at the first difference (the length is not secret).
/// `ring::constant_time` is deprecated, so this is the usual fold of the XOR of every byte.
pub fn same_secret(a: &str, b: &str) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let diff = a
        .bytes()
        .zip(b.bytes())
        .fold(0u8, |acc, (x, y)| acc | std::hint::black_box(x ^ y));
    std::hint::black_box(diff) == 0
}

/// One sign-in attempt. The `verifier` never leaves the tablet's memory: it is sent only to
/// `POST /api/token`.
#[derive(Clone)]
pub struct Session {
    verifier: String,
    challenge: String,
    state: String,
    nonce: String,
}

impl Session {
    /// A new session: a 64-byte verifier (86 characters), a 16-byte `state` and a 16-byte `nonce`
    /// (22 characters each). `None` if the system's random generator fails.
    pub fn new() -> Option<Session> {
        let verifier = random_text(64)?;
        Some(Session::from_parts(
            &verifier,
            &random_text(16)?,
            &random_text(16)?,
        ))
    }

    /// A session with chosen values (tests, known vectors).
    pub fn from_parts(verifier: &str, state: &str, nonce: &str) -> Session {
        Session {
            challenge: challenge_of(verifier),
            verifier: verifier.to_string(),
            state: state.to_string(),
            nonce: nonce.to_string(),
        }
    }

    pub fn verifier(&self) -> &str {
        &self.verifier
    }

    pub fn challenge(&self) -> &str {
        &self.challenge
    }

    pub fn state(&self) -> &str {
        &self.state
    }

    pub fn nonce(&self) -> &str {
        &self.nonce
    }

    /// The URL the short address redirects to. `origin` is the base of Lichess
    /// (`https://lichess.org`), `redirect_uri` the pinned `http://<ip>:<port>/callback`.
    pub fn authorize_url(&self, origin: &str, redirect_uri: &str) -> String {
        format!(
            "{origin}/oauth?response_type=code&client_id={CLIENT_ID}&redirect_uri={}\
             &code_challenge_method=S256&code_challenge={}&scope={}&state={}",
            form_encode(redirect_uri),
            self.challenge,
            form_encode(SCOPES),
            self.state
        )
    }
}

impl std::fmt::Debug for Session {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Session(<redacted>)")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_authorize_url_asks_only_for_the_scope_play_needs() {
        let session = Session::new().expect("a session");
        let url = session.authorize_url("https://lichess.org", "http://192.168.1.5:8080/callback");
        let scope = url
            .split('&')
            .find_map(|p| p.strip_prefix("scope="))
            .expect("a scope");
        assert_eq!(scope, "board%3Aplay");
        assert!(!url.contains("puzzle"));
    }

    #[test]
    fn base64url_matches_rfc_4648_vectors_without_padding() {
        for (raw, want) in [
            (&b""[..], ""),
            (b"f", "Zg"),
            (b"fo", "Zm8"),
            (b"foo", "Zm9v"),
            (b"foob", "Zm9vYg"),
            (b"fooba", "Zm9vYmE"),
            (b"foobar", "Zm9vYmFy"),
            (&[0xfb, 0xff, 0xfe], "-__-"),
        ] {
            assert_eq!(base64url(raw), want);
        }
    }

    #[test]
    fn the_s256_pair_of_rfc_7636_appendix_b() {
        let verifier = "dBjftJeZ4CVP-mB92K27uhbUJU1p1r_wW1gFWFOEjXk";
        assert_eq!(
            challenge_of(verifier),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
        assert_eq!(
            Session::from_parts(verifier, "s", "n").challenge(),
            "E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM"
        );
    }

    #[test]
    fn a_new_session_has_the_lengths_and_alphabet_the_design_gives() {
        let a = Session::new().expect("session");
        let b = Session::new().expect("session");
        assert_eq!(a.verifier().len(), 86);
        assert_eq!((a.state().len(), a.nonce().len()), (22, 22));
        assert_eq!(a.challenge().len(), 43);
        for s in [a.verifier(), a.state(), a.nonce(), a.challenge()] {
            assert!(s.bytes().all(|c| URL_SAFE.contains(&c)), "{s}");
        }
        assert_ne!(a.verifier(), b.verifier());
        assert_ne!(a.state(), b.state());
        assert_ne!(a.nonce(), b.nonce());
        assert_ne!(a.state(), a.nonce());
        assert_eq!(a.challenge(), challenge_of(a.verifier()));
    }

    #[test]
    fn the_authorize_url_has_the_exact_parameters_and_scopes() {
        let s = Session::from_parts("v".repeat(43).as_str(), "STATE", "NONCE");
        let url = s.authorize_url("https://lichess.org", "http://192.168.1.23:41234/callback");
        let (base, query) = url.split_once('?').expect("query");
        assert_eq!(base, "https://lichess.org/oauth");
        let params: Vec<(&str, &str)> = query
            .split('&')
            .map(|kv| kv.split_once('=').expect("kv"))
            .collect();
        assert_eq!(
            params,
            vec![
                ("response_type", "code"),
                ("client_id", "paperchess"),
                (
                    "redirect_uri",
                    "http%3A%2F%2F192.168.1.23%3A41234%2Fcallback"
                ),
                ("code_challenge_method", "S256"),
                ("code_challenge", s.challenge()),
                ("scope", "board%3Aplay"),
                ("state", "STATE"),
            ]
        );
    }

    #[test]
    fn secrets_are_compared_in_constant_time_and_never_printed() {
        assert!(same_secret("abc", "abc"));
        assert!(!same_secret("abc", "abd"));
        assert!(!same_secret("abc", "abcd"));
        assert!(!same_secret("", "a"));
        let s = Session::from_parts("VERIFIER_SECRET", "STATE_SECRET", "NONCE_SECRET");
        let shown = format!("{s:?} {s:#?}");
        for secret in [
            "VERIFIER_SECRET",
            "STATE_SECRET",
            "NONCE_SECRET",
            s.challenge(),
        ] {
            assert!(!shown.contains(secret), "{shown}");
        }
    }
}
