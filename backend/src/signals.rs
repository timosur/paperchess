//! SIGTERM and SIGHUP, as bytes on a pipe. The handler does nothing but write one byte
//! (`write` is async-signal-safe); the controller `poll`s the read end together with the AppLoad
//! socket and runs its exit path from the main loop, where it can be tested (design decision 4).

use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::atomic::{AtomicI32, Ordering};

#[cfg(test)]
mod tests;

/// The write end for the handler, or -1.
static WRITE_FD: AtomicI32 = AtomicI32::new(-1);

extern "C" fn on_signal(_signal: libc::c_int) {
    // SAFETY: `__errno_location` is async-signal-safe; the handler must leave `errno` as the
    // interrupted code had it.
    let errno = unsafe { *libc::__errno_location() };
    let fd = WRITE_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let byte = 1u8;
        // SAFETY: `write` is async-signal-safe; `byte` is a valid one-byte buffer. A full pipe
        // (EAGAIN) is fine: a byte is already there. `errno` is not touched by the caller.
        unsafe {
            libc::write(fd, (&byte as *const u8).cast(), 1);
        }
    }
    // SAFETY: as above.
    unsafe { *libc::__errno_location() = errno };
}

pub struct Signals {
    read: OwnedFd,
    // Kept open for the life of the process: the handler may run at any time.
    _write: OwnedFd,
    /// The handlers that were there before, put back on drop.
    previous: Vec<(libc::c_int, libc::sigaction)>,
}

impl Signals {
    /// Install the handlers for SIGTERM and SIGHUP. Call it once, early in `main`, before any
    /// other thread starts.
    pub fn install() -> io::Result<Signals> {
        let mut fds = [0 as libc::c_int; 2];
        // SAFETY: `fds` has room for the two descriptors `pipe2` writes.
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: both descriptors are new and owned by nobody else.
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        WRITE_FD.store(write.as_raw_fd(), Ordering::Relaxed);
        // Built first: if a later step fails, dropping it puts back what was changed.
        let mut signals = Signals {
            read,
            _write: write,
            previous: Vec::new(),
        };
        for signal in [libc::SIGTERM, libc::SIGHUP] {
            // SAFETY: zeroed `sigaction`s are valid starting points; the handler is an
            // `extern "C"` function that only calls `write`.
            let (result, old) = unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                let mut old: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
                action.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&mut action.sa_mask);
                (libc::sigaction(signal, &action, &mut old), old)
            };
            if result != 0 {
                return Err(io::Error::last_os_error());
            }
            signals.previous.push((signal, old));
        }
        Ok(signals)
    }

    /// The descriptor to `poll` for `POLLIN`.
    pub fn fd(&self) -> RawFd {
        self.read.as_raw_fd()
    }

    /// Whether a signal arrived since the last call; empties the pipe.
    pub fn take(&self) -> bool {
        let mut any = false;
        let mut buf = [0u8; 16];
        loop {
            // SAFETY: `buf` is a valid buffer for its length.
            let n = unsafe { libc::read(self.fd(), buf.as_mut_ptr().cast(), buf.len()) };
            if n > 0 {
                any = true;
            } else {
                return any;
            }
        }
    }
}

impl Drop for Signals {
    fn drop(&mut self) {
        for (signal, old) in self.previous.drain(..).rev() {
            // SAFETY: `old` is what `sigaction` returned for this signal.
            unsafe {
                libc::sigaction(signal, &old, std::ptr::null_mut());
            }
        }
        // The handler must not write to a closed (or reused) descriptor.
        WRITE_FD.store(-1, Ordering::Relaxed);
    }
}

/// Whether the parent has already gone, judged from the parent pid read before and after
/// `prctl` (a parent that dies in between is seen by the change), and the pid the starter says
/// it is (`PAPERCHESS_PARENT`, for tests: a process cannot easily lose its parent on cue).
/// Init (pid 1) is no parent: a process whose parent died is handed to it.
pub fn judge_parent(before: i32, after: i32, expected: Option<i32>) -> bool {
    after != before || after <= 1 || expected.is_some_and(|pid| pid != after)
}

/// Ask the kernel for SIGTERM when the parent process dies (the wrapper that AppLoad closes or
/// kills), then report whether it is gone already: the signal is only sent for a death after
/// the request. Call it first thing in `main`, on the main thread, before any other thread
/// starts: the request is per thread, and the parent's death counts only once.
pub fn die_with_parent() -> bool {
    // SAFETY: `getppid` has no arguments and cannot fail.
    let before = unsafe { libc::getppid() };
    // SAFETY: PR_SET_PDEATHSIG takes the signal number as its one argument.
    let set = unsafe { libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGTERM as libc::c_ulong) };
    if set != 0 {
        eprintln!(
            "paperchess: PR_SET_PDEATHSIG failed: {}",
            io::Error::last_os_error()
        );
    }
    // SAFETY: as above.
    let after = unsafe { libc::getppid() };
    let expected = std::env::var("PAPERCHESS_PARENT")
        .ok()
        .and_then(|v| v.parse::<i32>().ok());
    judge_parent(before, after, expected)
}
