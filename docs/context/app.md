# App logic (`src/`, without the window)

| Task | File |
|---|---|
| Releases, install, uninstall | `core/feeds.blood`, `core/releases.blood`, `core/install.blood` |
| Launchers and their folders | `core/scan.blood`, `core/folders.blood` |
| Games of each launcher | `core/library.blood`, `core/library_edit.blood`, `core/shortcuts.blood`, `core/lutris_sqlite.blood`, `core/sqlite_read.blood` |
| Edits that wait until a launcher closes | `core/changes.blood` |
| Downloads, sources the user adds | `core/download.blood`, `core/proxy.blood`, `core/catalog.blood` |
| Launch options | `core/options.blood`, `core/overlay.blood` |
| Ratings, reports, what blocks a game | `core/compat.blood`, `core/community.blood`, `core/status.blood`, `core/help.blood` |
| Saved setups | `core/history.blood`, `core/profiles.blood` |
| Prefix backup, reset and leftovers | `core/cleanup.blood` |
| The app's own files | `core/store.blood`, `core/settings.blood`, `core/log.blood` |
| Command line | `cli.blood` |

- Never bypass the proxy setting: every download goes through `core/download.blood`.
- The Decky plugin reads the command line's `--json` output. Check `integrations/decky/main.py` before you change it.
- `offline.py` runs the whole program against stand-in launchers and a local download server. Run `blood build` first.
