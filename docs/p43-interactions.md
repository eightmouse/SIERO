# P4.3 · Conditional tools and composition search

The [P4 contract](p4-contracts.md) and [D2.4 evidence](d24-character-class-mechanics.md) at `f3e5811` apply to this offline checkpoint. The adapter verifies D2.4 against the pinned D2.1–D2.3 identities and equipment bundles. The pack remains schema 8 with facts v2. Desktop inventory, presentation fields and Proven Teams are unchanged.

## Confirmed request v3

Pass `equipment.load(root)` and `interactions.load(root)` as the final arguments to [progression.build](../pipeline/siero_pipeline/progression.py). Use the [v2 equipment request](p42-equipment.md) with `version: 3`. The intermediate compiled facts are request-local. These confirmations are not a saved collection format.

- Retain one catalog ID and exact source title per competing form. Reject an ambiguous title or an alternate without a verified catalog binding. Require five stars for reviewed levels above 80. In `actors[id].enhanced`, use confirmed source keys such as `skill:1`, `skill:2` and `ougi:2`. Level alone never grants a reviewed enhancement.
- Retain `unlocked[job]` raw slot confirmations. Berserker needs `100301_sw:s1` plus `mastery["100301_sw"]` with `master_level: 30` and `enhancement_confirmed: true` for the one-use CA additions. Ordinary job packages are the default. Set `slot_states[job]` for any nonordinary or uncertain state. Such packages are excluded. None of the six unbound overrides are permanent class skills.
- Bind transient facts to `context.raid` matching the request. `foe_has_foxflame` requires explicit true. A Foxflame source alone supplies no repeat. Use `context.actors[id]` for confirmed `ca_applications`, `eye_applications` or `landed_stacks`. Omission describes one hypothetical application in Details. Stacks are capped within each reviewed effect and never pooled with other sources. An activation count cannot establish a stack count.
- For Tsubasa, `context.time` must be `end_of_turn`, with `event: foe_damage` and `participant: another_fire_ally` on the actor. This is a self-charge observation only. It cannot qualify a character by itself or fund an opening CA.
- Orologia requires request `mode: manual`, level 45+, and actor state `causal_intervention: 4`, `selected_slot` and `target_id`. Choose one of 1a (recast), 2a (TA) and 3a (charge with CA enabled). The target must be a different eligible Dark frontline actor. A selected source requires its target in that candidate. Missing choice withholds the option. An illegal explicit choice declines. Recast grants no assumed extra actions.

## Evaluation boundary

The engine binds directed grants before forming the summary. It favors complementary tools on distinct actors including the MC within equal encounter and assisted-route priorities. The v3 fourth priority is twice the assisted flag plus one for a compatible pair. A pair supplies no numerical stacking or timing guarantee. See [P4.4.1](p441-search.md) for the current search bounds.

Details uses existing conditional Stat rows. Encounter rows distinguish listed tools, source targets and unavailable verified outcomes. Skill evidence retains owner and source slot. A skill hit, activation, successful application and skill use are distinct. No inferred resistance, damage, uptime, cooldown sequence or one-turn success. Five targeted review cases receive no party credit. The three alternate forms remain unresolved. Reviewed source-specific clauses cover a subset of D2.4. Preserve form source, raw slot including suffix, enhancement branch, independent mastery track, activation source and recipient when extending the producer. Agree on persistent variant IDs before changing production serialization.

## Replay

Use a fresh [P4.0 control directory](p4-contracts.md) and the same evidence root as P4.2 plus d24-checkpoint and d24-public. Set `$pack` to the verified game.sqlite with SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`.

```powershell
cargo build --locked --release -p siero-core --example composition
python -B -m pipeline.tools.check_p43 target/release/examples/composition.exe $root $controls --pack $pack
```

The runner checks 17 producer cases across 52 contexts including exclusions and unresolved cases. In the locked Fire control, confirmed Guren selects Yuel with Ms. Miranda and Elmott. The original Cain team remains a separate comparison. Confirmed Foxflame changes Elmott to Naoise with eight listed Eye of the Sparrow hits from two activations. The restricted Dark control declines until Certus Motus on Veight enables Veight, Ferry and Orologia with Chaos Ruler. Three removal skills remain unverified within the requested turn.

Unlocked grid controls measured 100 warm release calls each, excluding preparation and UI. Evaluation counts matched P4.2.

| Element | Evaluations | p95 ms |
| --- | ---: | ---: |
| Fire | 282,240 | 6.71 |
| Water | 72,800 | 2.48 |
| Earth | 44,800 | 1.59 |
| Wind | 20,160 | 1.00 |
| Light | 24,570 | 1.08 |
| Dark | 39,200 | 1.41 |
