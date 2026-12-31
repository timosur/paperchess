//! Reading the engine's `info` lines for the analysis. Everything the engine prints is
//! untrusted: a line that does not fit the grammar of design decision 6 is `None`, never a guess,
//! never a panic, and costs no allocation beyond the small [`Info`].

/// The longest line looked at (the engine's reader drops longer lines as well).
pub const MAX_LINE: usize = 8192;
/// The most moves of a main line kept.
pub const MAX_PV: usize = 8;
/// The most centipawns accepted.
pub const MAX_CP: i32 = 32_000;
/// The largest mate distance accepted.
pub const MAX_MATE: i32 = 999;
/// The deepest depth accepted.
pub const MAX_DEPTH: u32 = 127;

/// A score from the side to move.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Score {
    /// Centipawns, within ±[`MAX_CP`].
    Cp(i32),
    /// Moves to mate, never 0; negative: the side to move gets mated.
    Mate(i32),
}

/// One accepted `info` line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Info {
    pub depth: u32,
    pub score: Score,
    /// At most [`MAX_PV`] moves in long algebraic notation, as sent.
    pub pv: Vec<String>,
}

/// Keys whose one value is a number and which are skipped.
const NUMERIC: [&str; 8] = [
    "seldepth",
    "nodes",
    "nps",
    "time",
    "hashfull",
    "tbhits",
    "currmovenumber",
    "cpuload",
];

/// A move in long algebraic notation: `e2e4`, `e7e8q`.
pub fn is_uci_move(token: &str) -> bool {
    let b = token.as_bytes();
    let square = |f: u8, r: u8| (b'a'..=b'h').contains(&f) && (b'1'..=b'8').contains(&r);
    match b.len() {
        4 | 5 => {
            square(b[0], b[1])
                && square(b[2], b[3])
                && (b.len() == 4 || matches!(b[4], b'q' | b'r' | b'b' | b'n'))
        }
        _ => false,
    }
}

fn number(token: Option<&str>) -> Option<i64> {
    let t = token?;
    if t.is_empty() || t.len() > 12 {
        return None;
    }
    let digits = t.strip_prefix('-').unwrap_or(t);
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    t.parse().ok()
}

/// Read one `info` line of a one-line search ([`parse_info_lines`] with 1 line).
pub fn parse_info(line: &[u8]) -> Option<Info> {
    parse_info_lines(line, 1).map(|(_, info)| info)
}

/// Read one `info` line (without its line break) of a search of `lines` lines (1 or 2): the line
/// number (`multipv`, 1 when the line has none) and the line. `None` for anything/ that is not an exact,
/// well-formed line with a depth and a score: not ASCII, too long, `info string`, an unknown or
/// duplicated key, a missing or bad value, a bound, a `multipv` that is not 1 to `lines`, a bad move.
pub fn parse_info_lines(line: &[u8], lines: u8) -> Option<(u8, Info)> {
    let mut line = line;
    while let [rest @ .., b'\r' | b'\n'] = line {
        line = rest;
    }
    if line.len() > MAX_LINE || !line.iter().all(|b| (0x20..0x7f).contains(b)) {
        return None;
    }
    let text = std::str::from_utf8(line).ok()?;
    let mut tokens = text.split(' ');
    if tokens.next() != Some("info") {
        return None;
    }
    let (mut depth, mut score, mut pv) = (None, None, None);
    let mut multipv = None;
    let mut skipped = [false; NUMERIC.len() + 1];
    while let Some(key) = tokens.next() {
        match key {
            "string" => return None,
            "depth" => {
                let d = number(tokens.next())?;
                if depth.is_some() || !(1..=i64::from(MAX_DEPTH)).contains(&d) {
                    return None;
                }
                depth = Some(d as u32);
            }
            "multipv" => {
                let n = number(tokens.next())?;
                if multipv.is_some() || n < 1 || n > i64::from(lines) {
                    return None;
                }
                multipv = Some(n as u8);
            }
            "score" => {
                if score.is_some() {
                    return None;
                }
                let s = match tokens.next()? {
                    "cp" => {
                        let v = number(tokens.next())?;
                        if v.abs() > i64::from(MAX_CP) {
                            return None;
                        }
                        Score::Cp(v as i32)
                    }
                    "mate" => {
                        let v = number(tokens.next())?;
                        if v == 0 || v.abs() > i64::from(MAX_MATE) {
                            return None;
                        }
                        Score::Mate(v as i32)
                    }
                    _ => return None,
                };
                score = Some(s);
            }
            // A bound is not exact, whatever follows.
            "lowerbound" | "upperbound" => return None,
            "pv" => {
                if pv.is_some() {
                    return None;
                }
                let mut moves = Vec::new();
                for token in tokens.by_ref().take(MAX_PV) {
                    if !is_uci_move(token) {
                        return None;
                    }
                    moves.push(token.to_string());
                }
                // The rest of the line is not looked at.
                pv = Some(moves);
                break;
            }
            "currmove" => {
                let slot = NUMERIC.len();
                if skipped[slot] || !is_uci_move(tokens.next()?) {
                    return None;
                }
                skipped[slot] = true;
            }
            other => {
                let slot = NUMERIC.iter().position(|k| *k == other)?;
                if skipped[slot] || number(tokens.next())? < 0 {
                    return None;
                }
                skipped[slot] = true;
            }
        }
    }
    let pv = pv.unwrap_or_default();
    Some((
        multipv.unwrap_or(1),
        Info {
            depth: depth?,
            score: score?,
            pv,
        },
    ))
}

/// The answer to a search of `fen` as far as it can be trusted: `best` must be a legal move in the
/// position, and the main line is cut at its first illegal move (applied one by one with
/// `shakmaty`); a line that does not start with `best` is replaced by `[best]`. `None` for an
/// illegal `best` or a `fen` that is not a legal position.
pub fn checked_line(fen: &str, best: &str, pv: &[String]) -> Option<Vec<String>> {
    use shakmaty::fen::Fen;
    use shakmaty::uci::UciMove;
    use shakmaty::{CastlingMode, Chess, Position};

    let pos: Chess = fen
        .parse::<Fen>()
        .ok()?
        .into_position(CastlingMode::Standard)
        .ok()?;
    let legal = |at: &Chess, m: &str| -> Option<Chess> {
        let mv = m.parse::<UciMove>().ok()?.to_move(at).ok()?;
        at.clone().play(mv).ok()
    };
    legal(&pos, best)?;
    if pv.first().map(String::as_str) != Some(best) {
        return Some(vec![best.to_string()]);
    }
    let mut at = pos;
    let mut line = Vec::new();
    for m in pv {
        match legal(&at, m) {
            Some(next) => {
                at = next;
                line.push(m.clone());
            }
            None => break,
        }
    }
    Some(line)
}

/// Keeps the lines to use: for each line number the last accepted one with the greatest depth.
#[derive(Debug, Default)]
pub struct Collector {
    best: [Option<Info>; 2],
    /// The last first and second line that reached the same depth.
    pair: Option<(Info, Info)>,
}

impl Collector {
    /// Look at one line of a one-line search; a line that is not accepted changes nothing.
    pub fn offer(&mut self, line: &[u8]) {
        self.offer_lines(line, 1);
    }

    /// Look at one line of a search of `lines` lines (1 or 2).
    pub fn offer_lines(&mut self, line: &[u8], lines: u8) {
        if let Some((n, info)) = parse_info_lines(line, lines.clamp(1, 2)) {
            let slot = &mut self.best[usize::from(n) - 1];
            if slot.as_ref().is_none_or(|b| info.depth >= b.depth) {
                *slot = Some(info);
            }
            if let [Some(a), Some(b)] = &self.best {
                if a.depth == b.depth {
                    self.pair = Some((a.clone(), b.clone()));
                }
            }
        }
    }

    /// The chosen line, or `None` when no line was accepted (the position fails).
    pub fn finish(self) -> Option<Info> {
        self.finish_lines().0
    }

    /// The first line and the second. Both are taken from the greatest depth that both reached
    /// (a search cut by its time in the middle of a depth still has the depth before), and the
    /// pair is used only when its first move is the one the first line ends with; else the
    /// first line alone.
    pub fn finish_lines(self) -> (Option<Info>, Option<Info>) {
        let [first, _] = self.best;
        match (first, self.pair) {
            (Some(f), Some((a, b))) if a.pv.first() == f.pv.first() => (Some(a), Some(b)),
            (first, _) => (first, None),
        }
    }
}

#[cfg(test)]
mod tests;
