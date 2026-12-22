-- SIERO user database, migration 3.
-- `unverified` names the fields whose value nobody confirmed for the copy as it is now, separated
-- by commas. See docs/inventory.md.
-- Here those are the values from version 1. A build that wrote version 2 marked a whole row as
-- 'manual' when one value was edited. Only version 1 rows have no item_name, which tells them apart.

ALTER TABLE owned_weapons ADD COLUMN unverified TEXT NOT NULL DEFAULT '';
ALTER TABLE owned_summons ADD COLUMN unverified TEXT NOT NULL DEFAULT '';
ALTER TABLE owned_characters ADD COLUMN unverified TEXT NOT NULL DEFAULT '';
UPDATE owned_weapons SET source = 'v1', unverified = rtrim(iif(uncap IS NULL, '', 'uncap,') || iif(transcendence IS NULL, '', 'transcendence,')
  || iif(level IS NULL, '', 'level,') || iif(skill_level IS NULL AND skill_sp = 0, '', 'skill_level,') || iif(plus IS NULL, '', 'plus,'), ',') WHERE item_name IS NULL;
UPDATE owned_summons SET source = 'v1', unverified = rtrim(iif(uncap IS NULL, '', 'uncap,') || iif(transcendence IS NULL, '', 'transcendence,')
  || iif(level IS NULL, '', 'level,') || iif(plus IS NULL, '', 'plus,'), ',') WHERE item_name IS NULL;
UPDATE owned_characters SET source = 'v1', unverified = rtrim(iif(uncap IS NULL, '', 'uncap,') || iif(transcendence IS NULL, '', 'transcendence,')
  || iif(level IS NULL, '', 'level,') || iif(plus IS NULL, '', 'plus,'), ',') WHERE item_name IS NULL;
