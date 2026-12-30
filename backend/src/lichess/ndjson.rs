//! The NDJSON stream reader. It turns bytes into lines and lines into JSON objects, and it
//! survives anything the other end sends: lines in parts, lines over the limit, bytes that are not
//! UTF-8, JSON of the wrong shape, silence.

use std::io::{self, Read};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::client::NetError;

/// One line is at most this long (without its newline); a longer one is dropped.
pub const MAX_LINE_BYTES: usize = 64 * 1024;

/// This many bad lines in a row fail the stream.
pub const MAX_BAD_IN_A_ROW: u32 = 10;

const CHUNK: usize = 8 * 1024;

/// What the reader hands over.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    /// A line that is a JSON object.
    Line(Value),
    /// An empty line.
    Keepalive,
    /// A read timeout: nothing arrived, the caller may look at its own flags (the `stop` flag is
    /// looked at by the reader itself).
    Tick,
    /// The other end closed the stream.
    Closed,
}

pub struct NdjsonReader<R: Read> {
    inner: R,
    stop: Arc<AtomicBool>,
    idle_limit: Option<Duration>,
    last_byte: Instant,
    /// Bytes read and not yet looked at, from `pos`.
    chunk: Vec<u8>,
    pos: usize,
    /// The start of a line that has not ended yet; kept across timeouts.
    partial: Vec<u8>,
    /// The line being read is over the limit: its bytes are skipped up to its newline.
    overflow: bool,
    bad_in_a_row: u32,
    dropped: u64,
    last_line_len: usize,
    eof: bool,
}

impl<R: Read> NdjsonReader<R> {
    pub fn new(inner: R, stop: Arc<AtomicBool>, idle_limit: Option<Duration>) -> NdjsonReader<R> {
        NdjsonReader {
            inner,
            stop,
            idle_limit,
            last_byte: Instant::now(),
            chunk: Vec::new(),
            pos: 0,
            partial: Vec::new(),
            overflow: false,
            bad_in_a_row: 0,
            dropped: 0,
            last_line_len: 0,
            eof: false,
        }
    }

    /// The size in bytes of the last line returned as [`Item::Line`] (for the inbox budget).
    pub fn last_line_len(&self) -> usize {
        self.last_line_len
    }

    /// How many lines were dropped so far (for tests and counters; never their text).
    pub fn dropped_lines(&self) -> u64 {
        self.dropped
    }

    /// The next item. Errors end the stream: [`NetError::Cancelled`] (the `stop` flag),
    /// [`NetError::Idle`], [`NetError::Malformed`] (ten bad lines in a row) and the error class of
    /// a failed read.
    pub fn next_item(&mut self) -> Result<Item, NetError> {
        loop {
            if self.stop.load(Ordering::Relaxed) {
                return Err(NetError::Cancelled);
            }
            if let Some(item) = self.take_line()? {
                return Ok(item);
            }
            if self.eof {
                // A last line without a newline is not complete; it is dropped.
                return Ok(Item::Closed);
            }
            if self.idle() {
                return Err(NetError::Idle);
            }
            self.fill()?;
            if self.stop.load(Ordering::Relaxed) {
                return Err(NetError::Cancelled);
            }
            if self.chunk.is_empty() && !self.eof {
                // A timeout.
                if self.idle() {
                    return Err(NetError::Idle);
                }
                return Ok(Item::Tick);
            }
        }
    }

    /// No line has ended for the idle limit.
    fn idle(&self) -> bool {
        self.idle_limit
            .is_some_and(|limit| self.last_byte.elapsed() >= limit)
    }

    /// Read more bytes into `chunk` (replacing it; it was used up). A timeout leaves it empty.
    fn fill(&mut self) -> Result<(), NetError> {
        self.chunk.clear();
        self.pos = 0;
        let mut buf = [0u8; CHUNK];
        loop {
            match self.inner.read(&mut buf) {
                Ok(0) => {
                    self.eof = true;
                    return Ok(());
                }
                Ok(n) => {
                    self.chunk.extend_from_slice(buf.get(..n).unwrap_or(&[]));
                    return Ok(());
                }
                Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
                Err(e) => {
                    return match NetError::from_stream_io(&e) {
                        NetError::Timeout => Ok(()),
                        other => Err(other),
                    };
                }
            }
        }
    }

    /// Find the next complete line in `chunk` and classify it. `Ok(None)` when the chunk holds no
    /// more complete line.
    fn take_line(&mut self) -> Result<Option<Item>, NetError> {
        loop {
            let rest = self.chunk.get(self.pos..).unwrap_or(&[]);
            if rest.is_empty() {
                return Ok(None);
            }
            let newline = rest.iter().position(|&b| b == b'\n');
            let piece_len = newline.unwrap_or(rest.len());
            let piece = rest.get(..piece_len).unwrap_or(&[]);
            if !self.overflow {
                if self.partial.len() + piece.len() > MAX_LINE_BYTES + 1 {
                    // +1: a trailing `\r` is not part of the limit.
                    self.overflow = true;
                    self.partial.clear();
                } else {
                    self.partial.extend_from_slice(piece);
                }
            }
            self.pos += piece_len + usize::from(newline.is_some());
            if newline.is_none() {
                return Ok(None);
            }
            // Only a finished line (a keepalive newline too) proves that the other end is alive:
            // a trickle of bytes without a newline does not.
            self.last_byte = Instant::now();
            let overflowed = std::mem::take(&mut self.overflow);
            let line = std::mem::take(&mut self.partial);
            if let Some(item) = self.classify(&line, overflowed)? {
                return Ok(Some(item));
            }
        }
    }

    /// `Ok(None)` for a bad line (dropped); an error after ten in a row.
    fn classify(&mut self, line: &[u8], overflowed: bool) -> Result<Option<Item>, NetError> {
        let line = line.strip_suffix(b"\r").unwrap_or(line);
        if !overflowed && line.is_empty() {
            return Ok(Some(Item::Keepalive));
        }
        let parsed = if overflowed || line.len() > MAX_LINE_BYTES {
            None
        } else {
            std::str::from_utf8(line)
                .ok()
                .and_then(|s| serde_json::from_str::<Value>(s).ok())
                .filter(Value::is_object)
        };
        match parsed {
            Some(v) => {
                self.bad_in_a_row = 0;
                self.last_line_len = line.len();
                Ok(Some(Item::Line(v)))
            }
            None => {
                self.dropped += 1;
                self.bad_in_a_row += 1;
                if self.bad_in_a_row >= MAX_BAD_IN_A_ROW {
                    Err(NetError::Malformed)
                } else {
                    Ok(None)
                }
            }
        }
    }
}

#[cfg(test)]
#[allow(clippy::indexing_slicing)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    /// A reader that returns scripted pieces, with `None` as a read timeout.
    struct Script(VecDeque<Option<Vec<u8>>>);

    impl Read for Script {
        fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
            match self.0.pop_front() {
                None => Ok(0),
                Some(None) => Err(io::Error::other(ureq::Error::Timeout(
                    ureq::Timeout::PerRead,
                ))),
                Some(Some(bytes)) => {
                    let n = bytes.len().min(buf.len());
                    buf[..n].copy_from_slice(&bytes[..n]);
                    if n < bytes.len() {
                        self.0.push_front(Some(bytes[n..].to_vec()));
                    }
                    Ok(n)
                }
            }
        }
    }

    fn reader(pieces: Vec<Option<&[u8]>>) -> NdjsonReader<Script> {
        let s = Script(pieces.into_iter().map(|p| p.map(<[u8]>::to_vec)).collect());
        NdjsonReader::new(s, Arc::new(AtomicBool::new(false)), None)
    }

    fn drain(r: &mut NdjsonReader<Script>) -> Result<Vec<Item>, NetError> {
        let mut out = Vec::new();
        loop {
            match r.next_item()? {
                Item::Closed => return Ok(out),
                Item::Tick => {}
                i => out.push(i),
            }
        }
    }

    fn obj(s: &str) -> Item {
        Item::Line(serde_json::from_str(s).expect("json"))
    }

    #[test]
    fn lines_keepalives_and_crlf() {
        let mut r = reader(vec![Some(b"{\"a\":1}\n\n{\"b\":2}\r\n")]);
        assert_eq!(
            drain(&mut r),
            Ok(vec![obj("{\"a\":1}"), Item::Keepalive, obj("{\"b\":2}")])
        );
    }

    #[test]
    fn a_line_in_two_parts_across_timeouts_is_one_line() {
        let mut r = reader(vec![
            Some(b"{\"type\":\"gam"),
            None,
            None,
            None,
            Some(b"eState\"}\n"),
        ]);
        assert_eq!(drain(&mut r), Ok(vec![obj("{\"type\":\"gameState\"}")]));
    }

    #[test]
    fn many_lines_in_one_read_come_out_one_by_one() {
        let mut r = reader(vec![Some(b"{\"n\":1}\n{\"n\":2}\n{\"n\":3}\n{\"n\":4")]);
        assert_eq!(drain(&mut r).map(|v| v.len()), Ok(3));
    }

    #[test]
    fn hostile_lines_are_dropped_and_the_next_good_line_survives() {
        let mut big = vec![b'x'; 100 * 1024];
        big.push(b'\n');
        let mut r = reader(vec![
            Some(&big),
            Some(b"\xff\xfe{\"a\":1}\n"),
            Some(b"[1,2]\n"),
            Some(b"{\"a\":\n"),
            Some(b"null\n"),
            Some(b"7\n"),
            Some(b"\"text\"\n"),
            Some(b"{\"ok\":true}\n"),
        ]);
        assert_eq!(drain(&mut r), Ok(vec![obj("{\"ok\":true}")]));
        assert_eq!(r.dropped_lines(), 7);
    }

    #[test]
    fn a_line_at_the_limit_is_kept_and_one_byte_over_is_dropped() {
        let pad = |n: usize| format!("{{\"k\":\"{}\"}}\n", "a".repeat(n - 8));
        let ok = pad(MAX_LINE_BYTES);
        let over = pad(MAX_LINE_BYTES + 1);
        let mut r = reader(vec![Some(ok.as_bytes()), Some(over.as_bytes())]);
        let items = drain(&mut r).expect("no error");
        assert_eq!(items.len(), 1);
        assert_eq!(r.dropped_lines(), 1);
    }

    #[test]
    fn a_giant_line_is_never_held_in_memory() {
        let junk = vec![b'z'; 1024 * 1024];
        let mut pieces: Vec<Option<&[u8]>> = (0..50).map(|_| Some(junk.as_slice())).collect();
        pieces.push(Some(b"\n{\"a\":1}\n"));
        let mut r = reader(pieces);
        // Only the first call is of interest: the buffer must stay bounded while it skips.
        assert_eq!(r.next_item(), Ok(Item::Line(serde_json::json!({"a": 1}))));
        assert!(r.partial.capacity() <= 2 * MAX_LINE_BYTES + CHUNK);
    }

    #[test]
    fn ten_bad_lines_in_a_row_fail_the_stream_but_a_good_line_resets_the_count() {
        let mut pieces: Vec<Option<&[u8]>> = Vec::new();
        for _ in 0..9 {
            pieces.push(Some(b"null\n"));
        }
        pieces.push(Some(b"{\"a\":1}\n"));
        for _ in 0..9 {
            pieces.push(Some(b"null\n"));
        }
        pieces.push(Some(b"{\"a\":2}\n"));
        let mut r = reader(pieces);
        assert_eq!(drain(&mut r).map(|v| v.len()), Ok(2));

        let mut r = reader(vec![Some(&b"null\n".repeat(10))]);
        assert_eq!(drain(&mut r), Err(NetError::Malformed));
    }

    #[test]
    fn deeply_nested_json_is_a_bad_line_not_a_crash() {
        let deep = format!("{}{}\n", "[".repeat(100_000), "]".repeat(100_000));
        let mut r = reader(vec![Some(deep.as_bytes()), Some(b"{\"a\":1}\n")]);
        assert_eq!(drain(&mut r).map(|v| v.len()), Ok(1));
    }

    #[test]
    fn a_line_cut_by_the_end_of_the_stream_is_dropped() {
        let mut r = reader(vec![Some(b"{\"a\":1}\n{\"b\":")]);
        assert_eq!(drain(&mut r), Ok(vec![obj("{\"a\":1}")]));
    }

    #[test]
    fn the_stop_flag_ends_the_stream_at_the_next_timeout() {
        let stop = Arc::new(AtomicBool::new(false));
        let s = Script(VecDeque::from(vec![None, None, None]));
        let mut r = NdjsonReader::new(s, stop.clone(), None);
        assert_eq!(r.next_item(), Ok(Item::Tick));
        stop.store(true, Ordering::Relaxed);
        assert_eq!(r.next_item(), Err(NetError::Cancelled));
    }

    #[test]
    fn silence_for_the_idle_limit_fails_the_stream() {
        let s = Script(VecDeque::from(vec![None, None, None]));
        let mut r = NdjsonReader::new(
            s,
            Arc::new(AtomicBool::new(false)),
            Some(Duration::from_millis(30)),
        );
        assert_eq!(r.next_item(), Ok(Item::Tick));
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(r.next_item(), Err(NetError::Idle));
    }

    /// A trickle of bytes without a newline is not life: the idle limit still trips.
    #[test]
    fn a_trickle_without_a_newline_still_trips_idle() {
        let pieces: Vec<Option<Vec<u8>>> = (0..30).map(|_| Some(b"x".to_vec())).collect();
        let mut r = NdjsonReader::new(
            Script(VecDeque::from(pieces)),
            Arc::new(AtomicBool::new(false)),
            Some(Duration::from_millis(30)),
        );
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(r.next_item(), Err(NetError::Idle));
    }

    /// A keepalive newline is life.
    #[test]
    fn a_keepalive_line_refreshes_the_idle_timer() {
        let s = Script(VecDeque::from(vec![Some(b"\n".to_vec()), None]));
        let mut r = NdjsonReader::new(
            s,
            Arc::new(AtomicBool::new(false)),
            Some(Duration::from_millis(60)),
        );
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(r.next_item(), Ok(Item::Keepalive));
        std::thread::sleep(Duration::from_millis(40));
        assert_eq!(
            r.next_item(),
            Ok(Item::Tick),
            "80 ms since start, 40 since the keepalive"
        );
    }

    #[test]
    fn a_read_error_is_an_error_class() {
        struct Broken;
        impl Read for Broken {
            fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
                Err(io::Error::from(io::ErrorKind::ConnectionReset))
            }
        }
        let mut r = NdjsonReader::new(Broken, Arc::new(AtomicBool::new(false)), None);
        assert_eq!(r.next_item(), Err(NetError::Unreachable));
    }
}
