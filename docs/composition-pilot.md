# Composition pilot

The desktop builder and Rust example use the same bounded search. The example runs without a user database or network connection. The desktop uses the wiki test account. Proven teams remain separate.

## Try the desktop builder

New game packs store the compiled mechanics in the existing metadata table. For a development pack made before P3, compile the matching facts once from the local cache before starting the desktop app.

```powershell
python -B -m pipeline.siero_pipeline.composition --out pipeline/out/composition.json
npm run tauri dev
```

In Raids, use the Builder filter. The green dots mark Atum and the six Omega III encounters. They indicate profile support and say nothing about clear probability. Select a raid, choose Auto, Charge Attack or Normal Attack and press **Build my team**. Normal Attack disables CA. Auto may select a mixed route. A requested route can decline. The browser design preview has no desktop commands.

A successful build starts an 840 ms reveal using the returned team element. It covers the whole window, title bar and window controls included, and takes the pointer while it plays. Party opens under the effect at 40% and the cards enter as it clears. Reduced motion skips the reveal. Declines and failures go straight to the explanation. Longer requests show activity on the button and then an indeterminate indicator with the raid artwork. Check the class, three skills, front line and sub allies in Party. Grid & summons shows the ten weapons and eight summons including friend support. The grid groups duplicate weapon IDs in the same display order. The main hand stays fixed. Each displayed copy maps back to its original selection slot, and every weapon card shows that weapon's own element. Selected equipment lists each distinct weapon once with its copy count, then the summons. Selecting a card highlights its copies; hovering a card shows where to get it. Selecting a list entry opens a popover with only engine evidence (the main-hand check, each configured copy's skills and Details values, or summon auras). A weapon without its own evidence says so, and the popover notes that why a piece was chosen isn't reported yet. Escape or an outside click closes it. The information button opens Details without changing tabs. It follows the game's weapon skill breakdown and lists only the modifiers that count for this build. Estimated damage, damage to the weak element and max HP keep their places as "—" until the evaluator reports them. Enmity appears when an equipped weapon's own record applies to the build's element. Reasoning holds the evidence, encounter counts and limitations. Outside click or Escape closes it. See [details-presentation.md](details-presentation.md).

Reasoning shows encounter checks, strategy, synergy and limitations. Select an appraisal line or artwork with a click, Enter or Space to inspect that piece. Open an effect or the additional contributions link for the full list of effects and their sources. Hover or focus a requirement for the original evidence. Select Appraisal limitations on the slip for caveats and evaluation context, or How SIERO judged it for raid evidence, strategy and search statistics. Escape closes either dialog. Choosing a recorded setup in Proven teams changes the displayed team. Back to build restores the generated result. Try an unsupported raid such as Tiamat Omega and confirm that a decline replaces the previous result.

A generated result belongs to one raid and strategy. Selecting a raid or strategy never builds: Team shows "No team built yet" with a Build button until the player builds, or "Builder not available" for an unsupported raid. Results stay for the session, so returning to a raid and strategy already built shows that result again. Building from Team plays the reveal in place and shows the result only once the effect covers the window.

## Desktop result contract

- `encounter_profiles` maps supported raid IDs to `{ advice, plans }`. The selector uses the returned plan IDs. The command checks the same capabilities. A supported plan can still decline for a given inventory.
- `build_team` returns the winning setup from the sample collection. The standard SIERO uses [`inventory_team`](p5-contract.md#teams-from-the-registered-inventory) instead. `selections` carries IDs and names. The shared slot view marks generated pieces with `how: "Generated"`. Only a reference has wiki matches, swaps, coverage, a reference score or `grid_stats`. Keep the original `raid_id`, `class_id` and `encounter_digest` for provenance.
- `details[]` carries `group`, `label`, numeric `value` or null, `unit` and nullable `condition`. Null means **not calculated**. Zero is an evaluated value. Percentage values already use percentage points. Equipment ATK includes the weapons, main summon and four stat subs. It excludes character ATK and friend support stats. Max HP is a modifier. The pilot has no absolute character totals.
- ATK buckets include applicable auras. Elemental ATK includes advantage. Stamina and enmity are separate factors at full HP that multiply with the ATK buckets. Individual aura rows explain contributions already reflected in the setup. Do not add them again. A tied sub aura counts once.
- `evidence[]` is tagged by `kind`. Encounter, strategy, synergy and equipment entries carry a message. Summons add a stable ID and zero-based slot in the returned summon list. Skill entries carry `actor_id`, `actor`, `source`, `skill` and `effects[]`. Use these fields for grouping and disclosure. The headless `reasons` strings remain for review tools. `limits[]` contains caveats specific to that result. The app must discard the previous setup on decline.

### Evidence boundaries

The first reported skill per actor illustrates an available capability. A causal explanation of why a pick won would require an explicit engine rationale keyed by actor ID. Prioritizing or collapsing caveats safely would require typed limitations with severity and applicability. The slip flags exclusions and the raid strip distinguishes available tools from unverified or unmet checks. The limitations dialog preserves the complete list in engine order. Compact labels recognize current P3 message formats. Unknown encounter messages stay unverified and remain readable in full. Optional display improvements include short skill labels, readable source names and structured encounter targets, units and observed values for compact comparisons.

Weapon evidence applies to the grid. Individual attribution needs a weapon ID and slot like the existing summon evidence. Generated scores, verdicts and alternative picks require engine evaluations and explicit comparisons. The appraisal strip names criteria only. Proportional segments require actual weights, scores and their definitions. Replacement portraits require evaluated alternatives keyed to the selected slot with ownership and trade-offs. Game-style character HP and ATK totals and damage forecasts need character-level calculations with applicable battle conditions. Equipment ATK and HP modifiers cannot substitute for those totals.

## Standalone smoke check

Use the rebuilt Windows standalone folder with its matching pack. Close the test instance after the check. The following PowerShell sequence enables a loopback WebView2 test endpoint only for that launch. Use an unused port 9487 and Node 24. Run from the repository root.

```powershell
$previous = $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS
try {
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-address=127.0.0.1 --remote-debugging-port=9487'
    Start-Process -FilePath "$PWD/standalone/SIERO.exe" -WindowStyle Hidden
} finally {
    $env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = $previous
}
# Once the WebView has loaded
node scripts/check-desktop.mjs
```

The check uses the running desktop controls for Atum with Auto, the Details popover, generated evidence, a recorded team and the return to the generated result. It then selects unsupported Tiamat Omega and checks that no previous setup remains.

Set `SIERO_TEST_WIDTH` to `960` or `1280` to exercise the corresponding 16:9 WebView viewport. The check verifies the collapsed appraisal fits and expanded evidence remains reachable. For an isolated development instance, set `SIERO_TEST_PORT` to its loopback WebView2 test port and `SIERO_DEV_PORT` to its localhost Vite port.

Run the local pack test explicitly after the regular workspace checks. It exercises all seven raids and three strategies against the test account and checks slot ownership, serialized selections and declines.

```powershell
cargo test --locked --release -p siero-core desktop_sample_builds -- --ignored
```

## Reproduce the checks

Use the repository root, an existing schema 8 pack in `pipeline/out/game.sqlite` and the matching wiki responses in `pipeline/.cache/`. See [Development](development.md) for the prerequisites. Use a fresh output directory for each review. The checker writes its own fixture, result and review files there.

```powershell
cargo build --locked --release -p siero-core --example composition
python -B -m pipeline.tools.check_composition target/release/examples/composition.exe pipeline/out/pilot --seed 509221
```

With a custom Cargo target directory, use the corresponding executable path. The Python tool creates a temporary backup of the game pack and compares results after emptying and then dropping six reference and derived tables on the backup. It repeats 100 warm runs per timing workload on the original pack. Use `--runs 1` for a smoke test. Run the normal Rust, Python and Svelte checks separately.

To try a different inventory, copy the emitted `inventory.json` to a new file, edit the copy, then pass the path as the third argument. Append `--no-ca` to disable charge attacks.

```powershell
target/release/examples/composition.exe pipeline/out/pilot/facts.json pipeline/out/game.sqlite pipeline/out/pilot/inventory.json atum-impossible
```

The other reviewed encounter is `colossus-ira-omega-impossible`. Water is the default. For a different inventory and encounter append `--element fire`, substituting the inventory's element. Rebuild old facts files with the checker or `python -B -m pipeline.siero_pipeline.composition --out pipeline/out/composition.json`. The example expects version 2 facts and the matching schema 8 pack. The objective is general play. No turn order, skill rotation, Full Auto clear, hit timing, debuff success or damage thresholds are certified.

## Cross-element checks

```powershell
python -B -m pipeline.tools.check_scaling target/release/examples/composition.exe pipeline/out/pilot/scale
```

Use the release executable and leave Python assertions enabled. Use `--runs 1 --stress-runs 1` for a smoke test. The default records 100 warm calls per timed case in `scaling.json`. Catalog loading, process startup and JSON transfer are outside the timed interval. The local p95 regression limits at 100 or more calls are 5 ms for small and synthetic cases, 15 ms for expanded character pools and 50 ms for large inventories. Compare candidate counts alongside timings when investigating changes.

The five other elements each have one Omega encounter, nine small controls (including invalid inputs), a larger roster and a larger inventory. Compare bounded priority or decline against exhaustive search on the small controls. Check that the larger pools preserve or improve priority on these fixtures. This is a regression check for these inputs only. The large pools keep seven grid slots locked and the summon menus narrow. Repeat with the reference tables removed from a temporary copy. A separate control changes character and encounter IDs, repeats nonstacking effects and checks the search budget.

The encounter text identifies relevant tools. Keep skill hits, skill uses, status families and removal effects distinct. Inspect `limits` for the original one-turn requirement, excluded skills and unmodelled risks. A recommendation does not confirm the requirement can be met in one turn.

## What the inputs mean

- The fixture supplies confirmed, max-level variants at the specified uncap and skill levels. The builder excludes unverified stages and weapons with unread skills, choice slots or unsupported specialty restrictions. Weapon UIDs identify copies. Locked sub slots refer to those UIDs.
- The active and reserve pools are separate. A job entry is an unlocked class and a confirmed legal subskill package. The builder checks skill availability against the class catalog and matches the main hand to its weapon types. It does not infer unlocks.
- The main summon and six sub summons come from the supplied inventory. The first four fixed sub slots supply stats. The fifth fixed and the variable sub slot are for sub auras. Support is a separately declared friend summon. The pilot reads through stage five of the current summon data.
- The pilot limits choices to six reserve candidates, four class packages, four mains and four variable sub summons. The reviewed workloads use smaller domains. A decline means no supported build was established within these limits.
- Bounded search considers every eligible actor within the [P4.4.1 work budget](p441-search.md), up to three hands per job and a reduced set of candidates for the last two flexible grid slots. A build stops with a decline if it would exceed 4,096 equipment combinations. Exhaustive controls allow up to 24 front candidates and 32 weapon copies and share the equipment budget.

## How to extend it

Keep selection independent of character IDs, encounter names and reference teams. Add a reusable clause and positive and negative fixtures in `pipeline/tests/test_composition.py`. Preserve source IDs, activation conditions and recipients. Add a consuming rule and a counterexample in the core. A newly parsed record alone does not establish support. Rebuild the sidecar after data changes. Its version, pack build stamp and encounter hashes allow mismatches to be investigated. Keep pack-derived files local under the existing [data licence](data-license.md).

`Search::Bounded` prunes equipment alternatives and complete triples by their possible priority on larger pools. It compares class and main hand, reserves, two flexible grid slots and summon choices together. Order is immaterial for the supported effects. `Search::Exhaustive` is a small control with at least seven subweapons fixed. `Search::SingleStart` freezes each class's best standalone normal grid first. All three share the evaluator, so agreement measures search quality only.

Read `review.json` before `key.json`. Record pass or fail against strategy support, interaction, equipment compatibility, encounter fit, setting and caveats. Count abstentions on viable cases as misses. Reveal the method after recording judgments. Keep earlier review scores if a failure informed a change. The original seed was 91337.

## Integration boundary

The desktop rollout list lives in `composition/desktop.rs`. Review new profiles before enabling them. The existing sample account excludes a deterministic subset of items used in recorded teams when those tables exist. The adapter supplies pack stages, three copies per owned weapon, two confirmed job packages, shortlisted reserves, fixed stat summons and a borrowed aura. It passes an ordinary `Inventory` to the optimizer. Generated slots are read-only. Reference swaps never modify the generated team. Retain the dual search control when changing pruning or ranking.
