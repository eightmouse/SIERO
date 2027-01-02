//! The player's Inventory: what they own and what they confirmed about each copy.
//!
//! The contract is in `docs/inventory.md`. This module does not know the team engine
//! and never says whether an item is supported.

mod account;
mod import;
mod modifiers;
mod skill_level;
mod storage;
#[cfg(test)]
mod tests;

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, Row, Transaction, TransactionBehavior};
use serde::{Serialize, Serializer};
use serde_json::Value;

pub use account::{slot_from, Account, LeftOut, Locked, Origin, Record, Taken, WeaponSkills, Which};
pub use import::{reading, Entry, Imported, Reading};
pub use modifiers::Modifiers;
pub use skill_level::{SkillLevelPolicy, SkillLevelUnknown};
pub use storage::USER_FILE;

/// Typing checks, not documented game maximums.
const MAX_LEVEL: i64 = 300;
const MAX_SKILL_LEVEL: i64 = 50;
const MAX_PLUS: i64 = 999;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    Character,
    Weapon,
    Summon,
}

impl Kind {
    const ALL: [Kind; 3] = [Kind::Character, Kind::Weapon, Kind::Summon];

    pub fn parse(text: &str) -> Result<Self> {
        match text {
            "character" => Ok(Kind::Character),
            "weapon" => Ok(Kind::Weapon),
            "summon" => Ok(Kind::Summon),
            _ => Err(Error::Invalid { field: "kind" }),
        }
    }

    /// The owned table and its item column.
    fn table(self) -> (&'static str, &'static str) {
        match self {
            Kind::Character => ("owned_characters", "character_id"),
            Kind::Weapon => ("owned_weapons", "weapon_id"),
            Kind::Summon => ("owned_summons", "summon_id"),
        }
    }
}

/// An item the player can register.
#[derive(Debug, Clone, Serialize)]
pub struct CatalogItem {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub title: Option<String>,
    pub rarity: String,
    pub element: String,
    /// What the item can reach, not what a copy has. 6 means it can be transcended.
    pub max_uncap: i64,
    pub race: Vec<String>,
    pub specialty: Vec<String>,
    pub weapon_type: Option<String>,
    pub series: Option<String>,
    /// The modifier groups of a weapon's skills. `None` for characters and summons.
    pub modifiers: Option<Modifiers>,
}

/// The game catalog as the Inventory needs it.
#[derive(Default)]
pub struct Items {
    list: Vec<CatalogItem>,
    index: HashMap<(Kind, String), usize>,
    /// In the catalog, but not something to register: N items and upgrade materials.
    refused: HashSet<(Kind, String)>,
}

impl Items {
    pub fn load(game: &Connection) -> rusqlite::Result<Self> {
        let mut items = Items::default();
        let mut modifiers = modifiers::load(game)?;
        for (kind, sql) in [
            (Kind::Character, "SELECT id, name, title, rarity, element, max_uncap, race, specialty, NULL, NULL FROM characters"),
            (Kind::Weapon, "SELECT id, name, NULL, rarity, element, max_uncap, NULL, NULL, weapon_type, series FROM weapons"),
            (Kind::Summon, "SELECT id, name, NULL, rarity, element, max_uncap, NULL, NULL, NULL, series FROM summons"),
        ] {
            let mut stmt = game.prepare(&format!(
                "{sql} ORDER BY CASE rarity WHEN 'SSR' THEN 0 WHEN 'SR' THEN 1 ELSE 2 END,
                 instr('fire water earth wind light dark any', element), name COLLATE NOCASE, id"
            ))?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                let id: String = r.get(0)?;
                let item = CatalogItem {
                    kind,
                    modifiers: (kind == Kind::Weapon).then(|| modifiers.remove(&id).unwrap_or_default()),
                    id,
                    name: r.get(1)?,
                    title: r.get::<_, Option<String>>(2)?.filter(|t| !t.is_empty()),
                    rarity: r.get(3)?,
                    element: r.get(4)?,
                    max_uncap: r.get(5)?,
                    race: list_of(r.get(6)?),
                    specialty: list_of(r.get(7)?),
                    weapon_type: r.get(8)?,
                    series: r.get::<_, Option<String>>(9)?.filter(|s| !s.is_empty()),
                };
                let key = (kind, item.id.clone());
                if !matches!(item.rarity.as_str(), "R" | "SR" | "SSR") || item.weapon_type.as_deref() == Some("boost") {
                    items.refused.insert(key);
                } else {
                    items.index.insert(key, items.list.len());
                    items.list.push(item);
                }
            }
        }
        Ok(items)
    }

    fn find(&self, kind: Kind, id: &str) -> Result<&CatalogItem> {
        let key = (kind, id.to_string());
        match self.index.get(&key) {
            Some(i) => Ok(&self.list[*i]),
            None if self.refused.contains(&key) => Err(Error::NotRegisterable),
            None => Err(Error::NotInCatalog),
        }
    }

    fn has(&self, kind: Kind, id: &str) -> bool {
        !matches!(self.find(kind, id), Err(Error::NotInCatalog))
    }
}

/// "Human,erune" as ["Human", "Erune"]: the source is not consistent about case.
fn list_of(text: Option<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for part in text.iter().flat_map(|t| t.split(',')).map(str::trim).filter(|p| !p.is_empty()) {
        let mut chars = part.chars();
        let word = chars.next().map(|c| c.to_uppercase().collect::<String>() + chars.as_str()).unwrap_or_default();
        if !out.contains(&word) {
            out.push(word);
        }
    }
    out
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transcendence {
    None,
    /// Begun, at a stage nobody recorded.
    Started,
    /// Stage 1 to 5.
    Stage(u8),
}

impl Transcendence {
    fn to_text(self) -> String {
        match self {
            Transcendence::None => "none".into(),
            Transcendence::Started => "started".into(),
            Transcendence::Stage(n) => n.to_string(),
        }
    }

    fn from_text(text: &str) -> Option<Self> {
        match text {
            "none" => Some(Transcendence::None),
            "started" => Some(Transcendence::Started),
            _ => text.parse().ok().filter(|n| (1..=5).contains(n)).map(Transcendence::Stage),
        }
    }
}

impl Serialize for Transcendence {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            Transcendence::Stage(n) => s.serialize_u8(*n),
            other => s.serialize_str(&other.to_text()),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SkillLevel {
    Level(i64),
    /// The game shows "SP" in place of a number.
    Sp,
}

impl SkillLevel {
    pub fn from_json(value: &Value) -> Result<Option<Self>> {
        match value {
            Value::Null => Ok(None),
            value if value.as_str() == Some("sp") => Ok(Some(Self::Sp)),
            value => value.as_i64().filter(|n| (1..=MAX_SKILL_LEVEL).contains(n))
                .map(|n| Some(Self::Level(n))).ok_or(Error::Invalid { field: "skill_level" }),
        }
    }
}

impl Serialize for SkillLevel {
    fn serialize<S: Serializer>(&self, s: S) -> std::result::Result<S::Ok, S::Error> {
        match self {
            SkillLevel::Level(n) => s.serialize_i64(*n),
            SkillLevel::Sp => s.serialize_str("sp"),
        }
    }
}

/// What was observed about one copy. `None` is unknown, never 0, "none" or an assumed maximum.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Progression {
    /// Filled stars, 0 to 5.
    pub uncap: Option<i64>,
    pub transcendence: Option<Transcendence>,
    pub level: Option<i64>,
    /// Weapons only.
    pub skill_level: Option<SkillLevel>,
    pub plus: Option<i64>,
}

/// One value of a `Progression`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Field {
    Uncap,
    Transcendence,
    Level,
    SkillLevel,
    Plus,
}

impl Field {
    const ALL: [Field; 5] = [Field::Uncap, Field::Transcendence, Field::Level, Field::SkillLevel, Field::Plus];

    fn name(self) -> &'static str {
        match self {
            Field::Uncap => "uncap",
            Field::Transcendence => "transcendence",
            Field::Level => "level",
            Field::SkillLevel => "skill_level",
            Field::Plus => "plus",
        }
    }
}

/// The fields to save, which confirms them. One left out (`None`) keeps its value.
/// `Some(None)` makes a value unknown.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Change {
    pub uncap: Option<Option<i64>>,
    pub transcendence: Option<Option<Transcendence>>,
    pub level: Option<Option<i64>>,
    pub skill_level: Option<Option<SkillLevel>>,
    pub plus: Option<Option<i64>>,
}

impl Change {
    /// Reads what the interface sent. A name it doesn't know is an error, because a
    /// misspelled field would otherwise look like one left out.
    pub fn from_json(value: &Value) -> Result<Self> {
        fn number(v: &Value, field: Field, min: i64, max: i64) -> Result<Option<i64>> {
            match v {
                Value::Null => Ok(None),
                v => v.as_i64().filter(|n| (min..=max).contains(n)).map(Some).ok_or(Error::Invalid { field: field.name() }),
            }
        }
        let fields = value.as_object().filter(|o| !o.is_empty()).ok_or(Error::Invalid { field: "changes" })?;
        let mut change = Change::default();
        for (name, v) in fields {
            let field = Field::ALL.into_iter().find(|f| f.name() == name).ok_or(Error::Invalid { field: "changes" })?;
            match field {
                Field::Uncap => change.uncap = Some(number(v, field, 0, 5)?),
                Field::Transcendence => {
                    change.transcendence = Some(match v.as_str() {
                        Some("none") => Some(Transcendence::None),
                        Some("started") => Some(Transcendence::Started),
                        _ => number(v, field, 1, 5)?.map(|n| Transcendence::Stage(n as u8)),
                    })
                }
                Field::Level => change.level = Some(number(v, field, 1, MAX_LEVEL)?),
                Field::SkillLevel => change.skill_level = Some(SkillLevel::from_json(v)?),
                Field::Plus => change.plus = Some(number(v, field, 0, MAX_PLUS)?),
            }
        }
        // A confirmed stage must not rest on an uncap nobody confirmed.
        if matches!(change.transcendence, Some(Some(Transcendence::Started | Transcendence::Stage(_)))) && change.uncap != Some(Some(5)) {
            return Err(Error::Invalid { field: "transcendence" });
        }
        Ok(change)
    }

    fn has(&self, field: Field) -> bool {
        match field {
            Field::Uncap => self.uncap.is_some(),
            Field::Transcendence => self.transcendence.is_some(),
            Field::Level => self.level.is_some(),
            Field::SkillLevel => self.skill_level.is_some(),
            Field::Plus => self.plus.is_some(),
        }
    }

    fn apply(&self, now: Progression) -> Progression {
        Progression {
            uncap: self.uncap.unwrap_or(now.uncap),
            transcendence: self.transcendence.unwrap_or(now.transcendence),
            level: self.level.unwrap_or(now.level),
            skill_level: self.skill_level.unwrap_or(now.skill_level),
            plus: self.plus.unwrap_or(now.plus),
        }
    }
}

/// JavaScript rounds whole numbers above 2^53, so a `uid` and a revision travel as text.
fn as_text<S: Serializer>(n: &i64, s: S) -> std::result::Result<S::Ok, S::Error> {
    s.collect_str(n)
}

fn as_text_or_null<S: Serializer>(n: &Option<i64>, s: S) -> std::result::Result<S::Ok, S::Error> {
    match n {
        Some(n) => s.collect_str(n),
        None => s.serialize_none(),
    }
}

/// Reads a `uid` or revision back. Only the exact text SIERO sent is accepted.
pub fn number_from(value: &Value, field: &'static str) -> Result<i64> {
    let text = value.as_str().ok_or(Error::Invalid { field })?;
    text.parse::<i64>().ok().filter(|n| n.to_string() == text).ok_or(Error::Invalid { field })
}

impl Progression {
    /// Checks the values against each other and against what this item can reach.
    fn check(&self, item: &CatalogItem) -> Result<()> {
        if self.uncap.is_some_and(|n| n > item.max_uncap) {
            return Err(Error::Invalid { field: "uncap" });
        }
        let started = !matches!(self.transcendence, None | Some(Transcendence::None));
        if started && (item.max_uncap < 6 || self.uncap != Some(5)) {
            return Err(Error::Invalid { field: "transcendence" });
        }
        if self.skill_level.is_some() && item.kind != Kind::Weapon {
            return Err(Error::Invalid { field: "skill_level" });
        }
        Ok(())
    }
}

/// One physical copy.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Copy {
    pub kind: Kind,
    /// Unique within its kind, never changed and never reused.
    #[serde(serialize_with = "as_text")]
    pub uid: i64,
    pub item_id: String,
    pub item_name: Option<String>,
    pub in_catalog: bool,
    #[serde(serialize_with = "as_text")]
    pub revision: i64,
    /// How the row came to be: "manual", "import" or "v1". Never changes. Whether a value is
    /// confirmed is in `unverified`.
    pub source: String,
    pub progression: Progression,
    /// Manual edit policy for this copy and stage, independent from evaluation support.
    pub skill_level_policy: Option<SkillLevelPolicy>,
    /// Values nobody confirmed for the copy as it is now: carried over from version 1, or a
    /// level or transcendence from before its uncap changed.
    pub unverified: Vec<Field>,
    /// Carried over from version 1, unverified and not editable.
    pub awakening: Option<String>,
    pub awakening_level: Option<i64>,
    pub extras_json: Option<String>,
}

/// Every active copy at one moment.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Snapshot {
    /// Rises by one with every committed edit. Comparable within one session.
    #[serde(serialize_with = "as_text")]
    pub revision: i64,
    pub copies: Vec<Copy>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum State {
    Ready,
    /// Edits work and are gone on close.
    Temporary,
    Unavailable,
    NewerDatabase,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Storage {
    pub state: State,
    pub reason: Option<String>,
}

/// `revision` and `copies` are missing when the storage cannot be read.
#[derive(Debug, Clone, Serialize)]
pub struct Listing {
    pub storage: Storage,
    #[serde(serialize_with = "as_text_or_null")]
    pub revision: Option<i64>,
    pub copies: Option<Vec<Copy>>,
}

/// What the copy of this item removed last looked like. Offered, never applied.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Previous {
    #[serde(serialize_with = "as_text")]
    pub uid: i64,
    pub removed_at: String,
    pub progression: Progression,
    pub unverified: Vec<Field>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Added {
    pub row: Copy,
    pub previous: Option<Previous>,
}

/// Registered copies of each kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Counts {
    pub characters: u32,
    pub weapons: u32,
    pub summons: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, thiserror::Error)]
#[serde(tag = "code", rename_all = "snake_case")]
pub enum Error {
    #[error("no such item in the catalog")]
    NotInCatalog,
    #[error("this item cannot be registered")]
    NotRegisterable,
    #[error("this character is registered already")]
    AlreadyOwned,
    /// Not what the caller saw. `rows` are the item's active copies now.
    #[error("the Inventory changed")]
    Changed { rows: Vec<Copy> },
    #[error("invalid {field}")]
    Invalid { field: &'static str },
    /// This edit failed and nothing changed.
    #[error("not saved: {reason}")]
    NotSaved { reason: String },
    #[error("storage unavailable: {reason}")]
    StorageUnavailable { reason: String },
    #[error("the player file comes from a newer SIERO")]
    NewerDatabase,
    /// The answers from before file version 4 have to be taken over before a new one is saved.
    #[error("the account answers were not taken over yet")]
    AccountNotTakenOver,
    /// The file could not be upgraded and has no place for account answers yet. Copies work.
    #[error("the player file was not upgraded: {reason}")]
    UpgradeFailed { reason: String },
}

pub type Result<T> = std::result::Result<T, Error>;

/// Inside an edit, any database error means it was not saved.
impl From<rusqlite::Error> for Error {
    fn from(e: rusqlite::Error) -> Self {
        Error::NotSaved { reason: storage::plain(&e) }
    }
}

/// The open player file.
pub struct Store {
    items: Items,
    /// Missing when the file cannot be used in this session.
    conn: Option<Connection>,
    storage: Storage,
    /// The player's data folder. Missing for a temporary Inventory.
    dir: Option<PathBuf>,
    backed_up: bool,
    /// Why the file is still at the version without account answers.
    not_upgraded: Option<String>,
}

impl Store {
    pub fn storage(&self) -> &Storage {
        &self.storage
    }

    pub fn catalog(&self) -> &[CatalogItem] {
        &self.items.list
    }

    fn conn(&self) -> Result<&Connection> {
        self.conn.as_ref().ok_or_else(|| match self.storage.state {
            State::NewerDatabase => Error::NewerDatabase,
            _ => Error::StorageUnavailable { reason: self.storage.reason.clone().unwrap_or_default() },
        })
    }

    /// Every active copy and the revision, read together.
    pub fn snapshot(&self) -> Result<Snapshot> {
        let conn = self.conn()?;
        let read = || -> rusqlite::Result<Snapshot> {
            let tx = conn.unchecked_transaction()?;
            self.snapshot_in(&tx)
        };
        read().map_err(|e| Error::StorageUnavailable { reason: storage::plain(&e) })
    }

    fn snapshot_in(&self, conn: &Connection) -> rusqlite::Result<Snapshot> {
        let revision = conn.query_row("SELECT revision FROM inventory_state", [], |r| r.get(0))?;
        let mut copies = Vec::new();
        for kind in Kind::ALL {
            copies.extend(self.copies(conn, kind, "removed_at IS NULL ORDER BY uid", [])?);
        }
        Ok(Snapshot { revision, copies })
    }

    pub fn list(&self) -> Listing {
        match self.snapshot() {
            Ok(s) => Listing { storage: self.storage.clone(), revision: Some(s.revision), copies: Some(s.copies) },
            Err(Error::StorageUnavailable { reason }) => Listing {
                storage: Storage { state: State::Unavailable, reason: Some(reason) },
                revision: None,
                copies: None,
            },
            Err(_) => Listing { storage: self.storage.clone(), revision: None, copies: None },
        }
    }

    /// Nothing, rather than zeros, when the storage cannot be read.
    pub fn counts(&self) -> Option<Counts> {
        let conn = self.conn.as_ref()?;
        let count = |kind: Kind| {
            conn.query_row(&format!("SELECT COUNT(*) FROM {} WHERE removed_at IS NULL", kind.table().0), [], |r| r.get(0)).ok()
        };
        Some(Counts { characters: count(Kind::Character)?, weapons: count(Kind::Weapon)?, summons: count(Kind::Summon)? })
    }

    /// Registers one copy with everything unknown.
    pub fn add(&mut self, kind: Kind, item_id: &str, expected_copies: u32) -> Result<Added> {
        let name = self.items.find(kind, item_id)?.name.clone();
        self.write(|store, tx| {
            let rows = store.active(tx, kind, item_id)?;
            if rows.len() != expected_copies as usize {
                return Err(Error::Changed { rows });
            }
            if kind == Kind::Character && !rows.is_empty() {
                return Err(Error::AlreadyOwned);
            }
            let previous = store.previous(tx, kind, item_id)?;
            Ok(Added { row: store.insert(tx, kind, item_id, &name, "manual")?, previous })
        })
    }

    /// A new copy with everything unknown.
    fn insert(&self, tx: &Transaction, kind: Kind, item_id: &str, name: &str, source: &str) -> Result<Copy> {
        let (table, column) = kind.table();
        // SQLite would report this as a full disk.
        let used_up = "SELECT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = ?1 AND seq = 9223372036854775807)";
        if tx.query_row(used_up, [table], |r| r.get(0))? {
            return Err(Error::NotSaved { reason: "This file has no number left for another copy.".into() });
        }
        tx.execute(&format!("INSERT INTO {table} ({column}, item_name, source) VALUES (?1, ?2, ?3)"), [item_id, name, source])?;
        self.one(tx, kind, tx.last_insert_rowid())
    }

    /// Saves the fields in `change`, which confirms them. The others keep their values.
    pub fn update(&mut self, kind: Kind, uid: i64, revision: i64, change: Change) -> Result<Copy> {
        self.write(|store, tx| {
            let now = store.expect(tx, kind, uid, revision)?;
            store.save(tx, &now, change)
        })
    }

    /// Edits a copy through the manual Inventory controls.
    pub fn edit(&mut self, kind: Kind, uid: i64, revision: i64, change: Change) -> Result<Copy> {
        self.write(|store, tx| {
            let now = store.expect(tx, kind, uid, revision)?;
            let item = store.items.find(kind, &now.item_id)?;
            check_skill_level_edit(item, &now, change)?;
            store.save(tx, &now, change)
        })
    }

    /// Updates selected copies of one weapon in a single Inventory revision.
    pub fn update_weapon_skill_levels(
        &mut self, item_id: &str, targets: &[(i64, i64)], level: Option<SkillLevel>,
    ) -> Result<Vec<Copy>> {
        let mut seen = HashSet::new();
        if targets.is_empty() || targets.iter().any(|(uid, _)| !seen.insert(*uid)) {
            return Err(Error::Invalid { field: "targets" });
        }
        if matches!(level, Some(SkillLevel::Level(n)) if !(1..=MAX_SKILL_LEVEL).contains(&n)) {
            return Err(Error::Invalid { field: "skill_level" });
        }
        let kind = Kind::Weapon;
        let change = Change { skill_level: Some(level), ..Change::default() };
        self.write(|store, tx| {
            let item = store.items.find(kind, item_id)?;
            let copies = targets.iter().map(|&(uid, revision)| {
                let copy = store.expect(tx, kind, uid, revision)?;
                if copy.item_id != item_id {
                    return Err(Error::Invalid { field: "targets" });
                }
                check_skill_level_edit(item, &copy, change)?;
                Ok(copy)
            }).collect::<Result<Vec<_>>>()?;
            copies.iter().map(|copy| store.save(tx, copy, change)).collect()
        })
    }

    /// Writes the fields in `change` to a copy as it is `now`.
    fn save(&self, tx: &Transaction, now: &Copy, change: Change) -> Result<Copy> {
        let (kind, uid) = (now.kind, now.uid);
        let to = change.apply(now.progression);
        to.check(self.items.find(kind, &now.item_id)?)?;
        let unverified: Vec<_> = unverified_after(now, to, change).into_iter().map(Field::name).collect();
        let table = kind.table().0;
        tx.execute(
            &format!("UPDATE {table} SET uncap = ?2, transcendence = ?3, level = ?4, plus = ?5, unverified = ?6,
                      revision = revision + 1, updated_at = datetime('now') WHERE uid = ?1"),
            (uid, to.uncap, to.transcendence.map(Transcendence::to_text), to.level, to.plus, unverified.join(",")),
        )?;
        if kind == Kind::Weapon {
            let (number, sp) = match to.skill_level {
                Some(SkillLevel::Level(n)) => (Some(n), false),
                Some(SkillLevel::Sp) => (None, true),
                None => (None, false),
            };
            tx.execute("UPDATE owned_weapons SET skill_level = ?2, skill_sp = ?3 WHERE uid = ?1", (uid, number, sp))?;
        }
        self.one(tx, kind, uid)
    }

    /// Removes that one copy. Its row stays, so the removal can be undone.
    pub fn remove(&mut self, kind: Kind, uid: i64, revision: i64) -> Result<Copy> {
        self.write(|store, tx| {
            store.expect(tx, kind, uid, revision)?;
            store.mark(tx, kind, uid, "strftime('%Y-%m-%d %H:%M:%f', 'now')")
        })
    }

    /// Undoes a removal: same uid, same values.
    pub fn restore(&mut self, kind: Kind, uid: i64) -> Result<Copy> {
        self.write(|store, tx| {
            let (table, column) = kind.table();
            let row: Option<(String, bool)> = tx
                .query_row(&format!("SELECT {column}, removed_at IS NOT NULL FROM {table} WHERE uid = ?1"), [uid], |r| Ok((r.get(0)?, r.get(1)?)))
                .optional()?;
            let Some((item_id, removed)) = row else { return Err(Error::Changed { rows: Vec::new() }) };
            let rows = store.active(tx, kind, &item_id)?;
            if !removed {
                return Err(Error::Changed { rows });
            }
            if kind == Kind::Character && !rows.is_empty() {
                return Err(Error::AlreadyOwned);
            }
            store.mark(tx, kind, uid, "NULL")
        })
    }

    /// One edit of the copies, which raises the Inventory revision.
    fn write<T>(&mut self, edit: impl FnOnce(&Self, &Transaction) -> Result<T>) -> Result<T> {
        self.transact(|store, tx| {
            let done = edit(store, tx)?;
            storage::point("edit written");
            tx.execute("UPDATE inventory_state SET revision = revision + 1", [])?;
            storage::point("edit counted");
            Ok(done)
        })
    }

    /// Runs one change completely or not at all, after this session's backup.
    fn transact<T>(&mut self, change: impl FnOnce(&Self, &Transaction) -> Result<T>) -> Result<T> {
        self.conn()?;
        self.back_up_once()?;
        let store = &*self;
        let tx = Transaction::new_unchecked(store.conn()?, TransactionBehavior::Immediate)?;
        storage::point("edit begun");
        let done = change(store, &tx)?;
        // A failed commit rolls back when the transaction is dropped.
        tx.commit()?;
        Ok(done)
    }

    fn mark(&self, tx: &Transaction, kind: Kind, uid: i64, removed_at: &str) -> Result<Copy> {
        let table = kind.table().0;
        tx.execute(
            &format!("UPDATE {table} SET removed_at = {removed_at}, revision = revision + 1, updated_at = datetime('now') WHERE uid = ?1"),
            [uid],
        )?;
        self.one(tx, kind, uid)
    }

    /// The active copy the caller saw, or what is there instead.
    fn expect(&self, tx: &Transaction, kind: Kind, uid: i64, revision: i64) -> Result<Copy> {
        let (table, column) = kind.table();
        let item: Option<String> =
            tx.query_row(&format!("SELECT {column} FROM {table} WHERE uid = ?1"), [uid], |r| r.get(0)).optional()?;
        let mut rows = match item {
            Some(id) => self.active(tx, kind, &id)?,
            None => Vec::new(),
        };
        match rows.iter().position(|c| c.uid == uid && c.revision == revision) {
            Some(i) => Ok(rows.swap_remove(i)),
            None => Err(Error::Changed { rows }),
        }
    }

    fn active(&self, tx: &Connection, kind: Kind, item_id: &str) -> Result<Vec<Copy>> {
        let filter = format!("{} = ?1 AND removed_at IS NULL ORDER BY uid", kind.table().1);
        Ok(self.copies(tx, kind, &filter, [item_id])?)
    }

    fn one(&self, tx: &Connection, kind: Kind, uid: i64) -> Result<Copy> {
        Ok(self.copies(tx, kind, "uid = ?1", [uid])?.pop().ok_or(rusqlite::Error::QueryReturnedNoRows)?)
    }

    fn previous(&self, tx: &Connection, kind: Kind, item_id: &str) -> Result<Option<Previous>> {
        let (table, column) = kind.table();
        let last: Option<(i64, String)> = tx
            .query_row(
                &format!("SELECT uid, removed_at FROM {table} WHERE {column} = ?1 AND removed_at IS NOT NULL ORDER BY removed_at DESC, uid DESC LIMIT 1"),
                [item_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()?;
        let Some((uid, removed_at)) = last else { return Ok(None) };
        let Copy { progression, unverified, .. } = self.one(tx, kind, uid)?;
        Ok((progression != Progression::default()).then_some(Previous { uid, removed_at, progression, unverified }))
    }

    fn copies<P: rusqlite::Params>(&self, conn: &Connection, kind: Kind, filter: &str, params: P) -> rusqlite::Result<Vec<Copy>> {
        let (table, column) = kind.table();
        let extra = match kind {
            Kind::Character => "awakening, NULL, extras_json, NULL, 0",
            Kind::Weapon => "awakening, awakening_level, NULL, skill_level, skill_sp",
            Kind::Summon => "NULL, NULL, NULL, NULL, 0",
        };
        let mut stmt = conn.prepare_cached(&format!(
            "SELECT uid, {column}, item_name, revision, source, uncap, transcendence, level, plus, {extra}, unverified FROM {table} WHERE {filter}"
        ))?;
        let rows = stmt.query_map(params, |r| self.copy(kind, r))?;
        rows.collect()
    }

    fn copy(&self, kind: Kind, r: &Row) -> rusqlite::Result<Copy> {
        let item_id: String = r.get(1)?;
        let skill_level = if r.get(13)? { Some(SkillLevel::Sp) } else { r.get::<_, Option<i64>>(12)?.map(SkillLevel::Level) };
        let progression = Progression {
            uncap: r.get(5)?,
            transcendence: r.get::<_, Option<String>>(6)?.as_deref().and_then(Transcendence::from_text),
            level: r.get(7)?,
            skill_level,
            plus: r.get(8)?,
        };
        let names: String = r.get(14)?;
        let unverified: Vec<_> = Field::ALL.into_iter().filter(|f| names.split(',').any(|n| n == f.name())).collect();
        let skill_level_policy = (kind == Kind::Weapon)
            .then(|| SkillLevelPolicy::read(self.items.find(kind, &item_id).ok(), progression, &unverified));
        Ok(Copy {
            kind,
            uid: r.get(0)?,
            in_catalog: self.items.has(kind, &item_id),
            item_id,
            item_name: r.get(2)?,
            revision: r.get(3)?,
            source: r.get(4)?,
            progression,
            skill_level_policy,
            unverified,
            awakening: r.get(9)?,
            awakening_level: r.get(10)?,
            extras_json: r.get(11)?,
        })
    }
}

// The same flags feed the displayed policy and validation at the proposed final stage.
fn unverified_after(now: &Copy, to: Progression, change: Change) -> Vec<Field> {
    let moved = (to.uncap, to.transcendence) != (now.progression.uncap, now.progression.transcendence);
    Field::ALL.into_iter().filter(|f| match f {
        _ if change.has(*f) => false,
        // A field carried over from another stage is preserved, but its confirmation can be stale.
        Field::Transcendence if to.uncap == Some(5) && now.progression.uncap != Some(5) && to.transcendence.is_some() => true,
        Field::Level if moved && to.level.is_some() => true,
        Field::SkillLevel if moved && to.skill_level.is_some() => true,
        _ => now.unverified.contains(f),
    }).collect()
}

fn check_skill_level_edit(item: &CatalogItem, now: &Copy, change: Change) -> Result<()> {
    let to = change.apply(now.progression);
    to.check(item)?;
    let Some(Some(value)) = change.skill_level else { return Ok(()); };
    let unchanged_observation = (to.uncap, to.transcendence, to.skill_level)
        == (now.progression.uncap, now.progression.transcendence, now.progression.skill_level)
        && !now.unverified.contains(&Field::SkillLevel);
    if unchanged_observation || SkillLevelPolicy::read(Some(item), to, &unverified_after(now, to, change)).permits(value) {
        return Ok(());
    }
    Err(Error::Invalid { field: "skill_level" })
}
