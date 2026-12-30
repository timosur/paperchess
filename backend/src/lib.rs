//! Backend of Paperchess: talks to the QML frontend through AppLoad.

pub mod appload;
pub mod board;
pub mod controller;
pub mod engine;
pub mod game;
pub mod lichess;
pub mod save;
pub mod signals;
pub mod store;
pub mod texts;
pub mod usb_role;

pub use controller::run;
