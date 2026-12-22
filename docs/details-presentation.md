# Details presentation

The Details window on Team shows the numbers of the selected build, in the information order of the game's weapon skill breakdown. The interface computes nothing. Every value comes from the evaluator's `details` rows (generated teams) or the Proven summary `grid_stats` (Proven teams).

## What appears

- **Estimated damage, damage to the weak element and max HP** matter to every build but are not calculated yet. They keep their places and show `—`.
- **Weapon skill enhancements** appear when the engine reports contributors: main and friend auras, weapons, the raid's family boost and reserve passives. They are listed side by side and never added up, because the engine does not report the total.
- **Weapon skill boosts** lists the modifiers that count for this build. A zero, or a bare base rate (DA 6.5%, TA 3%), means nothing was counted at full HP and is left out. The interface never says a zero means the build lacks the skill.
- **Enmity** counts nothing at full HP, so its total cannot say whether it is relevant. It appears when an equipped weapon's own pack record applies to the build's element (`Database::enmity_skills`), as "0% at full HP" with the weapon named, or "not reported" on Proven teams, whose summary leaves enmity out. Configured copies are excluded, because the engine reports their confirmed skills.
- **Per-piece bonuses outside every total** (sabre-only ATK and HP, chain cap, a sub aura's advantage) keep a place, with the recipients in the hover text.
- An evaluated value and an unavailable one always look different: `null` shows `—`.

Reasoning explains why: skill evidence, encounter counts and their conditions, equipment, auras and the build's limitations. Details has no sources section.

## Label mapping

`src/lib/stats.ts` maps an engine or Proven label to a short in-game style label and an icon family only where the meanings agree. Unmapped generated rows do not appear in Details. Unmapped Proven or sample rows keep their own label with the neutral icon.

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
| Equip. ATK | Equipment ATK | — | Never shown as damage. |
| Weapon skill enhancements | weapon-sourced skill boosts, Main and Support skill boost auras, Encounter boost, Reserve boost | — | Contributors, listed separately. |

Values keep the engine's qualifiers: ≈ for estimates and expected values, ≤ for upper bounds, ◆ for conditional rows (the condition is in the hover text). An unavailable value shows `—`.

## Icon families

Badges are slanted plates cut like the equipment tiles (`src/lib/components/StatIcon.svelte`): offense red, hit count amber, HP green, defense blue, caps and amplification gold, boosts and other contributions violet. Glyphs are drawn for SIERO.

## Requirements for the Team Building Engine

These positions are in the interface now and show `—` until the evaluator reports them:

1. **Estimated damage** per hit or per turn for the selected setup, with its assumptions (character ATK, enemy DEF, HP state).
2. **Estimated damage to the weak element**, or the advantage-adjusted figure with the element named.
3. **Max HP** as an absolute value. Character HP is currently `not calculated`; the HP modifier alone is not enough.
4. **Weapon skill enhancement totals** per group (normal, omega, odious): the combined summon aura and weapon boost that multiplies weapon skills. The engine uses this internally but reports only the weapon-sourced part and the individual aura rows.
5. Optionally, weapon-skill-only totals that match the game's "Might" and "Ω Might" (excluding summon ATK auras and stamina), if a closer match to the in-game breakdown is wanted.

6. **Per-effect evaluation status and completeness.** For every effect on the selected weapons, summons and characters, the engine reports its source, recipient, condition, value where evaluated, and an explicit status that reliably separates evaluated, conditional, inactive, unsupported and unevaluated effects. It also reports whether the list is complete for the build. The interface never infers a status. The exact fields need joint agreement before implementation. Until then the interface cannot list relevant effects the evaluator ignores, such as charge attack damage and skill damage cap skills.

Add any new values as `details` rows with stable labels and units, then register the labels in `src/lib/stats.ts`.

The Team Building Engineer recorded these as P5 planning inputs, not current commitments (22 December 2026). Item 4 is closest: the engine computes it internally but doesn't report it. Items 1–3 need character HP/ATK state and enemy DEF modelling the engine doesn't have yet. P4 makes no damage forecasts, so those positions stay "—". The engine labels in `report.rs` are treated as a contract and won't be renamed without notice.

## P5 safeguard: no silent omissions

Proposed by the Team Building Engineer and requested by the owner, 22 December 2026. Not implemented.

Today an engine row whose label `src/lib/stats.ts` does not recognize disappears from Details without notice. In the 21 qualification responses, 252 of 707 rows appear in Details. The other 455 are encounter rows, per-item rows, zeros or unmapped labels. `scripts/check-desktop.mjs` takes its expected rows from the same registry, so it catches wrong, missing and extra values but not an unrecognized label.

From P5 on, every statistic or evaluation field the engine reports needs an explicit presentation disposition: where it is shown, or that it is left out and why.

- The Team Building Engineer supplies the full list of engine labels and fields. UI/UX records a disposition for each.
- A check fails when a response contains a label or field without one, so a new engine value cannot reach players' builds unnoticed.
- A zero or inactive value is a runtime state of a known label, not a disposition. This complements the per-effect status in item 6 above.
