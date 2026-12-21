# Details presentation

The Details window on Team follows the information order of the game's weapon skill breakdown: estimated damage, damage to the weak element, max HP, the element's weapon skill enhancements, then a compact grid of weapon skill boosts. The interface computes nothing. Every value comes from the evaluator's `details` rows (generated teams) or the Proven summary `grid_stats` (Proven teams). The full per-group list with conditions and per-source rows stays under **Sources and conditions**.

## Label mapping

`src/lib/stats.ts` maps an engine or Proven label to a short in-game style label and an icon family only where the meanings agree. Unmapped generated rows appear only under Sources and conditions. Unmapped Proven or sample rows keep their own label with the neutral icon.

| Shown | Engine label (`report.rs`) | Proven label (`compare.rs`) | Notes |
| --- | --- | --- | --- |
| Normal ATK | Normal ATK | Normal ATK | Includes summon normal-ATK auras, so it is not the game's "Might". |
| Ω ATK | Omega ATK | Ω ATK | Includes omega stamina at full HP, unlike the game's "Ω Might". |
| EX ATK, Od ATK, Elemental | EX ATK, Odious ATK, Elemental ATK | EX ATK, —, Elemental | Elemental includes advantage. |
| Stamina, Enmity | Stamina, Enmity (estimate) | — | Already included in the ATK rows. |
| DA rate, TA rate | … rate incl. base | Double attack, Triple attack | Include the base rate. |
| HP | Max HP modifier | — | A percentage modifier, never absolute HP. |
| DMG cap, Amplify, Echo, DMG supp. | Damage cap (estimate), Amplification, Bonus damage (upper bound), Supplemental damage | DMG cap, Amplify, Echo, Supplemental | |
| Critical, DEF ignore | Expected critical bonus, DEF ignored | Critical | |
| Normal boost, Ω boost, Encounter, Reserve, Equip. ATK | weapon-sourced skill boosts, Encounter boost, Reserve boost, Equipment ATK | — | Equipment ATK is never shown as damage. |

Values keep the engine's qualifiers: ≈ for estimates and expected values, ≤ for upper bounds, ◆ for conditional rows (the condition is in the hover text and under Sources). A verified zero shows `0%` in muted type. An unavailable value shows `—`.

## Icon families

Badges are slanted plates cut like the equipment tiles (`src/lib/components/StatIcon.svelte`): offense red, hit count amber, HP green, defense blue, caps and amplification gold, boosts and other contributions violet. Glyphs are drawn for SIERO.

## Requirements for the Team Building Engine

These positions are in the interface now and show `—` until the evaluator reports them:

1. **Estimated damage** per hit or per turn for the selected setup, with its assumptions (character ATK, enemy DEF, HP state).
2. **Estimated damage to the weak element**, or the advantage-adjusted figure with the element named.
3. **Max HP** as an absolute value. Character HP is currently `not calculated`; the HP modifier alone is not enough.
4. **Weapon skill enhancement totals** per group (normal, omega, odious): the combined summon aura and weapon boost that multiplies weapon skills. The engine uses this internally but reports only the weapon-sourced part and the individual aura rows.
5. Optionally, weapon-skill-only totals that match the game's "Might" and "Ω Might" (excluding summon ATK auras and stamina), if a closer match to the in-game breakdown is wanted.

Add any new values as `details` rows with stable labels and units, then register the labels in `src/lib/stats.ts`.

The Team Building Engineer recorded these as P5 planning inputs, not current commitments (22 December 2026). Item 4 is closest: the engine computes it internally but doesn't report it. Items 1–3 need character HP/ATK state and enemy DEF modelling the engine doesn't have yet. P4 makes no damage forecasts, so those positions stay "—". The engine labels in `report.rs` are treated as a contract and won't be renamed without notice.
