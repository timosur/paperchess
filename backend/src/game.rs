//! The game: position, move list, end conditions and the operations around them (new game,
//! take back, resign, flip). Pure state, no I/O: the engine, the save file and the frontend
//! are other modules.
//!
//! Everything that comes from outside (move strings, saved moves) is untrusted: it is parsed
//! and checked against the rules, a bad one is refused and leaves the game unchanged. Nothing
//! here panics on such input.

use std::sync::atomic::{AtomicU64, Ordering};

use crate::engine::Opponent;
use crate::material::{self, Material};
use crate::texts;
use shakmaty::fen::Fen;
use shakmaty::uci::UciMove;
use shakmaty::zobrist::Zobrist64;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Move, Position, Role, Square};

#[cfg(test)]
mod tests;

/// How the game stands. `Playing` until one of the end conditions holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Playing,
    /// The side to move is mated; `winner` is the other one.
    Checkmate {
        winner: Color,
    },
    Stalemate,
    ThreefoldRepetition,
    FiftyMoveRule,
    InsufficientMaterial,
    /// The game has [`MAX_PLIES`] plies: it ends, so no game is longer than a save can restore.
    MoveLimit,
    Resigned,
}

/// What the engine is doing, as far as the game state knows. There is no engine process here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EngineState {
    /// Not the engine's turn (or the game is over).
    Idle,
    /// The engine has to reply: a reply is pending.
    Thinking,
    /// The engine crashed or was stopped; no reply is pending.
    Stopped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveError {
    /// The game has ended.
    GameOver,
    /// It is not the turn of the side that tried to move.
    NotYourTurn,
    /// The string is not a move in UCI notation (`e2e4`, `e7e8q`).
    BadFormat,
    /// Not a legal move in this position.
    Illegal,
    /// A pawn reaches the last rank and no promotion piece was chosen.
    NeedsPromotion,
    /// There is no pending engine reply for this token (it was discarded or is stale).
    NoPendingReply,
    /// The game already has the most moves it may have ([`MAX_PLIES`]).
    TooManyMoves,
}

/// Why a saved game cannot be restored.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreError {
    /// The start position is not a valid FEN or not a legal position.
    BadStart,
    /// A move is malformed, illegal or comes after the end of the game.
    BadMove(MoveError),
    /// More than [`MAX_PLIES`] moves.
    TooManyMoves,
    /// The file says the game was resigned, but it is over already.
    Inconsistent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TakeBackError {
    /// No move has been played.
    NothingToTakeBack,
    /// The user resigned: the resignation stands and nothing is taken back.
    GameOver,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResignError {
    GameOver,
}

/// The most plies a game may have, live or restored from a save. Real games stay far below it
/// (the longest recorded tournament game has about 540 plies); the cap bounds the memory and
/// time a damaged or hostile save file can cost on restore, and keeps every live game
/// restorable.
pub const MAX_PLIES: usize = 1000;

/// Tokens of engine replies come from one counter for the whole process, so a token is never
/// reused: a late reply of an earlier game is refused by a later one.
static NEXT_TOKEN: AtomicU64 = AtomicU64::new(1);

fn next_token() -> u64 {
    NEXT_TOKEN.fetch_add(1, Ordering::Relaxed)
}

#[derive(Debug, Clone)]
struct Ply {
    san: String,
    uci: String,
    by_user: bool,
}

#[derive(Debug, Clone)]
pub struct Game {
    /// The id of the game: 16 lower-case hex characters, kept over take back. The save holds it
    /// and the archive names its file after it.
    id: String,
    user: Color,
    /// Who the user plays against; for Maia, `strength` is the Maia level.
    opponent: Opponent,
    strength: u16,
    orientation: Color,
    /// `positions[i]` is the position after `i` plies; `positions[0]` is the start.
    positions: Vec<Chess>,
    /// Zobrist hash of every position in `positions` (repetition and the same moves possible).
    hashes: Vec<u64>,
    plies: Vec<Ply>,
    resigned: bool,
    engine: EngineState,
    /// Identifies the pending reply; changes every time a reply becomes pending.
    pending: u64,
    max_plies: usize,
}

/// Whether `id` is a game id: exactly 16 lower-case hexadecimal characters.
pub fn is_game_id(id: &str) -> bool {
    id.len() == 16 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

static ID_COUNTER: AtomicU64 = AtomicU64::new(0);

/// A new game id: 8 bytes from `/dev/urandom`. If that cannot be read, the time in nanoseconds,
/// the process id and a counter are mixed instead (a different id for every call in a process).
pub fn new_game_id() -> String {
    use std::io::Read;
    let mut bytes = [0u8; 8];
    let random = std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut bytes))
        .is_ok();
    let n = ID_COUNTER.fetch_add(1, Ordering::Relaxed);
    if !random || bytes == [0u8; 8] {
        let nanos = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_nanos() as u64);
        let mixed = (nanos ^ (u64::from(std::process::id()) << 32))
            .wrapping_mul(0x9E37_79B9_7F4A_7C15)
            .wrapping_add(n.wrapping_mul(0xBF58_476D_1CE4_E5B9));
        bytes = mixed.to_be_bytes();
    }
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn hash_of(pos: &Chess) -> u64 {
    u64::from(pos.zobrist_hash::<Zobrist64>(EnPassantMode::Legal))
}

impl Game {
    /// A new game from the standard start against Stockfish. When the user plays Black, the
    /// engine moves first and its reply is pending.
    pub fn new(user: Color, strength: u16) -> Game {
        Game::new_with_opponent(user, Opponent::Stockfish, strength)
    }

    /// A new game from the standard start against `opponent` (for Maia, `strength` is the level).
    pub fn new_with_opponent(user: Color, opponent: Opponent, strength: u16) -> Game {
        let mut g = Game::from_position(user, strength, Chess::default());
        g.opponent = opponent;
        g
    }

    fn from_position(user: Color, strength: u16, start: Chess) -> Game {
        let mut g = Game {
            id: new_game_id(),
            user,
            opponent: Opponent::Stockfish,
            strength,
            orientation: user,
            hashes: vec![hash_of(&start)],
            positions: vec![start],
            plies: Vec::new(),
            resigned: false,
            engine: EngineState::Idle,
            pending: 0,
            max_plies: MAX_PLIES,
        };
        g.engine = g.engine_after_move();
        if g.engine == EngineState::Thinking {
            g.pending = next_token();
        }
        g
    }

    /// A game from a FEN, for tests of positions that are long to reach by moves.
    #[cfg(test)]
    pub fn from_fen(user: Color, strength: u16, fen: &str) -> Option<Game> {
        let pos: Chess = fen
            .parse::<Fen>()
            .ok()?
            .into_position(CastlingMode::Standard)
            .ok()?;
        Some(Game::from_position(user, strength, pos))
    }

    /// Restore a saved game: replay `moves` (SAN, as the move list shows them) from the
    /// position `start_fen`, checking every move against the rules. The first move that is
    /// malformed, illegal, comes after the end of the game, or beyond [`MAX_PLIES`] makes the
    /// whole restore fail, so no illegal position is ever built. `resigned` marks the game as
    /// resigned (resigning is not a move, so the list cannot tell).
    pub fn from_san_moves(
        user: Color,
        strength: u16,
        start_fen: &str,
        moves: &[String],
        resigned: bool,
    ) -> Result<Game, RestoreError> {
        if moves.len() > MAX_PLIES {
            return Err(RestoreError::TooManyMoves);
        }
        let start: Chess = start_fen
            .parse::<Fen>()
            .map_err(|_| RestoreError::BadStart)?
            .into_position(CastlingMode::Standard)
            .map_err(|_| RestoreError::BadStart)?;
        let mut g = Game::from_position(user, strength, start);
        for m in moves {
            if g.status() != Status::Playing {
                return Err(RestoreError::BadMove(MoveError::GameOver));
            }
            let san = shakmaty::san::SanPlus::from_ascii(m.as_bytes())
                .map_err(|_| RestoreError::BadMove(MoveError::BadFormat))?;
            let mv = san
                .san
                .to_move(g.pos())
                .map_err(|_| RestoreError::BadMove(MoveError::Illegal))?;
            let from = mv.from().ok_or(RestoreError::BadMove(MoveError::Illegal))?;
            let by_user = g.pos().turn() == g.user;
            g.apply(from, castle_aware_to(&mv), mv.promotion(), by_user)
                .map_err(RestoreError::BadMove)?;
        }
        if resigned {
            g.resign().map_err(|_| RestoreError::Inconsistent)?;
        }
        Ok(g)
    }

    /// The position the game started from, as a FEN (what a save file keeps).
    pub fn start_fen(&self) -> String {
        Fen::from_position(&self.positions[0], EnPassantMode::Legal).to_string()
    }

    /// Replay a list of moves in UCI notation from the start (a saved game). The first move
    /// that is malformed or illegal makes the whole restore fail; the moves alternate between
    /// White and Black, so who played them follows from `user`. `orientation` is kept as saved.
    pub fn from_uci_moves(
        user: Color,
        strength: u16,
        orientation: Color,
        moves: &[String],
    ) -> Result<Game, MoveError> {
        if moves.len() > MAX_PLIES {
            return Err(MoveError::TooManyMoves);
        }
        let mut g = Game::new(user, strength);
        for m in moves {
            if g.status() != Status::Playing {
                return Err(MoveError::GameOver);
            }
            let uci: UciMove = m.parse().map_err(|_| MoveError::BadFormat)?;
            let (from, to, promotion) = match uci {
                UciMove::Normal {
                    from,
                    to,
                    promotion,
                } => (from, to, promotion),
                _ => return Err(MoveError::BadFormat),
            };
            let by_user = g.pos().turn() == g.user;
            g.apply(from, to, promotion, by_user)?;
        }
        g.orientation = orientation;
        Ok(g)
    }

    /// The position of the game now.
    pub fn position(&self) -> &Chess {
        self.pos()
    }

    /// The position after `ply` plies (`0` is the start); `None` beyond the game.
    pub fn position_at(&self, ply: usize) -> Option<&Chess> {
        self.positions.get(ply)
    }

    /// The pieces taken and the lead of both sides after `ply` plies (`0` is the start, past
    /// the end is the end). Replayed from the moves each time, so take back and a restored save
    /// need nothing kept.
    pub fn material_at(&self, ply: usize) -> Material {
        material::at_ply(
            &self.positions,
            self.plies.iter().map(|p| p.uci.as_str()),
            ply,
        )
    }

    /// The letters of the pieces `colour` has captured, queen first.
    #[cfg(test)]
    pub fn captured(&self, colour: Color) -> String {
        self.material_at(self.plies.len())
            .captured(colour)
            .to_string()
    }

    /// The material lead of `colour` on the board, `0` when it is not ahead.
    #[cfg(test)]
    pub fn lead(&self, colour: Color) -> u8 {
        self.material_at(self.plies.len()).lead(colour)
    }

    fn pos(&self) -> &Chess {
        // `positions` always holds the start position.
        &self.positions[self.positions.len() - 1]
    }

    // ---- reading the state ----

    pub fn user(&self) -> Color {
        self.user
    }

    /// The id of the game (see [`is_game_id`]).
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Give the game the id it was saved with. Only a valid id is taken.
    pub fn set_id(&mut self, id: &str) -> bool {
        if !is_game_id(id) {
            return false;
        }
        self.id = id.to_string();
        true
    }

    pub fn strength(&self) -> u16 {
        self.strength
    }

    /// Who the user plays against.
    pub fn opponent(&self) -> Opponent {
        self.opponent
    }

    /// Set the opponent (a restored save carries it); the strength number is the caller's to set.
    pub fn set_opponent(&mut self, opponent: Opponent) {
        self.opponent = opponent;
    }

    /// The side shown at the bottom of the board.
    pub fn orientation(&self) -> Color {
        self.orientation
    }

    pub fn turn(&self) -> Color {
        self.pos().turn()
    }

    pub fn fen(&self) -> String {
        Fen::from_position(self.pos(), EnPassantMode::Legal).to_string()
    }

    pub fn legal_move_count(&self) -> usize {
        self.pos().legal_moves().len()
    }

    pub fn engine(&self) -> EngineState {
        self.engine
    }

    /// Lower the move limit, to test it without playing a thousand moves.
    #[cfg(test)]
    pub fn set_max_plies(&mut self, n: usize) {
        self.max_plies = n;
    }

    /// Token of the pending engine reply, if one is pending.
    pub fn pending_reply(&self) -> Option<u64> {
        (self.engine == EngineState::Thinking).then_some(self.pending)
    }

    /// The moves in SAN (with `+`/`#`), in order.
    pub fn moves(&self) -> Vec<&str> {
        self.plies.iter().map(|p| p.san.as_str()).collect()
    }

    /// The moves in UCI notation, in order (what a save file keeps).
    pub fn uci_moves(&self) -> Vec<&str> {
        self.plies.iter().map(|p| p.uci.as_str()).collect()
    }

    /// The move list as text: `1. e4 e5 2. Nf3`.
    pub fn move_list(&self) -> String {
        let mut out = String::new();
        for (i, p) in self.plies.iter().enumerate() {
            if !out.is_empty() {
                out.push(' ');
            }
            if i % 2 == 0 {
                out.push_str(&format!("{}. ", i / 2 + 1));
            }
            out.push_str(&p.san);
        }
        out
    }

    pub fn status(&self) -> Status {
        if self.resigned {
            return Status::Resigned;
        }
        let pos = self.pos();
        if pos.is_checkmate() {
            return Status::Checkmate {
                winner: !pos.turn(),
            };
        }
        if pos.is_stalemate() {
            return Status::Stalemate;
        }
        if pos.is_insufficient_material() {
            return Status::InsufficientMaterial;
        }
        // Only positions since the last capture or pawn move can repeat: the half-move clock
        // bounds the window, so this stays cheap however long the game is.
        let last = self.hashes.len() - 1;
        let window = &self.hashes[last.saturating_sub(pos.halfmoves() as usize)..];
        if window.iter().filter(|h| **h == self.hashes[last]).count() >= 3 {
            return Status::ThreefoldRepetition;
        }
        if pos.halfmoves() >= 100 {
            return Status::FiftyMoveRule;
        }
        if self.plies.len() >= self.max_plies {
            return Status::MoveLimit;
        }
        Status::Playing
    }

    /// The status line for an ended game; `None` while the game is on.
    pub fn status_text(&self) -> Option<&'static str> {
        match self.status() {
            Status::Playing => None,
            Status::Checkmate { winner } if winner == self.user => Some(texts::CHECKMATE_USER_WINS),
            Status::Checkmate { .. } if self.opponent == Opponent::Maia => {
                Some(texts::CHECKMATE_MAIA_WINS)
            }
            Status::Checkmate { .. } => Some(texts::CHECKMATE_ENGINE_WINS),
            Status::Stalemate => Some(texts::STALEMATE),
            Status::ThreefoldRepetition => Some(texts::THREEFOLD_REPETITION),
            Status::FiftyMoveRule => Some(texts::FIFTY_MOVE_RULE),
            Status::InsufficientMaterial => Some(texts::INSUFFICIENT_MATERIAL),
            Status::MoveLimit => Some(texts::MOVE_LIMIT),
            Status::Resigned if self.opponent == Opponent::Maia => Some(texts::RESIGNED_MAIA),
            Status::Resigned => Some(texts::RESIGNED),
        }
    }

    // ---- moves ----

    /// The user's move. A pawn move to the last rank needs `promotion`; without it the move is
    /// refused (`NeedsPromotion`) and nothing changes.
    pub fn user_move(
        &mut self,
        from: Square,
        to: Square,
        promotion: Option<Role>,
    ) -> Result<(), MoveError> {
        if self.status() != Status::Playing {
            return Err(MoveError::GameOver);
        }
        if self.turn() != self.user {
            return Err(MoveError::NotYourTurn);
        }
        self.apply(from, to, promotion, true)
    }

    /// The user's move in UCI notation (`e2e4`, `e7e8q`).
    pub fn user_move_uci(&mut self, uci: &str) -> Result<(), MoveError> {
        let (from, to, promotion) = parse_uci(uci)?;
        self.user_move(from, to, promotion)
    }

    /// The engine's reply, as its `bestmove` in UCI notation. `token` is the one from
    /// [`Game::pending_reply`]; a reply for a token that is no longer pending (taken back,
    /// resigned, engine stopped, new game) is refused and changes nothing.
    pub fn engine_move_uci(&mut self, token: u64, uci: &str) -> Result<(), MoveError> {
        if self.pending_reply() != Some(token) {
            return Err(MoveError::NoPendingReply);
        }
        let (from, to, promotion) = parse_uci(uci)?;
        self.apply(from, to, promotion, false)
    }

    fn apply(
        &mut self,
        from: Square,
        to: Square,
        promotion: Option<Role>,
        by_user: bool,
    ) -> Result<(), MoveError> {
        if self.plies.len() >= self.max_plies {
            return Err(MoveError::TooManyMoves);
        }
        let pos = self.pos();
        let m = find_move(pos, from, to, promotion)?;
        let mut next = pos.clone();
        let san = shakmaty::san::SanPlus::from_move_and_play_unchecked(&mut next, m);
        let uci = UciMove::from_move(m, CastlingMode::Standard).to_string();
        self.hashes.push(hash_of(&next));
        self.positions.push(next);
        self.plies.push(Ply {
            san: san.to_string(),
            uci,
            by_user,
        });
        self.engine = self.engine_after_move();
        if self.engine == EngineState::Thinking {
            self.pending = next_token();
        }
        Ok(())
    }

    /// The engine state once a move has been played: a reply is pending when it is the
    /// engine's turn and the game goes on; a stopped engine stays stopped.
    fn engine_after_move(&self) -> EngineState {
        if self.engine == EngineState::Stopped {
            return EngineState::Stopped;
        }
        if self.status() == Status::Playing && self.turn() != self.user {
            EngineState::Thinking
        } else {
            EngineState::Idle
        }
    }

    // ---- operations ----

    /// Undo the user's last move and the engine's reply to it (two plies). When the engine
    /// has not replied (the game ended on the user's move, the reply is pending, or the
    /// engine crashed) only the user's move goes; when only the engine's first move exists
    /// (the user plays Black) that one goes and the engine moves again. A pending reply is
    /// discarded. After a resignation nothing is taken back (`GameOver`): the resignation stands.
    pub fn take_back(&mut self) -> Result<(), TakeBackError> {
        if self.resigned {
            return Err(TakeBackError::GameOver);
        }
        let Some(last) = self.plies.last() else {
            return Err(TakeBackError::NothingToTakeBack);
        };
        let mut remove = 1;
        if !last.by_user && self.plies.len() >= 2 {
            remove = 2;
        }
        for _ in 0..remove {
            self.plies.pop();
            self.positions.pop();
            self.hashes.pop();
        }
        // Any reply that was pending is dropped: it carries the old token.
        if self.engine == EngineState::Thinking {
            self.engine = EngineState::Idle;
        }
        self.engine = self.engine_after_move();
        // The engine moves again (as Black after taking back its first move) or stays idle.
        self.pending = next_token();
        Ok(())
    }

    /// Resign: the game ends as a loss for the user. Any pending reply is discarded.
    pub fn resign(&mut self) -> Result<(), ResignError> {
        if self.status() != Status::Playing {
            return Err(ResignError::GameOver);
        }
        self.resigned = true;
        if self.engine == EngineState::Thinking {
            self.engine = EngineState::Idle;
        }
        self.pending = next_token();
        Ok(())
    }

    /// The moves the user may play now, in UCI: castling as the king's two-square move
    /// (`e1g1`), a promotion once per piece (`e7e8q`, `e7e8r`, `e7e8b`, `e7e8n`). Empty when
    /// the game is over or it is not the user's turn.
    pub fn legal_uci_moves(&self) -> Vec<String> {
        if self.status() != Status::Playing || self.turn() != self.user {
            return Vec::new();
        }
        self.pos()
            .legal_moves()
            .iter()
            .map(|m| UciMove::from_move(*m, CastlingMode::Standard).to_string())
            .collect()
    }

    /// Replace the promotion piece of the user's last move (`q`, `r`, `b` or `n`): the move is
    /// played again with the new piece and the engine's reply is pending anew. Refused, with
    /// nothing changed, when the last move is not a promotion of the user's, or after a
    /// resignation.
    pub fn change_last_promotion(&mut self, piece: char) -> Result<(), MoveError> {
        let role = match piece {
            'q' => Role::Queen,
            'r' => Role::Rook,
            'b' => Role::Bishop,
            'n' => Role::Knight,
            _ => return Err(MoveError::BadFormat),
        };
        if self.resigned {
            return Err(MoveError::GameOver);
        }
        let Some(last) = self.plies.last() else {
            return Err(MoveError::Illegal);
        };
        if !last.by_user || last.uci.len() != 5 {
            return Err(MoveError::Illegal);
        }
        let (from, to, _) = parse_uci(&last.uci)?;
        let mut changed = self.clone();
        changed.plies.pop();
        changed.positions.pop();
        changed.hashes.pop();
        if changed.engine != EngineState::Stopped {
            changed.engine = EngineState::Idle;
        }
        changed.apply(from, to, Some(role), true)?;
        *self = changed;
        Ok(())
    }

    /// Show the board from the other side. The game does not change.
    pub fn flip(&mut self) {
        self.orientation = !self.orientation;
    }

    /// The engine crashed or was stopped: no reply is pending until it is restarted.
    pub fn engine_stopped(&mut self) {
        self.engine = EngineState::Stopped;
        self.pending = next_token();
    }

    /// The engine was restarted: it replies when it is its turn.
    pub fn engine_restarted(&mut self) {
        self.engine = EngineState::Idle;
        self.engine = self.engine_after_move();
        self.pending = next_token();
    }
}

fn parse_uci(uci: &str) -> Result<(Square, Square, Option<Role>), MoveError> {
    match uci.parse::<UciMove>() {
        Ok(UciMove::Normal {
            from,
            to,
            promotion,
        }) => Ok((from, to, promotion)),
        _ => Err(MoveError::BadFormat),
    }
}

/// The legal move from `from` to `to` (standard castling is the king moving two squares).
fn find_move(
    pos: &Chess,
    from: Square,
    to: Square,
    promotion: Option<Role>,
) -> Result<Move, MoveError> {
    let moves = pos.legal_moves();
    let matching = |m: &&Move| m.from() == Some(from) && castle_aware_to(m) == to;
    let candidates: Vec<&Move> = moves.iter().filter(matching).collect();
    if let Some(m) = candidates.iter().find(|m| m.promotion() == promotion) {
        return Ok(**m);
    }
    if promotion.is_none() && candidates.iter().any(|m| m.promotion().is_some()) {
        return Err(MoveError::NeedsPromotion);
    }
    Err(MoveError::Illegal)
}

/// Where the moving piece lands: for castling the king's square (`g1`), not the rook's.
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
