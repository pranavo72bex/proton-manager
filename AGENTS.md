# Project map

Proton Manager: a Linux desktop app and command line, in Blood, that installs Proton and Wine
versions and edits game settings for Steam, Lutris, Heroic and other launchers.

## Checks
- Every change: `blood test`
- Finish gate: `blood test && blood check && blood lint && blood build --opt=z --lto=full`
- After changing `integrations/decky/`: `cd integrations/decky && npm test && npm run build`

## Rules
- `blood guide` shows the language, `blood guide std` the standard library.
- Text on screen goes through `t("key")`. Add each key to every locale file used by the Blood port.
- Read and write the app's own JSON files with `src/core/store.blood`: it saves in one step and keeps damaged files.
- Tests never touch the real home folder, launchers or network. Use the stand-ins in the Blood tests.
- The "For developers" section of `README.md` lists the source files; update it when you add one.
- `gaps.md` holds open ideas. Remove an entry when it is done.

## Context (read only the file that matches the task)
- `src/core/`: core logic and tests
- `src/`: app, state, messages, UI
- `integrations/decky/`: `docs/context/decky.md`
