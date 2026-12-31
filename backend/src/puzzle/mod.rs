//! Offline puzzles (`design.md` of `openspec/changes/archive/2026-12-31-local-puzzles`): the model and the
//! checker shared with `lichess-play`, the strict reader of the bundled file, the build tool's
//! selection, the progress and the choice.
//!
//! Everything here is pure state or file I/O; no engine, no network, no game.

pub mod builder;
pub mod bundled;
pub mod check;
pub mod maker;
pub mod mine;
pub mod model;
pub mod progress;
pub mod select;
pub mod session;
