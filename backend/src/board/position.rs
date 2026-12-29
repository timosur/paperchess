//! Position reports and LED messages of the Chessnut Air (`docs/chessnut-air.md`).
//!
//! A position report is `01`, a length of at least 32 (61 over USB: it also counts bytes after the
//! squares, which are ignored), then 32 bytes: two squares per byte, the
//! **low nibble first**, the squares in the order h8, g8 … a8, h7 … a1. A square holds 0
//! (empty), 1 q, 2 k, 3 b, 4 p, 5 n, 6 R, 7 P, 8 r, 9 B, 10 N, 11 Q, 12 K (capital letters are
//! White, as in FEN; the table is the one of the document, in its order). The bytes come from the
//! board: everything here treats them as untrusted and returns an error, never panics.

use shakmaty::{Board, Color, File, Piece, Rank, Role, Square};

#[cfg(test)]
mod tests;

/// The report ID of a position.
pub const REPORT_POSITION: u8 = 0x01;
/// The bytes of a position after the two header bytes.
pub const POSITION_BYTES: usize = 32;
/// The part of a report that is read: ID, length, 32 bytes.
pub const REPORT_LENGTH: usize = 2 + POSITION_BYTES;
/// The message that asks the board to send positions.
pub const START_SENDING: [u8; 3] = [0x21, 0x01, 0x00];
/// The first two bytes of a LED message.
const LED_HEADER: [u8; 2] = [0x0a, 0x08];
/// The length of a LED message.
pub const LED_LENGTH: usize = 10;

/// Why bytes are not a position report.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecodeError {
    /// Fewer than [`REPORT_LENGTH`] bytes.
    Short,
    /// The first byte is not [`REPORT_POSITION`].
    WrongId(u8),
    /// The length byte is below 32.
    WrongLength(u8),
    /// A square holds a value above 12.
    BadValue(u8),
}

/// The piece for a Chessnut value; `Ok(None)` is an empty square.
fn piece_of(value: u8) -> Result<Option<Piece>, DecodeError> {
    let (color, role) = match value {
        0 => return Ok(None),
        1 => (Color::Black, Role::Queen),
        2 => (Color::Black, Role::King),
        3 => (Color::Black, Role::Bishop),
        4 => (Color::Black, Role::Pawn),
        5 => (Color::Black, Role::Knight),
        6 => (Color::White, Role::Rook),
        7 => (Color::White, Role::Pawn),
        8 => (Color::Black, Role::Rook),
        9 => (Color::White, Role::Bishop),
        10 => (Color::White, Role::Knight),
        11 => (Color::White, Role::Queen),
        12 => (Color::White, Role::King),
        other => return Err(DecodeError::BadValue(other)),
    };
    Ok(Some(Piece { color, role }))
}

/// The Chessnut value of a piece (the reverse of [`piece_of`]).
fn value_of(piece: Piece) -> u8 {
    match (piece.color, piece.role) {
        (Color::Black, Role::Queen) => 1,
        (Color::Black, Role::King) => 2,
        (Color::Black, Role::Bishop) => 3,
        (Color::Black, Role::Pawn) => 4,
        (Color::Black, Role::Knight) => 5,
        (Color::White, Role::Rook) => 6,
        (Color::White, Role::Pawn) => 7,
        (Color::Black, Role::Rook) => 8,
        (Color::White, Role::Bishop) => 9,
        (Color::White, Role::Knight) => 10,
        (Color::White, Role::Queen) => 11,
        (Color::White, Role::King) => 12,
    }
}

/// The square of the `n`-th nibble of a report: h8 is 0, g8 is 1 … a8 is 7, h7 is 8 … a1 is 63.
fn square_of_nibble(n: usize) -> Square {
    // `n` is below 64 where this is called, so the coordinates are in range.
    let file = File::new(7 - (n % 8) as u32);
    let rank = Rank::new(7 - (n / 8) as u32);
    Square::from_coords(file, rank)
}

/// Decode a position report into a board. Bytes after the 34th are ignored (a HID report is
/// padded to the endpoint size).
pub fn decode_report(bytes: &[u8]) -> Result<Board, DecodeError> {
    if bytes.len() < REPORT_LENGTH {
        return Err(DecodeError::Short);
    }
    if bytes[0] != REPORT_POSITION {
        return Err(DecodeError::WrongId(bytes[0]));
    }
    if usize::from(bytes[1]) < POSITION_BYTES {
        return Err(DecodeError::WrongLength(bytes[1]));
    }
    let mut board = Board::empty();
    for (i, byte) in bytes[2..REPORT_LENGTH].iter().enumerate() {
        for (half, value) in [byte & 0x0f, byte >> 4].into_iter().enumerate() {
            if let Some(piece) = piece_of(value)? {
                board.set_piece_at(square_of_nibble(2 * i + half), piece);
            }
        }
    }
    Ok(board)
}

/// The report a board would send for `board` (for tests and a fake device).
pub fn encode_report(board: &Board) -> [u8; REPORT_LENGTH] {
    let mut out = [0u8; REPORT_LENGTH];
    out[0] = REPORT_POSITION;
    out[1] = POSITION_BYTES as u8;
    for n in 0..64 {
        let value = board.piece_at(square_of_nibble(n)).map_or(0, value_of);
        out[2 + n / 2] |= if n % 2 == 0 { value } else { value << 4 };
    }
    out
}

/// Where a square is in a LED message: the index of its byte and the bit in it.
///
/// **(unverified)** `docs/chessnut-air.md` says "8 bytes, one per rank from 8 to 1, bits from h
/// to a", and that the tested pattern looked the same from every side. This is the reading
/// "the first byte is rank 8, bit 0 is the h file, bit 7 the a file". It is the only place that
/// knows the order: Manual check 10.5 lights a2 alone on the board and, if the light is on
/// another square, only this function changes.
fn led_position(square: Square) -> (usize, u8) {
    let byte = 7 - square.rank() as usize;
    let bit = 7 - square.file() as u8;
    (2 + byte, 1 << bit)
}

/// The LED message that lights exactly `squares` (and no other).
pub fn encode_leds(squares: &[Square]) -> [u8; LED_LENGTH] {
    let mut out = [0u8; LED_LENGTH];
    out[..2].copy_from_slice(&LED_HEADER);
    for &square in squares {
        let (byte, mask) = led_position(square);
        out[byte] |= mask;
    }
    out
}

/// A board from the piece placement part of a FEN (`rnbqkbnr/pppppppp/8/…`); `None` when it is
/// not one.
pub fn board_from_placement(placement: &str) -> Option<Board> {
    Board::from_ascii_board_fen(placement.as_bytes()).ok()
}

/// The report ID of the battery level.
pub const REPORT_BATTERY: u8 = 0x2a;

/// The battery of the board, from a report `2a 02 <percent, bit 7 = charging> <reserved>`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Battery {
    pub percent: u8,
    pub charging: bool,
}

/// The battery level of a report, or `None` when it is no battery report or the value is not a
/// percentage.
pub fn decode_battery(bytes: &[u8]) -> Option<Battery> {
    let [REPORT_BATTERY, 0x02, level, ..] = *bytes else {
        return None;
    };
    let percent = level & 0x7f;
    (percent <= 100).then_some(Battery {
        percent,
        charging: level & 0x80 != 0,
    })
}
