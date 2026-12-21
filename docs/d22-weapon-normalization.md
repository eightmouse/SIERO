# D2.2 weapon and selectable-option evidence

This producer checkpoint implements offline review evidence under contracts A–C, E and F of [P4.0 v1.0](https://github.com/eightmouse/SIERO/blob/a127a8e009e4ad18e663c10e4b71e7165662a930/docs/p4-contracts.md), using the accepted [D2.1 checkpoint](d21-identity-progression.md). The `d2.2-review-v1` format is a review artifact for joint production contract decisions. Schema 8, composition facts v2, inventory, equipment legality and the recommendation engine remain unchanged.

## Reproduce

Use the pinned pack with SHA-256 `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6`, original D1 bundle, D2.1 artifacts and matching cache. Use the existing P4.0 `controls.json` produced by the frozen runner (the D2.1 smoke output is sufficient). The generator checks the pack and D1/D2.1 digests, indexed cache files, six frozen control fingerprints, and source catalog identity of the Grand queue.

```powershell
$pack = 'C:/Users/lucam/Desktop/Apps/Siero/pipeline/out/game.sqlite'
python -B -m pipeline.siero_pipeline.d22 --pack $pack --d1 pipeline/out/d1 --d21 pipeline/out/d21-final --cache pipeline/.cache --controls pipeline/out/d21-p40/controls.json --out pipeline/out/d22-validated
python -B -m unittest discover -s pipeline/tests -t .
```

Use a fresh output directory. Generated local files remain ignored. Two independent runs with different hash seeds produced identical artifacts:

- `evidence.json` (1,109,990 bytes), SHA-256 `cd8f9224361ef56f079f104e6337749dbcb84308929bd0dd75b5a5064464f25f`.
- `fixtures.json` (353,776 bytes), SHA-256 `5b3c68ee42670a2edb0f2ebef276ab1da10a7fd88a4a77f364a9d8a825ee3f93`.

## Coverage and source observations

The review covers all 46 series-only Grand weapons from P4.0, plus Lion Khan Claw, the Ultima fixtures `1040011300` and `1040011900`. It retains 153 skill/option candidates, 69 original Cargo rows, 41 source template pages and 21 same-slot base/upgrade candidate relationships. Of 153 candidates, 110 have structured clause review and 43 retain unresolved raw clauses. Within the structured records, 68 clause observations have source-stated values, 96 are partial, 12 lack matching numeric rows, and two are ambiguous. These counts describe extraction maturity. Source-stated values remain subject to evaluation and production contract validation.

The review reader retains separate label rows under a shared icon, shared values under multiple labels, raw cell markup, level columns, recipient evidence, conditional HP sample qualifiers, source-stated flat and percentage values, formula coefficient candidates and template notes about caps or stacking. It neither interpolates missing samples nor selects the strongest candidate on a collision. The original acquired descriptions, source page body, file digest and source revision remain available for unparsed clauses. The existing skill index calculation behavior is unaffected.

| Paired example | Producer evidence | Consumer check for TBE |
| --- | --- | --- |
| Lion Khan Claw `1040600000` | Both Zion's Might variants, original `s1`/`s1u1` and blank unlocks | Resolve only the confirmed legal version; do not count both |
| Gladius Dominion `1040011300:1:a1:0` | Sabre-specialty EX ATK at SL10/15/20 = 25/30/35%; HP = 10/15/20%; SL1 missing in both | Require selected key and specialty; no inferred lower-stage value |
| Scandere Catena `1040011900:2:a4:0` | 50% C.B. DMG cap from Cargo and template | Preserve chain burst as its own channel |
| Scandere Arcanum `1040011900:2:a3:0` | Cargo 15%, template 50%; resolved value absent | Withhold disputed value pending source reconciliation |
| Fulgor Fortis `1040011900:3:a1:0` | 10% in both sources; template description mentions normal attack cap while labeled value says general DMG cap | Resolve channel before granting credit |

The compact bundle contains ten paired fixtures, including six representative Grand configurations (Benedia, Murgleis, AK-4A, Reunion, Gambanteinn and Blutgang). Their Might II/III source tables retain confirmed sample columns at SL10 (16%/17%) and SL15 (20%/22%); original upgrade unlocks and companion skills are preserved independently. In the P4.0 control all six remain excluded. Future tests should bind distinct confirmed owned copies, compare lower and higher legal states, and evaluate positive and negative placement/selection cases. No eligibility gate has been changed.

## Coordination before production use

- Confirm serialized base, upgrade, option and slot identities together with D2.1 progression mappings. Same-slot candidates preserve source replacement evidence, while exact activation and cross-slot coexistence are unresolved. An option key or literal zero unlock field alone does not establish the selected or legal state.
- Agree on source level interpolation, formula evaluation, units, target, aura interaction, stacking groups and cap semantics. Explicitly retain missing, estimated, unverified and disputed values. Treat conditional samples as source observations; missing or unparsed mechanics must remain visible.
- The remaining unresolved families in this queue include Pact/Voltage/Quintessence, Optimus Exalto, Deathstrike, Stratagem, Demolishment, Crux and other compound or conditional skills. Review the existing template references and weapon eligibility evidence before implementing those families. No series-wide admission follows from these source observations.
- Pair producer fixtures with evaluator acceptance, rejection and explanation assertions using the pinned old pack and a separately validated candidate. Retain the P4.0 frozen controls and coordinate the versioned representation and migration with TBE.

Verification passed 73 Python tests, ten paired producer cases, two reproducible generations and frozen input integrity checks. The pinned pack and D2.1 artifact digests remain unchanged. D2.3 is pending review.
