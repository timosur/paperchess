//! The opening catalogue: a small, curated list of openings for White and for Black, compiled
//! into the binary from `backend/data/openings.json`. The names, ECO codes and lines come from
//! the Lichess `chess-openings` dataset (CC0, see `THIRD_PARTY.md`); the idea texts were written
//! for this project.
//!
//! The data is untrusted: it is parsed and checked, an entry that fails the check is left out
//! with one message, and nothing here panics on any input.

use std::collections::HashSet;

use serde::Deserialize;
use serde_json::{json, Value};
use shakmaty::fen::Fen;
use shakmaty::{Chess, EnPassantMode, Move, Position, Square};

#[cfg(test)]
mod tests;

/// The catalogue compiled into the binary.
const DATA: &str = include_str!("../data/openings.json");

/// Most half-moves a line may have (design decision 3).
pub const MAX_PLIES: usize = 24;
/// Most entries per side (design decision 2).
pub const MAX_PER_SIDE: usize = 14;
/// Fewest and most characters of an idea text (design decision 1).
pub const MIN_IDEA_CHARS: usize = 40;
pub const MAX_IDEA_CHARS: usize = 300;
/// Most characters of a name (design decision 4).
pub const MAX_NAME_CHARS: usize = 60;

/// Which side chose the opening: an opening for White is chosen by White, one for Black is the
/// answer to one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    White,
    Black,
}

impl Side {
    /// The side as the state message spells it.
    pub fn name(self) -> &'static str {
        match self {
            Side::White => "white",
            Side::Black => "black",
        }
    }
}

/// One entry of the catalogue. The positions of the line are computed when the entry is checked,
/// so a line that does not play cannot be in the list.
#[derive(Debug, Clone)]
pub struct Opening {
    pub id: String,
    pub side: Side,
    pub name: String,
    pub eco: String,
    /// The line from the start position, in SAN.
    pub san: Vec<String>,
    pub idea: String,
    /// The position after each ply: index 0 is the start, index `i` is after `san[i - 1]`.
    positions: Vec<Chess>,
    /// The moves of the line, in the order played.
    moves: Vec<Move>,
}

/// What the detail screen draws for one step of the line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Step {
    /// The position after `ply` half-moves, as a FEN.
    pub fen: String,
    /// The two squares of the move played last; nothing at the start position.
    pub mark: Option<(Square, Square)>,
}

/// One entry as it stands in the file. Every field is read loosely, so one bad entry is left out
/// and the rest of the file still loads.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Raw {
    id: String,
    side: String,
    name: String,
    eco: String,
    san: Vec<String>,
    idea: String,
}

/// The catalogue compiled into the binary, with the message of every entry left out. The app and
/// the tests use this, so a file that fails the test also fails to load in the app.
pub fn compiled() -> (Vec<Opening>, Vec<String>) {
    parse(DATA)
}

/// The catalogue compiled into the binary. Entries that fail the check are not in it.
pub fn load() -> Vec<Opening> {
    compiled().0
}

/// Parses and checks a catalogue file. Every entry that fails adds one message and is left out;
/// the good ones stay. Text that is not a JSON array of entries gives no entries and one
/// message. Nothing panics.
pub fn parse(text: &str) -> (Vec<Opening>, Vec<String>) {
    let Ok(values) = serde_json::from_str::<Vec<Value>>(text) else {
        return (
            Vec::new(),
            vec!["the file is not a JSON array of entries".to_string()],
        );
    };
    let mut openings = Vec::new();
    let mut errors = Vec::new();
    let mut ids: HashSet<String> = HashSet::new();
    let mut names: HashSet<String> = HashSet::new();
    let mut per_side = [0usize; 2];
    for value in values {
        let opening = match serde_json::from_value::<Raw>(value) {
            Ok(raw) => match checked(raw) {
                Ok(opening) => opening,
                Err(message) => {
                    errors.push(message);
                    continue;
                }
            },
            Err(_) => {
                errors.push(
                    "an entry is not an object with the fields id, side, name, eco, san, idea"
                        .to_string(),
                );
                continue;
            }
        };
        let side = match opening.side {
            Side::White => 0,
            Side::Black => 1,
        };
        if per_side[side] >= MAX_PER_SIDE {
            errors.push(format!(
                "the side `{}` already has {MAX_PER_SIDE} entries; `{}` is left out",
                opening.side.name(),
                opening.id
            ));
            continue;
        }
        if !ids.insert(opening.id.clone()) {
            errors.push(format!(
                "the id `{}` is used twice; one of them is left out",
                opening.id
            ));
            continue;
        }
        if !names.insert(opening.name.clone()) {
            errors.push(format!(
                "the name `{}` is used twice; one of them is left out",
                opening.name
            ));
            continue;
        }
        per_side[side] += 1;
        openings.push(opening);
    }
    (openings, errors)
}

/// Checks one raw entry and computes the positions of its line. The message names the first
/// problem found.
fn checked(raw: Raw) -> Result<Opening, String> {
    if raw.id.is_empty()
        || !raw
            .id
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    {
        return Err(format!("the id `{}` is not made of a-z, 0-9 and -", raw.id));
    }
    let side = match raw.side.as_str() {
        "white" => Side::White,
        "black" => Side::Black,
        other => return Err(format!("the side `{other}` is neither white nor black")),
    };
    if raw.name.is_empty() || raw.name.chars().count() > MAX_NAME_CHARS {
        return Err(format!(
            "the name of `{}` is empty or longer than {MAX_NAME_CHARS} characters",
            raw.id
        ));
    }
    if raw.name.chars().any(char::is_control) {
        return Err(format!("the name of `{}` has a control character", raw.id));
    }
    let mut eco = raw.eco.chars();
    let eco_ok = matches!(
        (eco.next(), eco.next(), eco.next(), eco.next()),
        (Some(a), Some(b), Some(c), None)
            if matches!(a, 'A'..='E') && b.is_ascii_digit() && c.is_ascii_digit()
    );
    if !eco_ok {
        return Err(format!(
            "the ECO code `{}` of `{}` does not match A00 to E99",
            raw.eco, raw.id
        ));
    }
    if raw.san.is_empty() || raw.san.len() > MAX_PLIES {
        return Err(format!(
            "the line of `{}` has {} half-moves; it must have 1 to {MAX_PLIES}",
            raw.id,
            raw.san.len()
        ));
    }
    let chars = raw.idea.chars().count();
    if !(MIN_IDEA_CHARS..=MAX_IDEA_CHARS).contains(&chars) {
        return Err(format!(
            "the idea of `{}` has {chars} characters; it must have \
             {MIN_IDEA_CHARS} to {MAX_IDEA_CHARS}",
            raw.id
        ));
    }
    if raw.idea.contains("http")
        || raw.idea.contains('\u{a9}')
        || raw.idea.contains('\n')
        || raw.idea.contains('\r')
    {
        return Err(format!(
            "the idea of `{}` has an address, a copyright sign or a line break",
            raw.id
        ));
    }
    let mut pos = Chess::default();
    let mut positions = vec![pos.clone()];
    let mut moves = Vec::with_capacity(raw.san.len());
    for (i, san) in raw.san.iter().enumerate() {
        let Ok(san_plus) = shakmaty::san::SanPlus::from_ascii(san.as_bytes()) else {
            return Err(format!(
                "the move {} of `{}`, `{san}`, is not SAN",
                i + 1,
                raw.id
            ));
        };
        let Ok(mv) = san_plus.san.to_move(&pos) else {
            return Err(format!(
                "the move {} of `{}`, `{san}`, is not legal",
                i + 1,
                raw.id
            ));
        };
        pos = pos
            .play(mv)
            .map_err(|_| format!("the move {} of `{}` cannot be played", i + 1, raw.id))?;
        positions.push(pos.clone());
        moves.push(mv);
    }
    Ok(Opening {
        id: raw.id,
        side,
        name: raw.name,
        eco: raw.eco,
        san: raw.san,
        idea: raw.idea,
        positions,
        moves,
    })
}

impl Opening {
    /// The step for `ply` half-moves shown: `ply` 0 is the start position with no mark, and a
    /// `ply` beyond the end of the line is nothing.
    pub fn step(&self, ply: usize) -> Option<Step> {
        let pos = self.positions.get(ply)?;
        let fen = Fen::from_position(pos, EnPassantMode::Legal).to_string();
        let mark = match ply.checked_sub(1).and_then(|i| self.moves.get(i)) {
            Some(m) => m.from().map(|from| (from, m.to())),
            None => None,
        };
        Some(Step { fen, mark })
    }
}

/// A JSON whole number as an `i64`, saturating: a number beyond the `i64` range (an unsigned
/// 64-bit value, or a float such as `1e30`) becomes the nearest end. A fraction, `NaN` or a
/// non-number is nothing.
fn whole_number(v: &Value) -> Option<i64> {
    if let Some(n) = v.as_i64() {
        return Some(n);
    }
    if v.as_u64().is_some() {
        return Some(i64::MAX);
    }
    let f = v.as_f64().filter(|f| f.is_finite() && f.fract() == 0.0)?;
    Some(f as i64)
}

/// Clamps a raw step value to the line: below 0 becomes the start position, above the length the
/// last position of the line.
pub fn clamp_ply(ply: i64, plies: usize) -> usize {
    match usize::try_from(ply) {
        Ok(p) => p.min(plies),
        Err(_) => 0,
    }
}

/// The catalogue screens' state: the list, the chosen side and the opening open on the detail
/// screen. It holds no game, engine or board, and writes nothing (design decision 7).
#[derive(Default)]
pub struct Catalogue {
    /// Loaded once, when the list is first opened.
    list: Option<Vec<Opening>>,
    /// The side chosen on the list; kept while the app runs.
    side: Option<Side>,
    /// The opening on the detail screen: its index in the list and the half-moves shown.
    open: Option<(usize, usize)>,
}

impl Catalogue {
    fn entries(&mut self) -> &[Opening] {
        self.list.get_or_insert_with(load)
    }

    fn side(&self) -> Side {
        self.side.unwrap_or(Side::White)
    }

    /// `openings`: shows the list (again, from the detail screen).
    pub fn show_list(&mut self) {
        self.entries();
        self.open = None;
    }

    /// `menu`: forgets the opening and the ply; the side stays.
    pub fn close(&mut self) {
        self.open = None;
    }

    /// `openingsSide`: only `white` or `black`.
    pub fn choose_side(&mut self, side: Option<&str>) {
        match side {
            Some("white") => self.side = Some(Side::White),
            Some("black") => self.side = Some(Side::Black),
            _ => eprintln!("paperchess: ignored a bad `openingsSide`"),
        }
    }

    /// `openOpening`: an id of the chosen side's list; returns whether it was found.
    pub fn open(&mut self, id: Option<&str>) -> bool {
        let side = self.side();
        let found = id.and_then(|id| {
            self.entries()
                .iter()
                .position(|o| o.id == id && o.side == side)
        });
        match found {
            Some(i) => {
                self.open = Some((i, 0));
                true
            }
            None => {
                eprintln!("paperchess: ignored an unknown `openOpening`");
                false
            }
        }
    }

    /// `openingPly`: a whole number is clamped to the line; anything else changes nothing.
    pub fn set_ply(&mut self, ply: Option<&Value>) {
        let Some((i, _)) = self.open else { return };
        let Some(n) = ply.and_then(whole_number) else {
            eprintln!("paperchess: ignored a bad `openingPly`");
            return;
        };
        let plies = self
            .list
            .as_ref()
            .and_then(|l| l.get(i))
            .map_or(0, |o| o.san.len());
        self.open = Some((i, clamp_ply(n, plies)));
    }

    /// `openings`, `openingsSide` and `opening` of the state message.
    pub fn state(&self, on_list: bool) -> [(&'static str, Value); 3] {
        let side = self.side();
        let rows: Vec<Value> = match (&self.list, on_list) {
            (Some(list), true) => list
                .iter()
                .filter(|o| o.side == side)
                .map(|o| json!({"id": o.id, "name": o.name, "eco": o.eco, "side": o.side.name()}))
                .collect(),
            _ => Vec::new(),
        };
        let detail = self
            .open
            .and_then(|(i, ply)| self.list.as_ref()?.get(i).map(|o| (o, ply)))
            .and_then(|(o, ply)| {
                let step = o.step(ply)?;
                let mark = step
                    .mark
                    .map(|(a, b)| json!({"from": a.to_string(), "to": b.to_string()}));
                Some(json!({
                    "id": o.id, "name": o.name, "eco": o.eco, "side": o.side.name(),
                    "san": o.san, "ply": ply, "fen": step.fen,
                    "mark": mark, "idea": o.idea,
                }))
            });
        [
            ("openings", Value::Array(rows)),
            ("openingsSide", json!(side.name())),
            ("opening", detail.unwrap_or(Value::Null)),
        ]
    }
}
