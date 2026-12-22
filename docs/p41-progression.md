# P4.1 confirmed inventory v1

This offline consumer pairs the [P4 contract](p4-contracts.md) with [D2.1 evidence](d21-identity-progression.md) at `2ff80a1`. The desktop wiki account, legacy Inventory, schema 8 and facts v2 retain P3 semantics. Keep old inventories on that path until their actual progression is confirmed. Never generate confirmations by migrating missing fields.

## Producer and consumer boundary

Use `pipeline.siero_pipeline.progression.build(binary, pack, directory, request)` with Path arguments, the D2.1 artifact directory and a dict. The adapter verifies SHA-256, scopes the existing facts to one inventory and calls the release example. The intermediate `--confirmed` input is internal and assumes validated evidence. The Rust catalog is consumed once. The result is the existing Ok/Err envelope with progression caveats in limits. No collection data is written.

Request fields are `version` (1), `element`, `raid`, `ca`, the existing `inventory` and four confirmation maps. [check_p41.fixture](../pipeline/tools/check_p41.py) constructs reproducible examples. Membership and stage come from the inventory. Unknown essential fields decline the request. Unsupported individual abilities and incomplete job packages are withheld.

| Map | Serialized meaning |
| --- | --- |
| actors | Catalog ID → confirmed integer level and optional exact source title in `form`. Competing candidates require a unique title matching the normalized actor. Both positions share one state. Require one matching ability name, source form and slot with an explicit initial Lvl unlock. Only existing base facts through level 100 participate. Enhancement labels do not supply enhanced effects. |
| unlocked | Job ID → list of confirmed `owner:raw_slot` strings, including own and borrowed skills. Example `100301_sw:s1`. The class package must be legal under existing option rules. Unbound or ambiguous skills receive no credit. Unlock confirmation is required independently of job ownership. |
| copies | Decimal physical UID → explicit `"pack"` or an observation such as `{"atk":2155,"active_slot":1}`. Bind to the copy’s actual uncap and skill level. An observed profile requires positive source-matched ATK and a confirmed active single ordinary ATK skill with an exact documented curve point. No interpolation, replacement guesses or selectable options. |
| stones | Summon ID → explicit `"pack"` or a confirmed observed profile such as `{"atk":1880,"main":"aura2","sub":"none"}`. The latter supports a single same-element elemental ATK clause with no sub aura. Support is borrowed separately. Simultaneously owned and borrowed profiles of the same ID remain unresolved in this adapter. |

`"pack"` attests that the actual configuration matches the entire reviewed pilot profile at its catalog maximum, including skill level for weapons. It is never a default. Observations explicitly associate a value or source field with an owned state. Their presence in the source alone cannot prove that association. Numbered fields are snapshot locators, never uncap numbers. Stage six, unmapped forms and unconfirmed lower profiles remain unsupported. Keep the envelope local to the pinned snapshot pending joint serialization review.

## Reproduce

Use the primary pack SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`. Set `$D1` and `$D21` to the matching local artifact directories. Use fresh output and Python assertions.

The original control generator requires the engine at `1a46c23`. For current search verification use the [P4.4.1 replay](p441-search.md) with those frozen inputs.

```powershell
cargo build --locked --release -p siero-core --example composition
python -B -m pipeline.tools.check_p40 target/release/examples/composition.exe $D1 pipeline/out/p41-replay
python -B -m pipeline.tools.check_p41 target/release/examples/composition.exe $D21 pipeline/out/p41-replay
```

P4.1 checks the ten paired cases, frozen control digests and embedded facts. It replaces stage-six dependencies in the test inventories and locks two copies of the same weapon with different skill levels. Legacy evaluation declines all six small inventories. Confirmed evaluation builds five and retains the Fire refusal. All six expanded level-60 front pools build. These measure supported setup generation, not encounter execution. The Water controls isolate level 44/45, an unavailable class slot, SL1/10, lower ATK and an observed 80%/50% aura change.

## D2.2 handoff

Preserve source IDs and competing candidates independently of the consumer envelope. Supply explicit state-to-stat evidence, unlock and replacement order for each slot, active versus selectable options, exact level values with units and clause completeness. Preserve unresolved stage-six data, branch-specific forms and class prerequisites. Pair each proposed mapping with an unavailable and ambiguous counterexample. Keep the 46 Grand review candidates separate from admission. Agree jointly on stable cross-snapshot form and option discriminators and profile mappings before changing production serialization or widening eligibility.
