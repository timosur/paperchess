//! The pure parts of the seek (`lichess-seek`): the five time controls, the request, the timings
//! and what a `gameStart` line has to say. The controller (`controller/seek.rs`) runs the seek.

use std::time::Duration;

use serde_json::Value;

/// `POST /api/board/seek`: one real-time seek, kept open until it is matched or cancelled.
pub const SEEK_PATH: &str = "/api/board/seek";
/// The app cancels a seek that nobody took after this long.
pub const SEEK_LIMIT: Duration = Duration::from_secs(20 * 60);
/// After the server closed the seek, a `gameStart` may still follow within this long.
pub const CLOSE_GRACE: Duration = Duration::from_secs(5);
/// A lobby game that starts within this long after a cancel is aborted.
pub const LATE_GUARD: Duration = Duration::from_secs(30);
/// A marker change that failed to write is tried again after this long.
pub const RETRY_WRITE: Duration = Duration::from_secs(1);

/// One of the five time controls of the seek screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Control {
    /// What the frontend sends: `10+5`.
    pub key: &'static str,
    pub label: &'static str,
    /// Minutes.
    pub time: u32,
    /// Seconds.
    pub increment: u32,
}

impl Control {
    /// Lichess's classification time: `time × 60 + 40 × increment` seconds (Rapid from 480,
    /// Classical from 1500, Blitz below 480).
    pub fn estimate(&self) -> u32 {
        self.time * 60 + 40 * self.increment
    }

    /// The speed Lichess gives the game: Rapid below 1500 s of estimate, Classical from there.
    pub fn speed(&self) -> &'static str {
        if self.estimate() >= 1500 {
            "classical"
        } else {
            "rapid"
        }
    }

    pub fn find(key: &str) -> Option<&'static Control> {
        CONTROLS.iter().find(|c| c.key == key)
    }

    /// The fields of `POST /api/board/seek`. No rating range is sent.
    pub fn form(&self, rated: bool) -> Vec<(String, String)> {
        vec![
            ("rated".to_string(), rated.to_string()),
            ("time".to_string(), self.time.to_string()),
            ("increment".to_string(), self.increment.to_string()),
        ]
    }
}

/// The five time controls, in the order of the screen.
pub const CONTROLS: [Control; 5] = [
    Control {
        key: "10+0",
        label: "Rapid 10 + 0",
        time: 10,
        increment: 0,
    },
    Control {
        key: "10+5",
        label: "Rapid 10 + 5",
        time: 10,
        increment: 5,
    },
    Control {
        key: "15+10",
        label: "Rapid 15 + 10",
        time: 15,
        increment: 10,
    },
    Control {
        key: "30+0",
        label: "Classical 30 + 0",
        time: 30,
        increment: 0,
    },
    Control {
        key: "30+20",
        label: "Classical 30 + 20",
        time: 30,
        increment: 20,
    },
];

/// `casual` or `rated`.
pub fn mode(rated: bool) -> &'static str {
    if rated {
        "rated"
    } else {
        "casual"
    }
}

/// What the seek needs from a `gameStart` line. Everything in it is untrusted: a field of the
/// wrong type is "unknown", never a panic.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GameStart {
    pub id: String,
    /// `game.source == "lobby"`: a game made by a seek (not a friend, the AI, a tournament).
    pub lobby: bool,
    /// `game.hasMoved`; a missing field counts as moved (nothing is aborted on a guess).
    pub has_moved: bool,
    pub rated: Option<bool>,
    /// `game.speed` (`rapid`, `classical`, …).
    pub speed: Option<String>,
    /// `game.secondsLeft`: the clock of the player, when the event carries it.
    pub seconds_left: Option<u64>,
}

/// The `gameStart` of an event-stream line, or `None` for another line or one without a valid
/// id (8 characters, letters and digits).
pub fn game_start(line: &Value) -> Option<GameStart> {
    if line.get("type")?.as_str()? != "gameStart" {
        return None;
    }
    let game = line.get("game")?;
    let id = game
        .get("gameId")
        .or_else(|| game.get("id"))?
        .as_str()
        .filter(|id| id.len() == 8 && id.bytes().all(|b| b.is_ascii_alphanumeric()))?;
    Some(GameStart {
        id: id.to_string(),
        lobby: game.get("source").and_then(Value::as_str) == Some("lobby"),
        has_moved: game
            .get("hasMoved")
            .and_then(Value::as_bool)
            .unwrap_or(true),
        rated: game.get("rated").and_then(Value::as_bool),
        speed: game
            .get("speed")
            .and_then(Value::as_str)
            .map(|s| s.chars().take(20).collect()),
        seconds_left: game.get("secondsLeft").and_then(Value::as_u64),
    })
}

#[cfg(test)]
mod tests;
