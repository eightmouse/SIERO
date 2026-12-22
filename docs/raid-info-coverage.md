# Raid hosting, joining and chest coverage

Handoff from UI/UX to Data Engineering, December 2026. Audited against `main` at `1a46c23`, the primary checkout's `pipeline/out/game.sqlite` and its `pipeline/.cache/` snapshots. Nothing was fetched and no extractor or schema was changed.

## What the interface shows

The Raids encounter panel reads `raid_info.host_cost`, `join_cost`, `players`, `blue_pct` and `blue_honors` through the `raids` command. Every raid shows a Host, Join and blue chest row. A missing value is never zero and never "none required".

A private review build also carries per-field states for its exact pack (`review.json`, read by the `review` command). With them the panel tells these cases apart:

| Shown | Meaning |
| --- | --- |
| a value | recorded in the pack |
| "not recorded" | the pack has no value and no state is known; standard builds always use this wording |
| "not published" | the checked page gives no figure, at that snapshot only |
| "Sources disagree" | every source's value, each with its source; none is preferred |
| "minimum" and "recommended" honors | independent figures, always named, never one in place of the other |
| "works out to 8% of the fight" | derived from a formula, not stated by the source |

Status, 22 December 2026: these requirements went to Data Engineering, which produced a candidate pack on `engineering/data-completeness` (see its `docs/raid-info-validation.md`). Only `raid_info` values change. Host and Join are filled for all 78 raids; 47 raids still have no chest figure because the source publishes none. The interface needed no change to show it. The pack is not promoted: the primary `pipeline/out/game.sqlite` and the pinned P4 candidate keep the older values.

Open items from that work:
- `loot_blue_contribution_rec` is a "recommended" figure, lower than the near-sure minimum in some raids. It is kept in the sidecar, not in `blue_honors`. Showing it needs a separate field, for example `blue_honors_rec`, labelled "recommended".
- The six Ennead raids (Rank 121+ and 18 players in the cache, Rank 120+ and 30 on the rendered page) and Leviathan Malice's player count conflict between sources. The pack keeps its values until resolved.
- Data Engineering proposes a per-field state so "unpublished at source" can differ from "not recorded". Agree on it with the Team Building Engineer before changing the schema.

## Agreed direction (Team Building Engineer, 22 December 2026)

Not yet applied: no schema change or pack promotion has happened, and the P4 candidate stays as it is. Until the revision is approved and promoted, standard builds read neither the candidate pack nor the sidecar. The owner authorized one exception on 22 December 2026: a private review build, labelled in its title bar, that overlays only the cells Data Engineering filled or refined from a checked page (105 values against the current pack) on the checkout's own pack. Everything else in that pack must stay identical, and the states are dropped unless they match the pack's digest.

- `blue_honors` keeps its meaning: the `_min` HP-based figure for a near-sure blue chest. A new nullable `blue_honors_rec` will carry the "recommended" figure. The two are independent: no assumed order, never one in place of the other, every present/absent combination handled. Label them distinctly ("minimum", "recommended") and never merge them.
- An additive table `raid_info_field(raid_id, field, availability, agreement, derived, …)` will give per-field state:
  - `availability`: `present`, `unpublished` (show "not published at source", meaning that source and snapshot only, never "none required"), `not_acquired`, `not_applicable` (not emitted yet).
  - `agreement`: `agreed`, `single_source`, `refined`, `conflict`.
  - A missing row means today's "not recorded"; the current interface stays correct.
- Conflicts: `raid_info` keeps the compatibility value and all observations are stored separately. Once exposed, show "sources disagree" with both values and their sources, without picking one.
- A `blue_pct` computed from a formula is flagged `derived` and shown as derived, not stated.

One gap was a rendering defect and is fixed in the interface: a raid with a contribution share but no honor figure (`proto-bahamut-impossible` 50%, `diaspora-impossible` 20%) showed no chest information at all, and a raid with honors but no share (the six Omega II raids) printed an empty share.

## Gaps that need extraction or acquisition

All 78 raids have a `raid_info` row. The remaining gaps come from `content.py::raid_info()` and `_field()`, or from source templates that are not in the snapshot.

| Cause | Raids | Missing | Needs |
| --- | --- | --- | --- |
| `cost_join` written on the same line as `cost_host` (`…{{Itm|Galbinus Centrum,5}}|cost_join=Rank 120+, 3 EP`). `_field()` only matches fields at line start. | `legion-void-impossible`, `leviathan-malice-impossible`, `phronesis-impossible`, `tiamat-malice-impossible`, `luminiera-malice-impossible`, `anima-animus-core-impossible` | Join | Extractor fix with a fixture. The value is in the cached instance template. |
| Honors written as `loot_blue_contribution_rec`, which `raid_info()` does not read (it reads `loot_blue_contribution` and `_min`). | Six Ennead (`atum`, `tefnut`, `bennu`, `ra`, `horus`, `osiris`), `huanglong-and-qilin-impossible`, six Revans (`mugen`, `diaspora`, `siegfried`, `seofon`, `cosmos`, `agastia`), three Mastery Trials | Blue chest honors | Decide whether `_rec` has the same meaning as `_min` before mapping it, or add a separate field. The value is cached. |
| Host and join costs live in a wrapper template that the snapshot lacks: `Raids:Impossible Omega III`, `Raids:Dragon Raids Impossible`, `Raids:Odious`. | Six Omega III raids, six Six-Dragon raids, six Odious (non-Hard) raids | Host, Join, participants, honors | Acquisition of the wrapper templates and template-parameter resolution. |
| Join cost absent in the instance and the wrapper not cached: `Raids:Impossible Revans`, `Raids:Impossible Mastery Trial`. | `mugen`, `seofon`, `cosmos`, three Mastery Trials | Join | Same as above. |
| No honor field in the cached source. | Malice raids, Six-Dragon, Odious, Astral, Odious (Hard), Nightmare (except Akasha and Grand Order), 9★, Super Ultimate, Destruction Incarnate, Rose Queen, Standard Tier and Standard Nightmare | Blue chest honors | Unknown. May be unpublished or held in wrappers. Keep as unavailable until a source is identified. |

Reproduce the audit with the cached pages: for each raid, select its `Raids:` instance template, then compare `cost_host`, `cost_join`, `participants` and the `loot_blue_contribution*` fields in the template header with the pack's `raid_info` row.

## Contract notes

- A future `raid_info` revision that can express "not applicable" or "confirmed none" separately from "not recorded" would let the interface say so. Agree on it jointly before changing the schema.
- `blue_pct` and `blue_honors` are independent: either may be present without the other. The interface handles all four combinations.
