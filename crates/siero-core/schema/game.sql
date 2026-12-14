-- SIERO game data pack schema.
-- Single source of truth: the Rust core creates empty packs from this file,
-- and the Python pipeline builds real packs from it.
-- Bump GAME_SCHEMA_VERSION in crates/siero-core/src/db.rs when this changes.

CREATE TABLE IF NOT EXISTS meta (
    key   TEXT PRIMARY KEY,
    value TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS weapons (
    id          TEXT PRIMARY KEY,          -- game ID as listed on gbf.wiki
    name        TEXT NOT NULL,
    series      TEXT,                      -- e.g. "omega", "revenant"; NULL when none
    rarity      TEXT NOT NULL,             -- "N" | "R" | "SR" | "SSR"
    element     TEXT NOT NULL,             -- fire | water | earth | wind | light | dark | any
    weapon_type TEXT NOT NULL,             -- sabre | dagger | spear | axe | staff | gun | melee | bow | harp | katana
    max_uncap   INTEGER NOT NULL DEFAULT 3,
    atk_max     INTEGER,
    hp_max      INTEGER,
    image       TEXT                       -- wiki file name, fetched and cached at runtime
);

CREATE TABLE IF NOT EXISTS weapon_skills (
    weapon_id    TEXT NOT NULL REFERENCES weapons(id),
    slot         INTEGER NOT NULL,         -- 1..3
    unlock_level INTEGER NOT NULL DEFAULT 0,
    name         TEXT NOT NULL,
    icon         TEXT,                     -- skill icon file; encodes the modifier family
    description  TEXT,
    PRIMARY KEY (weapon_id, slot, unlock_level)
);

CREATE TABLE IF NOT EXISTS summons (
    id        TEXT PRIMARY KEY,
    name      TEXT NOT NULL,
    series    TEXT,
    rarity    TEXT NOT NULL,
    element   TEXT NOT NULL,
    max_uncap INTEGER NOT NULL DEFAULT 3,
    atk_max   INTEGER,
    hp_max    INTEGER,
    aura      TEXT,                        -- main aura at highest uncap, raw text
    sub_aura  TEXT,
    image     TEXT
);

CREATE TABLE IF NOT EXISTS characters (
    id        TEXT PRIMARY KEY,
    name      TEXT NOT NULL,
    title     TEXT,
    rarity    TEXT NOT NULL,
    element   TEXT NOT NULL,
    style     TEXT,                        -- attack | defense | heal | balanced | special
    race      TEXT,
    specialty TEXT,                        -- weapon proficiencies, comma separated
    max_uncap INTEGER NOT NULL DEFAULT 4,
    image     TEXT
);

-- Everything that changes a number. Filled by the annotation layer.
CREATE TABLE IF NOT EXISTS effects (
    id             INTEGER PRIMARY KEY,
    source_kind    TEXT NOT NULL,          -- weapon_skill | character_skill | support_skill | summon_aura | class | buff
    source_id      TEXT NOT NULL,
    stat           TEXT NOT NULL,          -- see Stat in model.rs
    modifier_group TEXT NOT NULL,          -- see ModifierGroup in model.rs
    value_json     TEXT NOT NULL,          -- values by skill level or uncap stage
    condition      TEXT,                   -- e.g. "hp_below:0.5"
    duration       INTEGER,                -- turns; NULL = permanent
    stack_group    TEXT,                   -- same group overwrites instead of stacking
    cap            REAL,
    certainty      TEXT NOT NULL DEFAULT 'documented', -- documented | estimated | untested
    note           TEXT
);

CREATE INDEX IF NOT EXISTS idx_weapons_element ON weapons(element);
CREATE INDEX IF NOT EXISTS idx_summons_element ON summons(element);
CREATE INDEX IF NOT EXISTS idx_characters_element ON characters(element);
CREATE INDEX IF NOT EXISTS idx_effects_source ON effects(source_kind, source_id);
