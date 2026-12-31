//! The layout of the documents (design decision 2): a game, a position and a puzzle on pages of
//! 1404×1872 pt. Coordinates in this file are measured from the top of the page, as the design
//! describes them; [`Page`] turns them into PDF coordinates.
//!
//! A document is built in two steps so more pages can be added later (mistake pages of
//! `game-analysis`, section 5 of the change): `*_pages` returns the pages without footers, and
//! [`finish`] adds the footers `Paperchess · page N of M`, checks the size and writes the file.

use super::board::{self, View};
use super::pdf::{Content, Font, Pdf, PAGE_HEIGHT};
use super::{GameData, MistakePage};
use shakmaty::fen::Fen;
use shakmaty::san::San;
use shakmaty::{CastlingMode, Chess, Color, Position, Square};

pub const MARGIN: f32 = 102.0;
/// The most half-moves a document shows.
pub const MAX_PLIES: usize = 1000;
/// The largest PDF written.
pub const MAX_BYTES: usize = 2 * 1024 * 1024;
pub const CUT_NOTE: &str = "Only the first 1000 half-moves are shown.";

const BOARD_TOP: f32 = 220.0;
const LINE_HEIGHT: f32 = 40.0;
const MOVE_SIZE: f32 = 30.0;
const COLUMN_X: [f32; 2] = [MARGIN, MARGIN + 600.0];
/// Lines per column on page 1 and on the pages after it.
const FIRST_COLUMN_LINES: usize = 6;
const LATER_COLUMN_LINES: usize = 40;
const FIRST_LIST_TOP: f32 = 1580.0;
const LATER_LIST_TOP: f32 = 150.0;

#[derive(Debug, PartialEq, Eq)]
pub enum Error {
    /// The result would be over [`MAX_BYTES`].
    TooLong,
    /// A move of the list is not legal in the position it is played in, or the start
    /// position is not a position.
    BadGame,
    /// The FEN of a position or puzzle is not a position.
    BadPosition,
}

impl Error {
    /// The text the user sees.
    pub fn text(&self) -> &'static str {
        match self {
            Error::TooLong => "This game is too long to export.",
            Error::BadGame | Error::BadPosition => "This game cannot be exported.",
        }
    }
}

/// A page under construction: content in top-down coordinates.
#[derive(Debug)]
pub struct Page {
    pub content: Content,
}

impl Page {
    fn new() -> Page {
        Page {
            content: Content::new(),
        }
    }

    /// Text with its baseline `top` points below the top of the page.
    fn text(&mut self, x: f32, top: f32, font: Font, size: f32, s: &str) {
        self.content.text(x, PAGE_HEIGHT - top, font, size, s);
    }

    fn board(&mut self, view: &View) {
        board::draw(&mut self.content, view, MARGIN, PAGE_HEIGHT - BOARD_TOP);
    }
}

/// A game: the board of the final position, the result and the move list.
pub fn game_pages(game: &GameData) -> Result<Vec<Page>, Error> {
    let (pos, last_move) = replay(game)?;
    let mut page = Page::new();
    page.text(MARGIN, 100.0, Font::Bold, 44.0, "Paperchess game");
    let (y, m, d) = game.date;
    page.text(
        MARGIN,
        160.0,
        Font::Regular,
        28.0,
        &format!(
            "White: {} · Black: {} · {y:04}-{m:02}-{d:02}",
            game.white, game.black
        ),
    );
    page.board(&View {
        board: pos.board(),
        bottom: game.bottom,
        last_move,
        arrows: &[],
    });
    let result = if game.outcome == super::Outcome::InProgress {
        "Game in progress"
    } else {
        &game.status_text
    };
    page.text(MARGIN, 1510.0, Font::Bold, 36.0, result);

    let cut = game.sans.len() > MAX_PLIES;
    let lines = move_lines(game);
    let mut pages = vec![page];
    let mut rest = lines.as_slice();
    let take = rest.len().min(2 * FIRST_COLUMN_LINES);
    list(
        &mut pages[0],
        &rest[..take],
        FIRST_COLUMN_LINES,
        FIRST_LIST_TOP,
    );
    rest = &rest[take..];
    while !rest.is_empty() {
        let take = rest.len().min(2 * LATER_COLUMN_LINES);
        let mut p = Page::new();
        list(&mut p, &rest[..take], LATER_COLUMN_LINES, LATER_LIST_TOP);
        rest = &rest[take..];
        pages.push(p);
    }
    if cut {
        if let Some(last) = pages.last_mut() {
            last.text(MARGIN, 1775.0, Font::Bold, 26.0, CUT_NOTE);
        }
    }
    Ok(pages)
}

/// A position: the board, a title, the FEN and the side to move. `title` is the app's own
/// text (`Position after move 14`).
pub fn position_pages(
    title: &str,
    fen: &str,
    bottom: Color,
    last_move: Option<(Square, Square)>,
) -> Result<Vec<Page>, Error> {
    let pos = parse_fen(fen)?;
    let mut page = Page::new();
    page.text(MARGIN, 100.0, Font::Bold, 44.0, title);
    page.text(MARGIN, 160.0, Font::Regular, 28.0, &side_to_move(&pos));
    page.board(&View {
        board: pos.board(),
        bottom,
        last_move,
        arrows: &[],
    });
    page.text(MARGIN, 1520.0, Font::Regular, 24.0, &fen_text(fen));
    Ok(vec![page])
}

/// A puzzle: page 1 has the board, the FEN and the source; the solution is on page 2, so the
/// first page can be annotated without seeing it.
pub fn puzzle_pages(
    fen: &str,
    source: &str,
    solution: &[String],
    bottom: Color,
) -> Result<Vec<Page>, Error> {
    let pos = parse_fen(fen)?;
    let mut page = Page::new();
    page.text(
        MARGIN,
        100.0,
        Font::Bold,
        44.0,
        &format!("Puzzle — {}", side_to_move(&pos)),
    );
    page.text(MARGIN, 160.0, Font::Regular, 28.0, source);
    page.board(&View {
        board: pos.board(),
        bottom,
        last_move: None,
        arrows: &[],
    });
    page.text(MARGIN, 1520.0, Font::Regular, 24.0, &fen_text(fen));
    let mut second = Page::new();
    second.text(MARGIN, 100.0, Font::Bold, 44.0, "Solution");
    let moves = solution.iter().take(MAX_PLIES).cloned().collect::<Vec<_>>();
    let text = moves.join(" ");
    // Wrapped by hand: Helvetica 30 pt is about 17 pt a character, so 66 characters a line.
    let mut line = String::new();
    let mut top = 200.0;
    for word in text.split(' ') {
        if !line.is_empty() && line.len() + 1 + word.len() > 66 {
            second.text(MARGIN, top, Font::Regular, MOVE_SIZE, &line);
            top += LINE_HEIGHT;
            line.clear();
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() {
        second.text(MARGIN, top, Font::Regular, MOVE_SIZE, &line);
    }
    Ok(vec![page, second])
}

/// The most mistake pages of a game.
pub const MAX_MISTAKE_PAGES: usize = 20;

/// One page for each of the largest mistakes, the largest drop first, at most
/// [`MAX_MISTAKE_PAGES`]: the position before the move, the move played (grey arrow) and the
/// better one (black arrow), the mark and the evaluations. A page whose position or moves are
/// not good is left out. No pages for no mistakes.
pub fn mistake_pages(marks: &[MistakePage], bottom: Color) -> Vec<Page> {
    let mut ranked: Vec<&MistakePage> = marks.iter().collect();
    ranked.sort_by(|a, b| b.drop.total_cmp(&a.drop));
    let mut pages = Vec::new();
    for m in ranked {
        if pages.len() >= MAX_MISTAKE_PAGES {
            break;
        }
        let Ok(pos) = parse_fen(&m.fen) else {
            continue;
        };
        let square =
            |uci: &str, at: usize| uci.get(at..at + 2).and_then(|s| s.parse::<Square>().ok());
        let (Some(pf), Some(pt), Some(bf), Some(bt)) = (
            square(&m.played_uci, 0),
            square(&m.played_uci, 2),
            square(&m.best_uci, 0),
            square(&m.best_uci, 2),
        ) else {
            continue;
        };
        let arrows = [
            board::Arrow {
                from: pf,
                to: pt,
                gray: 0.45,
            },
            board::Arrow {
                from: bf,
                to: bt,
                gray: 0.0,
            },
        ];
        let dots = if m.black { "..." } else { "." };
        let mut page = Page::new();
        page.text(
            MARGIN,
            100.0,
            Font::Bold,
            44.0,
            &format!(
                "{} {}{dots} {} {}",
                m.class,
                m.number,
                ascii(&m.san),
                ascii(&m.symbol)
            ),
        );
        page.text(
            MARGIN,
            160.0,
            Font::Regular,
            28.0,
            &format!(
                "Played {} (grey arrow) · Better {} (black arrow)",
                ascii(&m.san),
                ascii(&m.best_san)
            ),
        );
        page.board(&View {
            board: pos.board(),
            bottom,
            last_move: None,
            arrows: &arrows,
        });
        page.text(
            MARGIN,
            1510.0,
            Font::Bold,
            36.0,
            &format!(
                "Evaluation before {}, after {}",
                ascii(&m.eval_before),
                ascii(&m.eval_after)
            ),
        );
        page.text(MARGIN, 1580.0, Font::Regular, 24.0, &fen_text(&m.fen));
        pages.push(page);
    }
    pages
}

/// Text for a page: the minus sign of the evaluations becomes a hyphen (the fonts have no minus).
fn ascii(s: &str) -> String {
    s.replace('\u{2212}', "-")
}

/// Add the footers, build the file and check its size against [`MAX_BYTES`].
pub fn finish(pages: Vec<Page>) -> Result<Vec<u8>, Error> {
    finish_with_limit(pages, MAX_BYTES)
}

pub fn finish_with_limit(pages: Vec<Page>, limit: usize) -> Result<Vec<u8>, Error> {
    let total = pages.len();
    let mut pdf = Pdf::new();
    for (i, mut page) in pages.into_iter().enumerate() {
        page.content.q_save();
        page.content.fill_gray(0.4);
        page.text(
            MARGIN,
            PAGE_HEIGHT - 42.0,
            Font::Regular,
            20.0,
            &format!("Paperchess · page {} of {total}", i + 1),
        );
        page.content.q_restore();
        pdf.add_page(page.content.into_bytes());
    }
    let bytes = pdf.build();
    if bytes.len() > limit {
        return Err(Error::TooLong);
    }
    Ok(bytes)
}

/// The PDF of a game.
pub fn game_pdf(game: &GameData) -> Result<Vec<u8>, Error> {
    finish(game_pages(game)?)
}

fn parse_fen(fen: &str) -> Result<Chess, Error> {
    let fen: Fen = fen.parse().map_err(|_| Error::BadPosition)?;
    fen.into_position(CastlingMode::Standard)
        .map_err(|_| Error::BadPosition)
}

fn side_to_move(pos: &Chess) -> String {
    match pos.turn() {
        Color::White => "White to move".to_string(),
        Color::Black => "Black to move".to_string(),
    }
}

/// A FEN as ASCII text for the page: only the characters a FEN has.
fn fen_text(fen: &str) -> String {
    fen.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | ' ' | '-'))
        .collect()
}

/// Play the list on the start position: the final position and the last move's squares.
fn replay(game: &GameData) -> Result<(Chess, Option<(Square, Square)>), Error> {
    let mut pos = match &game.start_fen {
        Some(f) => parse_fen(f).map_err(|_| Error::BadGame)?,
        None => Chess::default(),
    };
    let mut last = None;
    for san in &game.sans {
        let san: San = san.parse().map_err(|_| Error::BadGame)?;
        let mv = san.to_move(&pos).map_err(|_| Error::BadGame)?;
        last = mv.from().map(|from| (from, mv.to()));
        pos.play_unchecked(mv);
    }
    Ok((pos, last))
}

/// The numbered lines of the move list, `12. Nf3 Nc6`, at most [`MAX_PLIES`] half-moves.
fn move_lines(game: &GameData) -> Vec<String> {
    let (black_first, mut number) = match &game.start_fen {
        Some(f) => parse_fen(f)
            .map(|p| (p.turn() == Color::Black, p.fullmoves().get()))
            .unwrap_or((false, 1)),
        None => (false, 1),
    };
    let sans: Vec<String> = game
        .sans
        .iter()
        .take(MAX_PLIES)
        .map(|s| ascii_san(s))
        .collect();
    let mut lines = Vec::new();
    let mut i = 0;
    if black_first && !sans.is_empty() {
        lines.push(format!("{number}... {}", sans[0]));
        number = number.saturating_add(1);
        i = 1;
    }
    while i < sans.len() {
        match sans.get(i + 1) {
            Some(b) => lines.push(format!("{number}. {} {b}", sans[i])),
            None => lines.push(format!("{number}. {}", sans[i])),
        }
        number = number.saturating_add(1);
        i += 2;
    }
    lines
}

fn ascii_san(s: &str) -> String {
    s.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '#' | '=' | '-' | '@'))
        .collect()
}

/// Lines in two columns, the first filled before the second.
fn list(page: &mut Page, lines: &[String], per_column: usize, top: f32) {
    for (i, line) in lines.iter().enumerate() {
        let (col, row) = (i / per_column, i % per_column);
        page.text(
            COLUMN_X[col.min(1)],
            top + row as f32 * LINE_HEIGHT,
            Font::Regular,
            MOVE_SIZE,
            line,
        );
    }
}

#[cfg(test)]
mod tests;
