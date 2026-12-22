# Data completeness checkpoint, 22 December 2026

A snapshot taken while artwork acquisition is still running. All artwork, packs and sidecars are local and git-ignored. Nothing is promoted to the primary checkout.

## Artwork coverage (primary art, against the validated pack)

| Category | Before | At checkpoint |
| --- | ---: | ---: |
| Characters | 685/1030 | 686/1030 |
| Classes | 81/81 | 81/81 |
| Weapons | 264/2996 | 1204/2996 |
| Summons | 311/429 | 311/429 |
| Encounters | 69/78 | 69/78 |

| Element | Characters | Weapons | Summons |
| --- | --- | --- | --- |
| Fire | 113 → 114 /183 | 48 → 203 /510 | 46/69 |
| Water | 100/154 | 46 → 188 /482 | 48/70 |
| Earth | 108/175 | 39 → 195 /506 | 44/68 |
| Wind | 123/183 | 30 → 185 /487 | 54/78 |
| Light | 124/171 | 53 → 225 /515 | 62/74 |
| Dark | 116/160 | 48 → 208 /496 | 57/70 |
| Any | 1/4 | none | none |

| Rarity | Characters | Weapons | Summons |
| --- | --- | --- | --- |
| SSR | 685/685 | 264 → 1204 /2041 | 311/321 |
| SR | 0/275 | 0/679 | 0/65 |
| R | 0 → 1 /70 | 0/181 | 0/34 |
| N | none | 0/95 | 0/9 |

The run takes SSR weapons first, then SSR summons, so the other rows have mostly not been attempted.

The 941 new files passed format validation (940 weapons at 640x554, one character at 160x430), all have manifest records, none duplicates another by hash, and no earlier file changed.

## Acquisition failures

125 HTTP 404 results, all SSR: 124 weapons and one summon (Justice, `2040236000`). No 403, 429 or redirect has occurred. Earlier stops were network timeouts and a local socket error; one run was killed externally around 01:40 without logging and has been restarted.

The weapon 404s by series: Ultima 45, Superlative 35, CCW (Rebirth) 33, Cosmos 5, Seraphic 3, Bahamut 3, unlabelled 1. Many are same-name element variants. Their real file names are unresolved: the guessed `Weapon_b_<id>.png` does not exist and no other source has been checked yet. Recorded in `pipeline/out/artwork/artwork-unavailable.json`.

About 2,138 requests remained when measured (1,668 weapons, 344 characters, 117 summons, 9 encounters), at least three hours at the 5 s delay.

## Encounter data

- 78 encounters are compiled. The 13 listed raids with no cached source (see `data-pipeline.md`) are still missing and have not been retried.
- Hosting, joining and blue-chest data: see `raid-info-validation.md` (candidate pack and sidecar only; six join and six player-count conflicts retained).

## Mechanical data

- Fixed: join cost written on the host line (six raids).
- Added: `gap_taxonomy.py`, which classifies clauses with no effect record (weapon skills 1,968; options 612; main auras 71; sub auras 56; 1,310 of them state a percentage).
- Not done: no new effect records. The repeated wordings need stat names agreed with the engine owner first.

## Remaining blockers and work

1. Finish the artwork run, then resolve the 404 variant names (SSR first).
2. Acquire the 13 missing encounter sources.
3. Agree new effect stat names, and the `raid_info` schema revision (owner approval needed).
4. Artwork redistribution rights are not established. No artwork may be distributed.
5. Branch `engineering/data-completeness` is not pushed.
