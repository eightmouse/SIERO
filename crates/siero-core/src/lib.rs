//! SIERO core engine.
//!
//! Owns the game data model, storage and the team engine, so all of it stays
//! testable without the UI.

pub mod class_equipment;
pub mod compare;
pub mod composition;
pub mod db;
pub mod engine;
pub mod error;
pub mod inventory;
pub mod model;
pub mod party;
pub mod proven;
pub mod raid_states;
mod skill_text;
pub mod team;

pub use db::{Catalog, CatalogEntry, ConditionalSkill, Database, ItemInfo, Raid, Status, GAME_SCHEMA_VERSION};
pub use error::{Error, Result};
