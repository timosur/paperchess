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

#[test]
fn a_parent_that_changed_or_is_init_or_is_not_the_expected_one_is_gone() {
    use super::judge_parent;
    assert!(!judge_parent(4000, 4000, None));
    assert!(!judge_parent(4000, 4000, Some(4000)));
    assert!(
        judge_parent(4000, 1, None),
        "handed to init between the two reads"
    );
    assert!(judge_parent(1, 1, None), "already an orphan");
    assert!(judge_parent(4000, 4001, None), "a subreaper took over");
    assert!(
        judge_parent(4000, 4000, Some(3999)),
        "not the parent that was promised"
    );
}
