//! Pure timing rules of the network code, with the clocks passed in: the rate gate (`429`), the
//! sleep detector and the watchdogs. Tests need no sleeping.

use std::collections::HashMap;
use std::time::{Duration, Instant, SystemTime};

use super::net::StreamKind;

/// After a `429` nothing is sent for at least this long.
pub const MIN_WAIT: Duration = Duration::from_secs(60);
/// … and never for longer than this, whatever `Retry-After` says.
pub const MAX_WAIT: Duration = Duration::from_secs(10 * 60);

/// A wall-clock step that exceeds the monotonic step by more than this is a sleep.
pub const SLEEP_THRESHOLD: Duration = Duration::from_secs(3);
/// A suspect stream that delivers nothing for this long is restarted.
pub const SUSPECT_WINDOW: Duration = Duration::from_secs(10);

// ---- the rate gate ----

/// Lichess answered `429`: no request of any kind starts until the gate opens.
#[derive(Debug, Clone, Default)]
pub struct RateGate {
    closed_until: Option<Instant>,
}

impl RateGate {
    pub fn new() -> RateGate {
        RateGate::default()
    }

    /// A `429` came, with the `Retry-After` seconds if Lichess sent them: close the gate for
    /// `max(60 s, Retry-After)`, at most 10 minutes. A later `429` can only move the end further.
    pub fn on_too_many_requests(&mut self, now: Instant, retry_after_secs: Option<u64>) {
        let wait = Duration::from_secs(retry_after_secs.unwrap_or(0)).clamp(MIN_WAIT, MAX_WAIT);
        let until = now + wait;
        self.closed_until = Some(self.closed_until.map_or(until, |c| c.max(until)));
    }

    pub fn is_open(&self, now: Instant) -> bool {
        self.remaining(now).is_none()
    }

    /// How long the gate stays closed, or `None` when it is open.
    pub fn remaining(&self, now: Instant) -> Option<Duration> {
        self.closed_until
            .and_then(|c| c.checked_duration_since(now))
            .filter(|d| !d.is_zero())
    }

    /// The text for the screen while the gate is closed (minutes rounded up).
    pub fn text(&self, now: Instant) -> Option<String> {
        self.remaining(now)
            .map(|d| crate::texts::rate_limited(minutes_up(d)))
    }
}

/// Whole minutes, rounded up, at least 1.
pub fn minutes_up(d: Duration) -> u64 {
    d.as_secs().div_ceil(60).max(1)
}

// ---- sleep ----

/// Notices that the tablet slept: on Linux `CLOCK_MONOTONIC` stops in suspend and the wall clock
/// does not, so the wall step exceeds the monotonic step by the time asleep.
#[derive(Debug, Clone)]
pub struct SleepDetector {
    last_wall: SystemTime,
    last_mono: Instant,
    slept: Duration,
}

impl SleepDetector {
    pub fn new(wall: SystemTime, mono: Instant) -> SleepDetector {
        SleepDetector {
            last_wall: wall,
            last_mono: mono,
            slept: Duration::ZERO,
        }
    }

    /// Call once per loop turn. `Some(excess)` when more than [`SLEEP_THRESHOLD`] of wall time
    /// passed beyond the monotonic time (a wall clock that went back counts as no excess).
    pub fn observe(&mut self, wall: SystemTime, mono: Instant) -> Option<Duration> {
        let wall_step = wall
            .duration_since(self.last_wall)
            .unwrap_or(Duration::ZERO);
        let mono_step = mono.saturating_duration_since(self.last_mono);
        self.last_wall = wall;
        self.last_mono = mono;
        let excess = wall_step.saturating_sub(mono_step);
        if excess > SLEEP_THRESHOLD {
            self.slept = self.slept.saturating_add(excess);
            Some(excess)
        } else {
            None
        }
    }

    /// The total time slept; the interpolated clocks subtract it.
    pub fn slept(&self) -> Duration {
        self.slept
    }
}

// ---- watchdogs ----

/// Streams that may be dead after a sleep. Each has [`SUSPECT_WINDOW`] to deliver a line (a
/// keepalive counts); one that does not is due for a restart.
#[derive(Debug, Clone, Default)]
pub struct SuspectSet {
    deadlines: HashMap<StreamKind, Instant>,
}

impl SuspectSet {
    pub fn new() -> SuspectSet {
        SuspectSet::default()
    }

    /// After a sleep: every stream in `kinds` becomes suspect (its window starts over).
    pub fn mark(&mut self, kinds: impl IntoIterator<Item = StreamKind>, now: Instant) {
        for k in kinds {
            self.deadlines.insert(k, now + SUSPECT_WINDOW);
        }
    }

    /// A line or a keepalive arrived on `kind`: it is alive.
    pub fn alive(&mut self, kind: StreamKind) {
        self.deadlines.remove(&kind);
    }

    /// The streams whose window ended without a line; they leave the set.
    pub fn expired(&mut self, now: Instant) -> Vec<StreamKind> {
        let dead: Vec<StreamKind> = self
            .deadlines
            .iter()
            .filter(|(_, d)| **d <= now)
            .map(|(k, _)| *k)
            .collect();
        for k in &dead {
            self.deadlines.remove(k);
        }
        dead
    }

    pub fn next_due(&self, now: Instant) -> Option<Duration> {
        self.deadlines
            .values()
            .map(|d| d.saturating_duration_since(now))
            .min()
    }

    pub fn is_suspect(&self, kind: StreamKind) -> bool {
        self.deadlines.contains_key(&kind)
    }
}

/// The idle watchdog of a stream: no byte for `limit` means failed.
#[derive(Debug, Clone, Copy)]
pub struct IdleWatch {
    last: Instant,
    limit: Duration,
}

impl IdleWatch {
    pub fn new(now: Instant, limit: Duration) -> IdleWatch {
        IdleWatch { last: now, limit }
    }

    /// A byte arrived.
    pub fn touch(&mut self, now: Instant) {
        self.last = now;
    }

    pub fn is_idle(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.last) >= self.limit
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(n: u64) -> Duration {
        Duration::from_secs(n)
    }

    #[test]
    fn a_429_closes_the_gate_for_at_least_a_minute_and_at_most_ten() {
        let t = Instant::now();
        let mut g = RateGate::new();
        assert!(g.is_open(t));
        assert_eq!(g.text(t), None);
        g.on_too_many_requests(t, None);
        assert!(!g.is_open(t + s(59)));
        assert!(g.is_open(t + s(60)));
        assert_eq!(
            g.text(t).as_deref(),
            Some("Lichess asked the app to wait. Trying again in about 1 min.")
        );

        // Retry-After shorter than a minute: still a minute. Longer: that long. Huge: ten minutes.
        for (retry, want) in [
            (Some(5), 60),
            (Some(180), 180),
            (Some(86_400), 600),
            (Some(0), 60),
        ] {
            let mut g = RateGate::new();
            g.on_too_many_requests(t, retry);
            assert_eq!(g.remaining(t), Some(s(want)), "{retry:?}");
        }
    }

    #[test]
    fn retry_after_180_says_3_minutes_and_minutes_round_up() {
        let t = Instant::now();
        let mut g = RateGate::new();
        g.on_too_many_requests(t, Some(180));
        assert!(g.text(t).is_some_and(|x| x.ends_with("in about 3 min.")));
        assert!(!g.is_open(t + s(179)));
        assert!(g.is_open(t + s(180)));
        // 61 s left is 2 minutes, 60 s left is 1.
        assert_eq!(minutes_up(s(61)), 2);
        assert_eq!(minutes_up(s(60)), 1);
        assert_eq!(minutes_up(s(1)), 1);
        assert_eq!(minutes_up(s(600)), 10);
        assert!(g
            .text(t + s(120))
            .is_some_and(|x| x.ends_with("in about 1 min.")));
    }

    #[test]
    fn a_second_429_only_moves_the_end_further() {
        let t = Instant::now();
        let mut g = RateGate::new();
        g.on_too_many_requests(t, Some(300));
        g.on_too_many_requests(t + s(10), None);
        assert_eq!(g.remaining(t), Some(s(300)));
        g.on_too_many_requests(t + s(10), Some(400));
        assert_eq!(g.remaining(t), Some(s(410)));
    }

    #[test]
    fn sleep_is_the_wall_step_beyond_the_monotonic_step() {
        let w0 = SystemTime::UNIX_EPOCH + s(1_000_000);
        let m0 = Instant::now();
        let mut d = SleepDetector::new(w0, m0);
        // An ordinary turn: both clocks 100 ms.
        let ms = Duration::from_millis;
        assert_eq!(d.observe(w0 + ms(100), m0 + ms(100)), None);
        // A jitter of 2 s is below the threshold.
        assert_eq!(d.observe(w0 + ms(2_200), m0 + ms(200)), None);
        // 10 minutes of wall time, no monotonic time.
        let slept = d.observe(w0 + s(600) + ms(2_200), m0 + ms(200));
        assert_eq!(slept, Some(s(600)));
        assert_eq!(d.slept(), s(600));
        // The clock going back is no sleep and no panic.
        assert_eq!(d.observe(w0, m0 + ms(300)), None);
        assert_eq!(d.slept(), s(600));
    }

    #[test]
    fn a_suspect_stream_with_no_line_expires_after_10_seconds_and_one_with_a_line_stays() {
        let t = Instant::now();
        let mut set = SuspectSet::new();
        set.mark([StreamKind::Events, StreamKind::Game], t);
        assert!(set.is_suspect(StreamKind::Game));
        assert_eq!(set.next_due(t), Some(s(10)));
        set.alive(StreamKind::Events);
        assert!(set.expired(t + s(9)).is_empty());
        assert_eq!(set.expired(t + s(10)), vec![StreamKind::Game]);
        assert!(!set.is_suspect(StreamKind::Game));
        assert!(set.expired(t + s(60)).is_empty());
        assert_eq!(set.next_due(t), None);
    }

    // ---- the scenarios, on a stub stream with injected clocks ----

    /// A loop of one-second turns with a stub stream that delivers a line (or keepalive) at the
    /// given seconds. The wall clock jumps by `jump` at second 1 while the monotonic clock does
    /// not. Returns the second at which the stream was restarted (if it was) and the offset.
    fn run_sleep(jump: Duration, lines_at: &[u64]) -> (Option<u64>, Duration) {
        let (w0, m0) = (SystemTime::UNIX_EPOCH + s(1_000_000), Instant::now());
        let mut detector = SleepDetector::new(w0, m0);
        let mut suspects = SuspectSet::new();
        let mut restarted = None;
        for sec in 1..=40u64 {
            let mono = m0 + s(sec);
            let wall = w0 + s(sec) + if sec >= 1 { jump } else { Duration::ZERO };
            if detector.observe(wall, mono).is_some() {
                suspects.mark([StreamKind::Game], mono);
            }
            if lines_at.contains(&sec) {
                suspects.alive(StreamKind::Game);
            }
            if !suspects.expired(mono).is_empty() && restarted.is_none() {
                restarted = Some(sec);
            }
        }
        (restarted, detector.slept())
    }

    #[test]
    fn the_tablet_sleeps_mid_game_and_the_connection_is_dead() {
        // 10 minutes of wall time at second 1, then the server sends nothing.
        let (restarted, slept) = run_sleep(s(600), &[]);
        assert_eq!(restarted, Some(11), "10 s after the wake");
        assert_eq!(slept, s(600));
    }

    #[test]
    fn the_tablet_sleeps_briefly_and_the_connection_survives() {
        let (restarted, slept) = run_sleep(s(30), &[4]);
        assert_eq!(restarted, None, "a keepalive within 10 s keeps the stream");
        assert_eq!(slept, s(30));
        // The running clock shows the old value minus the time slept.
        let shown_ms = 120_000u64.saturating_sub(slept.as_millis() as u64);
        assert_eq!(shown_ms, 90_000);
    }

    #[test]
    fn a_wall_clock_step_that_is_not_a_sleep_restarts_nothing_while_the_stream_lives() {
        let (restarted, _) = run_sleep(s(60), &[2]);
        assert_eq!(restarted, None);
    }

    #[test]
    fn a_silent_event_stream_is_idle_after_20_seconds_and_keepalives_prevent_it() {
        let t = Instant::now();
        let mut w = IdleWatch::new(t, s(20));
        // Lichess sends an empty line every 7 s: never idle.
        for k in 1..=10u64 {
            w.touch(t + s(7 * k));
            assert!(!w.is_idle(t + s(7 * k + 6)));
        }
        // Then nothing: idle exactly 20 s after the last byte.
        let last = t + s(70);
        assert!(!w.is_idle(last + s(19)));
        assert!(w.is_idle(last + s(20)));
    }

    #[test]
    fn the_idle_watch_fires_after_the_limit_without_a_byte() {
        let t = Instant::now();
        let mut w = IdleWatch::new(t, s(20));
        assert!(!w.is_idle(t + s(19)));
        assert!(w.is_idle(t + s(20)));
        w.touch(t + s(19));
        assert!(!w.is_idle(t + s(38)));
        assert!(w.is_idle(t + s(39)));
    }
}
