# D2.4 character and class mechanic evidence

The offline `d2.4-review-v1` producer follows contracts A, B, E, F and G in [P4.0 v1.0](https://github.com/eightmouse/SIERO/blob/a127a8e009e4ad18e663c10e4b71e7165662a930/docs/p4-contracts.md) and the [P4.1 confirmed inventory handoff](https://github.com/eightmouse/SIERO/blob/48c71da23857b15761f8b177fe0250bc162e3225/docs/p41-progression.md). It preserves source mechanic observations and paired review contexts for P4.3. Production schema 8, facts v2, player inventories and evaluator remain unchanged. D2.2 and D2.3 artifacts are pinned inputs.

## Reproduce

Use the primary pack SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`, frozen D1/D2.1/D2.2/D2.3 directories and original cache. The three targeted public source responses are retained with URL/digest manifests in `pipeline/out/d24-public`. Copy those ignored snapshots and the earlier evidence directories through the established local artifact workflow.

```powershell
$pack = 'pipeline/out/game.sqlite' # Point to the pinned copy if the working pack has changed.
python -B -m pipeline.siero_pipeline.d24 --pack $pack --d1 pipeline/out/d1 --d21 pipeline/out/d21-final --d22 pipeline/out/d22-validated --d23 pipeline/out/d23-checkpoint --cache pipeline/.cache --public pipeline/out/d24-public --out pipeline/out/d24-checkpoint
python -B -m unittest discover -s pipeline/tests -t .
```

The optional `--fetch` retrieves only missing individual public pages for the unbound identities via `PermittedSource`, which checks robots policy, respects request spacing and stops on access errors. No restricted APIs were accessed. The source gap was the non-job context of six Cargo class skill rows without class IDs. Character and ordinary class source evidence came from the existing cache.

Independent runs with different hash seeds produced identical artifacts:

- `evidence.json` (3,318,035 bytes), SHA-256 `313256d15589bed6479a6feb31928fb9cd80156d868ec086fe41b00a0c9ca0fa`.
- `fixtures.json` (2,042,370 bytes), SHA-256 `927ef5b86d491b0143f6c023dd889b951b76c4941949c29777c6bfe6ecbf01d5`.

## Coverage and source fidelity

Coverage diagnostics retain all 7,343 character and 410 class ability candidates from D2.1 across the six elements and unassigned elements. Focused mechanic normalization covers 104 candidates (90 character, 14 class) from the six-element D1 representative cases, the three competing character forms, Tsubasa, Yuel, Orologia, Berserker and the unbound class rows. It indexes 127 source rows, 69 cached pages and 20 catalog identities. The review produces 93 structured candidate records, 10 raw-only records and one missing description. It contains 197 status observations (120 candidate applications, 22 condition references, 55 unresolved occurrences) and 98 prose-action observations. Of the status observations, 64 have a recognized source status candidate and 133 remain partial. The remaining 7,253 character and 396 class candidates retain the D2.1 identity evidence and require deeper mechanic extraction.

Each selected ability retains its original form/slot/variant and source obtain, cooldown, duration and class flags. Exact matched source pages supply `InfoOb`, `InfoCd`, `InfoDes`, status parameters and enhanced payload branches. Original rendered descriptions, explicit level and activation headers, tooltip metadata and unresolved prose remain visible. Amount, duration (turns, fractional turns, seconds or indefinite), use counts, caps, base accuracy, multiplier and stacking evidence are recorded independently. Estimated source values remain marked; no duration conversion, assumed uptime, buff/debuff coexistence or landed debuff credit is introduced.

## P4.3 paired evidence

The compact fixture bundle contains 17 cases and 52 positive, negative or ambiguous consumer contexts. Representative assertions include:

| Source case | Evidence and consumer review |
| --- | --- |
| Tsubasa `3040180000:support:2` | Another Fire ally takes damage from a foe that turn; evaluate at end of turn; Tsubasa receives 20% charge bar. Wrong ally, wrong damage origin and opening contexts are negative cases. |
| Yuel `3040006000:skill:1`, `ougi:2` | Guren level 90 adds 30% DA, 15% TA and 20% bonus Fire damage for three turns. Crimson Dance: Yugetsu requires 5★ and has 3.5-turn damage cap plus separate indefinite healing and healing cap stacks, each 50% per application with 100% max. |
| Yuel `skill:2`, `support:1` | Eye of the Sparrow has four hits per activation and 155,000 per-hit source cap; the level 95 addition repeats against a foe with Foxflame. Moonrise's Foxflame condition is a status reference, with a 30,000 damage cap. Skill uses and landed hits remain distinct. |
| Orologia `3040536000:skill:0` | `1a`, `2a`, `3a` are separate source slots at level 45. Cached gameplay notes explicitly describe a choice among them in the alternate skill window; Full Auto uses the other version. Preserve the Causal Intervention prerequisite, selected option and other-Dark-ally target. Nunc Distorqueo retains one buff removal, 10% stackable ATK Down with 40% cap, 100% base accuracy and 180-second duration. |
| Berserker `100301_sw:s1` | Full Arsenal III has separate Master Level 30 CA damage 20% and CA cap 10% one-use payloads. The class page's `masterlvl30_bonus` identifies the progression track. Require a confirmed job/slot and track, separate from actual ability availability. |
| Yngwie, Lecia, Cidala | Competing source forms retain exact titles, independent payload candidates and ambiguous-identity cases. Preserve legacy catalog IDs and require confirmation before choosing a form. |

The six source class rows without catalog IDs remain unbound to ordinary playable jobs. The public pages confirm their actual contexts:

- Armor Break Blue, Phalanx Blue, Decimate Blue and Full Arsenal Blue are special MC skill overrides within Evoking Solomonis. [Source, rev. 1050519](https://gbf.wiki/Evoking_Solomonis)
- The Final Abstinence comes from Zosimos, with a main-weapon condition and Theion reaching 20. It temporarily replaces the MC first-slot skill. [Source, rev. 1059156](https://gbf.wiki/Zosimos)
- Transcendent Blue comes from Orologia (Summon) via Yearning Blue and temporarily replaces the MC first-slot skill. Source-specific effects tied to the original class skill have distinct applicability. Summon call execution remains deferred. [Source, rev. 1051603](https://gbf.wiki/Orologia_(Summon))

## Coordination before production use

Reuse P4.1's `actors[id]` level/form and `unlocked[job]` owner/raw-slot confirmations for supported states. Agree on durable form/ability variant and enhancement payload identity, independently confirmed Master/Ultimate Mastery tracks and temporary slot overrides before finalizing serialization. The P4.1 actor level alone cannot attest to enhanced payload availability. The six override records need a distinct source/context identity rather than an invented class ID. Alternatives and replacements require explicit selected/active state.

Pair each source clause with evaluator tests for recipient, trigger participant/event, time/window, required state, effect family, use count, caps, stacking and source certainty. Negative conditions should withhold only the affected contribution; unresolved essential unlocks or legality must remain explicit. A source hit count, damage cap, base accuracy or buff-removal count can establish a tool observation but cannot certify a timed encounter outcome. Retain source-specific coexistence notes and unresolved remainder when no shared contract has been agreed. No generalized combat simulation is required for this checkpoint.

Verification passed 84 Python tests, representative producer assertions, 17 source-backed fixture cases, public-page identity and input digest checks, and deterministic reproduction. The extended page field reader reproduced the accepted D2.1 evidence and fixture digests byte-for-byte. No changes to P4.1/P4.2 engine behavior or the pinned pack were made. P4.3 consumer acceptance and subsequent Data Engineering milestones await review.
