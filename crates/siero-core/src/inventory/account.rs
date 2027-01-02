//! What the player said about their account: classes, class skills, sub aura slots and the
//! skills of single weapon copies. It is in the player file, so every backup holds it.
//!
//! Not said, have it and don't have it stay three different things.

use std::collections::{BTreeMap, BTreeSet};

use rusqlite::{Connection, OptionalExtension, Transaction, TransactionBehavior};
use serde::Serialize;
use serde_json::Value;

use crate::class_equipment::{self, Ownership};

use super::{storage, Error, Kind, Result, Snapshot, Store};

/// The record's own version, as the app window kept it before the answers were in the file.
const RECORD: i64 = 1;

/// Whether the answers from before file version 4 were taken over.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Origin {
    /// Not yet. No answer can be saved, or the old ones would never be taken over.
    Empty,
    Set,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Which {
    Class,
    Skill,
}

impl Which {
    pub fn parse(text: &str) -> Result<Self> {
        match text {
            "class" => Ok(Which::Class),
            "skill" => Ok(Which::Skill),
            _ => Err(Error::Invalid { field: "kind" }),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Which::Class => "class",
            Which::Skill => "skill",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
pub struct Locked {
    pub classes: Vec<String>,
    pub skills: Vec<String>,
}

/// The chosen skills of one weapon copy, by slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct WeaponSkills {
    #[serde(serialize_with = "super::as_text")]
    pub uid: i64,
    pub item_id: String,
    pub skills: BTreeMap<i64, String>,
    /// The copy was removed. Kept for an undo, and not for a team.
    pub removed: bool,
}

/// Every answer, in the shape the app window keeps as its second copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Record {
    pub version: i64,
    pub classes: Vec<String>,
    pub skills: Vec<String>,
    pub locked: Locked,
    pub sub_aura_slots: Option<bool>,
    pub weapon_skills: Vec<WeaponSkills>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Account {
    pub origin: Origin,
    pub record: Record,
    #[serde(skip_serializing_if = "Ownership::is_empty")]
    pub class_equipment: Ownership,
}

/// Skills in the old record whose copy isn't in the file, or is another item there.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct LeftOut {
    pub uid: String,
    pub item_id: String,
    pub skills: BTreeMap<String, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Taken {
    pub account: Account,
    /// False when it was done before. The stored answers are then the ones that count.
    pub taken: bool,
    pub left_out: Vec<LeftOut>,
}

/// The old record, read like the app window read it: what doesn't fit is skipped.
#[derive(Default)]
struct Old {
    /// Have it or don't have it. One said to be both is not in here.
    unlocks: Vec<(Which, String, bool)>,
    sub_aura_slots: Option<bool>,
    weapon_skills: Vec<LeftOut>,
}

impl Old {
    fn read(record: &Value) -> Result<Self> {
        if record.is_null() {
            return Ok(Old::default());
        }
        let fields = record.as_object().ok_or(Error::Invalid { field: "record" })?;
        // Without a usable number it counts as this version, as in the window.
        if fields.get("version").and_then(Value::as_f64).is_some_and(|v| v > RECORD as f64) {
            return Err(Error::Invalid { field: "version" });
        }
        let texts = |v: &Value| -> BTreeSet<String> {
            v.as_array().into_iter().flatten().filter_map(Value::as_str).filter(|t| !t.is_empty()).map(str::to_string).collect()
        };
        let mut old = Old { sub_aura_slots: record["sub_aura_slots"].as_bool(), ..Old::default() };
        for (which, name) in [(Which::Class, "classes"), (Which::Skill, "skills")] {
            let (have, lack) = (texts(&record[name]), texts(&record["locked"][name]));
            old.unlocks.extend(have.difference(&lack).map(|id| (which, id.clone(), true)));
            old.unlocks.extend(lack.difference(&have).map(|id| (which, id.clone(), false)));
        }
        let mut seen = BTreeSet::new();
        for one in record["weapon_skills"].as_array().into_iter().flatten() {
            let (Some(uid), Some(item_id), Some(skills)) = (one["uid"].as_str(), one["item_id"].as_str(), one["skills"].as_object()) else { continue };
            let skills: BTreeMap<_, _> = skills.iter()
                .filter(|(slot, _)| slot_from(slot).is_ok())
                .filter_map(|(slot, key)| Some((slot.clone(), key.as_str().filter(|k| !k.is_empty())?.to_string()))).collect();
            // The window used the first entry of a copy.
            if !skills.is_empty() && seen.insert(uid.to_string()) {
                old.weapon_skills.push(LeftOut { uid: uid.into(), item_id: item_id.into(), skills });
            }
        }
        Ok(old)
    }
}

/// A slot travels as text, because it is a key of the record.
pub fn slot_from(text: &str) -> Result<i64> {
    text.parse::<u32>().ok().filter(|n| n.to_string() == text).map(i64::from).ok_or(Error::Invalid { field: "slot" })
}

impl Store {
    /// The file, if it has a place for answers.
    fn account_conn(&self) -> Result<&Connection> {
        match &self.not_upgraded {
            Some(reason) => Err(Error::UpgradeFailed { reason: reason.clone() }),
            None => self.conn(),
        }
    }

    /// Every answer, read together.
    pub fn account(&self) -> Result<Account> {
        let conn = self.account_conn()?;
        let read = || -> rusqlite::Result<Account> { stored(&*conn.unchecked_transaction()?) };
        read().map_err(|e| Error::StorageUnavailable { reason: storage::plain(&e) })
    }

    /// A composition reads copy and equipment answers from the same database state.
    pub fn snapshot_with_class_equipment(&self) -> Result<(Snapshot, Ownership)> {
        let conn = self.account_conn()?;
        let read = || -> rusqlite::Result<_> {
            let tx = conn.unchecked_transaction()?;
            Ok((self.snapshot_in(&tx)?, stored_equipment(&tx)?))
        };
        read().map_err(|e| Error::StorageUnavailable { reason: storage::plain(&e) })
    }

    /// Stores the answers the app window kept before file version 4. It happens once, also when
    /// there were none (`null`). The file has no answers yet and keeps its copies as they are, so
    /// this needs no routine backup, and the session's first edit still makes one.
    pub fn take_over(&mut self, record: &Value) -> Result<Taken> {
        let conn = self.account_conn()?;
        let tx = Transaction::new_unchecked(conn, TransactionBehavior::Immediate)?;
        let now = stored(&tx)?;
        if now.origin == Origin::Set {
            return Ok(Taken { account: now, taken: false, left_out: Vec::new() });
        }
        let old = Old::read(record)?;
        storage::point("take-over begun");
        for (which, id, unlocked) in &old.unlocks {
            tx.execute("INSERT INTO account_unlocks VALUES (?1, ?2, ?3)", (which.name(), id, unlocked))?;
        }
        storage::point("unlocks taken over");
        let mut left_out = Vec::new();
        for one in old.weapon_skills {
            // The text is compared, so a number SIERO would not have written finds nothing.
            let same = "SELECT uid FROM owned_weapons WHERE uid = ?1 AND CAST(uid AS TEXT) = ?1 AND weapon_id = ?2";
            let Some(uid) = tx.query_row(same, (&one.uid, &one.item_id), |r| r.get::<_, i64>(0)).optional()? else {
                left_out.push(one);
                continue;
            };
            for (slot, skill) in &one.skills {
                tx.execute("INSERT INTO account_weapon_skills VALUES (?1, ?2, ?3)", (uid, slot_from(slot)?, skill))?;
            }
        }
        storage::point("skills taken over");
        tx.execute("UPDATE account_state SET sub_aura_slots = ?1, origin = 'set'", [old.sub_aura_slots])?;
        storage::point("take-over written");
        let account = stored(&tx)?;
        tx.commit()?;
        Ok(Taken { account, taken: true, left_out })
    }

    /// Says for all of these at once that the player has them, doesn't have them, or didn't say (`None`).
    pub fn set_unlocks(&mut self, which: Which, ids: &[String], unlocked: Option<bool>) -> Result<Account> {
        if ids.is_empty() || ids.iter().any(String::is_empty) {
            return Err(Error::Invalid { field: "ids" });
        }
        self.answer(|_, tx| {
            for id in ids {
                match unlocked {
                    Some(have) => tx.execute(
                        "INSERT INTO account_unlocks VALUES (?1, ?2, ?3) ON CONFLICT (kind, id) DO UPDATE SET unlocked = excluded.unlocked",
                        (which.name(), id, have),
                    )?,
                    None => tx.execute("DELETE FROM account_unlocks WHERE kind = ?1 AND id = ?2", (which.name(), id))?,
                };
                storage::point("one unlock");
            }
            Ok(())
        })
    }

    pub fn set_sub_aura_slots(&mut self, open: Option<bool>) -> Result<Account> {
        self.answer(|_, tx| {
            tx.execute("UPDATE account_state SET sub_aura_slots = ?1", [open])?;
            Ok(())
        })
    }

    /// Records owned, absent, or unknown without changing any class unlock or copy.
    pub fn set_class_equipment(&mut self, id: &str, owned: Option<bool>) -> Result<Account> {
        if class_equipment::option(id).is_none() {
            return Err(Error::Invalid { field: "id" });
        }
        self.answer(|_, tx| {
            match owned {
                Some(owned) => tx.execute(
                    "INSERT INTO account_class_equipment VALUES (?1, ?2) ON CONFLICT (id) DO UPDATE SET owned = excluded.owned",
                    (id, owned),
                )?,
                None => tx.execute("DELETE FROM account_class_equipment WHERE id = ?1", [id])?,
            };
            Ok(())
        })
    }

    /// The skill in one slot of a registered weapon copy. `None` is not said.
    pub fn set_weapon_skill(&mut self, uid: i64, slot: i64, skill: Option<&str>) -> Result<Account> {
        if skill == Some("") {
            return Err(Error::Invalid { field: "skill" });
        }
        self.answer(|store, tx| {
            let copy: Option<(String, bool)> = tx
                .query_row("SELECT weapon_id, removed_at IS NOT NULL FROM owned_weapons WHERE uid = ?1", [uid], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            match copy {
                Some((_, false)) => {}
                Some((item, true)) => return Err(Error::Changed { rows: store.active(tx, Kind::Weapon, &item)? }),
                None => return Err(Error::Changed { rows: Vec::new() }),
            }
            match skill {
                Some(key) => tx.execute(
                    "INSERT INTO account_weapon_skills VALUES (?1, ?2, ?3) ON CONFLICT (uid, slot) DO UPDATE SET skill = excluded.skill",
                    (uid, slot, key),
                )?,
                None => tx.execute("DELETE FROM account_weapon_skills WHERE uid = ?1 AND slot = ?2", (uid, slot))?,
            };
            Ok(())
        })
    }

    /// Saves one change completely or not at all, and gives back every answer as stored. The
    /// Inventory revision stays: no copy changed, and a team's request carries the answers.
    fn answer(&mut self, change: impl FnOnce(&Self, &Transaction) -> Result<()>) -> Result<Account> {
        // Asked first, so a refused answer doesn't use up a backup.
        taken_over(self.account_conn()?)?;
        self.transact(|store, tx| {
            taken_over(tx)?;
            change(store, tx)?;
            storage::point("answer written");
            Ok(stored(tx)?)
        })
    }
}

fn taken_over(conn: &Connection) -> Result<()> {
    match conn.query_row("SELECT origin = 'set' FROM account_state", [], |r| r.get(0))? {
        true => Ok(()),
        false => Err(Error::AccountNotTakenOver),
    }
}

fn stored_equipment(conn: &Connection) -> rusqlite::Result<Ownership> {
    let mut equipment = conn.prepare_cached("SELECT id, owned FROM account_class_equipment ORDER BY id")?;
    let rows = equipment.query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?;
    rows.collect()
}

fn stored(conn: &Connection) -> rusqlite::Result<Account> {
    let (sub_aura_slots, set) = conn.query_row("SELECT sub_aura_slots, origin = 'set' FROM account_state", [], |r| Ok((r.get(0)?, r.get(1)?)))?;
    let mut unlocks = conn.prepare_cached("SELECT id FROM account_unlocks WHERE kind = ?1 AND unlocked = ?2 ORDER BY id")?;
    let mut ids = |which: Which, have: bool| -> rusqlite::Result<Vec<String>> { unlocks.query_map((which.name(), have), |r| r.get(0))?.collect() };
    let (classes, skills) = (ids(Which::Class, true)?, ids(Which::Skill, true)?);
    let locked = Locked { classes: ids(Which::Class, false)?, skills: ids(Which::Skill, false)? };
    let mut weapon_skills: Vec<WeaponSkills> = Vec::new();
    let mut stmt = conn.prepare_cached(
        "SELECT s.uid, w.weapon_id, w.removed_at IS NOT NULL, s.slot, s.skill FROM account_weapon_skills s JOIN owned_weapons w USING (uid) ORDER BY s.uid, s.slot",
    )?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let uid = r.get(0)?;
        if weapon_skills.last().is_none_or(|w| w.uid != uid) {
            weapon_skills.push(WeaponSkills { uid, item_id: r.get(1)?, skills: BTreeMap::new(), removed: r.get(2)? });
        }
        let last = weapon_skills.last_mut().expect("just added");
        last.skills.insert(r.get(3)?, r.get(4)?);
    }
    Ok(Account {
        class_equipment: stored_equipment(conn)?,
        origin: if set { Origin::Set } else { Origin::Empty },
        record: Record { version: RECORD, classes, skills, locked, sub_aura_slots, weapon_skills },
    })
}
