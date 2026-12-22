# P4.0 / D2 semantic contract v1.0

Approved meanings for the offline producer and recommendation engine. Schema 8 and composition facts v2 remain unchanged. The reference implementation is P3 at `0c7ff4b`. D1 evidence comes from `docs/d1-coverage.md` and its generated bundle at `9cb7cd481c1d548fbd8a36e08e703ace7b9277a3` on `codex/data-engineering`.

## Delivery boundary

Data Engineering can independently preserve sources, separate candidates, inventory unresolved clauses and prepare parser fixtures. The engine owns inventory, legality, recipient and activation checks, numerical combination, ranking, declines and result evidence. Keep generated results independent of recorded teams.

For each family, agree on the source mapping and positive, negative, lower-stage and ambiguous examples first. Pair a producer assertion on normalized evidence with an engine assertion on the selected loadout or refusal and its explanation. Agree jointly on compatibility, migration, serialized keys and any schema/facts version change before integrating either side. Keep old IDs readable. Run old and candidate packs separately, recording both SHA-256 values, build stamps, versions and changed outcomes. Never refresh the old controls to absorb a changed producer.

## Contracts A–G

| Contract | Producer requirements | Consumer obligations |
| --- | --- | --- |
| A. Identity | Preserve catalog ID, source form/variant, original slot, upgrade, prerequisites, raw fields and source locator with digest. Keep all 114 divergent records traceable. Distinguish zero, blank, absent and unresolved. | Resolve one supported state from confirmed level, uncap and unlocks. Never infer stage from field suffix, promote unknowns to maximum or deploy alternate forms twice. |
| B. Inventory | Supply available states, stat tables, class skill identities and unlock evidence independently of ownership. | Bind owned actors, jobs and abilities to confirmed states. Bind equipment and locks to physical copies with level, uncap, skill level and selections where relevant. Represent borrowed support separately. Preserve the wiki account as a test adapter. |
| C. Weapons | Retain series, slot, option key, upgrade, unlock level, replacement evidence, clauses, units and value progression. Separate unselected from unavailable and unknown. | Check ownership, state, placement, class and duplicate restrictions before scoring. Use confirmed options only. Count replaced skills once. Report legality, unsupported state and inapplicable effect separately. |
| D. Summons | Keep raw stat and aura progressions separate, including blank stages. Split main/sub clauses and retain element, foe, count, timing and role restrictions. | Resolve main, support, stat sub and aura-only slots independently. Apply only legal stats, recipients and stacking. Treat “up to” as a bound until the scaling rule is known. Calls deferred. |
| E. Effects | Per clause retain source, recipient, trigger participant/event, prerequisites, timing, value/unit, duration or uses, stacking, caps, certainty and unresolved remainder. Preserve embedded caps and source exceptions. | Resolve target and context before scoring. Null stacking or cap fields confer no rule. Check opening or single-turn resources only where established. No presumed uptime or simultaneous actions. |
| F. Coverage | Track source, identity, progression, completeness and certainty separately from evaluator support and test status. Keep estimated values marked. | Omit uncertain optional benefits with material caveats. Block unresolved legality, essential prerequisites and material downside. Never certify a hard threshold from estimates. Distinguish insufficient inventory, unsupported state and search exhaustion. |
| G. Encounters | Preserve source, phase, trigger, alternatives versus simultaneous conditions, channel, threshold, unit and window. | Emit target, observed value if calculated, scope, source and status (verified, tools available, unverified, unmet). Distinguish hits, uses, landed debuffs, dispels and damage. Preserve zero, null, conditions and actor-specific evidence in Details and Reasoning. Keep the seven-profile review gate. |

## D2 delivery order and paired expectations

These are acceptance examples for consuming work. P4.0 freezes current behavior, including current refusals. Evidence in the 82 D1 review cases can overlap.

| D2 slice and source key | Producer assertion | Engine assertion when supported |
| --- | --- | --- |
| 1 · Forms `3040088000`, `3040101000`, `3040377000` and Orologia `3040536000:skill:0` | Preserve competing forms and ability candidates sharing a key. | Only confirmed variants contribute. Ambiguous alternatives cannot be summed. |
| 1 · Wind Rabbit and stage-six Anre, Sword of Repudiation, Bahamut | Retain raw fields, maximum and unresolved stage mapping separately. | Known lower states use verified values. An empty aura field or fifth stat field cannot establish stage six. |
| 2 · `1040600000:1:0` and series review below | Keep both Zion’s Might candidates and evidence of replacement. | Resolve one legal version or withhold credit. Compare two physical copies at different skill levels. |
| 2 · `1040011300:1:a1:0`, `1040011900:2:a4:0` | Account for both sabre ATK and HP, flag missing values, retain the separate 50% chain burst cap. | Only eligible recipients and selected unlocked options benefit. No substitution of CA cap, default key or fabricated HP. |
| 3 · `2040240000:sub`, `2040244000:sub`, `2040229000:main` | Preserve HP 20/30%, damage 7/10% against Wind and Zaoshen’s count-dependent bounds as source variants. | Test correct and wrong recipients, foe and slot. Unknown count scaling cannot grant the maximum. |
| 4 · `3040180000:support:2`, `3040006000:skill:1`, `3040006000:ougi:2` | Keep another Fire ally taking foe damage, end-of-turn self charge, level 90 additions, 3.5 turns and stacking limits distinct. | Tsubasa gains 20% only on the supported trigger, never as opening party charge. Exclude locked additions and prevent rounding or unlimited stacking. |
| 4 · Full Arsenal III `100301_sw:s1` | Preserve source slot and level 30 additions. Keep six unbound abilities unresolved. | Require legal job and unlocks. No level 30 benefits below threshold. |
| Encounter controls · Tiamat Aura and Colossus Ira | Retain ten skill damage instances versus four individual hits of at least two million damage in a turn. | Skill uses cannot substitute for instances. Total damage or available tools alone cannot certify the window. |

## Frozen verification

Use the primary development pack with SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`. The runner verifies the pack and both D1 file digests, embedded facts stamp and bundle agreement. Point `$D1` at the directory holding the original report.json and fixtures.json. Use a fresh output directory and Python assertions.

The original control generator requires the engine at `1a46c23`. For current search verification use the [P4.4.1 replay](p441-search.md) with those frozen inputs.

```powershell
cargo build --locked --release -p siero-core --example composition
python -B -m pipeline.tools.check_p40 target/release/examples/composition.exe $D1 pipeline/out/p40 --pack pipeline/out/game.sqlite
```

Retain the [pilot checks](composition-pilot.md). The new runner forces each same-element SSR into one locked sub slot on Atum (Water) or the corresponding Omega III control. A success includes the copy in a complete build. Only the explicit unavailable-lock error counts as rejection. This measures one placement at pilot stages. It cannot establish general legality, optimality or player viability.

| Element | SSR | Built | Series only | Grand first | Mixed / expanded warm p95 ms |
| --- | ---: | ---: | ---: | ---: | ---: |
| Fire | 332 | 78 | 55 | 7 | 11.52 / 13.99 |
| Water | 318 | 69 | 53 | 8 | 10.13 / 15.44 |
| Earth | 325 | 80 | 55 | 8 | 9.10 / 16.72 |
| Wind | 329 | 67 | 51 | 6 | 9.84 / 16.74 |
| Light | 384 | 74 | 63 | 8 | 14.30 / 18.25 |
| Dark | 353 | 76 | 59 | 9 | 9.61 / 15.76 |

Local `controls.json` contains all inputs, answers, probes and timings. Review `grand_review_first` (46 of 336 series-only IDs) across all elements before broader families. Verify restrictions, replacements, partial clauses and actual recipients with positive and negative controls before admitting any copy. No series-wide permission follows from this list.

Ten cases per element cover pilot, CA off, lower skill, lower uncap, lower reserve, lower fixed summon, unknown option, alternate main, mixed and expanded. The five small refusals per element expose current restrictions. The option case also fails the series gate. Expanded uses one copy per SSR, no grid locks, two jobs, two mains, three sub choices and a fixed friend. Mixed lowers every third front stage and weapon skill level plus one sub stage. Successful builds skip unsupported states.

Times measure 100 warm release searches per workload, excluding catalog, transfer and UI. Provisional p95 ceilings are 100/250 ms. Compare evaluated counts alongside times. Use `--runs 1` only for smoke checks. Fingerprints cover input, response and probe outcomes independently of timing. Only floating Details values are normalized to 12 significant digits for hashing. Inspect raw differences before versioning a successor control.
