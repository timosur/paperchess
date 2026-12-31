//! The validating layer for the game messages of Lichess (design decision 5): `gameStart`,
//! `gameFull`, `gameState`, `opponentGone` and `GET /api/account/playing`. Everything here is
//! untrusted. Unknown fields are ignored, a field of the wrong type is an error of that one line,
//! and what comes out has bounded sizes and a reduced charset. Nothing panics.

use serde::Deserialize;
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Chess, Color};

/// The longest list of moves the app reads: a game of 1,000 plies is about 10 KB.
pub const MAX_PLIES: usize = 1000;
/// Clock values are clamped to 24 hours.
pub const MAX_CLOCK_MS: u64 = 24 * 60 * 60 * 1000;
/// `account/playing?nb=50` lists at most this many games; a longer list is cut to this many.
pub const MAX_PLAYING: usize = 50;
/// What a name that does not pass is called.
pub const OPPONENT: &str = "Opponent";

/// Why a message was not accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WireError {
    /// Not JSON, or a field of the wrong type.
    Malformed,
    /// A message of another type than the one asked for.
    WrongType,
    /// A field outside what the app accepts (an id, a position, a list that is too long).
    Invalid,
}

/// The status of a game (`GameStatusName` of the API). A word the app does not know counts as
/// an end, as every status other than `created` and `started` does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    Created,
    Started,
    Aborted,
    Mate,
    Resign,
    Stalemate,
    Timeout,
    Draw,
    OutOfTime,
    Cheat,
    NoStart,
    UnknownFinish,
    InsufficientMaterialClaim,
    VariantEnd,
    Unknown,
}

impl Status {
    pub const ALL: [(&'static str, Status); 14] = [
        ("created", Status::Created),
        ("started", Status::Started),
        ("aborted", Status::Aborted),
        ("mate", Status::Mate),
        ("resign", Status::Resign),
        ("stalemate", Status::Stalemate),
        ("timeout", Status::Timeout),
        ("draw", Status::Draw),
        ("outoftime", Status::OutOfTime),
        ("cheat", Status::Cheat),
        ("noStart", Status::NoStart),
        ("unknownFinish", Status::UnknownFinish),
        (
            "insufficientMaterialClaim",
            Status::InsufficientMaterialClaim,
        ),
        ("variantEnd", Status::VariantEnd),
    ];

    pub fn parse(name: &str) -> Status {
        Status::ALL
            .iter()
            .find(|(n, _)| *n == name)
            .map_or(Status::Unknown, |(_, s)| *s)
    }

    /// `false` for `created` and `started`.
    pub fn is_over(self) -> bool {
        !matches!(self, Status::Created | Status::Started)
    }
}

/// A user name as Lichess documents it: `[A-Za-z0-9_-]`, 2 to 30 characters. `None` for
/// anything else (markup, a long text, an empty one).
pub fn clean_name(raw: &str) -> Option<String> {
    let ok = (2..=30).contains(&raw.len())
        && raw
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'_' || b == b'-');
    ok.then(|| raw.to_string())
}

/// A game id: 8 letters and digits (`gameFull.id` is 8; `fullId` has 12).
pub fn clean_game_id(raw: &str) -> Option<String> {
    let ok = raw.len() == 8 && raw.bytes().all(|b| b.is_ascii_alphanumeric());
    ok.then(|| raw.to_string())
}

/// A rating, `0 ..= 4000`.
fn clean_rating(raw: Option<i64>) -> Option<u16> {
    raw.filter(|r| (0..=4000).contains(r))
        .and_then(|r| u16::try_from(r).ok())
}

/// A clock value in milliseconds, clamped to `0 ..= 24 h`; a missing or negative one is 0.
fn clean_ms(raw: Option<f64>) -> u64 {
    match raw {
        Some(v) if v.is_finite() && v > 0.0 => (v as u64).min(MAX_CLOCK_MS),
        _ => 0,
    }
}

/// A variant key such as `kingOfTheHill`: letters only, at most 20.
fn clean_key(raw: &str) -> Option<String> {
    let ok = !raw.is_empty() && raw.len() <= 20 && raw.bytes().all(|b| b.is_ascii_alphabetic());
    ok.then(|| raw.to_string())
}

/// A word such as a speed or a variant key: lowercase letters, at most 20.
fn clean_word(raw: &str) -> Option<String> {
    let ok = !raw.is_empty() && raw.len() <= 20 && raw.bytes().all(|b| b.is_ascii_lowercase());
    ok.then(|| raw.to_string())
}

fn colour_of(word: &str) -> Option<Color> {
    match word {
        "white" => Some(Color::White),
        "black" => Some(Color::Black),
        _ => None,
    }
}

/// A player of a game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Player {
    /// The lower-case id, when it is a valid one (to find the user's side).
    pub id: Option<String>,
    /// The name that may be shown: clean, or [`OPPONENT`].
    pub name: String,
    pub rating: Option<u16>,
    pub provisional: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPlayer {
    id: Option<String>,
    name: Option<String>,
    username: Option<String>,
    rating: Option<i64>,
    provisional: Option<bool>,
}

impl RawPlayer {
    fn clean(self) -> Player {
        let name = self.name.or(self.username);
        Player {
            id: self.id.as_deref().and_then(clean_name),
            name: name
                .as_deref()
                .and_then(clean_name)
                .unwrap_or_else(|| OPPONENT.to_string()),
            rating: clean_rating(self.rating),
            provisional: self.provisional.unwrap_or(false),
        }
    }
}

/// The clock of the game's time control.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClockSetting {
    pub initial_ms: u64,
    pub increment_ms: u64,
}

/// One `gameState`: the moves and the clocks.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameState {
    /// The moves as Lichess writes them, separated by spaces, at most [`MAX_PLIES`].
    pub moves: Vec<String>,
    pub wtime: u64,
    pub btime: u64,
    pub winc: u64,
    pub binc: u64,
    pub status: Status,
    pub winner: Option<Color>,
    pub wdraw: bool,
    pub bdraw: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawState {
    #[serde(rename = "type")]
    kind: Option<String>,
    moves: Option<String>,
    wtime: Option<f64>,
    btime: Option<f64>,
    winc: Option<f64>,
    binc: Option<f64>,
    status: Option<String>,
    winner: Option<String>,
    wdraw: Option<bool>,
    bdraw: Option<bool>,
}

impl RawState {
    fn clean(self) -> Result<GameState, WireError> {
        // What makes a game must be there: a line without it is not an empty running game.
        let (Some(text), Some(status), Some(_), Some(_)) =
            (self.moves, self.status.as_deref(), self.wtime, self.btime)
        else {
            return Err(WireError::Invalid);
        };
        let moves: Vec<String> = text
            .split_ascii_whitespace()
            .take(MAX_PLIES + 1)
            .map(str::to_string)
            .collect();
        if moves.len() > MAX_PLIES || moves.iter().any(|m| !(4..=5).contains(&m.len())) {
            return Err(WireError::Invalid);
        }
        Ok(GameState {
            moves,
            wtime: clean_ms(self.wtime),
            btime: clean_ms(self.btime),
            winc: clean_ms(self.winc),
            binc: clean_ms(self.binc),
            status: Status::parse(status),
            winner: self.winner.as_deref().and_then(colour_of),
            wdraw: self.wdraw.unwrap_or(false),
            bdraw: self.bdraw.unwrap_or(false),
        })
    }
}

/// `gameFull`: the whole game, at the start of the stream and after every reconnect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameFull {
    pub id: String,
    pub variant: String,
    pub speed: String,
    pub rated: bool,
    pub white: Player,
    pub black: Player,
    /// `initialFen == "startpos"`; any other value is a game the app cannot play.
    pub startpos: bool,
    pub clock: Option<ClockSetting>,
    /// `createdAt` in Unix milliseconds, when it is a number.
    pub created_at: Option<u64>,
    pub state: GameState,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawVariant {
    key: Option<String>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawClock {
    initial: Option<f64>,
    increment: Option<f64>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawFull {
    #[serde(rename = "type")]
    kind: Option<String>,
    id: Option<String>,
    variant: Option<RawVariant>,
    speed: Option<String>,
    rated: Option<bool>,
    white: Option<RawPlayer>,
    black: Option<RawPlayer>,
    #[serde(rename = "initialFen")]
    initial_fen: Option<String>,
    clock: Option<RawClock>,
    #[serde(rename = "createdAt")]
    created_at: Option<serde_json::Value>,
    state: Option<RawState>,
}

impl GameFull {
    /// The side whose player has this id or name (case-insensitive), for the signed-in user.
    pub fn colour_of(&self, user: &str) -> Option<Color> {
        let same = |p: &Player| {
            p.id.as_deref()
                .is_some_and(|i| i.eq_ignore_ascii_case(user))
                || p.name.eq_ignore_ascii_case(user)
        };
        match (same(&self.white), same(&self.black)) {
            (true, false) => Some(Color::White),
            (false, true) => Some(Color::Black),
            _ => None,
        }
    }
}

/// `opponentGone`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct OpponentGone {
    pub gone: bool,
    pub claim_win_in_seconds: Option<u32>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawGone {
    gone: Option<bool>,
    #[serde(rename = "claimWinInSeconds")]
    claim: Option<f64>,
}

/// A line of the game stream the app uses.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GameEvent {
    Full(Box<GameFull>),
    State(GameState),
    OpponentGone(OpponentGone),
    /// `chatLine` and every other type: nothing to do.
    Other,
}

/// One line of `GET /api/board/game/stream/{id}`.
pub fn game_event(line: &str) -> Result<GameEvent, WireError> {
    #[derive(Deserialize)]
    struct Kind {
        #[serde(rename = "type")]
        kind: Option<String>,
    }
    let kind = serde_json::from_str::<Kind>(line)
        .map_err(|_| WireError::Malformed)?
        .kind;
    match kind.as_deref() {
        Some("gameFull") => game_full(line).map(|f| GameEvent::Full(Box::new(f))),
        Some("gameState") => game_state(line).map(GameEvent::State),
        Some("opponentGone") => opponent_gone(line).map(GameEvent::OpponentGone),
        _ => Ok(GameEvent::Other),
    }
}

pub fn game_full(line: &str) -> Result<GameFull, WireError> {
    let raw: RawFull = serde_json::from_str(line).map_err(|_| WireError::Malformed)?;
    if raw.kind.as_deref() != Some("gameFull") {
        return Err(WireError::WrongType);
    }
    let id = raw
        .id
        .as_deref()
        .and_then(clean_game_id)
        .ok_or(WireError::Invalid)?;
    let (Some(white), Some(black)) = (raw.white, raw.black) else {
        return Err(WireError::Invalid);
    };
    Ok(GameFull {
        id,
        variant: raw
            .variant
            .and_then(|v| v.key)
            .as_deref()
            .and_then(clean_word)
            .unwrap_or_default(),
        speed: raw
            .speed
            .as_deref()
            .and_then(clean_word)
            .unwrap_or_default(),
        rated: raw.rated.unwrap_or(false),
        white: white.clean(),
        black: black.clean(),
        startpos: raw.initial_fen.as_deref() == Some("startpos"),
        clock: raw.clock.and_then(|c| {
            c.initial.map(|_| ClockSetting {
                initial_ms: clean_ms(c.initial),
                increment_ms: clean_ms(c.increment),
            })
        }),
        // Only a number counts; anything else is no time at all (the game still plays).
        created_at: raw
            .created_at
            .and_then(|v| v.as_f64())
            .filter(|v| v.is_finite() && *v > 0.0)
            .map(|v| v as u64),
        state: raw.state.ok_or(WireError::Invalid)?.clean()?,
    })
}

pub fn game_state(line: &str) -> Result<GameState, WireError> {
    let raw: RawState = serde_json::from_str(line).map_err(|_| WireError::Malformed)?;
    if raw.kind.as_deref() != Some("gameState") {
        return Err(WireError::WrongType);
    }
    raw.clean()
}

pub fn opponent_gone(line: &str) -> Result<OpponentGone, WireError> {
    #[derive(Deserialize)]
    struct Typed {
        #[serde(rename = "type")]
        kind: Option<String>,
        #[serde(flatten)]
        rest: RawGone,
    }
    let typed: Typed = serde_json::from_str(line).map_err(|_| WireError::Malformed)?;
    if typed.kind.as_deref() != Some("opponentGone") {
        return Err(WireError::WrongType);
    }
    Ok(OpponentGone {
        gone: typed.rest.gone.unwrap_or(false),
        claim_win_in_seconds: typed
            .rest
            .claim
            .filter(|v| v.is_finite() && *v >= 0.0)
            .map(|v| (v as u64).min(3600) as u32),
    })
}

/// The opponent of a game, as `gameStart` and `account/playing` give it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Opponent {
    pub name: String,
    pub rating: Option<u16>,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawOpponent {
    username: Option<String>,
    rating: Option<i64>,
}

/// A game of the user: one `gameStart` event or one entry of `nowPlaying`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayingGame {
    pub id: String,
    pub colour: Option<Color>,
    /// Shown only when it is a legal position (design 5); `None` otherwise.
    pub fen: Option<String>,
    pub source: Option<String>,
    pub speed: Option<String>,
    pub variant: Option<String>,
    pub rated: Option<bool>,
    pub has_moved: bool,
    pub is_my_turn: Option<bool>,
    pub seconds_left: Option<u32>,
    pub opponent: Opponent,
}

#[derive(Deserialize, Default)]
#[serde(default)]
struct RawPlaying {
    #[serde(rename = "gameId")]
    game_id: Option<String>,
    id: Option<String>,
    color: Option<String>,
    fen: Option<String>,
    source: Option<String>,
    speed: Option<String>,
    variant: Option<RawVariant>,
    rated: Option<bool>,
    #[serde(rename = "hasMoved")]
    has_moved: Option<bool>,
    #[serde(rename = "isMyTurn")]
    is_my_turn: Option<bool>,
    #[serde(rename = "secondsLeft")]
    seconds_left: Option<f64>,
    opponent: Option<RawOpponent>,
}

impl RawPlaying {
    fn clean(self) -> Option<PlayingGame> {
        let id = self
            .game_id
            .as_deref()
            .or(self.id.as_deref())
            .and_then(clean_game_id)?;
        let opponent = self.opponent.unwrap_or_default();
        Some(PlayingGame {
            id,
            colour: self.color.as_deref().and_then(colour_of),
            fen: self
                .fen
                .filter(|f| f.len() <= 100 && legal_fen(f))
                .map(|f| f.trim().to_string()),
            source: self.source.as_deref().and_then(clean_word),
            speed: self.speed.as_deref().and_then(clean_word),
            variant: self
                .variant
                .and_then(|v| v.key)
                .as_deref()
                .and_then(clean_key),
            rated: self.rated,
            // A missing `hasMoved` counts as moved: nothing is aborted on a guess.
            has_moved: self.has_moved.unwrap_or(true),
            is_my_turn: self.is_my_turn,
            seconds_left: self
                .seconds_left
                .filter(|v| v.is_finite() && *v >= 0.0)
                .map(|v| (v as u64).min(MAX_CLOCK_MS / 1000) as u32),
            opponent: Opponent {
                name: opponent
                    .username
                    .as_deref()
                    .and_then(clean_name)
                    .unwrap_or_else(|| OPPONENT.to_string()),
                rating: clean_rating(opponent.rating),
            },
        })
    }
}

/// Does the text parse as a legal position?
pub fn legal_fen(text: &str) -> bool {
    text.parse::<Fen>()
        .ok()
        .and_then(|f| f.into_position::<Chess>(CastlingMode::Standard).ok())
        .is_some()
}

/// The seek does not use the fen, the side (it is only a hint), whose turn it is, the time left and the opponent: a wrong type
/// in one of them must not drop the whole `gameStart` (the game is then not found). They are
/// removed here, and read as missing.
fn drop_unused_wrong_types(game: &mut serde_json::Value) {
    let Some(game) = game.as_object_mut() else {
        return;
    };
    let wrong =
        |key: &str, ok: fn(&serde_json::Value) -> bool, game: &mut serde_json::Map<_, _>| {
            if game.get(key).is_some_and(|v| !ok(v)) {
                game.remove(key);
            }
        };
    wrong("fen", serde_json::Value::is_string, game);
    wrong("color", serde_json::Value::is_string, game);
    wrong("isMyTurn", serde_json::Value::is_boolean, game);
    wrong("secondsLeft", serde_json::Value::is_number, game);
    wrong("opponent", serde_json::Value::is_object, game);
    if let Some(opponent) = game.get_mut("opponent").and_then(|o| o.as_object_mut()) {
        wrong("username", serde_json::Value::is_string, opponent);
        wrong("rating", serde_json::Value::is_i64, opponent);
    }
}

/// A `gameStart` line of the event stream (the NDJSON reader delivers it as a `Value`).
/// `Ok(None)` for another type of line. The seek and the resume read it through this one function.
pub fn game_start(line: &serde_json::Value) -> Result<Option<PlayingGame>, WireError> {
    let object = line.as_object().ok_or(WireError::Malformed)?;
    if object.get("type").and_then(serde_json::Value::as_str) != Some("gameStart") {
        return Ok(None);
    }
    let mut game = object.get("game").cloned().ok_or(WireError::Invalid)?;
    drop_unused_wrong_types(&mut game);
    let raw = serde_json::from_value::<RawPlaying>(game).map_err(|_| WireError::Invalid)?;
    raw.clean().map(Some).ok_or(WireError::Invalid)
}

/// The entries of `GET /api/account/playing`: the valid games, and how many entries the list had
/// (counted up to [`MAX_PLAYING`]), so that a full list is recognised although entries are skipped.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlayingList {
    pub games: Vec<PlayingGame>,
    pub entries: usize,
}

/// The body of `GET /api/account/playing`. Each entry of `nowPlaying` is read on its own: one that
/// cannot be read (a bad id, a field of the wrong type) is skipped and does not spoil the others.
/// At most [`MAX_PLAYING`] entries are read.
pub fn account_playing(body: &[u8]) -> Result<PlayingList, WireError> {
    #[derive(Deserialize)]
    struct List {
        #[serde(rename = "nowPlaying")]
        now_playing: Option<Vec<serde_json::Value>>,
    }
    let list: List = serde_json::from_slice(body).map_err(|_| WireError::Malformed)?;
    let entries = list.now_playing.ok_or(WireError::Invalid)?;
    let count = entries.len().min(MAX_PLAYING);
    let games = entries
        .into_iter()
        .take(MAX_PLAYING)
        .filter_map(|v| serde_json::from_value::<RawPlaying>(v).ok())
        .filter_map(RawPlaying::clean)
        .collect();
    Ok(PlayingList {
        games,
        entries: count,
    })
}
