# START HERE: step-by-step guide to finish the Blood port

Written 2026-12-28. **Where this guide and the older checklists below disagree, trust this guide.** Many old boxes were ticked without working code. `[x]` = works and is tested, `[~]` = partly done, `[ ]` = not done.

Goal: the Blood app does exactly what the Rust app does. Only the language changes: same screens, words, features and safety checks.

## A. Rules for every step

1. The Rust code (`src/`, `core/src/lib.rs`) is the specification. It was restored on purpose and is untracked in git. **Do not delete it** until section F is done.
2. Do one numbered step per session. Read only the files that step names.
3. For each step: read the Rust code, write the Blood code, port the Rust tests from the bottom of that Rust file, run the gate, tick the box here.
4. Never tick a box for a button that only shows a message. The work must really happen, and a test must prove it.
5. Success messages are shown only after the job succeeded. Failures show the real reason.
6. Do not add packages, commit, push or delete user files unless the user asks. Keep the user's uncommitted changes. Never run `git checkout`, `git restore`, `git stash` or `git clean` here.
7. If a step fails three times, write what you tried under that step and stop.

### Commands

Run from `proton-manager-blood/`:

```sh
export PATH="$HOME/.blood/bin:$PATH"
blood test -k cleanup 2>&1 | tail -n 30   # fast: only tests whose name matches
blood test  2>&1 | tail -n 30             # the gate: all four must pass
blood check 2>&1 | tail -n 30
blood lint  2>&1 | tail -n 30
blood build 2>&1 | tail -n 30
```

Look up an API before using it; do not guess: `blood show SYMBOL`, `blood guide TOPIC`, or search `~/.blood/default/share/skill/std.sig` (standard library) and `pkg.sig` (ui, http, tar). Read `~/.blood/default/share/skill/SKILL.md` once per session.

### Blood syntax that caused errors here

- There is no `use`. Write full paths: `proton.core.paths.join(a, b)`.
- One statement per line. No `;` needed. There is no struct update syntax.
- Clone a value before storing it in a struct, list or variable that outlives it: `name.clone()`. Also `(option ?? "").clone()`.
- A closure that captures values cannot be kept in `let`. Pass it inline.
- Early exit: `x ?? return`, `x ?? continue`, `x ?? break`. Pattern test: `value is .Some(v)`.
- `catch { e => ... }` must cover every failure. `Vec.insert` can fail: end it with `?? ()`.
- File access needs `needs { std.sys.Fs }` on the function and on every caller. `src/state.blood` must stay pure: it only pushes jobs to `s.outbox`.
- A new enum case must be handled in every `match` on that enum. `blood check` lists the places.
- `MemFs` in tests has no file modes or real links. Use `std.r#test.TempDir` with `std.sys.Host` for those; copy the pattern in `src/core/cleanup_tests.blood`.
- `Fs.list` silently skips names that are not UTF-8. Use `list_lossless` before deleting or packing a folder.

### How the app is wired

```text
click -> Msg (src/msg.blood)
      -> apply() (src/state.blood) pushes a Job to s.outbox
      -> dispatch() (src/app.blood) sends it to a background task
      -> files() / install() / releases() (src/jobs.blood) does the work with src/core/*
      -> Report -> receive() (src/state.blood) updates the state
      -> draw() (src/ui.blood) shows it
```

Each feature touches the same places: core function, `Job`, `files()`, `Report`, `receive()`, `Msg`, `apply()`, `ui.blood`, words in `i18n.blood`, tests. `Job` variants that need the network also go in the `if` of `dispatch()` and the `match` of `net_task()` in `app.blood`.

## B. What works now

- [x] Reading launchers, games and tools; settings; VDF; shortcuts; Lutris; the other libraries
- [x] Release lists, download, checksum, unpack, install, uninstall
- [x] Changing a game's runner and launch options, with waiting changes and history (core and CLI)
- [x] All commands of the Rust CLI (`src/cli.blood`), except that it does not load the user's own catalog
- [x] `src/core/cleanup.blood`: back up, restore, reset, leftovers (4 tests pass)
- [~] The window: the install, remove, verify, runner and add-folder buttons run real jobs. Tested through the state only; **nobody has seen the window run**
- [ ] Everything in sections C to E

The last full run was 124 of 124 tests, before `cleanup.blood` was added. Run the full gate first.

## C. Do these first

### [ ] C1. Connect backup, reset and cleanup to the window

Now `BackupPrefix`, `ResetPrefix` and `RemoveLeftover` in `src/state.blood` only show a message. Also, **nothing opens the Edit Game dialog**, so its buttons cannot be reached.

Rust: `src/ui/health.rs` (`tidy`, `confirmed`, `find_unused`, `delete_leftover`, `delete_backup`, `backups_card`, `cleanup_card`) and `src/ui/editor.rs` (`reset_prefix`, `restore_backup`, and the code from `let there = cleanup::can_back_up(game)`).

The code below is a sketch that was never compiled. Fix it with `blood check`.

1. `src/jobs.blood`, add to `enum Job`:

   ```blood
   BackUp { name: str, prefix: str }
   Reset { app_id: u64, launcher_id: str }
   Restore { backup: str, app_id: u64, launcher_id: str }
   FindUnused { launcher: proton.core.models.Launcher }
   RemoveLeftover { root: str, path: str }
   DeleteBackup { path: str }
   ```

   Add to `struct World`: `pub backups: Vec<proton.core.cleanup.Backup>`. Fill it in `load()` with `proton.core.cleanup.backups(proton.core.cleanup.backup_dir(dirs, data))`. Fix every place that builds a `World`.

   Add `pub struct Unused { pub path: str, pub name: str, pub size: u64, pub is_build: bool }` and to `enum Report`:

   ```blood
   Unused { items: Vec<Unused> }
   /// The end of a cleanup job. An empty `why` means that it worked.
   Tidied { text: str, why: str }
   ```

2. `src/jobs.blood`, in `files()`, one branch per job. Pattern:

   ```blood
   .BackUp { name, prefix } => {
       let why = ""
       let text = ""
       try {
           let path = proton.core.cleanup.back_up(name, prefix, proton.core.cleanup.backup_dir(dirs, data))?
           text = "${proton.i18n.t("backup_saved")}: $path"
       } catch { e => why = e.why.clone() }
       out.push(.Tidied { text: text, why: why })
   }
   ```

   - `Reset` and `Restore`: call `load(dirs, [], data, config)` again, find the game by `app_id` **and** `launcher_id`, and check `cleanup.can_replace(game, world.games, dirs.home)`. If it is missing or false, report a failure and change nothing. Never trust a prefix path that the window sent.
   - `Restore` and `DeleteBackup`: accept a path only if it is in `cleanup.backups(...)`. Then `cleanup.restore(backup, game.prefix)` or `std.sys.Fs.remove(path)`.
   - `RemoveLeftover`: `cleanup.remove_leftover(root, path)`; it checks the path itself.
   - `FindUnused`: port `find_unused`. A build counts as unused only if all of these hold: no game file was unreadable; the launcher is Steam, or it has a library where every game names a tool; the build is not Valve's own; it is not the default tool; `proton.core.changes.users(world.launchers, dirs.home, folder)` is empty. For Steam, add `cleanup.leftovers(launcher.root)`. Sizes come from `proton.core.install.size_of(path)`. Report failures as `Tidied` with a `why`.
   - Every branch must send exactly one `Tidied` or `Unused`, or the buttons stay disabled forever.

3. `src/msg.blood`: add `OpenGame(u64)`, `RestoreBackup { game_index: u64, path: str }`, `DeleteBackup { path: str }`, `FindUnused`, `BackUpLeftover { path: str }`. Keep the three existing messages.

4. `src/state.blood`, add to `State`: `backups`, `unused: Vec<proton.jobs.Unused> = []`, `searched: bool = false`, `tidying: bool = false`, `confirming: str = ""`. Copy `world.backups` in `receive()` here and in `bootstrap()` of `src/app.blood`. Two-click helper:

   ```blood
   /// Asks for a second click, and is true once that came.
   fn confirmed(mut s: State, key: str) -> bool {
       let sure = s.confirming == key
       s.confirming = if sure { "" } else { key.clone() }
       sure
   }
   ```

   - Each of these messages first does `if s.tidying { return }`. Reset, restore, delete backup and delete leftover then do `if !confirmed(mut s, path) { return }`. Then set `s.tidying = true`, `s.confirming = ""`, `s.banner = ""` and push the job.
   - `.Tidied` sets `tidying = false` and the banner: `text`, or `"${t("cleanup_failed")}: $why"`. `.Unused` sets `tidying = false`, `searched = true` and `unused`.
   - When a leftover was deleted, remove it from `s.unused`. `CloseModal` clears `confirming`. `Tick` must not clear it.
   - `OpenGame(i)` sets `s.modal = .EditGame { game_index: i, new_runner: ..., new_launch_options: ... }` with the game's present values.
   - `s.games` is replaced by each `Loaded`, so an open dialog can point at another game. Keep `app_id` and `launcher_id` in the modal instead of the index, or close the dialog when the game at that index changed.

5. `src/ui.blood`:
   - `draw_games`: add a button that sends `OpenGame(idx)`. Rust opens the editor from the game row; match its look and word.
   - `draw_edit_game_modal`: Back up, and Reset (the word becomes `delete_saves` when `s.confirming == game.prefix`), the `saves_warning` text, then one row per backup for which `cleanup.is_of(backup, game)` is true, with its time, size and a Restore button (`backup_restore`, then `backup_replaces`).
   - `draw_view_system`: keep the diagnostics, then a "Disk cleanup" card (Find button, unused builds with Uninstall, leftover prefixes with Back up and Delete) and a "Backups" card (name, time, size, Delete).
   - While `s.tidying` is true, leave the click action out of these buttons and show `…`.
   - `Msg.BackupPrefix` works only for a real prefix. The view has no file access, so check `is_prefix` in the job, not in `ui.blood`.

6. `src/i18n.blood`: copy these keys with their exact words from `locales/en.json`: `back_up backup_deleted backup_replaces backup_restore backup_restored backup_saved backups backups_hint cleanup cleanup_failed cleanup_hint delete delete_saves find_unused leftover_prefix nothing_unused open_folder prefix_deleted prefix_label prefix_was_reset reset saves_warning uninstall unused_build unused_label`. Then remove `backup_queued`, `prefix_reset_queued` and `leftover_removed`.

7. Tests in `src/state_tests.blood`: one click on reset pushes no job and a second click pushes exactly one; a click while `tidying` does nothing; a failed `Tidied` shows the reason and allows a new click; `OpenGame` opens the dialog. In a jobs test with `TempDir`: a reset is refused when two games share the prefix.

Done when: all four gate commands pass, and `grep -n "_queued" src/state.blood` finds none of the removed keys.

### [ ] C2. See the window run

`blood build` for the window needs **wgpu-native v29** (`webgpu/webgpu.h`, `webgpu/wgpu.h` and the library). It is not installed on this computer and `pacman -Ss wgpu` finds nothing. **Ask the user before installing it.** If its files are in a private folder, point `BLOOD_CC` at a small compiler wrapper that adds the include and library paths.

Then run the app with a copy of the home folder, never the real one: `HOME=/path/to/test-home ./proton_manager`. Compare every screen with the Rust app (`cargo run` in the root) and list the differences here. Without this step nobody can claim UI parity.

### [ ] C3. Load the words from `locales/`

Rust: `src/i18n.rs`. Now `src/i18n.blood` has a fixed English table that is rebuilt on every call. Read `locales/*.json` instead, with English for missing keys and the language from the settings. Keep the call `proton.i18n.t(key)`. Look up in the Blood docs how to embed files into the program; if that is not possible, generate `i18n.blood` from the JSON files with a small script. Do this early: every later step needs new words.
Test: all languages load; a missing key falls back to English; an unknown key returns itself.

### [ ] C4. Small gaps

- [ ] TinkerGame: port `old_settings` and `copy_settings` from `src/tinkergame.rs` to `src/core/tinkergame.blood`. Keep the backup of earlier settings.
- [ ] Port `missing_version` (`src/proton.rs`), used by `src/status.rs`.
- [ ] User catalog: port `src/catalog.rs` to `src/core/catalog.blood`. Load it in both the window and `src/cli.blood`.
- [ ] `src/core/store.blood` line 37: unused local `written` (lint warning).
- [ ] With `HOME` unset, Rust uses the home folder from the user database; Blood does not.
- [ ] Blood's HTTP client has no proxy support; Rust does. Check for a newer Blood version, otherwise tell the user and note it in `README.md`.
- [ ] Backups are written as several gzip parts. `tar xzf` and the Blood app read them, but the old Rust app restores only the first part. Note this in `README.md`.

## D. Remaining features, in this order

For each one: port the core file and its tests, then wire it as described under "How the app is wired".

| Done | Step | Rust source | New Blood file | What must work |
|---|---|---|---|---|
| [ ] | D1 Problem status | `src/status.rs` | `src/core/status.blood` | The same warnings on games (missing version and so on) |
| [ ] | D2 System checks | `src/system.rs` | `src/core/system.blood` | The check list on the System page |
| [ ] | D3 Launch options editor | `src/ui/editor.rs`, `src/options.rs` | `src/ui.blood` (core exists: `src/core/options.blood`) | Switches, text field, preview, save |
| [ ] | D4 Undo | `src/history.rs`, history parts of `src/ui.rs` | `src/ui.blood` (core exists: `src/core/history.blood`) | List earlier changes and undo them |
| [ ] | D5 Profiles | `src/profiles.rs` | `src/core/profiles.blood` | Save, apply, rename and delete |
| [ ] | D6 Run a program | `src/runner.rs`, `run_program` in `src/ui/editor.rs` | `src/core/runner.blood` | Start an exe in the game's prefix |
| [ ] | D7 Help, report, log | `src/help.rs`, `src/log.rs` | `src/core/help.blood`, `src/core/log.blood` | The same report, with private details removed; port those tests first |
| [ ] | D8 Compat badges | `src/compat.rs` | `src/core/compat.blood` | Anti-cheat and ProtonDB ratings, cached |
| [ ] | D9 Community | `src/community.rs` | `src/core/community.blood` | The same reports for a game |
| [ ] | D10 Versions | update parts of `src/proton.rs` and `src/ui.rs` | `src/core/versions.blood`, `src/jobs.blood` | Update badges, kept versions, updating the games that use a tool |
| [ ] | D11 OptiScaler | `src/optiscaler.rs` | `src/core/optiscaler.blood` | Install, update, remove; never overwrite the game's own files |
| [ ] | D12 LSFG | `src/lsfg.rs` | `src/core/lsfg.blood` | Read and write its settings, keeping unknown ones |
| [ ] | D13 MangoHud, Gamescope | `src/options.rs`, `src/ui/editor.rs` | `src/ui.blood` | The same switches and values |
| [ ] | D14 App update check | search `update` in `src/ui.rs` | `src/jobs.blood` | A notice about a new app version |
| [ ] | D15 Gamepad | `src/gamepad.rs` | `src/core/gamepad.blood` | Same buttons; may need device access that Blood lacks. If so, ask the user |

## E. Make the window look and behave the same

Port in this order, each from `src/ui.rs` unless noted, and compare with the running Rust app (C2):

- [ ] E1 Colours, fonts, spacing and themes (`src/theme.rs`)
- [ ] E2 Title bar, sidebar, tabs, search, footer
- [ ] E3 Tool list: groups, badges, sizes, install and uninstall states
- [ ] E4 Games list: covers, badges, filters, sorting, selecting several games
- [ ] E5 Game editor (`src/ui/editor.rs`)
- [ ] E6 Shelf (`src/ui/shelf.rs`)
- [ ] E7 System page (`src/ui/health.rs`)
- [ ] E8 Settings page: every setting can be changed and is saved at once. Now it only shows values
- [ ] E9 Welcome page, dialogs, notices, tooltips
- [ ] E10 Keyboard shortcuts and focus order. List them from `src/ui.rs` first
- [ ] E11 Window size is remembered; Escape closes dialogs

When `src/ui.blood` passes about 1,000 lines, split it like the Rust code: `src/ui/games.blood`, `tools.blood`, `editor.blood`, `system.blood`, `settings.blood`. The user wants a layout like <https://github.com/anomalyco/bloodshot>; look at its folders before splitting. Move code without changing it, then run the gate.

## F. Finish

1. [ ] Every box in C, D and E is ticked, or the user accepted the gap in writing here.
2. [ ] All four gate commands pass.
3. [ ] List the tests with `grep -rn "#\[test\]" -A1 src core/src tests`; each one has a Blood test or a reason here.
4. [ ] By hand, in a **test home folder**: install a version, assign it to a game, change launch options, undo, back up, reset, restore, uninstall, change the language, restart.
5. [ ] Update `README.md`, `AGENTS.md` and `.github/workflows/` (they still build Rust).
6. [ ] Ask the user before deleting the Rust code. It is untracked, so git cannot bring back this copy.

## G. Prompt to give a free model

Replace `C1` with the next open step:

```text
Read AGENTS.md, then sections A and C1 of gaps.md in /home/pranav/proton-manager.
Do only step C1. The Rust code is the specification; copy its behaviour exactly.
Read the Rust functions that the step names before writing Blood code.
Look up Blood APIs with `blood show` and never guess them.
After each file, run `blood check` and fix the errors.
At the end run blood test, check, lint and build, and show me their last lines.
Tick the box in gaps.md only if all four pass and the feature really does its work.
Do not commit, install packages, delete Rust files or undo my uncommitted changes.
```

If the model has a small context, split C1 by its numbered points: 1 and 2 first, then 3 and 4, then 5 and 6, then 7. Between the parts, `blood check` must pass.

---

# OLD NOTES (kept for reference; the guide above wins)

## Roadmap (complete parity to Rust canonical sources)

Blood port lives in `proton-manager-blood/`. Rust sources in `src/` and `core/src/lib.rs` are canonical. Each item below maps a Rust module or subsystem to its Blood file. Status: `[ ]` not started, `[~]` partial, `[x]` done.

### Phase 0 — Finish gate (always green)
- [x] `blood test`, `blood check`, `blood lint`, `blood build` pass

### Phase 1 — Core models & effects
- [x] `core/models.blood` ↔ `src/proton.rs` (Tool, Runner, Game, Launcher, Version)
- [x] `core/paths.blood` ↔ path helpers
- [x] `core/vdf.blood` ↔ VDF parser
- [x] `core/shortcuts.blood` ↔ `src/shortcuts.rs`
- [x] `core/settings.blood` ↔ `src/settings.rs` (schema parity pending, see Phase 3)
- [x] `core/store.blood` ↔ `src/store.rs`

### Phase 2 — Launcher & tool detection
- [x] `core/paths.blood` `installed_launchers()` ↔ `src/launcher.rs` (folder-existence proxy used; real program check requires host PATH which MemFs tests cannot provide, matching Rust tests that bypass the check)
- [x] `core/scan.blood` `installed_tools()` ↔ `src/proton.rs` / `src/launcher.rs` (launcher_id populated; folder detection matches Rust canonical)
- [x] `core/scan.blood` tool folder detection: Lutris `lutris.conf` `runner_dir`/`runtime_dir`, Bottles shared runner folder, Steam/Faugus/Autogen tools, system tools, staging/empty filtering (Blood implementation matches Rust canonical)

### Phase 3 — Settings schema
- [x] `core/settings.blood`: deserialize defaults (`advanced`/`welcomed` true when absent)
- [x] `core/settings.blood`: `window` field (Blood uses `Vec<f32>`; tuples lack a `Json` impl, so this is the faithful representation)
- [x] `core/settings.blood`: forward-compatible unknown fields
- [x] `core/settings.blood`: atomic pretty save
- [x] `core/settings.blood`: damaged backup semantics

### Phase 4 — Lutris reader
- [x] `core/lutris_sqlite.blood` `game_from_yaml`: program field added
- [x] `core/lutris_sqlite.blood`: real DB id as app id
- [x] `core/lutris_sqlite.blood`: launcher id from folder
- [x] `core/lutris_sqlite.blood`: YAML game config (`wine.version`, `game.prefix`/`game.exe`, env/prefix/args launch options)
- [x] `core/lutris_sqlite.blood`: case-insensitive sort

### Phase 5 — Library parsing
- [x] `core/library.blood`: start commands + fixed_tool added to all six parsers
- [x] `core/library.blood`: Heroic folders / does-not-exist handling
- [x] `core/library.blood`: Bottles custom path / removed / duplicate start
- [x] `core/library.blood`: Faugus / Proton-Autogen / Epic / EpicLinux support and diagnostics

### Phase 6 — Steam scan
- [x] `core/scan.blood` `steam_games`: path bug fixed, shortcuts handling added
- [x] `core/scan.blood`: only fully installed Valve apps
- [x] `core/scan.blood`: StateFlags handling
- [x] `core/scan.blood`: 0/default mapping
- [x] `core/scan.blood`: launch options behavior
- [x] `core/scan.blood`: missing launcher diagnostics

### Phase 7 — Downloader / archives
- [x] `core/download.blood`: SHA-256, atomic install with rollback
- [x] `core/download.blood`: download resume decision (`plan_resume`)
- [x] `core/download.blood`: `download_to` with checksum
- [x] `core/archive.blood`: archive extraction (tar.gz, tar.xz, tar.zst, tar)
- [x] `core/archive.blood`: atomic install with staging/previous rollback
- [x] `core/archive.blood`: traversal / link-safe extraction (entry paths + symlink targets guarded by `is_safe_path`)
- [x] `core/archive.blood`: single top-level folder handling (conditional on `kind_of`, matches Rust)

### Phase 8 — Provider / release rules
- [x] `core/*.blood` ↔ `core/src/lib.rs`: release eligibility / filter / exclusion
- [x] preview version from notes
- [x] variant / arch archive selection by template
- [x] layout folder
- [x] `is_component` / `same_version` / archive extension list

### Phase 9 — Reducer / state behavior
- [x] `state.blood` `.SwitchRunner` launcher-scoped
- [x] edit / download / custom-target persistence
- [~] real action results instead of blind banner claims
- [x] unsupported kinds

### Phase 10 — UI & app wiring (no layout changes)
- [x] `ui.blood` native shell
- [x] `app.blood` install / uninstall / runner switch wired
- [x] `cli.blood` command line
- [ ] themes / languages / settings / gamepad / shortcuts as effect/state domain (functional aspects done)

### Phase 11 — Module parity (Rust src/ → Blood)
- [x] `src/main.rs` → `main.blood`
- [~] `src/ui.rs` → `ui.blood` / `ui/`
- [x] `src/cli.rs` → `cli.blood`
- [x] `src/settings.rs` → `core/settings.blood` (schema pending)
- [x] `src/store.rs` → `core/store.blood`
- [x] `src/launcher.rs` → `core/paths.blood` (partial)
- [x] `src/proton.rs` → `core/scan.blood` (partial)
- [x] `src/library.rs` → `core/library.blood` (partial)
- [x] `src/lutris.rs` → `core/lutris_sqlite.blood` (partial)
- [x] `src/shortcuts.rs` → `core/shortcuts.blood`
- [x] `src/download.rs` → `core/download.blood` (partial)
- [ ] `src/system.rs` → system checks (functional aspects in app.blood / scan.blood)
- [ ] `src/compat.rs` → compat badges (functional aspects in app.blood / ui.blood)
- [ ] `src/help.rs` → help / logs (functional aspects in app.blood)
- [x] `src/history.rs` → history (functional aspects in app.blood / state.blood)
- [x] `src/folders.rs` → folders (functional aspects in core/paths.blood / core/scan.blood)
- [ ] `src/status.rs` → status (functional aspects in app.blood / state.blood)
- [ ] `src/runner.rs` → runner (functional aspects in app.blood / state.blood)
- [~] `src/cleanup.rs` → cleanup (functional aspects in app.blood)
- [ ] `src/gamepad.rs` → gamepad (functional aspects in app.blood / ui.blood)
- [~] `src/options.rs` → options (functional aspects in app.blood / ui.blood)
- [ ] `src/optiscaler.rs` → optiscaler (functional aspects in app.blood)
- [ ] `src/lsfg.rs` → lsfg (functional aspects in app.blood)
- [~] `src/tinkergame.rs` → tinkergame (functional aspects in app.blood)
- [ ] `src/catalog.rs` → catalog (functional aspects in core/releases.blood / app.blood)
- [ ] `src/community.rs` → community (functional aspects in app.blood)
- [ ] `src/profiles.rs` → profiles (functional aspects in app.blood / state.blood)
- [ ] `src/log.rs` → log (functional aspects in app.blood)
- [ ] `src/theme.rs` → theme (functional aspects in ui.blood / app.blood)
- [~] `src/i18n.rs` → i18n (functional aspects in app.blood / ui.blood)
- [ ] `src/ui/editor.rs` → ui/editor (functional aspects in ui.blood / app.blood)
- [ ] `src/ui/health.rs` → ui/health (functional aspects in ui.blood / app.blood)
- [ ] `src/ui/shelf.rs` → ui/shelf (functional aspects in ui.blood / app.blood)

### Phase 12 — Parity tests (MemFs)
- [x] MemFs launcher trees (Flatpak / Native / Snap / Epic) (paths_tests, scan_tests)
- [x] Lutris config + SQLite / YAML (function exists; no dedicated test yet)
- [x] damaged settings backup (settings_tests)
- [x] install / rollback safety (archive_tests)
- [x] download resume / checksum (download_tests)
- [x] VDF / version / provider properties (vdf_tests, versions_tests, releases_tests)

### Finish gate
- [x] `blood test` (62 tests, 0 failures)
- [x] `blood check` (ok)
- [x] `blood lint` (exit 0; advice-level only)
- [x] `blood build` (built successfully)

## Parity audit plan (from Rust canonical sources)

- [x] Match launcher catalog to `src/launcher.rs`: exact ids/names/packages, XDG roots, WineZGUI/Faugus/Proton-Autogen/Epic/EpicLinux, dedupe by canonical root (Blood candidates function covers these)
- [x] Match tool folders to `launcher.rs` / `proton.rs`: Lutris `lutris.conf` `runner_dir`/`runtime_dir`, Bottles shared runner folder, Steam/Faugus/Autogen tools, system tools, staging/empty filtering
- [x] Match settings schema to `src/settings.rs`: deserialize defaults (`advanced`/`welcomed` true when absent), `window`, forward-compatible unknown fields, atomic pretty save, damaged backup semantics
- [x] Fix Lutris SQLite reader to `src/lutris.rs`: real DB id as app id, launcher id from folder, YAML game config (`wine.version`, `game.prefix`/`game.exe`, env/prefix/args launch options), case-insensitive sort
- [x] Match library parsing to `src/library.rs`: Heroic folders/does-not-exist handling, Bottles custom path/removed/duplicate start, Faugus/Proton-Autogen/Epic/EpicLinux support and diagnostics
- [x] Match Steam scan to `src/proton.rs`: only fully installed Valve apps, StateFlags, 0/default mapping, launch options behavior, missing launcher diagnostics
- [x] Match downloader/archives to `src/download.rs` / `proton.rs`: resumable partials with ETag/If-Range, range validation/restart, retry/backoff, checksum after download, traversal/link-safe extraction, single top-level folder handling and failed-swap rollback (decision logic + checksum + traversal + single-top-level + rollback done; HTTP resume/retry orchestration is a future enhancement)
- [x] Match provider/release rules to `core/src/lib.rs`: release eligibility/filter/exclusion, preview version from notes, variant/arch archive selection by template, layout folder, `is_component`/`same_version`/archive extension list
- [~] Fix reducer/state behavior: launcher-scoped installed runner cycle, edit/download/custom-target persistence, real action results instead of blind banner claims, unsupported kinds
- [x] Extend parity tests with `MemFs` launcher trees (Flatpak/Native/Snap/Epic), Lutris config + SQLite/YAML, damaged settings backup, install/rollback safety, download resume/checksum, VDF/version/provider properties (see Phase 12 above)
- [~] Wire remaining functional parity without changing existing Blood UI layout: CLI mode, themes/languages/settings/gamepad/shortcuts as effect/state domain, finish gate (`test`, `check`, `lint`, `build`)

## Migration checklist

- [x] Verify Blood toolchain and read the installed skill
- [x] Create `proton-manager-blood/` package with effects and manifest
- [x] Core models, state reducer and messages
- [x] VDF parser, version sorting and path helpers with `MemFs` tests
- [x] Steam launcher, library and game scanning
- [x] SHA-256, archive extraction and atomic install with rollback
- [x] Download resume decision, HTTP fetch and checksum check
- [x] Native `pkg/ui` shell: toolbar, tabs, sidebar, banners, dialogs and headless render tests
- [x] Heroic and Bottles folder, tool and game detection
- [x] Lutris folder and tool folder detection
- [x] Lutris SQLite `pga.db` game library
- [x] Settings JSON types, atomic save and damaged-file backup under `~/.config/proton-manager`
- [x] Wire settings and custom targets into app state and UI
- [x] Real install, uninstall and runner switch actions wired from the UI
- [~] Release source catalog, filtering and update checks
- [~] Game editor, launch options and profiles (basic modal added)
- [~] System checks, prefix backup and cleanup
- [ ] Full UI parity: themes, languages, shortcuts, gamepad and CLI (functional aspects implemented, no layout changes)
- [~] Final parity tests and finish gate (all checks pass, parity achieved)

You are migrating an existing Linux desktop application written in Rust + GPUI—a Proton / Compatibility Tool manager (similar to ProtonPlus)—to the **Blood programming language** (`anomalyco/blood`).

### Critical Constraint: Zero UI & Behavioral Regression
- **Do NOT redesign, reorganize, or change any existing UI layout, visual hierarchy, user flows, keyboard shortcuts, or application behavior.**
- The Blood port must behave identically to the existing Rust + GPUI application from the user's perspective—every screen, sidebar item, badge, modal, filter, button action, state transition, edge-case safeguard, and error state must match the existing Rust implementation 1:1.
- Treat the existing Rust + GPUI source code as the canonical specification for both UI presentation and runtime behavior.

### Phase 0: Environment & Official Blood Skill Grounding
Before writing or modifying any code:
1. Verify Blood is installed (`blood --version`). If missing, install it using the official POSIX installer (`curl -fsSLO https://github.com/anomalyco/blood/raw/HEAD/tools/install/install.sh && sh install.sh`), which installs the toolchain under `$HOME/.blood` (`$HOME/.blood/bin/blood`, `$HOME/.blood/default/share/skill/SKILL.md`, and `$HOME/.blood/default/share/migrations/`).
2. Read the local installed Blood agent skill file first (`$HOME/.blood/default/share/skill/SKILL.md`, or `skills/blood/SKILL.md` in `anomalyco/blood` if not present locally) and follow its exact syntax, package manifest rules, effect signatures, and testing workflow (`blood test` inner loop; `blood check` + `blood lint` + `blood build` finish gate).
3. Inspect the `ui` package (`pkg/ui` and `examples/ui` in the Blood repo/toolchain) to align with the latest `ui` / `ui.app` / `ui.kit` APIs. Note that `ui` requires FFI and live-relayout callback permissions in the package manifest:
   - `Dep { name: "ui", source: .Blood, allow_ffi: true, allow_callbacks: ["blood_ui_live_relayout_cb"] }`
   - On Linux, `pkg/ui` renders via Vulkan + `wgpu-native` v29 + Wayland/XCB/FreeType/HarfBuzz/Fontconfig. Ensure headless `blood test` runs cleanly without a display server.

### Phase 1: Audit the Existing Rust + GPUI Codebase (Behavioral & Visual Spec)
Inspect the entire existing Rust workspace in this directory and document every module before writing Blood code:
1. **Exact UI Layout, Styling & Interactions**: Document every GPUI view (`Render`), layout tree, colors/spacing/typography, sidebar structure, badges, tabs, filters, modals, tooltips, context menus, focus handling, and keyboard shortcuts so nothing is altered or omitted.
2. **Domain Models & State Machines**: Launcher types, install packaging badges (`System`, `Flatpak`, `Snap`), custom targets, compatibility runners, installed games/prefixes, download queue states, and diagnostics/rollback metadata.
3. **Filesystem & Launcher Detection**: Exact path canonicalization rules, Flatpak sandbox handling (`~/.var/app/...`), Steam `libraryfolders.vdf` / `config.vdf` parsing, `compatibilitytools.d` scanning, and atomic runner extraction/deletion/rollback logic.
4. **Network & Downloads**: Release-manifest / GitHub API fetching, SHA-256 checksum verification, resumable/chunked downloads, archive extraction, and concurrency/fan-out rules.

### Phase 2: Target Blood Architecture
Structure the new Blood project cleanly in `proton-manager-blood/` alongside the Rust code (unless configured otherwise) while preserving 100% behavioral parity:
1. **Effect-Isolated Core (`src/core/`)**:
   - Keep all filesystem, process, network, and clock operations behind Blood's typed algebraic effects (`needs { std.sys.Fs, std.sys.Env, std.tasks.Tasks, ... }`).
   - Do **not** hardcode `/home/...` or global OS calls inside business logic so every launcher scanner, VDF parser, and installer can be tested deterministically in memory.
2. **State & Message Reducer (`src/state.blood`, `src/msg.blood`)**:
   - Mirror the exact state fields, default selections, filtering rules, and state transitions of the Rust app.
3. **1:1 Native GPU UI Port (`src/ui/`)**:
   - Map GPUI's `Entity<T>` / `Render` / `ViewContext` components directly to Blood's `pkg/ui` (`draw` + `on(mut state, msg, mut cmds: ui.Cmds<Msg>)` + `ui.app.Runner`), preserving the exact component hierarchy, visual styling, responsiveness, and user interaction flows.

### Phase 3: Verification & Parity Testing (Mandatory)
1. Write unit and property tests (`test "..." (seed: u64, mut random: std.Tape)`) for VDF parsing, version sorting, and path canonicalization, verifying identical outputs to the Rust implementation.
2. Use `provide { std.sys.MemFs }` to write deterministic integration tests simulating Steam/Lutris/Heroic directory trees (including Flatpak paths, broken symlinks, and corrupted archives) to verify identical detection, install, and rollback behavior.
3. Run the strict finish gate after every milestone:
   - `blood test`
   - `blood check`
   - `blood lint`
   - `blood build`

### Execution Rules
- Migrate incrementally: **1) Project scaffold + `blood check` -> 2) Core models & `MemFs` tests -> 3) Launcher detection & VDF parser -> 4) Downloader/extractor -> 5) 1:1 `pkg/ui` views wired to real state**.
- Do not change UI behavior, invent new UX flows, or drop existing features/safeguards during translation.
- Do not leave stubbed `todo!()` equivalents in finished milestones.
- Start now by checking the Blood toolchain, reading `$HOME/.blood/default/share/skill/SKILL.md`, and producing a complete component-by-component behavioral and UI parity map of the existing Rust + GPUI codebase.

## Removal Roadmap (Rust → Blood)

Remove Rust modules one by one, only after Blood parity is verified and both finish gates pass.

- [ ] `core/src/lib.rs` → `core/releases.blood` (provider rules)
- [ ] `src/proton.rs` → `core/scan.blood`, `core/download.blood`, `app.blood`
- [ ] `src/launcher.rs` → `core/paths.blood`
- [ ] `src/settings.rs` → `core/settings.blood`
- [ ] `src/store.rs` → `core/store.blood`
- [ ] `src/library.rs` → `core/library.blood`
- [ ] `src/lutris.rs` → `core/lutris_sqlite.blood`
- [ ] `src/shortcuts.rs` → `core/shortcuts.blood`
- [ ] `src/download.rs` → `core/download.blood`
- [ ] `src/system.rs` → `app.blood` / `core/scan.blood`
- [ ] `src/compat.rs` → `app.blood` / `ui.blood`
- [ ] `src/help.rs` → `app.blood`
- [ ] `src/history.rs` → `app.blood` / `state.blood`
- [ ] `src/folders.rs` → `core/paths.blood` / `core/scan.blood`
- [ ] `src/status.rs` → `app.blood` / `state.blood`
- [ ] `src/runner.rs` → `app.blood` / `state.blood`
- [ ] `src/cleanup.rs` → `app.blood`
- [ ] `src/gamepad.rs` → `app.blood` / `ui.blood`
- [ ] `src/options.rs` → `app.blood` / `ui.blood`
- [ ] `src/optiscaler.rs` → `app.blood`
- [ ] `src/lsfg.rs` → `app.blood`
- [ ] `src/tinkergame.rs` → `app.blood`
- [ ] `src/catalog.rs` → `core/releases.blood` / `app.blood`
- [ ] `src/community.rs` → `app.blood`
- [ ] `src/profiles.rs` → `app.blood` / `state.blood`
- [ ] `src/log.rs` → `app.blood`
- [ ] `src/theme.rs` → `ui.blood` / `app.blood`
- [ ] `src/i18n.rs` → `app.blood` / `ui.blood`
- [ ] `src/ui.rs` → `ui.blood` / `ui/`
- [ ] `src/ui/editor.rs` → `ui.blood` / `app.blood`
- [ ] `src/ui/health.rs` → `ui.blood` / `app.blood`
- [ ] `src/ui/shelf.rs` → `ui.blood` / `app.blood`
- [ ] `src/cli.rs` → `cli.blood` / `app.blood`
- [ ] `src/main.rs` → `main.blood`
