//! Backend of Paperchess: talks to the QML frontend through AppLoad.

pub mod appload;
pub mod board;
pub mod controller;
pub mod engine;
pub mod game;
pub mod save;
pub mod texts;

pub use controller::run;
