# Project map

Proton Manager: a Linux desktop app and command line, in Rust with gpui, that installs Proton and Wine
versions and edits game settings for Steam, Lutris, Heroic and other launchers.

## Checks
- Every change: `cargo test --workspace --locked`
- After changing `core/`: also `cd core && cargo kani`
- After changing `integrations/decky/`: `cd integrations/decky && npm test && npm run build`

## Rules
- Text on screen goes through `t("key")`. Add each key to every file in `locales/`; a test fails otherwise.
- Read and write the app's own JSON files with `src/store.rs`: it saves in one step and keeps damaged files.
- Tests never touch the real home folder, launchers or network. Use the stand-ins in `tests/offline.rs`.
- The "For developers" section of `README.md` lists the source files; update it when you add one.
- `gaps.md` holds open ideas. Remove an entry when it is done.

## Context (read only the file that matches the task)
- `core/`: `docs/context/core.md`
- Launchers, games, downloads, command line (`src/*.rs`): `docs/context/app.md`
- Window and text (`src/ui.rs`, `src/ui/`, `src/theme.rs`, `locales/`): `docs/context/ui.md`
- `integrations/decky/`: `docs/context/decky.md`
