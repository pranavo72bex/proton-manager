# Open gaps

## How to do a task from this file

Read this part first. It applies to every task below.

1. Take the first open task, from the top. Do one task at a time, and only what it says.
2. Read `AGENTS.md`, then the files named under **Read first**. Line numbers move, so search for the function names.
3. Run `export PATH="$HOME/.blood/bin:$PATH"`. For Blood syntax, run `blood guide` and `blood guide std`. Do not guess.
4. Write the test in the `*_tests.blood` file beside the code. File tests use `provide { std.sys.MemFs }`; copy the test "finds only prefixes without a game" in `src/core/cleanup_tests.blood`.
5. Run one test with `blood test -k "part of its name"`. Then run the finish gate:
   `blood test && blood check && blood lint && blood build --opt=z --lto=full`
   Then run `python3 offline.py`. Close Steam first. The build takes about 3 to 4 minutes.
6. If a check fails and you cannot fix the cause, undo your own change and write under the task what failed. Never delete or weaken a test to make it pass.
7. When the task is done, remove it from this file. Update the feature table in `README.md`, and its "For developers" list if you added a file.

**Adding text to the window.** Every new key goes in 14 places: the 7 files in `locales/`, and the 7 `*_catalog` functions in `src/i18n.blood`. The program reads only `src/i18n.blood`. Show the text with `proton.i18n.t(s.lang, "key")`.

**Adding a button that does slow work.** Copy `FindUnused`. Search for that word in each file, in this order:

| Step | File | What it holds |
|---|---|---|
| 1 | `src/msg.blood` | the message that the click sends |
| 2 | `src/ui/system.blood` | the button (`pill`) in `cleanup_card` |
| 3 | `src/state.blood` | the message puts a `Job` in the outbox through `start_tidy` |
| 4 | `src/jobs.blood` | `Job.FindUnused` does the work and returns `Report.Unused` |
| 5 | `src/state.blood` | `.Unused { items }` puts the result in the state |

**Rules for every task**

- The window and the state never read files or start programs. Jobs do that.
- Back up or ask twice before you delete something. `confirmed(...)` in `src/state.blood` asks twice.
- Every download goes through `src/core/download.blood`.
- The app shows a system command to copy. It never runs one that changes the system.
- Add no new package to `package.blood` unless the task says so.

## Task 1: Update Blood from 0.0.25 to 0.0.28

Do this first: it can change the sizes in the tasks after it.

**Started on 2026-12-31** (commit `5480af5` and later edits). Run `git status` and `git diff` first, and go on from there. Do not undo that work.

**Read first:** `blood guide upgrading`

- [ ] Commit or put aside all other changes, so that this one can be undone alone.
- [ ] `blood update`, then read `UPGRADE.md` and `api-diff.txt` in `~/.blood/toolchains/v0.0.28/share/migrations/`.
- [ ] `blood pkg update` (changes only `package.lock`).
- [ ] `blood rewrite --to 0.0.28 --from 0.0.25` shows the changes. If they look right, run it again with `--apply`.
- [ ] Change `0.0.25` to `0.0.28` in `packaging/setup.sh` (`blood=`) and in two places in `README.md`.
- [ ] Go through "Limits of Blood 0.0.25" at the end of this file. Rename the heading, and turn a limit that is gone into a task.
- [ ] Run the finish gate and `offline.py`. Start `./proton_manager` and open each page once.

**Done when:** all checks pass and `git grep -n "0\.0\.25"` finds no line that still asks for the old version.

## Task 2: Make the program smaller

**Goal:** a smaller `proton_manager` that behaves the same and runs on the same Linux systems.

### What was measured (2026-12-31, Blood 0.0.25, `--opt=z --lto=full`)

The program is 7,937,128 bytes and is already stripped.

| Section | Bytes | What it is |
|---|---:|---|
| `.text` | 6,343,845 | code |
| `.blood_loc` | 562,753 | Blood's own data; the program loads it |
| `.rodata` | 556,803 | text and constants |
| `.blood_blame` | 366,919 | Blood's own data; the program loads it |

Code by package, from a build with `--symbols`:

| Package | Bytes | Used for |
|---|---:|---|
| `bsqlite` | 2,470,096 | one `SELECT` on the Lutris game list |
| `proton` (this app) | 1,264,214 | 125,878 of it is `src/i18n.blood` |
| `std` | 902,404 | |
| `ui` | 456,745 | the window |
| `http` and `tls` | 414,062 | downloads |
| `toml` | 156,528 | lsfg-vk profiles |
| `regex` | 152,773 | private details in reports |

### Rules for this task

- Make one change, then run the finish gate and `offline.py`. If anything fails or behaves differently, undo that change.
- `readelf -d proton_manager | grep NEEDED` must list no new library. Do not replace `bsqlite` with the system's SQLite.
- Do not use UPX or another packer.
- Do not remove `.blood_loc` or `.blood_blame` with `objcopy`: they are loaded sections (flag `A`), so the program may read them.
- Do not spend time on these; they were checked:
  - `strip`: the program is already stripped.
  - `.comment`: 68 bytes. There is no build-id section.
  - Linker flags: `blood build --help` offers none. `--opt=z` and `--lto=full` are already in use.

### Step 2.1: Keep a baseline

- [ ] Read `blood build --help` and `blood guide perf`. A newer Blood can have new options: try each one alone.

- [ ] Run the finish gate, then `cp proton_manager /tmp/baseline_bin`.
- [ ] Save the output of these commands:

```sh
stat -c%s proton_manager
size -A proton_manager
readelf -S proton_manager
readelf -d proton_manager | grep NEEDED
ldd proton_manager
```

- [ ] The normal program has no symbols. Build a second one to see the largest functions:

```sh
blood build --opt=z --lto=full --symbols -o /tmp/pm_sym
nm -S --size-sort /tmp/pm_sym | tail -n 25
```

`g_measure` is large in that list but takes no space in the file (it is in `.bss`).

### Step 2.2: Read the Lutris list without `bsqlite` (largest gain, hardest step)

About 2.4 MB of code goes away if no other code needs it. This is an estimate until it is built.

**Read first:** `rows` and `read_games` in `src/core/lutris_sqlite.blood`, `src/core/lutris_tests.blood`, and <https://www.sqlite.org/fileformat2.html>

Do it in four parts, each with its tests, and keep `bsqlite` in use until the last one:

1. Header, varints and one page of rows.
2. Child pages and overflow pages.
3. `sqlite_schema`, the order of the columns, and the filter of the query.
4. Damaged files, then the switch in `read_games` and the change in `package.blood`.

Lutris's `lutris/database/sql.py` sets no `journal_mode`, so a normal rollback journal is likely. Confirm it before you write code: check bytes 18 and 19 of a real `~/.local/share/lutris/pga.db` (1 = rollback journal, 2 = write-ahead log). If Lutris uses the log, the new reader must read `pga.db-wal` too. If that is too hard, stop here and leave `bsqlite` in place.

- [ ] Add `src/core/sqlite_read.blood`. It only reads, and only what this query needs:
      `SELECT id, name, directory, configpath FROM games WHERE installed = 1 AND runner = 'wine' AND configpath IS NOT NULL`
- [ ] Check the header: the first 16 bytes, the page size (the value 1 means 65536), the reserved bytes per page, and the text encoding (UTF-8 only).
- [ ] Read the table on page 1 (`sqlite_schema`) to find the first page of `games` and its `CREATE TABLE` text. Page 1 has a 100-byte file header before its page header.
- [ ] Take the order of the columns from the `CREATE TABLE` text. Never use fixed positions: Lutris adds columns over time. Allow quoted names and commas inside brackets.
- [ ] Walk the table: page type 5 has child pages, type 13 has rows. Read varints, serial types and overflow pages.
- [ ] Handle two special cases: an `INTEGER PRIMARY KEY` is stored as NULL and its value is the row ID; a row with fewer values than columns has the column's default, or NULL without one.
- [ ] Treat the file as untrusted. Check every offset, limit the depth, and refuse a page that was already visited. A damaged file gives the problem "`$path could not be read`", as now, and never a crash.
- [ ] If `pga.db-journal` is there and not empty, or `pga.db-wal` is there and you do not read it, report the same problem. Do not show old data.
- [ ] Use the new reader in `read_games`. Remove `rows`, `owned_text` and `owned_id`.
- [ ] In `package.blood`, move the `bsqlite` line from `deps` to `test_deps`. The tests use it to make test files.

**Tests, each comparing the new reader with `bsqlite` on the same file:**

- [ ] no games, one game, and 2,000 games (this needs child pages)
- [ ] a name of 10,000 letters (this needs overflow pages), and names with `é` and `日本語`
- [ ] a column added with `ALTER TABLE ... ADD COLUMN` after the rows
- [ ] games that are not installed, with another runner, or with a NULL `configpath`
- [ ] page sizes 512, 4096 and 65536
- [ ] keep "a damaged library is named and gives no trap", and add a real file cut at random places

### Step 2.3: Smaller translations

`src/i18n.blood` has one `m.insert(...)` call per word and language: 3,318 lines and 125,878 bytes of code.

- [ ] Change one language first. Replace its calls with a constant table, `const DE: [(str, str); N] = [...]`, in the form of `LANGUAGES` at the top of the file, and one shared loop that fills the `Map`.
- [ ] Build and compare the size. Change the other six only if the program got smaller; otherwise undo it.
- [ ] Do not read the words from files at run time: the app must work as one file.

### Step 2.4: Unused packages, code and data

Do one point at a time. Build and compare after each, and undo a change that saves nothing.

- [ ] **Packages:** for each `Dep` in `package.blood`, search `src/` and `main.blood` for its use. A search on 2026-12-31 found no direct use of `motion`; `ui` may need it, so remove it only if it is a `Dep` here and the build and tests pass without it.
- [ ] **Code:** run `blood lint` and remove what it reports as unused.
- [ ] **Standard library:** replace a package with `std` only if every edge case is the same. Keep `toml` (it keeps comments), `regex` (private details), `tar`, `xz`, `http` and `tls`.
- [ ] **Window and commands:** both are in one program, so the window code cannot be left out of the commands. A second program would add size: do not make one.
- [ ] **Embedded data:** list the largest constants with `nm -S --size-sort /tmp/pm_sym | grep -i ' r ' | tail -n 25`. All of `.rodata` is only 556,803 bytes, and 34,314 of it are the shaders of `ui`. Change only what is over 20 KB and belongs to this app. A file that is missing at run time must never stop the app.
- [ ] **`@derive`:** there are 56 in `src/`. Remove a name such as `Show` that nothing uses, tests included. Keep it if `blood test` or `blood check` then fails.
- [ ] **Generic functions:** find copies of one function for several types: `nm -S --size-sort /tmp/pm_sym | grep ' t ' | tail -n 200`. Join them only if the types stay clear and the behavior is the same.

### Step 2.5: Compare and report

- [ ] Run both programs with `--version`, `help`, `launchers --json`, `list --json` and `cache --json`. The output must be the same.
- [ ] Run `packaging/wgpu.sh target/wgpu` once, then `packaging/measure.py "what changed"`. Memory, processor time and start time must not get clearly worse.
- [ ] Open the window and look at each page, in English and in Japanese.
- [ ] Remove `/tmp/baseline_bin` and `/tmp/pm_sym`.
- [ ] Finish with this report:

| | Before | After | Change |
|---|---:|---:|---:|
| With symbols (`--symbols`) | | | |
| Normal program (stripped) | | | |
| `.text` | | | |
| `.rodata` | | | |

  Under it: each change with the bytes it saved, then the results of `ldd`, `blood test`, `offline.py` and the look at the window.

## Features to add

Tasks 3 to 40 cover two checklists: ideas for this app, and the features of ProtonPlus. The list "Where each checklist item is" near the end has every line of both.

- **Check first** in a task means that nobody has confirmed the fact yet. Do that step before you write code. If the feature is already there, remove the task and write no code.
- A task in parts (A, B, C) is done one part at a time. Each part must pass the finish gate alone.
- **Owner first** means: ask the owner the question in the task, and do not start without the answer.

### Task 3: Computer details in the bug report (easy)

**Goal:** the report on the System page also shows the kernel, processor, memory, graphics card with driver, desktop, and Wayland or X11.

**Read first:** `report`, `report_of`, `protondb_report` and `distribution` in `src/core/help.blood`; `graphics` in `src/core/system.blood`

- [ ] Add a function `computer()` in `help.blood` that returns `Vec<str>`, one fact per line:

| Fact | Source |
|---|---|
| Kernel | `/proc/sys/kernel/osrelease` (`protondb_report` already does this) |
| Processor | the first `model name` line in `/proc/cpuinfo`; ARM often has none, so leave it out |
| Memory | `MemTotal` in `/proc/meminfo`, in GB |
| Graphics | `proton.core.system.graphics()` |
| Desktop | the variable `XDG_CURRENT_DESKTOP` |
| Session | the variable `XDG_SESSION_TYPE` |

- [ ] Leave out a fact that cannot be read. Never fail because of one.
- [ ] Give the lines to `report_of` as a new argument, and put them after the first line. They must go through `shared(...)`, which removes private details.
- [ ] `graphics()` starts programs, so `report` now needs `std.sys.Process`. Add it to the callers if `blood check` asks for it.

**Test:** in `help_tests.blood`, give `report_of` made-up facts, one of them with the user's name in it. The facts are in the report and the name is not.

### Task 4: `check`, `report` and `sync` on the command line (easy, after task 3)

**Goal:** `proton-manager check` prints the system check, and `proton-manager report` prints the bug report. This helps when the window does not open.

**Read first:** `HELP`, `run`, `Row` and `print` in `src/cli.blood`; `read_system` in `src/jobs.blood`; `docs/context/decky.md`

- [ ] `check`: one line per check with `ok` or `!`, the name and what was found, then the problem and the command that fixes it. Use the words from `proton.i18n`.
- [ ] `check --json`: a list of objects with `name`, `ok`, `found`, `problem` and `fix` (`null` if there is none). `name` and `problem` are the keys, not translated text.
- [ ] `report`: prints `proton.core.help.report(...)`. It has no `--json`.
- [ ] `sync`: loads the release lists of all tools of the launcher again, with the same function as `list TOOL`. One failure does not stop the others; the exit code is then 1.
- [ ] `version`: the same as `--version`.
- [ ] Add all four to `HELP`. Add `check` to the condition for `--json` in `run`, and to its error text.
- [ ] Do not change the output of any other command: the Decky plugin reads it.

**Tests:** in `offline.py`, copy `test_commands_for_other_programs_print_json`. `check --json` gives a list that is not empty, `report` starts with "Proton Manager", and `report --json` fails.

### Task 5: Shader caches (medium)

**Goal:** the System page lists the shader cache of each Steam game with its size, and can delete one.

**Read first:** `leftovers` and `remove_leftover` in `src/core/cleanup.blood`; `cleanup_card` in `src/ui/system.blood`; "Adding a button that does slow work" above

The caches are in `steamapps/shadercache/<App ID>` in each Steam library. `scan.steam_libraries(root)` gives the libraries.

- [ ] In `cleanup.blood`, add `shader_caches(root) -> Vec<str>`: the folders in `shadercache` whose name is only digits and not `0`. Skip links.
- [ ] Add `remove_shader_cache(root, path)`. It fails unless `shader_caches(root)` contains exactly this path. It also fails while `processes.game_running()` or `processes.running(launcher)` is true, so pass the launcher in, or check that in the job.
- [ ] Add the message, job and report. Get the size with `install.size_of`. Sort by size, the largest first.
- [ ] Show the game's name when it is known, else the App ID.
- [ ] Before deleting, ask twice, and say: "The game builds these files again. It can stutter at first."
- [ ] Only for Steam. No "delete all" button.

**Tests:** only number folders are found; a path outside `shadercache` is refused; `compatdata` stays as it was; nothing is deleted while Steam runs.

### Task 6: Install Windows components with Protontricks (medium)

**Goal:** the user can install Visual C++, .NET, DirectX, Media Foundation or a missing DLL in one Steam game's prefix, see what Winetricks installed there, and open Wine's own uninstaller.

**Read first:** `help_page` in `src/ui/editor.blood`; `Run` and `start` in `src/core/runner.blood`; `WRAPPERS` and `install_wrapper` in `src/core/system.blood`; the cause `log_dll` in `src/core/help.blood`

The commands, from the Protontricks README:

| Use | Command |
|---|---|
| Install | `protontricks <App ID> <component>` |
| List what is installed | `protontricks <App ID> list-installed` |
| Wine's uninstaller | `protontricks -c "wine uninstaller" <App ID>` |
| Flatpak | `flatpak run com.github.Matoking.protontricks` in place of `protontricks` |

**Part A: find and start it**

- [ ] **Check first:** run the three commands on a real game. `list-installed` belongs to Winetricks; confirm its output.
- [ ] Find `protontricks` in `PATH`, else the Flatpak. If neither is there, make the buttons grey and show how to install it.
- [ ] Show the buttons only for Steam games that have a prefix.
- [ ] Give each word as its own argument. Never build a shell command from text.

**Part B: the list of components**

- [ ] A constant list with a name and a Winetricks word: `vcrun2022`, `d3dx9`, `d3dcompiler_47`, `dotnet48`, `mf`. Confirm each word with `winetricks list-all`.
- [ ] Before the start, show the prefix that will change and offer the existing backup. Ask twice.
- [ ] Refuse while `processes.in_use(prefix)` is true.
- [ ] Show the installed components after a click on a button, not each time the editor opens.

**Part C: from the log**

- [ ] Show the button beside the `log_dll` cause too.

**Tests:** the arguments for the normal program and the Flatpak; a component that is not in the list is refused; no button for Lutris or without a prefix.

### Task 7: Size of a game's prefix (easy)

**Goal:** the prefix card in the game editor shows how much space the prefix takes.

**Read first:** `prefix-card` in `src/ui/editor.blood`; the job `Sizes` in `src/jobs.blood`; `s.sizes` in `src/state.blood`; `size_text` in `src/state_tools.blood`

- [ ] When the editor of one game opens and the prefix exists, put `.Sizes { folders: [prefix] }` in the outbox. The result is already stored in `s.sizes`.
- [ ] Show `size_text(...)` in the card once the size is known. Show nothing before that.
- [ ] Measure again after a reset or a restore.

**Test:** in `state_tests.blood`, opening the editor asks for the size once; without a prefix it does not ask.

### Task 8: Warn about two tools with the same name (medium)

**Goal:** when two folders in `compatibilitytools.d` give themselves the same name, the app says so, because the name no longer tells which one a game uses.

**Read first:** `read_name` in `src/core/scan.blood`; `tool_folders` in `src/core/changes.blood`; `status` handling in `src/core/status.blood`

- [ ] Add a function that groups the installed tool folders of one Steam launcher by `read_name` and returns the groups with more than one folder.
- [ ] Count a folder and a link to it as one: compare `paths.canonicalize`.
- [ ] Show a warning on the System page with the name, the folders, and the games that use the name.
- [ ] Only show it. Do not rename or edit a tool: the user can remove one with **Uninstall**.

**Tests:** two folders with one name; a link to the same folder; a folder without `compatibilitytool.vdf`.

### Task 9: Save and load the setup of all Steam games (medium)

**Goal:** one JSON file with the Proton version and launch options of every Steam game, for a new computer.

**Read first:** `Profile`, `export` and `import` in `src/core/profiles.blood`; `Snapshot` in `src/core/history.blood`; `Edit` and how it is applied in `src/core/changes.blood`; `is_shortcut` in `src/core/shortcuts.blood`

- [ ] File format: `{"format": 1, "games": [{"app_id": 570, "name": "Dota 2", "tool": "GE-Proton10-20", "options": "..."}]}`. `tool` and `options` can be `null`.
- [ ] Save with `store.save`. Leave out non-Steam games: their IDs differ on each computer.
- [ ] Loading treats the file as untrusted. Use the same checks as `profiles.import`, and refuse another `format`.
- [ ] Before anything changes, show a list: game, old and new version, old and new options. Leave out games that are not installed, and mark versions that are not installed.
- [ ] Apply through `changes.blood`, like any other change, so that it waits while Steam runs and is kept in the history.
- [ ] Say in the window that launch options can hold private text.

**Tests:** save then load gives the same setup; a damaged file changes nothing; a game that is not installed is skipped.

### Task 10: Compare the speed of Proton versions with MangoHud (hard, in parts)

**Goal:** read the logs of MangoHud, and show average FPS, 1% low and frame pacing for each run of a game.

**Read first:** the MangoHud parts of `src/core/overlay.blood` (search `HUD`)

**What a log looks like** (from `src/logging.cpp` of MangoHud): line 1 names the system columns (`os,cpu,gpu,...`), line 2 has their values, line 3 names the data columns, and each line after it is one sample:

```text
fps,frametime,cpu_load,cpu_power,gpu_load,cpu_temp,gpu_temp,gpu_core_clock,gpu_mem_clock,gpu_vram_used,gpu_power,ram_used,swap_used,process_rss,cpu_mhz,elapsed
```

`frametime` is in ms: confirm it with a real log. With `log_versioning` there are extra lines first, so look for the line that starts with `fps,`.

**Part A: the numbers.** Add `src/core/speed.blood`. It reads text and touches no window.

- [ ] Find `frametime` by its name in the header line, not by position.
- [ ] Average FPS = 1000 × number of frames / sum of the frame times.
- [ ] 1% low = 1000 / the average of the slowest 1% of the frame times, with at least one frame.
- [ ] Frame pacing = the average difference between one frame time and the next, in ms.
- [ ] Skip a line that is damaged or has a frame time of 0 or less. Read at most 64 MB.
- [ ] Tests: frame times 10, 10, 10, 20 give 80 FPS, a 1% low of 50, and a pacing of 3.3 ms. Also an empty log, one frame, and another column order.

**Part B: turn logging on.**

- [ ] A switch in the editor sets `output_folder` (a folder of this app), `log_duration=60` and `log_interval=0` in `MANGOHUD_CONFIG`, through the functions in `overlay.blood`. `log_interval=0` logs every frame.
- [ ] Say in the window: press Left Shift + F2 in the game to start the log.
- [ ] Turning it off removes only these three entries.

**Part C: show and keep the runs.**

- [ ] Save date, Proton version, launch options and the numbers with `store.save`. Keep at most 50 runs per game.
- [ ] Show them in a table, so that runs before and after a change can be compared. Do not say that one version is better after one run.

**Part D: export.** A button saves the runs of one game as CSV. Leave out launch options: they can hold private text.

### Task 11: lsfg-vk: edit and delete profiles, and half precision (medium)

**Read first:** `Profile`, `store` and `with_profile` in `src/core/lsfg.blood`; `src/core/lsfg_tests.blood`

- [ ] Edit: `store` already changes a profile that has the same name. **Check first** whether the window offers this for an existing profile, and add only what is missing there.
- [ ] Delete: add a function that removes only the chosen `[[profile]]` part. All other lines and comments stay. Ask twice, and name the games that use the profile.
- [ ] Half precision: a switch for `allow_fp16` in the `[global]` part. It counts for all profiles, so say that beside it.

**Tests:** the other profiles and the comments stay the same; deleting the last profile leaves a file that `load` can read; the switch keeps the comment on its line, and works when the key is missing.

### Task 12: Add this app to Steam (hard, can damage a file, in parts)

**Goal:** a button adds Proton Manager to Steam as a non-Steam game, so that it opens in Game Mode.

**Read first:** all of `src/core/shortcuts.blood`, which can only read today; `save_all` in `src/core/store.blood`

- [ ] **Part A:** a function that turns the parsed file back into bytes, with no button. Test: read then write gives exactly the same bytes, for every example in the tests. If the parser drops anything, keep it first. Stop here if this test cannot pass.
- [ ] **Part B:** a function that adds one entry. Do nothing if an entry with the same program is there. Test: the other entries keep their bytes.
- [ ] **Part C:** the button. Never write while Steam runs. Keep a backup of `shortcuts.vdf`. For the AppImage, use the path in the variable `APPIMAGE`, not the temporary folder.

### Task 13: Press F1 for help (easy)

**Read first:** the `v.key(...)` lines in `src/ui.blood`; how `src/ui/tools.blood` opens the release notes page

- [ ] Find the name of the F1 key in the `ui` package. If it has none, use Ctrl+H.
- [ ] Add a message that opens the README of this project in the browser, in the same way as the release notes.
- [ ] Add a "Help" button in the "About" part of the settings, for the mouse and the controller.

**Test:** the key gives the message, and the message puts one "open" job in the outbox.

### Task 14: Uninstall all versions of one tool (easy)

**Read first:** `uninstall` in `src/state_tools.blood` and in `src/core/changes.blood`; `tool_row` in `src/ui/tools.blood`

- [ ] Add a "Remove all versions" button for a tool with more than one installed version.
- [ ] Before it asks, show the number of versions, and the games that use one of them.
- [ ] Leave out locked versions and versions that a game uses, and say so.
- [ ] Remove each one with the existing `changes.uninstall`. If one fails, go on and name it at the end.

**Tests:** a used and a locked version stay; a failure does not stop the others.

### Task 15: Free disk space (easy)

**Goal:** the System page shows the free space, and an install that cannot fit stops before the download.

- [ ] Look for a function for free space in `blood guide std`. If there is none, run `df -B1 --output=avail,target <folder>` through `std.sys.Process` and read line 2.
- [ ] Show the free space for each Steam library and for the cache folder.
- [ ] Before a download, compare with three times the size of the archive (the archive and its unpacked files). If there is less, show both numbers and do not start.
- [ ] If the free space is unknown, install as now.

**Tests:** normal output, damaged output, and a folder with a space in its name.

### Task 16: More facts about the computer (medium, after task 3)

**Read first:** `cards_of` and `graphics` in `src/core/system.blood`; `computer()` from task 3

Add these to `computer()`, and show the same lines in a "Computer" part of the System page, read once by a job:

| Fact | Source |
|---|---|
| Processor type | `uname -m` |
| Instruction level | `flags` in `/proc/cpuinfo`: v3 needs `avx2`, `bmi1`, `bmi2`, `fma`, `f16c`, `movbe`, `abm`; v4 also needs `avx512f`, `avx512bw`, `avx512cd`, `avx512dq`, `avx512vl` |
| Vulkan version | `apiVersion` in `vulkaninfo --summary` |
| Mesa or NVIDIA driver | `driverName` and `driverInfo` in the same output |
| Storage type | `/sys/block/<disk>/queue/rotational`: 1 = hard disk, 0 = SSD |
| Battery | `capacity` and `status` in `/sys/class/power_supply/BAT*` |
| Gaming tools | the wrappers that `system.look` already finds |

- [ ] Leave out a fact that cannot be read, such as the battery of a desktop computer.
- [ ] Two different drivers for one graphics card in `vulkaninfo` (such as RADV and AMDVLK) give a note, not an error.

**Tests:** text of `/proc/cpuinfo` for v2, v3 and v4; `vulkaninfo` with one card, two cards and two drivers.

### Task 17: Offer only builds that the processor can run (medium, after task 16)

**Read first:** `Arch`, `variant_spec` and `select_variant` in `src/core/releases.blood`

- [ ] **Check first** how the `x86_64_v3` builds are shown now. They are `default: false`.
- [ ] On a processor without v3, make these builds grey, with the reason. Do not hide versions that are installed.
- [ ] If the level is unknown, offer everything, as now.

**Tests:** a v2 processor, a v3 processor and an unknown one.

### Task 18: A list of all prefixes (medium)

**Goal:** one part of the System page lists every prefix with its game, launcher, size and type (32 or 64-bit).

**Read first:** `is_prefix`, `leftovers` and `cleanup_card`'s job in `src/core/cleanup.blood` and `src/jobs.blood`; `in_use` in `src/core/processes.blood`

- [ ] Take the prefixes from the games that the app already knows (`game.prefix`). Several games can share one prefix: show one row with all their names.
- [ ] Type: the first lines of `system.reg` in the prefix have `#arch=win64` or `#arch=win32`. Without that line, show nothing.
- [ ] Sizes come from the job `Sizes`, after a click on "Show sizes": this can take long.
- [ ] Buttons: open the folder, and open the game's editor, which already has backup, restore and reset.
- [ ] Mark a prefix that is in use now, and make its buttons for changes grey.

**Tests:** a shared prefix is one row; both types; a missing `system.reg`.

### Task 19: Copy a prefix (medium)

**Goal:** copy one game's prefix to another Steam game, for example to try something.

**Read first:** `can_replace`, `back_up`, `restore` and `is_prefix` in `src/core/cleanup.blood`

- [ ] Build it from what is there: back up prefix A, then restore that archive into prefix B. Do not write a second copy function.
- [ ] Refuse if A or B is in use, if `can_replace` is false for B, or if A and B are the same folder.
- [ ] Back up B first if it exists. Ask twice, and name both games.

**Tests:** A stays the same; B gets A's files; a refusal changes nothing; B's backup exists.

### Task 20: Find and repair prefix problems (medium)

**Read first:** the job `FixPrefix` in `src/jobs.blood`; `reset` in `src/core/cleanup.blood`

- [ ] Check four things: `drive_c` is there, `system.reg` is there and not empty, `dosdevices/c:` points to `drive_c`, and the user can write to the folder.
- [ ] Show each problem in the prefix card, in words.
- [ ] Repair only the link `dosdevices/c:`, by making it again. For the others, offer the existing "Back up and reset". Never change the owner or the rights of files.

**Tests:** one for each problem, and a healthy prefix that gives none.

### Task 21: Edit DLL overrides (easy)

**Read first:** the functions around `WINEDLLOVERRIDES` in `src/core/options.blood`

- [ ] **Check first** what the editor offers now. The code already reads and writes the entries.
- [ ] Add a list with one row per entry: name, order (`n,b`, `b,n`, `n`, `b` or off), and a remove button.
- [ ] A name may have letters, digits, `_`, `-` and `.` only. Refuse `;`, `=`, quotes and spaces.
- [ ] Do not touch entries that OptiScaler added.

**Tests:** add, change and remove keep the other entries; a bad name is refused.

### Task 22: Shader caches: clean several, and back up (medium, after task 5)

- [ ] Add a box to choose each cache, a "Choose all" button, and "Delete chosen" with the total size. Ask twice.
- [ ] Mark a cache whose game is not installed as "unused", and one over 5 GB as "large".
- [ ] Back up one cache with the same `pack` function as the prefix backup.
- [ ] After deleting, say how much space is free again. Count only what was really deleted.

**Tests:** only the chosen ones go; one failure does not stop the others, and is not counted.

### Task 23: Check Gamescope options against the installed version (medium)

**Read first:** the list of options at the top of `src/core/overlay.blood`; `screen_page` in `src/ui/editor.blood`

- [ ] Run `gamescope --help` once in a job. It can write to stderr, so read both outputs.
- [ ] Collect all words that start with `-`. Make an option grey if its long name is not there, and say "Your Gamescope does not have this option".
- [ ] If Gamescope is missing or the text has no options, change nothing.
- [ ] **Check first** whether FSR sharpness (`--sharpness`) is in the window. Add it if not.

**Tests:** a short help text with and without one option; empty text.

### Task 24: Player reports by distribution and graphics card (hard)

**Read first:** all of `src/core/community.blood`; its tests

- [ ] **Check first** what one report in the archive holds: look at `systemInfo` in a real one. Write the fields down here before you go on.
- [ ] While counting, also count per graphics maker (AMD, NVIDIA, Intel) and per distribution family. Keep only counts, no text of players.
- [ ] Keep the time of the newest report of each game, and show it.
- [ ] Add a choice: "All" or "Like my computer". With fewer than 5 reports, show "All" and say why.
- [ ] The saved file gets new fields. A file without them must still load.

**Tests:** a report without `systemInfo`; an old saved file; the choice with 4 and with 5 reports.

### Task 25: More about anti-cheat (easy)

**Read first:** `src/core/compat.blood`

- [ ] **Check first** which fields the downloaded list has for one game: the names of the anti-cheats, a link, and a date.
- [ ] Show on the game's page: the name (such as Easy Anti-Cheat or BattlEye), the status, the date and the link to the source.
- [ ] Open only `https` links.
- [ ] If the date is older than a year, add "This may be out of date".
- [ ] Say that an anti-cheat that supports Linux works only if the game's developer turned it on.

**Tests:** a game with two anti-cheats, without a date, and with an `http` link.

### Task 26: Signatures of downloads (needs a check first)

- [ ] **Check first:** open the newest release of each source in `src/core/releases.blood` and note which ones publish a signature (`.sig`, `.asc`, `.minisig`). Write the result here.
- [ ] If none does, remove this task. SHA-256 sums are already checked.
- [ ] If one does, the key must be inside this app. Never download the key from the same place as the file. Use a tested library and no code of your own for the cryptography, and ask the owner before you add a package.
- [ ] A wrong signature stops the install. A missing one does not, unless that source always has one.

### Task 27: Repair tools with the same name (hard, after task 8)

**Goal:** give a tool folder its own internal name, and move the games that should use it.

- [ ] Show a preview first: the file `compatibilitytool.vdf`, the old and the new name, and the games that change.
- [ ] The new name is the name of the folder. Refuse if another tool has it.
- [ ] Only while Steam is closed. Back up the file first.
- [ ] Order: write a small file with the plan, change the tool, change the games through `changes.blood`, then delete the plan. At the next start, a plan that is still there offers "Continue" or "Undo".
- [ ] Do not follow a link out of `compatibilitytools.d`.

**Tests:** a stop after each step can be continued and undone; a refused name changes nothing.

### Task 28: Pause, order and schedule downloads (medium, in parts)

**Read first:** `start_next`, `queued` and `cancel` in `src/state_tools.blood`; `src/core/download.blood`

- [ ] **Part A:** "Pause" stops the running download like "Cancel" but leaves it in the queue. The part on disk stays, so "Continue" goes on from there.
- [ ] **Part B:** "Up" and "Down" buttons for downloads that wait.
- [ ] **Part C:** "Start at" with an hour. It works only while the app is open: say so.
- [ ] **Part D:** two downloads at the same time. Unpacking and changes to launcher files stay one at a time, and the speed limit counts for both together. Do this last, and only if it is clearly faster.

**Tests:** pause then continue keeps the order; cancel after pause removes the part; the queue does not start while it is paused.

### Task 29: How often to look for updates (easy)

**Read first:** `AUTO_UPDATE_TICKS` in `src/state.blood`; `src/core/settings.blood`; `draw_settings` in `src/ui/settings.blood`

- [ ] Add a setting with "Every hour" (as now), "Every 6 hours" and "Every day". An unknown value in the file counts as every hour.

**Tests:** each value gives the right time; an old settings file loads.

### Task 30: Controller settings (medium)

**Read first:** `src/core/gamepad.blood`

- [ ] A setting that swaps the confirm and back buttons, for Nintendo controllers. Change it in one place, where a button becomes a message.
- [ ] **Vibration, check first:** the app may only read the controller. Vibration needs write access to `/dev/input/event*`. If that needs a new right, remove this step and write why.

**Test:** the swap changes only these two buttons.

### Task 31: Decky: install updates by itself (medium)

**Read first:** `docs/context/decky.md`; `_check` and `update` in `integrations/decky/main.py`; `integrations/decky/src/index.tsx`

- [ ] A switch in the panel, off at first: "Install updates when no game runs".
- [ ] After a check finds updates, install them only if no game runs. Otherwise try again at the next check.
- [ ] Show each tool with its result, and the reason if one failed. A message appears when all are done.
- [ ] **Check first** whether the panel can say that Steam must restart. If not, add a line and a button that asks first.
- [ ] Run `cd integrations/decky && npm test && npm run build`.

**Tests:** in `test_main.py`: switch off, a game runs, no game runs, one of two updates fails.

### Task 32: Storage overview (easy, after tasks 5, 15 and 18)

- [ ] One part of the System page with a line each for tools, prefixes, shader caches, backups and the app's cache, plus the free space. Measure after a click.
- [ ] Do not count links twice. Each line opens the part where the user can clean up.

### Task 33: "Fix my game" button (medium, after tasks 6 and 20)

**Goal:** one button runs the checks that are already there and lists what to do.

**Read first:** `help_page` in `src/ui/editor.blood`; `src/core/help.blood`; `src/core/status.blood`

- [ ] Run in this order: game status, system check, prefix check (task 20), Proton log, anti-cheat status, player reports. Leave out what is turned off in the settings.
- [ ] Show one list: found, what it means, and the existing fix button. Never fix without a click.
- [ ] Say what a fix changes before it runs. Backup and "last working setup" stay as they are.
- [ ] Keep a list of what was done with `store.save`, and add it to the bug report through `shared(...)`.
- [ ] After a fix, ask the user to start the game, and show the log result after it.

**Tests:** nothing found; two problems; a check that fails does not stop the others.

### Task 34: Better recommendations (medium)

**Read first:** `recommend` in `src/editor.blood`; `recommended` in `src/core/system.blood`; `best` in `src/core/community.blood`; `src/core/history.blood`

- [ ] Order: the last setup that worked for this user, then the player reports, then today's choice. Only installed versions.
- [ ] Show the reason in one sentence, with numbers: "14 of 16 players said it works".
- [ ] After the user tried one, ask "Did it work?" and save the answer on this computer only. A "No" is not offered again for this game and version.
- [ ] Never change the game before the user clicks, and keep the way back.

**Tests:** each of the three sources; no reports; a "No" answer.

### Task 35: Flathub package (large, owner first)

**Question for the owner:** do you want a Flatpak? It needs wide access to the launchers' folders, and starting host programs needs `flatpak-spawn --host`, which Flathub may refuse.

- [ ] If yes: list each folder and program that the app uses, and give the smallest rights for them.
- [ ] Test all launchers in the Flatpak before you send it to Flathub.

### Task 36: Try several Proton versions (hard, owner first)

**Question for the owner:** may the app start a game again and again? This can trouble online games, so the task below lets the user start each one.

- [ ] The user chooses 2 to 5 installed versions. The app saves the current setup first.
- [ ] For each version: set it, wait until the user starts and closes the game, then ask "Did it work?". Steam must be closed for each change.
- [ ] Refuse games with anti-cheat.
- [ ] Take the speed from task 10 if logging is on. Mark each result as "measured" or "your answer".
- [ ] "Stop" and a crash of the app both put the first setup back: keep it in a file until the end.

**Tests:** stop at each step gives the first setup back; a game with anti-cheat is refused.

### Task 37: Power profiles (medium, owner first)

**Question for the owner:** the app never changes the system today. May it use `powerprofilesctl`, which needs no administrator?

- [ ] If yes: in the game's launch options, offer `powerprofilesctl launch -p performance -- %command%`. The profile ends with the game, so nothing must be put back.
- [ ] Show it only if `powerprofilesctl list` has that profile. Offer `power-saver` in the same way.
- [ ] TDP needs administrator rights: do not build it. On a Steam Deck, point to Steam's own setting, which also has the refresh rate.

### Task 38: Shared game setups (large, owner first)

**Question for the owner:** who checks what players send? This plan needs no server, but it needs a person.

- [ ] A public GitHub repository has one JSON file per App ID, in the format of task 9, plus Proton version, graphics card, driver and date.
- [ ] The app downloads one file when the user asks, through `download.blood`, and shows it with the preview of task 9.
- [ ] Treat launch options as dangerous: they can start any program. Accept only options and variables that `src/core/options.blood` knows, and refuse the rest.
- [ ] "Share" copies the JSON without private details and opens a new issue in the browser. The app sends nothing by itself.
- [ ] Votes and reports of broken setups are GitHub reactions and issues. Show the date, and a warning after a year.

**Tests:** an unknown program in the options is refused; private details are not in the copied text.

### Task 39: The same setup on two computers (easy, after task 9, owner first)

**Question for the owner:** is a file in a folder enough? A real sync needs accounts.

- [ ] The user chooses a folder that another program syncs, such as Syncthing. "Save" and "Load" use the file of task 9 there.
- [ ] Never load by itself. Show the preview, and the date and computer name of the file. The name is only a word that the user types.

### Task 40: Confirm the rest of the checklists (easy, no code)

**Goal:** no item is left with "Task 40 (confirm)" in the list below.

- [ ] Take one item. Search for it: `git grep -niE "word" -- src README.md`. Then look in the window.
- [ ] If it is there, move it to "There".
- [ ] If it is missing, write a new task with **Goal**, **Read first**, steps and **Tests**, like the others, and put its number in the list.
- [ ] If it is part of a task that exists, add a step there.
- [ ] Do not write code in this task.

## Not planned

- GitHub token: decided, see the end of this file. A GitLab token has the same reasons against it, so ask the owner first.
- Updates while the app is closed: against "Nothing runs beside a game" in `README.md`. Task 31 does it in Decky, which runs anyway.
- The Rust folder structure in the first checklist: this app is written in Blood and has its own structure.
- Meta Package Manager: the work is in that project. The commands with `--json` are ready for it.

## Where each checklist item is

Every line of the two checklists is here once. "There" means that `README.md` or the code has it: do not build it again.

### First checklist: ideas for this app

**1. ProtonDB**

- There: rating beside each game; launch options from players; results for kinds of Proton; link to the reports
- Task 24: filter by distribution and hardware; date of the latest report; known workarounds, as far as the reports have them

**1. Troubleshooting**

- There: rules for common launch failures; Vulkan problems; fix with one click after a question; way back to the last working setup
- Task 6: missing dependencies
- Task 20: broken or missing prefixes; permission problems
- Task 33: DXVK problems in the list; what a fix changes; record of what was done
- Task 34: other Proton versions and variables to try

**1. Prefix manager**

- There: backup; restore; open the folder; delete unused prefixes
- Tasks 7, 18: size
- Task 18: browse; 32 or 64-bit; which game uses it; warning when in use
- Task 19: clone
- Task 6: installed Windows components
- Task 20: repair

**1. Performance profiles**

- There: save Gamescope settings; presets for a game (profiles); graphics card options
- Task 10: save FPS and frame times; compare versions; compare before and after; average FPS; 1% low; frame pacing; export
- Task 37: processor settings

**1. Recommendations**

- There: recommend an installed tool; consider the graphics card; try without losing the old setup
- Task 17: consider the processor
- Tasks 24, 34: consider reports, distribution and earlier success
- Task 34: explain why; record feedback

**2. Dependencies and DLLs**

- There: missing DLL found in the log
- Task 6: DLLs; Visual C++; DirectX; .NET; Media Foundation; list per game; remove; Protontricks; show the prefix first
- Task 21: DLL overrides

**2. Shader caches**

- Task 5: browse by game; sizes; clean one; warning about stutter
- Task 22: unused caches; clean all; backup; large caches; space saved

**2. Gamescope**

- There: on and off; output resolution; rendering resolution; filters; frame limit; refresh rate; HDR; saved in profiles; preview of the command
- Task 23: FSR sharpness; check against the installed version

**2. Anti-cheat**

- There: whether it works on Linux
- Task 25: Easy Anti-Cheat; BattlEye; others; extra setup; link; date; old information; support is not the same as turned on

**2. Backup and sharing**

- There: export and import profiles (version, options, variables, Gamescope)
- Task 9: several games; validation; preview; private data
- Task 38: packages to share

**3. Hardware**

- There: graphics card; gaming tools
- Task 3: processor; graphics driver; kernel; desktop; Wayland or X11; memory
- Task 15: free disk space
- Task 16: instruction set; Vulkan version; Mesa version; NVIDIA version; storage type

**3. Diagnostics**

- There: Vulkan; 32-bit libraries; missing packages with the command; report to copy
- Task 16: conflicting drivers
- Task 4: report without the window
- Task 40 (confirm): DXVK; VKD3D; Wine dependencies; Flatpak rights; library rights

**3. System optimization**

- Task 37: performance; battery; handheld; settings go back by themselves; explain; ask first; check for support
- Task 40 (confirm): low memory; integrated or dedicated graphics card as a profile (`DRI_PRIME` is there)

**4. Downloads and tools**

- There: continue a download; SHA-256; mirror; queue; speed limit; unused tools; tools that games use; several versions; release notes; temporary files are removed; a failed replacement puts the old folder back
- Task 28: parallel; pause; schedule
- Task 26: signatures
- Task 8: duplicates
- Task 40 (confirm): removing a tool that a game uses is stopped

**5. Handheld**

- There: controller; dialogs for the controller; Decky plugin; game profiles; resolution and refresh rate through Gamescope
- Task 12: Game Mode shortcut and Big Picture
- Task 16: battery
- Task 31: updates while idle
- Task 32: storage overview
- Task 37: TDP: not planned, with the reason; hide what the device cannot do
- Task 40 (confirm): its own layout for small screens; help for handheld problems

**6. Community setups**

- Task 38: publish; download; submit; vote; report broken ones; version; hardware; success rate; revisions (git history); check before import; share without a name (a GitHub account is needed, so the account name shows); moderation; old setups

**7. Automatic testing**

- Task 36: temporary setup; other versions; success or failure; FPS; compare; put the first setup back; best result; stop; no online games; measured or estimated
- Not planned: start time: the app cannot see when a game is ready

**8. Roadmap**

- Covered above: all items; sync between computers is Task 39

**9. Fix My Game**

- Task 33: choose a game; look at the setup; version; drivers; logs; known problems; rules; backup; approve each fix; apply; check the result; way back; report

**10 to 12. Structure and principles**

- Rules: the principles are in "How to do a task from this file" and in `AGENTS.md`
- Not planned: the Rust folder structure

### Second checklist: ProtonPlus

**1. Tools**

- There: install; update; uninstall one; categories; installed list; versions; a certain version; newest stable; previews and nightly builds; both side by side; update one or all; look for new versions; missing GE-Proton versions; links; niche and legacy filter
- Task 14: uninstall all versions
- Task 17: filter by processor
- There, all 24: Proton-GE, Proton-CachyOS, DW-Proton, Proton-Wineland, Proton-EM, Luxtorpeda, Proton-Tkg, Proton-RTSP, TinkerGame, Rosemary, Proton-Anime, Proton-HEVC, Boxtron, Roberta, Wine-Vanilla, Wine-Staging, Wine-Proton, Wine-Staging-Tkg, DXVK, DXVK Sarek, DXVK GPL+Async, VKD3D-Proton, VKD3D-Lutris, SteamTinkerLaunch

**2. Launchers**

- There: Steam; Lutris; Heroic; Bottles; Faugus; WineZGUI; Proton-Autogen; native, Flatpak and Snap

**3. Steam games**

- There: installed games; tool of each game; change it; certain versions; launch options with search; variables before and arguments after the command; edit; preview; apply; Steam restart; several games: tool and options; default tool
- Task 12: shortcut to this app
- Task 40 (confirm): choose between Steam accounts; preview for each of several games

**4. Launch options**

- There: ESync; FSync; NTSync; WineD3D; Direct3D; DXVK; VKD3D; graphics card; log; FPS limit; shader cache; HDR; Wayland; FSR 4; OptiScaler; D7VK; D8VK; controller; Wine and Proton; Gamescope
- Task 40 (confirm): FSR 4 version; options shown by tool and version

**5. Lutris**

- There: games; open in Lutris; change the version; graphics; synchronization; Gamescope; open folders; missing GE-Proton versions
- Task 40 (confirm): native games and emulators; system settings; variables; runner options; use the inherited value again; default runner; open the prefix

**6. Other launchers**

- There: Heroic: Epic, GOG, Amazon and sideloaded games, runner, start; Faugus: games, runner, start; Bottles: programs, runner, start
- Task 40 (confirm): Faugus: use the default runner; Bottles: programs in groups

**7. OptiScaler**

- There: install; update; remove; look for new versions
- Task 40 (confirm): choose the program; choose the DLL name; look at an existing installation; keep settings on update; keep DLL overrides; say that Insert opens the overlay

**8. lsfg-vk**

- There: for each game; on and off; automatic profile; choose; create; multiplier; flow scale; performance mode
- Task 11: edit; delete; half precision
- Task 40 (confirm): for Lutris games; missing layer; missing DLL; Flatpak rights; setup help

**9. Decky**

- There: panel in Game Mode; look for updates, also by itself; show them; install by hand; message about updates
- Task 31: install by itself; wait while a game runs; go on later; result and reason for each tool; message at the end; Steam restart
- Task 12: shortcut; full screen in Big Picture
- Task 40 (confirm): progress of download and install; recover an interrupted replacement

**10. Proton-Autogen**

- There: find it; games; choose a build; start
- Task 40 (confirm): builds in Steam's folder; "Automatic"

**11. Command line**

- There: help; list; search by name and description; outdated; `cache clear`; install; uninstall; update one or all; JSON; for one launcher; versions; used by Decky
- Task 4: `version`; `sync`
- Task 35: use with Flatpak
- Not planned: Meta Package Manager: the work is in that project
- Task 40 (confirm): several launchers in one command

**12. Preferences**

- There: all five themes; language; controller navigation; update check at the start; HTTP and SOCKS proxy; speed limit; GitHub mirror; niche and legacy tools; clear lists and archives; system check page
- Task 29: how often
- Task 30: confirm button; vibration
- Task 31: background updates
- Not planned: GitHub and GitLab token
- Task 40 (confirm): moving the default prefix

**13. Maintenance**

- There: native, Flatpak and Snap Steam; separate libraries; notifications; progress; cancel; partial downloads; cached lists; clean the cache; mirror; check size and digest; installation guide in `README.md`
- Task 8: show duplicate names; games they affect
- Task 27: repair the names; continue an interrupted repair; shared folders
- Task 13: F1
- Task 40 (confirm): troubleshooting guide

**14. Distribution**

- There: GitHub releases; AppImage; native packages (deb, rpm, pacman); GPL-3.0
- Task 35: Flathub
- Task 40 (confirm): packages by the community, such as the AUR

## To try by hand

Tests cover these, but they need a person and real devices or programs.

- [ ] Move through the window with a real controller.
- [ ] Install versions from files with a real file manager: "open" (Ctrl+O), and copy then Ctrl+V on the page of versions. Both work in the window with stand-ins. If the file manager offers only a list of addresses and no text, the message is "No copied file found. Press Ctrl+O to choose a file."

## Limits of Blood 0.0.25

Nothing to do here until the library changes.

- No file can be dropped on the window. The button "install from a file" does the same.
- A copied file is found only if the file manager also offers its path as text: `ui.desktop.clipboard_read_files` answers "unsupported" on Linux.
- The mouse wheel scrolls less on X11, and the scroll bar shows the place but cannot be dragged.

## Decided

- No GitHub token (2026-12-29).
- Never ignore the proxy setting and connect directly.
