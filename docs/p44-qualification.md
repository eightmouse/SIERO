# P4.4 · Development candidate

**Proposed version 0.3.0-rc.1.** Local qualification only. Package metadata stayed at 0.2.0 and 0.3.0 was never set. The accepted engine is part of [0.4.0](milestone-0.4.0.md).

## Proposed release notes

The P4 preview builds complete teams for seven reviewed encounters across all six elements using staged test inventories. It evaluates supported unlocks, configured weapon copies, summon roles and complementary character tools. Details distinguishes conditional modifiers, estimates and unavailable values. Reasoning explains the selected route and identifies unverified encounter checks. The default wiki sample and Proven Teams remain available.

## Qualification boundary

- [P4.1](p41-progression.md), [P4.2](p42-equipment.md) and [P4.3](p43-interactions.md) define supported families. The preview uses two resolved states per raid. Auto and Charge use CA enabled. Normal uses CA disabled. Each build runs a fresh bounded search. No saved answers, player imports or inferred enhancements.
- Seven grid subs are locked, including two differently developed copies. The test accounts use reviewed class packages and borrowed support. Fire includes an Ultima Sword with two selected options and confirmed Yuel enhancements. No active Foxflame, manual option, temporary replacement or end-of-turn event is assumed. Those transient inputs remain offline controls.
- Equipment statistics are setup contributions. Estimates and upper bounds retain their labels. Missing totals and verified window outcomes stay null. Listed skills cannot establish timely hits, damage, debuff success or a clear. Unsupported optional clauses are withheld. Unresolved legality or missing essential tools can decline the request.
- Keep the seven-profile gate. Proven uses the existing separate wiki sample. Its ownership and alternatives cannot be compared directly to the P4 fixtures.

## Data provenance

Use the original local wiki cache and [D1](d1-coverage.md) through [D2.4](d24-character-class-mechanics.md) artifacts. See [data licensing](data-license.md) for gbf.wiki CC BY-NC-SA 4.0 attribution and separate Cygames artwork rights. The offline replay uses the recorded UTC snapshot time 2026-12-17T16:42:23+00:00 and verifies the entire file. A different cache or SQLite writer may fail the digest gate. Keep failed outputs separate and reconcile with Data Engineering before accepting any replacement.

| Input | SHA-256 |
| --- | --- |
| Schema 8 game.sqlite, facts v2 | `f640e22c1f27bcd5615b0e94ffffbe148922bd4da8b576cceb17cd621c88f9e6` |
| Compiled v3 profiles.json | `dbc408f95bc559b793fe3a5ab020a4b33ff53f6f89c0cfeb2df29d0ee420a217` |
| Development pack inspected | `a501887e99522b8520e849191d22d89cf3a19e59ece696924e38cebba63e9f20` |

Two independent replays reproduced both candidate digests. The development snapshot dated 2026-12-21T08:58:54+00:00 differed only in meta.pack_version, meta.built_at and the embedded facts stamp in a table-by-table comparison. The primary file was left intact. The generated coverage report records the input manifest. Timings and binary hashes are machine dependent.

The pinned pack can only be regenerated with the pipeline as it was before the December 2026 data integration, for example at `1a46c23`. Later builds fill more raid values and store evidence in metadata, so `prepare_p44` stops at its digest check. To replay with later code, skip `prepare_p44` and copy the pinned `game.sqlite` and `profiles.json` into a fresh folder. Never add new metadata to the pinned pack, and never run the `check_p4*` tools on a development pack.

## Replay on Windows

Use [development prerequisites](development.md), installed dependencies, Node 24 and an unused output directory for each run. Tested with Python 3.13.6, SQLite 3.50.4 and Rust 1.100.1. Run from the repository root. Set `$root` to the local evidence directory containing d1, d21-final, d22-validated, d23-checkpoint, d24-checkpoint and public snapshots. Set `$frozen` to an existing verified P4.0 controls directory. For bootstrapping use the original engine and check_p40 at `1a46c23` with a retained pinned pack. [P4.4.1](p441-search.md) verifies successor outputs separately.

```powershell
$bin = 'target/release/examples/composition.exe'
$rc = 'pipeline/out/rc1'
$out = 'pipeline/out/rc1-controls'
$pack = "$rc/game.sqlite"
python -B -m pipeline.tools.prepare_p44 $root $frozen $rc
cargo build --locked --release -p siero-core --example composition
python -B -m pipeline.tools.check_p40 $bin "$root/d1" $out --pack $pack --baseline $frozen
python -B -m pipeline.tools.check_p41 $bin "$root/d21-final" $frozen --pack $pack
python -B -m pipeline.tools.check_p42 $bin $root $frozen --pack $pack
python -B -m pipeline.tools.check_p43 $bin $root $frozen --pack $pack
python -B -m pipeline.tools.check_p44 $bin $root $frozen $rc --results "$rc/desktop.json"
python -B -m pipeline.tools.check_p441 $bin $rc
python -B -m pipeline.tools.check_composition $bin "$rc/water" --pack $pack --seed 509221
python -B -m pipeline.tools.check_scaling $bin "$rc/scaling" --pack $pack
python -B -m unittest discover -s pipeline/tests -t .
cargo test --locked --workspace
cargo test --locked --release -p siero-core desktop_sample_builds -- --ignored
npm run check
npm run tauri build -- --no-bundle --config src-tauri/qualification.conf.json -- --locked
```

The legacy ignored desktop test reads the development pack. The qualification config isolates the app identifier and frontend output. Use a fresh PowerShell session for this launch. Set `$rc` as above. Check that port 9487 is unused on both loopback addresses. Omit the debugging arguments and Node command for normal preview use.

```powershell
$env:SIERO_QUALIFICATION_DIR = (Resolve-Path $rc).Path
cargo test --locked -p siero-app qualification_profiles -- --ignored
$env:WEBVIEW2_USER_DATA_FOLDER = Join-Path $env:SIERO_QUALIFICATION_DIR 'webview'
$env:WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS = '--remote-debugging-port=9487 --remote-debugging-address=127.0.0.1'
Start-Process target/release/siero-app.exe
# Wait until the Raids list is available.
node scripts/check-desktop.mjs "$rc/desktop.json"
```

Close the test window and session afterward. With the variable set, startup verifies both inputs before opening the pack read-only and the user database in memory. A mismatch fails startup. Without it, normal pack installation and wiki sample behavior apply. Use the [legacy desktop walkthrough](composition-pilot.md) separately without a results argument. Do not run the standalone pack rebuild for this replay.

## Original P4.4 results and handoff

- All 21 raid/strategy combinations built and matched the reference-free replay. The Windows walkthrough compared selected class, skills and characters for every combination, Auto Details and equipment across all seven, Atum Proven round trip and a clean unsupported decline.
- Three deterministic 18-actor samples per element vary progression without selecting by performance. The unchanged legacy inventory path declined all 18 at the actor eligibility gate. V3 produced 16 complete teams. Fire lacked an attack route in one sample and Wind lacked protection or recovery in one. All 18 matched exhaustive priority or refusal under the same evaluator. Duplicate UIDs and insufficient active pools declined in every element. This measures eligibility and search agreement, with no claim about actual clear rates or global optimality.
- Auto p95 was 0.44–18.64 ms on the final replay over 100 warm searches per encounter, excluding preparation, transport and UI. The Fire control evaluated 201,600 compositions. It retained 38 points of Normal ATK, a separate 50-point chain cap, 180 elemental ATK including advantage, and 30% conditional DA from Guren. The unconfirmed repeat stayed at one activation.
- UI contract additions are optional `inventory_label` on Profile and Generated, and `selections.weapons[].copy_uid` scoped to the request. Preserve engine slot indices when grouping. Render units from SetupStat, values including zero, and conditions together. Keep estimates and unverified window outcomes visible. The response retains structured source IDs and per-slot summon evidence. Grid evidence remains grid-wide.
- Before wider distribution, agree with Data Engineering on versioned evidence refresh, stable variant and option keys, portable artifact provisioning and redistribution permissions. For P5 prioritize a confirmed personal inventory adapter, independent player review of comparative team quality, and expansion of high-impact unresolved mechanics through paired fixtures. Keep the normal workflow separate until parity is established.
