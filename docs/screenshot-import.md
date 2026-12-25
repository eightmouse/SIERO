# Screenshot import

Registers owned characters, weapons and summons from screenshots of the game's lists. It works offline, and nothing is registered before the player confirms it with the Save button. The Inventory's own rules are in [Inventory](inventory.md).

**Status:** in development on `engineering/screenshot-import`. The recognizer is not qualified yet, so no accuracy is promised and the import is in no released build.

## What the player does

1. Drops screenshots on the window, or chooses files. Several at once are fine.
2. Answers what SIERO isn't sure about: picks the item, searches the catalog, or skips. Recognized items are already selected. The player can look at each, change it or leave it out, but doesn't have to.
3. Answers how many copies they own, only where the screenshots can't tell.
4. Presses one button. It confirms everything selected. All of it is saved together, or nothing is.

Level and skill level are never asked for. What was read is shown and saved with the item. The rest stays "Not specified".

## Parts

| Part | Where | Does |
| --- | --- | --- |
| Recognizer | A helper program in `recognizer/` beside the executable | Reads one picture. Knows nothing about the Inventory |
| Reading | `src-tauri/src/import.rs` | Starts and stops the helper, passes pictures and answers |
| Overlap | `src/lib/import-overlap.ts` | Finds screenshots that continue each other. Pure, no interface |
| Plan | `src/lib/import-plan.ts` | Turns confirmed sightings into copies to add or complete. Pure, no interface |
| Screen | `src/lib/components/inventory/` | Everything the player sees |
| Saving | `crates/siero-core/src/inventory/import.rs` | One all-or-nothing edit |

The helper is the frozen recognizer as it is, with its own Python runtime and its own copy of the catalog it was built with. Only a small program that passes pictures in and results out is added. It has no network code, starts with the first picture and ends when the import is closed or SIERO ends. If it is missing, `import_available` says so and the Inventory works as usual.

Pictures go to the helper through memory. SIERO writes no copy of them, except the cut-outs in [Corrections](#corrections).

## Commands

| Command | Does |
| --- | --- |
| `import_available()` | Whether this build has the recognizer |
| `import_read(picture)` | Reads one picture, sent as raw bytes: PNG, JPEG or WebP, up to 32 MB. Pictures are read one after the other |
| `import_fields(raw, item_id)` | Checks what was read on a cell again, for the item the player picked |
| `import_feedback(item)` | Keeps one item the player identified, see [Corrections](#corrections) |
| `import_close()` | Ends the helper at once and frees its memory. A picture being read fails with `failed` |
| `inventory_import(entries)` | Saves everything selected |

`import_read` returns `outcome`, `item_width` and `cells`. Outcomes: `list`, `levels_incomplete`, `too_small`, `no_items`, `unsupported_screen`.

| Cell field | Meaning |
| --- | --- |
| `x`, `y`, `width`, `height` | Where the item is in the picture, in its own pixels, so the screen can show that part. A picture with an EXIF rotation is turned first, as browsers do by default |
| `match` | `matched` (one item, selected from the start) or `review` (nothing may be preselected) |
| `candidates` | Items to offer, best first: `kind`, `item_id`. Can be empty |
| `fields` | What was read, for a matched cell. Otherwise `null` until the player picks an item |
| `raw` | Opaque. Goes back unchanged in `import_fields` |
| `context` | Opaque. Goes back unchanged in `import_feedback` |

`fields` has `changes`, ready to be saved, and `states` for `uncap`, `level` and `skill`: `read`, `unread`, `conflict`, `partial` (transcended, stage unknown), `none_shown`, `not_applicable`. A field that isn't `read` or `partial` is not in `changes`.

Errors are `not_available`, `not_a_picture`, `too_large` and `failed`. After `failed` the next picture starts a new helper.

## How many copies

A list shows every physical copy once. So two equal items in **one** picture are two copies. Equal items in **different** pictures can be one copy seen twice.

Scrolling shifts a list by whole rows, so `src/lib/import-overlap.ts` looks for the shift at which one picture continues another. In the shared rows, both have to show the same items in the same places, without contradicting values, and at least two different items. Exactly one shift may fit. The two pictures then count as one, and an item in the shared rows is one copy. Pictures can also be joined through others between them. If anything contradicts a joined list, its pictures stay apart. A mistake here can only count too few copies, never too many.

For each item, `r` copies are registered and `most` is the largest number in one picture, or in one joined list:

| Case | What happens |
| --- | --- |
| Character | Never asked. Added when not registered |
| In pictures that aren't clearly joined, but no more items in all than `r` | Counts as already registered. Not asked |
| All in one picture or joined list | The larger of `r` and `most`. Not asked, because the registered copies can be among those shown. The player can say they own more |
| `most` is larger than `r`, and the registered copies can't all be among those shown, going by their values | The player enters how many they own. Values that nobody registered or confirmed contradict nothing |
| Anything else in pictures that aren't clearly joined | The player enters how many they own in total. Nothing is filled in beforehand |

The number can be anything from `least`, the larger of `r` and `most`, up. Copies are only ever added here, never removed. The same file dropped twice is read once.

Values go to a copy only when it is clear which copy they belong to:

- None registered, and exactly one picture shows every copy: each gets the values from that picture. If several do: what all sightings share.
- None registered, and as many copies as sightings: each sighting is one copy.
- None registered, one picture, and more copies than it shows: the ones it shows get their values.
- None registered, anything else: `least` copies get what all sightings share.
- Some registered, and one picture shows every copy with the registered ones just as they are: the others are the new ones, and each gets its own values.
- Some registered otherwise: new copies get what all sightings share, and only when a picture shows every copy.
- All other new copies stay "Not specified".
- One registered copy that must be the one seen: its values are completed. A value that differs from the registered one is shown as old and new before the player saves. It is never replaced without an answer, because it could be misread. Keeping the registered values leaves the whole update out. Filling in unknown values needs no question. A transcendence whose stage the list doesn't show agrees with a registered stage from 1 to 4, so that stage stays.
- Several registered copies: they are left as they are.

## The screen

"Import screenshots" is beside the Inventory's categories, and only there when the recognizer is present and the Inventory can be edited. [Import.svelte](../src/lib/components/inventory/Import.svelte) shows it, [import.svelte.ts](../src/lib/import.svelte.ts) holds what is known until it is saved.

- "Needs your attention" comes first, for all screenshots together: `review` items, items with a value in `conflict`, and items without a cut-out. Each needs its own answer. Unanswered ones are never saved, and the screen says so.
- Below it, each screenshot has its recognized items, already selected: the cut-out with the values below the item, the catalog picture, the name and the values. One press leaves an item out. Opening it shows every value and offers another item, and "Leave out values" registers it without what was read.
- This only decides what the player is asked. What counts as `matched` is the recognizer's decision, and its limits stay as they are.
- The right side has what will be saved, asks for the number of copies where the rules above need it, and shows a replaced value as old and new. The player chooses between their own and the screenshot's. Higher values, the usual progress, can be taken for all items together. Lower ones are answered one by one, since progress isn't lost in the game. Its button is the only thing that saves.
- Leaving for another part of SIERO keeps everything. Closing the import asks first, then forgets it and ends the helper.
- Files can be dropped anywhere on the Inventory page. A file dropped elsewhere in the window does nothing, so it can't open in place of SIERO.

In the browser preview, `?import=list,too_small` answers the pictures in that order with the made-up answers, and `?import=none` is a build without the recognizer.

## Saving

`inventory_import` takes one entry for each item:

```json
{ "kind": "weapon", "item_id": "1040001000", "expected_copies": 1,
  "add": [{ "uncap": 4, "level": 150, "skill_level": 15 }, {}],
  "update": [{ "uid": "12", "revision": "3", "changes": { "uncap": 5 } }] }
```

- `expected_copies` and `revision` are what the screen showed. If the Inventory changed since, everything is refused with `changed`, and nothing is saved.
- New copies get the source `import`. The values count as confirmed, because the player saw them and confirmed them by saving.
- The item's own maximum and all other Inventory rules apply.
- The whole import raises the Inventory revision once. It uses the session's routine backup like any edit.
- It returns the added and updated copies.

## Corrections

When the player says which item something is, because SIERO didn't recognize it or was wrong, the answer is kept to improve the recognizer. It is sent after a successful save, so an answer that was undone isn't kept, and only for items the player picked. An import never waits for it or fails because of it.

`import_feedback` takes raw bytes: the length of the note in four bytes, lowest first, the note as JSON, then the cut-out as PNG. The note has `picture` (SHA-256 of the file), `x`, `y`, `item` (`kind`, `item_id`), `was` (the item SIERO had matched, or `null`), `raw` and `context`. SIERO adds the frozen recognizer's checksum and the time.

- They are in `recognition-feedback/` beside `user.sqlite`, one picture and one note for each item. The same place on the same screenshot is kept once, with the last answer. At most 500 are kept.
- They stay on this computer. Nothing in SIERO reads them, and deleting the folder changes nothing else.
- A cut-out shows one item with its values, not the rest of the screenshot.
- A correction is a hint, not proof. It is checked before anything goes into a later recognizer, and it is never used to change a frozen one. Corrections on pages kept for qualification are left out, by the checksum of the file.

## Limits

- SSR items only. R and SR items are added by hand.
- Some art is not in the recognizer's library. Those items are left for review.
- Plus marks, awakenings and chosen weapon skills are not read.
- An item missing from the screenshots says nothing about whether it is owned.

## Checks

- `cargo test -p siero-core inventory` covers saving.
- `node --test scripts/import-plan.test.mjs` covers the number of copies, which values they get and which pictures continue each other.
- `scripts/import-examples.json` has made-up answers of `import_read` for every case, for building and checking the screen without the helper.
- `node scripts/check-import.mjs <review executable> <folder for pictures> <screenshots...>` goes through a whole import in the desktop app, with the real helper and data of its own. It shows that the parts work together, not how well the recognizer reads.
- `cargo test -p siero-app feedback` covers keeping corrections. `python recognizer/feedback.py` lists them by likely reason, without the ones from qualification pages.
- A build puts the packaged recognizer beside the executable and checks the copy. A standard build does so only once that freeze is approved for it. Without the folder the app works and shows no import.
- `python recognizer/package.py check <folder>` compares a packaged recognizer with the frozen one, file by file.
