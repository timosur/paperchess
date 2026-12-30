//! The puzzle model: one puzzle, its validation and the normal form of `design.md` decision 2.
//!
//! A `Puzzle` is shown in the position `start_fen` with the user to move; `solution[0]` is the
//! user's move, `solution[1]` the opponent's reply and so on. For a bundled database row the
//! loader plays `Moves[0]` first (see [`Puzzle::from_db_moves`]). Everything that comes from
//! outside is untrusted: it is parsed, checked against the rules and refused without a panic.

use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::{CastlingMode, Chess, Move, Position, Role, Square};

/// The longest solution: 60 half-moves (30 of the user's) is more than any puzzle.
pub const MAX_MOVES: usize = 60;

/// The theme of a puzzle, as a code from [`Theme::ALL_LIST`]. A row of the database may carry
/// any themes; the tool keeps only these and a puzzle only these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Theme {
    MateIn1,
    MateIn2,
    Fork,
    Pin,
    BackRankMate,
    DiscoveredAttack,
    Endgame,
    HangingPiece,
}

impl Theme {
    /// All themes, in file and screen order.
    pub const ALL_LIST: [Theme; 8] = [
        Theme::MateIn1,
        Theme::MateIn2,
        Theme::Fork,
        Theme::Pin,
        Theme::BackRankMate,
        Theme::DiscoveredAttack,
        Theme::Endgame,
        Theme::HangingPiece,
    ];

    /// The code as it is stored in the file.
    pub fn as_str(self) -> &'static str {
        match self {
            Theme::MateIn1 => "mateIn1",
            Theme::MateIn2 => "mateIn2",
            Theme::Fork => "fork",
            Theme::Pin => "pin",
            Theme::BackRankMate => "backRankMate",
            Theme::DiscoveredAttack => "discoveredAttack",
            Theme::Endgame => "endgame",
            Theme::HangingPiece => "hangingPiece",
        }
    }

    /// The code from the file; `None` for anything else, so an unknown theme is dropped.
    pub fn from_code(code: &str) -> Option<Theme> {
        match code {
            "mateIn1" => Some(Theme::MateIn1),
            "mateIn2" => Some(Theme::MateIn2),
            "fork" => Some(Theme::Fork),
            "pin" => Some(Theme::Pin),
            "backRankMate" => Some(Theme::BackRankMate),
            "discoveredAttack" => Some(Theme::DiscoveredAttack),
            "endgame" => Some(Theme::Endgame),
            "hangingPiece" => Some(Theme::HangingPiece),
            _ => None,
        }
    }
}

/// One puzzle. `id` is `[A-Za-z0-9]{1,12}`; `start_fen` has the user to move; `solution` holds
/// the moves in UCI (`e2e4`, `e7e8q`), the user's first at index 0. `rating` is 0–4000 (the
/// bundled puzzles carry Lichess's; the app has no own rating). `themes` are whitelist-only.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Puzzle {
    pub id: String,
    pub start_fen: String,
    pub solution: Vec<String>,
    pub rating: u16,
    pub themes: Vec<Theme>,
}

impl Puzzle {
    /// Validate a puzzle as it will be shown. Nothing here trusts the input: every check is
    /// against the rules and the chess position itself, and a bad value is an `Err`.
    pub fn validate(&self) -> Result<(), &'static str> {
        if !valid_id(&self.id) {
            return Err("bad id");
        }
        if self.rating > 4000 {
            return Err("rating out of range");
        }
        if self.solution.is_empty() || self.solution.len() > MAX_MOVES {
            return Err("no moves or too many");
        }
        let mut pos = start_position(&self.start_fen).ok_or("bad FEN")?;
        for uci in &self.solution {
            let mv = resolve(&pos, uci).ok_or("move is not legal in the position")?;
            pos = pos
                .play(mv)
                .map_err(|_| "move is not legal in the position")?;
        }
        Ok(())
    }

    /// The position shown when a bundled puzzle starts: the file's FEN is the position **before**
    /// the opponent's first move (`Moves[0]`), so the app plays it and shows what is after.
    /// `None` when the puzzle would fail — a puzzle that fails when chosen is skipped, never
    /// shown, and another is chosen.
    pub fn start(&self) -> Option<Chess> {
        let pos = start_position(&self.start_fen)?;
        let first = resolve(&pos, self.solution.first()?)?;
        pos.play(first).ok()
    }

    /// A bundled database row in the normal form: `Moves[0]` is the opponent's first move and
    /// the user plays `Moves[1]`. `start_fen` is the position **after** that first move and
    /// `solution` is `Moves[1..]`. The whole result is validated before it is returned.
    pub fn from_db_moves(
        id: String,
        fen: &str,
        moves: &[String],
        rating: u16,
        themes: Vec<Theme>,
    ) -> Result<Puzzle, &'static str> {
        if moves.is_empty() {
            return Err("no moves");
        }
        let pos = start_position(fen).ok_or("bad FEN")?;
        let first = resolve(&pos, &moves[0]).ok_or("first move is not legal in the FEN")?;
        let after = pos
            .play(first)
            .map_err(|_| "first move is not legal in the FEN")?;
        let p = Puzzle {
            id,
            start_fen: Fen::from_position(&after, shakmaty::EnPassantMode::Legal).to_string(),
            solution: moves[1..].to_vec(),
            rating,
            themes,
        };
        p.validate()?;
        Ok(p)
    }
}

/// The position of a FEN string, or `None` for anything that is not a legal position.
pub fn start_position(fen: &str) -> Option<Chess> {
    fen.parse::<Fen>()
        .ok()?
        .into_position(CastlingMode::Standard)
        .ok()
}

/// An id is 1 to 12 ASCII letters and digits: it never leaves the file, but keeping it to a
/// safe charset makes the file trivially printable and diffable.
fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 12 && id.bytes().all(|b| b.is_ascii_alphanumeric())
}

/// The legal move a UCI string names in `pos`, or `None`. Castling is castle-aware and takes
/// both notations: `e1g1` (the king's two squares, the app's UCI) and `e1h1` (the rook's
/// square, as lila's checker does) are the same castle; no legal normal move lands there, so
/// the two never clash. A pawn reaching the last rank without a promotion piece is `None`
/// (the file always names the piece).
pub fn resolve(pos: &Chess, uci: &str) -> Option<Move> {
    let (from, to, promotion) = match uci.parse::<UciMove>() {
        Ok(UciMove::Normal {
            from,
            to,
            promotion,
        }) => (from, to, promotion),
        _ => return None,
    };
    pos.legal_moves()
        .iter()
        .filter(|m| m.from() == Some(from) && (castle_aware_to(m) == to || m.to() == to))
        .find(|m| m.promotion() == promotion)
        .copied()
}

/// Where the moving piece lands: for castling the king's square (`g1`), not the rook's (the
/// same rule as `game.rs`, repeated here so the two modules stay independent).
fn castle_aware_to(m: &Move) -> Square {
    match m {
        Move::Castle { king, rook } => {
            let file = if rook.file() > king.file() {
                shakmaty::File::G
            } else {
                shakmaty::File::C
            };
            Square::from_coords(file, king.rank())
        }
        _ => m.to(),
    }
}

/// Parse one move of an untrusted string strictly: exactly `[a-h][1-8][a-h][1-8]` with at most
/// one of `[qrbn]` behind it. Anything else is `None` — this is the shape check of the file
/// reader, before the position is known.
pub fn parse_move_strict(uci: &str) -> Option<()> {
    let b = uci.as_bytes();
    if b.len() != 4 && b.len() != 5 {
        return None;
    }
    if !(b[0].is_ascii_lowercase() && b[2].is_ascii_lowercase()) {
        return None;
    }
    if !matches!(b[1], b'1'..=b'8') || !matches!(b[3], b'1'..=b'8') {
        return None;
    }
    if b.len() == 5 && !matches!(b[4], b'q' | b'r' | b'b' | b'n') {
        return None;
    }
    Some(())
}

/// The square a string names (`e2`), or `None`.
pub fn parse_square(s: &str) -> Option<Square> {
    let b = s.as_bytes();
    if b.len() != 2 {
        return None;
    }
    if !(b[0].is_ascii_lowercase() && matches!(b[1], b'1'..=b'8')) {
        return None;
    }
    s.parse().ok()
}

/// Does a move promote to `role`? (Used by the checker and the hint.)
pub fn promotes_to(mv: &Move, role: Role) -> bool {
    mv.promotion() == Some(role)
}

#[cfg(test)]
mod tests;
