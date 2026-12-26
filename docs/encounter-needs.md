# Encounter needs and timing (P5.5, step 4)

**State: draft of 2026-12-26, to be agreed by Data Engineering, the engine and the interface before anyone builds.** Approved for explanations only. Rankings, choices and refusals stay exactly as they are. Ranking by damage caps and Overskills are separate work. A catalog with this evidence is a candidate until I approve it.

It answers, for the team shown: what does this raid ask for, when, which abilities in the team fit, how soon can they be used again, and what could stop them. It says what fits. It never says that something will be ready, land or succeed.

## Evidence in the catalog (Data Engineering)

One row in `meta` with the key `encounter_needs`, so the schema version stays. The composition facts, which decide the ranking, don't change. An app that doesn't know the row ignores it, and without the row the app shows what it shows today. A reader ignores it if `built_at` differs from `meta.built_at`.

```json
{"version": 1, "built_at": "...",
 "raids": {"atum-impossible": {
   "page": "<sha256 of the saved page>", "coverage": "read",
   "needs": [{"key": "thueban", "kind": "debuffs", "goals": [{"kind": "debuffs", "amount": 5, "unit": "statuses"}],
     "within": "before_next_action", "answers_to": "Thueban", "clause": "Land 5 debuffs",
     "triggers": [{"kind": "hp", "hp": 70, "phase": 1}]}]}},
 "abilities": {"3040000000:skill:1": {
   "gives": [{"kind": "debuffs", "statuses": ["atk down"], "foes": "one"}],
   "cooldown": [{"level": 0, "turns": 7}, {"level": 55, "turns": 6}],
   "ready_in": null, "once": false, "linked": false, "conditions": []}}}
```

**Raids.** The supported encounters come first. Saved pages only, no new downloads.

| Field | Rule |
| --- | --- |
| `coverage` | `read`: every condition on the page is in `needs`. `partial`: some text wasn't understood. `none`: the page has no such condition. A raid without an entry wasn't read. The four are never mixed up |
| `goals` | One goal, or several of which any one is enough ("30 hits of normal attacks or 30 hits of skills"). Different kinds are never added together |
| `kind` | `damage`, `charge_attack_damage`, `hits`, `skill_hits`, `skill_uses`, `normal_hits`, `charge_attacks`, `debuffs`, `dispels`, `turns` |
| `within` | `before_next_action`, `one_turn`, or `not_stated` |
| `triggers` | `hp` with the percentage and the phase, `standing` (always open, such as an Essentia), `phase_start`, `charge_diamonds`, `turn`, or `not_stated`. A trigger is written only if the page links it to this condition by name. Phenex has none on Atum's page, so it is `not_stated` |
| `clause` | The page's own short wording |

**Abilities.** Under the keys the facts already use (`<character>:skill:<n>`, `<class>:<skill>`), for everything that gives one of the kinds above or protection.

- `cooldown` lists the turns by the level from which they hold. `ready_in` is the cooldown at the start of the battle, `once` means that it can't be used again, and `linked` that it shares its cooldown with others.
- `conditions` lists what the ability needs, as `{kind, text, amount}`: `resource`, `charge_bar`, `hp`, `status`, `form`, `turn`, `position`, `chance` or `text`. Skills that the ranking leaves out for such a requirement belong here too, **with** the requirement.
- Unknown is null, or a missing entry. It is never 0, "no cooldown" or "no condition". An empty `conditions` list means that the text was read and names none.

## Result (engine)

A new list `evaluation.needs`. It is an addition, so the contract stays at version 4. `checks` keeps its meaning.

| Field | Meaning |
| --- | --- |
| `kind`, `goals`, `within`, `triggers`, `clause` | From the evidence |
| `check` | The index in `checks` of the same requirement, or null |
| `fit` | `enough_listed`: the abilities listed reach the goal together if each is used once and works. `short`: they don't. `some_listed`: there are some, and the goal can't be compared with them. `none_listed`. `not_calculated`: a damage goal |
| `spare` | True if the goal is still reached without any single one of them, null if that can't be said. This is what "more than one way" means |
| `answers` | The abilities of the MC and the front row, the most helpful first |
| `limits` | What holds for the whole need |

Each answer has `source`, `amount` with its unit, `cooldown`, `ready_in`, `once`, `linked`, `conditions`, `counted` and `limits`.

- `cooldown` is the one at the level the copy is evaluated with. `level_assumed` is among the limits if nobody confirmed that level.
- `counted` is false if the ranking doesn't use the ability for this, mostly because it has a requirement. Only answers without conditions count for `fit` and `spare`. The others are extra possibilities.
- `limits` of an answer: `cooldown_not_known`, `delayed_at_start`, `one_use`, `linked_cooldown`, `has_condition`, `level_assumed`, `conditions_not_read`.
- `limits` of a need: `timing_not_verified` always, `landing_not_verified` for debuffs, `trigger_not_stated`, `same_ability_other_need` if an answer also serves another need of this raid, and `other_ways_not_counted`, because normal attacks, charge attacks, summon calls and reserves can help too.

**Never in the result:** whether an ability is ready at a trigger, how many turns pass between two triggers, a chance of success, or a score.

**Shown to be harmless:** the same requests with and without the evidence give the same teams, order, ranking values and refusals. Only `needs` differs. That is a permanent test.

## Presentation (interface)

- Reasoning gets at most a few short lines, only for needs of this raid that the team can do something about or clearly can't. The rest goes behind "more". It isn't a raid guide.
- A line has the need, when it comes, and who can answer it. Cooldowns, requirements and limits follow on demand.
- Example: "At 70% HP, Atum asks for 5 debuffs before its next action. Your team has 6 between two characters. Keep them for it: they take 6 and 7 turns to come back."
- Words such as "can", "fits" and "has", never "will", "guarantees" or "ready at 70%".
- `short` and `none_listed` say that SIERO found no fitting ability, not that the raid can't be cleared.
- Without evidence, nothing new appears, and never "no requirements". That may be said only for `coverage` `none`, and only about conditions on the page.

## Open questions

1. **DE:** does "Hit the foe 20 times" count normal attacks? Does the same debuff from two characters count twice for "Land 5 debuffs"? Today's facts count skill hits and different statuses. If the sources don't say, both stay limits.
2. **DE:** can every trigger be tied to its condition by name in the saved pages of the supported raids?
3. **UI/UX:** are `fit`, `spare` and the ordered answers enough for the short line, or is something missing or too much?
4. **UI/UX:** should damage goals (`not_calculated`) appear at all?
