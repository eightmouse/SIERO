# Details presentation

The Details window on Team shows the numbers of the selected build, in the information order of the game's weapon skill breakdown. The interface computes nothing. Every value comes from the evaluator's `details` rows (generated teams) or the Proven summary `grid_stats` (Proven teams).

## What appears

- **Estimated damage, damage to the weak element and max HP** matter to every build but are not calculated yet. They keep their places and show `—`.
- **Weapon skill enhancements** appear when the engine reports contributors: main and friend auras, weapons, the raid's boost to a weapon skill series and passives of characters ("Characters", or "Sub ally" for the reviewed teams). They are listed side by side and never added up, because the engine does not report the total.
- **Weapon skill boosts** lists the modifiers that count for this build. A zero, or a bare base rate (DA 6.5%, TA 3%), means nothing was counted at full HP and is left out. The interface never says a zero means the build lacks the skill.
- **Enmity** counts nothing at full HP, so its total cannot say whether it is relevant. It appears when an equipped weapon's own pack record applies to the build's element (`Database::enmity_skills`), as "0% at full HP" with the weapon named. Proven teams report it too. Configured copies are excluded, because the engine reports their confirmed skills.
- **Per-piece bonuses outside every total** (sabre-only ATK and HP, the chain burst DMG cap, a sub aura's bonus with elemental superiority) keep a place, with the recipients in the hover text.
- An evaluated value and an unavailable one always look different: `null` shows `—`.

Reasoning explains why: skill evidence, encounter counts and their conditions, equipment, auras and the build's limitations. Details has no sources section.

## Label mapping

`src/lib/stats.ts` maps an engine or Proven label to a short in-game style label and an icon family only where the meanings agree. Unmapped generated rows do not appear in Details. Unmapped Proven or sample rows keep their own label with the neutral icon.

| Shown | Engine label (`report.rs`) | Proven label (`compare.rs`) | Notes |
| --- | --- | --- | --- |
| Normal ATK | Normal ATK | Normal ATK | Includes summon normal-ATK auras, so it is not the game's "Might". |
| Ω ATK | Omega ATK | Ω ATK | Stamina and Enmity are separate. |
| EX ATK, Od ATK, Elemental ATK | EX ATK, Odious ATK, Elemental ATK | EX ATK, —, Elemental | Elemental includes advantage. |
| Stamina, Enmity | Stamina, Enmity (estimate) | Stamina, Enmity (estimate) | All types combined. Multiplies with the ATK rows and isn't part of them. |
| DA rate, TA rate | … rate incl. base | Double attack, Triple attack | Include the base rate. |
| HP | Max HP modifier | — | A percentage modifier, never absolute HP. |
| DMG cap, DMG amplified, Bonus DMG, Supplemental DMG | Damage cap (estimate), Amplification, Bonus damage (upper bound), Supplemental damage | DMG cap, Amplify, Echo, Supplemental | |
| Critical, DEF ignored | Expected critical bonus, DEF ignored | Critical | |
| Equip. ATK | Equipment ATK | — | Never shown as damage. |
| Weapon skill enhancements | weapon-sourced skill boosts, Main and Support skill boost auras, Encounter boost, boosts from characters (Reserve boost for the reviewed P4 teams) | — | Contributors, listed separately. |

Values keep the engine's qualifiers: ≈ for estimates and expected values, ≤ for upper bounds, ◆ for conditional rows (the condition is in the hover text). An unavailable value shows `—`. Numbers have at most one decimal. The window's caption says what they stand for, from `evaluation.reference`.

## Icon families

Badges are slanted plates cut like the equipment tiles (`src/lib/components/StatIcon.svelte`): offense red, hit count amber, HP green, defense blue, caps and amplification gold, boosts and other contributions violet. Glyphs are drawn for SIERO.

## Requirements for the Team Building Engine

These positions are in the interface now and show `—` until the evaluator reports them:

1. **Estimated damage** per hit or per turn for the selected setup, with its assumptions (character ATK, enemy DEF, HP state).
2. **Estimated damage to the weak element**, or the advantage-adjusted figure with the element named.
3. **Max HP** as an absolute value. Character HP is currently `not calculated`; the HP modifier alone is not enough.
4. **Weapon skill enhancement totals** per group. Reported since P5.2 for normal and omega: `evaluation.domains`, `normal_skill_boost` and `omega_skill_boost`. They aren't `details` rows, and the interface doesn't show them yet. Boosts to odious skills have no rule.
5. Optionally, weapon-skill-only totals that match the game's "Might" and "Ω Might" (excluding summon ATK auras; Stamina is already separate), if a closer match to the in-game breakdown is wanted.

6. **Per-effect evaluation status and completeness.** Reported since P5.2 as `evaluation` ([contract](p5-contract.md#p52-evaluation-evidence)). The interface never infers a status. Charge attack damage, skill damage cap and other effects the evaluator doesn't count are listed with their stated number and the reason. [Their place](presentation-mapping.md) is decided and not implemented yet.

Add any new values as `details` rows with stable labels and units, then register the labels in `src/lib/stats.ts`.

The Team Building Engineer recorded these as P5 planning inputs, not current commitments (22 December 2026). P5.2 delivered items 4 and 6. Items 1–3 need character HP/ATK state and enemy DEF modelling the engine doesn't have yet. P4 makes no damage forecasts, so those positions stay "—". The engine labels in `report.rs` are treated as a contract and won't be renamed without notice.

## P5 safeguard: no silent omissions

Requested by the owner on 22 December 2026 and implemented in P5.2. Every statistic, field and code the engine can report has a disposition: where it is shown, or that it is left out and why.

- The engine writes [evaluation.contract.ts](../src/lib/evaluation.contract.ts), the list of everything an app result can contain. A Rust test fails when it is out of date.
- [presentation.ts](../src/lib/presentation.ts) has a disposition for each entry. The Team Building Engineer drafted it from what the interface does today, and UI/UX owns it from here. Its words for `notices` are what the limitations show.
- `pending` means that nobody has decided yet. It is separate from `hidden`, which is a decision with a reason.
- `npm run check` fails on a missing entry. `node scripts/check-presentation.mjs` also fails when a label's disposition disagrees with what `stats.ts` really shows. With result files as arguments, it checks real responses: nothing unevaluated has a number, no total rests on unevaluated effects alone, and status and conditions agree. With `--decided`, it fails while anything is pending, Details labels included. P5.6 needs that to pass.
- Proven summaries (`grid_stats`) are outside this. Their unknown labels are shown with the neutral icon and never dropped.

A zero or inactive value is a runtime state of a known label, not a disposition.

Every entry of `evaluation` has a decision since 23 December 2026. The rules, what is on screen so far and the order of work are in [presentation-mapping.md](presentation-mapping.md).

Personal results have more fields around the team. They get dispositions when the app starts using them (P5.6).
