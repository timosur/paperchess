//! Backend of Paperchess: talks to the QML frontend through AppLoad.

pub mod analysis;
pub mod appload;
pub mod archive;
pub mod board;
pub mod controller;
pub mod engine;
pub mod export;
pub mod game;
pub mod lichess;
pub mod material;
pub mod openings;
pub mod puzzle;
pub mod save;
pub mod signals;
pub mod store;
pub mod texts;
pub mod usb_role;

pub use controller::run;
