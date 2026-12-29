//! The Chessnut Air: what its messages mean, and which moves a series of positions makes. Pure
//! logic, no I/O: the device (usbfs) and its wiring to the controller come in section 8.
//!
//! - [`position`]: decoding a position report, encoding a LED message, and the reverse of
//!   decoding (a report from a board) so tests and a fake device can build a stream.
//! - [`recognition`]: the state machine that turns reports into the user's move, or into the
//!   mismatch of board and game.

pub mod device;
pub mod link;
pub mod position;
pub mod recognition;
