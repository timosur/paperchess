use super::*;

fn fixture(name: &str) -> Vec<String> {
    let path = format!(
        "{}/tests/fixtures/analysis/{name}.txt",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(path)
        .unwrap()
        .lines()
        .map(str::to_string)
        .collect()
}

fn collect(lines: &[String]) -> Option<Info> {
    let mut c = Collector::default();
    for l in lines {
        c.offer(l.as_bytes());
    }
    c.finish()
}

fn bestmove(lines: &[String]) -> &str {
    lines
        .iter()
        .find_map(|l| l.strip_prefix("bestmove "))
        .unwrap()
}

fn info(line: &str) -> Option<Info> {
    parse_info(line.as_bytes())
}

#[test]
fn a_quiet_position_gives_its_last_line_at_full_depth() {
    let lines = fixture("quiet_cp");
    let got = collect(&lines).unwrap();
    assert_eq!(got.depth, 12);
    assert!(
        matches!(got.score, Score::Cp(v) if v.abs() < 150),
        "{got:?}"
    );
    assert_eq!(got.pv[0], bestmove(&lines).split(' ').next().unwrap());
}

#[test]
fn a_mate_score_is_read_with_its_distance() {
    let got = collect(&fixture("mate_score")).unwrap();
    assert_eq!(got.score, Score::Mate(1));
    assert_eq!(got.pv, ["b2b8"]);
}

#[test]
fn being_mated_is_a_negative_mate_score() {
    let got = collect(&fixture("one_legal_move")).unwrap();
    assert_eq!(got.score, Score::Mate(-1));
    assert_eq!(got.pv, ["g8h8", "f7g7"]);
}

#[test]
fn a_position_that_is_over_has_no_usable_line() {
    // The engine prints `score mate 0` for checkmate and `score cp 0` for stalemate at depth 0,
    // then `bestmove (none)`.
    for name in ["mated", "stalemate"] {
        let lines = fixture(name);
        assert!(
            lines.iter().any(|l| l.starts_with("info depth 0 ")),
            "{name}"
        );
        assert_eq!(bestmove(&lines), "(none)");
        assert_eq!(collect(&lines), None, "{name}");
    }
}

#[test]
fn a_bound_line_is_not_used_and_the_last_exact_line_is() {
    let lines = fixture("bounds");
    let bound: Vec<_> = lines.iter().filter(|l| l.contains("bound")).collect();
    assert!(!bound.is_empty());
    assert!(bound.iter().all(|l| info(l).is_none()));
    let got = collect(&lines).unwrap();
    let last_bound_depth = bound
        .iter()
        .map(|l| l.split(' ').nth(2).unwrap().parse::<u32>().unwrap())
        .max()
        .unwrap();
    assert!(got.depth < last_bound_depth, "{got:?}");
    assert_eq!(got.pv[0], bestmove(&lines).split(' ').next().unwrap());
}

#[test]
fn lines_of_other_variations_are_not_used() {
    let lines = fixture("bounds_multipv");
    assert!(lines.iter().any(|l| l.contains("multipv 2")));
    for l in lines.iter().filter(|l| !l.contains("multipv 1 ")) {
        assert_eq!(info(l), None, "{l}");
    }
    let got = collect(&lines).unwrap();
    assert_eq!(got.pv[0], bestmove(&lines).split(' ').next().unwrap());
}

#[test]
fn the_ponder_move_after_bestmove_is_not_an_info_line() {
    let lines = fixture("ponder");
    assert!(bestmove(&lines).contains("ponder"));
    assert_eq!(info(lines.last().unwrap()), None);
    assert_eq!(collect(&lines).unwrap().depth, 6);
}

#[test]
fn info_string_and_other_lines_are_not_info() {
    for l in fixture("quiet_cp")
        .iter()
        .filter(|l| l.starts_with("info string"))
    {
        assert_eq!(info(l), None);
    }
    assert_eq!(info("readyok"), None);
    assert_eq!(info("info string depth 5 score cp 3"), None);
    assert_eq!(info(""), None);
}

#[test]
fn every_exact_line_of_the_recordings_is_read() {
    for name in [
        "quiet_cp",
        "mate_score",
        "one_legal_move",
        "ponder",
        "bounds",
        "bounds_multipv",
    ] {
        let mut seen = 0;
        for l in fixture(name) {
            let exact = l.starts_with("info depth ")
                && !l.contains("bound")
                && !l.contains("multipv 2")
                && !l.contains("multipv 3")
                && !l.contains("score mate 0");
            if exact {
                assert!(info(&l).is_some(), "{name}: {l}");
                seen += 1;
            }
        }
        assert!(seen > 3, "{name}");
    }
}

#[test]
fn only_the_last_exact_line_counts() {
    let mut c = Collector::default();
    c.offer(b"info depth 11 seldepth 14 multipv 1 score cp 30 lowerbound nodes 9 pv e2e4");
    c.offer(b"info depth 12 seldepth 14 multipv 1 score cp 25 nodes 9 pv e2e4 e7e5");
    let got = c.finish().unwrap();
    assert_eq!(got.score, Score::Cp(25));
    assert_eq!(got.pv, ["e2e4", "e7e5"]);
}

#[test]
fn a_shallower_line_after_a_deeper_one_does_not_replace_it() {
    let mut c = Collector::default();
    c.offer(b"info depth 12 score cp 25 pv e2e4");
    c.offer(b"info depth 9 score cp -99 pv d2d4");
    assert_eq!(c.finish().unwrap().score, Score::Cp(25));
    let mut c = Collector::default();
    c.offer(b"info depth 12 score cp 25 pv e2e4");
    c.offer(b"info depth 12 score cp 27 pv e2e4");
    assert_eq!(c.finish().unwrap().score, Score::Cp(27));
}

#[test]
fn no_usable_line_gives_nothing() {
    let mut c = Collector::default();
    c.offer(b"info depth 12 score cp 30 lowerbound pv e2e4");
    c.offer(b"info string hello");
    c.offer(b"info depth 12 score cp 99999999999 pv e2e4");
    assert_eq!(c.finish(), None);
}

#[test]
fn hostile_lines_are_ignored_without_a_panic() {
    let big = format!("info depth 12 score cp 20 pv {}", "e2e4 ".repeat(2_000_000));
    assert!(big.len() > 10_000_000);
    assert_eq!(info(&big), None);
    for l in [
        "info depth 12 score cp 99999999999 pv e2e4",
        "info depth 12 score cp 32001 pv e2e4",
        "info depth 12 score cp -32001 pv e2e4",
        "info depth 12 score mate 0 pv e2e4",
        "info depth 12 score mate 1000 pv e2e4",
        "info depth 12 score cp 20 pv e2e4 zz",
        "info depth 0 score cp 20",
        "info depth 128 score cp 20",
        "info depth 12 depth 12 score cp 20",
        "info depth 12 score cp 20 score cp 21",
        "info depth 12 score cp 20 nodes 5 nodes 6",
        "info depth 12 score cp",
        "info depth 12 score cp x",
        "info depth 12 score cp +5",
        "info depth 12 score cp  5",
        "info depth 12 score 5",
        "info depth 12 score cp 5 mystery 1",
        "info depth 12 score cp 5 nodes",
        "info depth 12 score cp 5 nodes -1",
        "info depth 12 multipv 2 score cp 5",
        "info depth 12 multipv 0 score cp 5",
        "info depth 12 score cp 5 upperbound",
        "info score cp 5",
        "info depth 12 pv e2e4",
        "info depth 12 score cp 5 pv e2e4 pv e2e4",
        "info depth 12 score cp 5 pv E2E4",
        "info depth 12 score cp 5 pv e2e9",
        "info depth 12 score cp 5 pv e7e8k",
        "info depth 12 score cp 5 pv e2e4q1",
        "info depth 12 score cp 5 currmove zz",
        "info depth 12 score cp 5\tnodes 4",
        " info depth 12 score cp 5",
        "info  depth 12 score cp 5",
        "INFO depth 12 score cp 5",
    ] {
        assert_eq!(info(l), None, "{l}");
    }
    assert_eq!(parse_info(b"info depth 12 score cp 20 pv e2e4 \xff"), None);
    assert_eq!(
        parse_info("info depth 12 score cp 20 pv e2e4 é".as_bytes()),
        None
    );
    assert_eq!(parse_info(b"info depth 12 score cp 20\0 pv e2e4"), None);
}

#[test]
fn a_line_at_the_limit_is_read_and_one_over_it_is_not() {
    let line = |extra: &str| {
        let mut l = format!("info depth 12 score cp 20 nodes 55 pv{extra}");
        while l.len() + 5 <= MAX_LINE {
            l.push_str(" e2e4");
        }
        l
    };
    let mut at_limit = line("");
    at_limit.insert_str(
        at_limit.find("nodes 55").unwrap() + 8,
        &"5".repeat(MAX_LINE - at_limit.len()),
    );
    assert_eq!(at_limit.len(), MAX_LINE);
    assert!(parse_info(at_limit.as_bytes()).is_some());
    let at = at_limit.find("nodes 55").unwrap() + 8;
    at_limit.insert(at, '5');
    assert_eq!(parse_info(at_limit.as_bytes()), None);
    let mut over = line("");
    over.push_str(" e2e4 e2e4");
    assert!(over.len() > MAX_LINE);
    assert_eq!(parse_info(over.as_bytes()), None);
}

#[test]
fn a_main_line_is_cut_at_eight_moves() {
    let line = format!("info depth 12 score cp 20 pv {}", "e2e4 ".repeat(1000));
    let got = info(&line).unwrap();
    assert_eq!(got.pv.len(), MAX_PV);
}

#[test]
fn numbers_at_their_limits_are_accepted() {
    assert_eq!(
        info("info depth 127 score cp 32000 pv e7e8q")
            .unwrap()
            .score,
        Score::Cp(32000)
    );
    assert_eq!(
        info("info depth 1 score cp -32000").unwrap().score,
        Score::Cp(-32000)
    );
    assert_eq!(
        info("info depth 1 score mate -999").unwrap().score,
        Score::Mate(-999)
    );
    assert_eq!(
        info("info depth 1 score cp 0 pv").map(|i| i.pv.len()),
        Some(0)
    );
}

#[test]
fn a_trailing_line_break_is_ignored() {
    assert!(info("info depth 3 score cp 4 pv e2e4\r\n").is_some());
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }
}

#[test]
fn random_bytes_and_mutated_real_lines_never_panic_and_stay_small() {
    let mut rng = Rng(0x9e37_79b9_7f4a_7c15);
    let mut real: Vec<Vec<u8>> = Vec::new();
    for name in ["quiet_cp", "bounds", "mate_score", "ponder"] {
        real.extend(fixture(name).into_iter().map(String::into_bytes));
    }
    let check = |line: &[u8]| {
        if let Some(i) = parse_info(line) {
            assert!(i.pv.len() <= MAX_PV);
            assert!(i.pv.iter().all(|m| is_uci_move(m)));
            assert!((1..=MAX_DEPTH).contains(&i.depth));
            // A few hundred bytes at most, whatever the line was.
            let bytes: usize = i.pv.iter().map(String::len).sum();
            assert!(bytes <= MAX_PV * 5);
        }
    };
    for _ in 0..20_000 {
        let len = (rng.next() % 200) as usize;
        let line: Vec<u8> = (0..len).map(|_| rng.next() as u8).collect();
        check(&line);
        let mut line = real[(rng.next() as usize) % real.len()].clone();
        for _ in 0..(rng.next() % 4) {
            if line.is_empty() {
                break;
            }
            let at = (rng.next() as usize) % line.len();
            match rng.next() % 4 {
                0 => line[at] = rng.next() as u8,
                1 => {
                    line.remove(at);
                }
                2 => line.insert(at, b' '),
                _ => line.truncate(at),
            }
        }
        check(&line);
    }
}

const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

fn moves(list: &[&str]) -> Vec<String> {
    list.iter().map(|m| m.to_string()).collect()
}

#[test]
fn a_legal_best_move_and_line_are_kept() {
    let pv = moves(&["e2e4", "e7e5", "g1f3"]);
    assert_eq!(checked_line(START, "e2e4", &pv), Some(pv));
}

#[test]
fn an_illegal_best_move_is_refused() {
    assert_eq!(checked_line(START, "e2e5", &moves(&["e2e5"])), None);
    assert_eq!(checked_line(START, "e7e5", &[]), None);
    assert_eq!(checked_line("not a fen", "e2e4", &[]), None);
    assert_eq!(checked_line(START, "zz", &[]), None);
}

#[test]
fn the_line_is_cut_at_its_first_illegal_move() {
    let pv = moves(&["e2e4", "e7e5", "e2e4", "g1f3"]);
    assert_eq!(
        checked_line(START, "e2e4", &pv),
        Some(moves(&["e2e4", "e7e5"]))
    );
}

#[test]
fn a_line_that_does_not_start_with_the_best_move_is_replaced() {
    assert_eq!(
        checked_line(START, "e2e4", &moves(&["d2d4", "d7d5"])),
        Some(moves(&["e2e4"]))
    );
    assert_eq!(checked_line(START, "e2e4", &[]), Some(moves(&["e2e4"])));
}

#[test]
fn castling_and_promotion_lines_are_legal() {
    let fen = "r3k2r/6P1/8/8/8/8/8/R3K2R w KQkq - 0 1";
    assert!(
        checked_line(fen, "e1g1", &moves(&["e1g1", "e8c8"]))
            .unwrap()
            .len()
            == 2
    );
    assert!(checked_line(fen, "g7g8q", &[]).is_some());
}
