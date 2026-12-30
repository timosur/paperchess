use super::*;
use std::path::PathBuf;

fn tmpdir(tag: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("pc-marker-{}-{tag}", std::process::id()));
    let _ = fs::remove_dir_all(&d);
    fs::create_dir_all(&d).expect("dir");
    d
}

#[test]
fn the_lock_limits() {
    let min = |t, i| lock_limit(t, i) / 60;
    assert_eq!(min(10, 0), 30);
    assert_eq!(min(10, 5), 80);
    assert_eq!(min(15, 10), 140);
    assert_eq!(min(30, 0), 70);
    assert_eq!(min(30, 20), 270);
    // the cap: 6 h of play plus 10 min
    assert_eq!(min(180, 180), 6 * 60 + 10);
}

#[test]
fn a_seeking_marker_locks_for_25_minutes() {
    assert_eq!(Marker::seeking(10, 0, true, 5).limit(), 25 * 60);
}

#[test]
fn minutes_left_round_up_to_ten() {
    assert_eq!(minutes_left(1800, 0), 30);
    assert_eq!(minutes_left(1800, 1), 30);
    assert_eq!(minutes_left(1800, 1500), 10);
    assert_eq!(minutes_left(1800, 1740), 10);
    assert_eq!(minutes_left(1800, 1000), 20);
    assert_eq!(minutes_left(1800, 5000), 10);
    assert_eq!(minutes_left(u64::MAX, 0), 999);
}

#[test]
fn the_marker_round_trips() {
    let d = tmpdir("round");
    let m = Marker::game("abcd1234", 10, 5, true, 1_000);
    save(&d, &m).expect("save");
    assert_eq!(load(&d), Loaded::Marker(m));
    delete(&d).expect("delete");
    delete(&d).expect("again");
    assert_eq!(load(&d), Loaded::None);
}

#[test]
fn a_damaged_marker() {
    let good = serde_json::to_string(&Marker::game("abcd1234", 10, 5, true, 1_000)).expect("json");
    let cases: Vec<(&str, Vec<u8>)> = vec![
        (
            "truncated",
            good.bytes().take(good.len() / 2).collect::<Vec<u8>>(),
        ),
        ("not json", b"hello".to_vec()),
        ("10 KiB", vec![b' '; 10 * 1024]),
        ("path id", good.replace("abcd1234", "../../x").into_bytes()),
        (
            "long id",
            good.replace("abcd1234", "abcd12345").into_bytes(),
        ),
        (
            "no id",
            good.replace("\"gameId\":\"abcd1234\",", "").into_bytes(),
        ),
        (
            "zero time",
            good.replace("\"time\":10", "\"time\":0").into_bytes(),
        ),
        (
            "time 181",
            good.replace("\"time\":10", "\"time\":181").into_bytes(),
        ),
        (
            "version 2",
            good.replace("\"version\":1", "\"version\":2").into_bytes(),
        ),
        ("extra field", good.replace("{", "{\"x\":1,").into_bytes()),
        (
            "seen 0",
            good.replace("\"seenAt\":1000", "\"seenAt\":0").into_bytes(),
        ),
        (
            "huge lock",
            good.replace("\"lockedFor\":0", "\"lockedFor\":2147483648")
                .into_bytes(),
        ),
        (
            "negative",
            good.replace("\"startedAt\":1000", "\"startedAt\":-1")
                .into_bytes(),
        ),
        ("array", b"[]".to_vec()),
        ("null", b"null".to_vec()),
        ("binary", vec![0xff, 0xfe, 0, 1]),
    ];
    for (name, bytes) in cases {
        let d = tmpdir("damaged");
        fs::write(d.join(FILE), &bytes).expect("write");
        assert_eq!(load(&d), Loaded::Damaged, "{name}");
        assert!(!d.join(FILE).exists(), "{name}: deleted");
    }
    // a seeking marker with an id is damaged too
    let d = tmpdir("seek-id");
    let mut m = Marker::seeking(10, 0, false, 5);
    m.game_id = Some("abcd1234".into());
    fs::write(d.join(FILE), serde_json::to_vec(&m).expect("json")).expect("write");
    assert_eq!(load(&d), Loaded::Damaged);
}

#[test]
fn a_marker_that_is_a_directory_or_a_link_is_none() {
    let d = tmpdir("dir");
    fs::create_dir(d.join(FILE)).expect("dir");
    assert_eq!(load(&d), Loaded::None);
    assert!(d.join(FILE).exists(), "kept");
    let d = tmpdir("link");
    fs::write(d.join("other"), "{}").expect("w");
    std::os::unix::fs::symlink(d.join("other"), d.join(FILE)).expect("link");
    assert_eq!(load(&d), Loaded::None);
}

#[test]
fn a_crash_while_writing_the_marker() {
    let d = tmpdir("crash");
    let old = Marker::game("abcd1234", 10, 0, false, 1_000);
    save(&d, &old).expect("save");
    // killed after the temp file, before the rename
    fs::write(d.join(".lichess.json.tmp"), b"{\"half").expect("tmp");
    assert_eq!(load(&d), Loaded::Marker(old));
    let new = Marker::game("abcd1234", 10, 0, false, 1_000);
    let new = LockClock {
        locked_for: 300,
        seen_ms: 1_300_000,
    }
    .stamp(&new);
    save(&d, &new).expect("overwrites the temp file");
    assert_eq!(load(&d), Loaded::Marker(new));
    assert!(!d.join(".lichess.json.tmp").exists());
    // and with no marker at all
    let d = tmpdir("crash-none");
    fs::write(d.join(".lichess.json.tmp"), b"{\"half").expect("tmp");
    assert_eq!(load(&d), Loaded::None);
}

#[test]
fn the_file_is_private() {
    use std::os::unix::fs::PermissionsExt;
    let d = tmpdir("mode");
    save(&d, &Marker::seeking(10, 0, true, 5)).expect("save");
    let mode = fs::metadata(d.join(FILE))
        .expect("meta")
        .permissions()
        .mode();
    assert_eq!(mode & 0o777, 0o600);
}

#[test]
fn time_counted_while_the_app_runs() {
    let mut c = LockClock {
        locked_for: 0,
        seen_ms: 10_000_000,
    };
    // 10 minutes monotonic, the wall clock moved 3
    c.advance(600, 10_000_000 + 180_000);
    assert_eq!(c.locked_for, 600);
    // 10 minutes monotonic, the wall clock moved 12
    let before = c.locked_for;
    c.advance(600, c.seen_ms + 720_000);
    assert_eq!(c.locked_for - before, 720);
}

#[test]
fn the_clock_jumps_forward() {
    // 10+5: limit 80 min; lock time 5 min; the wall clock jumps a day
    let m = Marker::game("abcd1234", 10, 5, true, 1_000);
    let mut c = LockClock {
        locked_for: 300,
        seen_ms: 1_300_000,
    };
    c.advance(1, 1_300_000 + 86_400_000);
    assert!(c.reached(m.limit()));
}

#[test]
fn the_clock_never_goes_back() {
    let mut c = LockClock {
        locked_for: 100,
        seen_ms: 10_000_000,
    };
    c.advance(30, 5_000_000);
    assert_eq!(
        c.locked_for, 130,
        "a wall clock that went back counts nothing"
    );
    c.advance(30, 5_030_000);
    assert_eq!(c.locked_for, 160);
    // restart: the wall clock is behind the marker
    c.restart(100_000);
    assert_eq!(c.locked_for, 160);
    c.restart(100_000 + 600_000);
    assert_eq!(c.locked_for, 760);
}

#[test]
fn the_clock_does_not_overflow() {
    let mut c = LockClock {
        locked_for: MAX_LOCKED_FOR - 1,
        seen_ms: 1,
    };
    c.advance(u64::MAX / 2, u64::MAX);
    assert_eq!(c.locked_for, MAX_LOCKED_FOR);
    c.restart(u64::MAX);
    assert_eq!(c.locked_for, MAX_LOCKED_FOR);
}

#[test]
fn a_jittering_wall_clock_counts_each_second_once() {
    // 30 minutes of one-second ticks, each 2 ms early or late around a wall-clock second
    let base = 1_000_000_000_000_u64;
    let mut c = LockClock {
        locked_for: 0,
        seen_ms: base,
    };
    for i in 1..=1800_u64 {
        let wall =
            base + i * 1000 + if i % 2 == 0 { 2 } else { 0 } - if i % 2 == 1 { 2 } else { 0 };
        c.advance(1, wall);
    }
    assert!(
        (1799..=1801).contains(&c.locked_for),
        "counted {}",
        c.locked_for
    );
}
