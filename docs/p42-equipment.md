# P4.2 equipment evaluation · confirmed inventory v2

This offline extension to [v1](p41-progression.md) binds [D2.2](d22-weapon-normalization.md) at `4715417` and [D2.3](d23-summon-auras.md) at `109ffdc`. Existing inventory, desktop sample, Proven, schema 8 and facts v2 remain compatible. The original P4.0 fingerprint deliberately retains the legacy rejection behavior.

## Consumer and producer handoff

Use `equipment.load(root)` once with the local evidence root containing `d22-validated` and `d23-checkpoint`. Pass its result as `bundles` to `progression.build` with the D2.1 directory, release binary and pinned game pack. Keep the digest-verified bundle internal. The [runner](../pipeline/tools/check_p42.py) has complete requests. The intermediate Rust input consumes prevalidated evidence and is scoped to one inventory.

- Set `version=2`. For reviewed equipment use `copies["<uid>"] = {"level":150,"atk":3600}` with the actual observed ATK. The matching inventory copy supplies ID, uncap and SL. The six controls supply explicit fixture observations. No numbered field selects an owned state.
- A Grand profile requires the reviewed Might base and replacement relationship. Slot 1 changes at level 120. A distinct slot 2 coexists from level 150 only when all contributing samples resolve. Supported companion families are Restraint, Trium, Fandango, Majesty and Celere. Use exact aligned percent samples. Never interpolate or inherit the legacy maximum. Same-ID copies retain their own UIDs, stats and skills.
- Since P5.3 the swords of the other five elements use the Fire entry if their own catalog rows match it ([rule](p5-contract.md#c-weapon-progression)).
- On reviewed Atma/Ultima swords also provide `"options":{"1":"a1"}` for Dominion and `"2":"a4"` when the second slot is active. Require every active slot, including any later unlock. Only upgrade zero is supported. No third slot is supported. Key effects replace defaults. Limit the grid to one of these configurations. Sabre recipients receive separate EX ATK and HP rows. Only the ranking proxy uses their active share. Catena is reported as a chain burst cap contribution without forecasting damage or increasing general cap.
- Keep `support` and `support_stage` in the inventory. Provide `borrowed` separately from `stones[id]` even for a shared ID. Page profiles use an explicit role (`main`, `support`, `stat_sub`, `sub_aura`) and independently confirmed star state. Stat-bearing roles require a matching source level. Six-star Bahamut requires level 250. An Omega locator such as `{"role":"support","field":"aura2"}` confirms the observed field, independent of star numbering. Owned Omega main also requires observed ATK. Existing v1 pack attestations remain usable outside the reviewed profiles.
- Confirm `aura_slots_unlocked=true`. Four fixed stat subs permit two unordered choices from up to four aura candidates. Five fixed subs lock the first aura slot too. The current search supports same-element candidates with disjoint owned roles. Main and four stat subs count toward Zaoshen. Support and aura-only positions contribute neither ATK nor count. Unknown lower scaling earns no maximum. The Devil uses strongest matching HP. The Sun's Fire-versus-Wind bonus enters the equipment ranking and separate aura evidence. Its turn-dependent main maximum remains unsupported.
- Keep the 14 endpoint pairings unconfirmed. Preserve source slot, upgrade, unlock, unit, recipient, condition, role and family evidence. Data Engineering should resolve the conflicting Arcanum values, Fortis channel, Lion Khan replacement, missing SL samples and lower-count curves before promotion. Persistent cross-snapshot serialization still needs joint review. No database migration is implied.

## Replay and limits

Use the [P4.0](p4-contracts.md) frozen controls and [P4.1](p41-progression.md) replay first. Set `$root` to the evidence checkout's pipeline/out directory including d21-final and the preserved d23-public snapshots. Keep the working directory at the primary checkout.

```powershell
cargo build --locked --release -p siero-core --example composition
python -B -m pipeline.tools.check_p42 target/release/examples/composition.exe $root pipeline/out/p41-replay --pack pipeline/out/game.sqlite
```

The runner checks pack SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`, producer artifacts, eight public snapshots and control inputs. The 10 weapon and 16 summon cases include intentional refusals and source-only checks. Wind Rabbit remains outside the SSR builder. No calls, general DEF, mixed-element grids, unverified stat curves or complete conditional interactions are modeled.

All 46 Grand IDs failed the original locked-copy probe. Synthetic 2,000 ATK observations isolate eligibility at level 100/SL10 (14 complete builds) and 150/SL15 (7 complete builds). The overlapping sets must not be added. The six paired inventories each lock two differently developed copies, then release all grid locks. Each free search selects the higher copy. Family-based alternatives add up to two complete grids per hand alongside the original seed. Retain the 4,096 equipment budget. Search is bounded and can miss alternatives.

| Element | Selected higher copy | Route | Evaluations | Warm p95 ms |
| --- | --- | --- | ---: | ---: |
| Fire | Benedia | Normal Attack | 282,240 | 6.21 |
| Water | Murgleis | Mixed | 72,800 | 2.29 |
| Earth | AK-4A | Normal Attack | 44,800 | 1.38 |
| Wind | Reunion | Charge Attack | 20,160 | 0.79 |
| Light | Gambanteinn | Normal Attack | 24,570 | 0.96 |
| Dark | Blutgang | Charge Attack | 39,200 | 1.24 |

Local release measurements use 100 calls per prepared inventory. They exclude compilation, transfer, catalog loading and UI. The paired Fire numerical control checks 16 + 22 points of Normal ATK, conditional Zaoshen 130 plus 50 advantage, one selected chain cap, specialty-only values, and a 10-point HP change without equipment ATK change. The Water control distinguishes independent owned and borrowed Macula profiles and verifies Omega boosts leave Normal ATK unchanged.
