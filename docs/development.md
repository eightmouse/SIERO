# Development

## Prerequisites

| Tool | Version | Notes |
| --- | --- | --- |
| Rust | stable | via [rustup](https://rustup.rs) |
| Microsoft C++ Build Tools | 2022 | "Desktop development with C++" workload (Windows) |
| WebView2 | any | preinstalled on Windows 11 |
| Node.js | 20+ | |
| Python | 3.11+ | standard library only |

## Run the app

```powershell
npm install
npm run tauri dev
```

`npm run dev` alone serves the interface in a browser at http://localhost:1420, without the Rust side (no window material, empty data).

## Build the game data pack

```powershell
python -m pipeline.siero_pipeline.build_pack
```

Writes `pipeline/out/game.sqlite` and a local `game.coverage.json` report. The build reads the cached wiki snapshots in `pipeline/.cache/` offline by default. See [data acquisition and validation](data-pipeline.md) for snapshot refresh permissions, reconciliation, and artwork procedures. Debug builds of the app copy a newer pack from `pipeline/out/` into the app's data folder on start.

## Checks

```powershell
cargo test --workspace
npm run check
python -m unittest discover -s pipeline/tests -t .
```

## Release build

```powershell
npm run tauri build
```

The installer lands in `target/release/bundle/nsis/`.

## Data locations

| File | Where | Holds |
| --- | --- | --- |
| `game.sqlite` | app data folder (`%APPDATA%\app.siero.desktop` on Windows) | Game data pack, replaced on update |
| `user.sqlite` | same folder | The player's collection and saved teams, migrated in place |
