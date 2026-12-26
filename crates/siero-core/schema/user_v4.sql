-- SIERO user database, migration 4.
-- What the player said about their account, so that every backup of this file holds it too.
-- Not said is a missing row or NULL, never "don't have it". See docs/inventory.md.

CREATE TABLE account_unlocks (
    kind TEXT NOT NULL CHECK (kind IN ('class','skill')), id TEXT NOT NULL CHECK (id <> ''),
    unlocked INTEGER NOT NULL CHECK (unlocked IN (0,1)), PRIMARY KEY (kind, id)
) STRICT;
-- A removed copy keeps its row in owned_weapons, so undoing the removal finds its skills again.
CREATE TABLE account_weapon_skills (
    uid INTEGER NOT NULL REFERENCES owned_weapons(uid), slot INTEGER NOT NULL CHECK (slot >= 0),
    skill TEXT NOT NULL CHECK (skill <> ''), PRIMARY KEY (uid, slot)
) STRICT;
-- origin is 'empty' until the answers from before version 4 were taken over, also if there were none.
CREATE TABLE account_state (
    id INTEGER PRIMARY KEY CHECK (id = 1), sub_aura_slots INTEGER CHECK (sub_aura_slots IN (0,1)),
    origin TEXT NOT NULL CHECK (origin IN ('empty','set'))
) STRICT;
INSERT INTO account_state VALUES (1, NULL, 'empty');
