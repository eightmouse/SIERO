//! The game data pack. It is replaced wholesale when a newer one is downloaded.
//! The player's own data is in `inventory`.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{Error, Result};

/// Version of `schema/game.sql`. Packs built for another version are refused, apart from those in
/// [`readable_schema`].
pub const GAME_SCHEMA_VERSION: u32 = 9;

/// Version 9 only adds `equipment_stats`. A pack of version 8 works like before, without ATK and HP
/// below the highest uncap.
pub(crate) fn readable_schema(version: u32) -> bool { (8..=GAME_SCHEMA_VERSION).contains(&version) }

const GAME_SCHEMA: &str = include_str!("../schema/game.sql");

pub const GAME_FILE: &str = "game.sqlite";

pub struct Database {
    game: Connection,
}

/// One character or summon the player can pick (favourites, collection).
#[derive(Debug, Clone, Serialize)]
pub struct CatalogEntry {
    pub id: String,
    pub name: String,
    pub title: Option<String>,
    pub element: String,
}

/// Every SSR character and summon in the pack.
#[derive(Debug, Clone, Serialize)]
pub struct Catalog {
    pub characters: Vec<CatalogEntry>,
    pub summons: Vec<CatalogEntry>,
}

/// What the interface shows about the data on hand.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Status {
    pub pack_version: Option<String>,
    pub pack_built_at: Option<String>,
    pub weapons: u32,
    pub summons: u32,
    pub characters: u32,
    /// Registered copies. Missing when the Inventory storage cannot be read.
    pub owned_weapons: Option<u32>,
    pub owned_summons: Option<u32>,
    pub owned_characters: Option<u32>,
    pub storage: crate::inventory::Storage,
}

/// A raid as the fight picker shows it.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Raid {
    pub id: String,
    pub name: String,
    pub category: String,
    pub level: Option<u32>,
    pub element: Option<String>,
    pub hp: Option<i64>,
    pub image: Option<String>,
    /// Hosting and joining costs, unlock condition and player count.
    pub host_cost: Option<String>,
    pub join_cost: Option<String>,
    pub unlock: Option<String>,
    pub players: Option<i64>,
    /// Blue chest: contribution share needed, and the honors it works out to.
    pub blue_pct: Option<String>,
    pub blue_honors: Option<i64>,
    /// How the values above are known, where that is more than "recorded".
    #[serde(skip_serializing_if = "Option::is_none")]
    pub states: Option<crate::raid_states::RaidStates>,
}

/// What a tooltip shows about one weapon, summon or character.
#[derive(Debug, Clone, Serialize)]
pub struct ItemInfo {
    pub kind: String,
    pub id: String,
    pub name: String,
    pub element: Option<String>,
    /// Weapon type and series, summon series, or character title.
    pub detail: Option<String>,
    pub rarity: Option<String>,
    /// Where to get it ("Colossus Omega (Extreme) · Renown Pendant ×2,500").
    pub obtain: Option<String>,
}

/// A weapon skill that applies to an element under a condition the full-HP totals don't meet.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ConditionalSkill {
    pub weapon: String,
    pub skill: String,
    /// The level that unlocks it, 0 when it has none. Whether a copy reached it is not known.
    pub unlock_level: i64,
}

impl Database {
    /// Opens (or creates) the pack inside `dir`.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        Self::init(Connection::open(dir.join(GAME_FILE))?)
    }

    /// An empty pack in memory; for tests and previews.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?)
    }

    /// Qualification never installs a pack.
    pub fn preview(pack: &Path) -> Result<Self> {
        let game = Connection::open_with_flags(pack, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Self::init(game)
    }

    fn init(game: Connection) -> Result<Self> {
        prepare_game(&game)?;
        Ok(Self { game })
    }

    pub fn game(&self) -> &Connection {
        &self.game
    }

    /// Every raid in the pack, in the order the wiki lists them (easiest group first).
    pub fn raids(&self) -> Result<Vec<Raid>> {
        let mut states = crate::raid_states::load(&self.game);
        let mut stmt = self.game.prepare(
            "SELECT r.id, r.name, r.category, r.level, r.element, r.hp, r.image,
                    i.host_cost, i.join_cost, i.unlock, i.players, i.blue_pct, i.blue_honors
             FROM raids r LEFT JOIN raid_info i ON i.raid_id = r.id ORDER BY r.sort_order",
        )?;
        let rows = stmt.query_map([], |r| {
            let id: String = r.get(0)?;
            Ok(Raid {
                states: states.remove(&id),
                id,
                name: r.get(1)?,
                category: r.get(2)?,
                level: r.get(3)?,
                element: r.get(4)?,
                hp: r.get(5)?,
                image: r.get(6)?,
                host_cost: r.get(7)?,
                join_cost: r.get(8)?,
                unlock: r.get(9)?,
                players: r.get(10)?,
                blue_pct: r.get(11)?,
                blue_honors: r.get(12)?,
            })
        })?;
        Ok(rows.collect::<std::result::Result<_, _>>()?)
    }

    /// The raid's needs a party covers and misses (after the player swaps characters).
    pub fn team_needs(&self, raid_id: &str, characters: &[String], mc_skills: &[String]) -> Result<(Vec<String>, Vec<String>)> {
        let know = crate::proven::Knowledge::load(&self.game)?;
        crate::proven::check_needs(&self.game, &know, raid_id, characters, mc_skills)
    }

    /// Every SSR character and summon, for pickers.
    pub fn catalog(&self) -> Result<Catalog> {
        let rows = |sql: &str| -> Result<Vec<CatalogEntry>> {
            let mut st = self.game.prepare(sql)?;
            let v = st.query_map([], |r| Ok(CatalogEntry { id: r.get(0)?, name: r.get(1)?, title: r.get(2)?, element: r.get(3)? }))?
                .collect::<std::result::Result<_, _>>()?;
            Ok(v)
        };
        Ok(Catalog {
            characters: rows("SELECT id, name, title, element FROM characters WHERE rarity = 'SSR' ORDER BY name, id")?,
            summons: rows("SELECT id, name, NULL, element FROM summons WHERE rarity = 'SSR' ORDER BY name, id")?,
        })
    }

    /// The raid's wiki teams adapted to a collection (the sample one until import
    /// exists), best first, with damage as the tie-breaker.
    pub fn proven_teams(&self, raid_id: &str, limit: usize) -> Result<Vec<crate::proven::ProvenTeam>> {
        let know = crate::proven::Knowledge::load(&self.game)?;
        let have = crate::proven::sample_collection(&self.game)?;
        let mut teams = crate::proven::proven_teams(&self.game, &know, raid_id, &have)?;
        crate::compare::DamageScorer::new(&self.game, raid_id)?.rank(&mut teams)?;
        teams.truncate(limit);
        Ok(teams)
    }

    pub fn item_info(&self, kind: &str, id: &str) -> Result<Option<ItemInfo>> {
        let sql = match kind {
            "weapon" => "SELECT name, element, TRIM(COALESCE(weapon_type,'') || ' · ' || COALESCE(series,''), ' ·'), rarity FROM weapons WHERE id = ?1",
            "summon" => "SELECT name, element, series, rarity FROM summons WHERE id = ?1",
            "character" => "SELECT name, element, title, rarity FROM characters WHERE id = ?1",
            _ => return Ok(None),
        };
        let row = self.game.query_row(sql, [id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, Option<String>>(1)?, r.get::<_, Option<String>>(2)?, r.get::<_, Option<String>>(3)?))
        });
        let Ok((name, element, detail, rarity)) = row else { return Ok(None) };
        let obtain = self.game
            .query_row("SELECT obtain FROM sources WHERE kind = ?1 AND id = ?2", [kind, id], |r| r.get::<_, String>(0))
            .ok();
        Ok(Some(ItemInfo { kind: kind.into(), id: id.into(), name, element, detail: detail.filter(|d| !d.is_empty()), rarity, obtain }))
    }

    /// Enmity skills on these weapons whose own record applies to `element`. Presentation
    /// only: it says what the weapons list, never a value or whether a copy has it unlocked.
    pub fn enmity_skills(&self, weapons: &[String], element: &str) -> Result<Vec<ConditionalSkill>> {
        let mut stmt = self.game.prepare(
            "SELECT DISTINCT w.name, ws.name, ws.unlock_level FROM weapon_skills ws JOIN weapons w ON w.id = ws.weapon_id
             JOIN effects e ON e.source_kind = 'weapon_skill' AND e.source_id = ws.weapon_id || ':' || ws.slot || ':' || ws.unlock_level
             WHERE ws.weapon_id = ?1 AND e.stat = 'enmity' AND instr(';' || e.condition || ';', ';element:' || ?2 || ';') > 0
             ORDER BY ws.slot, ws.unlock_level",
        )?;
        let mut out = Vec::new();
        for id in weapons.iter().collect::<std::collections::BTreeSet<_>>() {
            let rows = stmt.query_map([id.as_str(), element], |r| {
                Ok(ConditionalSkill { weapon: r.get(0)?, skill: r.get(1)?, unlock_level: r.get(2)? })
            })?;
            for row in rows { out.push(row?); }
        }
        Ok(out)
    }

    pub fn status(&self, inventory: &crate::inventory::Store) -> Result<Status> {
        let owned = inventory.counts();
        Ok(Status {
            pack_version: meta(&self.game, "pack_version")?,
            pack_built_at: meta(&self.game, "built_at")?,
            weapons: count(&self.game, "weapons")?,
            summons: count(&self.game, "summons")?,
            characters: count(&self.game, "characters")?,
            owned_weapons: owned.map(|o| o.weapons),
            owned_summons: owned.map(|o| o.summons),
            owned_characters: owned.map(|o| o.characters),
            storage: inventory.storage().clone(),
        })
    }
}

/// An empty file becomes an empty pack; an existing pack must match our schema.
fn prepare_game(conn: &Connection) -> Result<()> {
    let has_meta: bool = conn.query_row(
        "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = 'meta')",
        [],
        |r| r.get(0),
    )?;

    if !has_meta {
        conn.execute_batch(GAME_SCHEMA)?;
        conn.execute(
            "INSERT INTO meta (key, value) VALUES ('schema_version', ?1)",
            [GAME_SCHEMA_VERSION.to_string()],
        )?;
        return Ok(());
    }

    let found: u32 = meta(conn, "schema_version")?
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    if !readable_schema(found) {
        return Err(Error::PackSchemaMismatch {
            found,
            expected: GAME_SCHEMA_VERSION,
        });
    }
    Ok(())
}

fn meta(conn: &Connection, key: &str) -> Result<Option<String>> {
    Ok(conn
        .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
        .optional()?)
}

/// `table` is always one of our own constants, never user input.
fn count(conn: &Connection, table: &str) -> Result<u32> {
    Ok(conn.query_row(&format!("SELECT COUNT(*) FROM {table}"), [], |r| r.get(0))?)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::inventory::{Items, Kind, State, Store};

    #[test]
    fn a_fresh_pack_is_empty() {
        let db = Database::open_in_memory().unwrap();
        let s = db.status(&Store::temporary(Items::default()).unwrap()).unwrap();
        assert_eq!(s.weapons, 0);
        assert_eq!(s.owned_weapons, Some(0));
        assert_eq!(s.storage.state, State::Temporary);
        assert_eq!(s.pack_version, None);
    }

    #[test]
    fn enmity_needs_a_record_for_the_element() {
        let db = Database::open_in_memory().unwrap();
        db.game().execute_batch(
            "INSERT INTO weapons (id, name, rarity, element, weapon_type) VALUES
               ('a', 'Claw', 'SSR', 'dark', 'melee'), ('b', 'Horn', 'SSR', 'dark', 'melee'), ('c', 'Plain', 'SSR', 'dark', 'melee');
             INSERT INTO weapon_skills (weapon_id, slot, unlock_level, name) VALUES
               ('a', 2, 120, 'Dark Enmity'), ('b', 1, 0, 'Wind Enmity'), ('c', 1, 0, 'Named Enmity Only');
             INSERT INTO effects (source_kind, source_id, stat, modifier_group, value_json, condition) VALUES
               ('weapon_skill', 'a:2:120', 'enmity', 'omega', '{}', 'element:dark'),
               ('weapon_skill', 'b:1:0', 'enmity', 'omega', '{}', 'element:wind'),
               ('weapon_skill', 'c:1:0', 'atk', 'omega', '{}', 'element:dark');",
        ).unwrap();
        let ids: Vec<String> = ["a", "a", "b", "c"].map(String::from).to_vec();
        assert_eq!(db.enmity_skills(&ids, "dark").unwrap(),
            vec![ConditionalSkill { weapon: "Claw".into(), skill: "Dark Enmity".into(), unlock_level: 120 }]);
        assert!(db.enmity_skills(&ids, "fire").unwrap().is_empty());
    }

    #[test]
    fn status_counts_rows() {
        let db = Database::open_in_memory().unwrap();
        db.game()
            .execute_batch(
                "INSERT INTO meta VALUES ('pack_version', '2026.12.13');
                 INSERT INTO weapons (id, name, rarity, element, weapon_type)
                 VALUES ('1040000000', 'Dainsleif', 'SSR', 'fire', 'sabre');",
            )
            .unwrap();
        let mut inventory = Store::temporary(Items::load(db.game()).unwrap()).unwrap();
        inventory.add(Kind::Weapon, "1040000000", 0).unwrap();

        let s = db.status(&inventory).unwrap();
        assert_eq!(s.pack_version.as_deref(), Some("2026.12.13"));
        assert_eq!(s.weapons, 1);
        assert_eq!(s.owned_weapons, Some(1));
    }

    #[test]
    fn refuses_pack_from_another_schema() {
        let game = Connection::open_in_memory().unwrap();
        game.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta VALUES ('schema_version', '999');",
        )
        .unwrap();
        let err = Database::init(game).err().unwrap();
        assert!(matches!(err, Error::PackSchemaMismatch { found: 999, .. }));
    }

    /// The approved catalog stays usable until one with version 9 is approved.
    #[test]
    fn reads_the_version_before_the_equipment_stats() {
        for (version, fits) in [("7", false), ("8", true), ("9", true), ("10", false)] {
            let game = Connection::open_in_memory().unwrap();
            game.execute_batch(GAME_SCHEMA).unwrap();
            if version == "8" { game.execute_batch("DROP TABLE equipment_stats").unwrap(); }
            game.execute("INSERT INTO meta VALUES ('schema_version', ?1)", [version]).unwrap();
            assert_eq!(Database::init(game).is_ok(), fits, "{version}");
        }
    }
}
