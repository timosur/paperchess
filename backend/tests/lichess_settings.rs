//! `lichess-network: A foreign override is ignored`. One test in this file, because it changes the
//! process environment.

use paperchess::controller::Settings;
use paperchess::lichess::{DEFAULT_URL, URL_ENV};

#[test]
fn only_a_loopback_override_changes_the_base() {
    for foreign in [
        "http://example.com",
        "http://localhost:8080",
        "http://10.0.0.5:8080",
        "http://127.0.0.1.evil.example",
        "https://example.com",
    ] {
        std::env::set_var(URL_ENV, foreign);
        assert_eq!(Settings::from_env().lichess_url, DEFAULT_URL, "{foreign}");
    }
    std::env::set_var(URL_ENV, "http://127.0.0.1:8080");
    assert_eq!(Settings::from_env().lichess_url, "http://127.0.0.1:8080");
    std::env::remove_var(URL_ENV);
    assert_eq!(Settings::from_env().lichess_url, DEFAULT_URL);
}
