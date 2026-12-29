//! The USB role of the tablet's port (`docs/chessnut-air.md`): `gadget` (the default: the tablet
//! is a device, it charges and talks to a computer) or `host` (it drives a board). The rule of
//! the app: the port is in `gadget` unless the user asked to connect the board, so it is written
//! at every start, on a disconnect, on any device error, and at every exit.

use std::io;
use std::path::PathBuf;

#[cfg(test)]
mod tests;

/// The role file of the tablet's USB controller.
pub const DEFAULT_ROLE_PATH: &str =
    "/sys/devices/soc0/soc/30800000.aips-bus/30b20000.usb/ci_hdrc.0/role";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbRole {
    path: PathBuf,
}

impl UsbRole {
    pub fn new(path: impl Into<PathBuf>) -> UsbRole {
        UsbRole { path: path.into() }
    }

    /// The path from `PAPERCHESS_USB_ROLE` (tests; a support person), else the documented one.
    pub fn from_env() -> UsbRole {
        match std::env::var_os("PAPERCHESS_USB_ROLE").filter(|v| !v.is_empty()) {
            Some(path) => UsbRole::new(path),
            None => UsbRole::new(DEFAULT_ROLE_PATH),
        }
    }

    pub fn path(&self) -> &std::path::Path {
        &self.path
    }

    /// Put the port in `gadget`. A failure is returned, and the caller logs it: the app goes on
    /// (the wrapper and the next start write `gadget` again).
    pub fn gadget(&self) -> io::Result<()> {
        self.write("gadget")
    }

    /// Put the port in `host`. Only for a user's request to connect the board.
    pub fn host(&self) -> io::Result<()> {
        self.write("host")
    }

    fn write(&self, role: &str) -> io::Result<()> {
        use std::io::Write;
        // Not created: the file is there on the tablet; a missing one is an error. `truncate` is
        // ignored by sysfs and makes a plain file in the tests hold exactly the role.
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .truncate(true)
            .open(&self.path)?;
        file.write_all(role.as_bytes())
    }
}
