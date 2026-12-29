//! The AppLoad endpoint: the backend side of AppLoad's Unix socket.
//!
//! AppLoad listens on an `AF_UNIX`/`SOCK_SEQPACKET` socket. Each message is two packets: an
//! 8-byte header `{ int type; int messageLength; }` (native byte order, as in C), then the
//! contents (UTF-8) as one packet. We send no second packet for a message of length 0;
//! AppLoad sends an empty one, which `recv` skips.
//! Everything received is untrusted: a bad frame yields [`Error::Malformed`] and the endpoint
//! stays usable; it never panics.

use std::ffi::CString;
use std::fmt;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};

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
    /// An outgoing message is longer than the limit (10 MiB, or the socket buffer); nothing was
    /// sent.
    TooLong { length: usize, limit: usize },
    /// The socket failed; the endpoint is no longer usable.
    Io(io::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Malformed(why) => write!(f, "malformed frame: {why}"),
            Error::TooLong { length, limit } => {
                write!(f, "message of {length} bytes over the limit of {limit}")
            }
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

impl AsRawFd for Endpoint {
    fn as_raw_fd(&self) -> RawFd {
        self.fd.as_raw_fd()
    }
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

    /// Wait until a message can be read (or the peer hung up), at most `timeout`. Returns
    /// whether `recv` will not block for its first packet.
    pub fn wait_readable(&self, timeout: std::time::Duration) -> io::Result<bool> {
        let mut fds = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        let ms = timeout.as_millis().min(i32::MAX as u128) as libc::c_int;
        loop {
            // SAFETY: `fds` is one valid pollfd.
            let r = unsafe { libc::poll(&mut fds, 1, ms) };
            if r >= 0 {
                return Ok(r > 0);
            }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }

    /// Wrap an already connected `SOCK_SEQPACKET` socket (used by tests).
    pub fn from_fd(fd: OwnedFd) -> Self {
        Endpoint { fd }
    }

    /// Send one message: header packet, then contents packet. A message with empty contents
    /// has **no** second packet: AppLoad reads contents only when the length is above 0 and
    /// would take an empty packet for the next header (and then drop the connection).
    ///
    /// The 10 MiB limit applies to sending too. A seqpacket packet must also fit the socket's
    /// send buffer (about 200 KiB by default), or the kernel refuses it with `EMSGSIZE` after
    /// the header went out and the peer would lose sync; such a message is refused up front
    /// with [`Error::TooLong`] and nothing is sent.
    pub fn send(&mut self, kind: i32, contents: &str) -> Result<(), Error> {
        let bytes = contents.as_bytes();
        let limit = self.max_send_length();
        if bytes.len() > limit {
            return Err(Error::TooLong {
                length: bytes.len(),
                limit,
            });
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

    /// The longest contents `send` accepts: the protocol limit, or less when the socket's
    /// send buffer is smaller.
    fn max_send_length(&self) -> usize {
        let mut size: libc::c_int = 0;
        let mut len = std::mem::size_of::<libc::c_int>() as libc::socklen_t;
        // SAFETY: `size` and `len` are valid for the call.
        let r = unsafe {
            libc::getsockopt(
                self.fd.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_SNDBUF,
                &mut size as *mut libc::c_int as *mut libc::c_void,
                &mut len,
            )
        };
        if r != 0 || size <= 0 {
            return MAX_MESSAGE_LENGTH;
        }
        // Room for the kernel's per-packet overhead.
        MAX_MESSAGE_LENGTH.min((size as usize).saturating_sub(1024))
    }

    /// Receive the next message or system event.
    ///
    /// A frame is a header packet followed by one contents packet (AppLoad sends the contents
    /// packet even when it is empty, so a length-0 header is followed by an empty packet). An
    /// empty packet where a header is expected is such an empty contents packet: it is skipped,
    /// and is never taken for a close (on `SOCK_SEQPACKET` `recv` returns 0 for both).
    pub fn recv(&mut self) -> Result<Event, Error> {
        Ok(self.recv_inner(true)?.unwrap_or(Event::Closed))
    }

    /// Like [`Endpoint::recv`], but never waits for a header: when only an empty packet (or
    /// nothing) is there, it returns `None` at once. For a loop that has other work to do, after
    /// `wait_readable` said yes: an empty packet makes the socket readable, and skipping it must
    /// not leave the loop blocked until the next header. (The contents packet that follows a
    /// header is waited for: the peer sends both together.)
    pub fn try_recv(&mut self) -> Result<Option<Event>, Error> {
        self.recv_inner(false)
    }

    fn recv_inner(&mut self, wait: bool) -> Result<Option<Event>, Error> {
        let mut header = [0u8; HEADER_LENGTH];
        let n = loop {
            let packet = match self.recv_packet(&mut header, !wait) {
                Err(e) if !wait && e.kind() == io::ErrorKind::WouldBlock => return Ok(None),
                other => other?,
            };
            match packet {
                Packet::Eof => return Ok(Some(Event::Closed)),
                Packet::Empty if wait => continue,
                Packet::Empty => return Ok(None),
                Packet::Data(n) => break n,
            }
        };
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
            // A frame is assumed to be header + contents: drop the contents packet that
            // follows, so the next read starts at a header. Without one, the peer closed.
            let mut scratch = [0u8; 1];
            if let Packet::Eof = self.recv_packet(&mut scratch, false)? {
                return Ok(Some(Event::Closed));
            }
            return Err(Error::Malformed(format!("length {length} over the limit")));
        }
        let contents = if length == 0 {
            // The empty contents packet, if it has not arrived yet, is skipped above.
            Vec::new()
        } else {
            // One byte more than announced shows a packet that is too long.
            let mut buf = vec![0u8; length + 1];
            let n = match self.recv_packet(&mut buf, false)? {
                Packet::Eof => return Ok(Some(Event::Closed)),
                Packet::Empty => 0,
                Packet::Data(n) => n,
            };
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
        Ok(Some(match kind {
            TYPE_TERMINATE => Event::Terminate,
            k if k < 0 => Event::Log { kind: k, contents },
            _ => Event::Message { kind, contents },
        }))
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

    /// Receive one packet; `Data` carries its real size (even when larger than `buf`).
    fn recv_packet(&self, buf: &mut [u8], dont_wait: bool) -> io::Result<Packet> {
        let flags = libc::MSG_TRUNC | if dont_wait { libc::MSG_DONTWAIT } else { 0 };
        loop {
            let r = self.recv_flags(buf, flags);
            match r {
                Ok(0) => {
                    // 0 is an empty packet or the end of the stream. While the peer is open (no
                    // hang-up, no half-close) it can only be an empty packet. After a hang-up,
                    // data still queued behind it shows it was an empty packet; nothing queued
                    // means the end. (Empty packets queued right before a hang-up count as the
                    // end.)
                    if !self.peer_hung_up()? {
                        return Ok(Packet::Empty);
                    }
                    let mut probe = [0u8; 1];
                    let flags = libc::MSG_PEEK | libc::MSG_DONTWAIT | libc::MSG_TRUNC;
                    return match self.recv_flags(&mut probe, flags) {
                        Ok(0) => Ok(Packet::Eof),
                        Ok(_) => Ok(Packet::Empty),
                        Err(e) if e.kind() == io::ErrorKind::WouldBlock => Ok(Packet::Eof),
                        Err(e) if e.raw_os_error() == Some(libc::ECONNRESET) => Ok(Packet::Eof),
                        Err(e) => Err(e),
                    };
                }
                Ok(n) => return Ok(Packet::Data(n)),
                // The peer vanished: the same as a close.
                Err(e) if e.raw_os_error() == Some(libc::ECONNRESET) => return Ok(Packet::Eof),
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => return Err(e),
            }
        }
    }

    fn peer_hung_up(&self) -> io::Result<bool> {
        let mut p = libc::pollfd {
            fd: self.fd.as_raw_fd(),
            events: libc::POLLIN | libc::POLLRDHUP,
            revents: 0,
        };
        loop {
            // SAFETY: one valid pollfd.
            let r = unsafe { libc::poll(&mut p, 1, 0) };
            if r >= 0 {
                return Ok(p.revents & (libc::POLLHUP | libc::POLLERR | libc::POLLRDHUP) != 0);
            }
            let e = io::Error::last_os_error();
            if e.kind() != io::ErrorKind::Interrupted {
                return Err(e);
            }
        }
    }

    fn recv_flags(&self, buf: &mut [u8], flags: libc::c_int) -> io::Result<usize> {
        // SAFETY: `buf` is a valid buffer for its length.
        let r = unsafe {
            libc::recv(
                self.fd.as_raw_fd(),
                buf.as_mut_ptr() as *mut libc::c_void,
                buf.len(),
                flags,
            )
        };
        if r >= 0 {
            Ok(r as usize)
        } else {
            Err(io::Error::last_os_error())
        }
    }
}

/// One received packet.
enum Packet {
    Data(usize),
    /// A packet of 0 bytes (the peer is still there).
    Empty,
    /// The peer closed the socket.
    Eof,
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
        // A seqpacket packet is capped by the socket buffer (about 200 KiB), far below the 10 MiB
        // limit.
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

    fn raw_empty_packet(e: &Endpoint) {
        // SAFETY: a zero-length send needs no buffer.
        let r = unsafe { libc::send(e.fd.as_raw_fd(), std::ptr::null(), 0, libc::MSG_NOSIGNAL) };
        assert_eq!(r, 0);
    }

    #[test]
    fn try_recv_does_not_wait_behind_an_empty_packet() {
        let (a, mut b) = pair();
        // Nothing at all, then only an empty packet: both return at once.
        assert_eq!(b.try_recv().unwrap(), None);
        raw_empty_packet(&a);
        assert_eq!(b.try_recv().unwrap(), None);
        // A message behind it is delivered as usual, a length-0 one with its empty contents.
        a.send_packet(&header(1, 1)).unwrap();
        a.send_packet(b"x").unwrap();
        assert_eq!(
            b.try_recv().unwrap(),
            Some(Event::Message {
                kind: 1,
                contents: "x".into()
            })
        );
        a.send_packet(&header(7, 0)).unwrap();
        raw_empty_packet(&a);
        assert_eq!(
            b.try_recv().unwrap(),
            Some(Event::Message {
                kind: 7,
                contents: String::new()
            })
        );
        assert_eq!(b.try_recv().unwrap(), None);
    }

    #[test]
    fn empty_packet_is_not_a_close() {
        let (a, mut b) = pair();
        // Alone, then between messages, then as AppLoad sends a length-0 message: header + empty.
        raw_empty_packet(&a);
        a.send_packet(&header(1, 1)).unwrap();
        a.send_packet(b"x").unwrap();
        raw_empty_packet(&a);
        raw_empty_packet(&a);
        a.send_packet(&header(7, 0)).unwrap();
        raw_empty_packet(&a);
        a.send_packet(&header(8, 1)).unwrap();
        a.send_packet(b"y").unwrap();
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: "x".into()
            }
        );
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 7,
                contents: String::new()
            }
        );
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 8,
                contents: "y".into()
            }
        );
        // A real close after empty packets is still a close.
        raw_empty_packet(&a);
        drop(a);
        assert_eq!(b.recv().unwrap(), Event::Closed);
        assert_eq!(b.recv().unwrap(), Event::Closed);
    }

    #[test]
    fn empty_packet_then_data_then_close_delivers_the_data() {
        let (a, mut b) = pair();
        raw_empty_packet(&a);
        a.send_packet(&header(1, 2)).unwrap();
        a.send_packet(b"hi").unwrap();
        drop(a);
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 1,
                contents: "hi".into()
            }
        );
        assert_eq!(b.recv().unwrap(), Event::Closed);
    }

    #[test]
    fn half_shut_peer_is_a_close_and_does_not_spin() {
        let (a, mut b) = pair();
        // SAFETY: shutdown on our own socket.
        assert_eq!(
            unsafe { libc::shutdown(a.fd.as_raw_fd(), libc::SHUT_WR) },
            0
        );
        let t = std::thread::spawn(move || {
            assert_eq!(b.recv().unwrap(), Event::Closed);
            assert_eq!(b.recv().unwrap(), Event::Closed);
        });
        let start = std::time::Instant::now();
        while !t.is_finished() {
            assert!(start.elapsed().as_secs() < 5, "recv does not return");
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        t.join().unwrap();
        drop(a);
    }

    #[test]
    fn empty_packet_where_contents_are_expected_is_malformed() {
        let (a, mut b) = pair();
        a.send_packet(&header(1, 3)).unwrap();
        raw_empty_packet(&a);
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
    fn oversized_header_without_contents_then_close() {
        let (a, mut b) = pair();
        a.send_packet(&header(1, (MAX_MESSAGE_LENGTH + 1) as i32))
            .unwrap();
        drop(a);
        assert_eq!(b.recv().unwrap(), Event::Closed);
    }

    #[test]
    fn length_at_the_limit_with_short_contents_is_rejected() {
        let (a, mut b) = pair();
        a.send_packet(&header(1, MAX_MESSAGE_LENGTH as i32))
            .unwrap();
        a.send_packet(b"short").unwrap();
        match b.recv() {
            Err(Error::Malformed(why)) => assert!(why.contains("contents of 5 bytes"), "{why}"),
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn sending_over_the_limit_is_too_long_and_sends_nothing() {
        let (mut a, mut b) = pair();
        let big = "a".repeat(MAX_MESSAGE_LENGTH + 1);
        assert!(matches!(a.send(1, &big), Err(Error::TooLong { .. })));
        // A message over what the socket buffer takes is refused the same way.
        let small: libc::c_int = 4096;
        // SAFETY: setting an int option on our socket.
        let r = unsafe {
            libc::setsockopt(
                a.fd.as_raw_fd(),
                libc::SOL_SOCKET,
                libc::SO_SNDBUF,
                &small as *const libc::c_int as *const libc::c_void,
                std::mem::size_of::<libc::c_int>() as libc::socklen_t,
            )
        };
        assert_eq!(r, 0);
        assert!(matches!(
            a.send(1, &"b".repeat(100_000)),
            Err(Error::TooLong { .. })
        ));
        // Nothing went out: the next message arrives first and in sync.
        a.send(2, "fine").unwrap();
        assert_eq!(
            b.recv().unwrap(),
            Event::Message {
                kind: 2,
                contents: "fine".into()
            }
        );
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
