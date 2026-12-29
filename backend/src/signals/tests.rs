use super::*;

/// The handlers are process-wide: the tests that install them take turns.
static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

#[test]
fn a_sigterm_and_a_sighup_become_bytes_on_the_pipe() {
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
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

#[test]
fn the_previous_handlers_come_back_and_errno_survives_the_handler() {
    fn current(signal: libc::c_int) -> usize {
        // SAFETY: querying only (null new action) into a zeroed struct.
        unsafe {
            let mut old: libc::sigaction = std::mem::zeroed();
            libc::sigaction(signal, std::ptr::null(), &mut old);
            old.sa_sigaction
        }
    }
    let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
    let before = (current(libc::SIGTERM), current(libc::SIGHUP));
    {
        let signals = Signals::install().unwrap();
        assert_ne!(current(libc::SIGTERM), before.0);
        // SAFETY: `errno` is thread-local; the handler runs in this thread during `raise`.
        unsafe {
            *libc::__errno_location() = libc::EBADF;
            libc::raise(libc::SIGTERM);
            assert_eq!(*libc::__errno_location(), libc::EBADF);
        }
        assert!(signals.take());
    }
    assert_eq!((current(libc::SIGTERM), current(libc::SIGHUP)), before);
}
