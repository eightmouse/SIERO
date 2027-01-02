# Inventory

The Inventory is the record of what the player owns: characters, weapons and summons, registered by hand. It lives in `user.sqlite`, on this computer only.

It records ownership and what was observed about each copy. It says nothing about whether the team engine supports an item. Generated teams are built from it. Proven teams still use the labelled test inventory.

I tested and accepted it on 22 December 2026, in the review build from `3caec01`. This page is the contract for every part of SIERO that reads or writes it.

## What registering means

SIERO builds teams. It is not an account tracker, so the ordinary Inventory asks for little:

| Kind | The player enters |
| --- | --- |
| Characters | Ownership. Nothing else |
| Weapons, summons | Each physical copy, with optional uncap and transcendence. A weapon’s skill level can also be set or cleared |

Level and plus marks can come from saved observations or screenshot import. In a weapon copy, **Edit** lets the player confirm a skill level or SP, or clear it to **Not specified**.

**Edit skill levels together** previews copies of the same weapon. Confirmed skill levels start unchecked. One save applies the change to the checked copies and preserves each copy’s other fields and selectable skills. If a copy has changed in the meantime, review the current copies and select them again. A refused edit saves nothing.

The selected equipment copy shows its registered progression in the item panel. Generic artwork is labelled, and a neutral plate is used where the picture could imply the wrong elemental variant.

Five things are kept apart:

| | Where |
| --- | --- |
| Confirmed ownership | An active row |
| Confirmed observation | A value whose field is not in `unverified` |
| Unverified value | A value whose field is in `unverified` |
| Unknown | `null` |
| Assumed progression, required upgrades | Not in the Inventory. Never stored or sent |

For recommendations, the engine may evaluate a supported value when a field is unknown. A weapon’s assumed skill level depends on the supported values for that weapon, stage, and configuration. See the team’s progression details for what was used. The Inventory keeps the original observation, including a blank value.

## Fields

Unknown is stored as empty (`NULL`) and sent as `null`. It is never 0, and no field is filled in from another.

| Field | Kinds | Values |
| --- | --- | --- |
| `kind`, `uid` | all | One physical copy. The `uid` is unique within its kind, never changes and is never reused. Sent as text |
| `item_id` | all | The catalog ID. Numbers that only name a picture are refused |
| `item_name` | all | The name when it was registered, for an item a later catalog no longer has |
| `in_catalog` | all | Whether the current catalog has the item. A copy is kept and returned either way |
| `uncap` | all | Unknown, or 0 to 5 filled stars, up to the item's own maximum |
| `transcendence` | all | Unknown, `none`, `started` (stage unknown), or stage 1 to 5 |
| `level` | all | Unknown or a number |
| `skill_level` | weapons | Unknown, a number, or `sp`. SP is its own observed state, not a number |
| `plus` | all | Unknown or a number |
| `awakening`, `awakening_level`, `extras_json` | as in version 1 | Carried over unchanged, unverified and not editable |
| `source` | all | How the row came to be: `manual`, `import`, or `v1` for one from version 1. It never changes and does not say whether a value is confirmed |
| `unverified` | all | The fields among `uncap`, `transcendence`, `level`, `skill_level` and `plus` whose value nobody confirmed for the copy as it is now |
| `revision` | all | Rises with every change to that copy. Sent as text |

- A character has at most one active row. Weapons and summons have one row per physical copy.
- Any started transcendence needs 5 filled stars and an item whose catalog maximum is 6. The catalog counts a finished transcendence as 6; the Inventory never stores 6.
- The database enforces ranges and combinations. The item's own maximum is checked before writing, because the player file cannot see the catalog.
- Level stops at 300, skill level at 50 and plus marks at 999. These limits catch typing mistakes. They are not documented game maximums.
- `uid` and every revision are 64-bit numbers. JavaScript rounds numbers above 2^53, so they cross into the interface and back as decimal text. Only the exact text SIERO sent is accepted.
- A value is kept but becomes unverified when it came from version 1, when it is a level or skill level and the uncap or transcendence changed without sending it, or when it is a transcendence and the uncap changed to 5 without sending it.
- Selected weapon skills change what some weapons do: two Ultima copies with different keys behave differently. The Inventory has never recorded them, and the team engine will need them for those weapons.
- Not recorded, and so unknown rather than "none": observed ATK, selected weapon skills, enhanced abilities, character form, class setup, aura-only summon slots.
- A copy whose item left the catalog can be removed and restored, but not edited, because its maximum is not known.
- An item missing from the Inventory is "not registered". That is not proof it isn't owned.

## Commands

Types and wrappers are in `src/lib/inventory.ts`. All commands run off the main thread.

| Command | Does |
| --- | --- |
| `inventory_catalog()` | Every R, SR and SSR item except upgrade materials, ordered by kind, rarity, element, name and ID |
| `inventory_list()` | Storage state, Inventory revision and every active copy |
| `inventory_add(kind, item_id, expected_copies)` | Registers one copy with everything unknown. Also returns the values of the copy of that item removed last, if any were known, to offer with their `unverified` marks. They are never applied by themselves |
| `inventory_update(kind, uid, revision, changes)` | Saves and confirms the fields in `changes`, also when the value is the same. A field left out keeps its value and its `unverified` mark. `null` means unknown. A stage or `started` needs `uncap: 5` in the same call. Contradictions are refused, never adjusted |
| `inventory_update_weapon_skill_levels(item_id, targets, skill_level)` | Saves or clears the skill level of the selected copies of one weapon in one transaction. Each target supplies its UID and revision. Duplicate, wrong-item, stale and invalid targets leave all copies unchanged. Returns updated rows in the input order |
| `inventory_remove(kind, uid, revision)` | Removes that one copy |
| `inventory_restore(kind, uid)` | Undoes a removal: same `uid`, same values, new revision. Works after a restart |

Each valid copy response also carries `skill_level_policy`. Characters and summons return null. Weapons return one of these native policies for the copy's recorded stage.

| Policy | Manual observation |
| --- | --- |
| `numeric { min, max }` | An integer in the inclusive range |
| `sp` | The documented intrinsic SP marker |
| `unknown { reason }` | Clear the field or leave its observation as recorded. Entering a different value or confirming an unverified value needs a reviewed policy |

The current policy covers reviewed Original Omega, Omega Rebirth and Dark Opus identities and the two documented intrinsic SP cases. The read policy is independent of what the evaluator supports. A manual edit uses the final requested stage and confirmed fields. A batch succeeds only if each selected UID and revision permits its requested observation. Import and legacy migration preserve the observation and its existing provenance rules.

Each weapon in the catalog also carries `modifiers`, for filtering only. It is worked out from the game catalog when the catalog is loaded and stored nowhere:

- `has` lists the groups of the weapon's own skills: `normal`, `omega`, `ex` and `odious`. `can_have` lists groups that only a selectable skill would give.
- `complete` is false when a skill's group is not known. The weapon may then have more groups than listed. An empty `has` means "none" only when `complete` is true.
- The skill icon names Omega, EX and Taboo, also for a skill that could not be read. `normal` is the catalog's fallback too, so it counts only on an icon numbered by element.
- It is not mechanic support. The engine does not use it.

`reason` is a short sentence for the player, without paths or raw database messages.

A write either happens completely or not at all. It returns the new row, or fails with one of these codes:

| Code | Meaning | Extra |
| --- | --- | --- |
| `not_in_catalog` | No such item | |
| `not_registerable` | An N item or an upgrade material | |
| `already_owned` | The character is registered already | |
| `changed` | The copy or the number of copies is not what the caller saw | `rows`: the item's active copies now |
| `invalid` | A value is out of range, contradicts another, or a field name is not known (`changes`) | `field` |
| `not_saved` | This edit failed and nothing changed. It can be tried again | `reason` |
| `storage_unavailable` | The player file cannot be used in this session | `reason` |
| `newer_database` | The player file comes from a newer SIERO | |
| `account_not_taken_over` | An account answer came before the old answers were taken over. Nothing changed | |
| `upgrade_failed` | An account answer, while the file is still at version 3 because its upgrade failed. Copies work, and the next start tries again | `reason` |

`expected_copies` is the number of active copies the caller saw, so a double click adds one copy, not two.

## Account answers

What the player says about their account is in the same file, so every backup holds it: classes and class skills they have or don't have, the sub aura slots, the chosen skills of single weapon copies, and ownership of reviewed class equipment. Why it is built this way is in [Account answers in Inventory backups](account-backup-design.md).

| Command | Does |
| --- | --- |
| `account_read()` | Every answer, and `origin` |
| `account_take_over(record)` | Stores the answers the window kept in local storage before file version 4, or `null` when there were none. Only while `origin` is `empty` |
| `account_set_unlocks(kind, ids, unlocked)` | Says for all `ids` at once: `true` have it, `false` don't have it, `null` not said. `kind` is `class` or `skill` |
| `account_set_class_equipment(id, owned)` | `true` owned, `false` absent, `null` unknown. Takes a reviewed SIERO option ID |
| `account_set_sub_aura_slots(open)` | `true`, `false` or `null` |
| `account_set_weapon_skill(uid, slot, skill)` | The skill in one slot of a registered weapon copy. `null` is not said |

- Each `set` command changes only the answer it names and returns the stored answers. Physical copy UIDs and revisions are unaffected.
- Class equipment ownership is returned outside the legacy `record`, as the optional `class_equipment` map. It is included in Inventory backups. Missing keys are unknown. Neither an unlocked class nor a selected familiar establishes ownership.
- `origin` is `empty` until the old answers were taken over, then `set`, also when there were none. While it is `empty` every answer is refused, because it would lock the old ones out. Copies can be edited.
- `account_take_over` returns `taken` and `left_out`: weapon skills whose copy isn't in the file or is another item there. A second window gets `taken: false` and the stored answers. A class or skill said to be both is stored as not said. A record of a newer version is refused with `invalid` (`version`).
- `record` has the shape of the old local storage object. A weapon's skills also say whether the copy is `removed`. They stay for an undo, and are not sent to the team engine.
- An answer uses the session's routine backup like an edit, but doesn't raise the Inventory revision: no copy changed, and a team's request carries the answers. Taking over uses no routine backup.
- A `temporary` Inventory starts with `set` and no answers.

## Storage states

| State | Meaning |
| --- | --- |
| `ready` | Edits are saved. Also for a healthy version 3 file whose upgrade failed: only the account answers are refused then |
| `temporary` | Qualification mode. Edits work and are gone on close |
| `unavailable` | The file is damaged, locked, read-only or could not be upgraded. Reason given |
| `newer_database` | A newer SIERO upgraded the file |

In the last two states the app still starts, the file is left as it is and is never replaced by an empty one. Copies and owned counts are `null`, not empty or 0. The game catalog is separate: if it cannot be opened the app stops at startup, before the player file is touched.

## Upgrades

**From version 1.** It stored uncap 0, skill level 1 and plus 0 when nothing had been entered. Those values become unknown, because they cannot be told from real ones. So do numbers outside the valid range. Uncap 6 becomes 5 stars with transcendence `started`. Every value kept is `unverified`. Everything else, saved teams and the counters that number new copies included, is carried over.

**From version 2.** Only private review builds wrote it. It gains `unverified`. Those builds marked a whole row as `manual` when one value was edited, so a version 1 row edited there gets `v1` back and all its values unverified. It is recognized by its missing `item_name`.

**From version 3.** It gains the three account tables, empty. No copy changes.

1. A read-only check comes first. A damaged or newer file is not written to.
2. The write lock is taken and the version read again, so only one of several SIERO windows upgrades.
3. A backup is written to `backups/` beside the player file, reopened, checked and compared.
4. The upgrade runs in one transaction. If it is interrupted, the file is as it was. Foreign keys are off during it, because a table that another one refers to can't be rebuilt otherwise, and every reference is checked before the commit.

Upgrade backups (`user-before-v5-…sqlite`) are never deleted by SIERO. Before the first edit of each session it also keeps a routine backup (`user-edit-…sqlite`), the newest five. If that backup fails, the edit is refused with `not_saved` and the next edit tries again.

### Going back to an older SIERO

A player file only goes forward. A SIERO that knows version 4 refuses version 5 with `newer_database` and leaves the file as it is. Version 5 adds class equipment answers and retains existing account answers and copies. Nothing converts a file back.

- **Before an upgrade:** keep the last executable for the old version. My own player file is upgraded only after I approve it, and not by a build I just want to look at.
- **Going back:** close SIERO, keep the current `user.sqlite` with its `-wal` and `-shm` files somewhere else, and put a copy of `user-before-v5-…sqlite` in its place as `user.sqlite`. Everything changed in the Inventory since the upgrade is missing then.
- **Account answers:** the window's second copy in local storage keeps the shape older versions read. It holds the latest answers, not those from the time of the backup. I haven't tested an older SIERO with it.
- **Builds that share a data folder** have to know the same file version. All review builds share one folder, so after a build upgrades the file to version 5, earlier builds require their own version-compatible backup.
- **Future versions** need the same: a checked backup before the upgrade, a refusal by older versions that leaves the file alone, and these steps in the release notes.

**Going back:** close SIERO, move `user.sqlite`, `user.sqlite-wal` and `user.sqlite-shm` aside, and copy the backup in as `user.sqlite`. Edits made since the backup are not in it.

A version 4 review build can reopen its version 4 backup.

## Reading it from the engine

`siero_core::inventory::Store::snapshot()` returns the active copies and the Inventory revision, read together. The revision rises by one with every committed add, update, remove and restore, so a result can tell that the Inventory changed since. That holds within one session. After a backup is put back the number can repeat with other contents, so a team saved to disk needs more than this number to prove which Inventory it used. The module imports neither `composition` nor `engine`.

The team engine reads the snapshot through `composition::runtime`, which checks each copy's identity and keeps its observations apart ([P5 contract](p5-contract.md)). The app does not call it yet, and turning its result into engine input is later work. What both have to respect:

- Decide on `unverified`, not on `source`. An unverified value is not a confirmed one and must not be silently replaced by an assumed maximum.
- Assumed progression needs its own mark in the engine's input. It cannot pass as confirmed. State the level assumed, because some skills depend on it.
- A `uid` is a 64-bit number and the engine's is 32-bit. Convert with a check and withhold the copy if it does not fit.
- Unknown transcendence matters only at 5 stars on an item whose catalog maximum is 6. There it is marked as an open question. A partial stage is withheld, never lowered to 5 stars.
- Withheld (unknown or unsupported), not used (another copy of the same summon represents it) and not shortlisted are three different outcomes.
- A level does not confirm abilities or skills, and everything at maximum does not confirm a reviewed profile.
- Stars, level and skill level can contradict each other, because the level caps are not documented here. Withhold a copy whose confirmed values do. An unverified level or skill level that contradicts a confirmed uncap is ignored instead.
- `in_catalog` means that the item exists, not that it is supported. Check the ID and maximum again in the pack the engine uses.
- `awakening` and `extras_json` are always unverified.

## Screenshot import

An import uses the same add and update rules, as one all-or-nothing edit (`inventory_import`), after the player confirms it. `expected_copies` and `revision` keep an old review from overwriting newer edits. Nothing in the Inventory depends on it. It is in development: [Screenshot import](screenshot-import.md).

## Later: drawbacks of Odious weapons

Not built, decided on 26 December 2026. An Odious weapon can have a drawback that belongs to the single copy. The Inventory has no field for it, so SIERO can only say that it left the drawback out.

- A copy gets a field for its drawback, with "not stated" as a state of its own. Not stated never means that the copy has none.
- The engine then weighs the drawback of that copy against what the weapon gives, by encounter and strategy. That is part of the [equipment evaluation](p5-contract.md).
- Reading it from a screenshot is to be examined first, because the recognizer is frozen and doesn't read it.
- It needs a new version of the player file, which needs my approval of its own.

## Acceptance

- Registering a character or a copy takes one action and asks for no progression.
- Nothing assumed is ever stored, sent or shown as the player's own value.
- One copy's uncap and transcendence can be set, confirmed and returned to "not specified" without touching another copy.
- An unverified mark survives unrelated edits, removal, undo, a restart and an upgrade. Only confirming that field clears it.
- A `uid` or revision of any size reaches the interface and comes back unchanged, also when only a deleted copy had a large one.
- A failed save changes nothing and keeps what was entered. A failed backup prevents the edit.
- An upgrade keeps every copy and leaves the old file usable if it stops halfway.
- Registered items do not change a generated team.

## Checks

- `cargo test -p siero-core inventory` covers storage: upgrades of empty, populated and odd files, large numbers, unverified values, stops at every step, full disk, locked and damaged files, copies, undo and refusals. With `SIERO_PACK` set to a game pack, `cargo test -p siero-core real_catalog -- --ignored` registers every item in it.
- `node scripts/check-inventory.mjs "standalone/review/SIERO Review.exe"` runs a private review build with a populated file: restarts, a kill, a second window, unusable files, and teams built, refused and corrected through the real buttons. It needs Node.js 24. All desktop checks run on a new data folder in the system's folder for temporary files: they pass it in `SIERO_CHECK_DATA`, which only a review build reads, and refuse a build that doesn't know it. So they never open a real Inventory.
- `node scripts/check-account.mjs "standalone/review/SIERO Review.exe"` does the same for the account answers: taking old ones over, two windows, a failed save, a backup put back, and damaged and newer answers.
- `node scripts/check-weapon-skills.mjs "standalone/review/SIERO Review.exe" [folder for pictures] [raids...]` registers Dark Opus weapons without their skills, builds a team with the real engine, reads why the pieces are there, confirms the skills SIERO picked and builds again.

## Account

The ordinary way to a team is a raid, an optional strategy and **Build my team**. SIERO picks the class, its skills and the friend's summon. Nothing has to be set up first.

A class or skill the player hasn't mentioned may be used, and the team then says that its unlock isn't confirmed. The player answers "I have it" or "I don't" right there. The same answers can be given in advance under **Account**, next to the Inventory. "Not said" and "don't have it" are different: only the second keeps SIERO from using something.

The friend's summon is a recommendation for what to pick in the game. It is never shown as owned, or as certain to be in the support list. SIERO only picks summons the game lets friends set as support.

A small Inventory still gives a team. Places SIERO can't fill stay **open**, for the player's own choice. The team says how many copies wait for something from the player, how many SIERO can't evaluate yet, how many an equip limit keeps out, and that its numbers only count the filled places. It never says that no better piece exists.

The game lets some weapon families into a party only once. **Your Inventory** on a team lists every usable copy such a limit keeps out, with the rule and the weapon that is already in the team. That is a rule of the game. It doesn't say that the copy would have made the team better.

Some weapons let the player choose their skills in the game. SIERO asks for them per copy, and only for the slots a copy has at its stars. Without stated stars it asks for all of them, because it then assumes the highest. Until they are chosen, a team can use the weapon with skills SIERO picks. The team marks them, and asks the player to check them. The Inventory names how many such weapons there are and can show only those. An import leads there too.

Transcended characters and summons count at 5★. They are listed apart from assumed progression, because the player has nothing to correct.

The answers are in `user.sqlite`, see [Account answers](#account-answers). [account.svelte.ts](../src/lib/account.svelte.ts) shows them and saves each one. An answer shows at once. If it can't be saved, the saved ones come back and the screen says why.

- `sub_aura_slots` is `null` until the player answers. A team is then built with the slots closed, and says so.
- Skills of a weapon the player removed are kept for an undo and not sent to the engine.
- If the old answers can't be taken over, or a newer SIERO wrote them, no answer can be changed. The Inventory works as usual.
- If the file couldn't be upgraded to version 4, it is the same, and the next start tries again. There is no "Try again" for it.

**The second copy.** Local storage has the same record under `siero.account`, written by [account-record.ts](../src/lib/account-record.ts). It counts only while the player file has no answers: at the first start after the upgrade, and after a backup from before it was put back. A record that would be lost is kept first: under `siero.account.damaged` if it can't be read, under `siero.account.replaced` if a backup says something else or weapon skills were left out. What was left out or damaged is said under Inventory until the player closes the notice.
