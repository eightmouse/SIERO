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

-- Skills chosen by the player: Ultima gauph keys, Opus pendulums and chains,
-- Draconic and other selectable skills. One row per option (and per upgrade).
CREATE TABLE IF NOT EXISTS weapon_skill_options (
    weapon_id    TEXT NOT NULL REFERENCES weapons(id),
    ix           INTEGER NOT NULL,         -- skill slot, 1..3
    key          TEXT NOT NULL,            -- "a1".."a14" as on the wiki
    upgrade      INTEGER NOT NULL DEFAULT 0,
    unlock_level INTEGER NOT NULL DEFAULT 0,
    name         TEXT NOT NULL,
    icon         TEXT,
    description  TEXT,
    PRIMARY KEY (weapon_id, ix, key, upgrade)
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

-- Since version 9. ATK and HP of SSR weapons and summons at each uncap. 0 is level 1, and 3 to 6 are
-- the maximum at that many stars (6: transcended). NULL: not published there. An uncap without a row
-- has no known values. The row at max_uncap equals atk_max and hp_max of the item.
CREATE TABLE IF NOT EXISTS equipment_stats (
    kind  TEXT NOT NULL CHECK (kind IN ('weapon', 'summon')),
    id    TEXT NOT NULL,
    uncap INTEGER NOT NULL CHECK (uncap IN (0, 3, 4, 5, 6)),
    atk   INTEGER,
    hp    INTEGER,
    PRIMARY KEY (kind, id, uncap),
    CHECK ((atk IS NULL) = (hp IS NULL))
);

-- Since version 9. Aura texts of SSR summons at each uncap, with the same uncaps as above. No row: not
-- known there, which doesn't mean that there is none. The numbers read from a text are effects of
-- source_kind 'summon_aura_uncap' and source_id 'id:role:uncap'.
CREATE TABLE IF NOT EXISTS summon_auras (
    id    TEXT NOT NULL,
    uncap INTEGER NOT NULL CHECK (uncap IN (0, 3, 4, 5, 6)),
    role  TEXT NOT NULL CHECK (role IN ('main', 'sub')),
    text  TEXT NOT NULL,
    PRIMARY KEY (id, uncap, role)
);

CREATE TABLE IF NOT EXISTS characters (
    id           TEXT PRIMARY KEY,
    name         TEXT NOT NULL,
    title        TEXT,
    rarity       TEXT NOT NULL,
    element      TEXT NOT NULL,
    style        TEXT,                     -- attack | defense | heal | balanced | special
    race         TEXT,
    specialty    TEXT,                     -- weapon proficiencies, comma separated
    max_uncap    INTEGER NOT NULL DEFAULT 4,
    image        TEXT,
    atk_max      INTEGER,                  -- at the highest uncap
    hp_max       INTEGER,
    base_da      REAL,                     -- base double attack rate, %
    base_ta      REAL,                     -- base triple attack rate, %
    release_date TEXT
);

-- Skills, support skills (passives) and charge attacks, as the wiki words them.
CREATE TABLE IF NOT EXISTS character_skills (
    character_id TEXT NOT NULL REFERENCES characters(id),
    kind         TEXT NOT NULL,            -- skill | support | ougi
    ix           INTEGER NOT NULL,
    variant      TEXT NOT NULL DEFAULT '', -- upgrade or alternative form, '' for the base
    name         TEXT NOT NULL,
    description  TEXT,
    cooldown     TEXT,
    duration     TEXT,
    icon         TEXT,
    obtain       TEXT,                     -- level or uncap that unlocks it
    PRIMARY KEY (character_id, kind, ix, variant)
);

-- Abilities outside the base set (docs/ability-variants.md). Nothing here is evaluated or granted.
CREATE TABLE IF NOT EXISTS character_forms (
    character_id  TEXT NOT NULL REFERENCES characters(id),
    style_id      INTEGER NOT NULL,        -- 1 is the default style
    style_name    TEXT,
    page          TEXT NOT NULL,
    unlock_text   TEXT,
    source_sha256 TEXT NOT NULL,
    PRIMARY KEY (character_id, style_id)
);

CREATE TABLE IF NOT EXISTS character_ability_variants (
    ability_id          TEXT PRIMARY KEY,
    character_id        TEXT NOT NULL REFERENCES characters(id),
    style_id            INTEGER,           -- NULL when the source doesn't say
    track               TEXT NOT NULL,     -- skill | innate | mastery | transcended_mastery | domain | radiance | charge_attack
    slot                INTEGER,
    set_id              TEXT NOT NULL,     -- '' | a | b
    variant             INTEGER,
    source_label        TEXT,
    name                TEXT NOT NULL,
    description         TEXT,
    source_description  TEXT,
    cooldown            TEXT,
    duration            TEXT,
    icon                TEXT,
    obtain              TEXT,
    selection           TEXT NOT NULL,     -- in_battle | before_battle | not_established
    replaces_state      TEXT NOT NULL,     -- known_slot | none | not_established
    replaces            TEXT,
    requires            TEXT NOT NULL,
    inventory_records   INTEGER NOT NULL,  -- whether Inventory can record what `requires` names
    exclusive_group     TEXT,              -- members of one group never apply together
    condition_state     TEXT NOT NULL,     -- stated | reviewed | not_established
    condition_text      TEXT,
    condition_source    TEXT,
    effects_state       TEXT NOT NULL,     -- not_read | read | read_none
    in_character_skills INTEGER NOT NULL,  -- still also stored there for current readers
    source_kind         TEXT NOT NULL,     -- cargo | page
    source_ref          TEXT NOT NULL,
    source_sha256       TEXT NOT NULL
);

-- Whether the stored abilities account for every one the character's page names.
CREATE TABLE IF NOT EXISTS character_ability_lists (
    character_id      TEXT NOT NULL REFERENCES characters(id),
    style_id          INTEGER NOT NULL,
    accounts_for_page INTEGER NOT NULL,
    missing           TEXT,
    PRIMARY KEY (character_id, style_id)
);

-- Effects of each style of a character that has more than one. `effects` holds the default style only.
CREATE TABLE IF NOT EXISTS character_form_effects (
    id             INTEGER PRIMARY KEY,
    character_id   TEXT NOT NULL REFERENCES characters(id),
    style_id       INTEGER NOT NULL,
    kind           TEXT NOT NULL,
    ix             INTEGER NOT NULL,
    stat           TEXT NOT NULL,
    modifier_group TEXT NOT NULL,
    value_json     TEXT NOT NULL,
    condition      TEXT,
    duration       INTEGER,
    certainty      TEXT NOT NULL,
    note           TEXT
);

-- Which style a recorded team names, for characters that have more than one.
CREATE TABLE IF NOT EXISTS reference_team_forms (
    team_id      INTEGER NOT NULL,
    place        TEXT NOT NULL,            -- character:<slot> or swap:<swap>:<pick>
    character_id TEXT NOT NULL,
    written_name TEXT,
    style_id     INTEGER,                  -- NULL when the name doesn't show it
    state        TEXT NOT NULL,            -- style_named | default_page_named | not_established
    PRIMARY KEY (team_id, place)
);

CREATE TABLE IF NOT EXISTS classes (
    id          TEXT PRIMARY KEY,
    name        TEXT NOT NULL,
    family      TEXT,
    row         TEXT,                      -- I .. V, EX, Origin
    style       TEXT,
    weapons     TEXT,                      -- proficiencies, comma separated
    description TEXT
);

CREATE TABLE IF NOT EXISTS class_skills (
    class_id    TEXT,
    class_name  TEXT,
    ix          INTEGER NOT NULL,
    name        TEXT NOT NULL,
    description TEXT,
    cooldown    TEXT,
    duration    TEXT,
    icon        TEXT,
    is_sub      INTEGER NOT NULL DEFAULT 0, -- usable as a sub-skill on other classes
    is_ex       INTEGER NOT NULL DEFAULT 0
);

-- Raids from the Impossible tier upward, newest included.
CREATE TABLE IF NOT EXISTS raids (
    id         TEXT PRIMARY KEY,           -- slug, e.g. "tiamat-omega-impossible"
    name       TEXT NOT NULL,
    category   TEXT NOT NULL,              -- "Omega", "Omega II", "Six-Dragon", ...
    sort_order INTEGER NOT NULL,
    level      INTEGER,
    element    TEXT,                       -- main boss element, "any" when mixed
    hp         INTEGER,                    -- main boss HP
    image      TEXT,                       -- raid thumbnail file on the wiki
    page       TEXT                        -- wiki page
);

-- Hosting, joining and blue-chest details for each raid (from its wiki template).
CREATE TABLE IF NOT EXISTS raid_info (
    raid_id      TEXT PRIMARY KEY REFERENCES raids(id),
    host_cost    TEXT,      -- "30 AP, 3× Green Dragon Eye"
    join_cost    TEXT,      -- "Rank 101+, 3 EP"
    unlock       TEXT,
    players      INTEGER,
    blue_pct     TEXT,      -- contribution share for the blue chest, e.g. "18.5%"
    blue_honors  INTEGER,   -- honors that share works out to
    boss_def     INTEGER    -- the main boss's DEF (10 is the common base)
);

-- Where each item comes from, as a short list of sources for tooltips.
CREATE TABLE IF NOT EXISTS sources (
    kind    TEXT NOT NULL,   -- weapon | summon | character
    id      TEXT NOT NULL,
    obtain  TEXT NOT NULL,
    PRIMARY KEY (kind, id)
);

-- What each raid's bosses do to the party (see pipeline raid_threats.py).
CREATE TABLE IF NOT EXISTS raid_threats (
    raid_id  TEXT PRIMARY KEY REFERENCES raids(id),
    debuff   REAL NOT NULL,   -- debuffs inflicted on the party (incapacitating x2, party-wide x1.5)
    dispel   REAL NOT NULL,   -- buffs removed ("all" = 3)
    burst    REAL NOT NULL,   -- heavy multi-hit or party-wide attacks
    wipe     INTEGER NOT NULL,-- scripted fixed-damage nuke
    debuffs  TEXT             -- JSON list of the debuffs seen
);

CREATE TABLE IF NOT EXISTS raid_enemies (
    raid_id  TEXT NOT NULL REFERENCES raids(id),
    ix       INTEGER NOT NULL,
    name     TEXT NOT NULL,
    level    INTEGER,
    element  TEXT,
    hp       INTEGER,
    charge   INTEGER,                      -- charge diamonds
    specials TEXT,                         -- special attacks, plain text
    notes    TEXT,                         -- triggers and mechanics, plain text
    PRIMARY KEY (raid_id, ix)
);

-- Community teams from the wiki's raid grid pages, to check the engine against.
CREATE TABLE IF NOT EXISTS reference_teams (
    id             INTEGER PRIMARY KEY,
    raid_id        TEXT NOT NULL REFERENCES raids(id),
    style          TEXT,                   -- grid family: "Colossus", "Agni", ...
    setup          TEXT,                   -- "fa" full auto, "blue" speed, ...
    title          TEXT,
    clear_time     TEXT,
    element        TEXT,
    class          TEXT,
    mc_skills      TEXT,                   -- JSON list
    characters     TEXT,                   -- JSON list of {name, id}
    weapons        TEXT,                   -- JSON list of {name, id, uncap, main}
    main_summon    TEXT,                   -- JSON {name, id}
    support_summon TEXT,
    subs           TEXT,                   -- JSON list of {name, id}
    weapon_keys    TEXT,                   -- JSON {"opus": [...], "ultima": [...], ...} as the wiki writes them
    setup_tags     TEXT,                   -- JSON list from {{Setup|...}}: fa, noca, blue, hideca, guard, caoff, refresh, manual...
    swaps          TEXT,                   -- JSON list of {slot, picks: [{name, id}], role}: the team's listed alternatives
    comments       TEXT,                   -- the team's notes, plain text (why picks were made, how to play it)
    rotation       TEXT                    -- the input order, one line per action, turns separated by "--"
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
CREATE INDEX IF NOT EXISTS idx_character_skills ON character_skills(character_id);
CREATE INDEX IF NOT EXISTS idx_raids_category ON raids(category, sort_order);

-- What each character (or class skill) can do in a fight: dispel, cleanse, cover,
-- DEF down, team ATK... Built from effects and skill text. owner is a character id,
-- or a class skill's name (lower case) for owner_kind 'class_skill'.
CREATE TABLE IF NOT EXISTS character_abilities (
    owner      TEXT NOT NULL,
    owner_kind TEXT NOT NULL,            -- character | class_skill
    ability    TEXT NOT NULL,
    scope      TEXT NOT NULL,            -- team | self | foe
    source     TEXT,                     -- which skill, and its effect name
    strength   REAL                      -- for counted abilities (number of distinct debuffs)
);

-- What a raid asks of a team, learned from its wiki teams: abilities most of them
-- bring, clearly more often than teams do elsewhere. kind: "speed" (burst setups) or
-- "steady" (full auto and the rest), since a burst can skip mechanics.
CREATE TABLE IF NOT EXISTS raid_requirements (
    raid_id  TEXT NOT NULL,
    kind     TEXT NOT NULL,
    ability  TEXT NOT NULL,
    scope    TEXT NOT NULL,
    share    REAL NOT NULL,   -- share of the raid's teams that bring it
    lift     REAL NOT NULL,   -- how many times more often than teams in general
    teams    INTEGER NOT NULL -- how many teams that share is out of
);

-- Who replaces whom, from the wiki's teams: a slot's listed alternatives, and
-- near-identical teams for the same raid that differ by one character.
CREATE TABLE IF NOT EXISTS character_swaps (
    character   TEXT NOT NULL,
    replacement TEXT NOT NULL,
    from_lists  INTEGER NOT NULL,  -- times listed as each other's alternatives
    from_teams  INTEGER NOT NULL,  -- times two teams differed only by this pair
    raids       INTEGER NOT NULL   -- in how many raids the pair was seen
);

-- What players wrote about each character on the wiki's Strategy and Ratings pages.
-- Ratings are opinions (a single skill, passive or the character's weapon can inflate
-- them): a weak hint only. Roles, reasons and synergies are what the engine learns from.
CREATE TABLE IF NOT EXISTS character_strategy (
    character_id TEXT PRIMARY KEY,
    roles        TEXT,     -- JSON list from "Role: Attacker/Debuffer/Support"
    reasons      TEXT,     -- the ratings page's reasons, one per line
    ratings      TEXT,     -- JSON {gw_rating, gw_rating_grind, gw_rating_fa, gw_rating_hl, kg_...}
    overview     TEXT,
    how_to_play  TEXT,
    priorities   TEXT,
    synergy      TEXT,     -- JSON {classes: [...], characters: [...], weapons: [...], summons: [...]}
    stub         INTEGER   -- 1 when the wiki marks the strategy page as incomplete
);

-- What job each character does, read from their kit: roles (attacker, support,
-- healer, defender, debuffer), the damage-style mix for attackers (normal attack,
-- charge attack, skill), the raw scores and the kit lines behind them, and the
-- passives that keep working from the back row.
CREATE TABLE IF NOT EXISTS character_roles (
    character_id TEXT PRIMARY KEY,
    roles        TEXT,   -- JSON list
    dps_mix      TEXT,   -- JSON {na, ca, skill}: shares of the damage-style scores
    scores       TEXT,   -- JSON {support, healer, defender, debuffer, dps_na, dps_ca, dps_skill}
    why          TEXT,   -- JSON {role: [kit lines]}
    backline     TEXT,   -- JSON list of passives that work as a sub ally
    strength     TEXT    -- JSON, same keys as scores: each weighted by size (next to a typical
                         -- effect) and uptime, to rank characters within a role
);
