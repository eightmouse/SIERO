//! Saving a confirmed screenshot import, and what a reading may offer. See `docs/screenshot-import.md`.

use serde::{Deserialize, Serialize};
use serde_json::{json, Map, Value};

use super::{number_from, Change, Copy, Error, Kind, Result, Store};

/// More than any account holds. Catches a mistyped number.
const MAX_ADDED: usize = 5000;

/// Everything the player confirmed about one item.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub kind: Kind,
    pub item_id: String,
    /// The number of active copies the player saw.
    pub expected_copies: usize,
    /// One for each new copy. `None` when nothing about it is known.
    pub add: Vec<Option<Change>>,
    /// Registered copies by uid and revision.
    pub update: Vec<(i64, i64, Change)>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Imported {
    pub added: Vec<Copy>,
    pub updated: Vec<Copy>,
}

impl Entry {
    /// Reads what the interface sent. An unknown name is an error, never ignored.
    pub fn list_from_json(value: &Value) -> Result<Vec<Entry>> {
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct Sent { kind: String, item_id: String, expected_copies: usize, add: Vec<Value>, update: Vec<SentUpdate> }
        #[derive(Deserialize)]
        #[serde(deny_unknown_fields)]
        struct SentUpdate { uid: Value, revision: Value, changes: Value }

        let sent: Vec<Sent> = Vec::deserialize(value).map_err(|_| Error::Invalid { field: "entries" })?;
        if sent.is_empty() || sent.iter().try_fold(0usize, |n, e| n.checked_add(e.add.len())).is_none_or(|n| n > MAX_ADDED) {
            return Err(Error::Invalid { field: "entries" });
        }
        sent.into_iter().map(|e| Ok(Entry {
            kind: Kind::parse(&e.kind)?,
            item_id: e.item_id,
            expected_copies: e.expected_copies,
            add: e.add.iter().map(|v| match v.as_object() {
                Some(o) if o.is_empty() => Ok(None),
                _ => Change::from_json(v).map(Some),
            }).collect::<Result<_>>()?,
            update: e.update.iter().map(|u| Ok((number_from(&u.uid, "uid")?, number_from(&u.revision, "revision")?, Change::from_json(&u.changes)?)))
                .collect::<Result<_>>()?,
        })).collect()
    }
}

impl Store {
    /// Saves a whole import, or nothing. It counts as one edit.
    pub fn import(&mut self, entries: &[Entry]) -> Result<Imported> {
        for (n, e) in entries.iter().enumerate() {
            let twice = entries[..n].iter().any(|o| (o.kind, &o.item_id) == (e.kind, &e.item_id));
            if twice || (e.add.is_empty() && e.update.is_empty()) {
                return Err(Error::Invalid { field: "entries" });
            }
        }
        self.write(|store, tx| {
            let mut done = Imported { added: Vec::new(), updated: Vec::new() };
            for e in entries {
                let name = store.items.find(e.kind, &e.item_id)?.name.clone();
                let rows = store.active(tx, e.kind, &e.item_id)?;
                if rows.len() != e.expected_copies {
                    return Err(Error::Changed { rows });
                }
                if e.kind == Kind::Character && rows.len() + e.add.len() > 1 {
                    return Err(Error::AlreadyOwned);
                }
                for (uid, revision, change) in &e.update {
                    // Also refuses a copy of another item, and one named twice: its revision has moved.
                    let now = store.expect(tx, e.kind, *uid, *revision)?;
                    if now.item_id != e.item_id {
                        return Err(Error::Changed { rows });
                    }
                    done.updated.push(store.save(tx, &now, *change)?);
                }
                for change in &e.add {
                    let row = store.insert(tx, e.kind, &e.item_id, &name, "import")?;
                    done.added.push(match change {
                        Some(c) => store.save(tx, &row, *c)?,
                        None => row,
                    });
                }
            }
            Ok(done)
        })
    }

    /// What was read on a cell, as changes for this item. `None` for an item that can't be registered.
    pub fn reading(&self, item_id: &str, fields: &Value) -> Option<(Kind, Reading)> {
        let item = self.items.list.iter().find(|i| i.id == item_id)?;
        Some((item.kind, reading(item.max_uncap, fields)))
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Reading {
    /// Only what was read. In the form `Change::from_json` accepts.
    pub changes: Map<String, Value>,
    pub states: Value,
}

/// Translates the recognizer's fields. It counts a finished transcendence as 6 stars; the Inventory
/// has 5 stars and a stage. Anything it left open stays out, never as 0.
pub fn reading(max_uncap: i64, fields: &Value) -> Reading {
    let mut changes = Map::new();
    match fields["uncap"].as_i64() {
        Some(6) => {
            changes.insert("uncap".into(), json!(5));
            changes.insert("transcendence".into(), json!(5));
        }
        Some(5) if fields["partial"] == json!(true) => {
            changes.insert("uncap".into(), json!(5));
            changes.insert("transcendence".into(), json!("started"));
        }
        Some(n @ 0..=5) => {
            changes.insert("uncap".into(), json!(n));
            // Below 5 stars, or without a transcendence, there is nothing to say about one.
            if n == 5 && max_uncap == 6 {
                changes.insert("transcendence".into(), json!("none"));
            }
        }
        _ => {}
    }
    if fields["level"].is_i64() {
        changes.insert("level".into(), fields["level"].clone());
    }
    match &fields["skill"] {
        Value::String(s) if s.eq_ignore_ascii_case("sp") => { changes.insert("skill_level".into(), json!("sp")); }
        n if n.is_i64() => { changes.insert("skill_level".into(), n.clone()); }
        _ => {}
    }
    Reading { changes, states: fields["states"].clone() }
}
