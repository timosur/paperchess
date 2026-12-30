//! Test games for the export tests: deterministic, legal, from the chess library.

use super::{GameData, Outcome};
use shakmaty::fen::Fen;
use shakmaty::san::SanPlus;
use shakmaty::{CastlingMode, Chess, Color, EnPassantMode, Position};

/// A game of up to `plies` half-moves from `start` (standard when `None`): at each step the
/// legal move at a fixed pseudo-random index. Returns the data and the final FEN. Stops early
/// when the game ends.
pub fn sample_game(plies: usize, start: Option<&str>) -> (GameData, String) {
    let mut pos: Chess = match start {
        Some(f) => f
            .parse::<Fen>()
            .unwrap()
            .into_position(CastlingMode::Standard)
            .unwrap(),
        None => Chess::default(),
    };
    let mut sans = Vec::new();
    for i in 0..plies {
        let moves = pos.legal_moves();
        if moves.is_empty() {
            break;
        }
        let mv = moves[(i * 7 + 3) % moves.len()].clone();
        sans.push(SanPlus::from_move_and_play_unchecked(&mut pos, mv).to_string());
    }
    let fen = Fen::from_position(&pos, EnPassantMode::Legal).to_string();
    let game = GameData {
        start_fen: start.map(str::to_string),
        sans,
        outcome: Outcome::InProgress,
        termination: None,
        white: "You".into(),
        black: "Stockfish (Normal)".into(),
        date: (2026, 12, 30),
        status_text: "Game in progress".into(),
        bottom: Color::White,
    };
    (game, fen)
}
