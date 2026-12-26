# Encounter needs and timing (P5.5, step 4)

**State: draft of 2026-12-26, agreed by the engine and the interface, with the evidence part still to be agreed by Data Engineering. Nobody builds before that.** Approved for explanations only. Rankings, choices and refusals stay exactly as they are. Ranking by damage caps and Overskills are separate work. A catalog with this evidence is a candidate until I approve it.

It answers, for the team shown: what does this raid ask for, when, which abilities in the team fit, how soon can they be used again, and what could stop them. It says what fits. It never says that something will be ready, land or succeed.

## Evidence in the catalog (Data Engineering)

One row in `meta` with the key `encounter_timing`, so the schema version stays. The composition facts, which decide the ranking, don't change. An app that doesn't know the row ignores it, and without the row the app shows what it shows today. A reader ignores it if `built_at` differs from `meta.built_at`. The form is Data Engineering's proposal of 2026-12-26 with the additions marked **+**.

```json
{"version": 1, "built_at": "...",
 "raids": {"atum-impossible": {
   "page": {"title": "...", "sha256": "...", "observed_at": "..."}, "state": "present",
   "enemies": [{"phase": 1, "name": "Atum", "boss": true,
     "immunities": [{"effect": "Blind", "state": "immune"}],
     "triggers": [{"id": "atum-impossible/1/0/t1", "at": {"kind": "hp_pct", "value": 70}, "special": "Thueban"}],
     "specials": [{"name": "Thueban", "cancel": {"state": "present", "within": "before_next_action",
       "any": [{"kind": "debuffs_landed", "amount": 5}], "text": "Land 5 debuffs"}}],
     "standing": []}]}},
 "skills": {"3040000000:skill:1": {
   "gives": [{"kind": "debuffs_landed", "statuses": ["atk down"]}],
   "cooldown": {"state": "present", "steps": [{"level": 0, "turns": 7}, {"level": 55, "turns": 6}], "initial_wait": null, "once": false, "linked": false},
   "conditions": {"state": "present", "list": []}}}}
```

| Part | Rule |
| --- | --- |
| States | `present`, `unpublished` (the checked page has no statement, never "none required"), `not_acquired`, `conflicting` (all values kept), `not_calculated` (the text is kept and not structured) |
| `at.kind` | `battle_start`, `hp_pct`, `hp_range`, `on_cancel`, `charge_full`, `other`. A trigger belongs to a condition only through the name of the special. It is an HP threshold and never a turn |
| `kind` of a goal | `hit_count`, `skill_damage`, `ca_damage`, `damage`, `ca_count`, `chain_burst`, `fated_chain`, `debuffs_landed`, `multiattack_count`, `skill_use`, `dispel`, `specific_debuff`, `other`, **+** `skill_hits`, `normal_hits`, `turns` |
| `cancel.any` **+** | Goals of which any one is enough, such as "3,000,000 DMG or after 4 turns". Different kinds are never added together |
| `within` **+** | `before_next_action`, `one_turn` or `not_stated` |
| `standing` **+** | Conditions that are always open, such as those of an Essentia, in the same form as `cancel` |
| `immunities` | `immune`, `not_immune`, `varies` or `unknown` |
| `cooldown.steps` **+** | Turns by the level from which they hold, because some skills improve twice. `initial_wait` is the wait at the start of the battle, `once` that there is no second use, `linked` that it shares its cooldown |
| `gives` **+** | What the skill does towards one of the goals, read like the composition facts. It also covers skills that the facts leave out because of a requirement |
| `conditions` | Each with `kind` (`resource`, `charge_bar`, `hp`, `status`, `form`, `turn`, `position`, `chance`, `text`), its `text`, and `amount` where the text plainly states one. An empty list with `present` means that the text was understood and names none. If it wasn't understood, the state is `not_calculated` |

- Unknown is a state or null, never 0.
- Skills have their usual keys, `<character>:skill:<n>` and `<class>:<skill>`.
- Strategy sections are community advice and aren't read. `raid_enemies.notes` loses status names and isn't used.
- **First version:** the 19 supported encounters. The seven with special checks are compared with their pages by hand, the other twelve are parsed and marked by state. Further raids may be in the row, and the engine doesn't read them.
- What a special inflicts isn't needed yet. The name of the special is.

## Result (engine)

Two additions to `evaluation`, so the contract stays at version 4. `checks` keeps its meaning.

`needs_coverage` is `read`, `partial` if any condition on the page is `not_calculated` or `conflicting`, `none` if the page was read and names no condition, `raid_not_read` if there is no entry for this raid or it is `not_acquired`, or `no_evidence` if the catalog has no such row. A need whose goal isn't structured is listed with its `clause`. `needs` is the list:

| Field | Meaning |
| --- | --- |
| `key`, `within`, `triggers`, `answers_to`, `clause` | From the evidence |
| `goals` | Each goal with `kind`, `amount` and `unit`, and also `listed`, what the abilities that count have together, and `reached` (true, false or null). Both are null if they can't be compared |
| `check` | The index in `checks` of the same requirement, or null. Several needs may link to one check |
| `fit` | See below |
| `with_conditions` | Only for `short` and `only_with_conditions`: whether the goal would be reached if the abilities with conditions counted too. Null if that can't be said |
| `spare` | True if a goal is still reached without any single one of the abilities, null if that can't be said. This is what "more than one way" means |
| `answers` | The abilities of the MC and the front row |
| `limits` | What holds for the whole need |

An ability **counts** for a need if its text was understood and names no condition. A status the foe is immune to never counts, and an ability that only has such statuses doesn't either. One with a condition, or one whose text wasn't understood, never counts. It is listed as a further possibility.

| `fit` | When |
| --- | --- |
| `enough_listed` | At least one goal is reached if each ability that counts is used once and works |
| `short` | Some count, and no goal is reached |
| `some_listed` | There are abilities, but nothing that can be compared with a goal |
| `only_with_conditions` | None counts, and at least one has a known condition |
| `none_listed` | No ability at all |
| `not_calculated` | There are only damage goals. SIERO doesn't calculate damage |

Each answer has `source`, `amount` with its unit, `cooldown`, `ready_in`, `once`, `linked`, `conditions`, `counts`, `essential`, `also_for` and `limits`.

- `essential` is true if no goal is reached without this ability while one is with it, and null if that can't be said.
- `also_for` has the keys of the other needs of this raid that the ability also answers.
- `cooldown` is the one at the level the copy is evaluated with.
- **Order:** abilities that count, then those with conditions, then those whose text wasn't understood. Within each, the larger amount, the shorter cooldown with unknown ones last, the MC before the front row, and the place in the team. It is an order for reading and no advice on what to use first.
- `limits` of an answer: `cooldown_not_known`, `delayed_at_start`, `one_use`, `linked_cooldown`, `has_condition`, `conditions_not_read`, `level_assumed`, `unlock_not_confirmed`, `foe_immune`, `immunity_not_known`.
- `limits` of a need: `timing_not_verified` always, `landing_not_verified` for debuffs, `trigger_not_stated`, and `other_ways_not_counted`, because normal attacks, charge attacks, summon calls and reserves can help too.

**Needs and checks can disagree.** A check has one number per raid, from the facts the ranking uses. A need has its own evidence. The interface shows the need in place of the check it links to. A test lists every pair that disagrees, with the reason, for the supported raids.

**Never in the result:** whether an ability is ready at a trigger, how many turns pass between two triggers, a chance of success, or a score.

**Shown to be harmless:** the same requests with and without the evidence give the same teams, order, ranking values and refusals. Only `needs` differs. That is a permanent test.

## Presentation (interface)

- Reasoning gets at most a few short lines, only for needs of this raid that the team can do something about or clearly can't. The rest goes behind "more". It isn't a raid guide.
- A line has the need, when it comes, and who can answer it. The first three answers are the main ones. Cooldowns, requirements and limits follow on demand.
- Example: "At 70% HP: land 5 debuffs before Atum's next action. Your team lists 6, from Noire and Vane. After use they take 6 and 7 turns to come back." Below it, if one is essential: "Without Noire's skill, the rest isn't enough."
- No advice to hold an ability back, because it may be needed elsewhere.
- Words such as "can", "fits" and "lists", never "will", "guarantees" or "ready at 70%". That timing isn't verified is said once per screen.
- `short` and `none_listed` say that SIERO found no fitting ability, not that the raid can't be cleared.
- Damage goals are behind "more". If a raid has only those, the short text says that SIERO doesn't calculate damage.
- With `needs_coverage` `none`: "SIERO knows of no such conditions for this raid." With `raid_not_read` and `no_evidence` nothing new appears, and never "no requirements". Screens name no page or source.

## Open questions

1. **DE:** does "Hit the foe 20 times" (`hit_count`) count normal attacks? Does the same debuff from two characters count twice for "Land 5 debuffs"? Today's facts count skill hits and different statuses. If the sources don't say, both stay limits.
