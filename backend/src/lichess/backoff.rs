//! The reconnect delays of a stream: 1, 2, 4, 8, 16, then 30 s (times the base of the timings),
//! ±20 % jitter, back to the start once a stream stayed up for 60 s. Pure: the time and the
//! jitter are arguments, so a test needs no clock and no randomness.

use std::time::{Duration, Instant};

/// A stream that stayed up this long starts again at the first delay.
pub const STABLE_AFTER: Duration = Duration::from_secs(60);

/// The delay after `attempt` failures in a row (0 = the first), without jitter. `base` is 1 s on
/// the tablet; tests make it short, and the 30 s cap scales with it.
pub fn delay(attempt: u32, base: Duration) -> Duration {
    let steps = 1u32 << attempt.min(4); // 1, 2, 4, 8, 16
    if attempt >= 5 {
        base * 30
    } else {
        base * steps
    }
}

/// `delay` with jitter: `unit` in `-1.0 ..= 1.0` gives -20 % .. +20 %. Values outside are clamped.
pub fn with_jitter(delay: Duration, unit: f64) -> Duration {
    let unit = if unit.is_finite() {
        unit.clamp(-1.0, 1.0)
    } else {
        0.0
    };
    delay.mul_f64(1.0 + 0.2 * unit)
}

/// A random number in `-1.0 ..= 1.0` from the system's generator (`0.0` if it fails).
pub fn random_unit() -> f64 {
    use ring::rand::{SecureRandom, SystemRandom};
    let mut b = [0u8; 4];
    match SystemRandom::new().fill(&mut b) {
        Ok(()) => f64::from(u32::from_le_bytes(b)) / f64::from(u32::MAX) * 2.0 - 1.0,
        Err(_) => 0.0,
    }
}

/// The state of one stream's reconnecting.
#[derive(Debug, Clone, Default)]
pub struct Backoff {
    attempt: u32,
    due: Option<Instant>,
    up_since: Option<Instant>,
}

impl Backoff {
    pub fn new() -> Backoff {
        Backoff::default()
    }

    /// The stream is connected (`Opened`).
    pub fn connected(&mut self, now: Instant) {
        self.due = None;
        self.up_since = Some(now);
    }

    /// The stream failed or closed: when to try again. A stream that stayed up for
    /// [`STABLE_AFTER`] starts from the first delay.
    pub fn failed(&mut self, now: Instant, base: Duration, jitter_unit: f64) -> Instant {
        if self
            .up_since
            .take()
            .is_some_and(|up| now.duration_since(up) >= STABLE_AFTER)
        {
            self.attempt = 0;
        }
        let wait = with_jitter(delay(self.attempt, base), jitter_unit);
        self.attempt = self.attempt.saturating_add(1);
        let due = now + wait;
        self.due = Some(due);
        due
    }

    /// Try again at once (a stream that the server ended): the next failure still counts.
    pub fn retry_now(&mut self, now: Instant) {
        self.up_since = None;
        self.due = Some(now);
    }

    pub fn is_due(&self, now: Instant) -> bool {
        self.due.is_some_and(|d| d <= now)
    }

    /// The retry was started: nothing is waiting any more.
    pub fn started(&mut self) {
        self.due = None;
    }

    /// How long until the retry, if one is waiting.
    pub fn due_in(&self, now: Instant) -> Option<Duration> {
        self.due.map(|d| d.saturating_duration_since(now))
    }

    pub fn attempts(&self) -> u32 {
        self.attempt
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn the_table_is_1_2_4_8_16_then_30_seconds() {
        let got: Vec<u64> = (0..9).map(|a| delay(a, S).as_secs()).collect();
        assert_eq!(got, [1, 2, 4, 8, 16, 30, 30, 30, 30]);
        assert_eq!(delay(u32::MAX, S), S * 30);
        assert_eq!(
            delay(2, Duration::from_millis(20)),
            Duration::from_millis(80)
        );
        assert_eq!(
            delay(7, Duration::from_millis(20)),
            Duration::from_millis(600)
        );
    }

    #[test]
    fn jitter_is_within_20_percent_and_never_panics() {
        let d = Duration::from_secs(10);
        assert_eq!(with_jitter(d, -1.0), Duration::from_secs(8));
        assert_eq!(with_jitter(d, 0.0), d);
        assert_eq!(with_jitter(d, 1.0), Duration::from_secs(12));
        assert_eq!(with_jitter(d, 5.0), Duration::from_secs(12));
        assert_eq!(with_jitter(d, f64::NAN), d);
        for _ in 0..100 {
            let u = random_unit();
            assert!((-1.0..=1.0).contains(&u), "{u}");
        }
    }

    #[test]
    fn failures_in_a_row_climb_and_a_minute_up_resets() {
        let t0 = Instant::now();
        let mut b = Backoff::new();
        let mut now = t0;
        let mut waits = Vec::new();
        for _ in 0..7 {
            let due = b.failed(now, S, 0.0);
            waits.push(due.duration_since(now).as_secs());
            now = due;
        }
        assert_eq!(waits, [1, 2, 4, 8, 16, 30, 30]);
        assert_eq!(b.attempts(), 7);

        // Up for 59 s: no reset. Up for 60 s: reset.
        b.connected(now);
        let due = b.failed(now + Duration::from_secs(59), S, 0.0);
        assert_eq!(
            due.duration_since(now + Duration::from_secs(59)).as_secs(),
            30
        );
        b.connected(now);
        let at = now + Duration::from_secs(60);
        let due = b.failed(at, S, 0.0);
        assert_eq!(due.duration_since(at).as_secs(), 1);
    }

    #[test]
    fn due_in_and_is_due_follow_the_clock() {
        let t0 = Instant::now();
        let mut b = Backoff::new();
        assert_eq!(b.due_in(t0), None);
        b.failed(t0, S, 0.0);
        assert!(!b.is_due(t0));
        assert_eq!(b.due_in(t0), Some(S));
        assert!(b.is_due(t0 + S));
        assert_eq!(b.due_in(t0 + S * 5), Some(Duration::ZERO));
        b.started();
        assert_eq!(b.due_in(t0), None);
    }

    #[test]
    fn a_stream_the_server_ended_is_retried_at_once() {
        let t0 = Instant::now();
        let mut b = Backoff::new();
        b.connected(t0);
        b.retry_now(t0 + S);
        assert!(b.is_due(t0 + S));
        assert_eq!(b.attempts(), 0);
    }
}
