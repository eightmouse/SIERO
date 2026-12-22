# P5 recommendation contract

P5.1a uses the [C1 snapshot](inventory.md) integrated at `18f4cfb`. Only neutral snapshot resolution is implemented. The remaining policy describes planned work.

## P5.1a runtime boundary

Load [RuntimeCatalog](../crates/siero-core/src/composition/runtime.rs) once from the engine's game connection. Pass a successful `Store::snapshot()` by reference to `RuntimeCatalog::resolve`. A storage error must propagate to the caller. An empty snapshot is a successful read with no registered assets.

`Resolution` carries the pack build stamp, session-scoped Inventory revision and candidates in kind and UID order. Preserve the original signed 64-bit UID and copy revision. The physical key is the pair of kind and UID. Recheck the catalog ID and maximum independently. Each observation is absent, unverified or confirmed according to its value and field mark. Row source alone never confirms progression.

- `PendingRules` supplies a checked 32-bit UID for subsequent mechanical resolution. It grants no eligibility, numeric value or unlock. This applies even to a fully populated copy.
- `Withheld` lists identity, catalog, conflict and unsupported-state reasons. Confirmed transcendence that is begun but not finished, with a known stage or not, and confirmed SP are withheld. The observation keeps the stage, and nothing lowers it to 5 stars. C1 has no selectable weapon configurations. Preserve distinct catalog slot numbers as unresolved without assuming any slot is active. A missing option record does not establish mechanical support.

`transcendence_unresolved` marks a copy confirmed at 5 stars on an item with catalog maximum 6 whose transcendence is absent or unverified. It is an open question for P5.1b, not a reason to withhold and not "not transcended". It can accompany either outcome.

Colliding rows are all withheld and ordered by their content, so the result never depends on the order of the input.

P5.1b should consume this result with separately versioned rules and assumption policy. Keep projected values separate from observations. Bind downstream results to the Inventory revision, request, pack and policy identities. The build stamp alone cannot verify a pack digest. Only the existing confirmed path accepts complete P4 profiles.

### Reproduce the core checks

Use the approved development catalog for C1 and the separate [pinned pack and profiles](p44-qualification.md) for P4. Check their SHA-256 digests before running. The development pack at this checkpoint is `e1d099171d630404831bc6e71da25e32bcef434b18bcc51d48f409408547098d`.

```powershell
$env:SIERO_PACK = (Resolve-Path pipeline/out/game.sqlite).Path
$env:SIERO_P4_DIR = (Resolve-Path pipeline/out/p44-rc).Path
cargo test --locked --offline -p siero-core --lib -- --include-ignored --nocapture
```

The catalog check registered 4,349 identities in memory. Of these, 270 weapons had unresolved selectable slots. These counts measure representation, not recommendation coverage. The separate pinned control exercises seven encounters and three strategies through the existing confirmed preview in Rust. Neither check launches the app.

## Progression and readiness

Resolve confirmed ownership and physical copies from the read-only Inventory snapshot. For an owned character, weapon or summon with no progression observations, ordinarily assume its applicable maximum supported progression. Missing routine observations alone must not exclude an otherwise evaluable asset. For partial observations, fill only compatible gaps using validated rules. Preserve explicit lower states for current readiness and evaluate upgrades separately.

Use a coherent, mechanically validated profile. Never infer unsupported effects, selectable configurations, independent unlocks or account capabilities. Keep assumptions visible, separate from observations and out of storage. Preserve unknowns and conflicts. An incomplete projection cannot become a confirmed P4 fixture.

## Selection and evidence

Rank supported compositions using owned assets, including meaningful progression potential. Fewer upgrades alone must not displace a mechanically stronger recommendation. Show a confirmed-current alternative only when it offers a meaningful difference. Keep missing items and additional copies outside the owned composition. Identify borrowed support separately and disclose hypothetical availability.

Report assumptions, necessary upgrades, beneficial improvements and unresolved readiness independently for the relevant asset or copy. Establish necessity against the composition's requirements. A score gain alone proves no requirement. Label the lowest verified sufficient state as such unless lower states have been ruled out. Progression potential establishes neither immediate usability nor a raid clear.

## Delivery order

- P5.1a — Neutral snapshot resolution.
- P5.1b — Confirmed mechanical resolution and explicit progression assumptions.
- P5.1c — Headless personal recommendations.
- P5.2 — Evaluation transparency, completeness and presentation safeguards before substantial mechanical expansion.
- P5.3 — Equipment correctness, progression and summon expansion.
- P5.4 — Individual equipment reasoning, alternatives and upgrade requirements.
- P5.5 — Character, class and encounter intelligence.
- P5.6 — Integrated desktop and personal Inventory qualification.
- P5.7 — Proposed Progression Advisor. Accepted in principle, subject to separate implementation authorization.

## Qualification

Retain all approved legality, search, recommendation quality, performance and regression gates, including the [P4.4.1 controls](p441-search.md). Preserve the historical 43/48 separately from the evidence-dependent P5 target of 48/48.

Keep the 72 assumption-aware Inventory scenarios and 120 additional independent search comparisons. Include ownership-only cases for all three asset kinds, explicit lower observations, unsupported or conflicting states, a stronger upgrade-dependent result versus a current alternative, redundant alternative suppression and independently verified upgrade classifications. Require complete assumption disclosure, no false confirmations or Inventory writes, and no unsupported credit or false readiness claims.
