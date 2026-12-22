# 0.4.0 · Private development checkpoint

22 December 2026. The engine, the interface and the game data were developed on separate branches. With 0.4.0 they work together on `main`, in one app I have tested and accepted. This is a development checkpoint, not a release: there is no tag, no public build and nothing to download. The first public release is still planned for 1.0.

## Which build this describes

| | Commit | Notes |
| --- | --- | --- |
| Accepted app | `bed839f` | The standalone build I tested and accepted, using the catalog built at `113b5af` |
| Integrated baseline | `aedd57f` | Adds one documentation change after `bed839f` |
| 0.4.0 checkpoint | the commit that adds this page | Changes version numbers and documentation only |

I did not rebuild the app for the new number. The accepted app still shows 0.2.0 in Settings, bug reports and its file properties, although it contains everything described here. The next build I make for another reason will report 0.4.0.

## What works

- **Team building.** The accepted P4.4.1 engine builds complete teams for seven encounters (Atum and the six Omega III raids) with Auto, Charge Attack and Normal Attack strategies. Its evidence and accepted deviation are in [search qualification](p441-search.md).
- **Interface.** Refined raid browser, team screens, equipment and [Details](details-presentation.md). A generated team belongs to the raid and strategy it was built for and is never shown for another selection.
- **Game data.** 78 raids, 2,996 weapons, 1,030 characters, 429 summons and 81 classes. The December integration changed raid information and Cosmic picture links, not the mechanical data the engine evaluates.
- **Raid information.** The catalog keeps where hosting, joining, player and blue chest values come from. Unpublished, not acquired and conflicting values stay distinct. 13 conflicts between sources are kept visible instead of being settled by guesswork. See [raid data validation](raid-info-validation.md).
- **Artwork, for private development only.** 1,025 of 1,030 characters, 2,789 of 2,996 weapons, 404 of 429 summons, and every class and raid have a picture.
- **Recognition feasibility.** A prototype matched items from 8 screenshots of one account, and its saved scores can be reproduced exactly from the archived copy. It is not part of the app.
- **Workspace.** One development checkout on `main`, one approved catalog and one build script. The safe part of the workspace cleanup is complete.

## Known limitations

- The builder uses prepared test inventories. It cannot read or store a player's own collection yet.
- Only seven encounters are supported. Data for the other raids does not mean the engine can evaluate them.
- There are no damage forecasts, clear probabilities or Full Auto predictions. Independent gameplay effectiveness has not been verified.
- Selectable weapon skills are covered in 43 of 48 strict engine scenarios. The five open cases are the non-Fire Atma and Ultima options.
- Details cannot list every effect the engine leaves out, and an engine value the interface does not recognize is hidden without notice. See the [P5 safeguard](details-presentation.md#p5-safeguard-no-silent-omissions).
- 207 weapons, 25 summons and 5 characters have no picture.
- The recognition pilot accepted 103 of 126 cells correctly and 3 wrongly, so it missed its target of zero wrong matches. All three were weapons without a list picture of their own. One account shows feasibility, not accuracy.
- The original recognition matcher now sees more summon pictures than when it was measured. Its live results are not comparable with the saved ones. The main pilot scripts still select the same references.
- Artwork redistribution rights are not established, so no build that contains artwork can be distributed.
- There is no off-device backup of the private evidence yet. Some older worktrees and the previous build stay until there is one.

## Outstanding work

| Area | What remains |
| --- | --- |
| Recognition references | The wider set of list pictures is still being acquired for private evaluation. It then needs review and a new test with screenshots the prototype has not seen |
| Inventory | Storing a collection, manual entry, screenshot import and using it in the builder. Unknown progression must be storable as unknown first |
| Mechanics (P5) | More effects and encounters, the open Atma and Ultima options, Sub Aura stacking, a clear status for every effect, and the safeguard above |
| Raid data | Proper tables for the source evidence, which currently lives in the catalog's metadata. This needs a schema change |
| Names | Matching the words shown to players to the English version of the game |
| Equipment reasoning | Explaining why each weapon and summon was chosen, from evidence the engine evaluated. It reports no separate reason per piece today |
| Presentation | Refining contextual information where it helps |

None of this is started by the 0.4.0 checkpoint.

## Since this checkpoint

- **Inventory.** Manual registration of characters, weapons and summons is accepted and on `main`. See [Inventory](inventory.md). Screenshot import and using the Inventory in the builder are still open.
