# D1 coverage and data evidence

## Reproduce the checkpoint

D1 uses the integrated `0c7ff4b` data contracts, schema 8 and facts version 2. It audits the validated pack and cached source material offline, retaining the original pack and player data. It produces inspection artifacts for the Data Engineer and Team Build Engineer (TBE).

From a checkout containing the [primary development artifacts](development.md#reuse-the-primary-development-artifacts):

```powershell
python -B -m pipeline.siero_pipeline.d1 --pack pipeline/out/game.sqlite --cache pipeline/.cache --coverage pipeline/out/game.coverage.json --out pipeline/out/d1/report.json --fixtures-out pipeline/out/d1/fixtures.json
python -B -m unittest discover -s pipeline/tests -t .
```

The report verifies the pack/facts/coverage build stamp and hashes of all source responses used to build it. It also indexes other cached wikitext pages by original title and explicit game ID, preserving multiple source versions. Raw Cargo rows carry their cache filename and zero-based row index. Page references carry the page title, file and content digest. The `source_files` inventory binds references to cache hashes. Four additional legacy Cargo responses have unidentified query provenance and are listed by their available field names. The report and fixture bundle are generated local outputs and are ignored by Git. Copy the corresponding source snapshots and pack to reproduce them in another environment.

The integrated 78-raid baseline has 264 cached responses, of which 153 contributed to the pack. The report and fixtures were regenerated with two Python hash seeds and compared byte for byte. The source pack hash remained unchanged. No additional source access is required for this work.

## Coverage findings

| Family | Local rows | Current evidence |
| --- | ---: | --- |
| Characters | 1,030 | All linked to original catalog candidates; 960 have identified cached page evidence |
| Classes | 81 | All linked to catalog candidates and class page evidence |
| Weapons | 2,996 | All linked to original catalog candidates; three weapon IDs have identified cached page evidence |
| Summons | 429 | All linked to original catalog candidates; no explicit summon-ID wikitext pages recovered |
| Weapon skills | 5,265 | 3,297 with effect records, 1,674 without effects, 294 blank/missing-icon review rows |
| Weapon options | 2,028 | 1,416 with effect records, 612 without |
| Character skills | 7,237 | 4,899 with matching effect keys, 2,170 without, 168 missing descriptions |
| Class skills | 410 | 314 with candidate effect keys, 90 without, six with unbound class identity |
| Summon aura slots | 858 | 396 with effects, 127 described without effects, 335 without local description |

Character effect source keys omit the variant. An effect match therefore needs form-specific review. Class skill effects are associated by class and source ability name because normalized integer slot indices lose source distinctions such as `s1`. All 410 class rows are linked to acquired source candidates. The six unbound class rows (Armor Break Blue, Decimate Blue, Full Arsenal Blue, Phalanx Blue, The Final Abstinence and Transcendent Blue) retain source text and require an eligibility decision. No absence of aura text is interpreted as proof of missing game data.

### Equipment eligibility across six elements

The D1 weapon diagnostic reports overlapping reasons for every catalog weapon: unsupported rarity/series, selectable skills, missing positive ATK, unread skill rows and absent effect records. It follows the applicable basic data checks in `composition.rs` and `engine.rs`; later evaluator, inventory and condition checks remain separate. The passing count is an upper bound for same-element SSR weapons, not an exact eligible roster.

| Element | SSR catalog | Unread skill rows on weapon | Selectable slots | Series outside reviewed rules | Pass basic data gates |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fire | 332 | 185 | 45 | 197 | 78 |
| Water | 318 | 181 | 45 | 199 | 69 |
| Earth | 325 | 175 | 45 | 194 | 80 |
| Wind | 329 | 196 | 45 | 199 | 67 |
| Light | 384 | 229 | 45 | 241 | 74 |
| Dark | 353 | 204 | 45 | 210 | 76 |

Reasons overlap and must not be added together. The report retains exact weapon IDs, unread source keys, raw unlock fields, selectable option identifiers and per-element extraction inventories. It also splits summon aura statuses by main/sub role. The 444 weapons passing basic gates still require verified selected stage, skill level, applicable modifiers, slot legality and ownership. P4 should measure actual candidate eligibility and valid inventory declines once the consumer contract is agreed.

## Progression and effect semantics for TBE

The raw catalog candidates preserve character `max_evo`, max/FLB/T5 statistics; weapon and summon `evo_max`, `atk1`–`atk5`, `hp1`–`hp5`; and summon `aura1`–`aura5`, `subaura1`–`subaura5`. Empty fields and literal zero are preserved. A suffix number is a source field and needs verified mapping to an actual uncap stage. For example, Wind Rabbit has values in `atk1` and `atk2` despite a maximum uncap of three. The normalized pack uses the highest populated fields and loses this distinction.

Fifteen characters, 24 weapons and 14 summons have normalized maximum uncap six. The current catalog queries for equipment end at the fifth numbered source field. This creates a stage-evidence limitation, separate from how an evaluator handles the supported stage. The fixture bundle includes Anre (`3040030000`), Sword of Repudiation (`1040017000`) and Bahamut (`2040003000`) for investigation.

The pack has 18,616 effects, including 604 estimated records. The D1 field inventory records stat/modifier pairs, conditions exactly as stored, duration availability, stack groups, caps and certainty by source type. All SQL `stack_group` and `cap` columns are null in this baseline; cap information can also be represented inside `value_json`, and existing evaluator logic can apply stacking and cap rules elsewhere. Null columns are therefore evidence of a representation gap, rather than evidence that every effect stacks or has no cap. The 5,553 unstructured effect records remain review candidates. `composition.py` independently emits conservative capability facts (541 SSR actors with facts, seven desktop profiles reviewed). A source record, an effect candidate, a capability fact, an evaluator-supported rule and a validated case remain distinct.

No summon call fields are present in the acquired catalog query. The cached page scan found no explicit summon-ID source pages. Call timing, cooldown/first-use restrictions and payloads need additional source evidence and a jointly agreed contract. Existing raw aura clauses are available immediately, including conditional main auras and sub-aura applicability.

### Source-backed review fixtures

The compact generated fixture bundle contains 82 cases, including six-element character targeting, conditions, duration, stacking and progression examples; weapon option and main/sub-aura examples with and without effect records; encounter requirements for six foe elements; progression-stage-six cases; and identity conflicts. Each contains source references, original acquired fields, current normalized evidence where applicable and a question for mechanic review. These fixtures are preparatory evidence. Expected gameplay behavior and consuming tests require TBE agreement.

Representative starting cases:

| Family | Example / stable key | Review purpose |
| --- | --- | --- |
| Targeting and trigger | Tsubasa `3040180000:support:2` | Another ally takes damage; identify trigger, recipient and effect timing |
| Conditional/selectable weapon skill | `1040011300:1:a1:0` Gladius Dominion | Specialty restrictions and effect applicability at selected option and stage |
| Unread weapon option | `1040011900:2:a4:0` Scandere Catena | Chain burst cap effect, source is available, agree numerical representation |
| Main aura | `2040229000:main` | Elemental ATK dependent on equipped Fire summons, other clauses in same aura |
| Sub aura | `2040240000:sub`, `2040244000:sub` | HP versus advantage-dependent damage, role and condition applicability |
| Class | `100301_sw`, Full Arsenal III | Source slot identity, unlocks and class restriction |
| Same-ID forms | Yngwie `3040088000`, Lecia `3040101000`, Cidala `3040377000` | Separate variant/progression state while preserving catalog IDs |
| Skill collisions | Orologia `3040536000:skill:0` and weapon `1040600000:1:0` | Alternative skills or upgrade evidence sharing normalized keys |

All 114 divergent rows have linked acquired source candidates in the report: 104 character skills, three character identities, three strategy rows, three acquisition routes and one weapon skill. The existing first/last collision policy remains a compatibility behavior pending domain resolution. Inspect source fields and the page references before choosing a variant, and preserve both candidates when the identity or unlock remains uncertain.

## Decisions requiring coordination

| Topic | Data representation required | TBE decision before implementation |
| --- | --- | --- |
| Variant and progression | Stable item ID plus versioned state/form, source progression mapping and explicit unknowns | Inventory identity, existing data migration, stage legality and stage-specific selection |
| Selectable weapons | Source slot, choice key, upgrade, unlock, per-copy selection, effect payload and conditions | Legal option combinations, copies, series restrictions, skill levels and grid evaluator behavior |
| Auras and calls | Main/sub/support role, source stage, conditional predicates, effect payload, original clause | Eligible slots, count-based or state-based applicability, stacking, timing, calls and unsupported cases |
| Effects | Independent target, trigger, requirements, values/units, duration, stack/overwrite rules, certainty and source | Typed semantics, evaluated applicability, cap interactions, treatment of uncertain values and partial extracts |
| Encounters | Source clauses, phases, windows, alternatives, channels and thresholds | Requirement semantics, evidence levels and review gates for profile rollout |

Proposed next work is one jointly approved mechanic family at a time. Establish positive, negative, ambiguous and progression-specific expectations from source evidence, extend the existing parsers, implement consuming rules in TBE's branch, and test the actual evaluator behavior. Keep D1 diagnostics as a coverage baseline and report both previously excluded and newly eligible candidates, with explicit reasons for unsupported states. Retain the seven-profile regression and six-element inventory/search controls described in [composition-pilot.md](composition-pilot.md).

The 13 missing encounter sources, remaining artwork and unavailable external permissions continue to be separate acquisition dependencies. D1 does not introduce schema changes, change inventory contracts, alter the evaluator or replace the validated game pack.
