# Overskills

Reference for the mechanics that turn weapon skills above their limit into a second bonus. It records what the sources say, what follows from it, and what they leave open. It is not a statement of what the engine supports.

Marks: **[S]** stated by a source page, **[D]** derived here from stated rules, **[?]** not stated by the pages read.

## Sources

[gbf.wiki](https://gbf.wiki), summarized in my own words. The wiki cites community testing (soufflex, GameWith); none of it is first-party documentation.

| Page | Revision | Read |
| --- | --- | --- |
| [Overskills](https://gbf.wiki/Overskills) | 1048858 | 2026-12-25 |
| [Weapon Skills](https://gbf.wiki/Weapon_Skills) | 1058723 | 2026-12-25 |
| [Damage Formula/Detailed Damage Formula](https://gbf.wiki/Damage_Formula/Detailed_Damage_Formula) | 1022674 | 2026-12-25 |
| [Damage Cap](https://gbf.wiki/Damage_Cap) | saved wikitext | 2026-12-15 |

## The four Overskills [S]

| Overskill | Weapon-skill limit passed | Conversion of the excess | Least excess | Overskill limit |
| --- | --- | --- | --- | --- |
| Critical damage | Critical rate 100% | 1% → 0.5% | none stated | 100% |
| HP amplifier | HP 400% | 1% → 0.05% | 20% | 20% |
| Damage cap penetration | DMG cap 20%, DMG cap (Special) 20% | 1% → 0.5% | 2% | 20% |
| Added hit | DA rate 75%, TA rate 75% | DA 1% → 0.4%, TA 1% → 0.6% | 1% after conversion | 100% |

The game lists active Overskills on the Weapon Skill Boosts tab of the Estimated Damage window. No weapon text names them: they come from the grid's totals.

## Damage cap penetration

- **Effect [S]:** a soft-cap tier that removes a share `r` of the damage in it removes `1 - (1 - r) * (1 + penetration)` instead, never less than nothing. Tier thresholds do not move, and damage below the first threshold is unaffected.
- **With damage cap up [S]:** cap up raises the thresholds, penetration changes what survives each tier, and both apply together. "Soft cap × (1 + cap up)" is therefore wrong once there is penetration.
- **Special (hard) caps [S]:** neither cap up nor penetration moves them. "DMG cap (Special)" is a different thing: a separate stacking group with its own 20% limit.
- **Size [D]:** the maximum needs 40% excess.

Normal attack at the last threshold with 20% cap up:

| Penetration | Damage | Gain |
| --- | --- | --- |
| 0% | 534,000 | |
| 5% | 542,700 | +1.6% [S] |
| 20% | 568,800 | +6.5% [D] |

Open **[?]**:

- Whether general and Special excess are converted separately and added, or summed first.
- Whether it applies to skill, charge attack and chain burst caps. The wording is general; every example is a normal attack.
- Whether excess above a type-specific limit (below) converts. Only the general and Special limits are named.
- Whether buffs, support passives or sub auras count towards the 20%. The wording speaks of skills in the grid.
- How it meets the second reduction on skill damage.

## Critical damage

- Excess critical rate raises the damage of critical hits that come from weapon-skill critical rate. The base multiplier is 50%, and the page gives `50% + (critical Overskill × 0.5)` [S].
- **Open [?]:** whether "critical Overskill" in that formula is the raw excess, which matches the 1% → 0.5% rate, or the already converted value, which would halve it twice. The formula as written and the rate agree only in the first reading [D].
- **Open [?]:** whether excess of "critical (Sp.)" counts.

## HP amplifier

- Multiplies the HP boost itself, so max HP can pass the usual weapon-skill limit [S].
- Below 20% excess there is nothing. From 20% on it converts at 20:1, fractions included [S]. The 20% limit therefore needs 400% excess [D].

## Added hit

- A chance of one extra hit worth 20% of the normal attack that triggered it [S].
- It counts as a normal attack, so bonus damage and supplemental damage apply [S].
- It happens on the last hit of a multiattack, never on a single attack, and is one hit even with flurry [S].
- The 1% minimum is reached by about 2.667% excess DA, 1.667% excess TA, or a mix of the two [S].

## Related weapon-skill limits [S]

| Boost | Limit | Note |
| --- | --- | --- |
| DMG cap | 20% | Buffs, extended mastery, support skills and Archangel sub auras add on top |
| DMG cap (Special) | 20% | Separate limit |
| Normal attack DMG cap | 20% | |
| Skill DMG cap | 100% | Adds to general cap up |
| C.A. DMG cap | 100% | Adds to general cap up |
| Chain burst DMG cap | 100% | |

"Special C.A. DMG cap" (30%) raises the hard cap for charge attacks and is unrelated to "DMG cap (Special)".

## Interaction with other modifiers

- Order [S]: raw damage ÷ DEF, then the soft cap (where cap up and penetration act), then amplification, then supplemental. Amplification and supplemental are therefore not limited by the soft cap.
- The special cap is the last step for skills and charge attacks. For normal attacks it comes before supplemental and "DMG Taken Amplified" [S].
- Skill damage has a second reduction for multipliers of 600% and below [S]. Whether cap up or penetration moves its thresholds is open [?].
- **Unresolved:** the two formula pages do not describe amplification the same way. One adds the other sources to the highest Seraphic boost; the detailed page multiplies the Seraphic boost after "DMG Taken Amplified". They may describe different sources.

## What SIERO does today

As of 2026-12-26, on `engineering/inventory-teams`:

- No Overskill is evaluated.
- The engine adds every damage cap source and trims the total at 70%, without the 20% weapon-skill limit, so a grid above 20% from weapons is overcounted.
- The pack's `damage_cap` effects do not say general or Special. Telling them apart needs a pack field, agreed between data and engine first.

The roadmap requirement is in `docs/p5-contract.md` on that branch.
