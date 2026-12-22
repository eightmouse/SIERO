# Data completeness, final acquisition status, 22 December 2026

The artwork run, filename follow-ups, encounter source retrieval and the 61-image recognition pilot have finished. All artwork, packs, page snapshots and sidecars are local and git-ignored. The branch, artwork, raid values and Cosmic picture aliases were integrated on `main` the same day; the sections below describe the state before that.

## Artwork coverage (primary art, against the validated pack)

| Category | Before | Final |
| --- | ---: | ---: |
| Characters | 685/1030 | 1025/1030 |
| Classes | 81/81 | 81/81 |
| Weapons | 264/2996 | 2779/2996 |
| Summons | 311/429 | 404/429 |
| Encounters | 69/78 | 78/78 |

| Element | Characters | Weapons | Summons |
| --- | --- | --- | --- |
| Fire | 183/183 | 494/510 | 65/69 |
| Water | 154/154 | 445/482 | 65/70 |
| Earth | 174/175 | 469/506 | 63/68 |
| Wind | 181/183 | 450/487 | 71/78 |
| Light | 171/171 | 469/515 | 72/74 |
| Dark | 159/160 | 452/496 | 68/70 |
| Any | 3/4 | none | none |

| Rarity | Characters | Weapons | Summons |
| --- | --- | --- | --- |
| SSR | 685/685 | 1837/2041 | 311/321 |
| SR | 271/275 | 669/679 | 54/65 |
| R | 69/70 | 178/181 | 30/34 |
| N | none | 95/95 | 9/9 |

The 2,957 new files passed format validation, all have manifest records, none duplicates another by hash, and no earlier file changed.

## Unresolved artwork

247 requests returned HTTP 404 and are recorded in `pipeline/out/artwork/artwork-unavailable.json`: 217 weapons, 25 summons, 5 characters. No 403, 429 or redirect occurred. Network timeouts and dropped connections stopped the run several times; it resumed from disk each time.

For most of them the saved list pages show a smaller image (`Weapon_m`, `Summon_m`) under the same ID. Seven sampled item pages referenced no large image under any other name. This is consistent with the large version never having been uploaded, but it was not checked for every item. No replacement name was guessed.

Cosmic weapons: the large images for the ten pack IDs (for example `1040019500`, Cosmic Sword) do not exist. The saved weapon lists show the same ten weapons with image files numbered differently (for example `1040008000`). For all ten, the list row links the pack's weapon page and states the same maximum ATK and HP as the pack record, so the pictures belong to those catalog items. All ten large images exist (640x554) and are stored apart in `pipeline/out/artwork/cosmic-listed/`. They are not yet linked to the pack IDs: the art lookup is by catalog ID, so linking them needs an explicit alias. Catalog IDs are unchanged. In `cosmic-listed/manifest.json` the `catalog_id` field wrongly holds the picture number; an alias record must keep the catalog ID and the picture number in separate fields.

## Recognition pilot

61 of 61 reference images retrieved, all JPEG 280x160, none missing or invalid. Files and `manifest.json` (hash, size, format, dimensions, source) are in `pipeline/out/list-crops/`. The wider reference set was not requested.

## Encounter data

- All 13 outstanding sources in `data-pipeline.md` were retrieved as rendered pages into `pipeline/out/encounter-pages/`. The four Test links serve one shared "Primarch Trials" page. The nine templates give host, join, unlock and participant values.
- They are not compiled. The compiler reads wiki source text, not rendered pages, so the pack still has 78 encounters.
- Hosting, joining and blue-chest data: see `raid-info-validation.md` (candidate pack and sidecar only; seven join and six player-count conflicts retained).

## Mechanical data

- Fixed: join cost written on the host line (six raids).
- Added: `gap_taxonomy.py`, which classifies clauses with no effect record (weapon skills 1,968; options 612; main auras 71; sub auras 56; 1,310 of them state a percentage).
- No new effect records. The repeated wordings need stat names agreed with the engine owner first.
- Progression evidence: see `progression-evidence.md`.

## Remaining decisions and work

1. Done: an image alias for the ten Cosmic weapons ([aliases](data-pipeline.md#pictures-under-another-number)).
2. Whether to compile the 13 encounters, which needs a rendered-page extractor or their source text.
3. New effect stat names and the `raid_info` schema revision (owner approval needed).
4. Artwork redistribution rights are not established. No artwork may be distributed.
5. Done: the branch is merged.
