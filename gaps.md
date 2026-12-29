# How to finish the Blood port

This guide is written for small AI models. Do **one task at a time**, from top to bottom.

**Goal:** the Blood app must do the same as the Rust app. Same screens, same words, same safety checks. Only the language changes.

- Rust code (the example to copy): `src/` and `core/src/lib.rs`
- Blood code (the code you write): `proton-manager-blood/src/`
- In this guide, a `.rs` file is in the main folder and a `.blood` file is in `proton-manager-blood/`. The commands run in `proton-manager-blood/`, so there the Rust code is `../src/`.

Finished tasks are not in this file. Last check of the code: 2026-12-29. All 147 Blood tests passed.

## 1. Rules

1. Do only the first task that has an empty box `[ ]` and is not marked **BLOCKED**. Then stop.
2. Read the Rust code that the task names before you write Blood code.
3. Do not guess Blood functions. Look them up (see part 2).
4. Do not delete or change the Rust code. It is the example to copy, and `compare.sh` needs it.
5. Do not run `git checkout`, `git restore`, `git stash`, `git reset`, `git clean`, `git commit` or `git push`.
6. Do not install programs or packages. Ask the user.
7. Do not make a button that only shows a message. It must do the real work.
8. Do not use the user's real games or home folder for tests.
9. A function that nothing calls is **not done**. The app must use it.
10. Tick a box `[x]` only when every line under "Done when" is true **and** the checklist in part 5 is done.
11. If you fail three times, write the error under the task, mark it **BLOCKED** and stop.

## 2. Commands

First run this, every time:

```sh
cd /home/pranav/proton-manager/proton-manager-blood
export PATH="$HOME/.blood/bin:$PATH"
```

| When | Command | Good result |
|---|---|---|
| After every file you change | `blood check 2>&1 \| tail -n 30` | `ok: check` |
| To run a few tests | `blood test -k "part of the test name" 2>&1 \| tail -n 30` | `failed=0` and `picked` is not 0 |
| At the end of a task | `blood test 2>&1 \| tail -n 30` | `failed=0 refused=0` |
| At the end of a task | `blood lint 2>&1 \| grep -E "warning\|error"` | No output (after task 1) |
| At the end of a task | `blood build 2>&1 \| tail -n 5` | `ok: built` |
| At the end of a task, after the build | `./compare.sh` | No new `DIFFERENT` line (see part 5) |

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

## 5. How to test

Every task needs Blood tests. `src/core/NAME.blood` has its tests in `src/core/NAME_tests.blood`.

1. Find the Rust tests: `grep -n -A3 "#\[test\]" ../src/NAME.rs`.
2. Copy **each** one to Blood. Keep the same input and the same expected values. Never change an expected value to make a test pass: fix the code.
3. Add a test for an error: a missing file, a damaged file or a failed job.
4. For a button, add a test in `state_tests.blood` (the click sends one job) and one in `jobs_tests.blood` (the job does the work).
5. In a test, do not hide errors with `catch { ... => {} }` or `?? ""` while you prepare files. A hidden error can make a bad test pass.

### Compare with Rust, one to one

`compare.sh` runs the same command in both apps, on equal pretend home folders, and compares the text, the exit code and the files. It uses no internet and no real games.

```sh
(cd .. && cargo build --locked --quiet)   # only if target/debug/proton-manager is missing
blood build 2>&1 | tail -n 5
./compare.sh
```

It must show `same` for every line. In a difference, `-` is Rust and `+` is Blood. Rust is right. Until task 4 is done, the last `launchers` line is `DIFFERENT`; that is known.
If your task changes something the command line can show, add a `same ...` line to `compare.sh`.

### Checklist for the end of every task

- [ ] Every Rust test of that code has a Blood test.
- [ ] The app uses the new code: `grep -rn "NAME" src/ | grep -v _tests` shows a call outside its own file.
- [ ] All "end of a task" commands in part 2 give the good result.
- [ ] A test note is under the task, like this example:

```text
Test note (2026-12-30): blood test passed=150 failed=0. compare.sh different=0.
New tests: "name one", "name two". Not tested: the button in the window.
```

(Do not tick the boxes of this checklist here. It is used again for every task.)

## 6. Tasks: finish what was started

These were marked as done before, but a check of the code on 2026-12-29 showed that parts are missing.

### [x] Task 1: remove the lint warnings

`blood lint` shows 64 warnings, all in `src/core/system.blood`. Nearly all are `needless_clone`: remove `.clone()` where the message says so. For `unused_local`, remove the name.

Done when: `blood lint` shows no `warning`, and all tests pass.

Test note (2026-12-29): blood test passed=147 failed=0. blood check ok. blood lint warning=0. blood build ok. compare.sh different=1 (known launchers line, task 4). No new tests (lint only). Not tested: the window.

### [ ] Task 2: the "Disk cleanup" box on the System page

Rust: `cleanup_card` in `src/ui/health.rs`.
Already there: the jobs, the messages (`FindUnused`, `RemoveLeftover`, `BackUpLeftover`, `RemoveCleanupTool`), the code in `state.blood` and its tests. **Only the drawing in `ui.blood` is missing.**

1. In `ui.blood` copy `draw_backups` to a new `draw_cleanup`, and call it in `draw_view_system`. Do not copy its first line (`if s.backups.is_empty()`): the box must always show.
2. Show the title `cleanup`, the text `cleanup_hint` and a button `find_unused` that sends `.FindUnused`.
3. Show one row for each item of `s.unused`: name, size and buttons.
   - A tool (`is_build` is true): button `uninstall`, sends `.RemoveCleanupTool { path: ... }`.
   - A leftover (`is_build` is false): a "Back up" button that sends `.BackUpLeftover { path: ... }`, and a delete button made with `sure_button` and `.RemoveLeftover { path: ... }`.
4. If `s.searched` is true and the list is empty, show `nothing_unused`.

Done when: a test in `ui_tests.blood` draws the box empty, with a tool and with a leftover.

Test note (2026-12-29): blood test passed=148 failed=0. blood check ok. blood lint warning=0. blood build ok. compare.sh different=1 (known launchers line, task 4). New tests: "cleanup box draws empty, with a tool and with a leftover". Not tested: the button in the window.

### [ ] Task 3: keep the language in memory, not in `/tmp`

Rust: `src/i18n.rs`. Blood: `src/i18n.blood`.
All words of all languages are there. The problem: `set_language` writes the language to `/tmp/proton-lang.txt`, and `t` reads that file and builds the whole word list again for every word. That is slow, and other users of the computer can change the file.

1. Search `~/.blood/default/share/skill/` for a way to keep a value for the whole program (try `static`, `global`, `once`, `embed`).
2. If there is one, keep the language and its word list there. If not, keep them in `State` and give them to the drawing functions.
3. Remove every use of `/tmp/proton-lang.txt`.
4. A word that is missing in a language is shown in English. If English has no such word, show the key.

Done when: `grep -rn "proton-lang" src/` finds nothing, and tests load all 7 languages (de, en, es, fr, it, ja, ru) and check both missing-word cases.

Test note (2026-12-29): blood test passed=149 failed=0. blood check ok. blood lint warning=0. blood build ok. compare.sh different=1 (known launchers line, task 4). grep "proton-lang" finds nothing. New tests: "all seven languages load their own words", "a word missing in the language is shown in English", "a word missing in English shows the key" (replaced two old tests). Not tested: the window.

### [ ] Task 4: show a launcher only if its program is installed

Rust: `src/launcher.rs`, lines 245 to 275 and `find` (search for `installed(program)`). A removed launcher leaves its folder behind, so Rust also looks for its program in `PATH`, its Flatpak folder or its menu entry.
Blood: `src/core/paths.blood`. It looks only at the folder, so it shows launchers that are gone.

1. Copy the check. Keep it out of `candidates_xdg`, or pass the answer in, so tests can use pretend programs.
2. Test: folder and program, folder only, Flatpak, and an AppImage that has only a menu entry.

Done when: `./compare.sh` shows `different=0`.

Test note (2026-12-29): blood test passed=152 failed=0. blood check ok. blood lint warning=0. blood build ok. compare.sh different=0. New tests: "a launcher is shown with its folder and its program, not its folder alone", "a flatpak launcher needs its flatpak app folder", "an appimage with only a menu entry is shown". Updated existing launcher tests to pass pretend programs. Not tested: the window.

### [ ] Task 5: the button that copies old TinkerGame settings

Rust: `copy_old_settings` in `src/ui.rs`, and the button (search for `"copy_old_settings"`).
Already there: `old_settings` and `copy_settings` in `src/core/tinkergame.blood`, with a test. **Nothing calls them.**

Add the job, the message, the state code and the button (part 3). Show the button only when `old_settings` returns something. `ui.blood` must not look for files: let a job find it and keep the answer in `State`.

Done when: tests show that one click sends one job, that the job copies the settings, and that an error shows its reason.

Test note (2026-12-29): blood test passed=157 failed=0. blood check ok. blood lint warning=0. blood build ok. compare.sh different=0. New tests: "one click on copy old settings sends one job", "a copy error shows its reason", "old settings are stored when the search finds them", "the copy job copies old settings and reports an error", "the old settings search reports the folders". Not tested: the button in the window.

### [ ] Task 6: missing versions

Rust: `missing_version` in `src/proton.rs`, and both places in `src/ui.rs` that call it.
Already there: `missing_version` in `src/core/changes.blood`. **It has no test and nothing calls it.**

1. Copy the test `a_missing_pinned_version_can_be_installed`. It must also refuse `GE-Proton9`, `GE-Proton9-20/../..` and `GE-Proton-1`.
2. Compare the function with Rust line by line. In Blood `url` is empty: check that an install of this entry really gets an address to download from.
3. Connect it to the game list and the game dialog, as in Rust.

Done when: the test passes, and a game that needs a missing version offers to install it.

Test note (2026-12-29): blood test passed=160 failed=0. blood check ok. blood lint warning=0. blood build ok. compare.sh different=0. New tests: "a missing pinned version can be installed", "clicking install for a missing version queues one install", "a game with a missing version draws its install button". Not tested: installing a missing version from the internet, the buttons in the window.

### [ ] Task 7: tests for the user's own catalog

Rust: `src/catalog.rs`. Already there: `src/core/catalog.blood`, used by `jobs.blood` and `cli.blood`. **It has no tests.**

1. Make `src/core/catalog_tests.blood` with the 4 Rust tests: `reads_a_catalog_and_gives_the_token_to_github_only`, `a_faulty_catalog_is_refused_with_a_reason`, `a_source_takes_the_place_of_a_built_in_one_and_keeps_the_rest`, `a_file_adds_tools_until_it_is_cleared`.
2. The first one protects a secret: the token must go to GitHub and to no other server.
3. Add a catalog file to `compare.sh` and run `tools` and `search` with it.

Done when: the 4 tests pass, the window and the command line both show the tools of a catalog file, and a damaged file gives a message, not a crash.

### [ ] Task 8: system checks

Rust: `src/system.rs`, `check_row` in `src/ui/health.rs`, and `best_build` in `src/ui.rs` and `src/ui/editor.rs`.
Already there: `src/core/system.blood` with tests. **Nothing calls it.**

1. Copy the last Rust test: `every_option_named_here_is_in_the_catalog`.
2. Add a job that reads the system once, and keep the answer in `State`.
3. Show the list of checks on the System page. Use `best_build` where Rust uses it.

Done when: the System page shows the same checks as Rust, with the text on how to fix a problem.

### [ ] Task 9: problem status of games

Do tasks 6 and 8 first. Rust: `src/status.rs`.
Already there: `src/core/status.blood`. **It has no tests, nothing calls it, and it is wrong:**

- `is_gone` gives the opposite answer: it says a system tool is gone, and a tool that is really missing is not. Copy the Rust function. For launchers other than Steam it uses `missing_version`.
- `fit` does not look at the computer. Use the real check of `core/system.blood`.
- It has its own `Launcher`, `Check` and `Fit`. Use those of `core/models.blood` and `core/system.blood`.
- Compare the rest of `problems` with Rust: unknown options, other graphics card, and the Vulkan check.

Done when: every line of the Rust test `finds_what_is_missing_and_what_conflicts` passes in Blood, and games show the warnings.

### [ ] Task 10: log

Rust: `src/log.rs`. Already there: `src/core/log.blood` with a test. **Nothing calls `note`.**

Call it at the same places as Rust: `grep -rn "log::note" ../src`.

Done when: a test shows that a failed job adds a line to the log.

### [x] Task 11: see the window

Test note (2026-12-29): the window opens and works. Blood and Rust were compared at 910x490 with equal test home folders (one Steam game, one installed version). Both draw a page in about 0.3 seconds, also with 355 versions in the list. The differences are in tasks 11a to 11c and in part 8.
Not compared: Rust's Welcome page, the "Add folder" dialog and the information button, installing and removing a version, backups, other launchers, other languages and themes.

The window needs wgpu-native v29 in `/usr/local`. It is installed on this computer. If the window does not open and the message says `built without the wgpu-native v29 renderer`, the user must run this, because it needs `sudo`:

```sh
cd /home/pranav/.local/opt/wgpu-29
sudo install -Dm644 -t /usr/local/include/webgpu include/webgpu/webgpu.h include/webgpu/wgpu.h
sudo install -Dm755 -t /usr/local/lib lib/libwgpu_native.so
```

Then run `blood build` again. To undo it: `sudo rm -r /usr/local/include/webgpu /usr/local/lib/libwgpu_native.so`

Do not try `C_INCLUDE_PATH`, `CPATH` or a `BLOOD_CC` wrapper instead. Blood 0.0.25 ignores or refuses them (<https://github.com/anomalyco/blood/issues/5959>).

**How to compare the windows.** Use test home folders, never the real one: a click can change Steam's files. Make two equal folders, `/tmp/home-rust` and `/tmp/home-blood`, and start one app in each:

```sh
env HOME=/tmp/home-rust ../target/debug/proton-manager &
env HOME=/tmp/home-blood ./proton_manager &
```

Rust shows a launcher only if its program is installed (task 4). In the test files, write Steam's `config.vdf` with one value on each line, as Steam does. Rust does not read a `"620" { "name" ... }` block on one line.

### [ ] Task 11a: "Change version" must ask first. **Important**

Now one click on "Change version" changes Steam's `config.vdf` at once, to the next version in the list. With one installed version, the click removes the version from the game. The user cannot choose and is not asked. "Change runner" in the "Edit Game" dialog sends the same message (`SwitchRunner`), so it has the same fault.

Rust opens a list, "Choose a Proton version": "Steam default" and every installed version, with a mark at the version in use. Rust: search for `open_picker` in `src/ui.rs`. Blood: `.SwitchRunner` in `src/state.blood`.

1. "Change version" only opens the list. It sends no job.
2. A click on a line of the list sends the job with that version. The X closes the list and changes nothing.
3. Show "assigned" only after the job is done. Now the message comes first, also when the file was not changed.

Done when: tests show that opening and closing the list sends no job, that a choice sends one job with the chosen version, and that a failed job shows its reason.

### [ ] Task 11b: "Overview" and "Installed" do nothing

The buttons only change their own colour. `s.place` is set in `src/state.blood`, but only the side bar in `src/ui.blood` reads it. With "Installed", the list still shows all 355 versions.

1. "Installed" opens the version list with installed versions only. The number of them is next to the button.
2. "Overview" opens the version list. See in `src/ui.rs` which versions Rust shows: in the test it was only the newest one, with "Show advanced" off.
3. Both must also work from the System and Settings pages. Now the page stays the same.
4. The "All" tab shows only games, the same as the "games" tab. Rust has no such tab. Remove it.

Done when: tests show the right page and the right versions for each button.

### [ ] Task 11c: small faults that are easy to see

All in `src/ui.blood`:

1. The footer text is cut in half. `draw_footer` uses `footer_style` for the row and also for the text, so its padding counts twice. Give the text a style without padding.
2. The column titles are not above their columns in the games and versions lists. The title row and each title both use `header_cell_style`, and the lists have padding that the titles do not have.
3. In the versions list, "Source", "Size" and "Status" are at another place in rows with other buttons. Give the buttons one fixed width, as the title row does (190).
4. At 910 wide, the tabs and buttons at the top are cut: "Comp...", "Add Cu...", "Downl...". Rust fits, because System and Settings are in the side bar.
5. A game without its own version shows "Using the default runner." Rust shows "Steam default", or "Launcher default" for other launchers.
6. The "games" tab starts with a small letter.

Done when: a picture of each page at 910x490 shows none of these.

## 7. Tasks: features

Do each one with these same steps:

1. Read the Rust file and its tests (search for `#[test]`).
2. Write the Blood core file. Copy one function at a time and run `blood check` after each.
3. Copy the tests to `src/core/NAME_tests.blood` (part 5).
4. Find where Rust uses it: `grep -rn "NAME::" ../src`.
5. Connect the button with the table in part 3.
6. Do the checklist in part 5 and write the test note.

Done when, for each: every Rust test of that file has a Blood test that passes, the button does the real work, and an error shows its reason.

### [ ] Task 12: launch options editor

- Rust: `src/options.rs`
- Functions: `is_known`, `parts`, `with_custom`, `compose`, `override_dll`, `variable`, `set_variable`, `has`, `toggle`, `preview`
- What it does: The core is done in `src/core/options.blood`. Only the window part is missing. See `src/ui/editor.rs`: switches, text field, preview, save. Send `.EditGame` to save.

### [ ] Task 13: undo

- Rust: `src/history.rs`
- Functions: `key`, `snapshots`, `apply`, `now`
- What it does: The core is done in `src/core/history.blood`. Show the list of old changes with an undo button. Search `history::` in `src/ui.rs`.

### [ ] Task 14: profiles

- Rust: `src/profiles.rs`
- Functions: `list`, `edit`, `export`, `import`
- Blood: new file `src/core/profiles.blood`
- What it does: Save, use and delete a set of launch options.

### [ ] Task 15: run a program

- Rust: `src/runner.rs`
- Functions: `drive`, `command`
- Blood: new file `src/core/runner.blood`
- What it does: Starts a Windows program in the prefix of a game. Search `run_program` in `src/ui/editor.rs`.

### [ ] Task 16: help and report

- Rust: `src/help.rs`
- Functions: `log`, `read_log`, `report`, `protondb_report`, `working`, `remember`
- Blood: new file `src/core/help.blood`
- What it does: Do task 10 first. The report must hide private details. Copy those tests first.

### [ ] Task 17: compatibility badges

- Rust: `src/compat.rs`
- Functions: `read_anti_cheat`, `write`, `now`, `saved_ratings`, `save_ratings`, `unrated`, `rate`, `rating_name`
- Blood: new file `src/core/compat.blood`
- What it does: Shows ratings on games and keeps them in a file.

### [ ] Task 18: community reports

- Rust: `src/community.rs`
- Functions: `saved`, `fetch`
- Blood: new file `src/core/community.blood`
- What it does: Shows the same reports for a game. Uses the internet.

### [ ] Task 19: OptiScaler

- Rust: `src/optiscaler.rs`
- Functions: `latest`, `download`, `copy`, `receipt`, `free_proxy`, `install`, `remove`, `programs`, `is_program`
- Blood: new file `src/core/optiscaler.blood`
- What it does: Install and remove. It must never overwrite or delete files of the game.

### [ ] Task 20: LSFG

- Rust: `src/lsfg.rs`
- Functions: `choice`, `choose`, `config_path`, `is_installed`, `load`, `name_for`, `store`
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

For each: read the Rust drawing code, change `ui.blood`, run `blood check`, then compare with the running Rust app (task 11). Copy sizes, colours and words exactly.

Seen on 2026-12-29. Rust has these and Blood does not:

- Icons, another font, and round buttons (task 24).
- Side bar: icons, "Steam Games", "Show advanced", "System", "Settings" and "Hide side panel". The title shows the name of the page. The footer shows "1 available · 1 installed · 1 updates available" (task 25).
- Versions: source and size under the name, "Incomplete" mark, "Reinstall", keep and archive buttons, "Update all", information button (task 26).
- Games: "Ready" mark, boxes to choose many games, sorting, and the filters "All", "Custom version", "Launch options" and "Missing build" (task 27).
- Game editor: "Open in Steam", "ProtonDB", "Open folder", "Open prefix", and pages for launch options, screen, OptiScaler, frame generation, profiles, community and "Game won't start?" (task 28).
- System page: the list of checks (tasks 8 and 30). Blood shows only errors.
- Settings page: Blood shows 3 lines that cannot be changed (task 31).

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

## 10. Last step: one-to-one test with Rust

Do this when all tasks above are ticked. Use a **test home folder**, never the real one.

1. [ ] `blood test`, `blood check`, `blood lint` and `blood build` give the good result.
2. [ ] Every Rust test has a Blood test. List the Rust tests with `grep -rn -A3 "#\[test\]" ../src ../core/src`. Write down each one without a Blood test, and why.
3. [ ] `./compare.sh` shows `different=0`.
4. [ ] Commands that use the internet are the same too. Run each in both apps, each with its own copy of the test home folder: `list proton-ge`, `outdated`, `install proton-ge`, `install proton-ge VERSION`, `update`. Compare the text, the exit code and the installed files.
5. [ ] Do each line of this table in both windows. Write `same`, or what is different.

| Do this in both apps | Result |
|---|---|
| Install a version, and cancel another download | |
| Use the version for a game | |
| Change the launch options, then undo | |
| Back up, reset and restore a prefix | |
| Delete the backup | |
| Find unused files and remove one | |
| Uninstall a version that a game uses | |
| Search, filter and sort | |
| Change the theme, the language and one more setting, then start again | |
| Use every keyboard shortcut | |
| Turn the internet off and refresh | |
| Damage `settings.json`, then start | |
| Start with a home folder without launchers | |

6. [ ] Every difference is fixed, or the user said it may stay (part 9).

## 11. The end

1. [ ] `README.md`, `AGENTS.md` and `.github/workflows/` talk about Blood, not Rust. Now `README.md` still says Rust, and the workflows still run `cargo`.
2. [ ] Ask the user before you delete the Rust code. `compare.sh` needs it, so remove both together.

## 12. Text to give to the AI

Copy this. Start a new chat for each task.

```text
Open /home/pranav/proton-manager/gaps.md.
Read parts 1 to 5. Then do only the first task with an empty box that is not BLOCKED.
Read the Rust code that the task names before you write Blood code.
Run "blood check" after every file you change and fix all errors.
When you finish, do the checklist in part 5 and show me the last lines of each command.
Write the test note under the task. Tick the box only if everything under "Done when" is true. Then stop.
Do not commit. Do not install anything. Do not delete Rust code.
```

If the AI stops in the middle, say: `Continue the same task. Run "blood check" first and fix the first error.`
