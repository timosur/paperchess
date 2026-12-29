//! The board as a device: a trait, the usbfs implementation, and a fake for tests (design
//! decision 8).
//!
//! The tablet has no `hidraw`, so the board is read through **usbfs**: open
//! `/dev/bus/usb/BBB/DDD`, detach the kernel's `usbhid` driver, claim interface 0, and run
//! interrupt transfers on endpoint `0x81` (in) and `0x01` (out) as URBs (`docs/chessnut-air.md`,
//! `docs/chessnut-air-probe.sh`).
//!
//! **Nothing here blocks.** The in-URB is always submitted; a completed one is taken with
//! `USBDEVFS_REAPURBNDELAY`, which returns at once. Writes are URBs on `0x01` too (not
//! `USBDEVFS_BULK` with a timeout, which would hold the controller loop for as long as the
//! device takes), kept until they complete. The usbfs descriptor becomes writable (`POLLOUT`)
//! when a URB completes: [`BoardDevice::poll_fd`] hands it to the controller's one `poll`.
//!
//! **Every failing step is "board disconnected"**: a [`DeviceError`] says which step and what
//! the system said, and the caller treats all of them alike: close, `gadget`, touch play.

use std::collections::VecDeque;
use std::ffi::{c_int, c_uint, c_ulong, c_void};
use std::fmt;
use std::io;
use std::os::fd::{AsRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};

#[cfg(test)]
mod tests;

/// The Chessnut Air.
pub const VENDOR_ID: u16 = 0x2d80;
pub const PRODUCT_ID: u16 = 0x8002;
/// The HID interface.
pub const INTERFACE: c_uint = 0;
/// Interrupt endpoint, board to tablet.
pub const ENDPOINT_IN: u8 = 0x81;
/// Interrupt endpoint, tablet to board.
pub const ENDPOINT_OUT: u8 = 0x01;
/// The endpoints' packet size.
pub const PACKET_SIZE: usize = 64;
/// Writes that may wait for completion at once; more is a stuck device.
const MAX_PENDING_WRITES: usize = 16;

/// The step that failed. All of them mean the same to the app: the board is gone.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Step {
    /// No `2d80:8002` in sysfs, or its device file is not there.
    Lookup,
    Open,
    /// Detaching the kernel's `usbhid` driver.
    Detach,
    Claim,
    /// Submitting a transfer.
    Submit,
    /// Taking a completed transfer, or a transfer that completed with an error (unplugged).
    Reap,
    /// A write the device cannot take (too long, or too many waiting).
    Write,
}

#[derive(Debug)]
pub struct DeviceError {
    pub step: Step,
    pub source: Option<io::Error>,
}

impl DeviceError {
    pub fn new(step: Step, source: io::Error) -> DeviceError {
        DeviceError {
            step,
            source: Some(source),
        }
    }

    fn bare(step: Step) -> DeviceError {
        DeviceError { step, source: None }
    }
}

impl fmt::Display for DeviceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "board device: {:?}", self.step)?;
        match &self.source {
            Some(e) => write!(f, ": {e}"),
            None => Ok(()),
        }
    }
}

impl std::error::Error for DeviceError {}

/// The board, as the controller sees it.
pub trait BoardDevice {
    /// The descriptor to `poll` for `POLLOUT` (a transfer completed), if the device has one.
    fn poll_fd(&self) -> Option<RawFd>;

    /// Send bytes to the board (the start message, the LEDs). Returns at once.
    fn write(&mut self, bytes: &[u8]) -> Result<(), DeviceError>;

    /// The next report the board sent (position, battery…), or `None` when nothing is there.
    /// Returns at once. Call it until it returns `None`.
    fn read_report(&mut self) -> Result<Option<Vec<u8>>, DeviceError>;

    /// Give the board back: release the interface and reattach the kernel driver. Also done on
    /// drop; safe to call twice.
    fn close(&mut self);
}

/// Opens the board; the controller holds one, so tests can hand it a fake.
pub trait DeviceOpener {
    fn open(&mut self) -> Result<Box<dyn BoardDevice>, DeviceError>;
}

// ---- finding the device ----

/// Where sysfs and devfs are (the defaults are the real ones; tests use a fake tree).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsbPaths {
    pub sysfs: PathBuf,
    pub devfs: PathBuf,
}

impl Default for UsbPaths {
    fn default() -> UsbPaths {
        UsbPaths {
            sysfs: PathBuf::from("/sys/bus/usb/devices"),
            devfs: PathBuf::from("/dev/bus/usb"),
        }
    }
}

impl UsbPaths {
    /// `PAPERCHESS_USB_SYSFS` and `PAPERCHESS_USB_DEVFS` override the defaults (tests).
    pub fn from_env() -> UsbPaths {
        let mut paths = UsbPaths::default();
        if let Some(p) = std::env::var_os("PAPERCHESS_USB_SYSFS").filter(|v| !v.is_empty()) {
            paths.sysfs = p.into();
        }
        if let Some(p) = std::env::var_os("PAPERCHESS_USB_DEVFS").filter(|v| !v.is_empty()) {
            paths.devfs = p.into();
        }
        paths
    }
}

fn read_trimmed(path: &Path) -> Option<String> {
    let text = std::fs::read_to_string(path).ok()?;
    Some(text.trim().to_string())
}

/// The device file (`<devfs>/BBB/DDD`) of the first `2d80:8002` in sysfs. The entries are read
/// in name order, so the answer does not depend on the directory order.
pub fn find_device(paths: &UsbPaths) -> Result<PathBuf, DeviceError> {
    let entries = std::fs::read_dir(&paths.sysfs).map_err(|e| DeviceError::new(Step::Lookup, e))?;
    let mut dirs: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
    dirs.sort();
    for dir in dirs {
        let id = |name: &str| {
            read_trimmed(&dir.join(name)).and_then(|s| u16::from_str_radix(&s, 16).ok())
        };
        if id("idVendor") != Some(VENDOR_ID) || id("idProduct") != Some(PRODUCT_ID) {
            continue;
        }
        let number = |name: &str| read_trimmed(&dir.join(name)).and_then(|s| s.parse::<u32>().ok());
        let (Some(bus), Some(device)) = (number("busnum"), number("devnum")) else {
            continue;
        };
        let file = paths
            .devfs
            .join(format!("{bus:03}"))
            .join(format!("{device:03}"));
        if file.exists() {
            return Ok(file);
        }
    }
    Err(DeviceError::bare(Step::Lookup))
}

// ---- usbfs: ioctl numbers and structures ----

/// `_IOC` of Linux (the layout of x86 and ARM): direction in bits 30–31, size in 16–29, type in
/// 8–15, number in 0–7. The sizes are those of the target (`size_of`), because the structures
/// hold pointers: that is why the numbers are computed and not typed in.
const fn ioc(dir: c_ulong, nr: c_ulong, size: usize) -> c_ulong {
    (dir << 30) | ((size as c_ulong) << 16) | ((b'U' as c_ulong) << 8) | nr
}
const NONE: c_ulong = 0;
const WRITE: c_ulong = 1;
const READ: c_ulong = 2;

/// `struct usbdevfs_urb` without the trailing isochronous array (interrupt URBs have none).
#[repr(C)]
struct Urb {
    kind: u8,
    endpoint: u8,
    status: c_int,
    flags: c_uint,
    buffer: *mut c_void,
    buffer_length: c_int,
    actual_length: c_int,
    start_frame: c_int,
    /// `number_of_packets` or `stream_id`: unused.
    number_of_packets: c_int,
    error_count: c_int,
    signr: c_uint,
    usercontext: *mut c_void,
}

/// `struct usbdevfs_ioctl`.
#[repr(C)]
struct IoctlRequest {
    interface: c_int,
    code: c_int,
    data: *mut c_void,
}

const URB_TYPE_INTERRUPT: u8 = 1;

const CLAIMINTERFACE: c_ulong = ioc(READ, 15, std::mem::size_of::<c_uint>());
const RELEASEINTERFACE: c_ulong = ioc(READ, 16, std::mem::size_of::<c_uint>());
const SUBMITURB: c_ulong = ioc(READ, 10, std::mem::size_of::<Urb>());
const DISCARDURB: c_ulong = ioc(NONE, 11, 0);
const REAPURBNDELAY: c_ulong = ioc(WRITE, 13, std::mem::size_of::<*mut c_void>());
const IOCTL: c_ulong = ioc(READ | WRITE, 18, std::mem::size_of::<IoctlRequest>());
/// Codes inside `USBDEVFS_IOCTL`: detach and reattach the kernel driver.
const DISCONNECT_CODE: c_int = ioc(NONE, 22, 0) as c_int;
const CONNECT_CODE: c_int = ioc(NONE, 23, 0) as c_int;

// The structures have the sizes the kernel's have, on the 32-bit tablet and on a 64-bit
// development machine (the armv7 build of `make check` proves the first at compile time). The
// request numbers are those of `linux/usbdevice_fs.h` for 32-bit ARM (`struct usbdevfs_urb` is 44 bytes there: 56 with 64-bit pointers).
const _: () = {
    let word = std::mem::size_of::<usize>();
    assert!(std::mem::size_of::<Urb>() == if word == 4 { 44 } else { 56 });
    // Offsets of the fields the kernel reads, from `struct usbdevfs_urb` (32-bit: 12, 16, 40;
    // 64-bit: 16, 24, 48).
    let w = word;
    assert!(std::mem::offset_of!(Urb, buffer) == if w == 4 { 12 } else { 16 });
    assert!(std::mem::offset_of!(Urb, buffer_length) == if w == 4 { 16 } else { 24 });
    assert!(std::mem::offset_of!(Urb, usercontext) == if w == 4 { 40 } else { 48 });
    assert!(std::mem::size_of::<IoctlRequest>() == if word == 4 { 12 } else { 16 });
    assert!(IOCTL == if word == 4 { 0xC00C_5512 } else { 0xC010_5512 });
    assert!(SUBMITURB == if word == 4 { 0x802C_550A } else { 0x8038_550A });
    assert!(REAPURBNDELAY == if word == 4 { 0x4004_550D } else { 0x4008_550D });
    assert!(CLAIMINTERFACE == 0x8004_550F);
    assert!(RELEASEINTERFACE == 0x8004_5510);
    assert!(DISCARDURB == 0x0000_550B);
    assert!(DISCONNECT_CODE == 0x5516);
    assert!(CONNECT_CODE == 0x5517);
};

/// A transfer: its URB and its buffer, in one allocation that does not move while the kernel
/// holds the pointer to it.
#[repr(C)]
struct Transfer {
    urb: Urb,
    buffer: [u8; PACKET_SIZE],
}

impl Transfer {
    fn new(endpoint: u8, data: &[u8]) -> Box<Transfer> {
        let mut transfer = Box::new(Transfer {
            // SAFETY: `Urb` holds integers and null-able pointers: all zeroes is a valid value.
            urb: unsafe { std::mem::zeroed() },
            buffer: [0; PACKET_SIZE],
        });
        transfer.buffer[..data.len()].copy_from_slice(data);
        transfer.urb.kind = URB_TYPE_INTERRUPT;
        transfer.urb.endpoint = endpoint;
        transfer.urb.buffer_length = if endpoint & 0x80 != 0 {
            PACKET_SIZE as c_int
        } else {
            data.len() as c_int
        };
        transfer
    }
}

/// The one system call this layer makes, so that the tests can play the kernel.
type SysCall = Box<dyn FnMut(RawFd, c_ulong, *mut c_void) -> io::Result<()>>;

/// `ioctl(fd, request, argument)`; retried when a signal interrupts it.
fn real_ioctl(fd: RawFd, request: c_ulong, argument: *mut c_void) -> io::Result<()> {
    loop {
        // SAFETY: `fd` is an open descriptor; every caller passes a pointer that is valid for
        // what `request` reads or writes (the structures above, sized by the same `size_of`
        // that made the request number), or null for requests without data.
        let r = unsafe { libc::ioctl(fd, request as _, argument) };
        if r >= 0 {
            return Ok(());
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

/// The board over usbfs.
pub struct UsbfsDevice {
    fd: Option<OwnedFd>,
    /// The URB that reads; always submitted while the device is open.
    reading: Box<Transfer>,
    /// Writes the kernel has not completed yet.
    // Boxed on purpose: the kernel holds each transfer's address while it is pending.
    #[allow(clippy::vec_box)]
    writing: Vec<Box<Transfer>>,
    claimed: bool,
    sys: SysCall,
}

impl UsbfsDevice {
    /// Find the board, open it, detach `usbhid`, claim interface 0 and start reading. Any step
    /// that fails closes what was done before it.
    pub fn open(paths: &UsbPaths) -> Result<UsbfsDevice, DeviceError> {
        UsbfsDevice::open_with(paths, Box::new(real_ioctl))
    }

    /// [`UsbfsDevice::open`] with the system call given (tests play the kernel with it).
    pub fn open_with(paths: &UsbPaths, sys: SysCall) -> Result<UsbfsDevice, DeviceError> {
        let path = find_device(paths)?;
        let file = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .map_err(|e| DeviceError::new(Step::Open, e))?;
        let mut device = UsbfsDevice {
            fd: Some(OwnedFd::from(file)),
            reading: Transfer::new(ENDPOINT_IN, &[]),
            writing: Vec::new(),
            claimed: false,
            sys,
        };
        // On any error below, `device` is dropped and `close` gives back what was taken.
        device.detach()?;
        device.claim()?;
        device.submit_reading()?;
        Ok(device)
    }

    fn raw(&self) -> Result<RawFd, DeviceError> {
        self.fd.as_ref().map(AsRawFd::as_raw_fd).ok_or_else(|| {
            DeviceError::new(Step::Submit, io::Error::from_raw_os_error(libc::ENODEV))
        })
    }

    fn ioctl(&mut self, request: c_ulong, argument: *mut c_void) -> io::Result<()> {
        let fd = self
            .fd
            .as_ref()
            .map(AsRawFd::as_raw_fd)
            .ok_or_else(|| io::Error::from_raw_os_error(libc::ENODEV))?;
        (self.sys)(fd, request, argument)
    }

    /// Detach the kernel driver of interface 0. "No driver" (`ENODATA`) is fine.
    fn detach(&mut self) -> Result<(), DeviceError> {
        let mut request = IoctlRequest {
            interface: INTERFACE as c_int,
            code: DISCONNECT_CODE,
            data: std::ptr::null_mut(),
        };
        match self.ioctl(IOCTL, (&mut request as *mut IoctlRequest).cast()) {
            Ok(()) => Ok(()),
            Err(e) if e.raw_os_error() == Some(libc::ENODATA) => Ok(()),
            Err(e) => Err(DeviceError::new(Step::Detach, e)),
        }
    }

    fn claim(&mut self) -> Result<(), DeviceError> {
        let mut interface: c_uint = INTERFACE;
        self.ioctl(CLAIMINTERFACE, (&mut interface as *mut c_uint).cast())
            .map_err(|e| DeviceError::new(Step::Claim, e))?;
        self.claimed = true;
        Ok(())
    }

    fn submit(&mut self, transfer: &mut Transfer) -> Result<(), DeviceError> {
        transfer.urb.buffer = transfer.buffer.as_mut_ptr().cast();
        transfer.urb.status = 0;
        transfer.urb.actual_length = 0;
        self.raw()?;
        self.ioctl(SUBMITURB, (&mut transfer.urb as *mut Urb).cast())
            .map_err(|e| DeviceError::new(Step::Submit, e))
    }

    fn submit_reading(&mut self) -> Result<(), DeviceError> {
        // The box does not move: the kernel keeps this address until the URB is reaped.
        let transfer: *mut Transfer = &mut *self.reading;
        // SAFETY: `transfer` points into `self.reading`, alive and not aliased during the call.
        self.submit(unsafe { &mut *transfer })
    }

    /// The next completed URB, as the address the kernel gave back, or `None`.
    fn reap(&mut self) -> Result<Option<*mut Urb>, DeviceError> {
        let mut done: *mut c_void = std::ptr::null_mut();
        match self.ioctl(REAPURBNDELAY, (&mut done as *mut *mut c_void).cast()) {
            Ok(()) => Ok(Some(done.cast())),
            Err(e) if e.raw_os_error() == Some(libc::EAGAIN) => Ok(None),
            Err(e) => Err(DeviceError::new(Step::Reap, e)),
        }
    }

    fn urb_error(urb: &Urb) -> Option<DeviceError> {
        // `status` is 0 or a negative errno (ENODEV when unplugged, ESHUTDOWN, EPIPE...).
        (urb.status != 0).then(|| {
            DeviceError::new(
                Step::Reap,
                io::Error::from_raw_os_error(urb.status.saturating_abs()),
            )
        })
    }
}

impl BoardDevice for UsbfsDevice {
    fn poll_fd(&self) -> Option<RawFd> {
        self.fd.as_ref().map(AsRawFd::as_raw_fd)
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), DeviceError> {
        if bytes.is_empty() || bytes.len() > PACKET_SIZE || self.writing.len() >= MAX_PENDING_WRITES
        {
            return Err(DeviceError::bare(Step::Write));
        }
        let mut transfer = Transfer::new(ENDPOINT_OUT, bytes);
        self.submit(&mut transfer)?;
        // Kept (at its address) until it completes: the kernel writes its status into it.
        self.writing.push(transfer);
        Ok(())
    }

    fn read_report(&mut self) -> Result<Option<Vec<u8>>, DeviceError> {
        loop {
            let Some(done) = self.reap()? else {
                return Ok(None);
            };
            let reading: *const Urb = &self.reading.urb;
            if std::ptr::eq(done, reading) {
                if let Some(e) = Self::urb_error(&self.reading.urb) {
                    return Err(e);
                }
                let length = usize::try_from(self.reading.urb.actual_length)
                    .unwrap_or(0)
                    .min(PACKET_SIZE);
                let report = self.reading.buffer[..length].to_vec();
                self.submit_reading()?;
                return Ok(Some(report));
            }
            // A write finished: look at how, and let it go.
            let position = self
                .writing
                .iter()
                .position(|t| std::ptr::eq(&t.urb as *const Urb, done as *const Urb));
            match position {
                Some(i) => {
                    let transfer = self.writing.swap_remove(i);
                    if let Some(e) = Self::urb_error(&transfer.urb) {
                        return Err(e);
                    }
                }
                // Not ours: the kernel gave back something we never submitted.
                None => return Err(DeviceError::bare(Step::Reap)),
            }
        }
    }

    fn close(&mut self) {
        if self.fd.is_none() {
            return;
        }
        // Take back what is in flight, then give the interface back and reattach `usbhid`. Every
        // step is tried whatever the one before returned: the board may be gone already.
        let urbs: Vec<*mut Urb> = std::iter::once(&mut self.reading.urb as *mut Urb)
            .chain(self.writing.iter_mut().map(|t| &mut t.urb as *mut Urb))
            .collect();
        for urb in urbs {
            let _ = self.ioctl(DISCARDURB, urb.cast());
        }
        if self.claimed {
            let mut interface: c_uint = INTERFACE;
            let _ = self.ioctl(RELEASEINTERFACE, (&mut interface as *mut c_uint).cast());
            self.claimed = false;
        }
        let mut request = IoctlRequest {
            interface: INTERFACE as c_int,
            code: CONNECT_CODE,
            data: std::ptr::null_mut(),
        };
        let _ = self.ioctl(IOCTL, (&mut request as *mut IoctlRequest).cast());
        // Closing the descriptor makes the kernel drop every URB still queued; only after that
        // may the buffers they point into go (they live as long as `self`).
        self.fd = None;
        self.writing.clear();
    }
}

impl Drop for UsbfsDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// The opener of the real board.
pub struct UsbfsOpener {
    pub paths: UsbPaths,
}

impl DeviceOpener for UsbfsOpener {
    fn open(&mut self) -> Result<Box<dyn BoardDevice>, DeviceError> {
        Ok(Box::new(UsbfsDevice::open(&self.paths)?))
    }
}

// ---- a device for tests ----

/// What a test does to a [`FakeDevice`] while the controller holds it.
#[derive(Default)]
pub struct FakeState {
    /// Reports the "board" will deliver, oldest first.
    pub reports: VecDeque<Vec<u8>>,
    /// Everything written to it.
    pub written: Vec<Vec<u8>>,
    /// The next call of this kind fails.
    pub fail_next_read: Option<Step>,
    pub fail_next_write: Option<Step>,
    pub closed: bool,
}

/// A board that plays recorded report streams and records what is written. The test keeps the
/// other handle of `state`.
pub struct FakeDevice {
    pub state: std::sync::Arc<std::sync::Mutex<FakeState>>,
}

impl FakeDevice {
    pub fn new() -> (FakeDevice, std::sync::Arc<std::sync::Mutex<FakeState>>) {
        let state = std::sync::Arc::new(std::sync::Mutex::new(FakeState::default()));
        (
            FakeDevice {
                state: state.clone(),
            },
            state,
        )
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, FakeState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl BoardDevice for FakeDevice {
    fn poll_fd(&self) -> Option<RawFd> {
        None
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), DeviceError> {
        let mut s = self.lock();
        if s.closed {
            return Err(DeviceError::bare(Step::Write));
        }
        if let Some(step) = s.fail_next_write.take() {
            return Err(DeviceError::bare(step));
        }
        s.written.push(bytes.to_vec());
        Ok(())
    }

    fn read_report(&mut self) -> Result<Option<Vec<u8>>, DeviceError> {
        let mut s = self.lock();
        if s.closed {
            return Err(DeviceError::bare(Step::Reap));
        }
        if let Some(step) = s.fail_next_read.take() {
            return Err(DeviceError::bare(step));
        }
        Ok(s.reports.pop_front())
    }

    fn close(&mut self) {
        self.lock().closed = true;
    }
}

impl Drop for FakeDevice {
    fn drop(&mut self) {
        self.close();
    }
}

/// An opener that hands out the prepared devices, one per `open`; with none left, or while
/// `present` is false, the board is "not found".
pub struct FakeOpener {
    pub devices: VecDeque<FakeDevice>,
    pub present: bool,
    pub opened: u32,
}

impl FakeOpener {
    pub fn new() -> FakeOpener {
        FakeOpener {
            devices: VecDeque::new(),
            present: true,
            opened: 0,
        }
    }
}

impl Default for FakeOpener {
    fn default() -> Self {
        FakeOpener::new()
    }
}

impl DeviceOpener for FakeOpener {
    fn open(&mut self) -> Result<Box<dyn BoardDevice>, DeviceError> {
        if !self.present {
            return Err(DeviceError::bare(Step::Lookup));
        }
        match self.devices.pop_front() {
            Some(device) => {
                self.opened += 1;
                Ok(Box::new(device))
            }
            None => Err(DeviceError::bare(Step::Lookup)),
        }
    }
}

// ---- a board played from a file, for the tests of the whole backend ----

/// `PAPERCHESS_FAKE_BOARD=<file>` makes the backend use a board that is read from a text file
/// instead of usbfs: each line is one report in hex (`ERR` makes the next read fail, as a pulled
/// cable does), read in order as the test appends them; what is written to the board is
/// appended to `<file>.out`, one hex line per message. It exists so that a test can drive the
/// real binary through its socket without a board; set by hand, it only makes the app read a
/// file the user chose: harmless, and it reaches no USB device.
pub struct FileOpener {
    path: PathBuf,
    /// How far the file was consumed, kept across connections.
    consumed: std::rc::Rc<std::cell::Cell<u64>>,
}

impl FileOpener {
    pub fn new(path: impl Into<PathBuf>) -> FileOpener {
        FileOpener {
            path: path.into(),
            consumed: Default::default(),
        }
    }

    /// The opener of `PAPERCHESS_FAKE_BOARD`, when it is set.
    pub fn from_env() -> Option<FileOpener> {
        std::env::var_os("PAPERCHESS_FAKE_BOARD")
            .filter(|v| !v.is_empty())
            .map(FileOpener::new)
    }
}

impl DeviceOpener for FileOpener {
    fn open(&mut self) -> Result<Box<dyn BoardDevice>, DeviceError> {
        if !self.path.is_file() {
            return Err(DeviceError::bare(Step::Lookup));
        }
        Ok(Box::new(FileDevice {
            path: self.path.clone(),
            consumed: self.consumed.clone(),
            closed: false,
        }))
    }
}

struct FileDevice {
    path: PathBuf,
    consumed: std::rc::Rc<std::cell::Cell<u64>>,
    closed: bool,
}

fn from_hex(line: &str) -> Option<Vec<u8>> {
    let line = line.trim();
    if !line.len().is_multiple_of(2) {
        return None;
    }
    (0..line.len())
        .step_by(2)
        .map(|i| u8::from_str_radix(line.get(i..i + 2)?, 16).ok())
        .collect()
}

impl BoardDevice for FileDevice {
    fn poll_fd(&self) -> Option<RawFd> {
        None
    }

    fn write(&mut self, bytes: &[u8]) -> Result<(), DeviceError> {
        use std::io::Write;
        if self.closed {
            return Err(DeviceError::bare(Step::Write));
        }
        let mut out = self.path.clone().into_os_string();
        out.push(".out");
        let line: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
        std::fs::OpenOptions::new()
            .create(true)
            .append(true)
            .open(out)
            .and_then(|mut f| writeln!(f, "{line}"))
            .map_err(|e| DeviceError::new(Step::Write, e))
    }

    fn read_report(&mut self) -> Result<Option<Vec<u8>>, DeviceError> {
        use std::io::{Read, Seek, SeekFrom};
        if self.closed {
            return Err(DeviceError::bare(Step::Reap));
        }
        let mut file =
            std::fs::File::open(&self.path).map_err(|e| DeviceError::new(Step::Reap, e))?;
        file.seek(SeekFrom::Start(self.consumed.get()))
            .map_err(|e| DeviceError::new(Step::Reap, e))?;
        let mut rest = Vec::new();
        file.take(64 * 1024)
            .read_to_end(&mut rest)
            .map_err(|e| DeviceError::new(Step::Reap, e))?;
        // Only whole lines: the test may be in the middle of writing one.
        let Some(end) = rest.iter().position(|&b| b == b'\n') else {
            return Ok(None);
        };
        self.consumed.set(self.consumed.get() + end as u64 + 1);
        let line = String::from_utf8_lossy(&rest[..end]);
        if line.trim() == "ERR" {
            return Err(DeviceError::bare(Step::Reap));
        }
        // A line that is no hex is skipped, as a damaged report would be.
        Ok(Some(from_hex(&line).unwrap_or_default()))
    }

    fn close(&mut self) {
        self.closed = true;
    }
}
