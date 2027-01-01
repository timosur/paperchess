//! The account side of the Lichess screens: who is signed in, the sign-in session, sign-out and
//! the expiry. It holds no controller state and prints nothing; the controller feeds it the
//! commands and the network events and shows what [`Flow::menu_state`] and
//! [`Flow::sign_in_state`] say.
//!
//! The token lives in a [`Stored`] (redacting `Debug`) and is written only by `token::save`.

use std::net::IpAddr;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::thread;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use serde_json::{json, Value};

use super::auth::{self, AuthEvent, Listener, Params};
use super::client::{ApiPath, NetError, Token};
use super::gate::RateGate;
use super::net::{Method, Net, NetEvent, Priority, Request, StreamEvent};
use super::oauth::Session;
use super::token::{self, Loaded, SignInError, SignedIn, Stored};
use super::{qr, LichessTimings};
use crate::texts;

/// What the sign-in needs from the outside (the defaults are for the tablet).
#[derive(Debug, Clone)]
pub struct SignInSettings {
    /// Where the listener binds (`0.0.0.0:0`).
    pub bind: String,
    /// The tablet's address; `None` looks for the default route.
    pub lan_ip: Option<IpAddr>,
}

impl Default for SignInSettings {
    fn default() -> Self {
        SignInSettings {
            bind: "0.0.0.0:0".to_string(),
            lan_ip: None,
        }
    }
}

enum Account {
    Out,
    In {
        stored: Stored,
        name: Option<String>,
    },
    /// The token is past its `expires`, or Lichess answered `401`. The file stays.
    Expired,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Phase {
    Waiting,
    Reached,
    Exchanging,
    Failed,
}

struct SignIn {
    id: u64,
    session: Session,
    listener: Option<Listener>,
    stop: Arc<AtomicBool>,
    phase: Phase,
    status: String,
    hint: bool,
    qr: Vec<String>,
    wifi: Option<String>,
}

impl SignIn {
    fn end(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        if let Some(l) = self.listener.take() {
            l.close();
        }
    }

    fn fail(&mut self, text: &str) {
        self.end();
        self.phase = Phase::Failed;
        self.status = text.to_string();
        self.hint = false;
        self.qr.clear();
        self.wifi = None;
    }
}

/// What the controller has to do after an event.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct Reaction {
    /// The state changed: send it.
    pub changed: bool,
    /// Show the Lichess menu (the sign-in ended).
    pub to_menu: bool,
    /// Lichess answered `401`: the streams stop (the controller stops them).
    pub unauthorized: bool,
}

pub struct Flow {
    dir: PathBuf,
    timings: LichessTimings,
    settings: SignInSettings,
    account: Account,
    status: String,
    sign_in: Option<SignIn>,
    next_session: u64,
    sign_out_request: Option<u64>,
    name_request: Option<u64>,
    gate: RateGate,
}

fn now_secs() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

impl Flow {
    /// Read the token file (no request): signed in, signed out, or expired.
    pub fn load(dir: PathBuf, timings: LichessTimings, settings: SignInSettings) -> Flow {
        let (account, status) = match token::load(&dir) {
            Loaded::SignedIn(stored) if token::is_expired(&stored, now_secs()) => {
                (Account::Expired, String::new())
            }
            Loaded::SignedIn(stored) => (Account::In { stored, name: None }, String::new()),
            Loaded::SignedOut | Loaded::Damaged | Loaded::Unreadable => {
                (Account::Out, String::new())
            }
        };
        Flow {
            dir,
            timings,
            settings,
            account,
            status,
            sign_in: None,
            next_session: 1,
            sign_out_request: None,
            name_request: None,
            gate: RateGate::new(),
        }
    }

    pub fn is_signed_in(&self) -> bool {
        matches!(self.account, Account::In { .. })
    }

    /// The token, while signed in.
    pub fn token(&self) -> Option<&Token> {
        match &self.account {
            Account::In { stored, .. } => Some(&stored.token),
            _ => None,
        }
    }

    /// A sign-in screen is open, an exchange or a request is on its way: the network handle
    /// stays until this is false.
    pub fn busy(&self) -> bool {
        self.sign_in
            .as_ref()
            .is_some_and(|s| s.phase != Phase::Failed)
            || self.sign_out_request.is_some()
            || self.name_request.is_some()
    }

    /// The sign-in is past the callback: `Cancel` waits for the exchange.
    pub fn exchanging(&self) -> bool {
        self.sign_in
            .as_ref()
            .is_some_and(|s| s.phase == Phase::Exchanging)
    }

    pub fn sign_in_open(&self) -> bool {
        self.sign_in.is_some()
    }

    /// The sign-in screen shows a failure (`Try again` is offered).
    pub fn sign_in_failed(&self) -> bool {
        self.sign_in
            .as_ref()
            .is_some_and(|s| s.phase == Phase::Failed)
    }

    // ---- the menu ----

    /// The signed-in user's name, once `GET /api/account` has answered.
    pub fn name(&self) -> Option<&str> {
        match &self.account {
            Account::In { name, .. } => name.as_deref(),
            _ => None,
        }
    }

    /// The id of the open name request (tests answer it by hand).
    #[cfg(test)]
    pub fn name_request_id(&self) -> u64 {
        self.name_request.expect("a name request is open")
    }

    /// The token to ask `GET /api/account` with: signed in, no name yet, nothing asked.
    pub fn name_wanted(&self) -> Option<Token> {
        match &self.account {
            Account::In { stored, name: None }
                if self.name_request.is_none() && self.gate.is_open(Instant::now()) =>
            {
                Some(stored.token.clone())
            }
            _ => None,
        }
    }

    pub fn ask_name(&mut self, net: &Net, token: Token) {
        let Ok(path) = ApiPath::new("/api/account") else {
            return;
        };
        self.name_request = net
            .submit(Request {
                priority: Priority::Normal,
                method: Method::Get,
                path,
                token: Some(token),
            })
            .ok();
    }

    /// The Lichess menu was opened: an old result text goes.
    pub fn menu_opened(&mut self) {
        self.status.clear();
    }

    /// `Sign out` is offered: signed in, or the token is no longer valid.
    pub fn can_sign_out(&self) -> bool {
        !matches!(self.account, Account::Out) && self.sign_out_request.is_none()
    }

    pub fn menu_state(&self) -> Value {
        let (account, name, text) = match &self.account {
            Account::Out => ("out", None, texts::LICHESS_MENU_SIGNED_OUT.to_string()),
            Account::In { name, .. } => {
                ("in", name.clone(), token::signed_in_text(name.as_deref()))
            }
            Account::Expired => ("expired", None, texts::TOKEN_INVALID.to_string()),
        };
        let status = self
            .gate
            .text(Instant::now())
            .unwrap_or_else(|| self.status.clone());
        json!({ "account": account, "name": name, "text": text, "status": status })
    }

    // ---- the rate gate, for the seek ----

    /// Lichess answered `429` to a request of the games: no request starts until the gate opens.
    pub fn rate_limited(&mut self, now: Instant, retry_after_secs: Option<u64>) {
        self.gate.on_too_many_requests(now, retry_after_secs);
    }

    /// Requests may start (no `429` wait is running).
    pub fn gate_open(&self, now: Instant) -> bool {
        self.gate.is_open(now)
    }

    /// How long the `429` wait still lasts.
    pub fn gate_remaining(&self, now: Instant) -> Option<std::time::Duration> {
        self.gate.remaining(now)
    }

    /// The text of a running `429` wait.
    pub fn gate_text(&self, now: Instant) -> Option<String> {
        self.gate.text(now)
    }

    // ---- sign-out ----

    /// `Sign out`: the file is deleted first. When that fails nothing else happens (no revoke, the
    /// account stays) and the status asks to try again. Otherwise the revoke request goes when
    /// there is a handle and a token. Returns whether a request is on its way.
    pub fn sign_out(&mut self, net: Option<&Net>) -> bool {
        if token::delete(&self.dir).is_err() {
            eprintln!("paperchess: the token file could not be deleted");
            self.status = texts::COULD_NOT_SIGN_OUT.to_string();
            return false;
        }
        let old = std::mem::replace(&mut self.account, Account::Out);
        self.name_request = None;
        let Account::In { stored, .. } = old else {
            // Expired or already out: there is nothing to revoke.
            self.status = texts::SIGNED_OUT.to_string();
            return false;
        };
        let sent = match (net, ApiPath::new("/api/token")) {
            (Some(net), Ok(path)) if self.gate.is_open(Instant::now()) => net
                .submit(Request {
                    priority: Priority::Action,
                    method: Method::Delete,
                    path,
                    token: Some(stored.token),
                })
                .ok(),
            _ => None,
        };
        match sent {
            Some(id) => {
                self.sign_out_request = Some(id);
                self.status = String::new();
                true
            }
            None => {
                self.status = texts::SIGNED_OUT_NOT_REVOKED.to_string();
                false
            }
        }
    }

    // ---- sign-in ----

    /// `Sign in to Lichess` (or `Try again`): start the listener and show its addresses. Opens
    /// no connection to Lichess.
    pub fn start_sign_in(&mut self, net: &Net, origin: &str) {
        if let Some(mut old) = self.sign_in.take() {
            old.end();
        }
        let id = self.next_session;
        self.next_session += 1;
        let stop = Arc::new(AtomicBool::new(false));
        let Some(session) = Session::new() else {
            // No randomness: not a sign-in that can be trusted.
            self.failed_before_start(texts::SIGNIN_COULD_NOT_START);
            return;
        };
        let mut sign_in = SignIn {
            id,
            session,
            listener: None,
            stop: stop.clone(),
            phase: Phase::Waiting,
            status: texts::SIGNIN_WAITING.to_string(),
            hint: false,
            qr: Vec::new(),
            wifi: None,
        };
        let params = Params {
            bind: self.settings.bind.clone(),
            lan_ip: self.settings.lan_ip.or_else(auth::lan_address),
            origin: origin.to_string(),
            timings: self.timings,
        };
        let sender = net.sender(stop);
        let started = Listener::start(params, &sign_in.session, move |event| {
            sender.send(NetEvent::Auth { session: id, event });
        });
        match started {
            Err(e) => sign_in.fail(e.text()),
            Ok(listener) => match qr::matrix(listener.lan_url()) {
                Err(_) => {
                    listener.close();
                    sign_in.fail(texts::SIGNIN_COULD_NOT_START);
                }
                Ok(rows) => {
                    sign_in.qr = rows;
                    sign_in.wifi = Some(listener.lan_url().to_string());
                    sign_in.listener = Some(listener);
                }
            },
        }
        self.sign_in = Some(sign_in);
    }

    /// The sign-in screen with a failure and no listener (no handle could be made).
    pub fn sign_in_unavailable(&mut self) {
        self.failed_before_start(texts::SIGNIN_COULD_NOT_START);
    }

    fn failed_before_start(&mut self, text: &str) {
        let id = self.next_session;
        self.next_session += 1;
        let stop = Arc::new(AtomicBool::new(false));
        let mut s = SignIn {
            id,
            session: Session::from_parts("", "", ""),
            listener: None,
            stop,
            phase: Phase::Failed,
            status: text.to_string(),
            hint: false,
            qr: Vec::new(),
            wifi: None,
        };
        s.end();
        self.sign_in = Some(s);
    }

    /// `Cancel`: the listener closes and no file is written. Refused (false) while the code is
    /// being exchanged.
    /// Replace the line under the title of the open sign-in (why it was opened).
    pub fn set_sign_in_status(&mut self, text: &str) {
        if let Some(s) = self.sign_in.as_mut() {
            s.status = text.to_string();
        }
    }

    pub fn cancel_sign_in(&mut self) -> bool {
        if self.exchanging() {
            return false;
        }
        if let Some(mut s) = self.sign_in.take() {
            s.end();
        }
        true
    }

    pub fn sign_in_state(&self) -> Value {
        let Some(s) = &self.sign_in else {
            return Value::Null;
        };
        json!({
            "phase": match s.phase {
                Phase::Waiting => "waiting",
                Phase::Reached => "reached",
                Phase::Exchanging => "signingIn",
                Phase::Failed => "failed",
            },
            "status": s.status,
            "qr": s.qr,
            "wifi": s.wifi,
            "hint": s.hint.then_some(texts::SIGNIN_NOTHING_REACHED),
            "retry": s.phase == Phase::Failed,
        })
    }

    // ---- events ----

    /// Handle an event of the network inbox that concerns the account. Other events are the
    /// games' and are left alone (false in `changed`).
    pub fn on_event(&mut self, net: &Net, event: NetEvent) -> Reaction {
        match event {
            NetEvent::Auth { session, event } => self.on_auth(net, session, event),
            NetEvent::SignedIn { session, result } => self.on_signed_in(session, result),
            NetEvent::Response { id, result } => self.on_response(id, result),
            NetEvent::Stream {
                event: StreamEvent::Failed(NetError::Status(401)),
                ..
            } => self.expire(),
            NetEvent::Stream { .. } => Reaction::default(),
        }
    }

    /// Lichess answered a request of the games with `401`: the token is dead.
    pub fn token_rejected(&mut self) -> Reaction {
        self.expire()
    }

    fn expire(&mut self) -> Reaction {
        if self.is_signed_in() {
            self.account = Account::Expired;
            self.status = String::new();
        }
        Reaction {
            changed: true,
            unauthorized: true,
            ..Reaction::default()
        }
    }

    fn on_auth(&mut self, net: &Net, session: u64, event: AuthEvent) -> Reaction {
        let Some(s) = self.sign_in.as_mut().filter(|s| s.id == session) else {
            return Reaction::default();
        };
        if s.phase == Phase::Failed || s.phase == Phase::Exchanging {
            return Reaction::default();
        }
        let changed = Reaction {
            changed: true,
            ..Reaction::default()
        };
        match event {
            AuthEvent::Reached => {
                s.phase = Phase::Reached;
                s.status = texts::SIGNIN_LOG_IN.to_string();
                s.hint = false;
            }
            AuthEvent::NothingReached => {
                s.hint = true;
            }
            AuthEvent::Denied => s.fail(texts::SIGNIN_DENIED),
            AuthEvent::Refused => s.fail(texts::SIGNIN_REFUSED),
            AuthEvent::TimedOut => s.fail(texts::SIGNIN_TIMED_OUT),
            AuthEvent::Callback { code, redirect_uri } => {
                s.phase = Phase::Exchanging;
                s.status = texts::SIGNING_IN.to_string();
                s.hint = false;
                let client = net.client().clone();
                let sender = net.sender(s.stop.clone());
                let (dir, verifier) = (self.dir.clone(), s.session.verifier().to_string());
                let spawned = thread::Builder::new()
                    .name("li-signin".into())
                    .spawn(move || {
                        let result = token::complete(
                            &client,
                            &dir,
                            code.expose(),
                            &verifier,
                            &redirect_uri,
                            now_secs(),
                        );
                        sender.send(NetEvent::SignedIn { session, result });
                    });
                if spawned.is_err() {
                    s.fail(texts::SIGNIN_COULD_NOT_START);
                }
            }
        }
        changed
    }

    fn on_signed_in(&mut self, session: u64, result: Result<SignedIn, SignInError>) -> Reaction {
        if !self.sign_in.as_ref().is_some_and(|s| s.id == session) {
            // Not the sign-in on screen (it cannot be cancelled while it exchanges, so this is
            // a stale event): the file it may have written is the user's last sign-in anyway.
            return Reaction::default();
        }
        match result {
            Ok(done) => {
                if let Some(mut s) = self.sign_in.take() {
                    s.end();
                }
                self.account = Account::In {
                    stored: Stored {
                        token: done.token,
                        expires: done.expires,
                    },
                    name: done.name,
                };
                self.status = String::new();
                Reaction {
                    changed: true,
                    to_menu: true,
                    ..Reaction::default()
                }
            }
            Err(e) => {
                if let Some(s) = self.sign_in.as_mut() {
                    s.fail(e.text());
                }
                Reaction {
                    changed: true,
                    ..Reaction::default()
                }
            }
        }
    }

    fn on_response(&mut self, id: u64, result: Result<super::client::Reply, NetError>) -> Reaction {
        let unauthorized = matches!(&result, Ok(r) if r.status == 401);
        if self.sign_out_request == Some(id) {
            self.sign_out_request = None;
            // A `401` means the token was dead already: nothing is left to revoke.
            let revoked = unauthorized || matches!(&result, Ok(r) if r.is_success());
            self.status = if revoked {
                texts::SIGNED_OUT
            } else {
                texts::SIGNED_OUT_NOT_REVOKED
            }
            .to_string();
            return Reaction {
                changed: true,
                ..Reaction::default()
            };
        }
        if self.name_request == Some(id) {
            self.name_request = None;
            if unauthorized {
                return self.expire();
            }
            match result.and_then(super::client::Reply::success) {
                Ok(reply) => {
                    let name = serde_json::from_slice::<Value>(&reply.body)
                        .ok()
                        .and_then(|v| v.get("username").and_then(Value::as_str).map(str::to_owned))
                        .and_then(|n| token::clean_name(&n));
                    if let Account::In { name: slot, .. } = &mut self.account {
                        *slot = name;
                    }
                }
                Err(NetError::RateLimited { retry_after_secs }) => {
                    self.gate
                        .on_too_many_requests(Instant::now(), retry_after_secs);
                }
                Err(NetError::ClockWrong) => self.status = texts::LICHESS_CLOCK_WRONG.to_string(),
                Err(_) => self.status = texts::NO_CONNECTION.to_string(),
            }
            return Reaction {
                changed: true,
                ..Reaction::default()
            };
        }
        // A response nobody tracks (a request from before a sign-out) says nothing about the
        // current token.
        Reaction::default()
    }
}

#[cfg(test)]
mod tests {
    use super::super::client::Reply;
    use super::*;

    #[test]
    fn a_401_for_a_request_nobody_tracks_does_not_expire_the_account() {
        let dir = std::env::temp_dir().join(format!("pc-flow-stale-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("dir");
        let secret = Token::new("lip_STALE").expect("token");
        token::save(&dir, &secret, now_secs() + 1000).expect("save");
        let load = || {
            Flow::load(
                dir.clone(),
                LichessTimings::default(),
                SignInSettings::default(),
            )
        };
        // Nothing listens there: the answers are never read, the test delivers its own.
        let net = Net::new("http://127.0.0.1:1", LichessTimings::default()).expect("net");

        let mut flow = load();
        flow.ask_name(&net, secret.clone());
        let stale = flow.name_request.expect("the name request is tracked");
        flow.sign_out(Some(&net));
        assert!(!flow.is_signed_in());

        // Signed in again (the file the sign-in wrote).
        token::save(&dir, &secret, now_secs() + 1000).expect("save");
        flow.account = load().account;
        assert!(flow.is_signed_in());

        let reply = Reply {
            status: 401,
            retry_after_secs: None,
            body: Vec::new(),
        };
        let reaction = flow.on_event(
            &net,
            NetEvent::Response {
                id: stale,
                result: Ok(reply),
            },
        );
        assert!(
            flow.is_signed_in(),
            "a stale 401 must not expire the account"
        );
        assert!(!reaction.unauthorized);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
