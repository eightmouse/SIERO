# D2.3 summon aura evidence

This review follows contracts A, B, D–F in [P4.0 v1.0](https://github.com/eightmouse/SIERO/blob/a127a8e009e4ad18e663c10e4b71e7165662a930/docs/p4-contracts.md) and the [P4.1 confirmed inventory handoff](https://github.com/eightmouse/SIERO/blob/48c71da23857b15761f8b177fe0250bc162e3225/docs/p41-progression.md). The `d2.3-review-v1` evidence format is available for P4.2 coordination. Production schema 8, facts v2, inventory and evaluator are unchanged. D2.2's unresolved weapon evidence remains intact.

## Reproduce

Use the primary development pack SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`, original D1/D2.1/D2.2 artifacts and the targeted public responses in `pipeline/out/d23-public`. Each response has an adjacent manifest recording its URL and SHA-256. The report retains the exact page revision, original row/claim markup and source locator. Keep these ignored files with the existing development artifact workflow for offline use.

```powershell
$pack = 'C:/Users/lucam/Desktop/Apps/Siero/pipeline/out/game.sqlite'
python -B -m pipeline.siero_pipeline.d23 --pack $pack --d1 pipeline/out/d1 --d21 pipeline/out/d21-final --d22 pipeline/out/d22-validated --public pipeline/out/d23-public --out pipeline/out/d23-checkpoint
python -B -m unittest discover -s pipeline/tests -t .
```

The optional `--fetch` flag retrieves only the eight named missing public pages through `PermittedSource`, which checks the current robots policy, observes request spacing and stops on access failures. The original frozen Cargo snapshots and D1/D2 artifacts were reused. The source gap was explicit level/star headings and role/stacking notes, which were absent from the summon Cargo responses. Acquisition was limited to six individually identified summons and the two general reference pages; no restricted APIs were accessed. Reuse saved HTML to reproduce the checkpoint, since current page revisions can differ.

Two different hash seeds produced byte-identical artifacts:

- `evidence.json` (3,805,050 bytes), SHA-256 `8231e4d82d6b23804fb837d81c295aa32efbaa634e20089612be9fe6bbc66f8a`.
- `fixtures.json` (242,281 bytes), SHA-256 `dc6fbd6c34baff52cee9f2255126a079e6e176cab1442b8ec6805a2b54f6d3f7`.

## Coverage and new source evidence

All 429 locally cataloged summons have five main and five sub source fields independently recorded (1,276 populated, 3,014 blank), plus the original stat fields. Element counts are Fire 69, Water 70, Earth 68, Wind 78, Light 74 and Dark 70. The review recognizes 698 source-stated clause observations, 18 upper-bound-only clauses, three unresolved turn-dependent clauses, and retains 1,134 unresolved and 19 call-related deferred clauses. A source-stated value does not establish applicability, stacking or evaluator support. Original source markup is retained even when a clause is unresolved.

The six item pages yielded 21 exact level-labelled HP/ATK observations and 30 explicitly labelled aura states. Stat values and aura states remain separate. Fourteen parallel endpoint pairings are review candidates, not automatically accepted uncap-to-level-cap mappings. Explicit level-qualified state links exist for Bahamut at level 250, while it has no published stat samples at levels 210–240 in these pages. The other 423 catalog items have no identified individual page-level progression evidence in this checkpoint. Duplicate equal-valued Cargo fields are preserved as competing locators; source page headings and tooltip evidence distinguish them where possible.

| Example | Source-backed observation |
| --- | --- |
| Macula Marius | Level 100 ATK 1880, HP 796, 0★ 50% Water ATK, 3★ 80%, 4★ additionally Water HP 20%. P4.1's confirmed observed profile remains valid. [Page, rev. 996433](https://gbf.wiki/Macula_Marius_(Summon)) |
| The Devil | 3★ Fire sub HP 20%; 4/5★ 30%; competing HP sub auras take only the highest. [Page, rev. 810442](https://gbf.wiki/The_Devil_(SSR)) |
| The Sun | 3★ 7%, 4/5★ 10% Fire allies' damage against Wind foes. The main aura is turn-dependent, with a 5★ maximum of 30% TA and 50% DA. It has an explicit stacking exception with Sword of Michael's Blessing. [Page, rev. 810446](https://gbf.wiki/The_Sun_(SSR)) |
| Zaoshen | 0/3/4★ upper bounds of 100/120/130% Fire ATK; five equipped Fire summons reach the maximum, and support and sub-aura-only slots are excluded from the count. Lower-count scaling remains unresolved. The additional 4★ DEF and call-related clauses remain separate. [Page, rev. 810467](https://gbf.wiki/Zaoshen) |
| Wind Rabbit | 0★ 5%, 3★ 10% Wind ATK; level 40 HP 140 and ATK 350. Blank source fields remain blank. [Page, rev. 998007](https://gbf.wiki/Wind_Rabbit) |
| Bahamut | Explicit 6★ main aura substates at levels 210/230/250 and sub-aura substates at 220/240/250, absent from frozen Cargo aura fields. The all-element ATK and call-related clauses remain separate; level 250 HP 1570 and ATK 3940 are exact observations. [Page, rev. 841699](https://gbf.wiki/Bahamut) |

General source rules distinguish main and borrowed support aura contributions, stat-bearing sub slots and the two rank-101 aura-only slots. Same sub-aura effects use the highest value, while main/support stacking has exceptions. Preserve source-specific restrictions and do not assume family equivalence from an identical number. The general uncap rules have item-specific exceptions and cannot alone establish every cap. [Summons, rev. 1021454](https://gbf.wiki/Summons), [Uncap, rev. 787333](https://gbf.wiki/Uncap).

## P4.2 handoff

Sixteen review fixtures include positive, negative and ambiguous cases for the six item pages and six Omega aura families, with structured consumer review contexts and expected outcomes. They preserve the current `stones[id] = {atk, main, sub}` example for Macula Marius. P4.1 accepts an explicit observed field and ATK for a confirmed owned state. It does not establish a global stage-to-field rule. Use the source level and explicit uncap labels, and confirm actual owned level independently. Keep borrowed support state separate from owned state even with the same catalog ID. The evidence records both exact field matches and duplicate candidate locators.

Jointly agree on durable profile identity (ID, level, star and transcendence substate), separate role/profile binding, how to represent explicit none versus missing/unknown aura fields, and per-role stat contribution. Confirm cap mappings for the 14 endpoint candidates rather than guessing from suffixes. Preserve explicit conditional bounds and unresolved lower-count curves, source-defined recipient/foe restrictions, stacking family identity and exceptions. Separate the range of source-supported states from P4.2's supported/evaluated states. No call execution, schema migration or widening of eligibility is authorized by these fixtures.

Validation passed 78 Python tests, six item-specific producer checks, six-element Omega source assertions, input integrity and deterministic output checks. The existing P4.1 headless `stone` consumer was exercised directly for two Water aura observations and three expected refusals (wrong element, sub profile, stage six). P4.2 consumer acceptance remains pending. No original pack or D2.2 artifact was changed.
