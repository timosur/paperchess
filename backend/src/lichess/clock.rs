//! The clock of a Lichess game as the screen shows it (design decision 15): coarse steps, so that an
//! e-ink screen refreshes a small box at most once a second, and only in the last 20 seconds.
//! Pure functions of numbers; the controller passes the times in.

use std::time::Duration;

/// From this many milliseconds the clock shows whole minutes (`3 min`).
pub const MINUTES_FROM_MS: u64 = 120_000;
/// From this many milliseconds (and below [`MINUTES_FROM_MS`]) it shows `m:ss` in steps of 5 s.
pub const FIVE_SECONDS_FROM_MS: u64 = 20_000;
/// The step of the middle band.
pub const FIVE_SECONDS_STEP: u64 = 5;

/// The text for `ms` milliseconds left, and the number of milliseconds after which the text
/// changes when the clock keeps running (`None` at zero: it stays). The text shows slightly less
/// time than there is, never more.
pub fn clock_display(ms: u64) -> (String, Option<u64>) {
    if ms == 0 {
        return ("0:00".to_string(), None);
    }
    // `floor` is the left end of the band step `ms` is in; the text changes when ms drops below it.
    let (text, floor) = if ms >= MINUTES_FROM_MS {
        let minutes = ms / 60_000;
        (format!("{minutes} min"), minutes * 60_000)
    } else if ms >= FIVE_SECONDS_FROM_MS {
        let secs = ms / 1000 / FIVE_SECONDS_STEP * FIVE_SECONDS_STEP;
        (format!("{}:{:02}", secs / 60, secs % 60), secs * 1000)
    } else {
        let secs = ms / 1000;
        (format!("0:{secs:02}"), secs * 1000)
    };
    // Below one second the text stays `0:00`; the box is looked at again when the time is up.
    let next = if ms < 1000 { ms } else { ms - floor + 1 };
    (text, Some(next))
}

/// What the server said, less the time that passed since it arrived and the time the tablet slept
/// meanwhile. Rounded so that it is never more than the true value.
pub fn interpolate(server_ms: u64, elapsed: Duration, slept: Duration) -> u64 {
    let gone = elapsed.saturating_add(slept);
    let gone_ms = u64::try_from(gone.as_micros().div_ceil(1000)).unwrap_or(u64::MAX);
    server_ms.saturating_sub(gone_ms)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(ms: u64) -> String {
        clock_display(ms).0
    }

    #[test]
    fn the_text_changes_at_every_band_boundary() {
        for (ms, want) in [
            (600_000, "10 min"),
            (183_000, "3 min"),
            (120_000, "2 min"),
            (119_999, "1:55"),
            (115_000, "1:55"),
            (114_999, "1:50"),
            (97_000, "1:35"),
            (95_000, "1:35"),
            (94_999, "1:30"),
            (20_000, "0:20"),
            (19_999, "0:19"),
            (17_400, "0:17"),
            (1_000, "0:01"),
            (999, "0:00"),
            (1, "0:00"),
            (0, "0:00"),
        ] {
            assert_eq!(text(ms), want, "{ms} ms");
        }
    }

    #[test]
    fn the_next_change_is_the_first_millisecond_with_another_text() {
        for ms in [
            183_000, 120_001, 120_000, 119_999, 97_000, 95_000, 20_000, 19_999, 17_400, 1_000, 1,
        ] {
            let (now, next) = clock_display(ms);
            let next = next.expect("a running clock changes");
            assert!(next >= 1, "{ms}");
            assert_ne!(text(ms - next), now, "{ms} after {next}");
            assert_eq!(text(ms - next + 1), now, "{ms} just before {next}");
        }
        // Below a second the text stays; the next look is at zero.
        assert_eq!(clock_display(999), ("0:00".to_string(), Some(999)));
        assert_eq!(clock_display(0).1, None);
    }

    #[test]
    fn interpolation_subtracts_elapsed_and_slept_time_and_stops_at_zero() {
        let s = Duration::from_secs;
        assert_eq!(interpolate(183_000, s(4), s(0)), 179_000);
        assert_eq!(interpolate(183_000, s(4), s(10)), 169_000);
        assert_eq!(interpolate(1_000, s(5), s(0)), 0);
        assert_eq!(interpolate(1_000, Duration::from_micros(1), s(0)), 999);
        assert_eq!(interpolate(u64::MAX, Duration::MAX, Duration::MAX), 0);
    }
}
