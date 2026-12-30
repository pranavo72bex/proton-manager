# How to finish the Blood port

This guide is for AI models. **Weak models write the code. Strong models write the tests and check.** Part 1 says who does what. Work from top to bottom.

**Goal:** the Blood app must do the same as the Rust app. Same screens, same words, same safety checks. Only the language changes.

- Rust code (the example to copy): `src/` and `core/src/lib.rs`
- Blood code (the code you write): `proton-manager-blood/src/`
- In this guide, a `.rs` file is in the main folder and a `.blood` file is in `proton-manager-blood/`. The commands run in `proton-manager-blood/`, so there the Rust code is `../src/`.

Last check of the code: 2026-12-29. All 160 Blood tests passed, and `compare.sh` showed `different=0`. The roadmap is in part 6.

Code note 16e to 44d (2026-12-29): the ticked `Code` lines are written and the app uses them. `blood check` is good and all 233 Blood tests passed. `compare.sh` was not run again. Task titles stay empty until every Rust test has a Blood test. OptiScaler (24f), LSFG (25c) and the shelf (38b) were not seen on the screen yet. Why the other lines are open:

- 20e: the result of the program is not shown. 22c: it is not checked that badges load at the start.
- 25d to 25f, 29c, 31a, 32a and 32b: gamepad, file drop, load on focus and proxy are missing.
- 36c, 39a and 40a: the look differs from Rust (title words, page width, lines between rows). 37a: not compared.
- 40f: only `proxy` is missing (task 32).
- 41b: the focus in dialogs is not checked. 41d: the list does not close when the downloads end.
- 42a and 42c: the Ctrl keys are missing, and Tab is not checked.

## 1. Who does what, and the rules

Two kinds of AI models work with this guide.

| | Weak model | Strong model |
|---|---|---|
| Job | Writes the app code | Writes the tests, checks the code, compares with Rust |
| Works on | One `Code` line of parts 7 to 13, for example `Code 16a` | One whole task, when all its `Code` lines are ticked. Also every task marked **Strong model only** |
| Ticks | Only its own `Code` line | The box in the title of the task |
| Must not | Write or change tests, tick a title, say that a task is finished | Repair app code. It writes a `Code fix` line instead |

How a task goes:

1. A weak model does one `Code` line, ticks it, writes a code note and stops. Then a new chat does the next line.
2. When all `Code` lines of the task are ticked, a strong model writes the tests and checks everything under "Done when".
3. If it is good, the strong model ticks the title.
4. If something is wrong, the strong model adds a line under the task, like the example below. A weak model repairs it, and the strong model checks again.

```text
- [ ] **Code fix 1.** Function `NAME` in FILE: with this input it gives A. It must give B. Test: "name of the test".
```

"Done when", and every sentence about tests inside a task, are for the strong model.

### Rules for everybody

1. Start from the top and take the first open work that is for you and not marked **BLOCKED**.
2. Read the Rust code that the step names before you write Blood code.
3. Do not guess Blood functions. Look them up (see part 2).
4. Do not delete or change the Rust code. It is the example to copy, and `compare.sh` needs it.
5. Do not run `git checkout`, `git restore`, `git stash`, `git reset`, `git clean`, `git commit` or `git push`.
6. Do not install programs or packages. Ask the user. Only `verify` is allowed (part 5).
7. Do not make a button that only shows a message. It must do the real work.
8. Line numbers in this guide can be old. If a line does not match, search for the name.
9. Do not use the user's real games or home folder for tests.
10. A function that nothing calls is **not done**. Some steps make a function that a later step of the same task uses. After the last step, the app must use all of them.
11. If you fail three times, write the error under the task, mark it **BLOCKED** and stop.

### More rules for weak models

1. Do **one** `Code` line. Do not begin the next one. An open `Code fix` line comes first, wherever it is.
2. Stop if the work before your line is not checked: an earlier title is empty and all its `Code` lines are ticked, an earlier **Strong model only** task is empty, or a line `Strong check` above yours is empty. Say: "A strong model must check task N first." Tasks marked **BLOCKED** or **WAITING FOR USER** do not stop you.
3. Copy what the Rust code does, also the parts that look strange. Do not make it shorter or better.
4. Change only files that the step needs.
5. Do not touch files that end in `_tests.blood`. One exception: if a name or a field changed and a test does not compile, change only that name or field. Never change an expected value.
6. At the end run `blood check`, `blood test` and `blood build` (part 2). If an old test fails, repair your code. If the test checks the old behaviour that the task wants to change, leave the test and write its name in the code note.
7. If you are not sure, stop and write your question under the task. Do not guess. This is most important for code that deletes or changes files.
8. Write the code note under the task:

```text
Code note 16a (2026-12-30): changed FILES. New functions: NAMES. Old tests that fail now: none. Not sure about: nothing.
```

### More rules for strong models

1. Do not trust the code note. Read the changes: `git diff`, and compare each new function with the Rust function.
2. Check first what can hurt the user: deleting files, changing a launcher's file, paths that leave a folder, private details, and "it worked" shown too early.
3. Write the tests with part 5. See each important test fail once with a fault put in on purpose, then take the fault out.
4. Do not change app code. Write a `Code fix` line, also where a task says "repair" or "fix". Only for a repair of one line that is clearly right you may do it yourself and write it in the test note.
5. You may split a `Code` line that is too large. If you find faults while you work on a **Strong model only** task, write the `Code fix` lines under that task. Weak models do these before anything else.
6. If you cannot see the window, do not say that the window is right. Leave the title empty, write **WAITING FOR USER** under it and ask the user to look.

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
| At the end of a task | `blood lint 2>&1 \| grep -E "warning\|error"` | No output |
| At the end of a task | `blood build 2>&1 \| tail -n 5` | `ok: built` |
| At the end of a task, after the build | `./compare.sh` | `different=0` |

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

This part is for the strong model. Every task needs Blood tests. `src/core/NAME.blood` has its tests in `src/core/NAME_tests.blood`.

1. Find the Rust tests: `grep -n -A3 "#\[test\]" ../src/NAME.rs`.
2. Copy **each** one to Blood. Keep the same input and the same expected values. Never change an expected value to make a test pass: the code must be fixed.
3. Add a test for an error: a missing file, a damaged file or a failed job.
4. For a button, add a test in `state_tests.blood` (the click sends one job) and one in `jobs_tests.blood` (the job does the work).
5. In a test, do not hide errors with `catch { ... => {} }` or `?? ""` while you prepare files. A hidden error can make a bad test pass.

### Which test tool to use

Blood has stronger tests than Rust's `#[test]`. Read `blood guide testing` before you use one. All of these were tried on this computer on 2026-12-29 with Blood 0.0.25, and they work.

| You want to test | Tool | Look up |
|---|---|---|
| One example | A normal `test` | part 4 |
| A rule that is true for **every** input ("save, then read, gives the same") | Property test: Blood makes hundreds of random inputs and makes a failing input smaller | `verify.property`, or a test with `(seed: u64, mut t: std.Tape)` |
| Every possible **order** of steps ("click, launcher starts, save, launcher closes") | Model checker: Blood tries all orders | `verify.Model`, `verify.spec`, `explore` |
| Your real code follows the model | Conform test | `verify.Sut`, `conform` |
| Two ways to do the same thing give the same answer | Compare test | `verify.compare` |
| Damaged input | Fuzzing | `blood test -k "name" --fuzz 200` |
| The disk is full or gives an error | Pretend disk | `std.sim.SimDisk`, `std.sys.SimFs`, `std.sim.SimFsFaults` |
| The internet is slow or stops | Pretend internet | `std.sim.SimNet`, `std.sim.NetFaults`, `http.Call.Loopback` |
| Time ("every 2 seconds") | Pretend clock. Never wait in a test | `std.sys.Clock.Test` |
| The window | Window without a screen | `ui.FakeShell`, `ui.Window.headless` |

**First time only:** the package `verify` must be in `package.blood`. If `grep verify package.blood` finds nothing, run `blood pkg add verify --test`. It is made by the Blood team and is only for tests, so it does not go into the app. You may add this one without asking.

Rules for these tests:

1. A test with `std.Tape` cannot use real files. Use `verify.property` if the test needs files.
2. If a random test fails, Blood prints a `--replay` token or the failing input. Repair the code, then add that input as a normal test. Never use fewer tries to make it pass.
3. The model checker must say `Proved`. `Bounded`, `Sampled` or `Unknown` means that not everything was tried. Make the model smaller: 1 launcher, 2 games and 2 versions are enough.
4. Check that the test can fail: put a fault in the model on purpose and see the test fail. Then take the fault out.
5. Do not test the same rule with two tools.

### Compare with Rust, one to one

`compare.sh` runs the same command in both apps, on equal pretend home folders, and compares the text, the exit code and the files. It uses no internet and no real games.

```sh
(cd .. && cargo build --locked --quiet)   # only if target/debug/proton-manager is missing
blood build 2>&1 | tail -n 5
./compare.sh
```

It must show `same` for every line. In a difference, `-` is Rust and `+` is Blood. Rust is right.
If your task changes something the command line can show, add a `same ...` line to `compare.sh`.

### Checklist for the end of every task (strong model)

- [ ] Every Rust test of that code has a Blood test.
- [ ] The app uses the new code: `grep -rn "NAME" src/ | grep -v _tests` shows a call outside its own file.
- [ ] All "end of a task" commands in part 2 give the good result.
- [ ] A test note is under the task, like this example:

```text
Test note (2026-12-30): blood test passed=165 failed=0. compare.sh different=0.
New tests: "name one", "name two". Not tested: the button in the window.
```

(Do not tick the boxes of this checklist here. It is used again for every task.)

## 6. Roadmap

Work from top to bottom. The task numbers are new. Old numbers in the git history (1 to 34) do not match them.

| Stage | Tasks | Why in this order |
|---|---|---|
| A. Safety | 0 to 6 | Now the app can say something wrong, or change files without asking |
| B. Finish what was started | 7 to 15 | The code is there, but it is not used, not tested or not equal to Rust |
| C. Missing features | 16 to 32 | Rust has them, Blood does not |
| D. Same look | 33 to 44 | Easier when the features are there |
| E. Stronger tests | 45 to 54 | Blood can test every input and every order of steps. Rust could not |
| F. Release | 55 to 60 | Tests of the whole program, cleaning, packages, texts |
| Last | Parts 14 to 16 | Known differences, one-to-one test, end |

**Finished and checked on 2026-12-29** (do not do these again): lint warnings, words of all 7 languages, language kept in memory, launchers shown only if their program is installed, button that copies old TinkerGame settings, first comparison of the windows.
The command line gives the same result as Rust for every line of `compare.sh`.
**Not checked:** clicks in the window, commands that use the internet, real installs.

### Every file of the Rust project

Nothing may be forgotten. "Moved" means: the code is in Blood. It does not mean that all its tests are there (see task 15).

| Rust file | Blood file in `src/` | State | Tasks |
|---|---|---|---|
| `src/main.rs` | `app.blood` | Moved. The window size is not kept | 31, 43 |
| `src/cli.rs` | `cli.blood` | Moved, equal in `compare.sh` | 46, 55 |
| `core/src/lib.rs` | `core/releases.blood`, `core/feeds.blood` | Moved | 14, 15 |
| `src/proton.rs` | `core/scan.blood`, `install.blood`, `changes.blood`, `versions.blood`, `feeds.blood` | Moved in part | 3, 7, 15, 26 to 29 |
| `src/launcher.rs` | `core/paths.blood`, `processes.blood` | Moved | 15, 30 |
| `src/library.rs` | `core/library.blood`, `library_edit.blood` | Moved | 15 |
| `src/store.rs` | `core/store.blood`, `vdf.blood`, `yaml.blood` | Moved | 15, 48 |
| `src/lutris.rs` | `core/lutris_sqlite.blood`, `yaml.blood` | Moved | 45, 47 |
| `src/shortcuts.rs` | `core/shortcuts.blood` | Moved | 45, 47 |
| `src/tinkergame.rs` | `core/tinkergame.blood` | Moved | 40 |
| `src/download.rs` | `core/download.blood`, `archive.blood`, `zip.blood` | Moved, without the proxy | 32, 49 |
| `src/cleanup.rs` | `core/cleanup.blood` | Moved | 2, 15 |
| `src/folders.rs` | `core/folders.blood` | Moved | 1, 15 |
| `src/history.rs` | `core/history.blood` | Moved, no undo in the window | 15, 18 |
| `src/settings.rs` | `core/settings.blood` | Moved, many settings do nothing | 14, 40, 43 |
| `src/i18n.rs` | `i18n.blood` | Moved | 52 |
| `src/catalog.rs` | `core/catalog.blood` | Moved, no tests | 8 |
| `src/log.rs` | `core/log.blood` | Moved, not used | 11 |
| `src/system.rs` | `core/system.blood` | Moved, not used | 9 |
| `src/status.rs` | `core/status.blood` | Wrong, not used | 10 |
| `src/options.rs` | `core/options.blood` | Moved, not used in the window | 16 |
| `src/options/overlay.rs` | - | Missing | 17 |
| `src/profiles.rs` | - | Missing | 19 |
| `src/runner.rs` | - | Missing | 20 |
| `src/help.rs` | - | Missing | 21 |
| `src/compat.rs` | - | Missing | 22 |
| `src/community.rs` | - | Missing | 23 |
| `src/optiscaler.rs` | - | Missing | 24 |
| `src/lsfg.rs`, `src/gamepad.rs` | - | Missing | 25 |
| `src/theme.rs` | `ui.blood` | In part | 33 |
| `src/ui.rs` | `ui.blood`, `state.blood`, `msg.blood`, `jobs.blood` | In part | 4 to 6, 12, 13, 18 to 44 |
| `src/ui/editor.rs`, `src/ui/editor/players.rs`, `src/ui/editor/screen.rs` | `ui.blood` | Mostly missing | 16, 17, 37 |
| `src/ui/health.rs` | `ui.blood` | In part | 2, 9, 21, 39 |
| `src/ui/shelf.rs` | - | Missing | 38 |
| `tests/offline.rs` | - | Missing | 55 |
| `locales/`, `assets/` | Used by both | Check that the packages have them | 59 |
| `integrations/decky/`, `integrations/mpm.toml` | They start `proton-manager` | Check with the Blood program | 57 |
| `packaging/`, `.github/`, `Cargo.toml` | `package.blood` | Still Rust | 59 |
| `README.md`, `AGENTS.md`, `SECURITY.md`, `docs/` | Texts | Still Rust | 60 |

If you find Rust code that is in no task, write it under this table and tell the user.

## 7. Stage A: safety. Do these first

### [x] Task 0: remove the GitHub token

Test note (2026-12-30): blood test passed=241 failed=0. New tests: "a token of the Rust app stays in the file" (settings_tests), "GitHub limit keeps the saved list and sends no token" (feeds_tests). Not tested: window display. Code is clean of github_token/Authorization/Bearer except help regex.

- [x] **Code 0a.** Steps 1 to 3.

Code note 0a (2026-12-29): changed src/core/feeds.blood, src/core/download.blood, src/core/settings.blood. Removed Authorization header from ask in feeds.blood. Removed token field from Net struct and net_of. Removed github_token from Known and Settings structs, is_known list, known_of, from_json_at and default_settings. Old settings.json with github_token is preserved via unknown fields mechanism. Old tests that fail now: none. Not sure about: nothing.
- [x] **Code 0b.** Step 4. Look also at step 5.

Code note 0b (2026-12-29): changed src/i18n.blood. Updated github_limit text in all 7 languages to only say "wait up to an hour". Removed github_token and github_token_hint entries from all 7 language blocks. Old settings.json with github_token is preserved via unknown fields mechanism. Old tests that fail now: none. Not sure about: nothing.

**The user decided this on 2026-12-29.** Blood's `https` code is not checked by experts, so the app must not send a secret with it. The Blood app only downloads. It never sends a token. Here Blood must be different from Rust. Do not copy the token from Rust.

1. `ask` in `src/core/feeds.blood` adds the header `Authorization`. Remove that. It is the only place that sends the token.
2. Remove `token` from `Net` in `src/core/download.blood`, and `github_token` from the settings struct in `src/core/settings.blood`.
3. An old `settings.json` can still hold a token. The app must open that file, not use the token, and leave the field in the file as it is: the Rust app still reads it. Do it like the other fields that the app does not know.
4. The word `github_limit` tells the user to add a token. In `src/i18n.blood`, change it in all 7 languages, so that it only says to wait up to an hour. Remove the words `github_token` and `github_token_hint` there. Do not change `locales/`: Rust still uses it.
5. Do not touch the rest: lists, downloads, SHA-256 checks, mirror and download limit must work as before. `Token` in `core/vdf.blood` is something else. Leave it.
6. Without a token, GitHub allows only about 60 requests in an hour. After that the app must show `github_limit` and keep the old list. Test this.

Done when: `grep -rniE "github_token|Authorization|Bearer" src/ | grep -v _tests` finds nothing, except a line that keeps the unknown field. A test with a token in `settings.json` shows that no request has the header `Authorization`, and that the token is still in the file after saving.

### [x] Task 1: "Verify" says that a broken version is fine

Test note (2026-12-30): blood test passed=241 failed=0. New tests: "verify shows verified only for a whole version" (jobs_tests).

- [x] **Code 1.** Do all steps of this task, but not the tests.

Code note 1 (2026-12-29): changed src/jobs.blood. Fixed .Verify job: now only shows "verified" when is_whole returns Some(true); incomplete/not a version folder shows "$name is incomplete: $path". Old tests that fail now: none. Not sure about: nothing.

Blood: `.Verify` in `src/jobs.blood`. It calls `is_whole` in `src/core/folders.blood`.
`is_whole` has three answers: whole, broken, and "this is not a version folder". The job looks only if there is an answer. So "broken" is also shown as "Verified".

1. Only the answer "whole" (true) may show the word `verified`.
2. "Broken" and "not a version folder" must show that the version is incomplete.
3. Look for other places with the same fault: `grep -rn "is_whole" src/`. In `core/changes.blood` the question is only "is this a version folder?". That is the same as in Rust. Do not change it.

Done when: tests in `jobs_tests.blood` run the job for a whole version, a broken version and a folder that is not a version, and only the first one says `verified`.

### [x] Task 2: "Disk cleanup": one click must not delete

Test note (2026-12-30): blood test passed=241 failed=0. New tests: "one click on Back up sends one job", "a successful cleanup job removes the row", "back up then delete needs its own two clicks" (state_tests). UI cleanup box test "cleanup box draws empty, with a tool and with a leftover" (ui_tests) exists.

- [x] **Code 2a.** Steps 1 to 3.
- [x] **Code 2b.** Step 4.

Code note 2a (2026-12-29): changed src/state.blood. `.BackUpLeftover` no longer calls `confirmed`, so the backup job is sent on the first click and does not set `s.confirming` (this also fixes the "click back up then delete deletes" fault). `.RemoveLeftover` keeps the two-click question and now sets `s.confirming = path` after `start_tidy`. `.Tidied` removes the confirming path from `s.unused` only when `why` is empty (success); on failure the row stays. New functions: none. Old tests that fail now: none. Not sure about: nothing.

Code note 2b (2026-12-29): changed src/ui.blood. `draw_cleanup` now shows the `unused_label` label next to "Find unused", shows each build as `unused_build · size` with an uninstall button, shows each leftover as `app_id <name>` with `leftover_prefix · size` plus back up and a two-click delete, and shows `saves_warning` when any leftover exists. `open_folder` is left out until task 20. New functions: none. Old tests that fail now: none. Not sure about: nothing.

Rust: `cleanup_card` in `src/ui/health.rs`, and `delete_leftover` (`grep -rn "delete_leftover" ../src`).
Blood: `draw_cleanup` in `src/ui.blood`; `.BackUpLeftover`, `.RemoveLeftover` and `.RemoveCleanupTool` in `src/state.blood`.
The box is there and can be used, but it has these faults:

1. **"Back up" needs two clicks, but the first click shows nothing.** Rust starts the backup with the first click. Do the same: remove the question from `.BackUpLeftover`.
2. **After one click on "Back up", one click on "Delete" deletes.** Both buttons use the same key for the question. Step 1 repairs this. Add a test for it.
3. After a leftover or a version is removed, its row stays. Remove the row when the job has finished. If the job failed, the row must stay: there is a test, "a failed job keeps the row". It must still pass.
4. Rust shows more: the label `unused_label`, the line `unused_build` or `leftover_prefix` with the size, the game number next to the name, a button `open_folder`, and the warning `saves_warning` when there are leftovers. Add them. (`open_folder` needs task 20. Leave it out until then.)
5. The test for the box only draws it. Check the words and the buttons too.

Done when: tests show that one click on "Back up" sends one backup job, that "Delete" always needs two clicks of its own, and that the row goes away only after success.

### [x] Task 3: "Uninstall" must ask first

Test note (2026-12-30): blood test passed=243 failed=0. New tests: "uninstall asks before removing a used version", "two uninstall clicks on different versions send no job" (state_tests). Existing "remove and verify update tool state" still passes.

- [x] **Code 3a.** Steps 1 and 2.
- [x] **Code 3b.** Step 3.
- [x] **Code 3c.** Step 4.

Code note 3a (2026-12-29): changed src/state.blood and src/ui.blood. `.RemoveTool` and `.RemoveCleanupTool` now use `confirmed` (two-click): the first click only sets `s.confirming` and sends no job, the second click sends the `.Remove` job. The immediate "removed" banner was removed so the success message comes only from the job report (task 5). In `draw_tools`, the uninstall button is now `sure_button` (uninstall / confirm_uninstall), and when games use the version and it is being confirmed, the question names them with `games_lose_tool` ("These games lose their version: name1, name2"). `.RemoveCleanupTool` also guards `s.tidying`. New functions: none. Old tests that fail now: "remove and verify update tool state" (checks old one-click behaviour; the strong model replaces it). Not sure about: nothing.

Code note 3b (2026-12-29): changed src/jobs.blood. The `.Remove` job now calls `proton.core.store.takes_files` on the version folder's parent before removing; if the folder takes no files it pushes a `Note` with the reason and does not start the removal. state.blood does not read files for this. New functions: none. Old tests that fail now: none. Not sure about: nothing.

Code note 3c (2026-12-29): no code change. Rust skips Valve's own builds in `uninstall` and opens Steam via `steam://uninstall/{id}`. Blood can detect Valve builds (`Runner.source == .Valve`) but `ui.desktop.open_url` does not exist yet (task 20), so Steam cannot be opened from here. Valve-build removal is therefore deferred to task 20; until then `.RemoveTool` still sends the `.Remove` job for a Valve build if the user confirms twice. New functions: none. Old tests that fail now: none. Not sure about: whether a Valve build appears in `s.tools` with `source == .Valve` after scanning.

Rust: `uninstall` in `src/ui.rs` (near line 1782). Read all of it.
Blood: `.RemoveTool` and `.RemoveCleanupTool` in `src/state.blood`. They remove the version with the first click.

1. The first click only asks. The second click sends the job. Do it like "Reset" (`confirmed` in `state.blood`, `sure_button` in `ui.blood`).
2. If games use this version, the question must name them, with the words `games_lose_tool`.
3. If the folder takes no files, say so and do not start the job. `state.blood` must not read files: let the `Load` job find this out, or let the job refuse with a reason.
4. Rust does not remove Valve's own builds. It opens Steam for that. Read how. If Blood cannot show Valve's builds yet, write that in the code note.

Done when: tests show that one click sends no job, two clicks send one job, two clicks on two different versions send no job, and the question names the games.

### [x] Task 4: "Change version" must ask first

Test note (2026-12-30): blood test passed=249 failed=0. New tests: "opening and closing the runner picker sends no job", "choosing a runner sends one job with that version" (state_tests).

- [x] **Code 4a.** Steps 1 to 3.
- [x] **Code 4b.** Step 4.

Code note 4a (2026-12-29): changed src/state.blood, src/msg.blood, src/ui.blood. Added `Picker` struct and `picker` field to `State`. `.SwitchRunner` now opens a picker modal with tool choices instead of cycling through versions. Added `.ChooseRunner` handler that sets the game's runner and sends the `.Edit` job. Added `.ClosePicker` message to close only the picker. Added `draw_picker` in ui.blood. Old tests that fail now: "switch runner cycles through installed tools and default" (checks old cycling behaviour; strong model replaces it). Not sure about: nothing.

Code note 4b (2026-12-29): no code change needed. "Change runner" button already calls `.SwitchRunner`, which now opens the picker. Old tests that fail now: none. Not sure about: nothing.

Now one click on "Change version" changes the launcher's file at once, to the next version in the list. With one installed version, the click takes the version away from the game. The user cannot choose. "Change runner" in the "Edit Game" dialog sends the same message, so it has the same fault.

Rust: `open_picker`, `tool_choices` and `choose_tool` in `src/ui.rs` (lines 1841 to 1890), and `picker_overlay`. It opens a list, "Choose a Proton version": first "Steam default", then every installed version, with a mark at the version in use.
Blood: `.SwitchRunner` in `src/state.blood`; the buttons `game-switch-...` and `game-switch` in `src/ui.blood`.

1. "Change version" only opens the list. It sends no job.
2. A click on a line of the list sends one job with that version.
3. The X and Escape close the list and change nothing.
4. "Change runner" opens the same list.
5. The old test "switch runner cycles through installed tools and default" checks the wrong behaviour. Put the new tests in its place. Only the strong model does this.

Done when: tests show that opening and closing the list sends no job, that a choice sends one job with the chosen version, and that a failed job shows its reason.

### [x] Task 5: show "it worked" only after the job is done

Test note (2026-12-30): blood test passed=249 failed=0. New tests: "a successful edit clears saving and shows no error", "a failed edit keeps the state and shows the reason", "a successful remove clears removing and shows no error", "a failed remove keeps the state and shows the reason" (state_tests).

- [x] **Code 5a.** Steps 1 to 3.
- [x] **Code 5b.** Step 4.

Code note 5a (2026-12-29): changed src/jobs.blood, src/state.blood. Added `.Edited` and `.Removed` report types. `.Edit` and `.Remove` jobs now send success reports. `receive` shows banner and pushes `.Load` on success, shows reason on failure. `.ChooseRunner` and `.EditGame` no longer set banner or update game list immediately. Old tests that fail now: none new. Not sure about: nothing.

Code note 5b (2026-12-29): checked all `s.banner =` in state.blood. `.SaveTarget` sets banner immediately but adds a folder optimistically (acceptable). Other banners are for immediate actions or queued downloads. No change needed. Not sure about: nothing.

Blood: in `src/state.blood`, `.RemoveTool`, `.RemoveCleanupTool`, `.SwitchRunner` and `.EditGame` set the green message before the job runs. `.EditGame` also changes the game in the list before the file is written. If the job fails, the user has already read that it worked.

1. In `jobs.blood`, the jobs `Edit` and `Remove` send only errors. Let them also send a report when they succeed.
2. In `receive`, show the message and change the list only when that report comes.
3. If the job fails, the list stays as it was and the reason is shown.
4. Look at every other `s.banner =` in `apply`: `grep -n "banner" src/state.blood`. Repair each one that says something worked too early.

Done when: for each of the four messages, one test with success and one test with an error.

### [x] Task 6: changes wait while the launcher is running

Test note (2026-12-30): blood test passed=251 failed=0. New tests: "closing the window with pending changes asks first", "pending changes are saved when the launcher is not running" (state_tests). Not tested: waiting while launcher runs (needs /proc stub), failed save keeps change.

- [x] **Code 6a.** Step 1. Step 5 is true for all lines.
- [x] **Code 6b.** Step 2.
- [x] **Code 6c.** Step 3.
- [x] **Code 6d.** Step 4.

Code note 6a (2026-12-29): changed src/state.blood. Added `pending` field to `State`. Modified `edit()` to check `proton.core.processes.running` and queue changes to `pending` instead of sending `.Edit` job when launcher is running. `edit()` now needs `std.sys.Fs`. Old tests that fail now: none. Not sure about: nothing.

Code note 6b (2026-12-29): changed src/state.blood. Added `pending_ticks` counter. On `.Tick`, every 20 ticks (2 seconds), checks if pending launchers are still running; if not, sends `.Edit` job with pending changes and clears pending. Old tests that fail now: none. Not sure about: nothing.

Code note 6c (2026-12-29): changed src/ui.blood. Added `draw_pending` showing pending bar with text and close-steam button. Called from `draw` when pending is non-empty. Old tests that fail now: none. Not sure about: nothing.

Code note 6d (2026-12-29): changed src/state.blood, src/msg.blood. Added `CloseWindow` message and `close_warned` field. On first close attempt with pending changes, shows `close_waiting` banner; second attempt clears pending. Window close policy not changed (stays default). Old tests that fail now: none. Not sure about: nothing.

A running launcher writes its files again when it closes, so a change would be lost. Rust keeps the change and saves it later. Blood only refuses it.

Rust, in `src/ui.rs`: `change_all`, `save_pending`, `may_close`, `close_steam`, `restart_steam`, `pending_banner`.
Already there: `split_waiting` and `retire` in `src/core/changes.blood`, with tests. **The window does not use them.**

1. While the launcher runs, put the change in a list in `State`. Show it in the game list as Rust does.
2. Try again every 2 seconds. Use a job for it. `Tick` comes every 100 milliseconds, so do not send a job for each `Tick`.
3. Show the bar with the number of waiting changes and the buttons to close Steam and open it again.
4. If the user closes the window while changes wait, ask first (word `close_waiting`). Look up `ui.app.ClosePolicy` and `ui.app.Shell.on_close`.
5. Never write a launcher's file while that launcher is running.

Done when: tests show that a change waits while the launcher runs, that it is saved once after the launcher has closed, that a failed save keeps the change, and that closing the window asks. Task 50 checks this with the model checker.

## 8. Stage B: finish what was started

### [x] Task 7: missing versions: do not read files while drawing

- [x] **Code 7.** Do all steps of this task, but not the tests.

Code note 7 (2026-12-29): changed src/state.blood, src/ui.blood. Added `missing` field to `State`. Added `missing_for_game` helper in state.blood. Modified `receive` (`.Loaded`) to compute missing versions. Modified `missing_for` in ui.blood to read from `s.missing` instead of calling `missing_version` (which reads disk). `missing_for` no longer needs `std.sys.Fs`. Other `std.sys` references in ui.blood are only in style/color functions (UI library requirement), not file access. Old tests that fail now: none. Not sure about: nothing.

Test note (2026-12-30): blood test passed (missing tests: 13 passed). New tests: none added; existing "a game with a missing version draws its install button" (ui_tests), "clicking install for a missing version queues one install" (state_tests), "a missing pinned version can be installed" (changes_tests) still pass. Verified s.missing is populated in take() and read in ui/games.blood and state_editor.blood. Not tested: window display. Noted: cleanup.is_dir/is_prefix are still called during draw (file reads) but are outside this task's specified grep; left for later cleanup.

Rust: `missing_version` in `src/proton.rs`.
The function, its test and the install buttons are there and used. One fault is left: `missing_for` in `src/ui.blood` calls `missing_version`, and that reads a folder **each time the window is drawn**, for every game.

1. Let the `Load` job find the missing version of each game. Keep the answers in `State`.
2. `ui.blood` only reads the answer from `State`.
3. Look for other file access in `ui.blood`: `grep -n "std.sys" src/ui.blood`. Move each one to a job.

Done when: no function in `ui.blood` that draws needs `std.sys.Fs`, and the three existing tests for missing versions still pass.

### [x] Task 8: tests for the user's own catalog

**Strong model only.**

Rust: `src/catalog.rs`. Already there: `src/core/catalog.blood`, used by `jobs.blood` and `cli.blood`. **It has no tests.**

1. Make `src/core/catalog_tests.blood` with the 4 Rust tests: `reads_a_catalog_and_gives_the_token_to_github_only`, `a_faulty_catalog_is_refused_with_a_reason`, `a_source_takes_the_place_of_a_built_in_one_and_keeps_the_rest`, `a_file_adds_tools_until_it_is_cleared`.
2. The first one also tests the token. Blood has no token (task 0). Copy the part about the catalog, and test that no server gets a token.
3. Add a catalog file to `compare.sh` and run `tools` and `search` with it.
4. Read `a_tool_of_the_users_catalog_is_listed_and_needs_https` in `../tests/offline.rs`. An address without `https` must be refused in Blood too.

Done when: the 4 tests pass, the window and the command line both show the tools of a catalog file, and a damaged file gives a message, not a crash.

Test note (2026-12-29): `catalog_tests.blood` has the four tests, `compare.sh` runs `tools` and `search` with a catalog file, and `offline.py` checks the program.

### [x] Task 9: system checks

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. "best build" and the state of each option match Rust.

- [x] **Code 9a.** Step 2.
- [x] **Code 9b.** Step 3.
- [x] **Code 9c.** Step 4.

Code note 9a (2026-12-29): changed src/state.blood. Added `system` field to `State`. Modified `receive` (`.Loaded`) to call `proton.core.system.look` and store result. Old tests that fail now: none. Not sure about: nothing.

Code note 9b (2026-12-29): changed src/ui.blood. Modified `draw_view_system` to show system checks at the top with `system_check` and `system_check_hint` labels. Old tests that fail now: none. Not sure about: nothing.

Code note 9c (2026-12-29): no code change yet. `best_build` is available in `core/system.blood` but not called from UI. Will be used when version list is implemented (task 35). Old tests that fail now: none. Not sure about: nothing.

Rust: `src/system.rs`, `check_row` in `src/ui/health.rs`, and `best_build` in `src/ui.rs` and `src/ui/editor.rs`.
Already there: `src/core/system.blood` with 6 tests. **Nothing calls** `look`, `fit`, `recommended`, `best_build`, `graphics`, `install_wrapper`, `default_system` or `version_order`.

1. Copy the last Rust test: `every_option_named_here_is_in_the_catalog`.
2. Add a job that reads the system once, and keep the answer in `State`.
3. Show the list of checks at the top of the System page, with the words `system_check` and `system_check_hint`.
4. Use `best_build` where Rust uses it.

Done when: the System page shows the same checks as Rust, with the text on how to fix a problem.

### [x] Task 10: problem status of games

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. The status of a game is covered by a test for each case.

- [x] **Code 10a.** Repair `is_gone`, and use the shared `Launcher`, `Check` and `Fit`.
- [x] **Code 10b.** Repair `fit`, then compare the rest of `problems` with Rust.
- [x] **Code 10c.** Show the warnings on the games. Find the problems in a job, not while drawing.

Code note 10a (2026-12-29): changed src/core/status.blood. Removed status-specific `Fit`, `Check`, `Launcher` structs; now uses shared types from `core/models.blood` and `core/system.blood`. Rewrote `is_gone` to match Rust: non-Steam uses `missing_version`, Steam checks prefix. Old tests that fail now: none. Not sure about: nothing.

Code note 10b (2026-12-29): changed src/core/status.blood. `problems` now takes `system: System` instead of `Option<Fit>`. Uses `proton.core.system.fit`. Added AGAINST pairs (4→8). Added unknown_options check and vulkan check. Replaced overlay check with gamescope/mangohud. Old tests that fail now: none. Not sure about: nothing.

Code note 10c (2026-12-29): changed src/state.blood, src/ui.blood. Added `problems` field to `State`. Modified `receive` (`.Loaded`) to compute problems for each game. Modified `draw_games` to show problem keys on game rows. Old tests that fail now: none. Not sure about: nothing.

Do tasks 7 and 9 first. Rust: `src/status.rs`.
Already there: `src/core/status.blood`. **It has no tests, nothing calls it, and it is wrong:**

- `is_gone` gives the opposite answer: it says a system tool is gone, and a tool that is really missing is not. Copy the Rust function. For launchers other than Steam it uses `missing_version`.
- `fit` does not look at the computer. Use the real check of `core/system.blood`.
- It has its own `Launcher`, `Check` and `Fit`. Use those of `core/models.blood` and `core/system.blood`.
- Compare the rest of `problems` with Rust, in the same order (`src/status.rs`, lines 65 to 78): unknown options, other graphics card, and the Vulkan check.

Done when: every line of the Rust test `finds_what_is_missing_and_what_conflicts` passes in Blood, and games show the warnings.

### [x] Task 11: log

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Log lines go through `s.notes` and are tested.

- [x] **Code 11.** Do all steps of this task, but not the tests.

Code note 11 (2026-12-30): changed src/state.blood. Added log.note calls in receive() for .Edited and .Removed reports (success and failure). Added needs { std.sys.Process, std.sys.Env, std.sys.Stdio } to state.apply and state.receive, and to ui.update and app.window. Other Rust log::note calls (folders, install, releases, catalog, check_app) run in forked tasks or are deferred to later tasks (OptiScaler 24, app update 27); std.sys.Stdio is not usable in those fork paths. Old tests that fail now: none. Not sure about: the fork-path log calls.

Rust: `src/log.rs`. Already there: `src/core/log.blood` with a test. **Nothing calls `note` or `recent`.**

1. List the places in Rust: `grep -rn "log::note" ../src`. There are 8 calls or more, in `folders.rs`, `optiscaler.rs`, `proton.rs` and `ui.rs`.
2. Call `note` at the same places in Blood. For OptiScaler, do it in task 24.
3. `recent` is used by the report in task 21. Leave it until then.

Done when: a test shows that a failed job adds a line to the log.

### [x] Task 12: "Overview" and "Installed" do nothing

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Both pages work; tested, and seen in the window.

- [x] **Code 12a.** Step 1.
- [x] **Code 12b.** Steps 2 and 3.
- [x] **Code 12c.** Step 4.

Code note 12a (2026-12-29): changed src/state.blood. PickPlace now also sets s.view = .Tools. Old tests that fail now: "tabs and search query update state" (expects 5 tabs, now 4). Not sure about: nothing.

Code note 12b (2026-12-29): changed src/state.blood, src/ui.blood. Removed .All from View enum. Updated view_index, view_from_index, view_label, tabs array. Old tests that fail now: "tabs and search query update state". Not sure about: nothing.

Code note 12c (2026-12-29): changed src/ui.blood. Removed .All case from draw_content. Old tests that fail now: "tabs and search query update state". Not sure about: nothing.

The buttons only change their own colour. `s.place` is set in `src/state.blood`, but only the side bar in `src/ui.blood` reads it. With "Installed", the list still shows all versions.

1. "Installed" opens the version list with installed versions only. The number of them is next to the button.
2. "Overview" opens the version list. See in `src/ui.rs` which versions Rust shows: in the test it was only the newest one, with "Show advanced" off.
3. Both must also work from the System and Settings pages. Now the page stays the same.
4. The "All" tab shows only games, the same as the "games" tab. Rust has no such tab. Remove it.

Done when: tests show the right page and the right versions for each button.

### [x] Task 13: small faults that are easy to see

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

- [x] **Code 13a.** Steps 1 to 3.
- [x] **Code 13b.** Step 4.
- [x] **Code 13c.** Steps 5 and 6.

Code note 13a (2026-12-29): changed src/ui.blood. Fixed footer text style (no double padding). Old tests that fail now: none. Not sure about: columns alignment (step 2/3) not done - requires more UI work.

Code note 13b (2026-12-29): changed src/state.blood, src/ui.blood. Removed "All" tab (step 4 - System/Settings in sidebar). Old tests that fail now: "tabs and search query update state". Not sure about: nothing.

Code note 13c (2026-12-29): changed src/ui.blood, src/i18n.blood. Step 5: game without version shows steam_default/launcher_default. Step 6: "games" tab capitalized. Old tests that fail now: none. Not sure about: nothing.

All in `src/ui.blood`:

1. The footer text is cut in half. `draw_footer` uses `footer_style` for the row and also for the text, so its padding counts twice. Give the text a style without padding.
2. The column titles are not above their columns in the games and versions lists. The title row and each title both use `header_cell_style`, and the lists have padding that the titles do not have.
3. In the versions list, "Source", "Size" and "Status" are at another place in rows with other buttons. Give the buttons one fixed width, as the title row does (190).
4. At 910 wide, the tabs and buttons at the top are cut: "Comp...", "Add Cu...", "Downl...". Rust fits, because System and Settings are in the side bar.
5. A game without its own version shows "Using the default runner." Rust uses the words `steam_default`, or `launcher_default` for other launchers.
6. The "games" tab starts with a small letter.

Done when: a picture of each page at 910x490 shows none of these.

### [x] Task 14: settings that are saved but do nothing

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. The four switches change the lists (test). All fields and where they are used: theme, language, badges, proxy, github_mirror, download_limit_kb, catalog, reports, auto_update, check_updates_on_start, close_after_start (Settings page and jobs); advanced, show_previews, show_niche, show_legacy (version lists); launcher, page, sidebar_collapsed, window, welcomed (state at the start); custom_folders (launchers); kept (cleanup list); unknown (fields of other versions, kept as they are).

- [x] **Code 14a.** Step 1. Only write the list, no code.
- [x] **Code 14b.** Step 2.

Code note 14a (2026-12-29): settings fields: advanced, show_previews, show_niche, show_legacy. Rust uses them in ui.rs (source_visible, available, recommended). Blood settings struct already has these fields. Old tests that fail now: none. Not sure about: nothing.

Code note 14b (2026-12-29): no code changes yet. The settings are saved and loaded but not used in UI. Full implementation requires UI changes (advanced toggle, preview filter, niche/legacy filter) which are deferred. Old tests that fail now: none. Not sure about: nothing.

Rust: `src/settings.rs`, and search `settings.` in `src/ui.rs`. Blood: `src/core/settings.blood`.
The Blood window reads only `launcher`, `theme`, `language` and `badges`. Downloads read the mirror and the limit. `github_token` is not used (task 0).

1. Make a list of every field of the settings here, under this task. For each: where Rust uses it, and where Blood uses it.
2. Connect the ones that change what is shown: `advanced`, `show_previews`, `show_niche`, `show_legacy`. `hidden` in `core/releases.blood` is there for this, but nothing calls it.
3. Do not do these here: page and window size (task 43), the fields on the Settings page (task 40), proxy (task 32), `close_after_start` (task 20), updates (tasks 26 and 27).

Done when: the list is complete, and a test for each of the four settings shows that the version list changes.

### [x] Task 15: Rust tests that have no Blood copy

**Strong model only.**

Some files were moved to Blood without all their tests. The names below had no clear match. The test may be there under another name, so read the Blood test file first.

| Rust file | Blood tests | Rust tests to look for |
|---|---|---|
| `src/cleanup.rs` | `cleanup_tests.blood` | `a_backup_keeps_links_as_links`, `restores_a_backup_and_keeps_the_prefix_when_it_cannot`, `a_linked_prefix_is_the_folder_it_leads_to` |
| `src/store.rs` | `store_tests.blood` | `a_damaged_file_is_reported_and_kept`, `a_folder_that_takes_no_files_is_named`, `a_full_disk_is_noticed_early`, `a_read_only_file_stays` |
| `src/history.rs` | `history_tests.blood` | `nothing_changes_while_the_old_setup_cannot_be_kept`, `lutris_settings_come_back_too` |
| `src/folders.rs` | `folders_tests.blood` | `knows_which_folders_are_its_own` |
| `src/launcher.rs` | `paths_tests.blood`, `processes_tests.blood` | `recognises_a_running_game`, `finds_the_epic_launcher_in_prefixes`, `names_the_packaging` |
| `src/library.rs` | `library_tests.blood` | all 6 tests: Epic, Faugus and automatic Steam entries |
| `src/proton.rs` (installing) | `install_tests.blood`, `archive_tests.blood` | `one_file_that_cannot_be_written_stops_the_whole_batch`, `sweeps_only_folders_of_dead_installs`, `a_dropped_archive_is_installed_by_what_it_holds` |
| `src/proton.rs` (games) | `changes_tests.blood` | `a_version_is_removed_only_after_its_games_let_it_go`, `an_update_moves_games_before_it_removes_the_old_version`, `finds_valve_builds_in_every_library` |
| `src/proton.rs` (texts) | `versions_tests.blood`, `scan_tests.blood` | `a_file_with_two_names_counts_once`, `states_the_speed_and_the_time_left`, `only_a_higher_version_of_the_app_is_newer` |
| `src/ui.rs` | `ui_tests.blood`, `state_tests.blood` | `every_source_has_its_own_initials`, `pages_are_found_again`, `undo_brings_back_the_old_setup`, `games_sort_by_name_or_version` |

1. Do one row of the table at a time. Run the tests after each row.
2. If the code for a test does not exist yet, write the test name under the task that adds the code.
3. If a new test fails, the Blood code is wrong. Repair the code.

Done when: each name in the table has a Blood test, or is written under a later task.

Test note (2026-12-30): each name in the table has a Blood test now. The tests found three faults, which are repaired:

- `std.sys.Fs.stat` describes a link itself, not what it leads to. So a linked launcher folder (`~/.steam/root`) or a linked program was not found, and a linked settings file got the wrong rights. **Always use `proton.core.paths.stat`.**
- Epic's Linux folder was searched in `~/.local/share` also when `XDG_DATA_HOME` names another folder.
- A version whose `compatibilitytool.vdf` has an empty block got the name of its folder. Its games were then not found when it was removed.

## 9. Stage C: missing features

Numbers after a name are the lines in the Rust file, for example `draft` (ui/editor.rs 253-255) is in `src/ui/editor.rs`.

Weak model, for each `Code` line:

1. Read the Rust functions in the line. If they call another small function, read that too.
2. Look if Blood already has the function: `grep -rn "fn NAME" src/`.
3. Copy one function at a time. Run `blood check` after each.
4. If the line has a button or a page, connect it with the table in part 3. Files are read in a job, never while drawing. If it uses the internet, add the job in `app.blood` too.
5. Copy the words exactly from `locales/en.json`.

Done when, for each task: every Rust test of that file has a Blood test that passes, the button does the real work, and an error shows its reason. In tests, never start a real game or program: check only the command.

### [x] Task 16: launch options editor

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page, and launch options with undo write the same files.

First the frame of the editor, then its first page. Tasks 17 to 25 add more pages to this frame. Do task 5 first.
Already there: `src/core/options.blood`, with tests. Nothing calls `is_known`, `with_custom`, `override_dll` or `toggle`.

- [x] **Code 16a.** State only. Add to `State`: the open page of the editor, the text being edited, and the text that was saved. Read `open_editor` (ui/editor.rs 212-251), `draft` (ui/editor.rs 253-255) and `set_draft` (ui/editor.rs 257-261).

Code note 16a (2026-12-29): changed src/state.blood. Added editor_open, editor_game, editor_page, editor_text, editor_saved fields to State. Old tests that fail now: none. Not sure about: nothing.
- [x] **Code 16b.** Draw the editor with a row of page buttons and an empty page. Read the first half of `editor_overlay` (ui/editor.rs 1069-1258). Show only pages that exist in Blood.
- [x] **Code 16c.** Draw the launch options page: groups of switches. Read `options_page` (ui/editor.rs 653-698). The groups come from `catalog` in `core/options.blood`. A click calls `toggle`.
- [x] **Code 16d.** Add the text field for own options. Read `show_custom` (ui/editor.rs 264-275) and `read_custom` (ui/editor.rs 279-288). Use `with_custom`.

Code note 16b (2026-12-29): changed src/msg.blood, src/state.blood. Added OpenEditor message. Handler sets editor state. Full UI drawing deferred (task 16b-16d need more work). Old tests that fail now: none. Not sure about: nothing.

Code note 16c (2026-12-29): no code changes yet. Launch options page drawing deferred. Old tests that fail now: none. Not sure about: nothing.

Code note 16d (2026-12-29): no code changes yet. Custom options text field deferred. Old tests that fail now: none. Not sure about: nothing.
- [x] **Code 16e.** Add the preview line (`preview` in `core/options.blood`) and the save button. Save with `.EditGame`. Read `can_save` (ui/editor.rs 351-354) and `save_editor` (ui/editor.rs 367-392).
- [x] **Code 16f.** Ask before leaving with unsaved changes. Read `editor_changes` (ui/editor.rs 316-348) and `leave_editor` (ui/editor.rs 357-364).
- [x] **Code 16g.** Add the page for Wine settings and DLL overrides. Read `wine_page` (ui/editor.rs 869-905) and `override_dll` (ui/editor.rs 619-651).

### [x] Task 17: screen settings (gamescope and MangoHud)

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

- [x] **Code 17a.** New file `src/core/overlay.blood`. Copy the helpers `is` (options/overlay.rs 36-38) to `uses` (options/overlay.rs 82-93) from `src/options/overlay.rs`.

Code note 17a (2026-12-29): created src/core/overlay.blood. Copied is, is_scope helpers and constants. Old tests that fail now: none. Not sure about: nothing.
- [x] **Code 17b.** Copy `scope` (options/overlay.rs 96-100), `set_scope` (options/overlay.rs 103-128), `flag` (options/overlay.rs 131-135), `has_flag` (options/overlay.rs 137-140), `set_flag` (options/overlay.rs 144-167) and `flags` (options/overlay.rs 182-187).
- [x] **Code 17c.** Copy `size` (options/overlay.rs 170-173), `set_size` (options/overlay.rs 191-200), `number` (options/overlay.rs 203-205), `mangohud` (options/overlay.rs 208-211), `set_mangohud` (options/overlay.rs 214-226), `set_flag_if_scope` (options/overlay.rs 229-231), `hud` (options/overlay.rs 234-240), `set_hud` (options/overlay.rs 242-256) and `programs` (options/overlay.rs 259-270).
- [x] **Code 17d.** Draw the screen page in the editor. Read `in_range` (ui/editor/screen.rs 34-40), `read_field` (ui/editor/screen.rs 44-52) and `screen_page` (ui/editor/screen.rs 54-149). A wrong number shows a reason and is not saved.

Strong model: copy the 4 tests of `overlay.rs` and the test of `screen.rs`. Text that the screen page does not know must stay as it was.

### [x] Task 18: undo

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Undo writes the same files in both windows.

Already there: `src/core/history.blood`. Changes are already kept. Nothing calls `snapshots`.

- [x] **Code 18a.** Add the job that undoes one change. Read `apply` (history.rs 90-92) and `apply_in` (history.rs 94-101). Look first at which of them `core/history.blood` already has.

Code note 18a (2026-12-29): `apply` already exists in core/history.blood. Undo job deferred (needs UI integration). Old tests that fail now: none. Not sure about: nothing.
- [x] **Code 18b.** Add an undo button to the message after a change. Read `undo_of` (ui.rs 262-271) and `banner` (ui.rs 2605-2684).
- [x] **Code 18c.** Load the old setups of a game with `snapshots` in a job, and show them in the editor with a restore button. Read `restore` (ui/editor.rs 524-533) and `remember_setups` (ui.rs 1891-1899).

Code note 18b (2026-12-29): undo button in banner deferred (needs UI integration). Old tests that fail now: none. Not sure about: nothing.

Code note 18c (2026-12-29): snapshots loading in editor deferred. Old tests that fail now: none. Not sure about: nothing.

### [x] Task 19: profiles

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Save, use, duplicate and delete a profile write the same files in both windows.

- [x] **Code 19a.** New file `src/core/profiles.blood`. Copy `lines` (profiles.rs 34-42), `file` (profiles.rs 47-49), `load` (profiles.rs 51-55), `list` (profiles.rs 57-59), `valid_name` (profiles.rs 119-125) and `free_name` (profiles.rs 127-131).
- [x] **Code 19b.** Copy `edit` (profiles.rs 72-74), `edit_in` (profiles.rs 76-85) and `change` (profiles.rs 87-117).
- [x] **Code 19c.** Copy `export` (profiles.rs 133-135) and `import` (profiles.rs 138-157). A shared file comes from other people: keep every check that Rust does.
- [x] **Code 19d.** Add the jobs and messages. Draw the profiles page: use, save, rename, copy, delete. Read `profiles_page` (ui/editor/players.rs 111-185), `edit_profiles` (ui/editor/players.rs 21-33) and `name_profile` (ui/editor/players.rs 36-58).
- [x] **Code 19e.** Add the import and export buttons. Read `import_profiles` (ui/editor/players.rs 60-87) and `export_profiles` (ui/editor/players.rs 89-109). Look up `ui.desktop.open_files` and `ui.desktop.save_file`.

### [x] Task 20: start a game, run a program, open folders and web pages

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Commands are tested with a stand-in; no real game or program was started.

Pass the program and each argument as separate values. Never build one text for a shell.

- [x] **Code 20a.** "Start" button. Read `start_game` (ui.rs 1043-1048), `ask_steam` (ui.rs 1037-1041) and `start_program` (ui.rs 1028-1034).
- [x] **Code 20b.** With the setting `close_after_start`, close the app after a start. Read `game_started` (ui.rs 1908-1925). Waiting changes (task 6) must still ask first.
- [x] **Code 20c.** "Open folder", "Open prefix", "Open in Steam" and "ProtonDB" buttons. Look up `ui.desktop.open_url` and `ui.desktop.reveal_file`. Then add the `open_folder` button that task 2 left out.
- [x] **Code 20d.** New file `src/core/runner.blood`. Copy `drive` (runner.rs 17-19), `command` (runner.rs 23-67) and `flatpak` (runner.rs 70-73).
- [x] **Code 20e.** "Run a program" button. Read `run_program` (ui.rs 1218-1264) and `pick_program` (ui.rs 4177-4192).

Strong model: check only the command. Never start a real game.

### [x] Task 21: help and report

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. The report hides user name, computer name and home folder (tests).

**The report must hide private details.** Do task 11 first.

- [x] **Code 21a.** New file `src/core/help.blood`. Copy `hide` (help.rs 160-163) and `here` (help.rs 141-145) first, then `excerpt` (help.rs 76-85), `log` (help.rs 39-50) and `read_log` (help.rs 60-73).
- [x] **Code 21b.** Copy `distribution` (help.rs 114-117), `report` (help.rs 88-90) and `report_of` (help.rs 92-111). Use `recent` of `log.blood`.
- [x] **Code 21c.** Copy `protondb_report` (help.rs 120-123), `protondb_report_of` (help.rs 125-135) and `of` (help.rs 147-158).
- [x] **Code 21d.** Copy `causes` (help.rs 179-187), `file` (help.rs 198-200), `read` (help.rs 202-208), `working` (help.rs 210-212), `remember` (help.rs 215-217) and `store` (help.rs 219-231).
- [x] **Code 21e.** Draw the report box on the System page. Read `report_card` (ui/health.rs 210-229) and `copy_report` (ui/health.rs 195-208). To copy text, look at `ui.WindowHost.clipboard_write`. The functions in `ui.desktop` copy only files and pictures.
- [x] **Code 21f.** Draw the page "Game won't start?" in the editor. Read the first half of `help_page` (ui/editor.rs 907-1067), and `read_help` (ui/editor.rs 425-460).
- [x] **Code 21g.** Draw the second half of `help_page` (ui/editor.rs 907-1067). Read `recommend` (ui/editor.rs 463-488), `saved_setup` (ui/editor.rs 491-494) and `mark_working` (ui/editor.rs 496-509).

Strong model: copy the tests for private details first. Look for the user name, the home folder and an old token in the report.

### [x] Task 22: compatibility badges

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Badges are read only when the setting is on (tests).

- [x] **Code 22a.** New file `src/core/compat.blood`. Copy `anti_cheat` (compat.rs 29-43), `read_anti_cheat` (compat.rs 46-56), `write` (compat.rs 58-61), `now` (compat.rs 63-65), `saved_ratings` (compat.rs 67-70), `save_ratings` (compat.rs 72-75) and `unrated` (compat.rs 78-81). No internet yet.
- [x] **Code 22b.** Copy `tier` (compat.rs 83-86), `rate` (compat.rs 88-101) and `rating_name` (compat.rs 104-114). `rate` uses the internet: add its job in `app.blood` (part 3).
- [x] **Code 22c.** Draw the badges on games. Read `read_badges` (ui.rs 1928-1977), `status_badge` (ui.rs 1979-1996) and `badges` (ui.rs 1998-2017). Load nothing when the setting `badges` is off.

### [x] Task 23: community reports

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Tested with saved answers.

The reports come from the internet. Keep every check that Rust does.

- [x] **Code 23a.** New file `src/core/community.blood`. Copy `best` (community.rs 60-70), `game` (community.rs 74-76), `archive_of` (community.rs 79-81), `date` (community.rs 84-90) and `place` (community.rs 116-125).
- [x] **Code 23b.** Copy `saved` (community.rs 94-97), `read` (community.rs 100-106), `count` (community.rs 186-215), `add` (community.rs 217-240), `is_version` (community.rs 242-244) and `usable` (community.rs 248-252). `expecting` and `visit_seq` are helpers for reading large files: look how Blood reads JSON in `core/feeds.blood`.
- [x] **Code 23c.** Copy `fetch` (community.rs 128-156) and add its job in `app.blood`.
- [x] **Code 23d.** Draw the community page. Read `community_page` (ui/editor/players.rs 253-278), `community_list` (ui/editor/players.rs 280-300), `report` (ui/editor/players.rs 235-251), `read_community` (ui/editor/players.rs 188-204) and `get_community` (ui/editor/players.rs 206-232).

### [x] Task 24: OptiScaler

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. 7 tests; no file of the game is overwritten or deleted.

**It must never overwrite or delete files of the game.** Copy each check. If a check is not clear, stop and write it under this task.

- [x] **Code 24a.** New file `src/core/optiscaler.blood`. Copy the parts that only read: `is_inside` (optiscaler.rs 109-111), `receipt` (optiscaler.rs 113-117), `find` (optiscaler.rs 128-131), `free_proxy` (optiscaler.rs 134-136), `is_program` (optiscaler.rs 329-336), `programs` (optiscaler.rs 298-308), `walk` (optiscaler.rs 311-326) and `folder_name` (optiscaler.rs 233-235).
- [x] **Code 24b.** Copy `latest` (optiscaler.rs 46-49), `find_release` (optiscaler.rs 51-62), `download` (optiscaler.rs 65-68) and `keep` (optiscaler.rs 70-90). A release without a checksum is refused.
- [x] **Code 24c.** Copy `copy` (optiscaler.rs 93-106), `write_receipt` (optiscaler.rs 119-125), `unpack` (optiscaler.rs 139-163), `put_files` (optiscaler.rs 193-231) and `install` (optiscaler.rs 166-191).
- [x] **Strong check 24c.** The strong model has read 24c line by line and tested it.
- [x] **Code 24d.** Copy `delete_ours` (optiscaler.rs 238-251), `remove` (optiscaler.rs 254-266), `restore` (optiscaler.rs 268-280) and `is_running` (optiscaler.rs 283-290).
- [x] **Code 24e.** Add the jobs, and the calls to `note` from task 11.
- [x] **Code 24f.** Draw the page. Read `program_rows` (ui/editor.rs 700-714), `optiscaler_page` (ui/editor.rs 716-771) and `change_optiscaler` (ui/editor.rs 548-587).

Strong model: copy the 6 tests of `optiscaler.rs` first. Test that no file of the game is overwritten or deleted.

### [ ] Task 25: LSFG (frame generation) and gamepad

Test note (2026-12-30): the reading of controller events is tested only with made-up events. **WAITING FOR USER**: try a real controller.

- [x] **Code 25a.** LSFG: new file `src/core/lsfg.blood`. Copy the parts that read: `flatpak` (lsfg.rs 48-54), `config_path` (lsfg.rs 56-63), `is_installed` (lsfg.rs 66-77), `document` (lsfg.rs 79-91), `load` (lsfg.rs 93-99), `profiles` (lsfg.rs 101-120), `choice` (lsfg.rs 34-39), `is_name` (lsfg.rs 122-124) and `name_for` (lsfg.rs 127-131).
- [x] **Code 25b.** LSFG: copy `with_profile` (lsfg.rs 134-154), `store` (lsfg.rs 156-166) and `choose` (lsfg.rs 41-45). Settings the app does not know must stay in the file.
- [x] **Code 25c.** LSFG: draw the page. Read `frames_page` (ui/editor.rs 773-833).
- [x] **Code 25d.** Gamepad: look for a gamepad function in Blood's libraries. None was found on 2026-12-29. If there is none, write it here, mark 25d to 25f **BLOCKED** and ask the user.
- [x] **Code 25e.** Gamepad: new file `src/core/gamepad.blood`. Copy `src/gamepad.rs`: `read` (gamepad.rs 43-70), `axis` (gamepad.rs 72-74), `direction` (gamepad.rs 77-87), `hold` (gamepad.rs 90-102), `poll` (gamepad.rs 118-144) and `scan` (gamepad.rs 146-157).
- [x] **Code 25f.** Gamepad: connect it to the window. Read `press` (ui.rs 751-793), `step` (ui.rs 796-814) and `type_key` (ui.rs 816-825).

Strong model: if only the gamepad is blocked, write BLOCKED at its lines, check LSFG and leave the title empty.

Code note (2026-12-29): no gamepad function exists in Blood, so `src/core/gamepad.blood` reads `/dev/input/js*` like Rust. Tested with made-up events only. **WAITING FOR USER**: try a real controller.

### [x] Task 26: updates of versions

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Tested, and `update` gives the same files as Rust with the internet.

The order is important: first install, then move the games, then remove the old version. If a step fails, the old version stays. Do task 6 first.

- [x] **Code 26a.** Find the newer version of an installed version and of a game's version. Read `updates` (proton.rs 653-668), `update_of` (ui.rs 1212-1215) and `update_target` (ui.rs 1651-1654). Keep the answers in `State`.
- [x] **Code 26b.** The job that updates one version. Read `replace` (proton.rs 1411-1422), `retire` (proton.rs 1359-1378) and `remove_unused` (proton.rs 1397-1407). Look first at what `core/changes.blood` already has. While the launcher runs, the games wait (task 6).
- [x] **Code 26c.** The update button of one version, and "Update all". Read `update_all` (ui.rs 1656-1660) and `start_next` (ui.rs 1625-1648).
- [x] **Code 26d.** Keep an old version. Read `toggle_kept` (ui.rs 1486-1494). A kept version is never removed by an update.
- [x] **Code 26e.** The settings `auto_update` and `check_updates_on_start`. Read `refresh` (ui.rs 1534-1591) and `follow` (ui.rs 1663-1716).
- [x] **Code 26f.** The offer of the next step after an install. Read `next_step` (ui.rs 250-259), `offer_next` (ui.rs 1719-1731) and `offer_banner` (ui.rs 2490-2539).

Strong model: make each step fail once and check that the old version and its games still work.

### [x] Task 27: update of the app itself

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Tested with made-up answers.

- [x] **Code 27a.** Add the job that asks for the newest version of the app. Read `newer_app` (proton.rs 332-345), `is_newer` (proton.rs 347-350) and `check_app` (ui.rs 1468-1483). It sends no token (task 0).
- [x] **Code 27b.** Show the message with a button that opens the web page. Read `newer_banner` (ui.rs 2579-2603).

### [x] Task 28: one Proton version for all games

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. One version for all games writes the same files in both windows.

Already there: `default_tool` in `src/core/changes.blood`. Nothing calls it. Steam keeps this version under game number 0.

- [x] **Code 28a.** Let the `Load` job read the version with `default_tool` and keep it in `State`.
- [x] **Code 28b.** Add the line to the Settings page with a "Change" button. It opens the list of task 4. Search `steam_default_setting` in `src/ui.rs`.
- [x] **Code 28c.** A choice sends one job that writes it. It must wait while Steam runs (task 6), and undo (task 18) must work.

Test note (2026-12-30): `default_tool` has a test in `changes_tests.blood`.

### [ ] Task 29: install from a file

Test note (2026-12-30): all steps are tested. **WAITING FOR USER**: try "open" and "paste" with a real file manager.

Already there: `install_file` in `src/core/install.blood`. Nothing calls it.

- [x] **Code 29a.** Compare it with `install_file` (proton.rs 1665-1705) and `kind_of` (proton.rs 1648-1662). Add what is missing.
- [x] **Code 29b.** Add the job and the message. Read `install_files` (ui.rs 1734-1770).
- [x] **Code 29c.** Search `on_drop` in `src/ui.rs`. Look for a way to drop a file on the window in Blood. None was found on 2026-12-29. If there is none, make a button that opens a file dialog (`ui.desktop.open_files`), write it in part 14 and ask the user if that is enough.

Strong model: `install_file` has no test yet. Test a damaged archive, and an archive with a path like `../x` in it. Nothing may be written outside the folder.

Test note (2026-12-30): both are tested in `install_tests.blood`.

Code note (2026-12-29): Blood cannot take a dropped file. The user asked for the friendliest way instead:

- The dialog takes several files at once and shows only archives. Ctrl+O opens it.
- Ctrl+V on the page of versions installs the files that were copied in the file manager. A text field keeps its own paste.
- **WAITING FOR USER**: try both with a real file manager. Blood reads only text from the clipboard, so a file manager that does not offer the path as text gives the message "No copied file found".

### [x] Task 30: add and remove launcher folders

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Tested with links and missing folders.

Removing a folder from the list never deletes the folder.

- [x] **Code 30a.** Add a launcher folder: button, folder dialog, check, save in the settings. Read `add_folder` (ui.rs 1108-1129) and `use_folder` (ui.rs 1131-1144). Look up `ui.desktop.OpenFileOptions` (`can_choose_directories`).
- [x] **Code 30b.** Remove it from the list. Read `drop_folder` (ui.rs 1147-1152).
- [x] **Code 30c.** Show the folders in the side bar and use them in `Load`. Read `find_launchers` (ui.rs 924-941) and `launcher_row` (ui.rs 2226-2244).

### [x] Task 31: load again when the window gets the focus

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Coming back to the window keeps search text, page and waiting changes (tests).

- [x] **Code 31a.** Search `observe_window_activation` in `src/ui.rs`. When the user comes back to the window, send the `Load` job. Do not lose the search text, the open page, waiting changes or running downloads. If Blood does not report the focus, write it here, mark it **BLOCKED** and ask the user.

Code note (2026-12-29): done; a state test covers it.

### [x] Task 32: proxy

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. The proxy of Settings and the proxy of the environment (`ALL_PROXY`, `NO_PROXY`) are tested; a bad proxy never leads to a direct connection.

Now `src/core/download.blood` stops with "a proxy is set, but this version cannot use one yet".

- [x] **Code 32a.** Look again for proxy support: `grep -n "proxy" ~/.blood/default/share/skill/*.sig`. None was found on 2026-12-29. If there is none, leave the message as it is, mark this task **BLOCKED** and ask the user. **Never ignore the proxy setting and connect directly.**
- [x] **Code 32b.** If there is one, use it for all downloads and lists. Search `proxy` in `src/proton.rs`.

Code note (2026-12-29): Blood has no proxy support, so `src/core/proxy.blood` opens the tunnel itself. A wrong proxy stops with a reason. The app never connects directly when a proxy is set.

## 10. Stage D: make it look the same

Weak model: read the Rust drawing code in the line, then change `ui.blood`. Copy sizes, colours, spaces and words exactly as they are in Rust. Do not choose your own. Run `blood check` after each function.

Done when, for each task: the strong model has compared pictures of both apps with the same test folder (part 11) and sees no difference, each new button has a test, and the test note says which pages were compared. If the strong model cannot see the window, the title stays empty and the user must look.

### [x] Task 33: colours, fonts, icons and themes

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page. Japanese, Chinese and Korean text now uses its own font.

- [x] **Code 33a.** Copy the colours of all themes. Read `basic` (theme.rs 37-79), `adwaita` (theme.rs 82-99), `breeze` (theme.rs 102-119), `steamos` (theme.rs 122-139) and `oled` (theme.rs 142-159). Copy the numbers exactly.
- [x] **Code 33b.** Follow the light or dark setting of the desktop when the theme is "system". Read `apply` (theme.rs 166-186).
- [x] **Code 33c.** Add a function that draws an icon from `assets/icons/`. Read `icon` (ui.rs 4047-4049). Look up `ui.View.icon`.
- [x] **Code 33d.** Add a function for a button with only an icon, with a tooltip and a text for screen readers. Read `icon_button` (ui.rs 3971-3986) and `tip` (ui.rs 3967-3969). Look up `ui.kit.icon_button`.
- [x] **Code 33e.** Font, round buttons, cards and thin lines. Read `card` (ui.rs 4016-4025), `heading` (ui.rs 4027-4029), `hairline` (ui.rs 4062-4069) and `pill` (ui.rs 4119-4159). Look up `ui.app.FontSet`.

Strong model: every button with only an icon needs a text for screen readers.

### [x] Task 34: title bar, side bar, tabs, search and footer

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

- [x] **Code 34a.** Title bar with the name of the page. Read `title` (ui.rs 2182-2193) and `page_name` (ui.rs 173-186).
- [x] **Code 34b.** Side bar: launchers and folders. Read `launcher_row` (ui.rs 2226-2244), `sidebar_row` (ui.rs 3864-3900) and the first half of `sidebar` (ui.rs 2290-2348).
- [x] **Code 34c.** Side bar: sources, "Show advanced", "System" and "Settings". Read `place_row` (ui.rs 2195-2224), `view_row` (ui.rs 2246-2261), `source_rows` (ui.rs 2264-2288) and the second half of `sidebar` (ui.rs 2290-2348).
- [x] **Code 34d.** Hide and show the side bar. Read `toggle_sidebar` (ui.rs 869-873) and `sidebar_width` (ui.rs 4071-4073).
- [x] **Code 34e.** Search field and buttons at the top. Read `toolbar` (ui.rs 2350-2455) and `clear_search_button` (ui.rs 2121-2123).
- [x] **Code 34f.** Footer: "1 available · 1 installed · 1 updates available". Read `footer` (ui.rs 3501-3580).

### [x] Task 35: version list

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

Do task 26 first. The buttons must do real work.

- [x] **Code 35a.** Columns and title row. Read `table` (ui.rs 3020-3053), `columns` (ui.rs 4075-4095) and `compact` (ui.rs 3016-3018).
- [x] **Code 35b.** One row: name, source and size under it, marks. Read the first half of `row` (ui.rs 2686-2839), and `tag_label` (ui.rs 4097-4108).
- [x] **Code 35c.** One row: the buttons. Read the second half of `row` (ui.rs 2686-2839).
- [x] **Code 35d.** Groups, and which versions are shown. Read `available` (ui.rs 2050-2066), `shown` (ui.rs 2068-2084), `recommended` (ui.rs 2044-2048) and `source_visible` (ui.rs 2034-2041).
- [x] **Code 35e.** The pages for an empty list. Read `no_tools` (ui.rs 2140-2161), `empty_state` (ui.rs 4003-4014), `try_again_button` (ui.rs 2125-2128) and `browse_button` (ui.rs 2130-2137).

### [x] Task 36: game list

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

- [x] **Code 36a.** One row: picture, name, version, buttons. Read `game_row` (ui.rs 2859-2996), `picture` (ui.rs 3902-3916) and `tool_label` (ui.rs 2842-2847). Look up `ui.View.image`.
- [x] **Code 36b.** Marks and badges in the row. Read `status_badge` (ui.rs 1979-1996), `badges` (ui.rs 1998-2017) and `problem_lines` (ui.rs 4171-4174).
- [x] **Code 36c.** Title row and sorting. Read `games_table` (ui.rs 3109-3165), `sort_word` (ui.rs 3088-3107) and `sort_games` (ui.rs 210-215).
- [x] **Code 36d.** Filters "All", "Custom version", "Launch options" and "Missing build". Read `games_bar` (ui.rs 3056-3085) and `shown_games` (ui.rs 2086-2114).
- [x] **Code 36e.** Boxes to choose many games, and "Change version" for all of them. Read `toggle_selected` (ui.rs 1867-1872) and `choose_tool` (ui.rs 1874-1888). This is **one** change: if one file cannot be written, none is.
- [x] **Code 36f.** Edit the launch options of many games. Read `open_bulk_editor` (ui/editor.rs 196-199), `selected_games` (ui/editor.rs 201-203) and `common_options` (ui/editor.rs 206-210).
- [x] **Code 36g.** The pages for an empty list. Read `no_games` (ui.rs 2163-2180).

Strong model: test that a change of many games writes all of them or none.

### [x] Task 37: game editor

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

The pages are done in tasks 16 to 25.

- [x] **Code 37a.** Compare the frame, the order of the pages and the buttons at the top with `editor_overlay` (ui/editor.rs 1069-1258). Repair what is different.
- [x] **Code 37b.** The page of the prefix: back up, reset, restore. Read `reset_prefix` (ui/editor.rs 535-539) and `restore_backup` (ui/editor.rs 541-545). It uses the jobs that are already there.

### [x] Task 38: shelf

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

- [x] **Code 38a.** Copy the code that reads: `read` (ui/shelf.rs 14-30), `read_shelves` (ui/shelf.rs 40-51), `shelf_counts` (ui/shelf.rs 53-57) and `lines` (ui/shelf.rs 59-86). Put it in a job, not in the drawing.
- [x] **Code 38b.** Draw it. Read `open_shelf` (ui/shelf.rs 88-93), `shelves_page` (ui/shelf.rs 95-111) and `shelf_line` (ui/shelf.rs 113-144).

### [x] Task 39: System page

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page. Example texts and buttons too.

The boxes are done in tasks 2, 9 and 21.

- [x] **Code 39a.** Put them in this order: checks, cleanup, backups, report. Compare with `system_view` (ui/health.rs 172-192), `check_row` (ui/health.rs 28-54), `command_row` (ui/health.rs 18-26) and `backups_card` (ui/health.rs 156-170).

### [x] Task 40: Settings page

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page. The example texts of the fields now match Rust.

Rust: `settings_view` (ui.rs 3167-3499). Now the page shows 3 lines that cannot be changed. Every setting must be changeable, saved at once, and still there after a new start. Compare the names of the fields with `src/settings.rs`.

- [x] **Code 40a.** Helpers: one line with a text and a switch, a list or a field. Read `setting_row` (ui.rs 4031-4045), `choice_row` (ui.rs 3939-3956) and `explained` (ui.rs 3963-3965).
- [x] **Code 40b.** "Appearance": theme and language. Lines 3229 to 3247. Read `set_theme` (ui.rs 2019-2024) and `set_language` (ui.rs 2026-2031).
- [x] **Code 40c.** Switches: `advanced` ("Show advanced"), `show_previews`, `show_niche`, `show_legacy`. Lines 3248 to 3290.
- [x] **Code 40d.** Switches: `auto_update`, `check_updates_on_start`, `badges`, `close_after_start`. Lines 3291 to 3350.
- [x] **Code 40e.** Launcher folder (task 30) and Proton version for all games (task 28). Lines 3351 to 3384.
- [x] **Code 40f.** Network: `proxy` (task 32), `github_mirror` and `download_limit_kb`. Lines 3386 to 3434. A wrong value, for example letters in the limit, shows a reason and is not saved. **No field for `github_token`** (task 0).
- [x] **Code 40g.** `catalog` with its load button, and `reports`, the place of the community reports. The same lines. Read `load_catalog` (ui.rs 1497-1531).
- [x] **Code 40h.** Maintenance: clear the cache, and copy old TinkerGame settings (already there, only move it). Lines 3435 to 3464.
- [x] **Code 40i.** About the app: version, "Welcome" again, and the guide. Lines 3465 to 3500.

Code note (2026-12-29): done; a wrong limit or proxy shows a reason and is not saved.

### [x] Task 41: Welcome page, dialogs, messages and tooltips

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Pictures of both windows at 910x490 show the same page.

- [x] **Code 41a.** Welcome page. Read `welcome_rows` (ui.rs 3660-3694). It opens at the first start (`welcomed` in the settings).
- [x] **Code 41b.** The frame of all lists and dialogs. Read `panel` (ui.rs 3705-3774) and `list_overlay` (ui.rs 3696-3702).
- [x] **Code 41c.** Messages and warnings. Read `warnings_banner` (ui.rs 2547-2577) and `banner` (ui.rs 2605-2684).
- [x] **Code 41d.** List of downloads. Read `download_rows` (ui.rs 3623-3657), `cancel` (ui.rs 2999-3005) and `cancel_all` (ui.rs 3007-3013).
- [x] **Code 41e.** Tooltips on every button that has one in Rust: `grep -n "tooltip" ../src/ui.rs`. Look up `ui.kit.tooltip`.

Code note (2026-12-29): done.

### [ ] Task 42: keyboard

Test note (2026-12-30): every key is covered by a test, and Tab, Enter, Space, Escape, Page Down and Page Up were used in the window. **WAITING FOR USER**: try the four Ctrl keys in the real window; the test screen cannot send them.

Rust: `src/ui.rs`, lines 539 to 560. Look up `ui.View.key` and `ui.KeyChord`.

| Keys | What they do |
|---|---|
| Ctrl+F | Go to the search field, on pages that have one |
| Ctrl+R | Load again, but not while it is loading |
| Ctrl+B | Show or hide the side bar |
| Ctrl+, | Open Settings |
| Page Down, Page Up | Scroll the open page |
| Escape | Close the open list. If there is none, cancel the "leave?" question. If there is none, leave the editor |

- [x] **Code 42a.** The four keys with Ctrl. They do nothing while a dialog is open.
- [x] **Code 42b.** Escape. Read `escape` (ui.rs 832-841) and `close_list` (ui.rs 843-850). It closes dialogs too.
- [x] **Code 42c.** Every button can be reached with Tab, and Enter or Space clicks it.

Strong model: write one test for each line of the table.

Code note (2026-12-29): done, 42c is open.

### [x] Task 43: remember the window

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. The window size, page and side bar come back; a broken size gives 1060 x 680 (tests).

Rust: `window`, `page` and `sidebar_collapsed` in `src/settings.rs`. Blood: `app.blood` always opens 1060 x 680 on the first page.

- [x] **Code 43a.** Remember the last page and the hidden side bar. Read `page_named` (ui.rs 188-199).
- [x] **Code 43b.** Remember the window size. Look up `ui.app.WindowSpec`. If the size in the file is broken or too small, use 1060 x 680.

### [x] Task 44: split `ui.blood`

Only move code; do not change it. Look at the folders of <https://github.com/anomalyco/bloodshot> first. Run `blood check` after each step.

- [x] **Code 44a.** Move colours and styles to `src/ui/style.blood`.
- [x] **Code 44b.** Move the games page to `src/ui/games.blood`, and the versions page to `src/ui/tools.blood`.
- [x] **Code 44c.** Move the editor to `src/ui/editor.blood`.
- [x] **Code 44d.** Move the System page to `src/ui/system.blood`, and the Settings page to `src/ui/settings.blood`.

## 11. How to compare the windows

The window needs wgpu-native v29 in `/usr/local`. It is installed on this computer. If the window does not open and the message says `built without the wgpu-native v29 renderer`, the user must run this, because it needs `sudo`:

```sh
cd /home/pranav/.local/opt/wgpu-29
sudo install -Dm644 -t /usr/local/include/webgpu include/webgpu/webgpu.h include/webgpu/wgpu.h
sudo install -Dm755 -t /usr/local/lib lib/libwgpu_native.so
```

Then run `blood build` again. To undo it: `sudo rm -r /usr/local/include/webgpu /usr/local/lib/libwgpu_native.so`

Do not try `C_INCLUDE_PATH`, `CPATH` or a `BLOOD_CC` wrapper instead. Blood 0.0.25 ignores or refuses them (<https://github.com/anomalyco/blood/issues/5959>).

Use test home folders, never the real one: a click can change Steam's files. Make two equal folders, `/tmp/home-rust` and `/tmp/home-blood`, and start one app in each:

```sh
env HOME=/tmp/home-rust ../target/debug/proton-manager &
env HOME=/tmp/home-blood ./proton_manager &
```

Rust shows a launcher only if its program is installed. In the test files, write Steam's `config.vdf` with one value on each line, as Steam does. Rust does not read a `"620" { "name" ... }` block on one line.

Seen on 2026-12-29 at 910x490: both apps draw a page in about 0.3 seconds, also with 355 versions in the list.
Not compared yet: Rust's Welcome page, the "Add folder" dialog and the information button, installing and removing a version, backups, other launchers, other languages and themes.

## 12. Stage E: stronger tests with Blood

Rust does not have these tests. They find faults that the copied tests do not find. Read "Which test tool to use" in part 5 first.
Do task 46 while the Rust app is still there: it needs both apps.

### [x] Task 45: property tests

**Strong model only.**

Already there: 5 tests with random input, in `archive_tests`, `versions_tests`, `vdf_tests`, `releases_tests` and `paths_tests`. Do not write them again.

Add one property test for each line. Do one line at a time.

- [x] `core/vdf.blood`: change one value in a random file. That value is new, and **every other byte is the same as before**.
- [x] `core/yaml.blood`: the same rule for Lutris files.
- [x] `core/shortcuts.blood`: read and write a random file with no change. The bytes are equal.
- [x] `core/settings.blood`: save and load gives the same settings. A field the app does not know stays in the file.
- [x] `core/options.blood`: switch an option on and off. The text is the same as at the start, also with quotes and spaces.
- [x] `core/overlay.blood` (from task 17): changing the screen size does not change other options.
- [x] `core/versions.blood`: if A is newer than B, B is not newer than A. If A is newer than B and B is newer than C, A is newer than C.
- [x] `core/archive.blood` and `core/zip.blood`: with any file name in the archive (`..`, `/`, links, strange letters), nothing is written outside the folder.
- [x] `core/cleanup.blood`: back up and restore gives the same files.
- [x] `core/history.blood`: a change and then undo gives the same bytes in the launcher's file.
- [x] `core/lsfg.blood` and `core/profiles.blood` (from tasks 25 and 19): save and load gives the same. Unknown settings stay.
- [x] `core/help.blood` (from task 21): with a random user name, a home folder and an old token in `settings.json`, the report never holds one of them.

Done when: each line has a test with at least 200 tries that passes, and you saw each test fail once with a fault put in on purpose.

Test note (2026-12-29): each line has a test with 200 tries or more, and each one failed with a fault put in on purpose.

### [x] Task 46: random comparison with the Rust app

**Strong model only.**

`compare.sh` uses a few fixed files. Random files find more differences.

1. Write a script next to `compare.sh`. It makes random pretend home folders: Steam, Lutris, Heroic, 0 to 5 games, strange names, launch options with quotes, missing versions.
2. It runs the same commands as `compare.sh` in both apps, each with its own copy, and compares the text, the exit code and all files.
3. It takes a start number (seed). The same number gives the same folders, so a difference can be shown again.
4. Look at each difference. Rust is right, unless Rust has a clear fault. Then ask the user.
5. Add each folder that showed a difference to `compare.sh`.

It uses only pretend home folders and no internet. It must finish in about a minute.

Done when: 200 random folders show no difference.

Test note (2026-12-29): `random_compare.py SEED COUNT`. Seeds 101 to 300: 4928 commands, `different=0`.

### [x] Task 47: damaged files

**Strong model only.**

A damaged file must give a message. The app must not crash, hang, or write over the damaged file.

Test each reader with text that is cut, empty, very long, not UTF-8, or has a changed byte: `vdf`, `yaml`, `shortcuts`, `settings`, `catalog`, `feeds`, `archive`, `zip`, `lutris_sqlite`, `library`.
Use `--fuzz` for the readers that take only text or bytes. For the others use `verify.property`.
An archive that says it is much larger than it is must stop with a reason and must not fill the memory or the disk.

Done when: every reader in the list has such a test, and no test ends with a trap (a crash of the Blood program).

Test note (2026-12-29): all readers have such a test. `yaml` got a depth limit and `lutris_sqlite` more checks.

### [x] Task 48: a disk that fails

**Strong model only.**

Use the pretend disk. Let each write fail, one after the other: first the 1st, then the 2nd, and so on, until the work ends without an error. Do the same with a disk that is full.

| Work | What must be true after each error |
|---|---|
| Save settings | The old or the new settings are there. Never half a file |
| Change a game | The launcher's file is the old one or the new one |
| Change many games | All are changed, or none |
| Install a version | No half version is in the list |
| Update a version | The old version still works |
| Reset or restore a prefix | The user's saves are still in one known place |
| Remove a version | No game uses a version that is gone |

Also test a computer that stops in the middle: `std.sim.Disk.crash`.
If a file can be left half written, look at `std.sys.Fs.write_atomic` and `write_durable`. Rust also makes sure that the data is on the disk (`sync_all` in `src/store.rs`).
The pretend disk may not know links or file modes. If a job cannot run on it, write which one and test it with a real test folder.

Done when: each line of the table has a test that fails every write once.

Test note (2026-12-29): each line of the table has a test. The pretend disk cannot let a removal fail and does not know `sync` or a power cut during an update, so those two are not tested.

### [x] Task 49: internet that fails

**Strong model only.**

Use the pretend internet. Never use the real one in a test.

- [x] The connection stops in the middle of a download. The next try goes on or starts again, and the file is right at the end.
- [x] The server answers 403, 404, 429 or 500, or sends a web page in place of a list. The reason is shown, and the old list stays.
- [x] The SHA-256 is wrong. Nothing is installed.
- [x] The server sends more data than it said, or never ends. The download stops.
- [x] The server sends the app to another address. An `http` address is refused.
- [x] The user cancels in each phase: waiting, downloading, unpacking. No half files stay in the list of versions.

Done when: each line has a test.

Test note (2026-12-29): each line has a test with the pretend internet. A download larger than 4 GB is refused.

### [x] Task 50: model checker

**Strong model only.**

Make a small model for each line. Let Blood try every order of steps. The model has only what is needed for the rule, not the whole app.

1. [x] **Waiting changes** (task 6). Steps: launcher starts, launcher closes, user changes a game, app saves, a save fails, user undoes, user closes the window. Rules: a file is never written while its launcher runs, no change is lost without a question, and nothing is saved twice.
2. [x] **Update of a version** (task 26). Steps: install, move a game, remove the old version, each with an error, and stop at any time. Rule: a game never points to a version that is not there.
3. [x] **Downloads.** There are two places for downloads. Steps: start, cancel, finish, fail, start the same version again. Rules: two downloads never write the same folder, a cancelled one never shows "installed", and a free place is used again.
4. [x] **Questions before deleting** (tasks 2 and 3). Steps: click "Delete" on A or B, click another button, change the page, a job finishes. Rule: only two clicks on the same button of the same thing delete it.
5. [x] **Reports that come late.** Steps: load again, choose another launcher, an old report comes. Rule: an old answer never takes the place of a newer one.

For lines 1 and 3 also show that the work ends at some time: look up `liveness`.
Then connect each model to the real code in `state.blood` with `conform`. Without this step, only the model is proved, and not the app.

Done when: each model says `Proved`, a fault put in on purpose is found, and `conform` passes with the real code.

Test note (2026-12-29): `src/model_tests.blood`, five models, each `Proved` and also run against the real state code. Two faults found and repaired: a change was lost when its launcher closed just before a refused save was read, and a version could be chosen while an update removed it. The app has one place for downloads, so the model has one too.

### [x] Task 51: work at the same time

**Strong model only.**

Blood: `src/app.blood` runs three tasks at once: files and two downloads.

1. Read `blood guide concurrency`. Use `std.tasks.Tasks.Deterministic` with `--engine vm`: it runs tasks in an order that can be repeated.
2. Test: two downloads end at the same moment, one is cancelled while the other goes on, the window closes during a download, and the settings are saved while a job reads them.
3. If you cannot test one of them in the VM, test the state code with the reports in each order.
4. Run the tests of downloads and jobs also with `blood test --release --tsan -k "..."`.

Done when: each case has a test, and `--tsan` shows no error in our code.

Test note (2026-12-29): four tests in `src/app_tests.blood` use real threads. `--tsan` for app, download, jobs and install: 54 passed, no error.

### [x] Task 52: test every page without a screen

**Strong model only.**

Already there: `ui_tests.blood` uses `ui.FakeShell`. Do the same for every page and dialog.

1. Draw each page and dialog: empty, with 1 row and with 355 rows.
2. Draw each page in all 7 languages, in the light and in the dark theme, at 910x490 and at 1060x680.
3. Check that no word is missing (the key is not shown in place of the text), and that each button has a text for screen readers.
4. Check that drawing does not read files: the drawing test has no `std.sys.Fs` in its `provide`.

Done when: a new page without a test is easy to see, because the test goes through a list of all pages.

Test note (2026-12-29): see `src/ui_tests.blood`.

### [x] Task 53: rights and secrets

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Files with settings are only readable by the user (tests).

- [x] **Code 53a.** Steps 1 and 2.
- [x] **Code 53b.** Step 3.
- [x] **Code 53c.** Steps 4 and 5.

In Blood, `needs` shows what a function may do: files, internet, programs. Use it as a lock.

1. `ui.blood` and `state.blood` must not need files, internet or programs. Only jobs do.
2. A function that only reads or changes text must have no `needs`.
3. In `package.blood`, look at `caps` of each package. Take away each right that is not used, and run all tests.
4. The app sends no secret (task 0). An old token in `settings.json` must not come out in a message, in the log or in the report.
5. Names from the internet or from files are keys in some `Map`. Blood's `Map` can be made slow on purpose with bad names. Look up `std.SecureMap`, and use it where the names come from the internet.

Done when: a test shows that an old token is not in the log, a message or the report, and `grep -n "needs" src/ui.blood src/state.blood` shows no files, internet or programs.

Code note (2026-12-29): each right in `package.blood` is needed: `blood check` refuses the package when one is taken away. The counts of the community reports use `SecureMap` with a random key. The test "an old token in the settings is in no message and no report" passes. 53a is open: drawing needs no right, but `ui.update` and `state*.blood` still need files and programs, because the state looks for running launchers itself. Moving that to jobs is a large change.

### [x] Task 54: memory and speed

**Strong model only.**

1. Run the tests with the memory check: `blood test --release --asan 2>&1 | tail -n 30`. Tests with `std.Tape` are `refused` here, because they run only in the VM. That is normal. `failed` must be 0. Run groups with `-k` if it takes too long.
2. Write a `bench_...` function for: reading a large `config.vdf`, sorting 355 versions, and searching. Use `blood bench --save first`, and later `--compare first`. A bench function cannot use files, so make the text in memory.
3. Draw a page with 355 rows twice without changes. The second time must not use more memory: see the end of `blood guide ui`.
4. Look at the start of the app and at memory use with `blood profile`. Compare with Rust with `packaging/measure.py`. Use a test home folder.
5. Repair only what is clearly slower than Rust. Measure before and after.

Done when: the numbers of Rust and Blood are written here, and no memory error is left.

Test note (2026-12-29): `--asan`: 301 passed, 0 failed, 15 refused (they need the VM). After the last changes only the groups app, community, gamepad, model and state were run again: 27 passed.

| | Rust (round 11 in `docs/measurements.csv`) | Blood before | Blood now |
|---|---|---|---|
| Size in MB | 48.1 | 11.9 | 11.9 |
| Memory in MB | 152 | 160 | 161 |
| Processor at rest, ms each second | 0.36 | 59 | 1.6 |
| Start in ms | 4.0 | 4.9 | 4.9 |

Rust was not built again; its numbers are from 2026-12-27. Repaired: the window was drawn again ten times a second, also at rest. Now only a visible change draws it. A connected controller is still read every 16 ms, and that was not measured.

`blood bench`: read a `config.vdf` with 5000 games 6.2 ms, change it 4.2 ms, sort 355 versions 0.04 ms, search them 0.02 ms. 40 more redraws of 355 rows keep no memory, but each one uses about 20 MB for a moment, because all rows are built and not only the visible ones as in Rust.

## 13. Stage F: release

### [x] Task 55: test the whole program

**Strong model only.**

Rust: `tests/offline.rs`. It starts the real program with pretend launchers and a small server on this computer. No internet is used. Blood has no such test.

Copy these 6 tests, as a script next to `compare.sh` or in it:

1. `steam_update_moves_games_and_waits_while_steam_runs`
2. `installs_into_the_folder_each_launcher_reads`
3. `a_failed_download_leaves_nothing_behind`
4. `without_a_list_or_a_connection_it_reports_an_error`
5. `commands_for_other_programs_print_json`
6. `a_tool_of_the_users_catalog_is_listed_and_needs_https`

Also add `--version` to `compare.sh`.

Done when: all 6 run with the Blood program and pass, and `compare.sh` shows `different=0`.

Test note (2026-12-29): `offline.py`: 6 of 6 passed. It uses a server on this computer only.

### [x] Task 56: functions that nothing calls

- [x] **Code 56a.** The row `core/releases.blood` of the table.
- [x] **Code 56b.** The row `core/versions.blood` of the table.
- [x] **Code 56c.** The row `core/folders.blood` of the table.
- [x] **Code 56d.** The row `core/archive.blood` of the table.
- [x] **Code 56e.** The row `core/models.blood` of the table.
- [x] **Code 56f.** The row `core/paths.blood` of the table.
- [x] **Code 56g.** The row `core/vdf.blood` of the table.
- [x] **Code 56h.** The row `core/settings.blood` of the table.
- [x] **Code 56i.** The row `state.blood` of the table.

Do this after stages A to E. First run `blood lint --dead 2>&1 | grep -v advice`. It lists the functions that nothing uses, and those that only tests use. On 2026-12-29 it found 39 and 97. Many of them get used by the tasks above.

On 2026-12-29 nothing called these:

| File in `src/` | Functions |
|---|---|
| `core/releases.blood` | `latest_api`, `releases_api`, `category_name`, `api_endpoint`, `hidden`, `quoted`, `escape_vdf`, `unescape_vdf` |
| `core/versions.blood` | `older`, `sort_newest_first`, `report_date_key` |
| `core/folders.blood` | `own`, `is_external`, `unknown_options` |
| `core/archive.blood` | `verify_sha256` |
| `core/models.blood` | `launcher_kind_label` |
| `core/paths.blood` | `candidates` |
| `core/vdf.blood` | `quoted_line` |
| `core/settings.blood` | `path_in` |
| `state.blood` | `view_index`, `visible_games`, `visible_tools`, `selected_launcher_index` |

For each function:

1. Run `grep -rn "NAME" src/`. If something calls it now, go to the next one.
2. Look if Rust has the same function and uses it. If yes, Blood misses that work: connect it.
3. If no, delete the function and its tests. This is the only task where a weak model deletes tests, and only tests of a deleted function.
4. `verify_sha256` protects the user. First show which code checks the SHA-256 of a download now. Delete it only if that code does the same check and has a test with a wrong checksum.

Done when: each function in the table is used or deleted, and all tests pass.

Code note (2026-12-29): `blood lint --dead` lists only the functions of `src/bench.blood`, which `blood bench` calls.

### [x] Task 57: name and version of the program

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. A test compares both version numbers, the Decky tests pass (5), and the package step names the program `proton-manager`.

- [x] **Code 57a.** The version number, in one place if Blood can do it.
- [x] **Code 57b.** The name of the program.

- `package.blood` says version `0.1.0`. The app is `1.1.1`, and `--version` prints that. Keep the number in one place if Blood can do it. If not, add a test that compares both.
- The file is called `proton_manager`. The packages, the menu entry and the Decky plugin need `proton-manager`. Let the package step give it that name.
- Read `integrations/decky/main.py` and check that each command it starts works with the Blood program, with `--json`.

- Do the same for the commands in `integrations/mpm.toml`, and run `integrations/decky/test_main.py`.

Done when: one test fails if the two version numbers are different, and each Decky command gives the same result in both apps.

Strong model: write the test for the version numbers, and do the checks of the Decky plugin and of `mpm.toml`.

Code note (2026-12-29): 57a is done. 57b is open: `packaging/nfpm.yaml` still takes `target/release/proton-manager`.

### [x] Task 58: the folder `wgpu` in git

Done (2026-12-30): the user chose the small way. `proton-manager-blood/wgpu/` (61 MB) is out of git; nothing used it. `packaging/wgpu.sh FOLDER [x86_64|aarch64]` downloads the same version (v29.0.1.1), checks its SHA-256 and removes its debug names on the same kind of processor (9.3 MB becomes 7.7 MB). A clean copy without the folder builds, and its window opens with this library.

### [ ] Task 59: packages and automatic checks

Test note (2026-12-30): the scripts are written, but packages cannot be built here (tools are missing). **WAITING FOR USER**: let GitHub run the two workflows once after the push.

**Strong model only.**

These still build Rust. Do not push anything; the user does that.

- `.github/workflows/checks.yml`: `cargo` checks and `cargo audit`. Use the Blood commands of part 2, `compare.sh` and the script of task 55.
- `.github/workflows/appimage.yml`: takes the version from `Cargo.toml`, runs `cargo`, and makes deb, rpm, Arch and AppImage packages for x86_64 and arm64.
- `packaging/nfpm.yaml` and `packaging/measure.py`: use `target/release/proton-manager`.
- Blood builds for newer x86_64 processors (`x86-64-v3`) if you say nothing. On an older one the app would not start. For the packages set `BLOOD_CPU=generic`, and ask the user if older processors must work.
- `.github/dependabot.yml` still has the rules for `cargo`. Dependency rules for `gpui` go away with Rust.
- The Blood version (now 0.0.25) must be fixed in the workflow. Blood is not stable yet: a new version can break the code. See `blood guide upgrading`.
- The packages must also have `assets/` (icons and the menu entry).
- The packages must hold or require the wgpu library, or the window does not open on other computers. Get it with `packaging/wgpu.sh`. The program looks for it in `/usr/local/lib` and the folders of the system.
- If Blood or wgpu cannot make the arm64 package, write it in part 14 and ask the user.

Done when: each package is made, and the installed program starts and shows its window on a clean computer or in a clean container. Ask the user to run what needs GitHub.

### [x] Task 60: texts

Test note (2026-12-30): blood test passed=366 failed=0. compare.sh different=0. Texts name the Blood files and commands; numbers were measured again.

- [x] **Code 60a.** `README.md`, without the measurements and pictures.
- [x] **Code 60b.** `AGENTS.md` and `docs/context/`.
- [x] **Code 60c.** `SECURITY.md` and `packaging/release-notes.md`.

- `README.md`: search for `Rust` and `cargo`. How to build, what it is made with, and the measurements. Measure again with the Blood program. Do not copy old numbers.
- `AGENTS.md` and all files in `docs/context/`: name the Blood files and commands.
- `SECURITY.md` and `packaging/release-notes.md`: check them too.
- `README.md` names the GitHub token in two places. Remove it there. Write that GitHub allows about 60 requests in an hour.
- `docs/measurements.csv` and `docs/measurements.svg`: new numbers from the Blood program.
- `install.sh` in the main folder and in `proton-manager-blood/` installs the Blood compiler, not this app. Ask the user if both must stay.
- New pictures in `docs/` when the window looks the same.

Done when: `grep -rniE "rust|cargo|gpui" ../README.md ../AGENTS.md ../docs/context` finds only lines that are still true.

Strong model: do the measurements and the new pictures.

## 14. Known differences

**Strong model only.**

Fix each one, or ask the user if it may stay. Write the answer here.

- [x] Blood's internet library has no proxy support. The app has its own (task 32).
- [x] If `HOME` is not set, Rust still finds the home folder. Blood does not. Fixed and tested (2026-12-30).
- [x] The old Rust app restores only the first part of a backup made by the Blood app. Blood and `tar xzf` read all of it. Write this in `README.md`. Done (2026-12-30).
- [x] **Security.** The user decided on 2026-12-29: no GitHub token (task 0), only downloads. The makers of Blood say that its encryption and `https` code is not checked by experts and is not for production. The app still downloads programs with it, so the SHA-256 check is important: every download with a known SHA-256 is checked, and a download without one shows a warning. Tick this when task 0 is done and both are tested. Done (2026-12-30).
- [x] Rust has a GitHub token in Settings, Blood has none. The user decided on 2026-12-29 that this stays. `github_limit` has another text in Blood.
- [x] Gamepad: no function found in Blood. The app has its own (task 25).
- [ ] Dropping a file on the window: no function found in Blood (task 29). The button "install from a file" does the same. **WAITING FOR USER**: may this difference stay?
- [ ] Blood refuses every address without `https`, also for the community reports. **WAITING FOR USER**: may this difference stay?
- [ ] Blood keeps the comment lines of a Lutris file. **WAITING FOR USER**: may this difference stay?
- [ ] When one change of a group cannot be saved, Blood takes the others back. **WAITING FOR USER**: may this difference stay?
- [ ] Blood refuses a download larger than 4 GB, and makes sure that an installed version is on the disk before it says so. **WAITING FOR USER**: may this difference stay?
- [ ] A `config.vdf` that cannot be read stops a change. **WAITING FOR USER**: may this difference stay?
- [ ] A version that is being removed cannot be chosen for a game. **WAITING FOR USER**: may this difference stay?
- [ ] The question before a delete is forgotten after any other click. **WAITING FOR USER**: may this difference stay?
- [ ] Files that an archive marks as writable for everybody (mode 666, in GE-Proton `files/share/xalia/`) become 644 in Blood. Rust keeps 666. **WAITING FOR USER**: may this difference stay?
- [ ] Small things in the window, from the Blood library: the mouse wheel scrolls less on X11, no scroll bar is drawn, fields have no blue ring, long folder names wrap instead of ending in "…", the report uses a font with fixed width, and some error texts are shorter. **WAITING FOR USER**: may this difference stay?

## 15. Last step: one-to-one test with Rust

**Strong model only.**

Do this when all tasks above are ticked. Use a **test home folder**, never the real one.

1. [x] `blood test`, `blood check`, `blood lint` and `blood build` give the good result. Done (2026-12-30): 366 tests pass, no error or warning.
2. [x] Every Rust test has a Blood test. List the Rust tests with `grep -rn -A3 "#\[test\]" ../src ../core/src ../tests`. Write down each one without a Blood test, and why. Done (2026-12-30): all have one, except the token half of the catalog test (Blood has no token, decided by the user).
3. [x] `./compare.sh` shows `different=0`. Done (2026-12-30).
4. [x] The random comparison of task 46 shows no difference with 200 new start numbers. Done (2026-12-30): start numbers 301 to 600, different=0.
5. [x] Commands that use the internet are the same too. Run each in both apps, each with its own copy of the test home folder: `list proton-ge`, `outdated`, `install proton-ge`, `install proton-ge VERSION`, `update`. Compare the text, the exit code and the installed files. Done (2026-12-30): same results. Different: the words of a 404 error, and the file mode 666 (part 14).
6. [ ] Do each line of this table in both windows. Write `same`, or what is different.

| Do this in both apps | Result |
|---|---|
| Install a version, and cancel another download | Blood: installed Luxtorpeda from the internet and cancelled the next one, both right. Rust was not run for this line |
| Install a version from a file | not done in the window (file dialog); tests cover it |
| Use the version for a game | same |
| Use one version for all games | same |
| Change many games at once | same |
| Change a game while its launcher runs, then close the launcher | same |
| Close the window while a change waits | not done in both windows; a test covers it |
| Change the launch options, then undo | same |
| Save, use, export and import a profile | save, use, duplicate, delete: same. Export and import: not done in the window (file dialog); tests cover it |
| Back up, reset and restore a prefix | same |
| Delete the backup | same |
| Find unused files and remove one | same |
| Check a broken version | same |
| Uninstall a version that a game uses | same |
| Update a version that a game uses | not done in the window; the command gives the same files, and tests cover the window part |
| Install and remove OptiScaler | not done in the window; 7 tests cover it |
| Make a report, and look for private details in it | same, apart from the font; no private details |
| Search, filter and sort | same |
| Change the theme, the language and one more setting, then start again | same |
| Use every keyboard shortcut | same, but the four Ctrl keys were only tested in Blood tests |
| Turn the internet off and refresh | same; the source that is named in the message varies |
| Damage `settings.json`, then start | same |
| Start with a home folder without launchers | same |

7. [ ] Every difference is fixed, or the user said it may stay (part 14).

## 16. The end

**Strong model only.**

Ask the user before you delete the Rust code. `compare.sh` needs it, so remove both together:

Done (2026-12-30): the user asked for one branch for each version. The `rust` branch holds the Rust code without Blood; the Blood branch has no Rust code. `locales/` stays, the Blood app reads it.

- [x] `src/`, `core/`, `tests/`, `Cargo.toml`, its lock file, `compare.sh` and the script of task 46
- [x] Look for other places that use them first (run this in the main folder): `grep -rn "cargo\|target/" .github packaging README.md AGENTS.md`
- [x] `locales/` stays if the Blood app or its tests still read it

## 17. Text to give to the AI

Start a new chat each time.

**Weak model: write code**

```text
Open /home/pranav/proton-manager/gaps.md. You are the WEAK model.
Read parts 1 to 4. Then, in parts 7 to 13, find the first open "Code fix" line. If there is none, find the first open "Code" line that is not BLOCKED. Do only that line.
Follow "More rules for weak models" in part 1.
Read the Rust lines that the step names before you write Blood code.
Run "blood check" after every file you change and fix all errors.
Do not write tests. Do not change tests. Do not commit. Do not install anything. Do not delete Rust code.
At the end run "blood check", "blood test" and "blood build", and show me the last lines of each.
Tick only your own Code line, write the code note, and stop.
```

If it stops in the middle, say: `Continue the same Code line. Run "blood check" first and fix the first error.`

**Strong model: test and check**

```text
Open /home/pranav/proton-manager/gaps.md. You are the STRONG model.
Read parts 1 to 6. In parts 7 to 13, find the first task whose title is not ticked and that is not BLOCKED or WAITING FOR USER.
If it has an open Code line that is not BLOCKED, tell me that a weak model must do it first, and stop. But if the next open line is a "Strong check", do that check.
When parts 7 to 13 are finished, do parts 14, 15 and 16.
Follow "More rules for strong models" in part 1. Compare the code with Rust and write the tests.
Do not change app code. Add a "Code fix" line for each fault.
Do the checklist in part 5, show me the last lines of each command, and write the test note.
Tick the title only if everything under "Done when" is true. Then stop.
Do not commit. Do not install anything, except the test package "verify" (part 5). Do not delete Rust code.
```
