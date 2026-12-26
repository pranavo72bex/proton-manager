# App logic (`src/*.rs`, without the window)

| Task | File |
|---|---|
| Releases, install, uninstall, Steam's files | `proton.rs` |
| Launchers and their folders | `launcher.rs` |
| Games of each launcher | `library.rs`, `lutris.rs`, `shortcuts.rs` |
| Downloads, sources the user adds | `download.rs`, `catalog.rs` |
| Launch options | `options.rs`, `options/overlay.rs` |
| Ratings, reports, what blocks a game | `compat.rs`, `community.rs`, `status.rs`, `help.rs` |
| Saved setups | `history.rs`, `profiles.rs` |
| Prefix backup, reset and leftovers | `cleanup.rs` |
| The app's own files | `store.rs`, `settings.rs`, `folders.rs` |
| Command line | `cli.rs` |

- Find folders with `xdg()` in `launcher.rs`.
- The Decky plugin reads the command line's `--json` output. Check `integrations/decky/main.py` before you change it.
- `tests/offline.rs` runs the whole program against stand-in launchers and a local download server.
