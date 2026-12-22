# Data-to-engine handoff

## Open evidence request after P4 acceptance

The [P4.4.1 acceptance record](p441-search.md#accepted-deviation-and-open-work) lists the ten missing Atma and Ultima Sword IDs and the evidence needed for Water, Earth, Wind, Light and Dark. The strict matrix stays at 43/48. For each element, Data Engineering should supply source-backed stage and option mappings, exact values and paired fixtures for a legal configuration, a missing or conflicting choice and an unavailable stage. Keep unresolved fields explicit. Do not extrapolate Fire mappings.

Team Build Engineering will verify the approved evidence digest, physical-copy bindings, replacement and coexistence rules, recipients and numerical contributions before counting a scenario. Keep proposed mappings separate from the accepted pack pending review.

## Baseline and scope

The December 2026 development checkpoint (`e531ef2` on `codex/data-engineering`) builds schema 8 and composition facts version 2 from cached gbf.wiki data. It contains 1,030 characters, 81 classes, 2,996 weapons, 429 summons, 78 raids and 18,616 effect records. The seven reviewed desktop profiles remain the rollout boundary. The additional nine catalog raids have source facts but have not undergone profile validation.

The Data Engineer owns source acquisition, provenance, normalization and extraction fixtures. The Team Build Engineer owns mechanic semantics, inventory and evaluator contracts, recommendation behavior and profile rollout. Agree jointly on contract changes before changing the shared schema or facts format. Keep the existing independent composition engine and community-reference pathway separate as described in [composition-pilot.md](composition-pilot.md).

## Reproduce the baseline

The [D1 coverage checkpoint](d1-coverage.md) adds offline source and progression inventories, six-element equipment diagnostics, classified extraction gaps and source-backed review fixtures for subsequent coordinated implementation.

The [D2.1 identity and progression evidence](d21-identity-progression.md) adds a digest-pinned producer review bundle, original source candidate identities and paired P4.1 fixtures. Review its unresolved state mappings and shared serialization decisions before changing production data contracts.

The [D2.2 weapon and selectable-option evidence](d22-weapon-normalization.md) preserves multi-clause source tables, option and upgrade alternatives, and the 46-weapon Grand review queue. It identifies disputed cap values and source-backed fixtures for joint evaluator work.

The [D2.3 summon aura evidence](d23-summon-auras.md) adds explicit level and aura state observations, source-specific role and stacking restrictions, and 16 fixtures for P4.2. Review its unresolved cap mappings and shared profile serialization decisions with TBE.

The [D2.4 character and class mechanic evidence](d24-character-class-mechanics.md) separates original ability identities, enhancement payloads, status applications and condition references, and documents the six non-job slot override sources. Its P4.3 fixtures cover source targeting, triggers, caps and encounter capability observations.

Use the validated offline pack at `pipeline/out/game.sqlite`, the matching snapshot directory `pipeline/.cache/`, and the local reports beside the pack. These files are ignored by Git. In another checkout or development environment, obtain the matching local snapshot and pack from the data engineering checkout; a source checkout alone does not include them. Keep the original pack and player database separate from candidate output. Rebuild the reports from the same cache if needed:

```powershell
python -B -m pipeline.siero_pipeline.build_pack --cache pipeline/.cache --out pipeline/out/candidate.sqlite
python -B -m pipeline.siero_pipeline.public_inventory --pack pipeline/out/candidate.sqlite --snapshots pipeline/out/public-inventory --out pipeline/out/candidate-public-inventory.json
```

The first command requires the matching cache. The second requires the saved public index HTML and builds no game data. See [data-pipeline.md](data-pipeline.md) for missing source snapshots and access restrictions. Do not fetch restricted API paths without operator permission.

Review these report sections before changing an extractor:

- `game.coverage.json` → `catalogs`, `conflicts`, `extraction` and `source_manifest`.
- `public-inventory.json` → local-only records, identifier versus name matches, encounter candidates and source snapshots.
- `extraction.*.without_effects` lists exact source keys to inspect. `missing_descriptions`, `unstructured_effects` and `effect_certainty` preserve the distinct nature of each gap.

The reproducibility checks compared two builds from the same snapshots across different Python hash seeds. Normalized tables and composition facts agreed after disregarding the pack build stamp.

## Shared progression contracts

Current tables in `crates/siero-core/schema/game.sql` primarily hold maximum-stat catalog records. `character_skills.obtain`, `weapon_skills.unlock_level` and `weapon_skill_options.upgrade` retain some source progression evidence. The composition `Inventory` and `CopyState` structures in `crates/siero-core/src/composition.rs` represent confirmed stages, physical weapon copies and unlocked job skills. The pilot excludes many stages and options it cannot evaluate safely.

| Area | Data to acquire or normalize | Engine contract to agree |
| --- | --- | --- |
| Characters | Stable ID plus distinguishable same-ID forms; level/uncap and skill upgrade state; awakening, transcendence, EMP/support and other relevant unlocked effects | Actor-state identity, selected form and progression, stage-specific abilities and stats; known versus unknown unlocks |
| Classes | Job progression, master and ultimate mastery, ability unlocks, EX/own skills and legal combinations | Job identity and legal skill set; expose confirmed available abilities without presuming progression |
| Weapons | Stat tables and skill progression at relevant uncaps/transcendence; unlock levels, keys, awakening and other option/upgrade choices | Physical-copy state, compatible skill levels and slots, per-copy selected options, restrictions and effect values at the selected stage |
| Summons | Stage-specific stats, main and sub-aura values, transcendence and conditional unlocks | Distinguish owned copies, support summon and main/sub roles; stage-specific applicability and legal slots |

Stable game IDs must remain valid in existing collections. A future variant or progression identifier must supplement the current item identity and have an explicit compatibility and migration plan. Missing progression evidence must not imply max level or unlocks. Agree on the supported state model before acquiring or normalizing new progression fields into evaluator inputs.

## Extraction backlog and support boundaries

The pack's numerical extraction inventory provides these baseline counts:

| Source family | Local inputs | Inputs with effect records | Without effect records |
| --- | ---: | ---: | ---: |
| Weapon skills | 5,265 | 3,297 | 1,968 |
| Selectable weapon options | 2,028 | 1,416 | 612 |
| Main summon auras | 428 | 357 | 71 |
| Sub summon auras | 95 | 39 | 56 |

There are also 168 empty character skill descriptions, all Extended Mastery Support Skill entries. Their absence may reflect missing source text; preserve the unlock slot and source evidence. No summon aura text exists for Mirage Maker, the unobtainable upgrader, so the main-aura inventory contains 428 of 429 summons.

`effects.py`, `character_effects.py` and `class_effects.py` produce numerical and qualitative records for broader engine consumers. The version 2 composition compiler in `composition.py` independently extracts conservative capability facts from descriptions and original raid text. It contains 685 SSR actors (541 with skill facts), 81 classes and 78 raids. It deliberately omits many conditional, targeted or state-dependent skills. The report lists 5,553 unstructured effect records (4,926 status names, 492 notes and 135 class placeholders). These are inspection candidates; some are non-numerical or already represented elsewhere.

For each new mechanic, retain the original source clause and define a stable source key, applicability, units, target, trigger and prerequisites. Record extraction status separately from evaluator support and test status. Prefer a small shared contract and paired fixtures for each mechanic family. The data report's `with_effects` count establishes the presence of at least one effect record; it cannot establish complete interpretation of the original description or compatibility with a given composition mode.

## Summon calls and conditional mechanics

Schema 8 stores summon aura text and statistics, with no summon-call table. `effects.py` has main/sub aura extractors. The composition engine's summon representation contains stage, ATK and main/sub bonuses. Before introducing call-based judgments, agree on call availability by uncap, cooldown and first-use restrictions, re-call/one-use restrictions, main/sub/support eligibility, combo interaction, target/effect payload, and conditional activation or exclusions. Preserve original call wording and stage variants even when scheduling is unsupported. Fixture examples include Pincer's stage-dependent aura and summon call timing, and Kengo's charge bar and Master Level upgrades.

The SQL `effects` table already carries `stat`, `modifier_group`, `value_json`, `condition`, `duration`, `stack_group`, `cap`, `certainty` and `note`. The typed core `Effect` has corresponding fields. Review whether existing conditions can express explicit HP thresholds, element and specialty restrictions, party/front/reserve position, weapon or summon counts, turn/cast timing, resource consumption and effect scope. Agree on units, additive/multiplicative groups, overwrite versus stacking, caps, mutually exclusive alternatives and activation order. Record conditions and unsupported cases rather than silently dropping them or assuming unconditional uptime. The evaluator should decide applicability from the selected inventory and encounter context; the parser should preserve evidence and avoid inventing timing or damage forecasts.

## Structured encounters

`raids`, `raid_info`, `raid_enemies` and `raid_threats` hold identity, basic combat fields, requirements, original descriptions and threat summaries. `composition.py::encounter()` derives a small subset of typed counters, family boosts, party pressure and one-turn requirements, with a digest of original encounter text and unmodelled risks. The Rust `Encounter` structure in `composition.rs` accepts those facts and the independent profile gate controls rollout. `raid_requirements` is also derived from community setups and should retain that provenance.

Agree on a structured representation for phases, HP or turn triggers, omens, cancellation windows, alternatives versus simultaneous requirements, target/scope, immunity/resistance, dispels, charge attacks, damage channels and units. Treat the availability of a tool, verified execution within a window, and calculated damage as separate evidence levels. For example, hit counts, skill uses, landed debuffs and charge-attack damage thresholds have different units, and a text match is insufficient to certify a clear. Preserve conflicting or multiple thresholds until phase context is resolved. The 13 outstanding encounter templates are listed in [data-pipeline.md](data-pipeline.md); source recovery and evaluator profile validation are independent tasks.

## Divergent primary-key candidates

The existing pack keeps its established collision policy and records both candidates (including raw normalized fields and keys) in `game.coverage.json::conflicts`. The 114 differences are distributed as follows:

| Table | Divergent records | Next decision |
| --- | ---: | --- |
| `character_skills` | 104 | Distinguish level/form/subskill and source variants; preserve separate legitimate abilities |
| `characters` | 3 | Resolve same-ID alternate forms before binding stats, skills and acquisition routes |
| `character_strategy` | 3 | Resolve which form or source strategy supports each record |
| `sources` | 3 | Keep form-specific acquisition paths distinct |
| `weapon_skills` | 1 | Resolve upgrade state/variant associated with the same slot and unlock-level key |

Concrete fixtures to start with:

- Yngwie `3040088000`, Lecia `3040101000`, Cidala `3040377000` have divergent forms under the same game IDs. All three alternate rows also have ambiguous zero `max_evo` source values. Preserve the normalized compatibility choice while designing a separate form/state identity.
- Character `3040536000`, skill index `0`, variant `skill` has two different named abilities (Sapiens Motus and Fortis Motus). Investigate actual source slots/selection rules instead of summing two effects or dropping one ability.
- Weapon `1040600000`, slot 1, unlock level 0 has alternate Zion's Might and Zion's Might II descriptions and modifiers. Investigate the unlock or source mapping before the evaluator chooses a numerical value.

The first/last collision policy in the reports preserves compatibility while the domain decisions remain unresolved. Use the hashed source snapshots and raw source fields to establish which variants exist and what state makes each applicable.

## Certainty and verification policy

Existing effect rows contain 18,012 `documented` records and 604 `estimated` records. Estimated rows include 430 charge-attack effects, 162 support effects and 12 active-skill effects. `character_effects.py` estimates some missing charge-attack caps using the median ratio from stated caps and marks the result; status table-derived effects can also carry `estimated`. A documented flag reflects extraction provenance. Independent engine validation remains a separate requirement. Teach the consumer to retain and surface uncertainty at the correct granularity, including unknown applicability and partial extraction, before permitting a mechanic to act as a decisive numerical constraint.

Agree on separate meanings for source availability, source certainty, extraction completeness, evaluator support and validation results. Unknown is distinct from zero or false. Preserve the old certainty flags and any estimates during migration, and determine a domain-appropriate policy for using them in scoring and hard checks.

## Coordination and verification gate

1. Select one progression or mechanic family with a source-backed example, an edge case and an ambiguous or negative example. Decide the intended gameplay semantics together before changing the shared data structures.
2. The Data Engineer adds normalization and extraction evidence/fixtures, retaining stable IDs and original source text. Check the coverage report before and after; retain unresolved cases.
3. The Team Build Engineer implements and tests the consuming behavior, including unsupported/unknown inputs, conditions, stacking, progression and false-positive prevention. Coordinate game schema/Python/Rust version changes and facts build stamps when necessary.
4. Verify the actual loadout and decision evidence through the composition evaluator. Review newly proposed encounter profiles independently before adding them to `composition/desktop.rs`. Maintain the seven-profile desktop regression and existing search controls.

Use the pipeline unit suite, Rust core tests, the explicit `desktop_sample_builds` local-pack regression, and the headless checks in [composition-pilot.md](composition-pilot.md). Build candidate packs separately and compare IDs, content, integrity and the previous catalog/engine baselines. No mechanic-modeling changes are made by this handoff.
