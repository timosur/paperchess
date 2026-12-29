//! The AppLoad endpoint: the backend side of AppLoad's Unix socket.
//!
//! AppLoad listens on an `AF_UNIX`/`SOCK_SEQPACKET` socket. Each message is two packets: an
//! 8-byte header `{ int type; int messageLength; }` (native byte order, as in C), then the
//! contents (UTF-8) as one packet. A message of length 0 has no second packet.
//! Everything received is untrusted: a bad frame yields [`Error::Malformed`] and the endpoint
//! stays usable; it never panics.

use std::ffi::CString;
use std::fmt;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

/// Largest message AppLoad allows, in bytes.
pub const MAX_MESSAGE_LENGTH: usize = 10 * 1024 * 1024;
const HEADER_LENGTH: usize = 8;
/// System message: the frontend asks the backend to terminate.
pub const TYPE_TERMINATE: i32 = -1;

/// What the endpoint reports.
#[derive(Debug, PartialEq, Eq)]
pub enum Event {
    /// An application message (type 0 or above).
    Message { kind: i32, contents: String },
    /// System message `-1`: stop.
    Terminate,
    /// System message `-2` or `-3` (or another system type): log it and continue.
    Log { kind: i32, contents: String },
    /// The peer closed the socket.
    Closed,
}

#[derive(Debug)]
pub enum Error {
    /// The frame was rejected; the endpoint is still usable.
    Malformed(String),
    /// The socket failed; the endpoint is no longer usable.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed(why) => write!(f, "malformed frame: {why}"),
            Error::Io(e) => write!(f, "socket error: {e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

pub struct Endpoint {
    fd: OwnedFd,
}

impl Endpoint {
    /// Connect to the listening socket at `path` (argv[1] of the backend).
    pub fn connect(path: &str) -> io::Result<Self> {
        let cpath = CString::new(path)
            .map_err(|_| io::Error::new(io::ErrorKind::InvalidInput, "path contains NUL"))?;
        // SAFETY: plain syscalls; the fd is wrapped in OwnedFd right away.
        unsafe {
            let raw = libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET | libc::SOCK_CLOEXEC, 0);
            if raw < 0 {
                return Err(io::Error::last_os_error());
            }
            let fd = OwnedFd::from_raw_fd(raw);
            let mut addr: libc::sockaddr_un = std::mem::zeroed();
            addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
            let bytes = cpath.as_bytes();
            if bytes.len() >= addr.sun_path.len() {
                return Err(io::Error::new(io::ErrorKind::InvalidInput, "path too long"));
            }
            for (dst, src) in addr.sun_path.iter_mut().zip(bytes) {
                *dst = *src as libc::c_char;
            }
            let len = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
            let r = libc::connect(
                fd.as_raw_fd(),
                &addr as *const libc::sockaddr_un as *const libc::sockaddr,
                len,
            );
            if r < 0 {
                return Err(io::Error::last_os_error());
            }
            Ok(Endpoint { fd })
        }
    }

    /// Wrap an already connected `SOCK_SEQPACKET` socket (used by tests).
    pub fn from_fd(fd: OwnedFd) -> Self {
        Endpoint { fd }
    }

    /// Send one message: header packet, then contents packet (omitted when empty).
    pub fn send(&mut self, kind: i32, contents: &str) -> Result<(), Error> {
        let bytes = contents.as_bytes();
        if bytes.len() > MAX_MESSAGE_LENGTH {
            return Err(Error::Malformed(format!(
                "message too long: {}",
                bytes.len()
            )));
        }
        let mut header = [0u8; HEADER_LENGTH];
        header[..4].copy_from_slice(&kind.to_ne_bytes());
        header[4..].copy_from_slice(&(bytes.len() as i32).to_ne_bytes());
        self.send_packet(&header)?;
        if !bytes.is_empty() {
            self.send_packet(bytes)?;
        }
        Ok(())
    }

    /// Receive the next message or system event.
    pub fn recv(&mut self) -> Result<Event, Error> {
        let mut header = [0u8; HEADER_LENGTH];
        let n = self.recv_packet(&mut header)?;
        if n == 0 {
            return Ok(Event::Closed);
        }
        if n != HEADER_LENGTH {
            return Err(Error::Malformed(format!("header of {n} bytes")));
        }
        let kind = i32::from_ne_bytes([header[0], header[1], header[2], header[3]]);
        let length = i32::from_ne_bytes([header[4], header[5], header[6], header[7]]);
        if length < 0 {
            return Err(Error::Malformed(format!("negative length {length}")));
        }
        let length = length as usize;
        if length > MAX_MESSAGE_LENGTH {
            // Drop the contents packet that follows, so the next read starts at a header.
            let mut scratch = [0u8; 1];
            self.recv_packet(&mut scratch)?;
            return Err(Error::Malformed(format!("length {length} over the limit")));
        }
        let contents = if length == 0 {
            Vec::new()
        } else {
            // One byte more than announced shows a packet that is too long.
            let mut buf = vec![0u8; length + 1];
            let n = self.recv_packet(&mut buf)?;
            if n == 0 {
                return Ok(Event::Closed);
            }
            if n != length {
                return Err(Error::Malformed(format!(
                    "contents of {n} bytes, header says {length}"
                )));
            }
            buf.truncate(n);
            buf
        };
        let contents = String::from_utf8(contents)
            .map_err(|_| Error::Malformed("contents are not UTF-8".to_string()))?;
        Ok(match kind {
            TYPE_TERMINATE => Event::Terminate,
            k if k < 0 => Event::Log { kind: k, contents },
            _ => Event::Message { kind, contents },
        })
    }

    fn send_packet(&self, data: &[u8]) -> io::Result<()> {
        loop {
            // SAFETY: `data` is a valid buffer for its length.
            let r = unsafe {
                libc::send(
                    self.fd.as_raw_fd(),
                    data.as_ptr() as *const libc::c_void,
                    data.len(),
                    libc::MSG_NOSIGNAL,
                )
            };
            if r >= 0 {
                return if r as usize == data.len() {
                    Ok(())
                } else {
                    Err(io::Error::new(io::ErrorKind::WriteZero, "short send"))
                };
            }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }

    /// Receive one packet; returns its real size (even when larger than `buf`), 0 on close.
    fn recv_packet(&self, buf: &mut [u8]) -> io::Result<usize> {
        loop {
            // SAFETY: `buf` is a valid buffer for its length.
            let r = unsafe {
                libc::recv(
                    self.fd.as_raw_fd(),
                    buf.as_mut_ptr() as *mut libc::c_void,
                    buf.len(),
                    libc::MSG_TRUNC,
                )
            };
            if r >= 0 {
                return Ok(r as usize);
            }
            let e = io::Error::last_os_error();
            match e.raw_os_error() {
                Some(libc::EINTR) => continue,
                // The peer vanished: the same as a close.
                Some(libc::ECONNRESET) => return Ok(0),
                _ => return Err(e),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair() -> (Endpoint, Endpoint) {
        let mut fds = [0; 2];
        // SAFETY: fds has room for two descriptors.
        let r =
            unsafe { libc::socketpair(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0, fds.as_mut_ptr()) };
        assert_eq!(r, 0);
        // SAFETY: socketpair gave us two fresh descriptors.
        unsafe {
            (
                Endpoint::from_fd(OwnedFd::from_raw_fd(fds[0])),
                Endpoint::from_fd(OwnedFd::from_raw_fd(fds[1])),
            )
        }
    }

    fn header(kind: i32, len: i32) -> [u8; 8] {
        let mut h = [0u8; 8];
        h[..4].copy_from_slice(&kind.to_ne_bytes());
        h[4..].copy_from_slice(&len.to_ne_bytes());
        h
    }

    fn malformed(r: Result<Event, Error>) -> bool {
        matches!(r, Err(Error::Malformed(_)))
    }

    #[test]
    fn round_trip_both_ways() {
        let (mut a, mut b) = pair();
        a.send(1, r#"{"cmd":"state"}"#).unwrap();
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: r#"{"cmd":"state"}"#.into()
            }
        );
        b.send(2, "größer ♞").unwrap();
        assert_eq!(
            a.recv().unwrap(),
            Event::Message {
                kind: 2,
                contents: "größer ♞".into()
            }
        );
    }

    #[test]
    fn empty_message_has_no_second_packet() {
        let (mut a, mut b) = pair();
        a.send(1, "").unwrap();
        a.send(1, "x").unwrap();
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: String::new()
            }
        );
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: "x".into()
            }
        );
    }

    #[test]
    fn large_message_passes() {
        let (mut a, mut b) = pair();
        // A seqpacket packet is capped by the socket buffer (about 200 KiB), far below the 10 MiB limit.
        let big = "a".repeat(100_000);
        let t = std::thread::spawn(move || a.send(1, &big).unwrap());
        match b.recv().unwrap() {
            Event::Message { contents, .. } => assert_eq!(contents.len(), 100_000),
            other => panic!("{other:?}"),
        }
        t.join().unwrap();
    }

    #[test]
    fn garbage_headers_are_rejected_and_the_endpoint_continues() {
        let (a, mut b) = pair();
        a.send_packet(b"abc").unwrap();
        assert!(malformed(b.recv()));
        a.send_packet(&[0xff; 20]).unwrap();
        assert!(malformed(b.recv()));
        a.send_packet(&header(1, -5)).unwrap();
        assert!(malformed(b.recv()));
        let mut a = a;
        a.send(1, "ok").unwrap();
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: "ok".into()
            }
        );
    }

    #[test]
    fn oversized_frame_is_rejected_and_its_contents_skipped() {
        let (a, mut b) = pair();
        a.send_packet(&header(1, (MAX_MESSAGE_LENGTH + 1) as i32))
            .unwrap();
        a.send_packet(&vec![b'x'; 100_000]).unwrap();
        assert!(malformed(b.recv()));
        let mut a = a;
        a.send(1, "after").unwrap();
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: "after".into()
            }
        );
        a.send_packet(&header(1, i32::MAX)).unwrap();
        a.send_packet(b"short").unwrap();
        assert!(malformed(b.recv()));
    }

    #[test]
    fn wrong_packet_sequence_is_rejected() {
        let (a, mut b) = pair();
        // The contents are shorter, then longer, than the header says.
        a.send_packet(&header(1, 10)).unwrap();
        a.send_packet(b"abc").unwrap();
        assert!(malformed(b.recv()));
        a.send_packet(&header(1, 2)).unwrap();
        a.send_packet(b"abcdef").unwrap();
        assert!(malformed(b.recv()));
        // Contents that are not UTF-8.
        a.send_packet(&header(1, 2)).unwrap();
        a.send_packet(&[0xc3, 0x28]).unwrap();
        assert!(malformed(b.recv()));
        // Two headers in a row: the second one is taken as contents of 8 bytes against 3.
        a.send_packet(&header(1, 3)).unwrap();
        a.send_packet(&header(1, 3)).unwrap();
        assert!(malformed(b.recv()));
    }

    #[test]
    fn system_messages() {
        let (mut a, mut b) = pair();
        a.send(-2, "").unwrap();
        a.send(-3, "gone").unwrap();
        a.send(-1, "").unwrap();
        assert_eq!(
            b.recv().unwrap(),
            Event::Log {
                kind: -2,
                contents: String::new()
            }
        );
        assert_eq!(
            b.recv().unwrap(),
            Event::Log {
                kind: -3,
                contents: "gone".into()
            }
        );
        assert_eq!(b.recv().unwrap(), Event::Terminate);
    }

    #[test]
    fn close_is_detected() {
        let (a, mut b) = pair();
        drop(a);
        assert_eq!(b.recv().unwrap(), Event::Closed);
    }

    #[test]
    fn close_between_header_and_contents_is_detected() {
        let (a, mut b) = pair();
        a.send_packet(&header(1, 4)).unwrap();
        drop(a);
        assert_eq!(b.recv().unwrap(), Event::Closed);
    }

    #[test]
    fn connect_reaches_a_listening_socket() {
        let dir = std::env::temp_dir().join(format!("pc-appload-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("t.sock");
        let cpath = CString::new(path.to_str().unwrap()).unwrap();
        // SAFETY: a listening seqpacket socket for the test.
        let server = unsafe {
            let raw = libc::socket(libc::AF_UNIX, libc::SOCK_SEQPACKET, 0);
            assert!(raw >= 0);
            let mut addr: libc::sockaddr_un = std::mem::zeroed();
            addr.sun_family = libc::AF_UNIX as libc::sa_family_t;
            for (d, s) in addr.sun_path.iter_mut().zip(cpath.as_bytes()) {
                *d = *s as libc::c_char;
            }
            let len = std::mem::size_of::<libc::sockaddr_un>() as libc::socklen_t;
            assert_eq!(
                libc::bind(raw, &addr as *const _ as *const libc::sockaddr, len),
                0
            );
            assert_eq!(libc::listen(raw, 1), 0);
            OwnedFd::from_raw_fd(raw)
        };
        let mut client = Endpoint::connect(path.to_str().unwrap()).unwrap();
        // SAFETY: accept on our listening socket.
        let conn = unsafe {
            libc::accept(
                server.as_raw_fd(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            )
        };
        assert!(conn >= 0);
        // SAFETY: accept returned a fresh descriptor.
        let mut peer = Endpoint::from_fd(unsafe { OwnedFd::from_raw_fd(conn) });
        client.send(1, "hi").unwrap();
        assert_eq!(
            peer.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: "hi".into()
            }
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn connect_to_a_missing_path_fails() {
        assert!(Endpoint::connect("/nonexistent/x.sock").is_err());
    }
}
