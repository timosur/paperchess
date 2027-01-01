use super::*;
use shakmaty::Color::{Black, White};
use std::io::Cursor;
use std::os::unix::fs::PermissionsExt;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};

/// The real engine, or `None` after printing the explicit skip message.
fn real_engine() -> Option<PathBuf> {
    let p = available_engine(DEFAULT_ENGINE_PATH);
    if p.is_none() {
        println!("SKIPPED: engine missing ({DEFAULT_ENGINE_PATH} not available or hidden)");
    }
    p
}

fn real_config(path: PathBuf, strength: Strength) -> EngineConfig {
    let mut cfg = EngineConfig::new(path, strength);
    cfg.movetime_ms = 200; // the default of 3000 would only slow the tests down
    cfg
}

fn pid_gone(pid: u32) -> bool {
    // SAFETY: signal 0 only checks that the process exists.
    let r = unsafe { libc::kill(pid as libc::pid_t, 0) };
    if r == -1 && io::Error::last_os_error().raw_os_error() == Some(libc::ESRCH) {
        return true;
    }
    // A zombie (not yet reaped by an init that does not wait) is gone as well.
    match std::fs::read_to_string(format!("/proc/{pid}/stat")) {
        Ok(s) => s
            .rsplit(')')
            .next()
            .is_some_and(|t| t.trim_start().starts_with('Z')),
        Err(_) => true,
    }
}

fn wait_gone(pid: u32, secs: u64) -> bool {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        if pid_gone(pid) {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    pid_gone(pid)
}

/// A temporary directory with fake engine scripts, removed at the end.
struct Fake {
    dir: PathBuf,
}

static COUNTER: AtomicU32 = AtomicU32::new(0);

impl Fake {
    /// A fake engine: answers `uci`, `isready`, logs every line it gets to `log`, and runs
    /// `on_go` (bash) for each `go`. It never starts a child process, so killing it closes its
    /// pipes.
    fn new(on_go: &str) -> (Fake, EngineConfig) {
        Fake::with_stop(on_go, "true")
    }

    /// Like [`Fake::new`], and `on_stop` (bash) runs for each `stop`.
    fn with_stop(on_go: &str, on_stop: &str) -> (Fake, EngineConfig) {
        Fake::build(on_go, on_stop, "true")
    }

    /// Like [`Fake::new`], and `uci_extra` (bash) runs for `uci` before the `uciok`.
    fn with_uci(on_go: &str, uci_extra: &str) -> (Fake, EngineConfig) {
        Fake::build(on_go, "true", uci_extra)
    }

    fn build(on_go: &str, on_stop: &str, uci_extra: &str) -> (Fake, EngineConfig) {
        let dir = std::env::temp_dir().join(format!(
            "paperchess-fake-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let script = dir.join("engine.sh");
        let body = format!(
            r#"#!/bin/bash
LOG="$1"
while IFS= read -r line; do
  echo "$line" >> "$LOG"
  case "$line" in
    uci) echo "id name Fake"; echo "info string noise"; {uci_extra}; echo uciok;;
    isready) echo readyok;;
    go*) {on_go};;
    stop) {on_stop};;
    quit) exit 0;;
  esac
done
"#
        );
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o644)).unwrap();
        let mut cfg = EngineConfig::new("/bin/bash", Strength::Elo(1800));
        cfg.args = vec![script.into_os_string(), dir.join("log").into_os_string()];
        cfg.hang_timeout = Duration::from_secs(5);
        cfg.startup_timeout = Duration::from_secs(5);
        (Fake { dir }, cfg)
    }

    fn log(&self) -> Vec<String> {
        std::fs::read_to_string(self.dir.join("log"))
            .unwrap_or_default()
            .lines()
            .map(String::from)
            .collect()
    }
}

impl Drop for Fake {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A game where the user moved and the engine's reply is pending.
fn pending_game() -> Game {
    let mut g = Game::new(White, 11);
    g.user_move_uci("e2e4").unwrap();
    g
}

fn ask(game: &Game, engine: &mut Engine) -> u64 {
    assert!(request_pending(game, engine).unwrap());
    game.pending_reply().unwrap()
}

// ---- strength ----

/// Every strength with the two option lines the engine must get for it (spec: `engine`,
/// scenarios "Choosing a numbered strength", "Choosing a weaker level", "Choosing Max").
fn option_table() -> Vec<(Strength, [&'static str; 2])> {
    let limit_true = "setoption name UCI_LimitStrength value true";
    let limit_false = "setoption name UCI_LimitStrength value false";
    vec![
        (
            Strength::Elo(1320),
            [limit_true, "setoption name UCI_Elo value 1320"],
        ),
        (
            Strength::Elo(1500),
            [limit_true, "setoption name UCI_Elo value 1500"],
        ),
        (
            Strength::Elo(1800),
            [limit_true, "setoption name UCI_Elo value 1800"],
        ),
        (
            Strength::Elo(2100),
            [limit_true, "setoption name UCI_Elo value 2100"],
        ),
        (
            Strength::Elo(2500),
            [limit_true, "setoption name UCI_Elo value 2500"],
        ),
        (
            Strength::Max,
            [limit_false, "setoption name Skill Level value 20"],
        ),
    ]
}

#[test]
fn strength_numbers_and_labels() {
    for n in [20, 1320, 1800, 3190] {
        assert_eq!(Strength::from_number(n).unwrap().number(), n);
    }
    assert_eq!(Strength::from_number(20), Some(Strength::Max));
    assert_eq!(Strength::from_number(1320), Some(Strength::Elo(1320)));
    assert_eq!(Strength::from_number(3190), Some(Strength::Elo(3190)));
    for n in [0, 1, 2, 3, 7, 11, 16, 19, 21, 1319, 3191, 65535] {
        assert_eq!(Strength::from_number(n), None, "{n}");
    }
    assert_eq!(Strength::Elo(1800).label(), "1800");
    assert_eq!(Strength::Max.label(), "Max");
}

#[test]
fn option_lines_follow_the_table() {
    for (strength, lines) in option_table() {
        assert_eq!(
            strength.uci_options(DEFAULT_ELO_RANGE),
            lines.map(String::from),
            "{strength:?}"
        );
    }
}

#[test]
fn elo_is_clamped_into_the_engines_range() {
    let lines = |s: Strength, r| s.uci_options(r)[1].clone();
    let elo = "setoption name UCI_Elo value";
    assert_eq!(
        lines(Strength::Elo(1320), (1400, 3000)),
        format!("{elo} 1400")
    );
    assert_eq!(
        lines(Strength::Elo(3190), (1400, 3000)),
        format!("{elo} 3000")
    );
    assert_eq!(
        lines(Strength::Elo(1800), (1400, 3000)),
        format!("{elo} 1800")
    );
    // The ends without a number are not clamped.
    assert!(lines(Strength::Max, (1400, 3000)).contains("Skill Level value 20"));
}

#[test]
fn elo_range_parsing() {
    let ok = "option name UCI_Elo type spin default 1320 min 1320 max 3190";
    assert_eq!(parse_elo_range(ok), Some((1320, 3190)));
    assert_eq!(
        parse_elo_range("option name UCI_Elo type spin default 1400 min 1400 max 2800"),
        Some((1400, 2800))
    );
    for bad in [
        "option name UCI_Elo type spin default 1320",
        "option name UCI_Elo type spin default 1320 min abc max 3190",
        "option name UCI_Elo type spin default 1320 min 1320 max",
        "option name UCI_Elo type spin default 1 min 3190 max 1320",
        "option name UCI_Elo type spin default 1 min 1320 max 99999999999999999999",
        "option name UCI_Elo type spin default 1 min -5 max 3190",
        "option name UCI_Elo ",
    ] {
        assert_eq!(parse_elo_range(bad), None, "{bad}");
    }
}

#[test]
fn defaults_are_three_seconds_and_twenty() {
    let cfg = EngineConfig::new("x", Strength::Elo(1800));
    assert_eq!(cfg.movetime_ms, 3000);
    assert_eq!(cfg.hang_timeout, Duration::from_secs(20));
}

/// Start a fake engine with `strength` (and the `uci` answer of `uci_extra`) and let it play
/// one move; returns the lines it got.
fn play_one_move(strength: Strength, uci_extra: &str) -> Vec<String> {
    let (fake, mut cfg) = Fake::with_uci(r#"echo "bestmove e7e5""#, uci_extra);
    cfg.strength = strength;
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::BestMove {
            token,
            uci: "e7e5".into()
        }
    );
    fake.log()
}

#[test]
fn the_engine_is_configured_before_the_first_move() {
    for (strength, [limit, other]) in option_table() {
        let log = play_one_move(strength, "true");
        // The whole sequence, in order.
        assert_eq!(log[0], "uci");
        assert_eq!(log[1], "setoption name Hash value 16");
        assert_eq!(log[2], "setoption name Threads value 1");
        assert_eq!(log[3], limit, "{strength:?}");
        assert_eq!(log[4], other, "{strength:?}");
        assert_eq!(log[5], "isready");
        assert_eq!(log[6].split(' ').next(), Some("position"));
        assert_eq!(log[7], "go movetime 3000");
        // A numbered strength has no `Skill Level`; the ends have no `UCI_Elo`.
        let elo = log.iter().any(|l| l.contains("UCI_Elo"));
        let skill = log.iter().any(|l| l.contains("Skill Level"));
        assert_eq!(elo, matches!(strength, Strength::Elo(_)));
        assert_eq!(skill, !matches!(strength, Strength::Elo(_)));
    }
}

const ELO_LINE: &str = "option name UCI_Elo type spin default 1400 min 1400 max 2800";

#[test]
fn an_engine_with_another_range_gets_a_clamped_elo() {
    // Spec "The engine's range differs": min 1400, a save at 1320.
    let log = play_one_move(Strength::Elo(1320), &format!("echo '{ELO_LINE}'"));
    assert_eq!(log[4], "setoption name UCI_Elo value 1400");
    let log = play_one_move(Strength::Elo(3190), &format!("echo '{ELO_LINE}'"));
    assert_eq!(log[4], "setoption name UCI_Elo value 2800");
}

#[test]
fn an_engine_without_a_readable_range_gets_the_default_range() {
    // Spec "The engine reports no range": no line, unreadable lines, a range the wrong way
    // round, and a number too large for `u16` — the default 1320..=3190 holds, no panic.
    let bad = [
        "true".to_string(),
        "echo 'option name UCI_Elo type spin default 1320'".to_string(),
        "echo 'option name UCI_Elo type spin default 1 min x max y'".to_string(),
        "echo 'option name UCI_Elo type spin default 1 min 3000 max 1400'".to_string(),
        "echo 'option name UCI_Elo type spin default 1 min 1400 max 99999999999999999999999'"
            .to_string(),
    ];
    for uci_extra in bad {
        let log = play_one_move(Strength::Elo(1320), &uci_extra);
        assert_eq!(log[4], "setoption name UCI_Elo value 1320", "{uci_extra}");
        let log = play_one_move(Strength::Elo(3190), &uci_extra);
        assert_eq!(log[4], "setoption name UCI_Elo value 3190", "{uci_extra}");
    }
}

#[test]
fn a_flood_of_elo_lines_does_not_stop_the_handshake() {
    // Only the last line counts. The engine prints more Elo lines than the channel holds while
    // nothing reads it (the test waits before it asks); `uciok` must still get through.
    // A first line with another range comes before the flood: the last line must win.
    let first = "echo 'option name UCI_Elo type spin default 1500 min 1500 max 2800'";
    let flood = format!("{first}; for i in $(seq 1 600); do echo '{ELO_LINE}'; done");
    let (fake, mut cfg) = Fake::with_uci(r#"echo "bestmove e7e5""#, &flood);
    cfg.strength = Strength::Elo(1320);
    let mut engine = Engine::start(cfg).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::BestMove {
            token,
            uci: "e7e5".into()
        }
    );
    assert_eq!(fake.log()[4], "setoption name UCI_Elo value 1400");
}

#[test]
fn an_elo_line_after_uciok_is_ignored() {
    // The range is read in the handshake only.
    let (fake, mut cfg) = Fake::with_uci(
        r#"echo "option name UCI_Elo type spin default 1 min 2000 max 2100"; echo "bestmove e7e5""#,
        "true",
    );
    cfg.strength = Strength::Elo(1500);
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    ask(&g, &mut engine);
    assert!(matches!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::BestMove { .. })
    ));
    assert_eq!(fake.log()[4], "setoption name UCI_Elo value 1500");
}

#[test]
fn the_weakest_strength_is_configured_on_the_real_engine() {
    let Some(path) = real_engine() else { return };
    let mut engine = Engine::start(real_config(path, Strength::Elo(1320))).unwrap();
    let mut g = pending_game();
    ask(&g, &mut engine);
    let ev = engine.next_event(Duration::from_secs(10)).unwrap();
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
}

// ---- the real engine ----

#[test]
fn real_engine_answers_uci_and_plays_a_legal_move() {
    let Some(path) = real_engine() else { return };
    let mut engine = Engine::start(real_config(path, Strength::Elo(1800))).unwrap();
    // Start position: a legal bestmove for it.
    let g = Game::new(White, 11);
    engine.go(7, &g.fen()).unwrap();
    match engine.next_event(Duration::from_secs(10)).unwrap() {
        EngineEvent::BestMove { token: 7, uci } => {
            let mut check = Game::new(White, 11);
            check.user_move_uci(&uci).unwrap();
        }
        other => panic!("{other:?}"),
    }
    // Played into a game, through the pending reply.
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = engine.next_event(Duration::from_secs(10)).unwrap();
    assert!(matches!(ev, EngineEvent::BestMove { token: t, .. } if t == token));
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    assert_eq!(g.moves().len(), 2);
    assert_eq!(g.engine(), EngineState::Idle);
}

#[test]
fn a_state_request_is_answered_during_a_search() {
    let Some(path) = real_engine() else { return };
    let mut cfg = real_config(path, Strength::Elo(1800));
    cfg.movetime_ms = 1500;
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let token = ask(&g, &mut engine);
    assert!(engine.is_searching());
    // While Stockfish searches, the owner polls and reads the game without waiting.
    let t = Instant::now();
    assert_eq!(engine.next_event(Duration::ZERO), None);
    let _ = (g.fen(), g.move_list(), g.status(), g.engine());
    assert!(
        t.elapsed() < Duration::from_millis(300),
        "{:?}",
        t.elapsed()
    );
    let ev = engine.next_event(Duration::from_secs(10)).unwrap();
    assert!(matches!(ev, EngineEvent::BestMove { token: t, .. } if t == token));
}

#[test]
fn crash_while_thinking_then_restart_plays_a_legal_move() {
    let Some(path) = real_engine() else { return };
    let mut cfg = real_config(path, Strength::Elo(1800));
    cfg.movetime_ms = 3000;
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = pending_game();
    let fen = g.fen();
    let token = ask(&g, &mut engine);
    let pid = engine.pid().unwrap();
    std::thread::sleep(Duration::from_millis(100));
    // SAFETY: kill our own child.
    unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::Failed {
            token,
            failure: Failure::Crashed
        }
    );
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Crashed)
    );
    // The game is unchanged and the engine stopped: `Stockfish stopped.` + `Restart engine`.
    assert_eq!(g.fen(), fen);
    assert_eq!(g.engine(), EngineState::Stopped);
    assert_eq!(STOPPED_TEXT, "Stockfish stopped.");
    assert_eq!(RESTART_LABEL, "Restart engine");
    assert!(pid_gone(pid));
    // Restart: a new engine plays a legal move for the same position.
    engine.restart().unwrap();
    g.engine_restarted();
    let token = ask(&g, &mut engine);
    assert_eq!(g.fen(), fen);
    let ev = engine.next_event(Duration::from_secs(10)).unwrap();
    assert!(matches!(ev, EngineEvent::BestMove { token: t, .. } if t == token));
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    assert_eq!(g.moves().len(), 2);
}

#[test]
fn an_aborted_search_is_dropped_and_the_next_one_answers() {
    let Some(path) = real_engine() else { return };
    let mut cfg = real_config(path, Strength::Elo(1800));
    cfg.movetime_ms = 3000;
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let old = ask(&g, &mut engine);
    std::thread::sleep(Duration::from_millis(100));
    // Take back while thinking: the search is stopped, a new one asked for another position.
    engine.abort_search().unwrap();
    assert!(!engine.is_searching());
    assert!(engine.is_alive());
    let start = Game::new(White, 11);
    engine.cfg.movetime_ms = 200;
    engine.go(old + 1000, &start.fen()).unwrap();
    // Exactly one answer, for the new token, and it is legal in the new position.
    match engine.next_event(Duration::from_secs(10)).unwrap() {
        EngineEvent::BestMove { token, uci } => {
            assert_eq!(token, old + 1000);
            Game::new(White, 11).user_move_uci(&uci).unwrap();
        }
        other => panic!("{other:?}"),
    }
    assert_eq!(engine.next_event(Duration::from_millis(300)), None);
}

// ---- fake engines: failures ----

#[test]
fn a_hanging_engine_is_killed_after_the_timeout() {
    // Spec "Engine hangs": it answers the handshake and never sends a bestmove.
    let (_fake, mut cfg) = Fake::new("true");
    cfg.hang_timeout = Duration::from_secs(1);
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = pending_game();
    let fen = g.fen();
    let token = ask(&g, &mut engine);
    let pid = engine.pid().unwrap();
    let t = Instant::now();
    let ev = engine.next_event(Duration::from_secs(10)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::Failed {
            token,
            failure: Failure::Hung
        }
    );
    assert!(t.elapsed() >= Duration::from_millis(900) && t.elapsed() < Duration::from_secs(4));
    assert!(!engine.is_alive());
    assert!(pid_gone(pid), "the engine was not killed and reaped");
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Hung)
    );
    assert_eq!(g.engine(), EngineState::Stopped);
    // The game remains playable by touch: take back works, the position is unchanged.
    assert_eq!(g.fen(), fen);
    g.take_back().unwrap();
    assert!(g.moves().is_empty());
    // Restart goes on from here.
    engine.restart().unwrap();
    assert!(engine.is_alive());
}

#[test]
fn poll_notices_the_hang_even_without_waiting() {
    let (_fake, mut cfg) = Fake::new("true");
    cfg.hang_timeout = Duration::from_millis(300);
    let mut engine = Engine::start(cfg).unwrap();
    while !engine.ready() {
        engine.next_event(Duration::from_millis(20));
    }
    let g = pending_game();
    let token = ask(&g, &mut engine);
    assert_eq!(engine.next_event(Duration::ZERO), None);
    std::thread::sleep(Duration::from_millis(400));
    assert_eq!(
        engine.next_event(Duration::ZERO),
        Some(EngineEvent::Failed {
            token,
            failure: Failure::Hung
        })
    );
}

#[test]
fn an_engine_that_exits_without_bestmove_is_a_crash() {
    let (_fake, cfg) = Fake::new("exit 3");
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let pid = engine.pid().unwrap();
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::Failed {
            token,
            failure: Failure::Crashed
        }
    );
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Crashed)
    );
    assert!(pid_gone(pid));
}

#[test]
fn asking_a_dead_engine_reports_a_crash() {
    let (_fake, cfg) = Fake::new("exit 0");
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let token = ask(&g, &mut engine);
    assert!(matches!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Failed { .. })
    ));
    // Asking again with the process gone: no panic, no hang, a crash.
    engine.go(token + 1, &g.fen()).unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Failed {
            token: token + 1,
            failure: Failure::Crashed
        })
    );
}

#[test]
fn an_illegal_or_garbage_bestmove_is_refused_and_the_engine_counts_as_failed() {
    for reply in [
        "bestmove e2e5",   // illegal
        "bestmove e7e5x",  // too long for a move
        "bestmove (none)", // no move
        "bestmove 0000",   // the null move
        "bestmove",        // nothing at all
        "bestmove \u{1F642}\u{1F642}\u{1F642}\u{1F642}",
        "bestmove e1g1",  // castling that is not available
        "bestmove e7e8q", // promotion where there is no pawn
    ] {
        let (_fake, cfg) = Fake::new(&format!("echo '{reply}'"));
        let mut engine = Engine::start(cfg).unwrap();
        let mut g = pending_game();
        let (fen, moves) = (g.fen(), g.move_list());
        ask(&g, &mut engine);
        let ev = engine.next_event(Duration::from_secs(5)).unwrap();
        assert_eq!(
            apply_event(&mut g, &mut engine, ev),
            Applied::Stopped(Failure::BadMove),
            "{reply}"
        );
        // Nothing was played; the engine is stopped and its process killed.
        assert_eq!((g.fen(), g.move_list()), (fen, moves), "{reply}");
        assert_eq!(g.engine(), EngineState::Stopped);
        assert_eq!(g.pending_reply(), None);
        assert!(!engine.is_alive());
    }
}

#[test]
fn a_late_reply_for_an_old_token_is_dropped() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = pending_game();
    let old = g.pending_reply().unwrap();
    g.take_back().unwrap();
    let before = g.fen();
    let ev = EngineEvent::BestMove {
        token: old,
        uci: "e7e5".into(),
    };
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Dropped);
    let ev = EngineEvent::Failed {
        token: old,
        failure: Failure::Crashed,
    };
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Dropped);
    assert_eq!(g.fen(), before);
    assert_eq!(g.engine(), EngineState::Idle);
    assert!(engine.is_alive());
}

#[test]
fn engine_noise_is_bounded_and_ignored() {
    // A megabyte line without a break, invalid UTF-8, and a lot of info lines, then the move.
    let (_fake, cfg) = Fake::new(
        r#"head -c 1500000 /dev/zero | tr '\0' x; echo; printf 'bad \xff\xfe bytes\n'; for i in $(seq 1 2000); do echo "info depth $i"; done; echo "bestmove e7e5 ponder g1f3""#,
    );
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let token = ask(&g, &mut engine);
    assert_eq!(
        engine.next_event(Duration::from_secs(10)),
        Some(EngineEvent::BestMove {
            token,
            uci: "e7e5".into()
        })
    );
}

#[test]
fn start_fails_cleanly() {
    assert!(matches!(
        Engine::start(EngineConfig::new(
            "/nonexistent/stockfish",
            Strength::Elo(1800)
        )),
        Err(StartError::Spawn(_))
    ));
    // Starts, but never says uciok: no blocking, the search fails after the startup timeout.
    let mut cfg = EngineConfig::new("/bin/cat", Strength::Elo(1800));
    cfg.startup_timeout = Duration::from_millis(300);
    let mut engine = Engine::start(cfg).unwrap();
    assert!(!engine.ready());
    let g = pending_game();
    let token = ask(&g, &mut engine);
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Failed {
            token,
            failure: Failure::Hung
        })
    );
    assert!(!engine.is_alive());
    // Exits at once, without a search: reported as died.
    let mut engine = Engine::start(EngineConfig::new("/bin/true", Strength::Elo(1800))).unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Died {
            failure: Failure::Crashed
        })
    );
    assert!(!engine.is_alive());
    // Reported once.
    assert_eq!(engine.next_event(Duration::ZERO), None);
    // A FEN with a line break is refused.
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    assert!(engine.go(1, "x\nquit").is_err());
}

// ---- game over ----

#[test]
fn game_over_while_thinking_discards_the_reply_and_kills_the_engine() {
    // Spec "Game ends while the engine is thinking": resign during the search.
    let (_fake, cfg) = Fake::new("read -t 30 -u 0 _");
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let pid = engine.pid().unwrap();
    g.resign().unwrap();
    assert!(cleanup_if_over(&g, &mut engine));
    assert!(!engine.is_alive());
    assert!(pid_gone(pid), "the engine process is still there");
    // No reply comes, and one that was already in flight is dropped by the game.
    assert_eq!(engine.next_event(Duration::from_millis(200)), None);
    let late = EngineEvent::BestMove {
        token,
        uci: "e7e5".into(),
    };
    assert_eq!(apply_event(&mut g, &mut engine, late), Applied::Dropped);
    assert_eq!(g.moves(), ["e4"]);
    // Killing again is harmless.
    assert!(!cleanup_if_over(&g, &mut engine));
}

#[test]
fn an_idle_engine_is_killed_when_the_game_ends() {
    let (_fake, cfg) = Fake::new(r#"echo "bestmove d8h4""#);
    let mut engine = Engine::start(cfg).unwrap();
    // Fool's mate: the engine's reply mates the user.
    let mut g = Game::new(White, 11);
    g.user_move_uci("f2f3").unwrap();
    let t = g.pending_reply().unwrap();
    g.engine_move_uci(t, "e7e5").unwrap();
    g.user_move_uci("g2g4").unwrap();
    engine.go(g.pending_reply().unwrap(), &g.fen()).unwrap();
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    assert_eq!(g.status_text(), Some("Checkmate — Stockfish wins."));
    let pid = engine.pid().unwrap();
    assert!(cleanup_if_over(&g, &mut engine));
    assert!(pid_gone(pid));
}

#[test]
fn black_gets_the_first_move_from_the_engine() {
    let (_fake, cfg) = Fake::new(r#"echo "bestmove d2d4""#);
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = Game::new(Black, 11);
    ask(&g, &mut engine);
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    assert_eq!(g.move_list(), "1. d4");
}

// ---- capped line reading ----

#[test]
fn lines_are_capped_and_the_rest_is_dropped() {
    let mut data = Vec::new();
    data.extend_from_slice(b"short\r\n");
    data.extend(std::iter::repeat_n(b'x', 100));
    data.extend_from_slice(b"\nafter\nno newline at the end");
    let mut r = Cursor::new(data);
    let l = |t: &str, tr: bool| {
        Some(Line {
            text: t.to_string(),
            truncated: tr,
        })
    };
    assert_eq!(read_line_capped(&mut r, 10).unwrap(), l("short", false));
    assert_eq!(read_line_capped(&mut r, 10).unwrap(), l("xxxxxxxxxx", true));
    assert_eq!(read_line_capped(&mut r, 10).unwrap(), l("after", false));
    assert_eq!(read_line_capped(&mut r, 10).unwrap(), l("no newline", true));
    assert_eq!(read_line_capped(&mut r, 10).unwrap(), None);
    // Invalid UTF-8 is replaced, not an error.
    let mut r = Cursor::new(b"a\xff\xfeb\n".to_vec());
    let line = read_line_capped(&mut r, 100).unwrap().unwrap();
    assert!(line.text.starts_with('a') && line.text.ends_with('b'));
}

// ---- no engine survives the backend ----

/// The "backend" of the tests below: starts an engine, prints its pid and waits to be killed.
/// Run only by those tests, through the environment: with `PAPERCHESS_HELPER_SCRIPT` and
/// `PAPERCHESS_HELPER_LOG` it starts that fake engine, otherwise the real one.
#[test]
#[ignore = "helper of the backend_killed tests"]
fn helper_backend_with_engine() {
    let mut engine = match std::env::var_os("PAPERCHESS_HELPER_SCRIPT") {
        Some(script) => {
            let mut cfg = EngineConfig::new("/bin/bash", Strength::Elo(1800));
            cfg.args = vec![script, std::env::var_os("PAPERCHESS_HELPER_LOG").unwrap()];
            Engine::start(cfg).unwrap()
        }
        None => {
            let path = available_engine(DEFAULT_ENGINE_PATH).expect("engine");
            Engine::start(real_config(path, Strength::Elo(1800))).unwrap()
        }
    };
    let mut game = Game::new(White, 11);
    game.user_move_uci("e2e4").unwrap();
    engine.cfg.movetime_ms = 60_000;
    if std::env::var_os("PAPERCHESS_HELPER_ANALYSE").is_some() {
        engine.analyse(1, &game.fen()).unwrap();
        // Let the handshake finish so the analysis search is really on its way.
        let end = Instant::now() + Duration::from_millis(500);
        while Instant::now() < end {
            engine.next_event(Duration::from_millis(20));
        }
    } else {
        engine.go(1, &game.fen()).unwrap();
    }
    println!("ENGINE_PID={}", engine.pid().unwrap());
    std::thread::sleep(Duration::from_secs(120));
}

/// Kills and waits for the helper backend when dropped, so a failing test leaves nothing behind.
struct HelperGuard(std::process::Child);

impl Drop for HelperGuard {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Start the helper backend, read the engine pid it prints, SIGKILL the helper and report
/// whether the engine is gone within a few seconds. `env` selects the fake engine. The
/// helper's output is read on a thread, so a helper that says nothing fails the test after a
/// timeout instead of hanging it.
fn kill_backend_and_check(env: &[(&str, &std::ffi::OsStr)]) -> (u32, bool) {
    use std::io::{BufRead, BufReader};
    use std::process::{Command, Stdio};
    let exe = std::env::current_exe().unwrap();
    let mut cmd = Command::new(exe);
    cmd.args([
        "--ignored",
        "--exact",
        "engine::tests::helper_backend_with_engine",
        "--nocapture",
    ])
    .stdout(Stdio::piped())
    .stderr(Stdio::null());
    for (k, v) in env {
        cmd.env(k, v);
    }
    let mut helper = HelperGuard(cmd.spawn().unwrap());
    let stdout = helper.0.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if let Some(pid) = line
                .trim()
                .strip_prefix("ENGINE_PID=")
                .and_then(|p| p.parse::<u32>().ok())
            {
                let _ = tx.send(pid);
                return;
            }
        }
    });
    let pid = rx
        .recv_timeout(Duration::from_secs(20))
        .expect("the helper did not report the engine pid");
    assert!(!pid_gone(pid), "the engine should be running");
    helper.0.kill().unwrap(); // SIGKILL: no cleanup of any kind runs in the backend
    helper.0.wait().unwrap();
    let gone = wait_gone(pid, 5);
    if !gone {
        // SAFETY: do not leave the survivor behind.
        unsafe { libc::kill(pid as libc::pid_t, libc::SIGKILL) };
    }
    (pid, gone)
}

// A smoke test: the real Stockfish also quits when its input closes, so this one passes even
// without `PR_SET_PDEATHSIG`. The test below with an engine that ignores the end of its input
// is the one that proves the kernel does the killing.
#[test]
fn backend_killed_kills_the_engine() {
    if real_engine().is_none() {
        return;
    }
    let (pid, gone) = kill_backend_and_check(&[]);
    assert!(gone, "engine {pid} survived its backend");
}

#[test]
fn backend_killed_kills_an_engine_that_ignores_end_of_input() {
    // Stockfish quits when its input closes, which hides a missing PDEATHSIG. This engine
    // keeps running after the end of its input: only the kernel can stop it.
    let (fake, _cfg) = Fake::new("while true; do sleep 1; done");
    let script = fake.dir.join("engine.sh");
    let log = fake.dir.join("log");
    let (pid, gone) = kill_backend_and_check(&[
        ("PAPERCHESS_HELPER_SCRIPT", script.as_os_str()),
        ("PAPERCHESS_HELPER_LOG", log.as_os_str()),
    ]);
    assert!(gone, "engine {pid} survived its backend");
}

#[test]
fn backend_killed_during_an_analysis_kills_the_engine() {
    let (fake, _cfg) = Fake::new("while true; do sleep 1; done");
    let script = fake.dir.join("engine.sh");
    let log = fake.dir.join("log");
    let (pid, gone) = kill_backend_and_check(&[
        ("PAPERCHESS_HELPER_SCRIPT", script.as_os_str()),
        ("PAPERCHESS_HELPER_LOG", log.as_os_str()),
        ("PAPERCHESS_HELPER_ANALYSE", std::ffi::OsStr::new("1")),
    ]);
    assert!(gone, "analysis engine {pid} survived its backend");
    // It was asked for the analysis search, not for a move.
    let sent = std::fs::read_to_string(&log).unwrap_or_default();
    assert!(sent.contains(GO_LINE), "{sent}");
}

#[test]
fn killed_engines_leave_no_zombie() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let pid = engine.pid().unwrap();
    engine.kill();
    // Reaped by us: the pid no longer exists at all, not even as a zombie.
    assert!(std::fs::metadata(format!("/proc/{pid}")).is_err());
    drop(engine);
    let (_fake, cfg) = Fake::new("true");
    let engine = Engine::start(cfg).unwrap();
    let pid = engine.pid().unwrap();
    drop(engine);
    assert!(std::fs::metadata(format!("/proc/{pid}")).is_err());
}

// ---- round-3 fixes ----

#[test]
fn queued_answers_win_over_a_late_poll() {
    // The engine answers at once; the test polls only after the hang deadline has passed.
    let (_fake, mut cfg) = Fake::new(r#"echo "bestmove e7e5""#);
    cfg.hang_timeout = Duration::from_millis(300);
    let mut engine = Engine::start(cfg).unwrap();
    // Wait for the handshake, so the search is sent at once.
    while !engine.ready() {
        assert_eq!(engine.next_event(Duration::from_millis(50)), None);
    }
    let g = pending_game();
    let token = ask(&g, &mut engine);
    std::thread::sleep(Duration::from_millis(600));
    assert_eq!(
        engine.next_event(Duration::ZERO),
        Some(EngineEvent::BestMove {
            token,
            uci: "e7e5".into()
        })
    );
}

#[test]
fn start_does_not_wait_for_the_engine_and_a_queued_search_runs_after_the_handshake() {
    // The fake takes about a second to say uciok.
    let (fake, cfg) = Fake::new(r#"echo "bestmove e7e5""#);
    let script = fake.dir.join("engine.sh");
    let slow = std::fs::read_to_string(&script)
        .unwrap()
        .replace("uci) echo", "uci) read -t 1 -u 0 _; echo");
    std::fs::write(&script, slow).unwrap();
    let t = Instant::now();
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let token = ask(&g, &mut engine);
    assert!(
        t.elapsed() < Duration::from_millis(500),
        "start/go blocked: {:?}",
        t.elapsed()
    );
    assert!(!engine.ready());
    // A poll returns at once with nothing, however slow the engine is.
    let t = Instant::now();
    assert_eq!(engine.next_event(Duration::ZERO), None);
    assert!(t.elapsed() < Duration::from_millis(100));
    // Later the handshake completes inside next_event and the queued search is answered.
    assert_eq!(
        engine.next_event(Duration::from_secs(10)),
        Some(EngineEvent::BestMove {
            token,
            uci: "e7e5".into()
        })
    );
    assert!(engine.ready());
    let log = fake.log();
    assert_eq!(log.last().map(String::as_str), Some("go movetime 3000"));
}

#[test]
fn a_handshake_that_takes_too_long_is_a_hang() {
    let (fake, mut cfg) = Fake::new("true");
    // An engine that reads its input but never answers `uci`: the timeout is certain, on a
    // fast or a slow machine.
    std::fs::write(
        fake.dir.join("engine.sh"),
        "#!/bin/bash\nwhile IFS= read -r line; do :; done\n",
    )
    .unwrap();
    cfg.startup_timeout = Duration::from_millis(200);
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let token = ask(&g, &mut engine);
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Failed {
            token,
            failure: Failure::Hung
        })
    );
    assert!(!engine.is_alive());
}

#[test]
fn new_game_sends_ucinewgame_the_strength_options_and_isready_in_order() {
    for (strength, [limit, other]) in option_table() {
        let (fake, cfg) = Fake::new(r#"echo "bestmove e7e5""#);
        let mut engine = Engine::start(cfg).unwrap();
        while !engine.ready() {
            engine.next_event(Duration::from_millis(50));
        }
        engine.new_game(strength).unwrap();
        // A search asked for meanwhile waits for the readyok of the new game.
        let g = pending_game();
        let token = ask(&g, &mut engine);
        assert_eq!(
            engine.next_event(Duration::from_secs(5)),
            Some(EngineEvent::BestMove {
                token,
                uci: "e7e5".into()
            })
        );
        let log = fake.log();
        let from = log
            .iter()
            .position(|l| l == "ucinewgame")
            .expect("ucinewgame");
        assert_eq!(
            log[from..from + 5],
            [
                "ucinewgame",
                limit,
                other,
                "isready",
                &format!("position fen {}", g.fen()),
            ],
            "{strength:?}"
        );
        assert_eq!(log[from + 5], "go movetime 3000");
        assert_eq!(engine.config().strength, strength);
    }
}

/// The lines the fake engine got after its `n`th `ucinewgame` (1-based) up to its `isready`.
fn lines_after_new_game(log: &[String], n: usize) -> Vec<String> {
    let from = log
        .iter()
        .enumerate()
        .filter(|(_, l)| *l == "ucinewgame")
        .nth(n - 1)
        .expect("ucinewgame")
        .0;
    log[from..]
        .iter()
        .take_while(|l| *l != "isready")
        .cloned()
        .collect()
}

#[test]
fn a_reused_engine_changes_strength() {
    // Spec "A reused engine changes strength": 1800, then Max, on one process. If
    // `UCI_LimitStrength` were sent only at the first start, the second game would still be
    // limited to 1800 (regression test for exactly that).
    let (fake, cfg) = Fake::new(r#"echo "bestmove e7e5""#);
    let mut engine = Engine::start(cfg).unwrap();
    while !engine.ready() {
        engine.next_event(Duration::from_millis(50));
    }
    for strength in [Strength::Elo(1800), Strength::Max, Strength::Elo(2500)] {
        engine.new_game(strength).unwrap();
        while !engine.ready() {
            engine.next_event(Duration::from_millis(50));
        }
    }
    let log = fake.log();
    assert_eq!(
        lines_after_new_game(&log, 1),
        [
            "ucinewgame",
            "setoption name UCI_LimitStrength value true",
            "setoption name UCI_Elo value 1800"
        ]
    );
    assert_eq!(
        lines_after_new_game(&log, 2),
        [
            "ucinewgame",
            "setoption name UCI_LimitStrength value false",
            "setoption name Skill Level value 20"
        ]
    );
    assert_eq!(
        lines_after_new_game(&log, 3),
        [
            "ucinewgame",
            "setoption name UCI_LimitStrength value true",
            "setoption name UCI_Elo value 2500"
        ]
    );
}

#[test]
fn new_game_while_starting_uses_the_new_strength_at_uciok() {
    let (fake, cfg) = Fake::new(r#"echo "bestmove e7e5""#);
    let mut engine = Engine::start(cfg).unwrap();
    engine.new_game(Strength::Max).unwrap();
    let g = pending_game();
    ask(&g, &mut engine);
    assert!(matches!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::BestMove { .. })
    ));
    let log = fake.log();
    assert_eq!(log[3], "setoption name UCI_LimitStrength value false");
    assert_eq!(log[4], "setoption name Skill Level value 20");
}

#[test]
fn a_clamped_range_is_used_again_for_a_later_game() {
    let (fake, cfg) = Fake::with_uci(r#"echo "bestmove e7e5""#, &format!("echo '{ELO_LINE}'"));
    let mut engine = Engine::start(cfg).unwrap();
    while !engine.ready() {
        engine.next_event(Duration::from_millis(50));
    }
    engine.new_game(Strength::Elo(3190)).unwrap();
    while !engine.ready() {
        engine.next_event(Duration::from_millis(50));
    }
    assert_eq!(
        lines_after_new_game(&fake.log(), 1)[2],
        "setoption name UCI_Elo value 2800"
    );
}

#[test]
fn new_game_on_the_real_engine_keeps_working() {
    let Some(path) = real_engine() else { return };
    let mut engine = Engine::start(real_config(path, Strength::Max)).unwrap();
    for strength in [Strength::Elo(1320), Strength::Elo(1500), Strength::Max] {
        engine.new_game(strength).unwrap();
        let mut g = pending_game();
        ask(&g, &mut engine);
        let ev = engine.next_event(Duration::from_secs(10)).unwrap();
        assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    }
}

#[test]
fn the_engine_refuses_commands_from_another_thread() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    std::thread::scope(|s| {
        s.spawn(|| {
            assert!(engine.go(1, &g.fen()).is_err());
            assert!(engine.new_game(Strength::Elo(1500)).is_err());
            assert!(engine.abort_search().is_err());
            assert!(engine.restart().is_err());
        })
        .join()
        .unwrap();
    });
    // Nothing happened to the engine, and the owner thread still can use it.
    assert!(engine.is_alive());
    assert!(!engine.is_searching());
    engine.go(2, &g.fen()).unwrap();
    assert!(engine.is_searching());
}

#[test]
fn a_stopped_search_answer_is_dropped_and_the_next_search_answers() {
    // The first go is silent; `stop` makes the fake answer (the stale bestmove); later gos
    // answer at once.
    let (fake, cfg) = Fake::with_stop(
        r#"if [ -e "$LOG.go1" ]; then echo "bestmove e7e5"; else touch "$LOG.go1"; fi"#,
        r#"echo "bestmove a2a3""#,
    );
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let old = ask(&g, &mut engine);
    while !fake.log().iter().any(|l| l.starts_with("go ")) {
        engine.next_event(Duration::from_millis(20));
    }
    engine.abort_search().unwrap();
    assert!(!engine.is_searching());
    let new = old + 1;
    engine.go(new, &g.fen()).unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::BestMove {
            token: new,
            uci: "e7e5".into()
        })
    );
    assert_eq!(engine.next_event(Duration::from_millis(300)), None);
    assert!(fake.log().iter().any(|l| l == "stop"));
}

#[test]
fn a_flood_of_bestmove_lines_is_bounded() {
    // 5000 bestmove lines with nobody reading: the channel holds a bounded number, the rest are
    // dropped, and the engine process is not blocked or leaked.
    let (_fake, cfg) = Fake::new(r#"for i in $(seq 1 5000); do echo "bestmove e7e5"; done"#);
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    let token = ask(&g, &mut engine);
    std::thread::sleep(Duration::from_millis(1500));
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::BestMove {
            token,
            uci: "e7e5".into()
        })
    );
}

// ---- the move limit (spec: Move limit reached) ----

#[test]
fn the_move_limit_ends_the_game_and_no_engine_is_asked() {
    let (_fake, cfg) = Fake::new(r#"echo "bestmove e7e5""#);
    let mut engine = Engine::start(cfg).unwrap();
    while !engine.ready() {
        engine.next_event(Duration::from_millis(50));
    }
    let mut g = Game::new(White, 11);
    g.set_max_plies(3);
    g.user_move_uci("e2e4").unwrap();
    let token = g.pending_reply().unwrap();
    g.engine_move_uci(token, "e7e5").unwrap();
    // The user's move is the third ply: the limit is reached on it.
    g.user_move_uci("g1f3").unwrap();
    assert_eq!(g.status(), Status::MoveLimit);
    assert_eq!(g.status_text(), Some("Draw — move limit."));
    assert_eq!(g.engine(), EngineState::Idle);
    assert_eq!(g.pending_reply(), None);
    assert!(!request_pending(&g, &mut engine).unwrap());
    assert!(!engine.is_searching());
    assert_eq!(g.user_move_uci("b8c6"), Err(MoveError::GameOver));
    // The game being over, the engine is killed.
    let pid = engine.pid().unwrap();
    assert!(cleanup_if_over(&g, &mut engine));
    assert!(pid_gone(pid));
    // Take back from the limit makes the game playable again.
    g.take_back().unwrap();
    assert_eq!(g.status(), Status::Playing);
}

#[test]
fn a_reply_that_hits_the_move_limit_is_played_and_ends_the_game() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = Game::new(White, 11);
    g.set_max_plies(2);
    g.user_move_uci("e2e4").unwrap();
    let token = g.pending_reply().unwrap();
    let ev = EngineEvent::BestMove {
        token,
        uci: "e7e5".into(),
    };
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    assert_eq!(g.status_text(), Some("Draw — move limit."));
}

#[test]
fn a_reply_refused_for_the_limit_or_the_end_is_not_an_engine_failure() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    // A game that is over by the time a reply arrives: dropped, nothing stopped, no restart.
    let mut g = Game::new(White, 11);
    g.user_move_uci("e2e4").unwrap();
    let token = g.pending_reply().unwrap();
    g.set_max_plies(1); // the limit is reached under the pending reply
    let ev = EngineEvent::BestMove {
        token,
        uci: "e7e5".into(),
    };
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Dropped);
    assert_ne!(g.engine(), EngineState::Stopped);
    assert_eq!(g.moves(), ["e4"]);
}

#[test]
fn the_thread_check_does_not_apply_to_kill_and_drop() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let pid = engine.pid().unwrap();
    std::thread::scope(|s| {
        s.spawn(|| engine.kill()).join().unwrap();
    });
    assert!(pid_gone(pid));
}

// ---- an engine that dies with no search in flight ----

#[test]
fn a_handshake_timeout_without_a_search_is_reported_as_died() {
    let mut cfg = EngineConfig::new("/bin/cat", Strength::Elo(1800)); // never says uciok
    cfg.startup_timeout = Duration::from_millis(300);
    let mut engine = Engine::start(cfg).unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Died {
            failure: Failure::Hung
        })
    );
    assert!(!engine.is_alive());
    assert_eq!(engine.next_event(Duration::ZERO), None, "reported once");
}

#[test]
fn an_exit_without_a_search_is_reported_as_died_and_marks_the_game_stopped() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    while !engine.ready() {
        engine.next_event(Duration::from_millis(20));
    }
    // SAFETY: kill our own child while it is idle.
    unsafe { libc::kill(engine.pid().unwrap() as libc::pid_t, libc::SIGKILL) };
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::Died {
            failure: Failure::Crashed
        }
    );
    let mut g = Game::new(White, 11);
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Crashed)
    );
    assert_eq!(g.engine(), EngineState::Stopped);
    // After a restart the engine plays again.
    engine.restart().unwrap();
    g.engine_restarted();
    assert!(engine.is_alive());
}

#[test]
fn an_engine_that_died_after_its_game_ended_changes_nothing() {
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = pending_game();
    g.resign().unwrap();
    let ev = EngineEvent::Died {
        failure: Failure::Crashed,
    };
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Dropped);
    assert_ne!(g.engine(), EngineState::Stopped);
}

#[test]
fn saved_numbers_read_old_levels_as_the_closest_new_strength() {
    // Design 6 (migration): the levels of the versions before `engine-elo`.
    assert_eq!(Strength::from_saved(2), Some(Strength::Elo(1320)));
    assert_eq!(Strength::from_saved(6), Some(Strength::Elo(1500)));
    assert_eq!(Strength::from_saved(11), Some(Strength::Elo(1800)));
    assert_eq!(Strength::from_saved(16), Some(Strength::Elo(2100)));
    assert_eq!(Strength::from_saved(20), Some(Strength::Max));
    // The new numbers stay as they are.
    for n in [1320, 1500, 2500, 3190] {
        assert_eq!(Strength::from_saved(n), Some(Strength::Elo(n)));
    }
    for n in [0, 1, 3, 7, 19, 21, 1000, 1319, 3191, 65535] {
        assert_eq!(Strength::from_saved(n), None, "{n}");
    }
    // `newGame` does not take the old levels.
    for n in [2, 6, 11, 16] {
        assert_eq!(Strength::from_number(n), None, "{n}");
    }
}

// ---- analysis: one position at a time ----

const AFTER_E4: &str = "rnbqkbnr/pppppppp/8/8/4P3/8/PPPP1PPP/RNBQKBNR b KQkq - 0 1";
const GO_LINE: &str = "go depth 12 movetime 2000";
/// What a healthy fake engine prints for `AFTER_E4`.
const SCORED_GO: &str = r#"echo "info depth 11 seldepth 14 multipv 1 score cp 30 lowerbound nodes 9 pv e7e5"; echo "info depth 12 seldepth 14 multipv 1 score cp 25 nodes 9 pv e7e5 g1f3"; echo "bestmove e7e5 ponder g1f3""#;

fn analysis_fake(on_go: &str) -> (Fake, EngineConfig) {
    let (fake, mut cfg) = Fake::new(on_go);
    cfg.strength = Strength::Max;
    (fake, cfg)
}

fn scored(token: u64) -> EngineEvent {
    EngineEvent::Scored {
        token,
        best: "e7e5".into(),
        score: Score::Cp(25),
        pv: vec!["e7e5".into(), "g1f3".into()],
        depth: 12,
        second: None,
    }
}

#[test]
fn a_position_is_scored_by_the_real_engine() {
    let Some(path) = real_engine() else { return };
    let mut engine = Engine::start(analysis_config(path)).unwrap();
    engine.analyse(7, AFTER_E4).unwrap();
    let ev = engine.next_event(Duration::from_secs(15)).unwrap();
    let EngineEvent::Scored {
        token,
        best,
        score,
        pv,
        depth,
        second: _,
    } = ev
    else {
        panic!("{ev:?}");
    };
    assert_eq!(token, 7);
    assert!(matches!(score, Score::Cp(v) if v.abs() <= 150), "{score:?}");
    assert!(depth >= 1);
    assert_eq!(pv[0], best);
    // The best move is legal for Black in that position.
    assert!(checked_line(AFTER_E4, &best, &pv).is_some());
    // The engine goes on: a second position, from the same process.
    let pid = engine.pid().unwrap();
    engine
        .analyse(
            8,
            "rnbqkbnr/pppp1ppp/8/4p3/4P3/8/PPPP1PPP/RNBQKBNR w KQkq - 0 2",
        )
        .unwrap();
    assert!(matches!(
        engine.next_event(Duration::from_secs(15)),
        Some(EngineEvent::Scored { token: 8, .. })
    ));
    assert_eq!(engine.pid(), Some(pid));
}

#[test]
fn a_position_that_is_over_fails_as_no_usable_line_on_the_real_engine() {
    let Some(path) = real_engine() else { return };
    let mut engine = Engine::start(analysis_config(path)).unwrap();
    // Fool's mate: White is checkmated, the engine prints `info depth 0 score mate 0`.
    engine
        .analyse(
            1,
            "rnb1kbnr/pppp1ppp/8/4p3/6Pq/5P2/PPPPP2P/RNBQKBNR w KQkq - 1 3",
        )
        .unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(10)),
        Some(EngineEvent::Failed {
            token: 1,
            failure: Failure::BadMove
        })
    );
}

#[test]
fn the_analysis_sends_exactly_the_position_and_the_go_line() {
    let (fake, cfg) = analysis_fake(SCORED_GO);
    // Asked before the handshake is done: the search is queued and sent at `readyok`.
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(3, AFTER_E4).unwrap();
    assert_eq!(engine.next_event(Duration::from_secs(5)), Some(scored(3)));
    let log = fake.log();
    let at = log.iter().position(|l| l.starts_with("position")).unwrap();
    assert_eq!(log[at], format!("position fen {AFTER_E4}"));
    assert_eq!(log[at + 1], GO_LINE);
    assert_eq!(log.iter().filter(|l| l.starts_with("go")).count(), 1);
    // `Hash` and `Threads` as for play.
    assert!(log.contains(&"setoption name Hash value 16".to_string()));
    assert!(log.contains(&"setoption name Threads value 1".to_string()));
}

#[test]
fn the_analysis_engine_has_no_strength_limit() {
    // The last game was played at the weakest level; the analysis engine is its own process
    // with its own options.
    let (fake, game_cfg) = Fake::new(SCORED_GO);
    let mut game_cfg = game_cfg;
    game_cfg.strength = Strength::Elo(1320);
    let mut game_engine = Engine::start(game_cfg).unwrap();
    let (fake2, mut cfg) = analysis_fake(SCORED_GO);
    let acfg = analysis_config("/bin/bash");
    assert_eq!(acfg.strength, Strength::Max);
    cfg.strength = acfg.strength;
    let mut engine = Engine::start_exclusive(cfg, Some(&mut game_engine)).unwrap();
    engine.analyse(1, AFTER_E4).unwrap();
    assert_eq!(engine.next_event(Duration::from_secs(5)), Some(scored(1)));
    let log = fake2.log();
    let skill = log
        .iter()
        .position(|l| l == "setoption name Skill Level value 20")
        .expect("Skill Level 20");
    let first_go = log.iter().position(|l| l.starts_with("go")).unwrap();
    assert!(skill < first_go);
    assert!(log.contains(&"setoption name UCI_LimitStrength value false".to_string()));
    assert!(!log.iter().any(|l| l.contains("UCI_Elo value")));
    drop(fake);
}

#[test]
fn an_illegal_best_move_fails_the_position() {
    let (_fake, cfg) =
        analysis_fake(r#"echo "info depth 12 score cp 25 pv e2e5"; echo "bestmove e2e5""#);
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(4, START_FEN).unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Failed {
            token: 4,
            failure: Failure::BadMove
        })
    );
}

const START_FEN: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

#[test]
fn no_usable_info_line_fails_the_position() {
    for on_go in [
        // Only a bound.
        r#"echo "info depth 12 score cp 25 lowerbound pv e2e4"; echo "bestmove e2e4""#,
        // Nothing at all.
        r#"echo "bestmove e2e4""#,
        // Hostile lines only.
        r#"echo "info depth 12 score cp 99999999999 pv e2e4"; echo "info string hi"; echo "bestmove e2e4""#,
        // Not a move.
        r#"echo "info depth 12 score cp 25 pv e2e4"; echo "bestmove (none)""#,
    ] {
        let (_fake, cfg) = analysis_fake(on_go);
        let mut engine = Engine::start(cfg).unwrap();
        engine.analyse(5, START_FEN).unwrap();
        assert_eq!(
            engine.next_event(Duration::from_secs(5)),
            Some(EngineEvent::Failed {
                token: 5,
                failure: Failure::BadMove
            }),
            "{on_go}"
        );
    }
}

#[test]
fn lines_of_an_earlier_search_do_not_leak_into_the_next_answer() {
    // The second search prints no usable line: it must not get the first one's.
    let (_fake, cfg) = analysis_fake(
        r#"if [ -e "$LOG.go1" ]; then echo "bestmove e2e4"; else touch "$LOG.go1"; echo "info depth 12 score cp 25 pv e2e4"; echo "bestmove e2e4"; fi"#,
    );
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(1, START_FEN).unwrap();
    assert!(matches!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Scored { token: 1, .. })
    ));
    engine.analyse(2, START_FEN).unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Failed {
            token: 2,
            failure: Failure::BadMove
        })
    );
}

#[test]
fn a_line_that_is_cut_to_its_legal_part_is_scored() {
    let (_fake, cfg) = analysis_fake(
        r#"echo "info depth 12 score cp 25 pv e7e5 g1f3 g1f3"; echo "bestmove e7e5""#,
    );
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(1, AFTER_E4).unwrap();
    assert_eq!(engine.next_event(Duration::from_secs(5)), Some(scored(1)));
}

#[test]
fn a_game_does_not_take_an_analysis_answer() {
    let mut g = pending_game();
    let (_fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let before = g.fen();
    assert_eq!(
        apply_event(&mut g, &mut engine, scored(1)),
        Applied::Dropped
    );
    assert_eq!(g.fen(), before);
    assert_eq!(g.engine(), EngineState::Thinking);
}

#[test]
fn an_engine_that_exits_during_an_analysis_is_a_crash() {
    let (_fake, cfg) = analysis_fake("exit 0");
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(23, AFTER_E4).unwrap();
    let pid = engine.pid().unwrap();
    assert_eq!(
        engine.next_event(Duration::from_secs(5)),
        Some(EngineEvent::Failed {
            token: 23,
            failure: Failure::Crashed
        })
    );
    assert!(wait_gone(pid, 5));
    // A new engine takes the same position.
    let (_fake2, cfg2) = analysis_fake(SCORED_GO);
    let mut fresh = Engine::start(cfg2).unwrap();
    fresh.analyse(23, AFTER_E4).unwrap();
    assert_eq!(fresh.next_event(Duration::from_secs(5)), Some(scored(23)));
}

#[test]
fn an_engine_that_never_answers_an_analysis_is_killed_after_the_limit() {
    let (_fake, mut cfg) = analysis_fake("true");
    cfg.hang_timeout = Duration::from_millis(300);
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(9, AFTER_E4).unwrap();
    let pid = engine.pid().unwrap();
    let t = Instant::now();
    assert_eq!(
        engine.next_event(Duration::from_secs(10)),
        Some(EngineEvent::Failed {
            token: 9,
            failure: Failure::Hung
        })
    );
    assert!(t.elapsed() < Duration::from_secs(4));
    assert!(wait_gone(pid, 5));
    assert!(!engine.is_alive());
}

#[test]
fn a_stopped_analysis_answers_and_the_next_position_is_scored() {
    // The first go is silent; `stop` makes the fake answer, and that answer is thrown away.
    let (fake, mut cfg) = Fake::with_stop(
        &format!(r#"if [ -e "$LOG.go1" ]; then {SCORED_GO}; else touch "$LOG.go1"; fi"#),
        r#"echo "info depth 5 score cp -300 pv a2a3"; echo "bestmove a2a3""#,
    );
    cfg.strength = Strength::Max;
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(1, AFTER_E4).unwrap();
    while !fake.log().iter().any(|l| l.starts_with("go ")) {
        engine.next_event(Duration::from_millis(20));
    }
    engine.abort_search().unwrap();
    assert!(!engine.is_searching());
    engine.analyse(2, AFTER_E4).unwrap();
    assert_eq!(engine.next_event(Duration::from_secs(5)), Some(scored(2)));
    assert_eq!(engine.next_event(Duration::from_millis(300)), None);
    assert!(engine.is_alive(), "an engine that answers `stop` is kept");
}

#[test]
fn an_engine_that_ignores_stop_during_an_analysis_is_killed_within_two_seconds() {
    let (fake, cfg) = analysis_fake("true");
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(1, AFTER_E4).unwrap();
    let pid = engine.pid().unwrap();
    while !fake.log().iter().any(|l| l.starts_with("go ")) {
        engine.next_event(Duration::from_millis(20));
    }
    engine.abort_search().unwrap();
    let t = Instant::now();
    assert_eq!(
        engine.next_event(Duration::from_secs(10)),
        Some(EngineEvent::Died {
            failure: Failure::Hung
        })
    );
    assert!(
        // The deadline in the engine is exactly 2 s after the stop; the rest is scheduling, which
        // the other tests running in parallel can delay by more than half a second.
        t.elapsed() < Duration::from_millis(4000),
        "{:?}",
        t.elapsed()
    );
    assert!(
        t.elapsed() >= Duration::from_millis(1800),
        "{:?}",
        t.elapsed()
    );
    assert!(wait_gone(pid, 5));
}

#[test]
fn a_stopped_game_search_has_no_stop_deadline() {
    // Play is unchanged: only an analysis search has to answer `stop` in time.
    let (fake, cfg) = Fake::new("true");
    let mut engine = Engine::start(cfg).unwrap();
    let g = pending_game();
    ask(&g, &mut engine);
    while !fake.log().iter().any(|l| l.starts_with("go ")) {
        engine.next_event(Duration::from_millis(20));
    }
    engine.abort_search().unwrap();
    assert!(engine.stop_deadline.is_none());
}

/// The engine processes whose command line names one of the `dirs`.
fn engines_of(dirs: &[PathBuf]) -> usize {
    let Ok(read) = std::fs::read_dir("/proc") else {
        return 0;
    };
    read.flatten()
        .filter(|e| {
            e.file_name()
                .to_string_lossy()
                .bytes()
                .all(|b| b.is_ascii_digit())
        })
        .filter(|e| {
            let Ok(cmd) = std::fs::read(e.path().join("cmdline")) else {
                return false;
            };
            let cmd = String::from_utf8_lossy(&cmd).into_owned();
            let alive = !pid_gone(e.file_name().to_string_lossy().parse().unwrap_or(0));
            alive && dirs.iter().any(|d| cmd.contains(d.to_str().unwrap()))
        })
        .count()
}

#[test]
fn the_analysis_engine_starts_only_after_the_game_engine_is_gone() {
    let (a, acfg) = Fake::new("true");
    let (b, bcfg) = analysis_fake(SCORED_GO);
    let dirs = vec![a.dir.clone(), b.dir.clone()];
    let mut game_engine = Engine::start(acfg).unwrap();
    let old = game_engine.pid().unwrap();
    // Let the game's engine get ready, as an idle engine of a game is.
    let end = Instant::now() + Duration::from_secs(5);
    while !game_engine.ready() && Instant::now() < end {
        game_engine.next_event(Duration::from_millis(20));
    }
    assert_eq!(engines_of(&dirs), 1);
    let stop = Arc::new(AtomicBool::new(false));
    let most = Arc::new(std::sync::atomic::AtomicUsize::new(0));
    let sampler = {
        let (stop, most, dirs) = (Arc::clone(&stop), Arc::clone(&most), dirs.clone());
        std::thread::spawn(move || {
            while !stop.load(Ordering::Relaxed) {
                most.fetch_max(engines_of(&dirs), Ordering::Relaxed);
                std::thread::sleep(Duration::from_millis(2));
            }
        })
    };
    let mut engine = Engine::start_exclusive(bcfg, Some(&mut game_engine)).unwrap();
    // At the return the old process is gone and reaped, the new one runs.
    assert!(!game_engine.is_alive());
    assert!(pid_gone(old));
    assert_ne!(engine.pid(), Some(old));
    engine.analyse(1, AFTER_E4).unwrap();
    assert_eq!(engine.next_event(Duration::from_secs(5)), Some(scored(1)));
    stop.store(true, Ordering::Relaxed);
    sampler.join().unwrap();
    assert!(most.load(Ordering::Relaxed) <= 1, "two engines at once");
    assert_eq!(engines_of(&dirs), 1);
}

#[test]
fn starting_the_analysis_engine_without_a_game_engine_works() {
    let (_fake, cfg) = analysis_fake(SCORED_GO);
    let mut engine = Engine::start_exclusive(cfg, None).unwrap();
    engine.analyse(1, AFTER_E4).unwrap();
    assert_eq!(engine.next_event(Duration::from_secs(5)), Some(scored(1)));
}

#[test]
fn the_analysis_refuses_a_line_break_and_another_thread() {
    let (_fake, cfg) = analysis_fake(SCORED_GO);
    let mut engine = Engine::start(cfg).unwrap();
    assert!(engine.analyse(1, "a\nquit").is_err());
    assert!(!engine.is_searching());
    let handle = std::thread::spawn(move || {
        let r = engine.analyse(1, AFTER_E4).is_err();
        (r, engine)
    });
    assert!(handle.join().unwrap().0);
}

#[test]
fn a_second_go_stops_the_search_in_flight() {
    let (fake, cfg) = Fake::with_stop("true", "echo bestmove a2a3");
    let mut engine = Engine::start(cfg).unwrap();
    while !engine.ready() {
        engine.next_event(Duration::from_millis(20));
    }
    let fen = pending_game().fen();
    engine.go(1, &fen).unwrap();
    engine.go(2, &fen).unwrap();
    assert_eq!(engine.next_event(Duration::from_millis(300)), None);
    let log = fake.log();
    let from = log.iter().position(|l| l.starts_with("go ")).unwrap();
    assert_eq!(log[from + 1], "stop", "{log:?}");
}

// ---- analysis: two lines (`local-puzzles` section 9) ----

/// What a healthy fake engine prints for a two-line search of `AFTER_E4`.
const SCORED_TWO: &str = r#"echo "info depth 12 seldepth 14 multipv 1 score cp 25 nodes 9 pv e7e5 g1f3"; echo "info depth 12 seldepth 14 multipv 2 score cp -40 nodes 9 pv c7c5 g1f3"; echo "bestmove e7e5 ponder g1f3""#;

fn next(engine: &mut Engine) -> Option<EngineEvent> {
    engine.next_event(Duration::from_secs(10))
}

#[test]
fn two_lines_send_multipv_2_before_the_search_and_give_the_second_line() {
    let (fake, cfg) = analysis_fake(SCORED_TWO);
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse_lines(4, AFTER_E4, 2).unwrap();
    assert_eq!(
        next(&mut engine),
        Some(EngineEvent::Scored {
            token: 4,
            best: "e7e5".into(),
            score: Score::Cp(25),
            pv: vec!["e7e5".into(), "g1f3".into()],
            depth: 12,
            second: Some(Alternative {
                best: "c7c5".into(),
                score: Score::Cp(-40),
                pv: vec!["c7c5".into(), "g1f3".into()],
            }),
        })
    );
    let log = fake.log();
    let at = |needle: &str| log.iter().position(|l| l == needle).unwrap();
    assert!(at("setoption name MultiPV value 2") < at(&format!("position fen {AFTER_E4}")));
    // The next one-line search sets it back.
    engine.analyse(5, AFTER_E4).unwrap();
    assert!(matches!(
        next(&mut engine),
        Some(EngineEvent::Scored {
            token: 5,
            second: None,
            ..
        })
    ));
    assert_eq!(
        fake.log().last().map(String::as_str),
        Some(GO_LINE),
        "the go line comes last"
    );
    assert!(fake
        .log()
        .contains(&"setoption name MultiPV value 1".to_string()));
}

#[test]
fn a_two_line_search_without_a_usable_second_line_gives_none() {
    for second in [
        // Missing.
        "",
        // A bound.
        r#"echo "info depth 12 multipv 2 score cp -40 lowerbound pv c7c5";"#,
        // A third line only.
        r#"echo "info depth 12 multipv 3 score cp -40 pv c7c5";"#,
        // The same move as the first line.
        r#"echo "info depth 12 multipv 2 score cp -40 pv e7e5";"#,
        // An illegal move.
        r#"echo "info depth 12 multipv 2 score cp -40 pv e2e4";"#,
        // Another depth.
        r#"echo "info depth 11 multipv 2 score cp -40 pv c7c5";"#,
    ] {
        let go = format!(
            r#"echo "info depth 12 multipv 1 score cp 25 pv e7e5 g1f3"; {second} echo "bestmove e7e5""#
        );
        let (_fake, cfg) = analysis_fake(&go);
        let mut engine = Engine::start(cfg).unwrap();
        engine.analyse_lines(1, AFTER_E4, 2).unwrap();
        assert!(
            matches!(
                next(&mut engine),
                Some(EngineEvent::Scored { second: None, .. })
            ),
            "{second}"
        );
    }
}

#[test]
fn a_second_line_in_a_one_line_search_is_dropped() {
    let (_fake, cfg) = analysis_fake(SCORED_TWO);
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse(1, AFTER_E4).unwrap();
    // The fake prints both lines whatever was asked: the second one is refused.
    let Some(EngineEvent::Scored { second, best, .. }) = next(&mut engine) else {
        panic!("not scored");
    };
    assert_eq!((second, best.as_str()), (None, "e7e5"));
}

#[test]
fn a_two_line_search_that_crashes_or_hangs_fails_like_a_one_line_search() {
    let (_fake, cfg) = analysis_fake("exit 1");
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse_lines(3, AFTER_E4, 2).unwrap();
    assert_eq!(
        next(&mut engine),
        Some(EngineEvent::Failed {
            token: 3,
            failure: Failure::Crashed
        })
    );
    let (_fake, mut cfg) = analysis_fake("sleep 30");
    cfg.hang_timeout = Duration::from_millis(300);
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse_lines(4, AFTER_E4, 2).unwrap();
    assert_eq!(
        next(&mut engine),
        Some(EngineEvent::Failed {
            token: 4,
            failure: Failure::Hung
        })
    );
}

#[test]
fn a_number_of_lines_outside_one_and_two_is_clamped() {
    let (fake, cfg) = analysis_fake(SCORED_TWO);
    let mut engine = Engine::start(cfg).unwrap();
    engine.analyse_lines(1, AFTER_E4, 200).unwrap();
    assert!(matches!(
        next(&mut engine),
        Some(EngineEvent::Scored { .. })
    ));
    engine.analyse_lines(2, AFTER_E4, 0).unwrap();
    assert!(matches!(
        next(&mut engine),
        Some(EngineEvent::Scored { .. })
    ));
    let log = fake.log();
    assert!(log.contains(&"setoption name MultiPV value 2".to_string()));
    assert!(log.contains(&"setoption name MultiPV value 1".to_string()));
    assert!(!log.iter().any(|l| l.contains("value 200")));
}

#[test]
fn the_real_engine_gives_two_lines_and_the_only_move_of_a_mate_in_one() {
    let Some(path) = real_engine() else { return };
    let mut engine = Engine::start(analysis_config(path)).unwrap();
    let fen = "r1bqkb1r/pppp1ppp/2n2n2/4p2Q/2B1P3/8/PPPP1PPP/RNB1K1NR w KQkq - 4 4";
    engine.analyse_lines(1, fen, 2).unwrap();
    let Some(EngineEvent::Scored {
        best,
        score,
        second,
        ..
    }) = engine.next_event(Duration::from_secs(15))
    else {
        panic!("not scored");
    };
    assert_eq!((best.as_str(), score), ("h5f7", Score::Mate(1)));
    let second = second.expect("a second line");
    assert_ne!(second.best, best);
    assert!(checked_line(fen, &second.best, &second.pv).is_some());
}

// ---- lc0 (Maia): the kind, the options, `go nodes 1`, failures ----

impl Fake {
    /// A fake lc0: like [`Fake::new`], but a `WeightsFile` option whose file does not exist
    /// prints an error and exits, like the real lc0. `on_go` runs for each `go`.
    fn lc0(on_go: &str) -> (Fake, EngineConfig) {
        let dir = std::env::temp_dir().join(format!(
            "paperchess-fake-lc0-{}-{}",
            std::process::id(),
            COUNTER.fetch_add(1, Ordering::Relaxed)
        ));
        std::fs::create_dir_all(&dir).unwrap();
        let weights = dir.join("weights");
        std::fs::create_dir_all(&weights).unwrap();
        let script = dir.join("lc0.sh");
        let body = format!(
            r#"#!/bin/bash
LOG="$1"
while IFS= read -r line; do
  echo "$line" >> "$LOG"
  case "$line" in
    uci) echo "id name FakeLc0"; echo uciok;;
    isready) echo readyok;;
    setoption\ name\ WeightsFile\ value\ *)
      p="${{line##*value }}"
      if [ ! -f "$p" ]; then echo "error The file $p does not exist"; exit 1; fi
      ;;
    go*) {on_go};;
    stop) true;;
    quit) exit 0;;
  esac
done
"#
        );
        std::fs::write(&script, body).unwrap();
        std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o644)).unwrap();
        let mut cfg = EngineConfig::lc0(
            "/bin/bash",
            vec![script.into_os_string(), dir.join("log").into_os_string()],
            weights,
            1500,
        );
        cfg.hang_timeout = Duration::from_secs(2);
        cfg.startup_timeout = Duration::from_secs(2);
        (Fake { dir }, cfg)
    }

    /// The weight file of `level` exists in the fake's weights dir.
    fn give_weight(&self, level: u16) {
        std::fs::write(
            self.dir.join("weights").join(format!("maia-{level}.pb.gz")),
            b"net",
        )
        .unwrap();
    }

    fn weights_dir(&self) -> PathBuf {
        self.dir.join("weights")
    }
}

/// Wait until the engine finished its handshake.
fn ready(engine: &mut Engine) {
    let end = Instant::now() + Duration::from_secs(5);
    while !engine.ready() {
        assert!(Instant::now() < end, "the handshake did not finish");
        engine.next_event(Duration::from_millis(50));
    }
}

/// Spec scenario "Play against Maia starts lc0": the lc0 option set at start —
/// `NNCacheSize 0`, `Threads 1`, the level's `WeightsFile`, `ucinewgame`, `isready` — and never
/// `UCI_LimitStrength`, `UCI_Elo` or `Skill Level`.
#[test]
fn an_lc0_start_sends_nncache_0_threads_1_the_weight_file_ucinewgame_and_isready() {
    let (fake, mut cfg) = Fake::lc0(r#"echo "bestmove e7e5""#);
    fake.give_weight(1500);
    cfg.strength = Strength::Elo(1500);
    let mut engine = Engine::start(cfg).unwrap();
    assert_eq!(engine.kind(), EngineKind::Lc0);
    ready(&mut engine);
    let log = fake.log();
    let weights = format!(
        "setoption name WeightsFile value {}",
        fake.weights_dir().join("maia-1500.pb.gz").display()
    );
    let expected = [
        "setoption name NNCacheSize value 0",
        "setoption name Threads value 1",
        weights.as_str(),
        "ucinewgame",
        "isready",
    ];
    // The five lines, in this order, after `uci` and before any `go`.
    let uci_at = log.iter().position(|l| l == "uci").unwrap();
    let first_go = log.iter().position(|l| l.starts_with("go"));
    let mut seen: Vec<&str> = log[uci_at + 1..]
        .iter()
        .map(String::as_str)
        .filter(|l| expected.contains(l))
        .take(expected.len())
        .collect();
    if let Some(g) = first_go {
        seen.retain(|l| log.iter().position(|x| x == l).unwrap() < g);
    }
    assert_eq!(seen, expected, "log: {log:?}");
    assert!(!log.iter().any(|l| l.contains("UCI_LimitStrength")));
    assert!(!log.iter().any(|l| l.contains("UCI_Elo")));
    assert!(!log.iter().any(|l| l.contains("Skill Level")));
}

/// Spec scenario "Each shipped level is its net": a level switch hot-swaps `WeightsFile`
/// (followed by `ucinewgame` and `isready`) without a restart, before the first `go`.
#[test]
fn each_shipped_level_is_its_own_net() {
    for level in [1100u16, 1500, 1900] {
        let (fake, mut cfg) = Fake::lc0(r#"echo "bestmove e7e5""#);
        fake.give_weight(level);
        cfg.strength = Strength::Elo(level);
        let mut engine = Engine::start(cfg).unwrap();
        ready(&mut engine);
        let weights = format!(
            "setoption name WeightsFile value {}",
            fake.weights_dir()
                .join(format!("maia-{level}.pb.gz"))
                .display()
        );
        let log = fake.log();
        let w = log.iter().position(|l| l == &weights).unwrap();
        assert!(
            log[w + 1] == "ucinewgame" && log[w + 2] == "isready",
            "{log:?}"
        );
        assert!(!log[..w].iter().any(|l| l.starts_with("go")), "{log:?}");
    }
}

/// Spec scenario "Maia moves with no search": the app sends exactly `go nodes 1` (never
/// `go movetime` or `go depth`), and plays the returned `bestmove` after checking it legal.
#[test]
fn maia_moves_with_no_search_go_nodes_1() {
    let (fake, cfg) = Fake::lc0(r#"echo "bestmove e7e5""#);
    fake.give_weight(1500);
    let mut engine = Engine::start(cfg).unwrap();
    ready(&mut engine);
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = next(&mut engine).unwrap();
    assert_eq!(
        ev,
        EngineEvent::BestMove {
            token,
            uci: "e7e5".to_string()
        }
    );
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    let log = fake.log();
    let goes: Vec<&String> = log.iter().filter(|l| l.starts_with("go")).collect();
    assert_eq!(goes, vec!["go nodes 1"], "{log:?}");
}

/// Spec scenario "A missing weight file": lc0 exits on a `WeightsFile` that does not exist; the
/// app treats it as failed (`Stopped`), the game is unchanged, and a restart starts lc0 again
/// with the same weight file.
#[test]
fn a_missing_weight_file_fails_lc0_and_a_restart_uses_the_same_level() {
    let (fake, cfg) = Fake::lc0(r#"echo "bestmove e7e5""#);
    // No weight file given: the fake exits on the WeightsFile option.
    let mut engine = Engine::start(cfg).unwrap();
    let mut g = pending_game();
    let fen = g.fen();
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert!(
        matches!(ev, EngineEvent::Died { .. } | EngineEvent::Failed { .. }),
        "{ev:?}"
    );
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Crashed)
    );
    assert_eq!(g.engine(), EngineState::Stopped);
    assert_eq!(g.fen(), fen, "the game is unchanged");
    // The weight appears (the package is complete again): the tap starts lc0 with the same level.
    fake.give_weight(1500);
    engine.restart().unwrap();
    ready(&mut engine);
    g.engine_restarted();
    let token = ask(&g, &mut engine);
    let ev = next(&mut engine).unwrap();
    assert_eq!(
        ev,
        EngineEvent::BestMove {
            token,
            uci: "e7e5".to_string()
        }
    );
    let log = fake.log();
    assert!(
        log.iter().any(|l| l.ends_with("maia-1500.pb.gz")),
        "{log:?}"
    );
}

/// Spec scenario "lc0 crashes during a Maia game": the process dies while computing; the game is
/// marked stopped, and after a restart a new lc0 plays a legal move for the same position.
#[test]
fn lc0_crashes_during_a_maia_game() {
    let (fake, cfg) = Fake::lc0("exit 1");
    fake.give_weight(1500);
    let mut engine = Engine::start(cfg).unwrap();
    ready(&mut engine);
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = next(&mut engine).unwrap();
    assert_eq!(
        ev,
        EngineEvent::Failed {
            token,
            failure: Failure::Crashed
        }
    );
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Crashed)
    );
    assert_eq!(g.engine(), EngineState::Stopped);
    assert!(g.moves().len() == 1, "the game is unchanged");
}

/// Spec scenario "lc0 hangs": no `bestmove` within the hang timeout after `go nodes 1`.
#[test]
fn lc0_hangs() {
    let (fake, mut cfg) = Fake::lc0("true");
    fake.give_weight(1500);
    cfg.hang_timeout = Duration::from_millis(500);
    cfg.startup_timeout = Duration::from_secs(5);
    let mut engine = Engine::start(cfg).unwrap();
    ready(&mut engine);
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::Failed {
            token,
            failure: Failure::Hung
        }
    );
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Hung)
    );
}

/// The PAPER-104 finding: a corrupt weight file does not fail at `isready`; lc0 answers the
/// first `go` with an `error …` line and no `bestmove`. The hang timeout makes it a failure.
#[test]
fn a_corrupt_weight_file_fails_at_the_first_go_with_an_error_line_and_no_bestmove() {
    let (fake, mut cfg) = Fake::lc0(r#"echo "error The file seems to be unparseable""#);
    fake.give_weight(1500);
    cfg.hang_timeout = Duration::from_millis(500);
    cfg.startup_timeout = Duration::from_secs(5);
    let mut engine = Engine::start(cfg).unwrap();
    ready(&mut engine);
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = engine.next_event(Duration::from_secs(5)).unwrap();
    assert_eq!(
        ev,
        EngineEvent::Failed {
            token,
            failure: Failure::Hung
        }
    );
    assert_eq!(
        apply_event(&mut g, &mut engine, ev),
        Applied::Stopped(Failure::Hung)
    );
    assert_eq!(g.engine(), EngineState::Stopped);
}

/// Spec scenario "Unknown options are dropped": `error Unknown option` lines (and any other
/// noise) change nothing; the engine keeps running and the next `bestmove` is still played.
#[test]
fn unknown_option_error_lines_are_dropped_and_the_engine_keeps_running() {
    let flood = r#"for i in $(seq 1 3000); do echo "error Unknown option"; done"#;
    let dir = std::env::temp_dir().join(format!(
        "paperchess-fake-lc0-noise-{}-{}",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    std::fs::create_dir_all(&dir).unwrap();
    let script = dir.join("lc0.sh");
    let body = format!(
        r#"#!/bin/bash
LOG="$1"
while IFS= read -r line; do
  echo "$line" >> "$LOG"
  case "$line" in
    uci) {flood}; echo uciok;;
    isready) echo readyok;;
    go*) echo "bestmove e7e5";;
    quit) exit 0;;
  esac
done
"#
    );
    std::fs::write(&script, body).unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o644)).unwrap();
    let weights = dir.join("weights");
    std::fs::create_dir_all(&weights).unwrap();
    std::fs::write(weights.join("maia-1500.pb.gz"), b"net").unwrap();
    let mut cfg = EngineConfig::lc0(
        "/bin/bash",
        vec![script.into_os_string(), dir.join("log").into_os_string()],
        weights,
        1500,
    );
    cfg.hang_timeout = Duration::from_secs(5);
    cfg.startup_timeout = Duration::from_secs(5);
    let fake = Fake { dir };
    let mut engine = Engine::start(cfg).unwrap();
    ready(&mut engine);
    let mut g = pending_game();
    let token = ask(&g, &mut engine);
    let ev = next(&mut engine).unwrap();
    assert_eq!(
        ev,
        EngineEvent::BestMove {
            token,
            uci: "e7e5".to_string()
        }
    );
    assert_eq!(apply_event(&mut g, &mut engine, ev), Applied::Played);
    assert!(engine.is_alive());
    let _ = fake;
}

/// The nearest shipped Maia level, ties to the higher one (`1200` → `1300`).
#[test]
fn an_unshipped_maia_level_maps_to_the_nearest_shipped_one_ties_up() {
    assert_eq!(nearest_maia_level(1200), 1300);
    assert_eq!(nearest_maia_level(1400), 1500);
    assert_eq!(nearest_maia_level(1000), 1100);
    assert_eq!(nearest_maia_level(2000), 1900);
    assert_eq!(nearest_maia_level(1500), 1500);
    for l in MAIA_LEVELS {
        assert_eq!(nearest_maia_level(l), l);
    }
}
