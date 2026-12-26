# Architecture

SIERO is a Tauri 2 desktop app. A Rust core does the math, a Svelte interface does the look, and a Python pipeline builds the game data offline.

```
pipeline/            Python, developer-only: gbf.wiki -> game.sqlite data pack
crates/siero-core/   Rust engine: data model, storage, (later) calculator and optimizers
  schema/game.sql    Data pack schema, shared by the app and the pipeline
  schema/user_v*.sql User database migrations
src-tauri/           Desktop shell: window, OS glass material, commands for the UI
src/                 Svelte 5 interface
  lib/styles/        Design tokens and base styles
  lib/components/    Shared components (title bar, rail, command palette, cards)
  pages/             Home, Collection, Build, Saved
docs/                This documentation
```

## Data

- **Game data pack** (`game.sqlite`): weapons, weapon skills, summons, characters and effects. Built by the pipeline, versioned in its `meta` table, and refused by the app if it can't read its `schema_version`. It reads 9 and 8. Version 9 adds ATK and HP at each uncap (`equipment_stats`).
- **User database** (`user.sqlite`): owned items, what the player said about their account, and saved teams. Item IDs are the game's IDs, so a new pack never breaks a collection. Migrations run in order using SQLite's `user_version`, after a checked backup. See [Inventory](inventory.md). In development: [importing it from screenshots](screenshot-import.md), with a recognizer that runs as a separate local program.

## Effects

Everything that changes a number is an `Effect` (see `crates/siero-core/src/model.rs`): a stat, a modifier group (normal, omega, EX, elemental, unique), values by level, conditions, duration, stacking group, cap and a certainty level. The calculator sums effects inside each modifier group and multiplies the groups together, following the wiki's damage formula.

## Interface

- Dark-first glass: the window uses Mica on Windows 11 (Acrylic as a fallback) and an opaque background when neither is available.
- One accent colour per element. Focusing an element sets `data-element` on `<html>`, and every token follows.
- Progressive disclosure: results show a verdict first, then reasons, then per-item detail.
- Command palette on Ctrl+K reaches every page and action.

## Game rules

SIERO never touches the game client or its traffic. Collections come from screenshots or manual entry.
