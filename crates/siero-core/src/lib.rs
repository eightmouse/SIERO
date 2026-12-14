//! SIERO core engine.
//!
//! Owns the game data model and storage today; the damage calculator and the
//! optimizers land here in later milestones so they stay testable without the UI.

pub mod db;
pub mod error;
pub mod model;

pub use db::{Database, Status, GAME_SCHEMA_VERSION};
pub use error::{Error, Result};
