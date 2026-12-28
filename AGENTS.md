# Project map

Proton Manager: a Linux desktop app and command line, in Blood, that installs Proton and Wine
versions and edits game settings for Steam, Lutris, Heroic and other launchers.

## Checks
- Every change: `cd proton-manager-blood && blood test`
- Finish gate: `cd proton-manager-blood && blood test && blood check && blood lint && blood build`
- After changing `integrations/decky/`: `cd integrations/decky && npm test && npm run build`

## Rules
- Text on screen goes through `t("key")`. Add each key to every locale file used by the Blood port.
- Read and write the app's own JSON files with `proton-manager-blood/src/core/store.blood`: it saves in one step and keeps damaged files.
- Tests never touch the real home folder, launchers or network. Use the stand-ins in the Blood tests.
- The "For developers" section of `README.md` lists the source files; update it when you add one.
- `gaps.md` holds open ideas. Remove an entry when it is done.

## Context (read only the file that matches the task)
- `proton-manager-blood/src/core/`: core logic and tests
- `proton-manager-blood/src/`: app, state, messages, UI
- `integrations/decky/`: `docs/context/decky.md`
