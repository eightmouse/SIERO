# Raid hosting, joining and blue-chest data

Response to the UI/UX raid information audit (`raid-info-coverage.md`, `engineering/ui-refinement` at `7b7cffb`). Built from the cached instance templates and the public rendered `Raids:<Template>` pages (ordinary page paths, 5 s crawl delay). The rendered pages resolve wrapper templates and `#expr` formulas that the raw snapshot lacks.

```powershell
python -B -m pipeline.siero_pipeline.raid_info_audit --pack P --cache C --out raid-info-candidate.json
python -B -m pipeline.siero_pipeline.raid_pages --cache C --snapshots pipeline/out/raid-pages --out raid-pages.json --fetch
python -B -m pipeline.siero_pipeline.raid_info_validate --pack P --pages raid-pages.json --audit raid-info-candidate.json --out raid-info-validated.json --candidate-pack candidate-raidinfo.sqlite
```

## What `loot_blue_contribution_rec` means

The rendered page states both figures: `_min` is "a minimum ... honor required to guarantee a blue chest, based on HP alone"; `_rec` is the amount that "should be enough ... under normal circumstances". `_rec` is therefore a recommended target, not a threshold, and is never written into `blue_honors`. Evidence: in Tiamat, Colossus and Luminiera `_rec` is below `_min` (different HP bases); Lindwurm's `_rec` is a rounded literal; raids with only `_rec` (Ennead, Revans, Mastery Trials) use HP x share with no margin. In all 20 raids where a share is both stated and present in a formula, the two agree.

## Field outcomes (78 raids)

| Field | Agreed | Filled from rendered page | Refined | Conflict | Unavailable |
| --- | ---: | ---: | ---: | ---: | ---: |
| Host | 57 | 18 | 3 | 0 | 0 |
| Join | 42 | 30 | 0 | 6 | 0 |
| Players | 48 | 24 | 0 | 6 | 0 |
| Blue share | 9 (+4 pack only) | 18 | 0 | 0 | 47 |
| Blue honors (`blue_honors`, the minimum) | 15 (+2 pack only) | 12 | 0 | 0 | 49 |

27 further raids carry a recommended honors figure (`honors_rec`) in the sidecar. The 49 raids without honors have no figure on the rendered page either, so they are confirmed unpublished at this source rather than uncached.

Conflicts (both values retained, pack value unchanged): the six Ennead raids' cached instance templates give Rank 121+ join and 18 players where the rendered pages give Rank 120+ and 30 (Horus's player count agrees at 30); Leviathan Malice gives 6 players cached against 18 rendered. The snapshot predates the rendered pages by an unknown interval, so neither is established as current.

## Contract

No schema change was made. `candidate-raidinfo.sqlite` is a copy of the validated pack with 105 `raid_info` values filled (agreed or conflicting values untouched). The sidecar `raid-info-validated.json` carries, per field, `value`, `state` (`agreed`, `rendered_fill`, `rendered_refines`, `pack_only`, `conflict`, `unavailable`) and any `alternate`, plus `honors_rec`, `honors_rec_source` and `blue_pct_derived`. Proposed for TBE agreement: a `raid_info.blue_honors_rec` column and a per-field state so "unavailable at source" can be told apart from "not recorded". The extractor fix for same-line `cost_join` is in `content.py::_raid_field` and affects only the six Malice raids.
