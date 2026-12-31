//! PGN of a game (spec `export`: *A game is also exported as PGN*): the seven-tag roster, the
//! optional `SetUp`/`FEN`/`Termination` tags, SAN movetext wrapped at 80 characters, ASCII.
//! Every text is cleaned before it goes in, so no input breaks the file's shape.

use super::GameData;
use shakmaty::fen::Fen;
use shakmaty::{CastlingMode, Color, Position};

/// The movetext is wrapped so no line is longer than this.
pub const WRAP: usize = 80;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The start position is not a FEN the chess library accepts.
    BadStart,
}

/// A tag value: ASCII only, `"` and `\` and control characters become a space, anything else
/// outside ASCII becomes `?`.
pub fn tag_value(s: &str) -> String {
    s.chars()
        .map(|c| match c {
            '"' | '\\' => ' ',
            c if c.is_ascii_control() => ' ',
            c if c.is_ascii() => c,
            _ => '?',
        })
        .collect()
}

/// A SAN token with only the characters SAN uses; anything else is dropped.
fn san_token(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '=' | '-' | '@'))
        .collect()
}

fn fen_text(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | ' ' | '-'))
        .collect()
}

/// The PGN text of a game.
pub fn build(game: &GameData) -> Result<String, Error> {
    // The side to move and the move number the first token carries.
    let (mut black_to_move, mut number) = (false, 1u32);
    let mut fen_tag = None;
    if let Some(raw) = &game.start_fen {
        let fen: Fen = raw.parse().map_err(|_| Error::BadStart)?;
        let pos: shakmaty::Chess = fen
            .into_position(CastlingMode::Standard)
            .map_err(|_| Error::BadStart)?;
        black_to_move = pos.turn() == Color::Black;
        number = pos.fullmoves().get();
        fen_tag = Some(fen_text(raw));
    }

    let (y, m, d) = game.date;
    let mut out = String::new();
    let mut tag = |name: &str, value: &str| {
        out.push_str(&format!("[{name} \"{}\"]\n", tag_value(value)));
    };
    tag("Event", "Paperchess game");
    tag("Site", "Paperchess");
    tag("Date", &format!("{y:04}.{m:02}.{d:02}"));
    tag("Round", "-");
    tag("White", &game.white);
    tag("Black", &game.black);
    tag("Result", game.outcome.token());
    if let Some(fen) = &fen_tag {
        tag("SetUp", "1");
        tag("FEN", fen);
    }
    if let Some(t) = &game.termination {
        tag("Termination", t);
    }
    out.push('\n');

    let mut tokens: Vec<String> = Vec::new();
    for (i, san) in game.sans.iter().enumerate() {
        let black = black_to_move ^ (i % 2 == 1);
        let move_no = number.saturating_add(((i + usize::from(black_to_move)) / 2) as u32);
        if !black {
            tokens.push(format!("{move_no}."));
        } else if i == 0 {
            tokens.push(format!("{move_no}..."));
        }
        tokens.push(san_token(san));
    }
    tokens.push(game.outcome.token().to_string());

    let mut line = String::new();
    for token in tokens {
        if !line.is_empty() && line.len() + 1 + token.len() > WRAP {
            out.push_str(&line);
            out.push('\n');
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(&token);
    }
    out.push_str(&line);
    out.push('\n');
    Ok(out)
}

#[cfg(test)]
mod tests;
