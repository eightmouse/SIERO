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

### Reuse the primary development artifacts

The primary checkout holds the validated local baseline. A fresh linked worktree can reuse it without network acquisition. Find the primary path using `git worktree list` and run the following from the new checkout (the destination paths must be absent). The primary's local artwork and source snapshots are ignored by Git.

```powershell
$primary = (git worktree list --porcelain | Select-Object -First 1).Substring(9)
New-Item -ItemType Directory -Force -Path pipeline/out, design | Out-Null
foreach ($relative in @('pipeline/.cache', 'pipeline/out/game.sqlite',
                       'pipeline/out/game.coverage.json', 'pipeline/out/public-inventory',
                       'pipeline/out/public-inventory.json', 'pipeline/out/artwork', 'design/art')) {
    $source = Join-Path $primary $relative
    if ((Test-Path -LiteralPath $source) -and !(Test-Path -LiteralPath $relative)) {
        Copy-Item -LiteralPath $source -Destination $relative -Recurse
    }
}
```

Existing destination directories or files are preserved. For a partially populated cache or artwork directory, compare digests and copy missing entries individually; retain differing snapshots for review. Never copy `user.sqlite` from the primary checkout. Build a candidate with a separate output path and compare coverage and normalized contents before promoting it to `pipeline/out/game.sqlite` or `standalone/game.sqlite`. The portable executable and art folder follow the same local-only artifact workflow.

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
| `user.sqlite` | same folder | The player's Inventory, account answers and saved teams, [upgraded in place](inventory.md#upgrades) |
| `backups/` | same folder | Checked copies of `user.sqlite` from before an upgrade and before a session's first edit |

## Screenshot recognizer

A build reads screenshots only when a packaged recognizer is in `recognizer/` beside the executable. Development builds also look in `pipeline/out/recognizer-package`. The package holds game artwork, so it stays private and out of Git. Everything else works without it.

```
python recognizer/package.py build <frozen folder> pipeline/out/recognizer-package
```

It needs the Python, numpy and OpenCV versions recorded at the freeze, because it copies them. It stops if any file differs from the freeze.

`cargo test -p siero-app import -- --include-ignored` reads a real page with it. Set `SIERO_RECOGNIZER` to the package and `SIERO_PAGE` to a page that was already used in development, never one kept for qualification.
