//! The board of a document (design decision 2): 8×150 pt squares, light squares white, dark
//! squares grey 0.78, a 3 pt black frame, coordinates in 24 pt outside the frame, the side
//! `bottom` at the bottom, the last move marked with a 6 pt frame inside its two squares, and
//! every piece from [`super::pieces`].

use super::pdf::{Content, Font};
use super::pieces;
use shakmaty::{Board, Color, Square};

pub const SQUARE: f32 = 150.0;
pub const SIZE: f32 = 8.0 * SQUARE;
pub const DARK: f32 = 0.78;
const FRAME: f32 = 3.0;
const MARK: f32 = 6.0;
const COORD: f32 = 24.0;

/// What to draw.
pub struct View<'a> {
    pub board: &'a Board,
    pub bottom: Color,
    /// The last move's from and to squares.
    pub last_move: Option<(Square, Square)>,
    /// Arrows over the pieces (the mistake pages); none on every other page.
    pub arrows: &'a [Arrow],
}

/// An arrow from one square's centre to another's, in a grey level (0 black).
#[derive(Debug, Clone, Copy)]
pub struct Arrow {
    pub from: Square,
    pub to: Square,
    pub gray: f32,
}

/// The column and row (from the top) of a square on the page.
fn cell(sq: Square, bottom: Color) -> (f32, f32) {
    let (file, rank) = (u32::from(sq.file()) as f32, u32::from(sq.rank()) as f32);
    match bottom {
        Color::White => (file, 7.0 - rank),
        Color::Black => (7.0 - file, rank),
    }
}

/// Draw the board with its top-left corner at `(x, y_top)` (PDF coordinates, y up). The
/// coordinates and the frame lie outside that box.
pub fn draw(c: &mut Content, view: &View, x: f32, y_top: f32) {
    c.q_save();
    // Squares: all 64 are filled, light ones white.
    for sq in Square::ALL {
        let (col, row) = cell(sq, view.bottom);
        let light = (u32::from(sq.file()) + u32::from(sq.rank())) % 2 == 1;
        c.fill_gray(if light { 1.0 } else { DARK });
        c.rect(
            x + col * SQUARE,
            y_top - (row + 1.0) * SQUARE,
            SQUARE,
            SQUARE,
        );
        c.fill();
    }
    // The frame, outside the squares.
    c.stroke_gray(0.0);
    c.line_width(FRAME);
    c.rect(
        x - FRAME / 2.0,
        y_top - SIZE - FRAME / 2.0,
        SIZE + FRAME,
        SIZE + FRAME,
    );
    c.stroke();
    // The last move, inside the two squares.
    if let Some((from, to)) = view.last_move {
        c.comment("last move");
        c.line_width(MARK);
        for sq in [from, to] {
            let (col, row) = cell(sq, view.bottom);
            let half = MARK / 2.0;
            c.rect(
                x + col * SQUARE + half,
                y_top - (row + 1.0) * SQUARE + half,
                SQUARE - MARK,
                SQUARE - MARK,
            );
            c.stroke();
        }
    }
    // The pieces.
    for sq in Square::ALL {
        if let Some(piece) = view.board.piece_at(sq) {
            let (col, row) = cell(sq, view.bottom);
            pieces::draw(
                c,
                piece.color,
                piece.role,
                x + col * SQUARE,
                y_top - row * SQUARE,
                SQUARE,
            );
        }
    }
    for arrow in view.arrows {
        draw_arrow(c, arrow, view.bottom, x, y_top);
    }
    // Coordinates: files under the frame, ranks to its left.
    c.fill_gray(0.0);
    for i in 0..8u8 {
        let (file, rank) = match view.bottom {
            Color::White => (b'a' + i, b'8' - i),
            Color::Black => (b'h' - i, b'1' + i),
        };
        let centre = f32::from(i) * SQUARE + SQUARE / 2.0;
        c.text(
            x + centre - COORD * 0.28,
            y_top - SIZE - FRAME - COORD,
            Font::Regular,
            COORD,
            &(file as char).to_string(),
        );
        c.text(
            x - FRAME - COORD * 0.8,
            y_top - centre - COORD * 0.35,
            Font::Regular,
            COORD,
            &(rank as char).to_string(),
        );
    }
    c.q_restore();
}

/// A shaft of 12 pt and a head of 48 pt, from centre to centre; a zero-length arrow draws nothing.
fn draw_arrow(c: &mut Content, arrow: &Arrow, bottom: Color, x: f32, y_top: f32) {
    let centre = |sq: Square| {
        let (col, row) = cell(sq, bottom);
        (x + (col + 0.5) * SQUARE, y_top - (row + 0.5) * SQUARE)
    };
    let ((x0, y0), (x1, y1)) = (centre(arrow.from), centre(arrow.to));
    let (dx, dy) = (x1 - x0, y1 - y0);
    let len = (dx * dx + dy * dy).sqrt();
    if len < 1.0 {
        return;
    }
    let (ux, uy) = (dx / len, dy / len);
    let head = 48.0_f32.min(len);
    let (bx, by) = (x1 - ux * head, y1 - uy * head);
    c.comment("arrow");
    c.q_save();
    c.stroke_gray(arrow.gray);
    c.fill_gray(arrow.gray);
    c.line_width(12.0);
    c.cap_join(false, false);
    c.move_to(x0, y0);
    c.line_to(bx, by);
    c.stroke();
    c.move_to(x1, y1);
    c.line_to(bx - uy * 24.0, by + ux * 24.0);
    c.line_to(bx + uy * 24.0, by - ux * 24.0);
    c.close_path();
    c.fill();
    c.q_restore();
}

#[cfg(test)]
mod tests;
