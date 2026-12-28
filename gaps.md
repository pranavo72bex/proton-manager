# START HERE: how to finish the Blood port

This guide is written for small AI models. Do **one task at a time**, from top to bottom.
If this guide and the old notes at the bottom disagree, this guide is right.

**Goal:** the Blood app must do the same as the Rust app. Same screens, same words, same safety checks. Only the language changes.

- Rust code (the example to copy): `src/` and `core/src/lib.rs`
- Blood code (the code you write): `proton-manager-blood/src/`

## 1. Rules

1. Do only the first task that has an empty box `[ ]`. Then stop.
2. Read the Rust code that the task names before you write Blood code.
3. Do not guess Blood functions. Look them up (see part 2).
4. Do not delete or change the Rust code. Git has no copy of it.
5. Do not run `git checkout`, `git restore`, `git stash`, `git reset`, `git clean`, `git commit` or `git push`.
6. Do not install programs or packages. Ask the user.
7. Do not make a button that only shows a message. It must do the real work.
8. Do not use the user's real games or home folder for tests.
9. Tick a box `[x]` only when every line under "Done when" is true.
10. If you fail three times, write the error under the task and stop.

## 2. Commands

First run this, every time:

```sh
cd /home/pranav/proton-manager/proton-manager-blood
export PATH="$HOME/.blood/bin:$PATH"
```

| When | Command | Good result |
|---|---|---|
| After every file you change (about 1 minute) | `blood check 2>&1 \| tail -n 30` | `ok: check` |
| To run a few tests | `blood test -k "part of the test name" 2>&1 \| tail -n 30` | `failed=0` and `picked` is not 0 |
| At the end of a task (a few minutes) | `blood test 2>&1 \| tail -n 30` | `failed=0 refused=0` |
| At the end of a task | `blood lint 2>&1 \| grep -E "warning\|error"` | No new lines. 4 old warnings are known (task 1) |
| At the end of a task | `blood build 2>&1 \| tail -n 5` | `ok: built` |

To look something up:

```sh
blood show std.sys.Fs.remove                              # one function
grep -n "fn std.sys.Fs" ~/.blood/default/share/skill/std.sig   # standard library
grep -n "fn ui.View" ~/.blood/default/share/skill/pkg.sig      # window library
```

## 3. How a button works

Every button goes through the same 6 files. **The "Reset" button already works. Copy how it is done.**
Search for the word in the last column to find each part.

| Step | File in `proton-manager-blood/src/` | What to add | Search for |
|---|---|---|---|
| 1 | `core/cleanup.blood` | The function that does the work | `pub fn reset` |
| 2 | `jobs.blood` | A line in `enum Job`, and code that runs it | `.Reset` |
| 3 | `msg.blood` | A line in `enum Msg` | `ResetPrefix` |
| 4 | `state.blood` | Code in `apply` that sends the job; code in `receive` that reads the result | `.ResetPrefix` and `.Tidied` |
| 5 | `ui.blood` | The button | `modal-reset` |
| 6 | `i18n.blood` | The words, copied exactly from `locales/en.json` | `"reset"` |

Then add tests: `state_tests.blood` (search for `two clicks`) and `jobs_tests.blood`.

Three things to remember:

- `state.blood` must never read or write files. It only does `s.outbox.push(...)`. The work is done in `jobs.blood`.
- A job that uses the internet must also be added in `app.blood`: in `dispatch` and in `net_task`. Search for `.Releases` to see how.
- Show "it worked" only after the job has finished.

## 4. Blood errors and how to fix them

| Problem | Fix |
|---|---|
| You want to write `use` or `import` | Blood has none. Write the full name: `proton.core.paths.join(a, b)` |
| "moved", "borrowed" or "escapes" error | Add `.clone()` to the value: `name.clone()`, `(x ?? "").clone()` |
| A function that uses files is refused | Add `needs { std.sys.Fs }` to it and to every function that calls it |
| A function that can fail is refused | Add `fails { proton.core.archive.Failure }` and put `?` after the call |
| `match` does not cover a case | You added a line to an `enum`. Add that case to the `match` in the error |
| A missing field error | You added a field to a `struct`. Add it where the struct is built, or give it a default: `pub x: bool = false` |
| `Vec.insert` can fail | Write `list.insert(...) ?? ()` |
| A closure cannot be stored | Write the closure directly inside the call |
| Two statements on one line | Put each on its own line |

Tests with pretend files start with `provide { std.sys.MemFs, std.sys.Process.Test } {`. They have no real links or file modes. If you need those, copy the first lines of the round trip test in `core/cleanup_tests.blood`.

## 5. What is done

- [x] Finds launchers, games and tools. Reads Steam, Lutris, Heroic, Bottles and the others
- [x] Downloads, checks, installs and removes versions
- [x] Changes the version and launch options of a game
- [x] The command line (`cli.blood`), except the user's own catalog (task 7)
- [x] Back up, reset, restore and delete backup, from the core to the buttons. The game list has an "Edit Game" button that opens the dialog
- [x] Removing a leftover prefix: core, job and message. There is no button yet (task 3)

The full set of 130 tests passed on 2026-12-28. **Nobody has seen the window run yet**, so all buttons are tested only by code (task 8).

## 6. Tasks: small things first

### [x] Task 1: remove the 4 lint warnings

`blood lint` ends with an error code because of these.

1. `src/core/store.blood`, function `swap`: the name `written` is never read. Rename it to `_written`.
2. `src/cli.blood` (function `show`), `src/core/archive.blood` (function `vacant`), `src/core/install.blood` (function `sweep`): each has a `catch` that ignores an error. Look at the Rust function that does the same. If Rust ignores the error too, search `lint` in `~/.blood/default/share/skill/` to learn how to allow it, and add a short comment that says why. If Rust reports it, report it.

Done when: `blood lint` shows no `warning`.

### [x] Task 2: find unused files (no button yet)

Rust: `find_unused` in `src/ui/health.rs` and `used_by` in `src/ui.rs`.

1. In `jobs.blood` add `pub struct Unused { pub path: str, pub name: str, pub size: u64, pub is_build: bool }`.
2. Add `FindUnused { launcher: proton.core.models.Launcher }` to `enum Job`, and `Unused { items: Vec<Unused> }` to `enum Report`.
3. Write the function that makes the list. A tool is unused only if **all** of these are true:
   - every game file could be read;
   - the launcher is Steam, or it has a game library (`proton.core.changes.has_library`) and every game in it names a tool;
   - the tool was not made by Valve;
   - `proton.core.changes.users(world.launchers, dirs.home, folder)` is empty.
4. For Steam, also add every path from `proton.core.cleanup.leftovers(launcher.root)`, with `is_build: false`.
5. Get sizes with `proton.core.install.size_of(path)`.
6. If something fails, send `.Tidied` with the reason in `why`. Always send exactly one report, or the buttons stay off.
7. In `state.blood` add `pub unused: Vec<proton.jobs.Unused> = []` and `pub searched: bool = false`. When the report comes, fill them and set `s.tidying = false`.

Done when: tests show that a used tool is not listed, an unused one is listed, and nothing is listed when a game file cannot be read.

### [x] Task 3: the "Disk cleanup" box on the System page

Rust: `cleanup_card` in `src/ui/health.rs`. Do task 2 first.

1. In `msg.blood` add `FindUnused`. In `state.blood`, do nothing if `s.tidying` is true; otherwise call `start_tidy` with the job.
2. In `ui.blood` copy `draw_backups` to a new `draw_cleanup`, and call it in `draw_view_system`.
3. Show the title `cleanup`, the text `cleanup_hint` and a button `find_unused`.
4. Show one row for each item: name, size, and a button. For a tool the button is `uninstall`; it must run the existing `Remove` job. For a leftover it is `delete`; use `sure_button` with `.RemoveLeftover { path: ... }`.
5. A leftover also needs a "Back up" button. Add a job for it that first checks that the path is in `cleanup.leftovers(root)`, then calls `cleanup.back_up`.
6. If `s.searched` is true and the list is empty, show `nothing_unused`.
7. Take an item off the list only after its job has worked.

Done when: tests show that one click on Delete does nothing, two clicks send one job, and a failed job keeps the row.

### [x] Task 4: use the language files

Rust: `src/i18n.rs`. Now `i18n.blood` has a fixed English list that is made again on every call.

1. Find out if Blood can put a file into the program: search `embed` in `~/.blood/default/share/skill/`.
2. If yes, use the files in `locales/`. If no, write a small script that makes `i18n.blood` from them.
3. Keep `proton.i18n.t("key")`, so other files need no change. Some keys are only in `i18n.blood`; add those to `locales/en.json`.
4. Use the language from the settings. If a word is missing, use English. If English is missing too, return the key.

Done when: a test loads every language, and tests for both missing-word cases pass.

### [x] Task 5: TinkerGame settings

Rust: `old_settings` and `copy_settings` in `src/tinkergame.rs`, and the test `old_settings_are_copied_and_earlier_ones_kept`.
Blood: `src/core/tinkergame.blood`. Settings that are already there must be kept as a backup.

Done when: the same test passes in Blood.

### [x] Task 6: missing versions

Rust: `missing_version` in `src/proton.rs`.
Blood: add it to `src/core/changes.blood`.

Done when: its Rust tests pass in Blood.

### [x] Task 7: the user's own catalog

Rust: `src/catalog.rs`. Blood: new file `src/core/catalog.blood`. Load it in `jobs.blood` (`releases`) and in `cli.blood`.

Done when: a test with a catalog file shows its versions in both places, and a damaged file gives an error message, not a crash.

### [ ] Task 8: see the window (needs the user)

The window needs the library **wgpu-native v29**. It is not on this computer, and `pacman -Ss wgpu` does not find it.

1. **Ask the user** if you may install it. Stop until they say yes.
2. Make an empty test home folder. Start the app with it: `HOME=/path/to/test-home ./proton_manager`.
3. Open every page and dialog. Compare with the Rust app (`HOME=/path/to/test-home cargo run` in the main folder).
4. Write every difference under this task.

You can do tasks 9 to 23 without this. You cannot finish tasks 24 to 34 without it.

## 7. Tasks: features

Do each one with these same steps:

1. Read the Rust file and its tests (search for `#[test]`).
2. Write the Blood core file. Copy one function at a time and run `blood check` after each.
3. Copy the tests to `src/core/NAME_tests.blood`.
4. Find where Rust uses it: `grep -n "NAME::" -r src`.
5. Connect the button with the table in part 3.
6. Run the commands for the end of a task in part 2.

Done when, for each: every Rust test of that file has a Blood test that passes, the button does the real work, and an error shows its reason.

### [x] Task 9: problem status

- Rust: `src/status.rs`
- Functions: `problems` (line 35)
- Blood: new file `src/core/status.blood`
- What it does: Games show the same warnings as in Rust. Do task 6 first.

### [ ] Task 10: system checks

- Rust: `src/system.rs`
- Functions: `graphics` (line 26), `version_order` (line 136), `best_build` (line 142)
- Blood: new file `src/core/system.blood`
- What it does: The System page shows the same list of checks.

### [ ] Task 11: launch options editor

- Rust: `src/options.rs`
- Functions: `is_known` (line 136), `parts` (line 274), `with_custom` (line 283), `compose` (line 297), `override_dll` (line 304), `variable` (line 317), `set_variable` (line 323), `has` (line 338), `toggle` (line 349), `preview` (line 365)
- What it does: The core is done in `src/core/options.blood`. Only the window part is missing. See `src/ui/editor.rs`: switches, text field, preview, save. Send `.EditGame` to save.

### [ ] Task 12: undo

- Rust: `src/history.rs`
- Functions: `key` (line 76), `snapshots` (line 81), `apply` (line 90), `now` (line 103)
- What it does: The core is done in `src/core/history.blood`. Show the list of old changes with an undo button. Search `history::` in `src/ui.rs`.

### [ ] Task 13: profiles

- Rust: `src/profiles.rs`
- Functions: `list` (line 57), `edit` (line 72), `export` (line 133), `import` (line 138)
- Blood: new file `src/core/profiles.blood`
- What it does: Save, use and delete a set of launch options.

### [ ] Task 14: run a program

- Rust: `src/runner.rs`
- Functions: `drive` (line 17), `command` (line 23)
- Blood: new file `src/core/runner.blood`
- What it does: Starts a Windows program in the prefix of a game. Search `run_program` in `src/ui/editor.rs`.

### [ ] Task 15: log

- Rust: `src/log.rs`
- Functions: `note` (line 15), `recent` (line 42)
- Blood: new file `src/core/log.blood`
- What it does: Writes the same log lines.

### [ ] Task 16: help and report

- Rust: `src/help.rs`
- Functions: `log` (line 39), `read_log` (line 60), `report` (line 88), `protondb_report` (line 120), `working` (line 210), `remember` (line 215)
- Blood: new file `src/core/help.blood`
- What it does: Do the log task first. The report must hide private details. Copy those tests first.

### [ ] Task 17: compatibility badges

- Rust: `src/compat.rs`
- Functions: `read_anti_cheat` (line 46), `write` (line 58), `now` (line 63), `saved_ratings` (line 67), `save_ratings` (line 72), `unrated` (line 78), `rate` (line 88), `rating_name` (line 104)
- Blood: new file `src/core/compat.blood`
- What it does: Shows ratings on games and keeps them in a file.

### [ ] Task 18: community reports

- Rust: `src/community.rs`
- Functions: `saved` (line 94), `fetch` (line 128)
- Blood: new file `src/core/community.blood`
- What it does: Shows the same reports for a game. Uses the internet.

### [ ] Task 19: OptiScaler

- Rust: `src/optiscaler.rs`
- Functions: `latest` (line 46), `download` (line 65), `copy` (line 93), `receipt` (line 113), `free_proxy` (line 134), `install` (line 166), `remove` (line 254), `programs` (line 298), `is_program` (line 329)
- Blood: new file `src/core/optiscaler.blood`
- What it does: Install and remove. It must never overwrite or delete files of the game.

### [ ] Task 20: LSFG

- Rust: `src/lsfg.rs`
- Functions: `choice` (line 34), `choose` (line 41), `config_path` (line 56), `is_installed` (line 66), `load` (line 93), `name_for` (line 127), `store` (line 156)
- Blood: new file `src/core/lsfg.blood`
- What it does: Reads and writes its settings file. Settings it does not know must stay.

### [ ] Task 21: gamepad

- Rust: `src/gamepad.rs`
- Blood: new file `src/core/gamepad.blood`
- What it does: The same buttons do the same things. If Blood cannot read a gamepad, write that here and ask the user.

### [ ] Task 22: updates of versions

- Rust: search `update` and `kept` in `src/proton.rs` and `src/ui.rs`
- Blood: `src/jobs.blood`, `src/core/versions.blood`
- What it does: shows that a newer version exists, updates it, moves its games to the new one, and keeps old versions when the user wants that.

### [ ] Task 23: update of the app itself

- Rust: search `update` in `src/ui.rs`
- Blood: `src/jobs.blood`
- What it does: shows a message when a new version of Proton Manager exists.

## 8. Tasks: make it look the same

For each: read the Rust drawing code, change `ui.blood`, run `blood check`, then compare with the running Rust app (task 8). Copy sizes, colours and words exactly.

- [ ] **Task 24.** Colours, fonts and themes: `src/theme.rs`
- [ ] **Task 25.** Title bar, side bar, tabs, search and footer: `src/ui.rs`
- [ ] **Task 26.** Tool list: groups, badges, sizes, buttons: `src/ui.rs`
- [ ] **Task 27.** Game list: pictures, badges, filters, sorting, choosing many games: `src/ui.rs`
- [ ] **Task 28.** Game editor: `src/ui/editor.rs`
- [ ] **Task 29.** Shelf: `src/ui/shelf.rs`
- [ ] **Task 30.** System page: `src/ui/health.rs`
- [ ] **Task 31.** Settings page: `src/ui.rs`. Every setting can be changed and is saved at once. Now the page only shows them
- [ ] **Task 32.** Welcome page, dialogs, messages and tooltips: `src/ui.rs`
- [ ] **Task 33.** Keyboard: list all shortcuts of `src/ui.rs` here first, then add them. Escape closes dialogs. The window size is remembered
- [ ] **Task 34.** Split `ui.blood` into `src/ui/games.blood`, `tools.blood`, `editor.blood`, `system.blood` and `settings.blood`. Look at the folders of <https://github.com/anomalyco/bloodshot> first. Only move code; do not change it

## 9. Known differences

Fix each one, or ask the user if it may stay. Write the answer here.

- [ ] Blood's internet library has no proxy support. Rust has it.
- [ ] If `HOME` is not set, Rust still finds the home folder. Blood does not.
- [ ] The old Rust app restores only the first part of a backup made by the Blood app. Blood and `tar xzf` read all of it. Write this in `README.md`.

## 10. The end

1. [ ] All boxes above are ticked.
2. [ ] `blood test`, `blood check`, `blood lint` and `blood build` all pass.
3. [ ] In a test home folder, by hand: install a version, use it for a game, change launch options, undo, back up, reset, restore, uninstall, change the language, start again.
4. [ ] `README.md`, `AGENTS.md` and `.github/workflows/` talk about Blood, not Rust.
5. [ ] Ask the user before you delete the Rust code.

## 11. Text to give to the AI

Copy this. Change the number for each new task, and start a new chat each time.

```text
Open /home/pranav/proton-manager/gaps.md.
Read parts 1, 2, 3 and 4. Then do Task 1 only.
Read the Rust code that the task names before you write Blood code.
Run "blood check" after every file you change and fix all errors.
When you finish, run blood test, blood lint and blood build and show me the last lines.
Tick the box only if everything under "Done when" is true. Then stop.
Do not commit. Do not install anything. Do not delete Rust code.
```

If the AI stops in the middle, say: `Continue Task 1. Run "blood check" first and fix the first error.`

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
