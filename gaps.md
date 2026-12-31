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

- [ ] Run the finish gate, then `cp proton_manager /tmp/baseline_bin`.
- [ ] Save the output of these commands:

```sh
stat -c%s proton_manager
size -A proton_manager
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

Before you write code, find out whether Lutris uses a write-ahead log: look for `journal_mode` in the Lutris source, and check bytes 18 and 19 of a real `~/.local/share/lutris/pga.db` (1 = rollback journal, 2 = write-ahead log). If Lutris uses the log, the new reader must read `pga.db-wal` too. If that is too hard, stop here and leave `bsqlite` in place.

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

### Step 2.4: Unused code

- [ ] Run `blood lint` and remove what it reports as unused.
- [ ] For each `@derive(...)` in `src/`, remove a name such as `Show` that nothing uses, tests included. Keep it if `blood test` or `blood check` then fails.
- [ ] Build and compare. Undo a change that saves nothing.

### Step 2.5: Compare and report

- [ ] Run both programs with `--version`, `help`, `launchers --json`, `list --json` and `cache --json`. The output must be the same.
- [ ] Run `packaging/wgpu.sh target/wgpu` once, then `packaging/measure.py "what changed"`. Memory, processor time and start time must not get clearly worse.
- [ ] Open the window and look at each page, in English and in Japanese.
- [ ] Remove `/tmp/baseline_bin` and `/tmp/pm_sym`.
- [ ] Report a table (before, after, change in %) with file size, `.text` and `.rodata`, the bytes saved by each step, and the results of `ldd` and the tests.

## Features to add

These come from two checklists: ideas for this app, and the features of ProtonPlus. Only what a search of the code did not find is listed here. The order is by use and ease.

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

### Task 4: `check` and `report` on the command line (easy, after task 3)

**Goal:** `proton-manager check` prints the system check, and `proton-manager report` prints the bug report. This helps when the window does not open.

**Read first:** `HELP`, `run`, `Row` and `print` in `src/cli.blood`; `read_system` in `src/jobs.blood`; `docs/context/decky.md`

- [ ] `check`: one line per check with `ok` or `!`, the name and what was found, then the problem and the command that fixes it. Use the words from `proton.i18n`.
- [ ] `check --json`: a list of objects with `name`, `ok`, `found`, `problem` and `fix` (`null` if there is none). `name` and `problem` are the keys, not translated text.
- [ ] `report`: prints `proton.core.help.report(...)`. It has no `--json`.
- [ ] Add both to `HELP`. Add `check` to the condition for `--json` in `run`, and to its error text.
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

**Goal:** a button in the game editor opens Protontricks for one Steam game, for Visual C++, .NET or a missing DLL. The app installs no components by itself.

**Read first:** `run_program` parts of `src/ui/editor.blood` (search `run-program`); `Run` and `start` in `src/core/runner.blood`; `WRAPPERS` and `install_wrapper` in `src/core/system.blood`; the cause `log_dll` in `src/core/help.blood`

- [ ] First run `protontricks --help` and note the exact words that open the window for one App ID. Do not guess them.
- [ ] Find the program: `protontricks` in `PATH`, else the Flatpak `com.github.Matoking.protontricks`, started with `flatpak run`.
- [ ] Show the button only for Steam games that have a prefix. If Protontricks is missing, make the button grey and say how to install it.
- [ ] Give the App ID as its own argument. Never build a shell command from text.
- [ ] Say which prefix will change, and offer the existing prefix backup beside the button.
- [ ] Show the same button beside the `log_dll` cause.

**Tests:** the command for the normal program and for the Flatpak; no button for Lutris or for a game without a prefix.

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

### Task 10: Compare the speed of Proton versions with MangoHud (hard)

**Goal:** read the logs that MangoHud writes, and show average FPS and 1% low for each run of a game.

**Read first:** the MangoHud parts of `src/core/overlay.blood` (search `HUD`); the logging part of the MangoHud README (`output_folder`, `log_duration`, `autostart_log`)

- [ ] Record a real log first and keep a short copy as test text. Find the columns by their names in the header line, not by position.
- [ ] Add `src/core/speed.blood`. Average FPS = 1000 × number of frames / sum of the frame times in ms. 1% low = 1000 / the average of the slowest 1% of the frame times, with at least one frame. If the log has samples at an interval and not every frame, say so beside the result.
- [ ] Read at most 64 MB. Skip a damaged line. A log without usable lines gives a clear message.
- [ ] A switch in the editor sets `output_folder` to a folder of this app, through the functions in `overlay.blood`.
- [ ] Save the Proton version together with each result. Show the runs in a table. Do not claim that one version is better after one run.

**Tests:** a known log gives the known numbers; an empty log, one frame, a zero frame time and changed column order are handled.

### Task 11: Change and delete lsfg-vk profiles (medium)

**Goal:** the app can already pick and create a profile. It should also edit and delete one.

**Read first:** `with_profile` and `store` in `src/core/lsfg.blood`; `src/core/lsfg_tests.blood`

- [ ] Edit: `store` already changes a profile that has the same name. Check whether the window offers this for an existing profile, and add only what is missing there.
- [ ] Delete: `lsfg.blood` has no function for this. Remove only the chosen `[[profile]]` part. All other lines and comments stay as they were.
- [ ] Ask twice, and name the games that use the profile.

**Tests:** the other profiles and the comments stay the same; deleting the last profile leaves a file that `load` can read.

### Task 12: Add this app to Steam (hard, can damage a file)

**Goal:** a button adds Proton Manager to Steam as a non-Steam game, so that it opens in Game Mode.

**Read first:** all of `src/core/shortcuts.blood`, which can only read today; `store.save_all` in `src/core/store.blood`

- [ ] Write a function that turns the parsed file back into bytes. First test: read then write gives exactly the same bytes, for every example in the tests and for random files.
- [ ] Only then add an entry. Do nothing if an entry with the same program is there.
- [ ] Never write while Steam runs, and keep a backup of `shortcuts.vdf`.
- [ ] For the AppImage, use the path in the variable `APPIMAGE`, not the temporary folder.

**Tests:** the other entries keep their bytes; a second click adds nothing; a damaged file is not changed.

## Needs a decision from the owner

Do not start these. They are in the checklists, but each needs a server, administrator rights, or a change to a rule of this app.

- A shared collection of game setups with votes, and sync between computers: need a server, accounts and moderation.
- Power, processor and battery profiles, and TDP: need administrator rights. The app does not change the system.
- Testing Proton versions by starting a game again and again: can trouble online games and anti-cheat.
- Background or scheduled updates while the app is closed: against "Nothing runs beside a game" in `README.md`.
- Pausing and scheduling downloads: a cancelled download already continues where it stopped, if the server allows it.
- GitHub token: decided, see the end of this file.

## Already there: do not build again

ProtonDB ratings and player reports, anti-cheat status, prefix backup, restore and reset, unused files, log analysis with fixes, return to the last working setup, recommended setup, system check, launch option list, Gamescope and MangoHud settings, profiles with import and export, changes for several games, OptiScaler, checksums, continued downloads, mirror, proxy, speed limit, themes, gamepad, languages and the Decky plugin. The feature table in `README.md` describes them.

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
