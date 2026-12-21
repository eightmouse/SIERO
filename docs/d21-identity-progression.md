# D2.1 identity and progression evidence

The offline producer follows contracts A and B in the [approved P4.0 contract v1.0](https://github.com/eightmouse/SIERO/blob/a127a8e009e4ad18e663c10e4b71e7165662a930/docs/p4-contracts.md). Its review format is `d2.1-review-v1`. Production schema 8, composition facts v2 and the existing inventory contract are unchanged. Original game IDs remain usable.

## Reproduce and verify

Use the pinned primary development pack (SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`, build `2026-12-17T16:42:23+00:00`), the D1 report and its fixture bundle from checkpoint `9cb7cd4`, and the matching local cache. The command checks the pack, both D1 digests, pack metadata, all 264 indexed cache files and referenced source rows/pages before accepting the paired producer fixtures.

```powershell
$pack = 'C:/Users/lucam/Desktop/Apps/Siero/pipeline/out/game.sqlite'
python -B -m pipeline.siero_pipeline.d21 --pack $pack --d1 pipeline/out/d1 --cache pipeline/.cache --out pipeline/out/d21-final
python -B -m unittest discover -s pipeline/tests -t .
```

Use a fresh output directory for each run. The generated `evidence.json` and `fixtures.json` are local ignored artifacts. Another worktree can use the existing D1 cache, pack and reports directly or obtain the matching copies through the established local artifact workflow. No network acquisition is needed. The two generated files were byte-identical across independent runs (evidence SHA-256 `6c33e8cf89cd1685566824be334e3e605f3f5b8ac2fc8d61a2ec9cfed82ea0b9`, fixtures SHA-256 `f9d6cdc8869f1d3d421235e8cee2d588d61823c4e7445b0cdd2d5916845e0d38`).

## Coverage and producer fixtures

| Catalog | IDs | Source candidates | Candidates with exact page identity match |
| --- | ---: | ---: | ---: |
| Characters | 1,030 | 1,033 | 961 |
| Classes | 81 | 81 | 81 |
| Weapons | 2,996 | 2,996 | 3 |
| Summons | 429 | 429 | 0 |

Across those catalogs, 14,326 original Cargo rows and 3,489 cached page references are indexed. All 114 divergent records retain their original source references. Character abilities retain 7,343 candidates across 7,237 existing keys, including 60 competing keys. Class abilities retain 410 records including six with unresolved owners. Weapon skills retain 5,266 candidates across 5,265 keys, and selectable skills retain 2,028 records. Page matching requires an explicit ID and, for character forms, the exact source title. Unmatched pages remain available as evidence.

The ten review fixtures cover:

- Yngwie, Lecia and Cidala (same catalog ID, two independently linked source forms each, alternate raw maximum `0`). Lecia also preserves explicit `InfoOb` obtained level 1 and enhanced level 55 for the default form.
- Orologia (original `1a`, `2a`, `3a` ability slots share a legacy key but retain separate names, source rows and form/page matches).
- Wind Rabbit (maximum 3, two populated aura fields and three blank fields), Anre (maximum 6 with max/FLB/T5 stats), Sword of Repudiation (maximum 6 with five raw stat fields) and Bahamut (maximum 6 with four aura fields and a blank fifth). Stage mappings are unresolved.
- Six class skills without an established owner. Raw slots and prerequisites are retained for later class progression review.

Source rows retain original field names and values. Page evidence retains revision, body digest, file digest, original field text and line locator. Explicit source level labels are observations. Absent keys, null values, blanks, zeros and populated values remain distinguishable. Candidate references identify evidence within the frozen snapshot. No change to the actual recommendation engine was required to preserve these distinctions.

## Handoff for P4.1

- Jointly agree on the serialized identity discriminator (catalog ID plus confirmed source form) and legacy ID migration. Distinct source candidates must remain independently reviewable even where their existing normalized key collides.
- Agree on per-family source-to-state mappings and level/uncap/upgrade prerequisites. The source maximum, stage-numbered stats/auras and enhancement labels alone are insufficient to establish availability or a lower-stage value. The evidence marks all stage mappings unresolved.
- Define the supported states and unavailable/unknown distinctions in the shared producer contract. TBE owns confirmed owned states, physical copies and legality. Preserve unknowns in old inventories during migration.
- Pair these producer fixtures with consumer checks for confirmed form selection, alternate ability exclusivity, known lower states, unavailable enhancements and unresolved stage refusals. Use the P4.0 frozen controls separately from any eventual candidate pack.

Verification on the pinned pack passed 69 Python tests, all ten producer fixtures, cache integrity checks, repeatability and the P4.0 smoke runner (six element fingerprints, 60 scenarios and 2,041 eligibility probes, one warm run per workload). This evidence review does not certify lower-stage evaluator support. D2.2 requires checkpoint review.
