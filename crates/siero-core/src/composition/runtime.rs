//! Read-only C1 boundary. A resolved identity is not a confirmed P4 loadout.
//! No profiles, recommendation defaults, class unlocks or borrowed support enter here.

use crate::inventory::{Copy as Owned, Field, Kind, SkillLevel, Snapshot, Transcendence};
use rusqlite::Connection;
use serde::Serialize;
use std::collections::HashMap;

#[cfg(test)]
mod tests;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum Observation<T> {
    Absent,
    Unverified(T),
    Confirmed(T),
}

fn observation<T>(row: &Owned, field: Field, value: Option<T>) -> Observation<T> {
    match value {
        None => Observation::Absent,
        Some(v) if row.unverified.contains(&field) => Observation::Unverified(v),
        Some(v) => Observation::Confirmed(v),
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Observations {
    pub uncap: Observation<i64>,
    pub transcendence: Observation<Transcendence>,
    pub level: Observation<i64>,
    pub skill_level: Observation<SkillLevel>,
    pub plus: Observation<i64>,
    // These legacy fields are never confirmed. Do not copy opaque player metadata.
    pub has_unverified_awakening: bool,
    pub has_unverified_extras: bool,
}

impl From<&Owned> for Observations {
    fn from(row: &Owned) -> Self {
        let p = row.progression;
        Self {
            uncap: observation(row, Field::Uncap, p.uncap),
            transcendence: observation(row, Field::Transcendence, p.transcendence),
            level: observation(row, Field::Level, p.level),
            skill_level: observation(row, Field::SkillLevel, p.skill_level),
            plus: observation(row, Field::Plus, p.plus),
            has_unverified_awakening: row.awakening.is_some() || row.awakening_level.is_some(),
            has_unverified_extras: row.extras_json.is_some(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Blocker {
    UidOutOfRange,
    DuplicateCopy,
    MissingFromInventoryCatalog,
    MissingFromEngineCatalog,
    NotRegisterable,
    UnsupportedCatalogMaximum,
    Conflict(Field),
    /// Begun but not finished. The observation keeps the stage, when it is known.
    IncompleteTranscendence,
    UnsupportedSkillSp,
    /// Catalog slots only. Their unlocks and replacements still need mechanical evidence.
    UnresolvedWeaponOptions(Vec<i64>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub enum Disposition {
    /// Only a checked identity. This grants no eligibility or mechanical credit.
    PendingRules { uid: u32 },
    Withheld(Vec<Blocker>),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Candidate {
    pub kind: Kind,
    pub uid: i64,
    pub item_id: String,
    pub revision: i64,
    pub source: String,
    pub catalog_max_uncap: Option<i64>,
    pub observations: Observations,
    /// Confirmed at 5 stars on an item that can go further, without a confirmed
    /// transcendence. An open question for later rules, never "not transcended".
    pub transcendence_unresolved: bool,
    pub disposition: Disposition,
}

/// Input to a separate, versioned progression policy. Keep the policy and its
/// assumed values out of observations, including for fully populated rows.
#[derive(Debug, PartialEq, Eq, Serialize)]
pub struct Resolution {
    pub revision: i64,
    pub catalog_built_at: String,
    pub candidates: Vec<Candidate>,
}

struct Entry {
    maximum: i64,
    registerable: bool,
    slots: Vec<i64>,
}

/// Build once from the engine's game pack, independently of the snapshot.
pub struct RuntimeCatalog {
    built_at: String,
    entries: HashMap<Kind, HashMap<String, Entry>>,
}

impl RuntimeCatalog {
    pub fn load(game: &Connection) -> crate::Result<Self> {
        let version: String = game.query_row("SELECT value FROM meta WHERE key='schema_version'", [], |r| r.get(0))?;
        let found = version.parse().unwrap_or(0);
        if found != crate::GAME_SCHEMA_VERSION {
            return Err(crate::Error::PackSchemaMismatch { found, expected: crate::GAME_SCHEMA_VERSION });
        }
        let built_at = game.query_row("SELECT value FROM meta WHERE key='built_at'", [], |r| r.get(0))?;
        let mut entries = HashMap::new();
        for (kind, table) in [(Kind::Character, "characters"), (Kind::Weapon, "weapons"), (Kind::Summon, "summons")] {
            let filter = if kind == Kind::Weapon { "AND weapon_type <> 'boost'" } else { "" };
            let mut query = game.prepare(&format!(
                "SELECT id, max_uncap, rarity IN ('R','SR','SSR') {filter} FROM {table}"
            ))?;
            let rows = query.query_map([], |r| {
                Ok((r.get::<_, String>(0)?, Entry { maximum: r.get(1)?, registerable: r.get(2)?, slots: vec![] }))
            })?;
            entries.insert(kind, rows.collect::<rusqlite::Result<HashMap<_, _>>>()?);
        }
        let mut options = game.prepare("SELECT DISTINCT weapon_id, ix FROM weapon_skill_options ORDER BY weapon_id, ix")?;
        let mut rows = options.query([])?;
        while let Some(row) = rows.next()? {
            let id: String = row.get(0)?;
            if let Some(entry) = entries.get_mut(&Kind::Weapon).and_then(|weapons| weapons.get_mut(&id)) {
                entry.slots.push(row.get(1)?);
            }
        }
        Ok(Self { built_at, entries })
    }

    pub fn resolve(&self, snapshot: &Snapshot) -> Resolution {
        // Keep C1 order even for a shuffled input. Reject both sides of a
        // collision rather than letting the first occurrence claim the UID.
        let mut rows: Vec<_> = snapshot.copies.iter().collect();
        let key = |c: &Owned| (match c.kind {
            Kind::Character => 0,
            Kind::Weapon => 1,
            Kind::Summon => 2,
        }, c.uid);
        // Only colliding rows reach the second comparison, which covers their whole content.
        rows.sort_by(|a, b| key(a).cmp(&key(b)).then_with(|| a.item_id.cmp(&b.item_id))
            .then_with(|| format!("{a:?}").cmp(&format!("{b:?}"))));
        let mut candidates = Vec::with_capacity(rows.len());
        for group in rows.chunk_by(|a, b| a.kind == b.kind && a.uid == b.uid) {
            candidates.extend(group.iter().map(|row| self.candidate(row, group.len() > 1)));
        }
        Resolution { revision: snapshot.revision, catalog_built_at: self.built_at.clone(), candidates }
    }

    fn candidate(&self, row: &Owned, duplicate: bool) -> Candidate {
        use Blocker::*;
        use Observation::Confirmed;
        let observations = Observations::from(row);
        let mut reasons = Vec::new();
        if duplicate {
            reasons.push(DuplicateCopy);
        }
        if !row.in_catalog {
            reasons.push(MissingFromInventoryCatalog);
        }
        let entry = self.entries.get(&row.kind).and_then(|items| items.get(&row.item_id));
        if let Some(item) = entry {
            if !item.registerable {
                reasons.push(NotRegisterable);
            }
            if !(0..=6).contains(&item.maximum) {
                reasons.push(UnsupportedCatalogMaximum);
            } else if let Confirmed(stars) = observations.uncap {
                if !(0..=5).contains(&stars) || stars > item.maximum {
                    reasons.push(Conflict(Field::Uncap));
                }
            }
            if let Confirmed(stage) = observations.transcendence {
                if stage != Transcendence::None {
                    if observations.uncap != Confirmed(5) || item.maximum != 6
                        || matches!(stage, Transcendence::Stage(n) if !(1..=5).contains(&n))
                    {
                        reasons.push(Conflict(Field::Transcendence));
                    } else if stage != Transcendence::Stage(5) {
                        reasons.push(IncompleteTranscendence);
                    }
                }
            }
            if !item.slots.is_empty() {
                reasons.push(UnresolvedWeaponOptions(item.slots.clone()));
            }
        } else {
            reasons.push(MissingFromEngineCatalog);
        }
        if let Confirmed(skill) = observations.skill_level {
            if row.kind != Kind::Weapon {
                reasons.push(Conflict(Field::SkillLevel));
            } else if skill == SkillLevel::Sp {
                reasons.push(UnsupportedSkillSp);
            }
        }
        let transcendence_unresolved = entry.is_some_and(|i| i.maximum == 6)
            && observations.uncap == Confirmed(5) && !matches!(observations.transcendence, Confirmed(_));
        let disposition = match u32::try_from(row.uid) {
            Ok(uid) if reasons.is_empty() => Disposition::PendingRules { uid },
            Ok(_) => Disposition::Withheld(reasons),
            Err(_) => {
                reasons.push(UidOutOfRange);
                Disposition::Withheld(reasons)
            }
        };
        Candidate {
            kind: row.kind, uid: row.uid, item_id: row.item_id.clone(), revision: row.revision,
            source: row.source.clone(), catalog_max_uncap: entry.map(|i| i.maximum), observations,
            transcendence_unresolved, disposition,
        }
    }
}
