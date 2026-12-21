# Raid hosting, joining and chest coverage

Handoff from UI/UX to Data Engineering, December 2026. Audited against `main` at `1a46c23`, the primary checkout's `pipeline/out/game.sqlite` and its `pipeline/.cache/` snapshots. Nothing was fetched and no extractor or schema was changed.

## What the interface shows

The Raids encounter panel reads `raid_info.host_cost`, `join_cost`, `players`, `blue_pct` and `blue_honors` through the `raids` command unchanged. Every raid now shows a Host, Join and blue chest row. A missing value reads "not recorded", never zero or "none required". The pack cannot yet say that a requirement does not apply or is confirmed absent, so the interface never claims either.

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
