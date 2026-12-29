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
use super::position::{decode_battery, decode_report, Battery, START_SENDING};
use crate::usb_role::UsbRole;
use shakmaty::Board;

#[cfg(test)]
mod tests;

/// How long the board has to show up (found, opened and sending) after the user asked.
pub const DEFAULT_BOARD_WAIT: Duration = Duration::from_secs(10);

/// How often the start message is sent again while no position has arrived.
pub const START_REPEAT: Duration = Duration::from_millis(500);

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
    /// The role file existed at start (decided once by the caller). Without it nothing is written and `connect` is ignored.
    available: bool,
    opener: Box<dyn DeviceOpener>,
    device: Option<Box<dyn BoardDevice>>,
    phase: Phase,
    wait: Duration,
    /// Writing `host` failed: the port was not switched, so nothing is waited for.
    host_failed: bool,
    /// Writing `gadget` failed: tried again at most once a second until it works.
    gadget_pending: bool,
    last_gadget_try: Option<Instant>,
    /// When the start message was last sent.
    last_start: Option<Instant>,
    /// Positions read and not yet taken.
    positions: Vec<Board>,
    battery: Option<Battery>,
    start_repeat: Duration,
}

impl BoardLink {
    /// Put the port in `gadget` first: whatever an earlier run left behind is undone before
    /// anything else can fail.
    pub fn new(
        role: UsbRole,
        opener: Box<dyn DeviceOpener>,
        wait: Duration,
        available: bool,
    ) -> BoardLink {
        let mut link = BoardLink {
            role,
            available,
            opener,
            device: None,
            phase: Phase::Disconnected,
            wait,
            host_failed: false,
            gadget_pending: false,
            last_gadget_try: None,
            last_start: None,
            positions: Vec::new(),
            battery: None,
            start_repeat: START_REPEAT,
        };
        link.gadget();
        link
    }

    /// Tests: a shorter time between start messages.
    #[cfg(test)]
    fn set_start_repeat(&mut self, every: Duration) {
        self.start_repeat = every;
    }

    /// Whether this tablet has the role file (learnt once, at start).
    pub fn available(&self) -> bool {
        self.available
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
        if !self.available {
            return;
        }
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
        if !self.available || self.phase != Phase::Disconnected {
            return;
        }
        self.host_failed = false;
        match self.role.host() {
            Ok(()) => {
                // The port is in `host` because the user asked: a `gadget` that was still to be
                // written must not switch it back during this connect.
                self.gadget_pending = false;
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
        self.positions.clear();
        self.battery = None;
        self.last_start = None;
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
                    Ok(()) => {
                        self.device = Some(device);
                        self.last_start = Some(Instant::now());
                    }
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
        let mut error = None;
        let waiting_for_first = matches!(self.phase, Phase::Connecting { .. });
        let repeat_due = self
            .last_start
            .is_none_or(|t| t.elapsed() >= self.start_repeat);
        if let Some(device) = self.device.as_mut() {
            // The start message is sent again until the first position arrives: a board that
            // missed it stays silent.
            if waiting_for_first && repeat_due {
                match device.write(&START_SENDING) {
                    Ok(()) => self.last_start = Some(Instant::now()),
                    Err(e) => error = Some(e),
                }
            }
            // At most a batch per wake: a board that floods the loop cannot starve the screen.
            for _ in 0..MAX_REPORTS_PER_POLL {
                if error.is_some() {
                    break;
                }
                match device.read_report() {
                    Ok(Some(bytes)) => {
                        // Only a report that decodes as a position shows the board is talking;
                        // the battery report comes when it likes.
                        if let Ok(position) = decode_report(&bytes) {
                            self.phase = Phase::Connected;
                            self.positions.push(position);
                        } else if let Some(level) = decode_battery(&bytes) {
                            self.battery = Some(level);
                        }
                    }
                    Ok(None) => break,
                    Err(e) => error = Some(e),
                }
            }
        }
        if let Some(e) = error {
            self.fail(&e);
        }
        if let (Phase::Connecting { since }, Some(_)) = (self.phase, self.device.as_ref()) {
            if since.elapsed() >= self.wait {
                eprintln!("paperchess: the board did not send a position in time");
                self.disconnect();
            }
        }
        self.phase != before
    }

    /// The positions the board reported since the last call, oldest first.
    pub fn take_positions(&mut self) -> Vec<Board> {
        std::mem::take(&mut self.positions)
    }

    /// The last battery level the board reported.
    pub fn battery(&self) -> Option<Battery> {
        self.battery
    }

    /// Send a message to the board (the lights). `false` when there is no board or the write
    /// failed, which also disconnects it like any device error.
    pub fn write(&mut self, bytes: &[u8]) -> bool {
        let Some(device) = self.device.as_mut() else {
            return false;
        };
        match device.write(bytes) {
            Ok(()) => true,
            Err(e) => {
                self.fail(&e);
                false
            }
        }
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
