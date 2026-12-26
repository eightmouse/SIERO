# P5 presentation mapping

Where everything the [evaluation contract](p5-contract.md#p52-evaluation-evidence) reports belongs on screen, and how it reads. I approved it on 23 December 2026. Step 1 of the [order of work](#order-of-work) is implemented. The other steps are not, so the sections below describe the target and not today's screens.

[presentation.ts](../src/lib/presentation.ts) holds the decision for every entry, with its words or the reason it stays hidden. This document explains the rules behind them. The numbers come from the 42 results the app could produce at `ec6f83c`: seven encounters, three strategies, the desktop sample and the confirmed P4 test inventories.

## What the results contain

- A team has 52 to 78 effects, and about two in five are never evaluated or not supported. Listing them all would bury the useful ones.
- 13 to 22 skills and auras per team have no known mechanic, so no total is ever known to be complete.
- The limitations are 6 to 15 sentences. Many repeat what the raid's needs already say, and qualification builds show raw item ids.
- With the rules below, Details has 6 to 9 statistics, up to 4 names under "not calculated yet", and 3 to 5 limitations. One line about unevaluated skills and auras is added to those.

## Where things go

| Place | Answers |
| --- | --- |
| **Details** | What are this team's numbers? |
| **Reasoning** | Why this team, and what does each member bring? |
| **Context** | What exactly does this skill, weapon or aura do here? Opens from a statistic, a piece or a need |
| **Limitations** | What could make this result wrong or incomplete? |
| **Internal** | Not displayed. Each has its reason in `presentation.ts` |

Each fact has one home. A raid need that SIERO can't check says so on the need, and not again in the limitations.

## How a value reads

| Kind | Looks like | Words |
| --- | --- | --- |
| Calculated | 194.4% | No mark |
| Estimate | ≈3% | "estimate" |
| Upper bound | ≤40% | "at most" |
| Conditional | ◆ after the name | "depends on the battle" |
| Partial | ◐ after the name (new) | "only part is counted" |
| Unavailable | — | "not calculated yet" |

- `null` is always "—", never 0. An evaluated 0 is hidden only if nothing else about it is open: a skill that gives 0% at full HP, or a total with an effect left out, stays visible.
- A statistic has one mark. ◐ comes before ◆, and the opened statistic shows both where they belong. ≈ and ≤ are part of the number.
- One decimal at most. Estimates and upper bounds are whole numbers.
- Nothing is called complete, met, guaranteed or safe. `no_known_gaps` has no mark and no praise.
- Counts of effects are never shown as a score, and there are no percentages of coverage.
- "SIERO counts one of these" is about SIERO. Only `stronger_same_kind` may be worded as a rule of the game.
- An abbreviation or a mark always has its full words for hover, keyboard focus and screen readers.

## Hierarchy and interaction

Three steps, each optional: the page, one click for the explanation, one more for the limitations. No new screens, panels or windows.

### Details

1. **Estimated DMG, damage to the weak element, Max HP.** They stay "—".
2. **Weapon skill enhancements.** The Ω and normal totals first, then who contributes. The engine now reports the total, so the contributors no longer stand alone.
3. **Weapon skill boosts.** The same grid. A statistic is a button that opens its sources in place, below its row. Equal copies are one line with "×3" and the value of each. Nothing is added up by the interface.
4. **On this team, not calculated yet.** Names only, such as C.A. DMG cap, so a weapon's skill doesn't vanish without a word.
5. **One line about unevaluated skills and auras**, which opens the limitations.

The caption says what the numbers stand for: 100% HP, elemental superiority, and charge attacks if they are off.

### Reasoning

The slip, the pieces, the stamp and the thread stay as they are.

- **What this raid needs** comes from `checks`. It names what is in the kit and what the raid asks for. The header says that it counts the whole kit and not one turn. Raid effects look different from needs.
- **What a member brings** comes from their effects. Skills that aren't counted are one line that opens the explanation.
- **How SIERO judged it** replaces "Weights unavailable" with two rows: what the team needed, and what was weighed. This is about whole mechanics. It never ranks pieces and never says that one decided the choice.
- **Weaknesses of the team**, such as nobody filling the charge bars of all allies, belong here and not in the limitations. So does what the player has to arrange: a friend's summon or an empty sub aura slot.

### Context

The panel that opens from a weapon, summon or character has the same groups everywhere: **Counted**, **Depends on the battle**, **Not counted**. Each entry names the skill, then the effect, the value, and a reason if it counts less. Everything unread is one line of names.

### Limitations

Three groups: on this team, other teams may be better, never part of a result. The last one is the same for every team and is a single paragraph.

## Wording

The 15,376 English skill, aura and class texts in the pack settle most terms. SIERO uses its own word only where no text gives a short name.

- "Echo" becomes **Bonus DMG**. The texts use "bonus DMG" and "bonus damage" hundreds of times, and "echo" four times.
- "Party" becomes **all allies**, and "reserve" becomes **sub ally**.
- "Advantage" becomes **elemental superiority**.
- "Family boost" becomes a boost to that series' weapon skills: "This raid boosts Oceansoul's weapon skills by 60%."
- "Encounter" becomes **raid**, "actors" become **members**, and "hits per normal attack" becomes **Flurry**.

The engine's sentences get their words in `src/lib/words.ts`. Numbers, names and limits stay as reported, and a sentence without words is shown as the engine wrote it. `check-presentation.mjs` fails on one.

The texts are transcribed, not read from the game. None of these terms is confirmed against the English client yet.

## Stays hidden

Counts per status, overall coverage, credit, ids, positions, the contract version, influence on a single effect, and notes for reviewers. The overall coverage is "partial" for every team today, so it would tell a player nothing. Influence on one effect repeats its mechanic and would look like the worth of a weapon.

Three existing choices would change too, once the new evidence replaces them:

- `limits` and the parsed sentences in `appraisal.ts` give way to `notices` and `checks`.
- "Expected critical bonus" moves into the opened critical hit rate, which is the number players know.
- "Wiki test inventory" becomes "Test inventory".

## Equipment HP and combined ATK modifier

Both arrive with P5.3. The engine doesn't report them yet, so neither has an entry in `presentation.ts`.

- **Equipment HP** goes in Details beside Equip. ATK, as "Equip. HP". It covers the same pieces as Equip. ATK: the ten weapons, the main summon and the four stat subs, without the friend's summon and the two aura slots. Its explanation says "HP of the weapons and summons. Not the character's Max HP." Max HP keeps its own place and stays "—" until it is calculated.
- **Combined ATK modifier** appears only in the explanation that opens from an ATK total. It is never in the Details list and never called a multiplier of damage. The explanation says:
  - "Normal, Ω, EX, Odious and elemental ATK, Stamina and Enmity multiplied together."
  - "Critical hits, damage caps, the foe's DEF and the character's own ATK aren't included. This isn't a damage estimate."
- **The DMG cap total is marked incomplete** wherever it appears: in Details for generated and Proven teams, in the comparison of pieces and in the summary of a Proven grid. The engine adds up weapon skills, the main and support auras and the strongest sub aura, without the game's limit of 20% from weapon skills. It leaves out character skills, overskills and Damage Cap Penetration, and for Proven teams the sub summons as well. So the total can be too low or too high. Caps for charge attacks, skills and chain bursts have no total and no mark. What one piece gives, such as a sub aura, keeps its value. The mark goes when the engine applies those rules.
  - "Only part of this is counted", with ◐, if any of these totals is partial. If one isn't calculated, neither is this.

The Team Building Engineer confirmed both scopes on 23 December 2026. Either value is empty if one of its inputs is missing. I check the wording again when the rows arrive.

## What it needs from the engine

| Milestone | Dependency | Until then |
| --- | --- | --- |
| Open | Strategy, synergy and equipment reasons are still sentences ("3 of 3 active allies supply a strategy tool"). They need codes with members and values | Team fit names what was needed, from `influence`. The old sentences stay in the dialog |
| Open | Raid effects in `clause` are free text ("Heavy", "buff loss") | Shown as written |
| Open | Reasons in Proven teams name the source of the teams ("wiki teams use them for the same slot", `proven.rs`) or an owned option | The interface rewords these phrases (`because` in `current.svelte.ts`) until the engine does |
| P5.3 | New or changed weapon and summon mechanics, and battle conditions from skill texts | A mechanic that becomes calculated moves from "not calculated yet" into the grid. New condition kinds need a sentence each |
| P5.3 | More statistics from supported inputs | Each takes a place that exists, or the "—" it fills |
| P5.4 | What one piece is worth, why it was chosen and which upgrades it needs | "Why this piece was chosen isn't reported yet" |
| P5.3 | Details rows for a sub aura that boosts weapon skills ("Sub · Name · normal weapon skills"), in personal results only. The contract lists them since `6fe7b2f` | Shown in Details as "Sub summon", with the contributors under "Weapon skill enhancements" |
| P5.7 | Characters the player doesn't own and equipment suggestions. Each kind needs its own look | Nothing. None is decided yet |
| P5.5 | More skills read, raid effects as codes | Raid effects are shown as written |
| P5.6 | Results from the player's Inventory, which have more fields around the team | `standing` has its wording here and the look of the Inventory, but no place in the app yet |

None of these contracts is assumed. The places above work with version 3 as it is.

### Reference example for equipment reasons

For a later refinement of the P5.4 screens, not started. The explanation of a weapon or summon should say, in a digestible way:

1. why the piece benefits this particular team
2. why a seemingly stronger piece the player owns wasn't chosen
3. which of that piece's skills apply here and which are inactive
4. under what conditions it could become the better choice

It keeps three things apart: what SIERO evaluated as better, what could be better under a condition, and what SIERO can't evaluate yet. It is short by default, with the mechanical evidence on demand.

The example is a team for Tiamat Aura Omega (Impossible) in which nobody uses a sabre. SIERO chose Sword of Valorblaze over an Earth Ultima Sword. The measurements are in the engine's review notes in `p5-contract.md`, on `engineering/inventory-teams` until that is merged.

| Part | In the example | Today |
| --- | --- | --- |
| Why this piece | Its Normal ATK and HP reach every Fire ally and are raised by the auras | The change of ATK and HP without it, and the totals that change. Not who benefits |
| Why not the other | With the Ultima the ATK estimate is 7.5% lower and the HP boost 12 points | Shown, if the Ultima is among the three best alternatives |
| Its skills | Gladius Rubell gives nothing, because nobody uses a sabre. Fulgor Impetus counts, but only the higher amplification applies: 25% against 23%. Scandere Facultas isn't counted | Not shown. `worth` has no state for each skill of an alternative |
| When it could be better | Evaluated: with three or four sabre users SIERO chose the Ultima in all 20 test teams. Conditional: a team that reaches its damage caps | Not shown. The engine doesn't report conditions |
| What SIERO can't tell | Whether this team reaches its caps | Only the general sentence that the ATK estimate doesn't count damage caps |

Before the last three rows can be shown, the engine has to report the state of each skill of an alternative with its reason, and the conditions it evaluated. That is a contract change and needs approval first. The interface doesn't work out either from skill texts or from the party. The counts of test teams are evidence for this document and don't belong on a screen.

## Order of work

Each step can be reviewed and shipped on its own. The first four don't wait for P5.3.

1. **Words and places.** Done. Every code has its place and words in `presentation.ts`, and today's screens use the approved terms. Limitations are written from `notices`. A limitation whose place is on a raid need keeps the engine's sentence until step 3, so nothing disappears.
2. **Details.** Totals, marks, opened statistics and what isn't calculated yet.
3. **Raid needs and limitations.** From `checks` and `notices`. The sentence parsing goes away.
4. **Explanations** for weapons, summons and characters, and "How SIERO judged it".
5. **After each P5.3 checkpoint:** places for new codes, and the 42 results again.
6. **P5.4 and P5.5:** reasons, alternatives and encounter needs, when their contracts are accepted.
7. **P5.6:** Inventory results. Built, and waiting for my acceptance. See [Teams from the player's Inventory](#teams-from-the-players-inventory).

A step is done when the script passes on all 42 results, every value matches the engine's, and all four looks hold at 960×540 and 1280×720 with mouse and keyboard.

## Checkpoints

**Step 1** was accepted at `1327ac1` and merged with the engine at `7af2541`, which has P5.3 checkpoints A and B. P5.3 itself isn't accepted yet. The check, the type check and the desktop walkthrough passed on the merged state with 42 results from that engine. The walkthrough ran in a browser with those results. The desktop app itself still has to be verified before an integrated release.

**Proven team corrections** are separate from the steps above. They remove what the Proven screens claimed without a source:

- **Ownership.** `Kept`, `Swapped`, `Open` and the options come from the engine's test inventory (`sample_collection`), so they never say what a player owns. The screens call them recorded pieces and stand-ins. Only the registered Inventory says what is owned, by item and number of copies. Stars and levels aren't compared, a friend's summon isn't counted, and nothing is shown when the Inventory can't be read.
- **Damage.** `ProvenTeam.damage` only breaks ties, with assumed stats, and is empty for every recorded team in the current catalog. No screen shows it. There is no damage reported by a source either. Showing one of them needs its own field and the evaluator's confirmation.
- **Grid totals.** When `grid_stats` is empty, Reasoning and Details say why (`gridGap`). The engine reports no reason, so the text only names a cause the team itself shows. In the current catalog, every other case is a main or friend's aura that SIERO can't evaluate.
- **Placeholders.** The weights, the Full Auto stamp, the appraisal number and the fake "Saved" message are gone. A recorded team has a "Recorded Team" stamp and a line about where it comes from. The sample design in the browser preview keeps its sample content.

The corrections were accepted at `80d171b` and merged at `4c5ae40` with the engine at `7e02e90`. On the merged state, the check passed with 42 results from that engine, and so did the type check and the build. The generated walkthroughs passed for the sample teams at both sizes and for the 21 P4 results at 1280×720. Six Proven compositions from the same engine were read on every Team screen, with and without grid totals. No recorded team has a damage number or keeps every piece, so those two cases were simulated. All of this ran in a browser. The desktop app itself still has to be verified before an integrated release.

These are still needed. None of them is started, and each needs its own authorization:

| Requirement | Who | Until then |
| --- | --- | --- |
| Fit Proven teams to the player's own Inventory, with physical copies and the progression that matters | Team Building, with Collection Systems for the Inventory and the interface for the result | Stand-ins from the test inventory, and a count of registered copies |
| Keep damage reported by a source apart from damage SIERO evaluates, each in its own field with its origin | Data Engineering for the source, Team Building for the evaluation | No damage is shown for Proven teams. An estimate also needs Team Building to establish that it is valid and how to present it |
| **Required before the public alpha:** one notice on Proven screens for everything left out of a total, with the piece, the effect and the reason. See "Left out of a Proven total" | Team Building for the data in Proven results, the interface for its place | A Proven total leaves the effect out without saying so. Generated teams name weapons with an unrated downside under the limitations |
| Reasons in player terms from the engine, best as codes | Team Building | `because` rewords "wiki teams", "the wiki's own pick" and "owned option". `referenceTeam` compares the exact text "the wiki's own pick", so both change together |
| Verify the actual desktop app | Interface | Checked in a browser with engine results. Required before an integrated release is qualified |

### Teams from the player's Inventory

The [contract](p5-contract.md#teams-from-the-registered-inventory) is the engine's. Its words are in [personal.ts](../src/lib/personal.ts).

| What | Where |
| --- | --- |
| Class and class skills | SIERO's pick. Raids asks for a strategy only. One the player hasn't confirmed reads "Unlock not confirmed" and is asked about on Party: "I have it" keeps the team, "I don't" builds another one without it |
| Friend's summon | "Borrow from a friend" on Party, never as owned and never as certain to be in the support list. Others that work are listed, each with "Build with this one" |
| "Your Inventory" and the number of assumed pieces | Team header. It opens what the team rests on: the class and skills, what isn't confirmed, the friend's summon and others that work, how much was compared, classes SIERO can't tell apart, each assumed value, and every copy SIERO can't use with the reason |
| An assumed piece | "Assumed" on its card, and its values where the piece is explained |
| A drawback that differs from copy to copy | The team names all such weapons in one sentence: under the limitations, in Details and on Proven teams. Party says so on the limitations card, and the weapon has a "!" in Selected equipment. Its own explanation and that of an alternative say that the weapon may be worth less than it looks. The engine names the weapons |
| A comparison with a drawback left out on either side | The verdict has ", not settled" behind it. That includes a boost left out for a downside SIERO can't rate. A drawback the engine counts, such as less max HP, is in the totals and has no mark |
| A copy that has to stay in the team | "It has to stay in the team." What could take its place is listed apart, under "Only if it didn't have to stay", and never gets the arrow for a better piece. The app has no way to ask for this yet |
| A weapon skill the player hasn't chosen | "Check skills" on its card. Its details name each skill as "yours", "SIERO's pick" or "not counted". "It has these" saves the picked ones and keeps the team, "It has others" leads to the Inventory. Never called the best skill, and always with the warning that the weapon may have one with a drawback |
| Why a weapon or summon is in the team | Where the piece is explained, from `worth` in its copy: what happens without it, up to three other pieces of the player's with what they change, how many were compared, and what an upgrade changes. An entry with a better alternative has an arrow. `attack` is always "the ATK estimate", never damage. "SIERO finds no working team without it" is never shortened to "required". The closing line says that only one piece was changed at a time The comparison says that the ATK estimate doesn't count damage caps, because a cap that isn't in `totals`, such as the normal attack cap of an Ultima, would go unnoticed otherwise. A summon in positions 2 to 5 without a counted sub aura says that only its ATK and HP count there. |
| A character's passive for weapon skills | Reasoning, under what the character brings, for front characters and sub allies. A passive that isn't counted because nothing confirms that it adds up with another one says so. A passive without a matching weapon isn't listed. Details lists the counted values as "Characters" |
| Other characters for a front place | Reasoning, "Others you could use": up to three portraits with how the team would be, and a window with what gets better or worse, the tools the team gains and loses, and what the weapons and summons give. It says that a character's own damage isn't compared and that a tool's timing isn't known. Reserve characters and the class keep "Alternatives not evaluated". The grid and the summons point to Grid & summons |
| What the raid asks for, with its timing | Reasoning, "What this raid needs", from `needs` in the [encounter contract](encounter-needs.md). The words are in [encounter.ts](../src/lib/encounter.ts). Up to three needs the skills can be compared with are in front, and those the team lacks stay there first. A need takes the place of the check it links to, so a damage check keeps its tile and gets its timing. Other damage goals and conditions SIERO couldn't read are behind "more". A skill that counts with a part of it names the part SIERO leaves out, and never as something it needs. The window has one need open: when it comes, up to three skills with their cooldown and condition, whether there is another way, and what SIERO can't tell. It never says that a skill will be ready, and gives no advice to hold one back. Without evidence for a raid, the panel stays as it was |
| No team | Its own title, reason and next step. A missing item, a missing statement and a search that ended early never read alike |
| A team from before a change | "Out of date" in the header, with a button to build again. The old team stays until then |

- The standard SIERO never shows a sample team, not after a refusal and not while it loads. A private review build can switch to the test inventory in Raids.
- `text` in a refusal is a diagnostic. No screen shows it.
- A copy with several reasons shows one. `no_readable_skill` comes first, because it stands for the others.

### Left out of a Proven total

One notice covers every effect that is omitted, unsupported or not evaluated. It isn't on a screen yet.

| Reason | What a player reads |
| --- | --- |
| A downside SIERO can't rate | "Some boosts from {name} aren't counted, because SIERO can't rate their downside." |
| An amount SIERO doesn't have | "{effect} from {name} isn't included, because SIERO doesn't have its amount." It never says that no amount exists or was published |
| Supplemental DMG that depends on the foe's max HP, as with the six Grand weapons in [the contract](p5-contract.md) | "Supplemental DMG from {name} isn't included, because it depends on the foe's max HP and SIERO can't calculate that yet." |
| Any other effect SIERO doesn't support or didn't evaluate | Needs its own words once Team Building's data names the reason |

A total can be in one of three states, and they must never look alike:

- **Evaluated as zero.** Everything that belongs to it was evaluated and it comes to 0. Only this reads as "0%" without a notice.
- **Incomplete.** Something was left out. The number is what SIERO could count, and the notice says what is missing. That includes a "+0%" which is only 0 because the boost was left out.
- **Unavailable.** Nothing could be evaluated. It reads "—", never 0 and never as a row that is silently gone.

The Proven results can't tell these apart today. An unknown amount has no row at all, and a boost left out for its downside can leave "+0%". So the state has to come from the engine. The interface doesn't work it out from a missing row or a zero.

### Weapons SIERO can't use yet

| Reason in the engine | What a player reads |
| --- | --- |
| `unread_skills` | "SIERO can't evaluate all of this weapon's skills yet, so it isn't used in teams. That says nothing about how good it is." |
| `skill_condition` | "One of this weapon's skills has a condition SIERO can't check yet, so it isn't used in teams. That says nothing about how good it is." |
| `no_readable_skill` | "SIERO can't evaluate any skill of this weapon yet, so it isn't used in teams. That says nothing about how good it is." |

A weapon with `no_readable_skill` gets that sentence only, even if it has another of these reasons. These reasons come with each copy of the player's Inventory. The evaluation contract's notice `no_readable_skill` is a separate one, about a character in the team.

## Keeping it current

The engine adds codes as `pending`. Whoever decides one writes its place and words, or the reason it stays hidden. In `FIELDS`, `planned` means that the place is approved and no screen shows it yet. When a step puts it on screen, it becomes the place itself.

`node scripts/check-presentation.mjs` reports both numbers. It counts fields, codes and Details labels. With `--decided`, it fails while anything is `pending`.
