use super::*;

#[test]
fn a_sigterm_and_a_sighup_become_bytes_on_the_pipe() {
    let signals = Signals::install().unwrap();
    assert!(!signals.take());
    // SAFETY: the handler is installed; `raise` sends the signal to this thread.
    unsafe { libc::raise(libc::SIGTERM) };
    assert!(signals.take());
    assert!(!signals.take(), "taken once");
    // SAFETY: as above.
    unsafe { libc::raise(libc::SIGHUP) };
    unsafe { libc::raise(libc::SIGTERM) };
    assert!(signals.take());
}
