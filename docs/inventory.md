# Inventory

The Inventory is the record of what the player owns: characters, weapons and summons, registered by hand. It lives in `user.sqlite`, on this computer only.

It records ownership and what the player confirmed about each copy. It says nothing about whether the team engine supports an item, and registered items do not affect generated or proven teams yet: those still use the labelled test inventory.

## Fields

Unknown is stored as empty (`NULL`) and sent as `null`. It is never 0, and no field is filled in from another.

| Field | Kinds | Values |
| --- | --- | --- |
| `kind`, `uid` | all | One physical copy. The `uid` is unique within its kind, never changes and is never reused |
| `item_id` | all | The catalog ID. Numbers that only name a picture are refused |
| `item_name` | all | The name when it was registered, for an item a later catalog no longer has |
| `in_catalog` | all | Whether the current catalog has the item. A copy is kept and returned either way |
| `uncap` | all | Unknown, or 0 to 5 filled stars, up to the item's own maximum |
| `transcendence` | all | Unknown, `none`, `started` (stage unknown), or stage 1 to 5 |
| `level` | all | Unknown or a number |
| `skill_level` | weapons | Unknown, a number, or `sp`. SP is its own observed state, not a number |
| `plus` | all | Unknown or a number |
| `awakening`, `awakening_level`, `extras_json` | as in version 1 | Carried over unchanged, unverified and not editable |
| `source` | all | How the row came to be: `manual`, `import`, or `v1` for a value from before unknown could be stored. An edit makes it `manual`, because saving confirms every value in the row. The editor therefore shows all of them before saving |
| `revision` | all | Rises with every change to that copy |

- A character has at most one active row. Weapons and summons have one row per physical copy.
- Any started transcendence needs 5 filled stars and an item whose catalog maximum is 6. The catalog counts a finished transcendence as 6; the Inventory never stores 6.
- The database enforces ranges and combinations. The item's own maximum is checked before writing, because the player file cannot see the catalog.
- Level stops at 300, skill level at 50 and plus marks at 999. These limits catch typing mistakes. They are not documented game maximums.
- Not recorded, and so unknown rather than "none": observed ATK, selected weapon skills, enhanced abilities, character form, class setup, aura-only summon slots.
- A copy whose item left the catalog can be removed and restored, but not edited, because its maximum is not known.
- An item missing from the Inventory is "not registered". That is not proof it isn't owned.

## Commands

Types and wrappers are in `src/lib/inventory.ts`. All commands run off the main thread.

| Command | Does |
| --- | --- |
| `inventory_catalog()` | Every R, SR and SSR item except upgrade materials, ordered by kind, rarity, element, name and ID |
| `inventory_list()` | Storage state, Inventory revision and every active copy |
| `inventory_add(kind, item_id, expected_copies)` | Registers one copy with everything unknown. Also returns the values of the copy of that item removed last, if any were known, to offer. They are never applied by themselves |
| `inventory_update(kind, uid, revision, progression)` | Replaces the copy's progression. Every field must be sent; `null` means unknown |
| `inventory_remove(kind, uid, revision)` | Removes that one copy |
| `inventory_restore(kind, uid)` | Undoes a removal: same `uid`, same values, new revision. Works after a restart |

`reason` is a short sentence for the player, without paths or raw database messages.

A write either happens completely or not at all. It returns the new row, or fails with one of these codes:

| Code | Meaning | Extra |
| --- | --- | --- |
| `not_in_catalog` | No such item | |
| `not_registerable` | An N item or an upgrade material | |
| `already_owned` | The character is registered already | |
| `changed` | The copy or the number of copies is not what the caller saw | `rows`: the item's active copies now |
| `invalid` | A value is out of range or contradicts another | `field` |
| `not_saved` | This edit failed and nothing changed. It can be tried again | `reason` |
| `storage_unavailable` | The player file cannot be used in this session | `reason` |
| `newer_database` | The player file comes from a newer SIERO | |

`expected_copies` is the number of active copies the caller saw, so a double click adds one copy, not two.

## Storage states

| State | Meaning |
| --- | --- |
| `ready` | Edits are saved |
| `temporary` | Qualification mode. Edits work and are gone on close |
| `unavailable` | The file is damaged, locked, read-only or could not be upgraded. Reason given |
| `newer_database` | A newer SIERO upgraded the file |

In the last two states the app still starts, the file is left as it is and is never replaced by an empty one. Copies and owned counts are `null`, not empty or 0. The game catalog is separate: if it cannot be opened the app stops at startup, before the player file is touched.

## Upgrade from version 1

Version 1 stored uncap 0, skill level 1 and plus 0 when nothing had been entered. Those values become unknown, because they cannot be told from real ones. So do numbers outside the valid range. Uncap 6 becomes 5 stars with transcendence `started`. Everything else, saved teams included, is carried over. A `uid` too large to reach the interface exactly (above 2^53 - 1) stops the upgrade with that reason.

1. A read-only check comes first. A damaged or newer file is not written to.
2. The write lock is taken and the version read again, so only one of several SIERO windows upgrades.
3. A backup is written to `backups/` beside the player file, reopened, checked and compared.
4. The upgrade runs in one transaction. If it is interrupted, the file is still version 1.

Upgrade backups (`user-before-v2-…sqlite`) are never deleted by SIERO. Before the first edit of each session it also keeps a routine backup (`user-edit-…sqlite`), the newest three. If that backup fails, the edit is refused with `not_saved` and the next edit tries again.

**Going back:** close SIERO, move `user.sqlite`, `user.sqlite-wal` and `user.sqlite-shm` aside, and copy the backup in as `user.sqlite`. Edits made since the backup are not in it.

SIERO 0.4.0 can still open an upgraded file. Its counts include removed copies.

## Reading it from the engine

`siero_core::inventory::Store::snapshot()` returns the active copies and the Inventory revision, read together. The revision rises by one with every committed add, update, remove and restore, so a result can tell that the Inventory changed since. That holds within one session. After a backup is put back the number can repeat with other contents, so a team saved to disk needs more than this number to prove which Inventory it used. The module imports neither `composition` nor `engine`.

The adapter that turns a snapshot into engine input belongs to the team engine and does not exist yet. What it has to respect:

- A `uid` is a 64-bit number and the engine's is 32-bit. Convert with a check and withhold the copy if it does not fit.
- Unknown transcendence matters only at 5 stars on an item whose catalog maximum is 6. A partial stage is withheld, never lowered to 5 stars.
- Withheld (unknown or unsupported), not used (another copy of the same summon represents it) and not shortlisted are three different outcomes.
- A level does not confirm abilities or skills, and everything at maximum does not confirm a reviewed profile.
- Stars, level and skill level can contradict each other, because the level caps are not documented here. Withhold such a copy.
- `in_catalog` means that the item exists, not that it is supported. Check the ID and maximum again in the pack the engine uses.
- `awakening` and `extras_json` are unverified. A row with source `v1` was not confirmed by the player in the Inventory.

## Screenshot import later

An import will use the same add and update rules, as one batch, after the player confirms it. `expected_copies` and `revision` keep an old review from overwriting newer edits. Nothing in the Inventory depends on it.

## Checks

- `cargo test -p siero-core inventory` covers storage: upgrades of empty, populated and odd files, stops at every step, full disk, locked and damaged files, copies, undo and refusals. With `SIERO_PACK` set to a game pack, `cargo test -p siero-core real_catalog -- --ignored` registers every item in it.
- `node scripts/check-inventory.mjs "standalone/review/SIERO Review.exe"` runs a private review build with a populated file: restarts, a kill, a second window, unusable files and an unchanged generated team. It needs Node.js 24 and uses the review build's own data folder.
