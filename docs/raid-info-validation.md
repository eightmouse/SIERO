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
| Join | 47 | 24 | 0 | 7 | 0 |
| Players | 48 | 24 | 0 | 6 | 0 |
| Blue share | 9 (+4 pack only) | 18 | 0 | 0 | 47 |
| Blue honors (`blue_honors`, the minimum) | 15 (+2 pack only) | 12 | 0 | 0 | 49 |

27 further raids carry a recommended honors figure (`honors_rec`) in the sidecar. The 49 raids without honors have no figure on the rendered page either, so they are confirmed unpublished at this source rather than uncached.

Conflicts (both values retained, pack value unchanged): the six Ennead raids' cached instance templates give Rank 121+ join and 18 players where the rendered pages give Rank 120+ and 30 (Horus's player count agrees at 30); Leviathan Malice gives 5 EP and 6 players cached against 3 EP and 18 rendered. The snapshot predates the rendered pages by an unknown interval, so neither is established as current.

## Contract

No schema change was made. The standalone tools above write a candidate copy and a sidecar for review; the pack build runs the same steps itself (see [Storage in the pack](#storage-in-the-pack)). The first candidate, made before the join parser fix, filled Leviathan Malice's join from the rendered page (3 EP) and missed the conflict with the cached template (5 EP). It is superseded. The sidecar `raid-info-validated.json` carries, per field, `value`, `state` (`agreed`, `rendered_fill`, `rendered_refines`, `pack_only`, `conflict`, `unavailable`) and any `alternate`, plus `honors_rec`, `honors_rec_source` and `blue_pct_derived`. Proposed for TBE agreement: a `raid_info.blue_honors_rec` column and a per-field state so "unavailable at source" can be told apart from "not recorded". The extractor fix for same-line `cost_join` is in `content.py::_raid_field` and affects only the six Malice raids.

## Agreed contract shape (sidecar `contract` key)

Additive and gated: a schema version bump and owner approval precede any production table; the candidate pack and sidecar carry it meanwhile. `raid_info.blue_honors` keeps its minimum meaning; the recommended figure is a separate independent nullable `blue_honors_rec`, never derived from or substituted for the minimum. Rows follow `raid_info_field(raid_id, field, availability, agreement, derived, source_kind, source_locator, snapshot_digest)` with `availability` of `present`, `unpublished` (checked page has no figure; scoped to that snapshot) or `not_acquired` (no page snapshot), and `agreement` of `agreed`, `single_source`, `refined` or `conflict`. `raid_info_observation` keeps every observed value on a conflict or refinement. The pack value stays the compatibility value; the rendered page is not auto-preferred. `not_applicable` is never emitted (no source evidence). Current output: 468 field rows, 46 observations. Fixtures cover recommended below minimum, recommended only, minimum only, share only, conflict with both observations, and unpublished against not_acquired.

## Storage in the pack

Interim, agreed by Data Engineering, Team Building and UI/UX on 22 December 2026. The tables above still need the owner's schema approval.

`build_pack` runs the audit, merge and contract steps on every build, from saved pages only, and writes one row to the existing `meta` table under `raid_info_contract`:

| Key | Holds |
| --- | --- |
| `version` | 1 |
| `built_at` | the pack's own `meta.built_at`. A reader ignores the contract if they differ |
| `raid_info_field`, `raid_info_observation` | the agreed rows, unchanged |
| `blue_honors_rec` | the recommended figure by raid, because field rows carry no value |

- Pages are read from `raid-pages/` inside the source cache: one HTML file per raid in the pack, and `index.json` with each page's `title`, `sha256` and `observed_at`. The build stops if a page is missing or differs from its digest. A checkout without them cannot build a pack.
- A conflict keeps the pack value. Only `agreement` = `conflict` means that sources disagree; refined values keep observations too. A derived `blue_pct` stays `unpublished`, with its value only in an observation marked `derived`.
- `crates/siero-core/src/raid_states.rs` reads it for the raid list. An absent, malformed or mismatched contract gives no states, shown as "not recorded". The engine never reads it.
- The build of 22 December 2026 updates 99 values from pages. The join parser fix supplies 6 more. 13 conflicts are kept.
