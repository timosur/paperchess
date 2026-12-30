//! The token: the exchange of the authorization code (`POST /api/token`), the token file and the
//! account name. Nothing here prints the token: it is a [`Token`] (no `Display`, a `Debug` that
//! hides it), errors are our own classes that never hold a response body, and the file is the one
//! place where the text of the token is written.

use std::fs;
use std::io::{self, Read};
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::Path;
use std::time::Duration;

use serde::{Deserialize, Serialize};

use super::client::{ApiPath, Client, NetError, Token};
use super::oauth::CLIENT_ID;
use crate::store;
use crate::texts;

/// The file in the data directory.
pub const FILE: &str = "lichess-token";
/// A token file larger than this is damaged.
pub const MAX_FILE_BYTES: u64 = 4096;
/// `expires_in` is taken as it comes, but never more than this (Lichess gives a year).
const MAX_LIFETIME_SECS: u64 = 2 * 365 * 24 * 3600;
const DEFAULT_LIFETIME_SECS: u64 = 365 * 24 * 3600;

// ---- the file ----

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct FileBody {
    version: u32,
    token: String,
    /// Unix seconds.
    expires: u64,
}

/// A stored token and when it expires (unix seconds).
#[derive(Clone)]
pub struct Stored {
    pub token: Token,
    pub expires: u64,
}

impl std::fmt::Debug for Stored {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Stored")
            .field("expires", &self.expires)
            .finish_non_exhaustive()
    }
}

#[derive(Debug)]
pub enum Loaded {
    /// A valid file (its mode was fixed to `0600` if it had group or other bits).
    SignedIn(Stored),
    /// No file.
    SignedOut,
    /// The file was damaged (too big, not JSON, wrong version, a forbidden character): deleted.
    Damaged,
    /// The file could not be read for a reason that says nothing about its content (an I/O
    /// error, no permission, a newer version, not a regular file): it is kept, and the user is
    /// not signed in for this run.
    Unreadable,
}

/// Write the token file: mode `0600` from creation, through a temporary file, `fsync` and rename.
pub fn save(dir: &Path, token: &Token, expires: u64) -> io::Result<()> {
    let body = FileBody {
        version: 1,
        token: token.expose().to_string(),
        expires,
    };
    let bytes = serde_json::to_vec(&body).map_err(|_| io::Error::other("token file"))?;
    store::write_private(dir, FILE, &bytes, 0o600)
}

/// Delete the token file (no error when it is not there).
pub fn delete(dir: &Path) -> io::Result<()> {
    match fs::remove_file(dir.join(FILE)) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Read the token file strictly. It is untrusted: at most 4 KiB, strict JSON, a token of the
/// documented charset. Wide permissions are repaired (the log says so, without any content).
///
/// A file is deleted only when its content is provably bad (a symbolic link, too big, not JSON,
/// unknown fields, a forbidden character). A failure that says nothing about the content (no
/// descriptors left, an I/O error, no permission, a file of a newer `version`, something that is
/// not a regular file) is [`Loaded::Unreadable`]: the file is kept.
pub fn load(dir: &Path) -> Loaded {
    let path = dir.join(FILE);
    // `O_NOFOLLOW`: a symbolic link in the place of the file is damage, not a token. `O_NONBLOCK`:
    // opening a FIFO there must not wait for a writer.
    let mut file = match fs::OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
        .open(&path)
    {
        Ok(f) => f,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Loaded::SignedOut,
        Err(e) if e.raw_os_error() == Some(libc::ELOOP) => return damaged(dir),
        Err(_) => return unreadable(),
    };
    let Ok(meta) = file.metadata() else {
        return unreadable();
    };
    if !meta.is_file() {
        return unreadable();
    }
    if meta.len() > MAX_FILE_BYTES {
        return damaged(dir);
    }
    let mut bytes = Vec::new();
    if (&mut file)
        .take(MAX_FILE_BYTES + 1)
        .read_to_end(&mut bytes)
        .is_err()
    {
        return unreadable();
    }
    if bytes.len() as u64 > MAX_FILE_BYTES {
        return damaged(dir);
    }
    let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) else {
        return damaged(dir);
    };
    // A newer version of the app wrote it: not ours to judge or delete.
    if value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .is_some_and(|v| v > 1)
    {
        return unreadable();
    }
    let Ok(body) = serde_json::from_value::<FileBody>(value) else {
        return damaged(dir);
    };
    let Some(token) = (body.version == 1)
        .then(|| Token::new(&body.token))
        .flatten()
    else {
        return damaged(dir);
    };
    if meta.permissions().mode() & 0o077 != 0 {
        if file
            .set_permissions(fs::Permissions::from_mode(0o600))
            .is_err()
        {
            return unreadable();
        }
        eprintln!("paperchess: token file permissions fixed");
    }
    Loaded::SignedIn(Stored {
        token,
        expires: body.expires,
    })
}

fn damaged(dir: &Path) -> Loaded {
    let _ = delete(dir);
    eprintln!("paperchess: token file damaged, deleted");
    Loaded::Damaged
}

fn unreadable() -> Loaded {
    eprintln!("paperchess: token file could not be read, kept");
    Loaded::Unreadable
}

/// The token has expired at `now` (unix seconds).
pub fn is_expired(stored: &Stored, now: u64) -> bool {
    stored.expires <= now
}

// ---- the exchange ----

/// Why a sign-in failed after the callback.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignInError {
    /// Lichess did not accept the code, or sent something that is not a token.
    Refused,
    /// No connection, a server error or a rate limit.
    Unreachable,
    /// The tablet's date is wrong (TLS).
    ClockWrong,
    /// The token could not be stored.
    Storage,
}

impl SignInError {
    pub fn text(self) -> &'static str {
        match self {
            SignInError::Refused => texts::SIGNIN_REFUSED,
            SignInError::Unreachable => texts::SIGNIN_UNREACHABLE,
            SignInError::ClockWrong => texts::LICHESS_CLOCK_WRONG,
            SignInError::Storage => texts::SIGNIN_COULD_NOT_START,
        }
    }

    fn of(e: &NetError) -> SignInError {
        match e {
            NetError::ClockWrong => SignInError::ClockWrong,
            NetError::Redirect | NetError::TooLarge | NetError::Malformed => SignInError::Refused,
            NetError::Status(s) if (400..500).contains(s) => SignInError::Refused,
            _ => SignInError::Unreachable,
        }
    }
}

#[derive(Deserialize)]
struct TokenResponse {
    token_type: String,
    access_token: String,
    #[serde(default)]
    expires_in: Option<u64>,
}

/// What `/api/token` gave: a valid token and its lifetime.
pub struct Grant {
    pub token: Token,
    pub expires_in: Option<u64>,
}

/// `POST /api/token`. The answer is validated (`token_type` `Bearer`, the token charset and
/// length); nothing of it is kept in an error.
pub fn exchange(
    client: &Client,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
) -> Result<Grant, SignInError> {
    let path = ApiPath::new("/api/token").map_err(|_| SignInError::Refused)?;
    let reply = client
        .post_form(
            &path,
            &[
                ("grant_type", "authorization_code"),
                ("code", code),
                ("code_verifier", verifier),
                ("redirect_uri", redirect_uri),
                ("client_id", CLIENT_ID),
            ],
            None,
        )
        .and_then(|r| r.success())
        .map_err(|e| SignInError::of(&e))?;
    let parsed: TokenResponse =
        serde_json::from_slice(&reply.body).map_err(|_| SignInError::Refused)?;
    if parsed.token_type != "Bearer" {
        return Err(SignInError::Refused);
    }
    let token = Token::new(&parsed.access_token).ok_or(SignInError::Refused)?;
    Ok(Grant {
        token,
        expires_in: parsed.expires_in,
    })
}

/// The expiry (unix seconds) for a grant received at `now`.
pub fn expiry(grant: &Grant, now: u64) -> u64 {
    let life = grant
        .expires_in
        .unwrap_or(DEFAULT_LIFETIME_SECS)
        .min(MAX_LIFETIME_SECS);
    now.saturating_add(life)
}

// ---- the account ----

#[derive(Deserialize)]
struct Account {
    username: String,
}

/// A user name as Lichess documents it: `[A-Za-z0-9_-]`, 2–30 characters.
pub fn clean_name(name: &str) -> Option<String> {
    let ok = (2..=30).contains(&name.len())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    ok.then(|| name.to_string())
}

/// The name is optional: it may not hold the sign-in up for longer than this.
pub const NAME_TIMEOUT: Duration = Duration::from_secs(5);

/// `GET /api/account`: the name, or `None` for any failure (the token stays valid; the menu
/// shows `Signed in.` and asks again the next time).
pub fn account_name(client: &Client, token: &Token) -> Option<String> {
    let path = ApiPath::new("/api/account").ok()?;
    let reply = client
        .get_within(&path, Some(token), NAME_TIMEOUT)
        .ok()?
        .success()
        .ok()?;
    let account: Account = serde_json::from_slice(&reply.body).ok()?;
    clean_name(&account.username)
}

/// What a finished sign-in leaves.
#[derive(Debug)]
pub struct SignedIn {
    pub token: Token,
    pub expires: u64,
    /// `None` when the name could not be fetched.
    pub name: Option<String>,
}

/// The whole step after a valid callback: exchange the code, write the token file, ask for the
/// name. On an error no token file is written.
pub fn complete(
    client: &Client,
    dir: &Path,
    code: &str,
    verifier: &str,
    redirect_uri: &str,
    now: u64,
) -> Result<SignedIn, SignInError> {
    let grant = exchange(client, code, verifier, redirect_uri)?;
    let expires = expiry(&grant, now);
    save(dir, &grant.token, expires).map_err(|_| SignInError::Storage)?;
    let name = account_name(client, &grant.token);
    Ok(SignedIn {
        token: grant.token,
        expires,
        name,
    })
}

/// The status line for a finished sign-in: `Signed in as Alice` or `Signed in.`.
pub fn signed_in_text(name: Option<&str>) -> String {
    match name {
        Some(n) => texts::signed_in_as(n),
        None => texts::SIGNED_IN.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tmpdir(tag: &str) -> std::path::PathBuf {
        let d = std::env::temp_dir().join(format!("pc-token-{}-{tag}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).expect("dir");
        d
    }

    #[test]
    fn names_are_reduced_to_the_documented_charset() {
        assert_eq!(clean_name("Alice"), Some("Alice".into()));
        assert_eq!(clean_name("a_b-9"), Some("a_b-9".into()));
        for bad in ["", "a", "<b>x</b>", &"x".repeat(31), "al ice", "é1"] {
            assert_eq!(clean_name(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn the_expiry_follows_expires_in_and_is_bounded() {
        let g = |e| Grant {
            token: Token::new("t").expect("token"),
            expires_in: e,
        };
        assert_eq!(expiry(&g(Some(100)), 1000), 1100);
        assert_eq!(expiry(&g(None), 0), DEFAULT_LIFETIME_SECS);
        assert_eq!(expiry(&g(Some(u64::MAX)), u64::MAX - 5), u64::MAX);
        assert_eq!(expiry(&g(Some(u64::MAX)), 0), MAX_LIFETIME_SECS);
    }

    #[test]
    fn errors_map_to_the_texts_without_a_body() {
        assert_eq!(
            SignInError::of(&NetError::Status(400)),
            SignInError::Refused
        );
        assert_eq!(
            SignInError::of(&NetError::Status(500)),
            SignInError::Unreachable
        );
        assert_eq!(
            SignInError::of(&NetError::RateLimited {
                retry_after_secs: None
            }),
            SignInError::Unreachable
        );
        assert_eq!(
            SignInError::of(&NetError::Unreachable),
            SignInError::Unreachable
        );
        assert_eq!(
            SignInError::of(&NetError::ClockWrong),
            SignInError::ClockWrong
        );
        assert_eq!(
            SignInError::Refused.text(),
            "Lichess refused the sign-in. Start again."
        );
        assert_eq!(
            SignInError::Unreachable.text(),
            "Could not reach Lichess. Check the Wi-Fi and try again."
        );
    }

    #[test]
    fn a_stored_token_prints_without_its_text() {
        let d = tmpdir("debug");
        let t = Token::new("lip_SECRET").expect("token");
        save(&d, &t, 5).expect("save");
        let Loaded::SignedIn(s) = load(&d) else {
            panic!("signed in")
        };
        assert!(!format!("{s:?} {:?}", s.token).contains("SECRET"));
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn the_signed_in_text() {
        assert_eq!(signed_in_text(Some("Alice")), "Signed in as Alice");
        assert_eq!(signed_in_text(None), "Signed in.");
    }
}
