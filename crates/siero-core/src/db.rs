//! Storage: one SQLite file for the game data pack, one for the player's data.
//!
//! The pack is replaced wholesale when a newer one is downloaded. The user
//! database is never replaced; it is migrated in place.

use std::path::Path;

use rusqlite::{Connection, OptionalExtension};
use serde::Serialize;

use crate::error::{Error, Result};

/// Version of `schema/game.sql`. Packs built for another version are refused.
pub const GAME_SCHEMA_VERSION: u32 = 8;

const GAME_SCHEMA: &str = include_str!("../schema/game.sql");

/// User migrations, applied in order. Index + 1 = the `user_version` it brings the file to.
const USER_MIGRATIONS: &[&str] = &[include_str!("../schema/user_v1.sql")];

pub const GAME_FILE: &str = "game.sqlite";
pub const USER_FILE: &str = "user.sqlite";

pub struct Database {
    game: Connection,
    user: Connection,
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
    pub owned_weapons: u32,
    pub owned_summons: u32,
    pub owned_characters: u32,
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
    /// Opens (or creates) both databases inside `dir`.
    pub fn open(dir: &Path) -> Result<Self> {
        std::fs::create_dir_all(dir)?;
        let game = Connection::open(dir.join(GAME_FILE))?;
        let user = Connection::open(dir.join(USER_FILE))?;
        Self::init(game, user)
    }

    /// Both databases in memory; for tests and previews.
    pub fn open_in_memory() -> Result<Self> {
        Self::init(Connection::open_in_memory()?, Connection::open_in_memory()?)
    }

    /// Qualification never installs a pack or opens the player's database.
    pub fn preview(pack: &Path) -> Result<Self> {
        let game = Connection::open_with_flags(pack, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        Self::init(game, Connection::open_in_memory()?)
    }

    fn init(game: Connection, user: Connection) -> Result<Self> {
        user.pragma_update(None, "journal_mode", "WAL")?;
        user.pragma_update(None, "foreign_keys", "ON")?;
        prepare_game(&game)?;
        migrate_user(&user)?;
        Ok(Self { game, user })
    }

    pub fn game(&self) -> &Connection {
        &self.game
    }

    pub fn user(&self) -> &Connection {
        &self.user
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

    pub fn status(&self) -> Result<Status> {
        Ok(Status {
            pack_version: meta(&self.game, "pack_version")?,
            pack_built_at: meta(&self.game, "built_at")?,
            weapons: count(&self.game, "weapons")?,
            summons: count(&self.game, "summons")?,
            characters: count(&self.game, "characters")?,
            owned_weapons: count(&self.user, "owned_weapons")?,
            owned_summons: count(&self.user, "owned_summons")?,
            owned_characters: count(&self.user, "owned_characters")?,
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
    if found != GAME_SCHEMA_VERSION {
        return Err(Error::PackSchemaMismatch {
            found,
            expected: GAME_SCHEMA_VERSION,
        });
    }
    Ok(())
}

fn migrate_user(conn: &Connection) -> Result<()> {
    let current: u32 = conn.pragma_query_value(None, "user_version", |r| r.get(0))?;
    for (i, sql) in USER_MIGRATIONS.iter().enumerate().skip(current as usize) {
        let tx = conn.unchecked_transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as u32)?;
        tx.commit()?;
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

    #[test]
    fn fresh_databases_are_empty_and_current() {
        let db = Database::open_in_memory().unwrap();
        let s = db.status().unwrap();
        assert_eq!(s.weapons, 0);
        assert_eq!(s.owned_weapons, 0);
        assert_eq!(s.pack_version, None);

        let v: u32 = db
            .user()
            .pragma_query_value(None, "user_version", |r| r.get(0))
            .unwrap();
        assert_eq!(v, USER_MIGRATIONS.len() as u32);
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
        db.user()
            .execute(
                "INSERT INTO owned_weapons (weapon_id, uncap) VALUES ('1040000000', 4)",
                [],
            )
            .unwrap();

        let s = db.status().unwrap();
        assert_eq!(s.pack_version.as_deref(), Some("2026.12.13"));
        assert_eq!(s.weapons, 1);
        assert_eq!(s.owned_weapons, 1);
    }

    #[test]
    fn reopening_keeps_data_and_skips_applied_migrations() {
        let dir = std::env::temp_dir().join(format!("siero-test-{}", std::process::id()));
        {
            let db = Database::open(&dir).unwrap();
            db.user()
                .execute("INSERT INTO owned_summons (summon_id) VALUES ('2040000000')", [])
                .unwrap();
        }
        let db = Database::open(&dir).unwrap();
        assert_eq!(db.status().unwrap().owned_summons, 1);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn refuses_pack_from_another_schema() {
        let game = Connection::open_in_memory().unwrap();
        game.execute_batch(
            "CREATE TABLE meta (key TEXT PRIMARY KEY, value TEXT NOT NULL);
             INSERT INTO meta VALUES ('schema_version', '999');",
        )
        .unwrap();
        let err = Database::init(game, Connection::open_in_memory().unwrap())
            .err()
            .unwrap();
        assert!(matches!(err, Error::PackSchemaMismatch { found: 999, .. }));
    }
}
