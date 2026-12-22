-- SIERO user database, migration 2.
-- Progression can be unknown (NULL), removal can be undone, and every row has a revision.
-- Version 1 stored uncap 0, skill level 1 and plus 0 when nothing was entered. They cannot be
-- told from real values, so they become unknown. Numbers outside the valid range do too.
-- item_name is the name when registered, for an item a later catalog drops. See docs/inventory.md.

CREATE TABLE new_weapons (
    uid INTEGER PRIMARY KEY AUTOINCREMENT, weapon_id TEXT NOT NULL, item_name TEXT,
    uncap INTEGER CHECK (uncap BETWEEN 0 AND 5),
    transcendence TEXT CHECK (transcendence IN ('none','started','1','2','3','4','5')),
    level INTEGER CHECK (level >= 1),
    skill_level INTEGER CHECK (skill_level >= 1), skill_sp INTEGER NOT NULL DEFAULT 0 CHECK (skill_sp IN (0,1)),
    plus INTEGER CHECK (plus >= 0), awakening TEXT, awakening_level INTEGER,
    source TEXT NOT NULL CHECK (source IN ('manual','import','v1')), revision INTEGER NOT NULL DEFAULT 1,
    added_at TEXT NOT NULL DEFAULT (datetime('now')), updated_at TEXT NOT NULL DEFAULT (datetime('now')), removed_at TEXT,
    CHECK (NOT (skill_sp = 1 AND skill_level IS NOT NULL)),
    CHECK (transcendence IS NULL OR transcendence = 'none' OR uncap IS 5)
) STRICT;
INSERT INTO new_weapons (uid, weapon_id, uncap, transcendence, skill_level, plus, awakening, awakening_level, source, added_at)
  SELECT uid, weapon_id,
         CASE WHEN typeof(uncap) = 'integer' AND uncap BETWEEN 1 AND 5 THEN uncap WHEN uncap = 6 THEN 5 END,
         CASE WHEN uncap = 6 THEN 'started' END,
         CASE WHEN typeof(skill_level) = 'integer' AND skill_level BETWEEN 2 AND 50 THEN skill_level END,
         CASE WHEN typeof(plus) = 'integer' AND plus BETWEEN 1 AND 999 THEN plus END, awakening,
         CASE WHEN typeof(awakening_level) = 'integer' THEN awakening_level END, 'v1', added_at FROM owned_weapons;
CREATE TABLE new_summons (
    uid INTEGER PRIMARY KEY AUTOINCREMENT, summon_id TEXT NOT NULL, item_name TEXT,
    uncap INTEGER CHECK (uncap BETWEEN 0 AND 5),
    transcendence TEXT CHECK (transcendence IN ('none','started','1','2','3','4','5')),
    level INTEGER CHECK (level >= 1), plus INTEGER CHECK (plus >= 0),
    source TEXT NOT NULL CHECK (source IN ('manual','import','v1')), revision INTEGER NOT NULL DEFAULT 1,
    added_at TEXT NOT NULL DEFAULT (datetime('now')), updated_at TEXT NOT NULL DEFAULT (datetime('now')), removed_at TEXT,
    CHECK (transcendence IS NULL OR transcendence = 'none' OR uncap IS 5)
) STRICT;
INSERT INTO new_summons (uid, summon_id, uncap, transcendence, plus, source, added_at)
  SELECT uid, summon_id,
         CASE WHEN typeof(uncap) = 'integer' AND uncap BETWEEN 1 AND 5 THEN uncap WHEN uncap = 6 THEN 5 END,
         CASE WHEN uncap = 6 THEN 'started' END,
         CASE WHEN typeof(plus) = 'integer' AND plus BETWEEN 1 AND 999 THEN plus END, 'v1', added_at FROM owned_summons;
CREATE TABLE new_characters (
    uid INTEGER PRIMARY KEY AUTOINCREMENT, character_id TEXT NOT NULL, item_name TEXT,
    uncap INTEGER CHECK (uncap BETWEEN 0 AND 5),
    transcendence TEXT CHECK (transcendence IN ('none','started','1','2','3','4','5')),
    level INTEGER CHECK (level >= 1), plus INTEGER CHECK (plus >= 0), awakening TEXT, extras_json TEXT,
    source TEXT NOT NULL CHECK (source IN ('manual','import','v1')), revision INTEGER NOT NULL DEFAULT 1,
    added_at TEXT NOT NULL DEFAULT (datetime('now')), updated_at TEXT NOT NULL DEFAULT (datetime('now')), removed_at TEXT,
    CHECK (transcendence IS NULL OR transcendence = 'none' OR uncap IS 5)
) STRICT;
INSERT INTO new_characters (character_id, uncap, transcendence, plus, awakening, extras_json, source, added_at)
  SELECT character_id,
         CASE WHEN typeof(uncap) = 'integer' AND uncap BETWEEN 1 AND 5 THEN uncap WHEN uncap = 6 THEN 5 END,
         CASE WHEN uncap = 6 THEN 'started' END,
         CASE WHEN typeof(plus) = 'integer' AND plus BETWEEN 1 AND 999 THEN plus END, awakening, extras_json, 'v1', added_at FROM owned_characters ORDER BY added_at, character_id;
-- Carry the uid counters over, or a uid the player once removed could be handed out again.
UPDATE sqlite_sequence SET seq = max(seq, (SELECT seq FROM sqlite_sequence WHERE name = 'owned_weapons')) WHERE name = 'new_weapons';
INSERT INTO sqlite_sequence (name, seq) SELECT 'new_weapons', seq FROM sqlite_sequence WHERE name = 'owned_weapons'
  AND NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'new_weapons');
UPDATE sqlite_sequence SET seq = max(seq, (SELECT seq FROM sqlite_sequence WHERE name = 'owned_summons')) WHERE name = 'new_summons';
INSERT INTO sqlite_sequence (name, seq) SELECT 'new_summons', seq FROM sqlite_sequence WHERE name = 'owned_summons'
  AND NOT EXISTS (SELECT 1 FROM sqlite_sequence WHERE name = 'new_summons');
DROP TABLE owned_weapons; DROP TABLE owned_summons; DROP TABLE owned_characters;
ALTER TABLE new_weapons RENAME TO owned_weapons;
ALTER TABLE new_summons RENAME TO owned_summons;
ALTER TABLE new_characters RENAME TO owned_characters;
CREATE INDEX idx_owned_weapons_item ON owned_weapons(weapon_id);
CREATE INDEX idx_owned_summons_item ON owned_summons(summon_id);
CREATE UNIQUE INDEX idx_owned_characters_active ON owned_characters(character_id) WHERE removed_at IS NULL;
-- Goes up by one with every committed edit, so a generated team can tell that the Inventory changed since.
CREATE TABLE inventory_state (id INTEGER PRIMARY KEY CHECK (id = 1), revision INTEGER NOT NULL) STRICT;
INSERT INTO inventory_state VALUES (1, 0);
