//! The Inventory commands. See `docs/inventory.md`.
//!
//! They are async so that a slow disk never holds up the window.

use serde_json::Value;
use siero_core::inventory::{number_from, Added, CatalogItem, Change, Copy, Error, Kind, Listing, Result, Store};
use tauri::State;

use crate::AppState;

type App<'a> = State<'a, AppState>;

fn with<T>(state: &AppState, run: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
    let mut store = state.inventory.lock().map_err(|e| Error::StorageUnavailable { reason: e.to_string() })?;
    run(&mut store)
}

/// Every item the player can register.
#[tauri::command]
pub async fn inventory_catalog(state: App<'_>) -> Result<Vec<CatalogItem>> {
    with(&state, |store| Ok(store.catalog().to_vec()))
}

#[tauri::command]
pub async fn inventory_list(state: App<'_>) -> Result<Listing> {
    with(&state, |store| Ok(store.list()))
}

#[tauri::command]
pub async fn inventory_add(state: App<'_>, kind: String, item_id: String, expected_copies: Value) -> Result<Added> {
    let kind = Kind::parse(&kind)?;
    let expected = expected_copies.as_u64().and_then(|n| n.try_into().ok()).ok_or(Error::Invalid { field: "expected_copies" })?;
    with(&state, |store| store.add(kind, &item_id, expected))
}

#[tauri::command]
pub async fn inventory_update(state: App<'_>, kind: String, uid: Value, revision: Value, changes: Value) -> Result<Copy> {
    let (kind, change) = (Kind::parse(&kind)?, Change::from_json(&changes)?);
    let (uid, revision) = (number_from(&uid, "uid")?, number_from(&revision, "revision")?);
    with(&state, |store| store.update(kind, uid, revision, change))
}

#[tauri::command]
pub async fn inventory_remove(state: App<'_>, kind: String, uid: Value, revision: Value) -> Result<Copy> {
    let (kind, uid, revision) = (Kind::parse(&kind)?, number_from(&uid, "uid")?, number_from(&revision, "revision")?);
    with(&state, |store| store.remove(kind, uid, revision))
}

#[tauri::command]
pub async fn inventory_restore(state: App<'_>, kind: String, uid: Value) -> Result<Copy> {
    let (kind, uid) = (Kind::parse(&kind)?, number_from(&uid, "uid")?);
    with(&state, |store| store.restore(kind, uid))
}
