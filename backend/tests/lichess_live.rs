//! Checks against the **real** Lichess (task 0.1). All tests here are `#[ignore]`d: they are never
//! part of `make check`, which stays offline. Run them by hand, with the network on:
//!
//! ```text
//! make lichess-live          # or: cd backend && cargo test --test lichess_live -- --ignored
//! cargo test --test lichess_live -- --ignored lichess_authorize
//! ```
//!
//! They send anonymous requests only (no token), one request at a time, with the app's
//! `User-Agent`. They honour `https_proxy` of the environment (the sandbox needs it); the app
//! itself never does.

use std::sync::Arc;
use std::time::Duration;

use paperchess::lichess::client::user_agent;

fn agent() -> ureq::Agent {
    #[allow(deprecated)]
    let provider = Arc::new(rustls::crypto::ring::default_provider());
    let tls = ureq::tls::TlsConfig::builder()
        .unversioned_rustls_crypto_provider(provider)
        .build();
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .max_redirects(0)
        .max_redirects_will_error(false)
        .tls_config(tls)
        .user_agent(user_agent())
        .timeout_global(Some(Duration::from_secs(20)))
        .build()
        .new_agent()
}

fn status_of(agent: &ureq::Agent, url: &str) -> (u16, Option<String>) {
    let resp = agent.get(url).call().expect("request to lichess.org");
    let location = resp
        .headers()
        .get("location")
        .and_then(|v| v.to_str().ok())
        .map(str::to_string);
    (resp.status().as_u16(), location)
}

fn authorize_url(redirect_uri: &str) -> String {
    // `redirect_uri` is percent-encoded by hand: the characters used below are all it needs.
    let enc = paperchess::lichess::client::form_encode(redirect_uri);
    format!(
        "https://lichess.org/oauth?response_type=code&client_id=paperchess&redirect_uri={enc}\
         &code_challenge_method=S256&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM\
         &scope=board%3Aplay&state=livecheck"
    )
}

/// The facts of design "Facts measured": an `http` LAN address is accepted (`303` to `/login`),
/// `ftp://` is a `400` and `javascript:` a `403`.
#[test]
#[ignore = "asks the real lichess.org; run with --ignored"]
fn lichess_authorize() {
    let agent = agent();

    let (status, location) =
        status_of(&agent, &authorize_url("http://192.168.1.23:41234/callback"));
    assert_eq!(status, 303, "an http LAN redirect_uri");
    assert!(
        location.as_deref().is_some_and(|l| l.contains("/login")),
        "303 goes to /login: {location:?}"
    );

    std::thread::sleep(Duration::from_secs(1));
    let (status, _) = status_of(&agent, &authorize_url("ftp://x/y"));
    assert_eq!(status, 400, "an ftp redirect_uri");

    std::thread::sleep(Duration::from_secs(1));
    let (status, _) = status_of(&agent, &authorize_url("javascript:alert(1)"));
    assert_eq!(status, 403, "a javascript redirect_uri");
}

/// An anonymous puzzle is still served, with the fields the app reads.
#[test]
#[ignore = "asks the real lichess.org; run with --ignored"]
fn lichess_puzzle_next_is_anonymous() {
    let agent = agent();
    let mut resp = agent
        .get("https://lichess.org/api/puzzle/next")
        .call()
        .expect("request to lichess.org");
    assert_eq!(resp.status().as_u16(), 200);
    let text = resp.body_mut().read_to_string().expect("body");
    let v: serde_json::Value = serde_json::from_str(&text).expect("json");
    assert!(v["puzzle"]["fen"].is_string() && v["puzzle"]["solution"].is_array());
    assert!(v["puzzle"]["lastMove"].is_string());
}
