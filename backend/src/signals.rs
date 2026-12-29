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
    let fd = WRITE_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let byte = 1u8;
        // SAFETY: `write` is async-signal-safe; `byte` is a valid one-byte buffer. A full pipe
        // (EAGAIN) is fine: a byte is already there. `errno` is not touched by the caller.
        unsafe {
            libc::write(fd, (&byte as *const u8).cast(), 1);
        }
    }
}

pub struct Signals {
    read: OwnedFd,
    // Kept open for the life of the process: the handler may run at any time.
    _write: OwnedFd,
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
        for signal in [libc::SIGTERM, libc::SIGHUP] {
            // SAFETY: a zeroed `sigaction` is a valid starting point; the handler is an
            // `extern "C"` function that only calls `write`.
            let result = unsafe {
                let mut action: libc::sigaction = std::mem::zeroed();
                action.sa_sigaction = on_signal as extern "C" fn(libc::c_int) as usize;
                action.sa_flags = libc::SA_RESTART;
                libc::sigemptyset(&mut action.sa_mask);
                libc::sigaction(signal, &action, std::ptr::null_mut())
            };
            if result != 0 {
                return Err(io::Error::last_os_error());
            }
        }
        Ok(Signals {
            read,
            _write: write,
        })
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
        // The handler must not write to a closed (or reused) descriptor.
        WRITE_FD.store(-1, Ordering::Relaxed);
    }
}
