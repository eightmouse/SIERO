//! The Inventory commands. See `docs/inventory.md`.
//!
//! They are async so that a slow disk never holds up the window.

use serde::Deserialize;
use serde_json::Value;
use siero_core::inventory::{number_from, slot_from, Account, Added, CatalogItem, Change, Copy, Error, Kind, Listing, Result, SkillLevel, Store, Taken, Which};
use tauri::State;

use crate::AppState;

type App<'a> = State<'a, AppState>;

pub(crate) fn with<T>(state: &AppState, run: impl FnOnce(&mut Store) -> Result<T>) -> Result<T> {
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
    with(&state, |store| store.edit(kind, uid, revision, change))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WeaponSkillLevelTarget {
    uid: Value,
    revision: Value,
}

#[tauri::command]
pub async fn inventory_update_weapon_skill_levels(
    state: App<'_>, item_id: String, targets: Vec<WeaponSkillLevelTarget>, skill_level: Value,
) -> Result<Vec<Copy>> {
    let level = SkillLevel::from_json(&skill_level)?;
    let copies = targets.into_iter().map(|target| {
        Ok((number_from(&target.uid, "uid")?, number_from(&target.revision, "revision")?))
    }).collect::<Result<Vec<_>>>()?;
    with(&state, |store| store.update_weapon_skill_levels(&item_id, &copies, level))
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

// ---- what the player said about their account ----

/// True, false, or null for not said. Anything else is a mistake, not "not said".
fn said(value: &Value, field: &'static str) -> Result<Option<bool>> {
    match value {
        Value::Null => Ok(None),
        v => v.as_bool().map(Some).ok_or(Error::Invalid { field }),
    }
}

#[tauri::command]
pub async fn account_read(state: App<'_>) -> Result<Account> {
    with(&state, |store| store.account())
}

/// `record` is what the window kept before the answers were in the player file, or null.
#[tauri::command]
pub async fn account_take_over(state: App<'_>, record: Value) -> Result<Taken> {
    with(&state, |store| store.take_over(&record))
}

#[tauri::command]
pub async fn account_set_unlocks(state: App<'_>, kind: String, ids: Vec<String>, unlocked: Value) -> Result<Account> {
    let (which, unlocked) = (Which::parse(&kind)?, said(&unlocked, "unlocked")?);
    with(&state, |store| store.set_unlocks(which, &ids, unlocked))
}

#[tauri::command]
pub async fn account_set_class_equipment(state: App<'_>, id: String, owned: Value) -> Result<Account> {
    let owned = said(&owned, "owned")?;
    with(&state, |store| store.set_class_equipment(&id, owned))
}

#[tauri::command]
pub async fn account_set_sub_aura_slots(state: App<'_>, open: Value) -> Result<Account> {
    let open = said(&open, "open")?;
    with(&state, |store| store.set_sub_aura_slots(open))
}

#[tauri::command]
pub async fn account_set_weapon_skill(state: App<'_>, uid: Value, slot: String, skill: Option<String>) -> Result<Account> {
    let (uid, slot) = (number_from(&uid, "uid")?, slot_from(&slot)?);
    with(&state, |store| store.set_weapon_skill(uid, slot, skill.as_deref()))
}
