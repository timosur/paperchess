//! The connection to the board as the controller sees it: the USB role of the port, the device
//! behind [`BoardDevice`], and where the connection stands (design decision 8).
//!
//! The rules (AGENTS.md): the port is `gadget` unless the user asked to connect the board; it
//! goes to `host` only on [`BoardLink::connect`] and back to `gadget` on a disconnect, on every
//! device error, when the board does not appear in time, and at the end of the app. A failing
//! role write is logged and never stops anything.

use std::os::fd::RawFd;
use std::time::{Duration, Instant};

use super::device::{BoardDevice, DeviceError, DeviceOpener};
use super::position::{decode_report, START_SENDING};
use crate::usb_role::UsbRole;

#[cfg(test)]
mod tests;

/// How long the board has to show up (found, opened and sending) after the user asked.
pub const DEFAULT_BOARD_WAIT: Duration = Duration::from_secs(10);

/// The most reports read in one look at the board.
pub const MAX_REPORTS_PER_POLL: usize = 64;

/// How often a failed `gadget` write is tried again.
const RETRY_GADGET: Duration = Duration::from_secs(1);

/// Where the connection stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Phase {
    Disconnected,
    /// The port is in `host` and the board has not sent a position yet.
    Connecting {
        since: Instant,
    },
    Connected,
}

pub struct BoardLink {
    role: UsbRole,
    opener: Box<dyn DeviceOpener>,
    device: Option<Box<dyn BoardDevice>>,
    phase: Phase,
    wait: Duration,
    /// Writing `host` failed: the port was not switched, so nothing is waited for.
    host_failed: bool,
    /// Writing `gadget` failed: tried again at most once a second until it works.
    gadget_pending: bool,
    last_gadget_try: Option<Instant>,
}

impl BoardLink {
    /// Put the port in `gadget` first: whatever an earlier run left behind is undone before
    /// anything else can fail.
    pub fn new(role: UsbRole, opener: Box<dyn DeviceOpener>, wait: Duration) -> BoardLink {
        let mut link = BoardLink {
            role,
            opener,
            device: None,
            phase: Phase::Disconnected,
            wait,
            host_failed: false,
            gadget_pending: false,
            last_gadget_try: None,
        };
        link.gadget();
        link
    }

    pub fn phase(&self) -> Phase {
        self.phase
    }

    /// The descriptor the controller's `poll` waits on (`POLLOUT`), when a device is open.
    pub fn poll_fd(&self) -> Option<RawFd> {
        self.device.as_ref().and_then(|d| d.poll_fd())
    }

    /// Put the port in `gadget`; a failure is remembered and tried again by `poll`.
    fn gadget(&mut self) {
        self.last_gadget_try = Some(Instant::now());
        match self.role.gadget() {
            Ok(()) => self.gadget_pending = false,
            Err(e) => {
                if !self.gadget_pending {
                    eprintln!(
                        "paperchess: could not write gadget to the USB role: {}",
                        e.kind()
                    );
                }
                self.gadget_pending = true;
            }
        }
    }

    /// Writing `host` failed on the last `connect`.
    pub fn host_failed(&self) -> bool {
        self.host_failed
    }

    /// `gadget` could not be written yet and is tried again.
    pub fn gadget_pending(&self) -> bool {
        self.gadget_pending
    }

    /// The user asked to connect: `host`, then wait for the board. Does nothing when already
    /// connecting or connected. A role that cannot be written leaves the port as it was.
    pub fn connect(&mut self) {
        if self.phase != Phase::Disconnected {
            return;
        }
        self.host_failed = false;
        match self.role.host() {
            Ok(()) => {
                self.phase = Phase::Connecting {
                    since: Instant::now(),
                };
            }
            Err(e) => {
                eprintln!(
                    "paperchess: could not write host to the USB role: {}",
                    e.kind()
                );
                self.host_failed = true;
                // A half-done write: make sure of the safe state.
                self.gadget();
            }
        }
    }

    /// The user asked to disconnect, or something failed: the device is released and the port
    /// goes back to `gadget`.
    pub fn disconnect(&mut self) {
        self.host_failed = false;
        self.release_device();
        self.gadget();
        self.phase = Phase::Disconnected;
    }

    /// The end of the app: `gadget` first, then the device is released.
    pub fn shutdown(&mut self) {
        self.gadget();
        self.release_device();
        self.phase = Phase::Disconnected;
    }

    fn release_device(&mut self) {
        if let Some(mut device) = self.device.take() {
            device.close();
        }
    }

    fn fail(&mut self, why: &DeviceError) {
        eprintln!("paperchess: board disconnected: {why}");
        self.disconnect();
    }

    /// Look at the board: open it when it is being waited for, read what it reported. Returns
    /// whether the phase changed (so a new state goes out). Never blocks, never panics: any
    /// device error, and a board that does not appear in time, end in a disconnect.
    pub fn poll(&mut self) -> bool {
        let mut changed = self.retry_gadget();
        changed |= self.poll_board();
        changed
    }

    /// A `gadget` that failed is written again, at most once a second. `true` when it worked.
    fn retry_gadget(&mut self) -> bool {
        if !self.gadget_pending
            || self
                .last_gadget_try
                .is_some_and(|t| t.elapsed() < RETRY_GADGET)
        {
            return false;
        }
        self.gadget();
        !self.gadget_pending
    }

    fn poll_board(&mut self) -> bool {
        let before = self.phase;
        let since = match self.phase {
            Phase::Disconnected => return false,
            Phase::Connecting { since } => Some(since),
            Phase::Connected => None,
        };
        if self.device.is_none() {
            match self.opener.open() {
                Ok(mut device) => match device.write(&START_SENDING) {
                    Ok(()) => self.device = Some(device),
                    Err(e) => {
                        device.close();
                        self.fail(&e);
                    }
                },
                Err(e) => {
                    // Not found yet: keep looking until the time is up.
                    if since.is_some_and(|s| s.elapsed() >= self.wait) {
                        self.fail(&e);
                    }
                }
            }
        }
        if let Some(device) = self.device.as_mut() {
            // 8.6 hands the reports to the recognizer; here they only show the board is alive.
            // At most a batch per wake: a board that floods the loop cannot starve the screen.
            for _ in 0..MAX_REPORTS_PER_POLL {
                match device.read_report() {
                    Ok(Some(bytes)) => {
                        // Only a report that decodes as a position shows the board is talking.
                        if decode_report(&bytes).is_ok() {
                            self.phase = Phase::Connected;
                        }
                    }
                    Ok(None) => break,
                    Err(e) => {
                        self.fail(&e);
                        break;
                    }
                }
            }
        }
        if let (Phase::Connecting { since }, Some(_)) = (self.phase, self.device.as_ref()) {
            if since.elapsed() >= self.wait {
                eprintln!("paperchess: the board did not send a position in time");
                self.disconnect();
            }
        }
        self.phase != before
    }
}

impl Drop for BoardLink {
    fn drop(&mut self) {
        // Whatever ends the controller, the port is not left in `host`.
        if self.phase != Phase::Disconnected || self.device.is_some() {
            self.shutdown();
        }
    }
}
