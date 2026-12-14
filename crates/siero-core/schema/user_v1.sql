-- SIERO user database, migration 1.
-- Holds only what the player owns and builds. Item IDs match the game data pack.

CREATE TABLE owned_weapons (
    uid             INTEGER PRIMARY KEY AUTOINCREMENT, -- players can own duplicates
    weapon_id       TEXT NOT NULL,
    uncap           INTEGER NOT NULL DEFAULT 0,
    skill_level     INTEGER NOT NULL DEFAULT 1,
    plus            INTEGER NOT NULL DEFAULT 0,
    awakening       TEXT,
    awakening_level INTEGER,
    added_at        TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE owned_summons (
    uid       INTEGER PRIMARY KEY AUTOINCREMENT,
    summon_id TEXT NOT NULL,
    uncap     INTEGER NOT NULL DEFAULT 0,
    plus      INTEGER NOT NULL DEFAULT 0,
    added_at  TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE owned_characters (
    character_id TEXT PRIMARY KEY,         -- characters are unique per crew
    uncap        INTEGER NOT NULL DEFAULT 0,
    awakening    TEXT,
    plus         INTEGER NOT NULL DEFAULT 0,
    extras_json  TEXT,                     -- rings, earrings, perpetuity ring, etc.
    added_at     TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE TABLE saved_teams (
    id           INTEGER PRIMARY KEY AUTOINCREMENT,
    name         TEXT NOT NULL,
    encounter_id TEXT,
    objective    TEXT,
    team_json    TEXT NOT NULL,
    created_at   TEXT NOT NULL DEFAULT (datetime('now')),
    updated_at   TEXT NOT NULL DEFAULT (datetime('now'))
);

CREATE INDEX idx_owned_weapons_item ON owned_weapons(weapon_id);
CREATE INDEX idx_owned_summons_item ON owned_summons(summon_id);
