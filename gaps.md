# Open gaps

## How to do a task from this file

Read this part first. It applies to every task below.

1. Do one task at a time, and only what it says.
2. Read `AGENTS.md`, then the files named under **Read first**. Line numbers move, so search for the function names.
3. Run `export PATH="$HOME/.blood/bin:$PATH"`. For Blood syntax, run `blood guide` and `blood guide std`. Do not guess.
4. Write the test in the `*_tests.blood` file beside the code. File tests use `provide { std.sys.MemFs }`; copy the test "finds only prefixes without a game" in `src/core/cleanup_tests.blood`.
5. Run `blood check` after each file, and one test with `blood test -k "part of its name"`. The full gate runs after you, in `loop.py`.
6. If a check fails, find the cause and fix it. Never delete or weaken a test to make it pass.
7. Tick each step (`- [x]`) directly after you finished it, and only if a test or `git grep` shows that it is there. A function that nothing calls is not finished. Do not remove the task's text: `loop.py` does that.
8. At the end, move the task's lines in "Where each checklist item is" to "There" (for a part such as 6A, only what it finished). Update the feature table in `README.md`, and its "For developers" list if you added a file.
9. If only the look at the window or a real device is missing, the task is not blocked: finish it, and add a line to "To try by hand".
10. Work in the order of the steps. In a task in parts, do only your part. Parts that are finished are no longer in this file: look at the code for what they built.
11. A name that this file gives to something new (a function, a job, a field) is the name to use, because later tasks look for it. The types are a guide: if Blood needs another form, change the form and keep the meaning.
12. If a program such as `gamescope`, `vulkaninfo` or `protontricks` is not on this computer, use the sample text of the task, and add the real try to "To try by hand". Do not install it, and do not block the task.
13. If a fact here is not true in the code, trust the code, and correct the line here. Set the row to `blocked`, with the reason, only if the goal itself cannot be reached.
14. Never guess an answer of the owner. Never use the owner's games, prefixes, settings or Steam files to try something: use `MemFs` or a temporary folder.

**Adding text to the window.** Every new key goes in 14 places: the 7 files in `locales/`, and the 7 `*_catalog` functions in `src/i18n.blood`. The program reads only `src/i18n.blood`. Show the text with `proton.i18n.t(s.lang, "key")`.

Two commands show that no key is missing. Both must print nothing:

```sh
python3 - <<'END'
import json, re
parts = re.split(r'fn (\w+)_catalog', open('src/i18n.blood').read())
for name, code in zip(parts[1::2], parts[2::2]):
    keys = set(re.findall(r'm\.insert\("([^"]+)"', code))
    for key in sorted(keys ^ set(json.load(open(f'locales/{name}.json')))):
        print(name, key)
END
git grep -nE 'i18n\.t\([a-z.]+, "[a-z]+-' -- src
```

Until tasks 5, 22 and 25 are done, the first one names their keys. Names of view parts, such as the second argument of `pill`, are not translation keys.

**Adding a button that does slow work.** Copy `FindUnused`. Search for that word in each file, in this order:

| Step | File | What it holds |
|---|---|---|
| 1 | `src/msg.blood` | the message that the click sends |
| 2 | `src/ui/system.blood` | the button (`pill`) in `cleanup_card` |
| 3 | `src/state.blood` | the message puts a `Job` in the outbox through `start_tidy` |
| 4 | `src/jobs.blood` | `Job.FindUnused` does the work and returns `Report.Unused` |
| 5 | `src/state.blood` | `.Unused { items }` puts the result in the state |

What is easy to forget there:

- A job that changes files goes in the group that calls `tidy(...)` in `src/jobs.blood`. Its report is `.Tidied { text, why }`, and the state already handles it. A job that reads returns its own report with `why: str`, which is empty if all is well.
- Every `match` on `Msg`, `Job` and `Report` needs the new name. `blood check` lists the places.
- A button that asks twice needs two things: `if !confirmed(mut s, "key") { return }` in its handler, and the same key in `question_of` in `src/state.blood`. Without the second, the question never ends or never counts.
- The button is grey while `s.tidying` is true.
- The path in a message is not proof. The function that deletes looks it up again in its own list, and checks again that no game runs.
- Test the job as "find unused lists an unused tool" in `src/jobs_tests.blood` does, and the clicks with `apply(mut s, .Message)` in `src/state_tests.blood`.

**Adding a setting.** Copy `update_every`: run `git grep -n update_every -- src`, and add yours in each place. In `src/core/settings.blood` these are both structs, the list of known names, the two conversions and `default_settings`. Then the message and its handler in `src/state.blood`, and the row in `src/ui/settings.blood`. Test that a file without the field loads.

**Keeping a file of this app.** Copy `src/core/history.blood`: `store.load` to read, `store.save` to write. `store.load` copies a damaged file to `<file>.damaged` and returns what was wrong: show that text, never drop it. Limit the number of entries.

**Rules for every task**

- The window and the state never read files or start programs. Jobs do that.
- Back up or ask twice before you delete something. `confirmed(...)` in `src/state.blood` asks twice.
- Every download goes through `src/core/download.blood`.
- The app shows a system command to copy. It never runs one that changes the system.
- Add no new package to `package.blood` unless the task says so.

## Work loop

`./loop.py` does the rows below, one after another, until none can be taken. Start it in a terminal:

```sh
./loop.py                  # Claude Code with its default model
./loop.py --model haiku    # a weaker model; all options go to Claude Code
./loop.py PROGRAM ARGS     # any other agent that reads its prompt from standard input
```

The model does not have to keep the loop going. It may stop at any time: the script then starts a fresh one on the same files and tells it what is still missing.

| Who | Does what |
|---|---|
| Script | takes the next row, sets it to `doing`, and gives the model only that task |
| Model | writes the code and the tests, and ticks the steps |
| Script | checks that every step is ticked and no test was removed, then runs `blood check`, `blood test`, `blood lint`, the build and `offline.py` (and the Decky checks if its files changed) |
| Script | if something is missing or fails: a fresh model gets the message, up to 8 rounds for one task |
| Script | if all is well: removes the task, sets the row to `done`, commits on `chore/blood-0.0.28` and pushes it to its pull request |
| Script | else: puts the work in a stash named `task N`, sets the row to `blocked`, and goes on with the next row |

- It pushes only `chore/blood-0.0.28`. It never merges or changes `main`: the owner does that.
- Stop it with Ctrl+C. The next start goes on with the row that is `doing`.
- It waits and tries again when the agent cannot run, such as at a usage limit.
- It does not start while there are changes that belong to no task.
- To try a `blocked` row again: `git stash list`, `git stash pop` the right one if its work is useful, and set the row to `doing`. Without the stash, set it to `open`.
- Logs are in `target/loop/`. The last line at the end is `LOOP FINISHED`.

### Rows

`open`: can be taken. `doing`: in work. `done`: finished. `blocked`: see **Note**. `owner`: only the owner can change it to `open`. The order of the rows is the order of the work; it is not the order of the sections below.

| Task | What | Needs | Status | Note |
|---|---|---|---|---|
| 7 | Size of a game's prefix | - | done | |
| 13 | F1 for help | - | done | |
| 29 | How often to look for updates | - | done | |
| 15 | Free disk space | - | done | |
| 14 | Uninstall all versions | - | done | |
| 21 | Edit DLL overrides | - | doing | |
| 25 | More about anti-cheat | - | open | |
| 5 | Shader caches | - | open | |
| 22 | Shader caches: clean several | 5 | open | |
| 8 | Warn about tools with the same name | - | open | |
| 20A | Prefix problems: find them | - | open | |
| 20B | Prefix problems: repair the link | 20A | open | |
| 18 | List of all prefixes | - | open | |
| 19 | Copy a prefix | - | open | |
| 16A | Facts about the computer: read them | - | open | |
| 16B | Facts about the computer: show them | 16A | open | |
| 17 | Builds that the processor can run | 16A | open | |
| 32 | Storage overview | 5, 15, 18 | open | |
| 23 | Check Gamescope options | - | open | |
| 11 | lsfg-vk profiles | - | open | |
| 30 | Controller settings | - | open | |
| 9A | Setup of all games: the file and the plan | - | open | |
| 9B | Setup of all games: the window | 9A | open | |
| 6A | Protontricks: find and start it | - | open | |
| 6B | Protontricks: components | 6A | open | |
| 6C | Protontricks: from the log | 6B | open | |
| 33A | Fix my game: the list | 6A, 20A, 25 | open | |
| 33B | Fix my game: the button | 33A, 6C, 20B | open | |
| 34A | Recommendations: choose, with a reason | - | open | |
| 34B | Recommendations: the window | 34A | open | |
| 31A | Decky: install updates, `main.py` | - | open | |
| 31B | Decky: install updates, the panel | 31A | open | |
| 28A | Downloads: pause | - | open | |
| 28B | Downloads: order | 28A | open | |
| 28C | Downloads: start at an hour | 28A | open | |
| 10A | MangoHud: the numbers | - | open | |
| 10B | MangoHud: turn logging on | 10A | open | |
| 10C | MangoHud: show and keep runs | 10B | open | |
| 10D | MangoHud: export | 10C | open | |
| 24A | Player reports by computer: count | - | open | |
| 24B | Player reports by computer: the choice | 24A | open | |
| 26 | Signatures of downloads | - | open | |
| 27A | Same name: change the text | 8 | open | |
| 27B | Same name: do it and undo it | 27A | open | |
| 27C | Same name: the window | 27B | open | |
| 12A | Add to Steam: write the file | - | open | |
| 12B | Add to Steam: add one entry | 12A | open | |
| 12C | Add to Steam: the button | 12B | open | |
| 28D | Two downloads at the same time | 28C | open | |
| 2.3 | Smaller translations | - | open | |
| 2.4 | Unused code and data | - | open | |
| 2.5 | Compare and report | 2.3, 2.4 | open | |
| 40 | Confirm the rest of the checklists | - | open | |
| 35 | Flathub package | - | owner | wait for the owner's answer |
| 36 | Try several Proton versions | 10C | owner | wait for the owner's answer |
| 37 | Power profiles | - | owner | wait for the owner's answer |
| 38 | Shared game setups | 9B | owner | wait for the owner's answer |
| 39 | The same setup on two computers | 9B | owner | wait for the owner's answer |

## Task 2: Make the program smaller

**Goal:** a smaller `proton_manager` that behaves the same and runs on the same Linux systems.

### What was measured (2027-01-01, Blood 0.0.28, `--opt=z --lto=full`)

The program is 4,862,920 bytes and is already stripped. It was 7,937,128 with Blood 0.0.25 and `bsqlite`.

| Section | Bytes | What it is |
|---|---:|---|
| `.text` | 3,801,397 | code |
| `.rodata` | 532,267 | text and constants |
| `.blood_loc` | 261,945 | Blood's own data; the program loads it |
| `.blood_blame` | 188,929 | Blood's own data; the program loads it |

Code by package, from the old build with Blood 0.0.25 (`bsqlite` is now only in the tests):

| Package | Bytes | Used for |
|---|---:|---|
| `proton` (this app) | 1,264,214 | 125,878 of it is `src/i18n.blood` |
| `std` | 902,404 | |
| `ui` | 456,745 | the window |
| `http` and `tls` | 414,062 | downloads |
| `toml` | 156,528 | lsfg-vk profiles |
| `regex` | 152,773 | private details in reports |

### Rules for this task

- Make one change, then run the finish gate and `offline.py`. If anything fails or behaves differently, undo that change.
- `readelf -d proton_manager | grep NEEDED` must list no new library. Do not use the system's SQLite.
- Do not use UPX or another packer.
- Do not remove `.blood_loc` or `.blood_blame` with `objcopy`: they are loaded sections (flag `A`), so the program may read them.
- Do not spend time on these; they were checked:
  - `strip`: the program is already stripped.
  - `.comment`: 68 bytes. There is no build-id section.
  - Linker flags: `blood build --help` offers none. `--opt=z` and `--lto=full` are already in use.

### Step 2.3: Smaller translations

`src/i18n.blood` has one `m.insert(...)` call per word and language: 3,318 lines and 125,878 bytes of code.

- [ ] Change one language first. Replace its calls with a constant table, `const DE: [(str, str); N] = [...]`, in the form of `LANGUAGES` at the top of the file, and one shared loop that fills the `Map`.
- [ ] Build and compare the size. Change the other six only if the program got smaller; otherwise undo it.
- [ ] Do not read the words from files at run time: the app must work as one file.

### Step 2.4: Unused code and data

Do one point at a time. Build and compare after each, and undo a change that saves nothing. Unused packages are already gone. For `nm`, first run `blood build --opt=z --lto=full --symbols -o /tmp/pm_sym`.

- [ ] **Code:** run `blood lint` and remove what it reports as unused.
- [ ] **Standard library:** replace a package with `std` only if every edge case is the same. Keep `toml` (it keeps comments), `regex` (private details), `tar`, `xz`, `http` and `tls`.
- [ ] **Window and commands:** both are in one program, so the window code cannot be left out of the commands. A second program would add size: do not make one.
- [ ] **Embedded data:** list the largest constants with `nm -S --size-sort /tmp/pm_sym | grep -i ' r ' | tail -n 25`. All of `.rodata` is only 532,267 bytes, and 34,314 of it are the shaders of `ui`. Change only what is over 20 KB and belongs to this app. A file that is missing at run time must never stop the app.
- [ ] **`@derive`:** there are 56 in `src/`, and `Show` is already gone where nothing used it. Remove a name such as `Show` that nothing uses, tests included. Keep it if `blood test` or `blood check` then fails.
- [ ] **Generic functions:** find copies of one function for several types: `nm -S --size-sort /tmp/pm_sym | grep ' t ' | tail -n 200`. Join them only if the types stay clear and the behavior is the same.

### Step 2.5: Compare and report

- [ ] Run both programs with `--version`, `help`, `launchers --json`, `list --json` and `cache --json`. The output must be the same.
- [ ] Run `packaging/wgpu.sh target/wgpu` once, then `packaging/measure.py "what changed"`. Memory, processor time and start time must not get clearly worse.
- [ ] Open the window and look at each page, in English and in Japanese.
- [ ] Remove `/tmp/baseline_bin` and `/tmp/pm_sym`.
- [ ] Write this report to `docs/context/size.md`:

| | Before | After | Change |
|---|---:|---:|---:|
| With symbols (`--symbols`) | | | |
| Normal program (stripped) | | | |
| `.text` | | | |
| `.rodata` | | | |

  Under it: each change with the bytes it saved, then the results of `ldd`, `blood test`, `offline.py` and the look at the window.

## Features to add

Tasks 5 to 40 cover two checklists: ideas for this app, and the features of ProtonPlus. The list "Where each checklist item is" near the end has every line of both.

- **Check first** in a task means that nobody has confirmed the fact yet. Do that step before you write code. If the feature is already there, remove the task and write no code.
- A task in parts (A, B, C) is done one part at a time. Each part must pass the finish gate alone.
- **Owner first** means: ask the owner the question in the task, and do not start without the answer.

### Task 5: Shader caches (medium)

**Goal:** the System page lists the shader cache of each Steam game with its size, and can delete one.

**Read first:** `shader_caches` to the end of `src/core/cleanup.blood`, and `leftovers` and `remove_leftover` there; `cleanup_card` in `src/ui/system.blood`; "Adding a button that does slow work" above.

The caches are in `steamapps/shadercache/<App ID>` in each Steam library. An earlier round wrote functions in `cleanup.blood` that nothing uses and nothing tests. Do not write them again: correct them.

- [ ] `shader_caches(root)`: make it `pub`. Write the test first: with `570`, `0`, `abc`, a file `123` and a link `440` in `shadercache`, it returns only `570`.
- [ ] `remove_shader_cache(root, path, launcher)`: make it `pub`. It must compare `path` with the list as text: `shader_caches(root)?.contains(path)`. Then remove `is_shader_cache`, which follows links.
- [ ] Remove `any_game_running` and `shader_cache_size`. Leave `delete_chosen_shader_caches` and `backup_one_shader_cache` for task 22.
- [ ] `src/jobs.blood`: add `Job.FindShaderCaches { launcher }` and `Report.ShaderCaches { items: Vec<(str, u64)>, why: str }` (path and size). Get sizes with `install.size_of`. Sort by size, the largest first.
- [ ] `src/jobs.blood`: add `Job.RemoveShaderCache { launcher, path }`. Put it in the group that runs `tidy(...)`, beside `.RemoveLeftover`, so that it answers with `.Tidied`.
- [ ] `src/msg.blood`: add `FindShaderCaches` and `RemoveShaderCache { path: str }`.
- [ ] `src/state.blood`: add the field `shader_caches: Vec<(str, u64)>`. Copy the handlers of `.FindUnused` and `.RemoveLeftover`, and add `.RemoveShaderCache { path } => "shader $path"` to `question_of`. After `.Tidied`, drop paths that are gone, as `keep_unused` does.
- [ ] `src/ui/system.blood`: add a `hint_row` with the button "Find shader caches" under `cleanup_card`, then one row for each cache with its size and "Delete". The name is the game with this App ID in `s.games`, else "App ID 570". Show it only for Steam.
- [ ] The second click shows: "The game builds these files again. It can stutter at first."
- [ ] Text: the keys `choose`, `choose_all`, `delete_chosen`, `delete_selected`, `large_cache`, `no_shader_caches`, `shader_cache`, `shader_cache_total`, `shutter_warning` and `unchoose` are only in `en_catalog` and `de_catalog`. Rename `shutter_warning` to `stutter_warning`. Add those that tasks 5 and 22 use in all 14 places, and remove the others.

**Tests:** in `cleanup_tests.blood`: a path outside `shadercache` is refused; a path such as `.../shadercache/../compatdata/570` is refused; `compatdata` stays as it was. In `jobs_tests.blood`: nothing is deleted while Steam runs. In `state_tests.blood`: the first click deletes nothing.

### Task 6: Install Windows components with Protontricks (medium)

**Goal:** the user can install Visual C++, .NET, DirectX, Media Foundation or a missing DLL in one Steam game's prefix, see what Winetricks installed there, and open Wine's own uninstaller.

**Read first:** `help_page` in `src/ui/editor.blood`; `Run` and `start` in `src/core/runner.blood`; `WRAPPERS` and `install_wrapper` in `src/core/system.blood`; the cause `log_dll` in `src/core/help.blood`

The commands, from the Protontricks README:

| Use | Program | Arguments, one per item |
|---|---|---|
| Install | `protontricks` | `<App ID>`, `-q`, `<component>` |
| List what is installed | `protontricks` | `<App ID>`, `list-installed` |
| Wine's uninstaller | `protontricks` | `-c`, `wine uninstaller`, `<App ID>` |
| The same with Flatpak | `flatpak` | `run`, `com.github.Matoking.protontricks`, then the same arguments |

Protontricks is not installed on this computer. Test with text and made-up paths, and write the real try under "To try by hand".

**Part A: find it and build the commands.** Add `src/core/protontricks.blood`. It starts nothing.

- [ ] `pub enum Found { Native(str), Flatpak(str), Missing }`, where the text is the path of the program to start.
- [ ] `pub fn find(commands: Vec<str>, flatpaks: Vec<str>) -> Found`. `commands` is `Programs.commands`, the full paths of programs in `PATH`. `flatpaks` has the folder names of `~/.local/share/flatpak/app` and `/var/lib/flatpak/app`. The native program wins. The Flatpak counts only if `flatpak` is in `commands` too.
- [ ] `pub fn install(found, app_id, word)`, `list(found, app_id)` and `uninstaller(found, app_id)` return `Option<Run>`, and `.None` for `.Missing`. Each word is its own argument. Never build a shell command from text.
- [ ] `pub fn allowed(launcher, game) -> bool`: only Steam, not `shortcuts.is_shortcut(app_id)`, and the prefix is there (`cleanup.is_prefix`).
- [ ] Test: for App ID 570 and `vcrun2022`, compare the exact argument list of the native program and of the Flatpak. Test `.Missing`, a Lutris game, and a game without a prefix.

**Part B: the window**

- [ ] `pub const COMPONENTS: [(str, str); N]` in `protontricks.blood`, a name and its word: Visual C++ 2015-2022 `vcrun2022`, DirectX 9 `d3dx9`, DirectX compiler `d3dcompiler_47`, .NET 4.8 `dotnet48`, Media Foundation `mf`. `install` returns `.None` for every other word.
- [ ] Jobs, as in "Adding a button that does slow work": `FindProtontricks` (when the editor's help page opens), `InstallComponent { launcher, game, word }` and `ListComponents { launcher, game }`.
- [ ] `InstallComponent` first refuses while `processes.in_use(game.prefix)` is true. Then it waits for the program to end, and reports the last line of stderr if the exit code is not 0. Copy how the job `.Tell` waits.
- [ ] `ListComponents` reads stdout: each line that is one word without spaces is a component. Leave out lines with a space or a `:`, and words that start with `-`.
- [ ] A card on `help_page`: one button for each component, "Show what is installed" and "Open Wine's uninstaller" (`.Start { run }`). Without Protontricks they are grey, with a hint how to install it.
- [ ] Before an install, show the path of the prefix and the existing button "Back up". Ask twice: add the message to `question_of`.
- [ ] Tests: an unknown word is refused; a list with a warning line gives only the components; the first click starts no job.

**Part C: from the log**

- [ ] On `help_page`, the code beside `cause.0 == "log_prefix"` shows the button "fix-prefix". Do the same for `"log_dll"`: a button "Install a component" that opens the card of part B.
- [ ] Map the name of the DLL to a word only for these: `vcruntime140`, `vcruntime140_1`, `msvcp140` to `vcrun2022`; `d3dx9_` and digits to `d3dx9`; `d3dcompiler_47` to `d3dcompiler_47`; `mscoree` to `dotnet48`; `mfplat`, `mfreadwrite` to `mf`. For another DLL, mark none.
- [ ] Put the map in a function in `protontricks.blood`, and test one name for each word, upper case with `.dll`, and an unknown name.

**Tests:** see each part. No button may show for Lutris or without a prefix.

### Task 8: Warn about two tools with the same name (medium)

**Goal:** when two folders in `compatibilitytools.d` give themselves the same name, the app says so, because the name no longer tells which one a game uses.

**Read first:** `read_name`, `tool_name` and `tool_dirs` in `src/core/scan.blood`; `users` in `src/core/changes.blood`; `check_row` and `draw_system` in `src/ui/system.blood`

`changes.tool_folders` returns the folders that *hold* tools, not the tools. List each of them to get the tools.

- [ ] In `scan.blood`, add `pub struct SameName { pub name: str, pub folders: Vec<str> }` and `pub fn same_names(launcher) -> Vec<SameName>`. For each folder below `tool_dirs(launcher)`, get the name with `read_name`. Skip a folder where that fails. Return names with two or more folders, sorted by name.
- [ ] Count a folder and a link to it as one: keep a folder only if its `paths.canonicalize` is not in the list yet.
- [ ] Only for Steam: return an empty list for another launcher.
- [ ] Call it in the job that makes the `World`, where `installed_tools` is called, and put the result in a new `World` field. Copy it to the state in `take(...)`.
- [ ] On the System page, show one `hint_row` for each: "Two tools call themselves NAME", the folders, and the games with `game.runner == .Some(name)`.
- [ ] Only show it. Do not rename or edit a tool: the user can remove one with **Uninstall**.

**Tests:** `GE-A` and `GE-B` that both say `"GE-Proton9-20"` in `compatibilitytool.vdf` give one entry with two folders; `GE-B` as a link to `GE-A` gives none; a folder without `compatibilitytool.vdf` is skipped and does not stop the others.

### Task 9: Save and load the setup of all Steam games (medium, in parts)

**Goal:** one JSON file with the Proton version and launch options of every Steam game, for a new computer.

**Read first:** `read_list`, `export` and `import` in `src/core/profiles.blood`; `Change` and `Edit` in `src/core/changes.blood`; `is_shortcut` in `src/core/shortcuts.blood`; every place with `ExportProfiles` and `ImportProfiles` (`git grep -n ExportProfiles -- src`)

The file:

```json
{"format": 1, "games": [{"app_id": 570, "name": "Dota 2", "tool": "GE-Proton10-20", "options": "mangohud %command%"}]}
```

`tool` and `options` can be `null`: the game uses the default.

**Part A: the file and the plan.** Add `src/core/setups.blood`. It has no window and changes no game.

- [ ] `pub struct Setup { pub app_id: u64, pub name: str, pub tool: Option<str>, pub options: Option<str> }`.
- [ ] `pub fn of(games: Vec<Game>, launcher_id: str) -> Vec<Setup>`. Leave out games of other launchers and those where `is_shortcut(app_id)` is true: their IDs differ on each computer. Sort by `app_id`.
- [ ] `pub fn text_of(setups) -> str`: build it with `std.json.object()` as `stored` in `profiles.blood` does, never by joining text.
- [ ] `pub fn read(text: str) -> Vec<Setup>`, which fails for: more than 1 MiB, no valid JSON, `format` other than 1, `games` not a list, `app_id` not a whole number above 0, `tool` or `options` neither text nor null, the same `app_id` twice, or a line break or `\0` in `options`. One bad game refuses the whole file.
- [ ] `pub struct Row { pub setup: Setup, pub old_tool: Option<str>, pub old_options: Option<str>, pub missing: bool }` and `pub fn plan(setups, games, launcher_id, tools: Vec<str>) -> Vec<Row>`. Leave out games that are not installed and games where nothing changes. `missing` is true if `tool` is not in `tools`.
- [ ] `pub fn edits(rows, launcher) -> Vec<changes.Edit>`: for each row that is not `missing`, a `.Tool` if the tool differs and a `.LaunchOptions` if the options differ. Nothing for a `missing` row.
- [ ] Tests in `setups_tests.blood`: `read(text_of(x))` gives `x`, also with quotes and Japanese letters in the options; one test for each refusal above; a game that is not installed is not in the plan; a missing version gives no edits.

**Part B: the window**

- [ ] Add `ExportSetups` and `ImportSetups` in each place where `ExportProfiles` and `ImportProfiles` are: message, `Purpose`, `Job`, `.Chosen`. The export job writes `setups.text_of(setups.of(...))` with `store.save`. The import job only reads and returns `Report.SetupsRead { rows, why }`.
- [ ] Two buttons on the System page, only for Steam: "Save the setup of all games" and "Load". Beside them: "Launch options can hold private text. Look at the file before you share it."
- [ ] After the load, show the rows: game, old and new version, old and new options, and "not installed" for a missing version. Below: "Use these" and "Cancel".
- [ ] "Use these" sends `setups.edits(rows, launcher)` through `change_all`, as `follow` in `src/state_tools.blood` does. So it waits while Steam runs and is kept in the history.
- [ ] Tests in `state_tests.blood`: a damaged file leaves `s.pending` empty and shows the reason; nothing is in `s.pending` before "Use these"; "Cancel" empties the list.

**Tests:** see each part.

### Task 10: Compare the speed of Proton versions with MangoHud (hard, in parts)

**Goal:** read the logs of MangoHud, and show average FPS, 1% low and frame pacing for each run of a game.

**Read first:** `hud`, `set_hud`, `mangohud` and `set_mangohud` in `src/core/overlay.blood`

**What a log looks like** (from `src/logging.cpp` of MangoHud): line 1 names the system columns, line 2 has their values, line 3 names the data columns, and each line after it is one sample. Use this text in the tests:

```text
os,cpu,gpu,ram,kernel,driver,cpuscheduler
Linux,CPU,GPU,16000000,6.1,Mesa,performance
fps,frametime,cpu_load,elapsed
100,10,5,1
100,10,5,2
100,10,5,3
50,20,5,4
```

`frametime` is in ms. With `log_versioning` there are extra lines first, so look for the first line that has the columns `fps` and `frametime`.

**Part A: the numbers.** Add `src/core/speed.blood`. It reads text and touches no window.

- [ ] `pub struct Speed { pub fps: f64, pub low: f64, pub pacing: f64, pub frames: u64 }` and `pub fn read(text: str) -> Option<Speed>`. `.None` means no usable frame.
- [ ] Find `frametime` by its name in the header line, not by position.
- [ ] Skip a line that is damaged or has a frame time of 0 or less, `nan` or `inf`.
- [ ] Average FPS = 1000 × number of frames / sum of the frame times.
- [ ] 1% low: sort the frame times, the longest first. Take `max(1, frames / 100)` of them, rounded down. 1% low = 1000 / their average.
- [ ] Frame pacing = the average of the absolute difference between one frame time and the next, in file order, in ms. With one frame it is 0.
- [ ] `pub fn read_file(path)`: refuse a file over 64 MB before reading it.
- [ ] Tests: the text above gives 80 FPS, a 1% low of 50 and a pacing of 3.33 ms (compare with a difference below 0.01). 200 frames, 198 of 10 ms and 2 of 40 ms, give a 1% low of 25. Also an empty text, one frame, another column order, and a damaged line in the middle.

**Part B: turn logging on.**

- [ ] In `overlay.blood`, add `pub fn logging(options) -> bool` and `pub fn set_logging(options, folder: Option<str>) -> str`. On: call `set_mangohud(options, true)`, then `set_hud` for `output_folder`, `log_duration=60` and `log_interval=0`, in `MANGOHUD_CONFIG`. `log_interval=0` logs every frame.
- [ ] Off removes only these three entries. The user's other entries, and MangoHud itself, stay.
- [ ] The folder is `<cache>/speed/<launcher id>-<App ID>`. A comma would split the entry: if the path has a comma, show the switch grey. A job makes the folder when the switch goes on.
- [ ] A switch beside the MangoHud fields of the editor, and the text: "Press Left Shift + F2 in the game to start the log."
- [ ] Tests: on then off gives the first text again when MangoHud was already on with `fps_limit=60`; a folder with a space keeps one word; the switch is off for a user's own `output_folder`.

**Part C: show and keep the runs.**

- [ ] In `speed.blood`, add `pub struct Run { pub file: str, pub time: str, pub tool: str, pub options: str, pub speed: Speed }`, and `runs(dirs, key)` and `keep(dirs, key, run)` for `<config>/speed.json`. Copy the form of `src/core/history.blood`: same `key(launcher, app_id)`, `store.load` and `store.save`.
- [ ] Keep at most 50 runs per game: drop the oldest. A `file` that is already there is not added again.
- [ ] A job `ReadSpeed { launcher, game }` reads each `*.csv` in the game's folder, but not `*_summary.csv`. The version and options are those the game has now, so run it when the editor opens, and after "Read new logs".
- [ ] A table in the editor: date, version, FPS, 1% low, pacing. The newest first. Do not say that one version is better: below the table, "One run says little. Play the same place several times."
- [ ] Tests: 51 runs keep the newest 50; the same file twice gives one run; a damaged `speed.json` is copied to `speed.json.damaged`.

**Part D: export.**

- [ ] `pub fn csv(runs) -> str` with the header `date,version,fps,low,pacing,frames`. Leave out launch options: they can hold private text. A version with `,`, `"` or a line break goes in quotes, with `"` doubled. Put `'` before a version that starts with `=`, `+`, `-` or `@`.
- [ ] A button "Save as CSV" that asks for the place, in the way of `ExportProfiles`.

**Tests:** see each part, and for D a version with a comma and one that starts with `=`.

### Task 11: lsfg-vk: delete profiles, and half precision (medium)

**Read first:** `document`, `parsed`, `profiles`, `with_profile` and `store` in `src/core/lsfg.blood`; `src/core/lsfg_tests.blood`; `frames_page` in `src/ui/scaler.blood`; `.StoreFrames` in `src/jobs.blood` and `src/state_editor.blood`

Editing is there: `profile_controls` changes the multiplier, the flow scale and the performance mode of the chosen profile. Do not build it again.

- [ ] `fn without_profile(text, name) -> str` in `lsfg.blood`. Work on lines: the part starts at the line `[[profile]]` whose `name` is this one, and ends before the next line that starts with `[`, or at the end of the text. Comment lines directly above the next `[` belong to the next part: keep them. Read names with `parsed`, not by searching text: the n-th `[[profile]]` line is the n-th entry of `get_array("profile")`.
- [ ] `[profile.something]` lines belong to the profile above them, so they go with it. Read the result again with `profiles`: it must have exactly one profile less, else fail and write nothing.
- [ ] `pub fn remove(path, name)`: like `store`, but with `without_profile`.
- [ ] Job `RemoveFrames { launcher_id, app_id, name }`: copy `StoreFrames`. A button "Delete" under the profile's controls. Ask twice, and name the games whose options choose it (`lsfg.choice(options) == .Profile(name)`). After it, a game that chose it goes back to `.Automatic` only in the open editor's draft.
- [ ] Half precision: `pub fn half(text) -> bool` and `with_half(text, on) -> str` for `allow_fp16` in `[global]`, with `toml.edit` and `.Set { path: "global.allow_fp16", ... }`. If `[global]` is missing, add it before the first `[[profile]]`. Without the key, `half` is `false`.
- [ ] A switch for it on the page, with the text: "For all profiles. Faster on most new graphics cards."

**Tests:** use `CONFIG` in `lsfg_tests.blood` with a second profile. The other profile and all comments stay the same, byte for byte; deleting the last one leaves a file that `load` can read; the switch keeps `# keep` on its line, and works without the key and without `[global]`.

### Task 12: Add this app to Steam (hard, can damage a file, in parts)

**Goal:** a button adds Proton Manager to Steam as a non-Steam game, so that it opens in Game Mode.

**Read first:** all of `src/core/shortcuts.blood` and its tests; `save_all` in `src/core/store.blood`; the place that calls `set_launch_options`

Writing is there: `write_map` turns the parsed file into bytes, `set_launch_options` uses it, and the test "a random file is written back with the same bytes" covers it.

**Part A: prove that nothing is lost.**

- [ ] Add `fn same(bytes) -> bool`: read, then write, then compare. Test it with every example file in `shortcuts_tests.blood`, an empty list of shortcuts, and a key in upper case.
- [ ] If one differs, correct `read_map` or `write_map`. If that cannot be done, set the row to `blocked` and write which example differs.

**Part B: add one entry.** No button yet.

- [ ] `pub fn add(bytes: Vec<u8>, name: str, program: str, folder: str) -> Vec<u8>`. Empty `bytes` (no file yet) count as a file with an empty map `shortcuts`.
- [ ] If an entry has the same program (`trim_quotes(map_text(map, "exe"))`), return the bytes as they came.
- [ ] Fail if `same(bytes)` is false, or if a text has `"`, a line break or `\0`.
- [ ] The key of the new entry is the highest number among the keys plus 1, as text; `0` in an empty list.
- [ ] The fields, in this order. `appid` is `.Other(2, 4 bytes)`, the lowest byte first: `crc32(program in quotes + name) | 0x80000000`; add 1 while another entry has it. Text: `AppName`, `Exe` (in quotes), `StartDir` (in quotes), `icon` empty, `ShortcutPath` empty, `LaunchOptions` empty. Numbers (`.Other(2, 4 bytes)`): `IsHidden` 0, `AllowDesktopConfig` 1, `AllowOverlay` 1, `OpenVR` 0, `Devkit` 0. Text `DevkitGameID` empty. Numbers `DevkitOverrideAppID` 0, `LastPlayTime` 0. Map `tags`, empty.
- [ ] Tests: the other entries are the same bytes (compare with `write_map` of each); adding twice gives the same bytes as once; `games(new bytes, ...)` lists the new one; an empty file works; a damaged file fails.

**Part C: the button**

- [ ] `Job.AddToSteam { launcher }`. The file is `scan.shortcuts_file(root)`. Refuse while `processes.running(launcher)` is true: check this in the job, directly before writing.
- [ ] The program: the variable `APPIMAGE` if it is set and the file is there, else the path of this program (`/proc/self/exe`). Never a path below `/tmp/.mount_`.
- [ ] Copy the old file to `shortcuts.vdf.proton-manager.bak` beside it, then write with `store.put` and `store.save_all`.
- [ ] A button on the System page, only for Steam. It is grey while Steam runs, with the reason. Afterwards say "Added. Start Steam to see it."
- [ ] Tests in `jobs_tests.blood`: nothing is written while Steam runs; the backup has the old bytes; `APPIMAGE` wins.

**Tests:** see each part.

### Task 16: More facts about the computer (medium, in parts)

**Read first:** `graphics`, `vulkan_cards`, `value_of` and `cards_of` in `src/core/system.blood`; `computer()` and `report_of` in `src/core/help.blood`

`vulkaninfo` is not on this computer. Use this text in the tests; it is what `vulkaninfo --summary` prints:

```text
Devices:
========
GPU0:
	apiVersion         = 1.3.289
	driverVersion      = 24.2.1
	deviceType         = PHYSICAL_DEVICE_TYPE_DISCRETE_GPU
	deviceName         = AMD Radeon RX 6800 (RADV NAVI21)
	driverID           = DRIVER_ID_MESA_RADV
	driverName         = radv
	driverInfo         = Mesa 24.2.1-arch1.1
```

| Fact | Source |
|---|---|
| Processor type | `uname -m` |
| Instruction level | `flags` in `/proc/cpuinfo` |
| Vulkan version | `apiVersion` of the first card that is not `PHYSICAL_DEVICE_TYPE_CPU` |
| Mesa or NVIDIA driver | `driverName` and `driverInfo` in the same output |
| Storage type | `/sys/block/<disk>/queue/rotational`: 1 = hard disk, 0 = SSD |
| Battery | `capacity` and `status` in `/sys/class/power_supply/BAT*` |
| Gaming tools | the wrappers that `system.look` already finds |

**Part A: read the facts.** Put them in a new file `src/core/facts.blood`.

- [ ] `pub fn level(cpuinfo: str) -> u64` returns 0 (unknown), 2, 3 or 4, from the first line that starts with `flags`. v2 needs `cx16`, `lahf_lm`, `popcnt`, `sse4_1`, `sse4_2`, `ssse3`. v3 needs v2 and `avx`, `avx2`, `bmi1`, `bmi2`, `f16c`, `fma`, `abm`, `movbe`. v4 needs v3 and `avx512f`, `avx512bw`, `avx512cd`, `avx512dq`, `avx512vl`. No `flags` line, or less than v2, is 0. Compare whole words: `avx` is not `avx2`.
- [ ] `pub fn vulkan(text: str) -> Option<str>`: the Vulkan version. Use `value_of`; make it visible if needed.
- [ ] `pub fn two_drivers(text: str) -> Vec<str>`: names of cards that two entries with different `driverName` share. RADV adds its chip in brackets to `deviceName`: compare the part before ` (`.
- [ ] `pub fn disks() -> Vec<(str, bool)>`: skip names that start with `loop`, `ram`, `zram`, `dm-`, `sr` or `md`. `true` is a hard disk.
- [ ] `pub fn battery() -> Option<str>`: such as "80%, Discharging".
- [ ] `pub fn all(...) -> Vec<(str, str)>`: a translation key and its value. Leave out each fact that cannot be read.
- [ ] Tests in `facts_tests.blood`: levels 0, 2, 3 and 4; no `flags` line; the text above; two cards; one card with two drivers; `MemFs` with an SSD, a hard disk, a `loop0` and no battery.

**Part B: show them**

- [ ] Add the lines of `facts.all` to `computer()`, in English, so that they are in the bug report. Do not repeat the driver that `graphics()` already prints.
- [ ] A job `ReadFacts` and a part "Computer" on the System page with one `hint_row` for each fact. Read it once, when the page opens first.
- [ ] Two drivers for one card give a note: "Two Vulkan drivers are installed for this card." It is not an error.
- [ ] Test: the report has the Vulkan version; an empty list shows no part.

**Tests:** see each part.

### Task 17: Offer only builds that the processor can run (medium, after task 16)

**Read first:** `Arch`, `VariantSpec`, `select_variant` and `compose_for` in `src/core/releases.blood`; `level` in `src/core/facts.blood`; the place where a file from disk is installed (`install_files` in `src`)

Checked: `select_variant` returns the default build, so the two `x86_64_v3` variants are never offered. The list of online versions has no v3 build to make grey. Only two ways can bring one in: a file from disk, and a source in the user's own list.

- [ ] `pub fn needs_level(file_name: str) -> u64` in `releases.blood`: 4 if the name has `x86_64_v4` or `x86-64-v4`, 3 for `v3` in the same forms, else 0. Ignore upper and lower case.
- [ ] `pub fn can_run(needed: u64, level: u64) -> bool`: true if `needed` is 0, `level` is 0 (unknown), or `level >= needed`.
- [ ] Put the level of task 16 in the state.
- [ ] In the list of online versions, make the install button grey when `can_run(needs_level(file), level)` is false, and say "Your processor cannot run this build (needs x86-64-v3)".
- [ ] For a file from disk, refuse with the same text before unpacking.
- [ ] Do not hide or mark versions that are installed.

**Tests:** names with v3, v4, `X86_64_V3` and none; levels 0, 2, 3 and 4 with each; a refused file leaves no folder.

### Task 18: A list of all prefixes (medium)

**Goal:** one part of the System page lists every prefix with its game, launcher, size and type (32 or 64-bit).

**Read first:** `is_prefix` in `src/core/cleanup.blood`; `in_use` in `src/core/processes.blood`; the jobs `FindUnused` and `Sizes` in `src/jobs.blood`; `s.sizes` in `src/state.blood`

- [ ] New file `src/core/prefixes.blood` with `pub struct Prefix { pub path: str, pub games: Vec<(str, str)>, pub bits: u64, pub busy: bool }`. `games` has the name and the launcher's id. `bits` is 64, 32 or 0 (unknown).
- [ ] `pub fn bits_of(text: str) -> u64`: look at the lines of `system.reg` before the first line that starts with `[`. `#arch=win64` is 64, `#arch=win32` is 32, else 0.
- [ ] `pub fn list(games) -> Vec<Prefix>`: take `game.prefix` of each game that is not empty and where `is_prefix` is true. Two games with the same `paths.canonicalize(prefix)` share one row. `busy` is `processes.in_use(path)`. Sort by the first name. A missing `system.reg` gives 0, not an error.
- [ ] Read only the first 4 KB of `system.reg`: the file can have many megabytes.
- [ ] Job `ListPrefixes` and its report, as in "Adding a button that does slow work". The job has `world.games`.
- [ ] A part "Prefixes" on the System page with the button "Show prefixes". Each row: the names, the launchers, "64-bit" or "32-bit" if known, and "in use" if `busy`.
- [ ] A button "Show sizes" sends the existing job `.Sizes { folders }`. The result is in `s.sizes`.
- [ ] Each row has "Open folder" (`.Open(path)`) and one button for each game that opens its editor, which already has backup, restore and reset. The editor button is grey while `busy`.

**Tests:** two games with one prefix give one row with both names; win64, win32, no `#arch` line, and no `system.reg`; a game without a prefix is not listed.

### Task 19: Copy a prefix (medium)

**Goal:** copy one game's prefix to another Steam game, for example to try something.

**Read first:** `can_replace`, `back_up`, `restore`, `pack` and `is_prefix` in `src/core/cleanup.blood`; `.FixPrefix` and `.Restore` in `tidy(...)` in `src/jobs.blood`; `question_of` in `src/state.blood`

- [ ] `pub fn copy(from: Game, to: Game, games: Vec<Game>, home: str, dir: str) -> str` in `cleanup.blood`. Build it from what is there: do not write a second copy function. It returns the path of B's backup, or `""` if B had no prefix.
- [ ] Refuse before anything is written: `from` has no prefix (`is_prefix`); the two paths are the same after `paths.canonicalize`; one is inside the other (`paths.is_under`); `can_replace(to, games, home)` is false; `processes.in_use` is true for either.
- [ ] Then in this order: `back_up` of B if `is_prefix(to.prefix)`; `back_up` of A; `restore(A's archive, to.prefix)`; delete A's archive, also if `restore` failed. If a step fails, stop, and put B's backup path in the message.
- [ ] Job `CopyPrefix { from: (u64, str), to: (u64, str) }` (App ID and launcher id) in the `tidy(...)` group. Find the games with `find_game(world, ...)`.
- [ ] In the prefix card of the editor: "Copy to another game", which opens a list of the Steam games (without this one). Choosing one asks: "This replaces the prefix of B with a copy of A's. B is backed up first." Add the message to `question_of` with both App IDs in the key.
- [ ] Say that saves in A's prefix are copied too.

**Tests:** with `MemFs`: A stays the same; B gets A's files; each refusal leaves both as they were; B's backup exists; A's temporary archive is gone. In `state_tests.blood`: a first click on game B and a second on game C copies nothing.

### Task 20: Find and repair prefix problems (medium, in parts)

**Read first:** `.FixPrefix` in `src/jobs.blood`; `is_prefix`, `idle` and `reset` in `src/core/cleanup.blood`; the prefix card in `help_page` in `src/ui/editor.blood`; `store.takes_files` in `src/core/store.blood`

`game.prefix` is the folder that holds `drive_c`, `dosdevices` and `system.reg`. Look at `is_prefix` and its tests to confirm this for Steam, where it is `compatdata/<App ID>/pfx`.

**Part A: find them**

- [ ] `pub enum PrefixProblem { NoDrive, NoRegistry, BadLink, NoRights }` and `pub fn problems(prefix: str) -> Vec<PrefixProblem>` in `cleanup.blood`, in this order.
- [ ] A prefix folder that is not there gives an empty list: the game has never run.
- [ ] `NoDrive`: `drive_c` is not a folder. `NoRegistry`: `system.reg` is missing or has 0 bytes. `NoRights`: `store.takes_files(prefix)` fails.
- [ ] `BadLink`: `dosdevices/c:` is missing, is not a link, or does not lead to `drive_c`. Compare `paths.canonicalize` of both. Do not report it together with `NoDrive`.
- [ ] Read it in the job `ReadHelp`, and keep it in the editor beside the log. Show each problem in the prefix card in words.
- [ ] Tests: one for each problem, a healthy prefix, and a folder that is not there.

**Part B: repair the link**

- [ ] `pub fn fix_link(prefix: str)`: call `idle(prefix)?` first. Fail if `drive_c` is not a folder. Remove `dosdevices/c:` only if it is a link; fail if it is a folder or a file. Make `dosdevices` if needed, then the link `c:` to `../drive_c`.
- [ ] Job `FixLink { app_id, launcher_id }` in the `tidy(...)` group, and a button "Repair" beside `BadLink`.
- [ ] For the other problems, show the existing button of `.FixPrefix` ("Back up and reset"). For `NoRights`, show only the text. Never change the owner or the rights of files.
- [ ] Tests: after `fix_link`, `problems` is empty; a real folder named `c:` stays; files in `drive_c` stay.

**Tests:** see each part.

### Task 21: Edit DLL overrides (easy)

**Read first:** the functions around `WINEDLLOVERRIDES` in `src/core/options.blood`

- [x] **Check first** what the editor offers now. The code already reads and writes the entries. Before this, only the OptiScaler page and the text of the command could change them.
- [x] Add a list with one row per entry: name, order (`n,b`, `b,n`, `n`, `b` or off), and a remove button.
- [x] A name may have letters, digits, `_`, `-` and `.` only. Refuse `;`, `=`, quotes and spaces.
- [x] Do not touch entries that OptiScaler added.

**Tests:** add, change and remove keep the other entries; a bad name is refused.

### Task 22: Shader caches: clean several, and back up (medium, after task 5)

**Read first:** what task 5 built; `delete_chosen_shader_caches`, `backup_one_shader_cache`, `pack` and `back_up` in `src/core/cleanup.blood`; `chosen_shader_caches` in `src/state.blood`

An earlier round ticked this task, but there is no button, job or test, and the two functions are unsafe. Correct them:

| Function | What is wrong |
|---|---|
| `delete_chosen_shader_caches` | deletes any path it is given, also while Steam runs, and stops at the first failure |
| `backup_one_shader_cache` | always returns `""`, compares only the last part of the path, and says nothing if no cache matched |

- [ ] `delete_chosen_shader_caches(root, paths, launcher) -> (u64, Vec<(str, str)>)`: the bytes that are free again, and each path that failed with its reason. Measure the size first, call `remove_shader_cache` in `try { } catch { }` for each path, and add the size only if it worked.
- [ ] `backup_one_shader_cache(name, root, path, dir) -> str`: fail unless `shader_caches(root)` contains exactly `path`, then return `back_up(name, path, dir)`. If `back_up` refuses a folder without `drive_c`, call `pack` in the same way as `back_up` does.
- [ ] Jobs `RemoveShaderCaches { launcher, paths }` and `BackUpShaderCache { launcher, path }` in the `tidy(...)` group. The text of `.Tidied` says how much space is free again, and names the caches that failed.
- [ ] Messages `ChooseShaderCache { path }` (adds or removes it in `s.chosen_shader_caches`), `ChooseAllShaderCaches` and `RemoveChosenShaderCaches`. Add the last one to `question_of`. Every change of the choice sets `s.confirming = ""`, so that a second click never deletes another choice.
- [ ] In the list of task 5: a button "Choose" or "Chosen" in each row, "Choose all", and "Delete chosen (SIZE)". The last one is grey when nothing is chosen.
- [ ] Mark a cache as "unused" if no game in `s.games` has this App ID, and as "large" from 5 GB (5,000,000,000 bytes).
- [ ] After a new search or a deletion, drop paths from the choice that are not in the list.

**Tests:** only the chosen ones go; a path outside `shadercache` is refused and the others still go; a failure is named and not counted; nothing goes while Steam runs; the backup returns a path that exists; an unknown cache fails.

### Task 23: Check Gamescope options against the installed version (medium)

**Read first:** `FLAGS`, `scope` and `has_flag` in `src/core/overlay.blood`; `screen_page` in `src/ui/editor.blood`; the job `Tell` in `src/jobs.blood`

Gamescope is not on this computer. This is how its help looks; use it in the tests:

```text
usage: gamescope [options...] -- [command...]

Options:
  --help                         show help message
  -W, --output-width             output width
  -r, --nested-refresh           game refresh rate (frames per second)
  --sharpness, --fsr-sharpness   upscaler sharpness from 0 (max) to 20 (min)
  --hdr-enabled                  enable HDR output
```

- [x] FSR sharpness (`--sharpness`) is in the window.
- [ ] `pub fn known_flags(help: str) -> Vec<str>` in `overlay.blood`: take each line that starts with spaces and then `-`. Split it at spaces, take words from the left while they start with `-`, and remove a `,` at the end. The text above gives `--help`, `-W`, `--output-width`, `-r`, `--nested-refresh`, `--sharpness`, `--fsr-sharpness`, `--hdr-enabled`.
- [ ] `pub fn flag_there(known: Vec<str>, names: Vec<str>) -> bool`: true if `known` is empty, or if it has one of the names. `names` are all forms of one option in `FLAGS`, without the empty ones.
- [ ] Job `ReadGamescope`: run `gamescope --help`, and join stdout and stderr, because it can write to either. Do not look at the exit code. If the program is missing or fails to start, report an empty list. Send the job once, when the screen page opens first and `gamescope` is in `s.system.wrappers`.
- [ ] `src/state.blood`: a field for the list, and one that says that it was asked for.
- [ ] `screen_page`: make a field grey if `flag_there` is false, with the text "Your Gamescope does not have this option". An option that is already in the draft can still be removed.

**Tests:** the text above with and without the line of `--hdr-enabled`; a description that has a word with `-` in it adds nothing; an empty text makes nothing grey; the second opening of the page sends no second job.

### Task 24: Player reports by distribution and graphics card (hard, in parts)

**Read first:** all of `src/core/community.blood` (most of all `add`, `written`, `read` and `best`) and its tests

Checked with a real archive from 2020; each field can be missing or empty:

```json
{"app": {"steam": {"appId": "570"}}, "timestamp": 1577836800,
 "systemInfo": {"cpu": "AMD Ryzen 5", "gpu": "NVIDIA GeForce GTX 980 Ti", "gpuDriver": "NVIDIA 396.54", "kernel": "5.4", "os": "Ubuntu 18.04.1 LTS", "ram": "16 GB"},
 "responses": {"verdict": "yes", "variant": "official"}}
```

Other real values: `gpu` "Radeon RX 590"; `os` "Manjaro Linux", "Debian GNU/Linux 10 (buster)". `timestamp` is in seconds since 1970.

**Part A: count and save**

- [ ] `fn maker_of(gpu: str) -> u64`, without regard to upper and lower case. 0 = AMD: has `radeon`, `amd` or `ati ` at the start. 1 = NVIDIA: has `nvidia`, `geforce`, `gtx`, `rtx` or `quadro`. 2 = Intel: has `intel`. 3 = unknown. Test NVIDIA first, then AMD.
- [ ] `fn family_of(os: str) -> u64`, in the same way. 0 = Arch: `arch`, `manjaro`, `endeavour`, `cachyos`, `garuda`, `steamos`, `holo`. 1 = Debian: `debian`, `ubuntu`, `mint`, `pop!_os`, `elementary`, `zorin`. 2 = Fedora: `fedora`, `nobara`, `bazzite`, `red hat`. 3 = openSUSE: `suse`. 4 = other.
- [ ] `Count` gets `like: [(u32, u32); 20]` and `newest: u64`. The place is `maker * 5 + family`, and the pair is (worked, all), as in `kinds`. Count only in `add`, where the verdict is already checked. Save no text of players.
- [ ] `written`: add `"like":{"<place>":[yes,all]}` with only the places where `all > 0`, and `"newest":<seconds>`.
- [ ] `read` and `Reports`: `like: Vec<(u64, u32, u32)>` and `newest: u64`. Without these fields they are empty and 0. A place above 19, or `yes > all`, is skipped.
- [ ] A file saved before this change has no `like`, and the app would not download the same archive again. Find where `fetch` compares `old` with the newest name, and make it fetch again if the saved file has no `"like"`.
- [ ] Tests: each maker and family with the values above; a report without `systemInfo` counts as place 19 and in `kinds`; an old saved file still loads; `read(written(x))` gives the same numbers.

**Part B: the choice in the window**

- [ ] `pub fn like_me(r: Reports, maker: Option<u64>, family: Option<u64>) -> (u32, u32)`: the sum of (worked, all) over the places that fit. `.None` fits all. The maker comes from `system.makers` and the family from `system.family`; write one function that turns each into its number.
- [ ] Two buttons beside the player reports: "All" and "Like my computer". With fewer than 5 fitting reports, show "All" and the text "Only N reports from computers like yours". With an unknown family or two graphics makers, leave that one out of the filter.
- [ ] Show "Newest report: YYYY-MM-DD" if `newest` is above 0. A job makes the date, with the program `date` and the arguments `-d`, `@SECONDS`, `+%Y-%m-%d`, in the way of `now` in `src/core/history.blood`.
- [ ] The launch options and versions stay those of all players: say so beside them.
- [ ] Tests: 4 and 5 reports; an unknown family; two makers; `newest` 0 shows no date.

**Tests:** see each part.

### Task 25: More about anti-cheat (easy)

**Read first:** `anti_cheat`, `anti_cheat_detail` and `read_anti_cheat_detail` in `src/core/compat.blood`; `badges` in `src/ui/games.blood` and in `src/jobs.blood`; `anti_cheat_detail` in `src/state.blood`

An earlier round ticked this task, but the code has faults and no tests. One entry of the real list (1,167 games):

```json
{"name": "Example", "status": "Supported", "reference": "https://example.com/news", "anticheats": ["Easy Anti-Cheat", "BattlEye"], "dateChanged": "2024-01-19T04:40:56.000Z", "storeIds": {"steam": "570"}}
```

`reference` is empty for 1,033 of them. `status` is Broken, Running, Supported, Denied or Planned. `dateChanged` can also look like `2026-12-03T02:13:03.0000000-05:00`.

Write a failing test for each fault first, then correct it:

- [ ] `game.get("reference")?` and `game.get("dateChanged")?`: one game without the field loses the whole list. Use `?? .Null`.
- [ ] An unknown status becomes `.Works`. Skip the game, as `anti_cheat` does.
- [ ] An empty `reference` becomes a link to ProtonDB, which is not the source. Use `""`. Use `""` also for a link that does not start with `https://`.
- [ ] A game without names in `anticheats` gets no detail, so its date and link are lost. Return a detail with an empty `name`.
- [ ] The two functions read the same list twice. Let `anti_cheat` take its list from `anti_cheat_detail`.
- [ ] `badges` in `games.blood`: the link button sends `.Refresh`. It must send `.Open(link)`. Use `.Open` only for a link from the function above.
- [ ] The keys are wrong: the code asks for `anti-cheat-link` and `anti-cheat-date`. The right ones are `anti_cheat_link` and `anti_cheat_date`. They are in `locales/` but not in `src/i18n.blood`, like `anti_cheat_name` and `anti_cheat_date_old`. Add all four to the 7 catalogs, and give `anti_cheat_link` the words "Source" and `anti_cheat_date_old` "This may be out of date".
- [ ] Show the date itself: its first 10 letters. Show it, the names and the link on the game's page (`help_page`), not as more labels in the list of games. The list keeps the one label it had.
- [ ] `pub fn is_old(date: str, today: str) -> bool` in `compat.blood`: both start with `YYYY-MM-DD`. It is old if `date` is before the same day one year earlier; the text order is the date order. An empty or damaged date is not old. `today` comes from `history.now()` in the job `badges`.
- [ ] For `.Works`, add the sentence: "It works only if the game's developer turned on Linux support." Add its key in all 14 places.

**Tests:** in `compat_tests.blood`: two anti-cheats; no `dateChanged`; no `reference`; an `http` link; an unknown status; `is_old` with 364 and 366 days. In `ui_tests.blood`: the button sends `.Open` with the link, and a game without a link has no button.

### Task 26: Signatures of downloads (no code: a note and an end)

Checked on 2027-01-01 (newest releases of the sources in `src/core/releases.blood`): no `.sig`, `.asc` or `.minisig` file was found. Only Rosemary has attestations (`*.intoto.jsonl`). Most sources have SHA-256 or SHA-512 sums, which the app checks. Sources that build in GitHub Actions were not checked.

- [ ] In `docs/context/core.md`, add one line: sums are checked; no source publishes a signature (2027-01-01).
- [ ] Under "Not planned" in this file, add: "Signatures of downloads: no source publishes one. Look again if one starts to."
- [ ] Write no code and add no package.

### Task 27: Repair tools with the same name (hard, after task 8, in parts)

**Goal:** give a tool folder its own internal name, and move the games that should use it.

**Read first:** `same_names` and `read_name` in `src/core/scan.blood`; `users`, `Edit` and `apply` in `src/core/changes.blood`; `save_closed` in `src/core/history.blood`; `put_text` and `save_all` in `src/core/store.blood`

`compatibilitytool.vdf` looks like this. The internal name is the key inside `compat_tools`:

```text
"compatibilitytools"
{
  "compat_tools"
  {
    "GE-Proton9-20"
    {
      "install_path" "."
      "display_name" "GE-Proton9-20"
    }
  }
}
```

**Part A: change the name in the text.** New file `src/core/rename.blood`. It writes nothing.

- [ ] `pub fn renamed(text: str, new: str) -> str`: change only the key inside `compat_tools`. All other bytes stay, also comments and `display_name`. Fail if there is not exactly one key, or if `new` is empty or has `"`, `\`, `/` or a line break.
- [ ] Find the key as `read_name` does, with the parser of the app. Do not replace text by searching for the old name: it is also in `display_name`.
- [ ] `pub struct Plan { pub folder: str, pub old: str, pub new: str, pub games: Vec<u64> }` and `pub fn plan(launcher, folder, games: Vec<u64>) -> Plan`. `new` is the name of the folder. Refuse if the folder is a link or its `canonicalize` is outside `compatibilitytools.d`, if `old == new`, or if another tool already has `new`, also one of Valve's.
- [ ] Tests: the text above; a comment stays; two keys are refused; a link is refused; a taken name is refused.

**Part B: do it, go on, and undo**

- [ ] The plan is saved as `<config>/rename.json` with `store.save`. The steps of `pub fn run(plan, launcher, dirs)`:

| Step | What | If it is already done |
|---|---|---|
| 1 | save the plan | go on |
| 2 | copy the vdf to `compatibilitytool.vdf.bak`, only if that is not there | go on |
| 3 | write the new vdf with `store.put_text` and `save_all` | the name is `new`: go on |
| 4 | move the games with `.Tool { app_id, tool: .Some(new) }` through `history.save_closed` | setting it again is harmless |
| 5 | delete the plan, then the `.bak` | end |

- [ ] So `run` can be called again after a stop at any step. Refuse at the start while `processes.running(launcher)` is true.
- [ ] `pub fn undo(plan, launcher, dirs)`: move the games back to `old`, put the `.bak` back, delete the plan. It can be called again too.
- [ ] `pub fn waiting(dirs) -> Option<Plan>`: the saved plan. A damaged file gives `.None` and stays.
- [ ] Tests: for a stop after each of the steps 1 to 4 (make the files as they are then), `run` ends well, and `undo` gives the first files back. Nothing is written while Steam runs.

**Part C: the window**

- [ ] In the warning of task 8: "Give it its own name" for each folder. It shows the file, the old and the new name, and a list of the games that use the old name. The user chooses the games that move; at first none is chosen.
- [ ] "Change" is grey while Steam runs. Ask twice.
- [ ] When the app starts and `waiting` has a plan, show "A change was not finished", with "Continue" and "Undo".
- [ ] Tests in `state_tests.blood`: the first click sends no job; the job has only the chosen games; a waiting plan shows both buttons.

**Tests:** see each part.

### Task 28: Pause, order and schedule downloads (medium, in parts)

**Read first:** `start_next`, `drop_at`, `cancel`, `cancel_all`, `follow` and `queued` in `src/state_tools.blood`; `Progress`, `fetch`, `attempt` and `forget` in `src/core/download.blood`; `progress.cancelled` in `src/app.blood`; `download_row` in `src/ui/panels.blood`; `src/model_tests.blood`

Two things to know. `fetch` deletes the part on disk when it is cancelled (`forget(part)`), so a pause needs its own sign. `follow` always drops the first download of the queue, so a paused one needs its own way there.

**Part A: pause**

- [ ] `Progress` gets `paused: std.sync.Atomic<bool>`, beside `cancelled`. Add `is_paused(p)`. Everywhere that `is_cancelled` ends the loop or the reading in `download.blood`, stop for a pause too.
- [ ] In `fetch`, before the check for `is_cancelled`: if it is cancelled, as now. Else if it is paused, do not call `forget`, and fail with "paused". A cancel that comes together with a pause wins.
- [ ] While unpacking, a pause does nothing: that step is short. The button is grey then.
- [ ] State: `paused: bool` (the queue stands still) and `pausing: bool` (the running one should stop). In `src/app.blood`, store `s.pausing` in `progress.paused` in the same two places as `s.stopping`. `start_next` returns at once if `s.paused`, and sets `pausing` to false.
- [ ] Messages `PauseDownloads` and `ContinueDownloads`. Pause sets both fields; `pausing` only if something runs. Continue sets `paused` to false and calls `start_next`.
- [ ] `follow`: if `why` is not empty, `s.pausing` is true and `s.stopping` is false, then set `running` and `pausing` to false, and return. Do not drop the download, show no error, and do not start the next one. If the download ended well in spite of the pause, go the normal way; `start_next` then waits.
- [ ] Cancel a paused download: it does not run, so `drop_at` takes it out. Its part stays on disk: send a job that calls `install`'s `forget_unused(part_path(...))`.
- [ ] `download_row`: "Pause" or "Continue" on the first row, and "Paused" in place of the speed.
- [ ] Tests: in `download_tests.blood`, a pause keeps the part and the next `fetch` asks for the rest (`Range`); a cancel removes it. In `state_tests.blood`, pause then continue keeps the order; cancel after pause removes only this one; a new download does not start while paused. Add pause to the model in `model_tests.blood`.

**Part B: order**

- [ ] `pub fn move_up(mut s, idx)` and `move_down`. The first row is fixed while it runs or is paused. `idx` 1 cannot go up then. An `idx` outside the list does nothing.
- [ ] Buttons "Up" and "Down" in `download_row`, grey where they do nothing.
- [ ] Tests: three downloads, each move, both ends, and the running one stays first.

**Part C: start at an hour**

- [ ] State: `start_at: Option<u64>` (the hour, 0 to 23). It is not saved: it is for this run of the app only.
- [ ] `pub fn is_time(now: u64, hour: u64, asked: u64) -> bool` with minutes since midnight: `asked` is when the user chose it. It is true once `now` has passed `hour * 60` after `asked`, also over midnight. The hour that is now means tomorrow.
- [ ] Choosing an hour pauses the queue (part A). The state reads no clock: take the time from a small job that returns `history.now()`, once a minute while `start_at` is set, on `.Tick`. When it is time, clear `start_at` and continue.
- [ ] A row above the queue: "Start at", the hour with "−" and "+", and "Works only while this app is open."
- [ ] Tests: asked at 22:00 for 2; asked at 1:00 for 2; asked at 2:30 for 2; "Continue" by hand clears the hour.

**Part D: two downloads at the same time.** Do this last.

- [ ] Measure first: with two sources, compare the time of two downloads one after another and at the same time with `curl`, three times each. Write the numbers here.
- [ ] If two at the same time are not at least 20% faster, write "not worth it" under "Not planned" with the numbers, and end: tick the other steps with "(not needed)".
- [ ] Put `running`, `stopping`, `pausing` and `progress` in one struct per download, a list in place of the single fields, and give each report the id of its download. Do this without a change in behavior first; all tests must pass.
- [ ] Then start a second one if its source is another host. `follow` takes the download with this id, not the first.
- [ ] Unpacking and changes to launcher files stay one at a time: one lock around `unpack`. The speed limit is shared: each gets half while two run.
- [ ] Tests: the second ends first; cancel one, the other goes on; both unpack one after another; the speed limit counts for both together.

**Tests:** see each part.

### Task 30: Controller settings (medium)

**Read first:** `read` and its tests in `src/core/gamepad.blood`; `read_pads` in `src/app.blood`; every place with `update_every` (`git grep -n update_every -- src`), which is the setting to copy

- [ ] `read(mut pad, event, now, swap: bool = false)`: in the `match number` of the buttons, 0 gives `.Escape` and 1 gives `.Enter` if `swap` is true. This is the only place for it.
- [ ] A setting `swap_buttons: bool`, off at first. Follow "Adding a setting" above.
- [ ] `read_pads` passes `s.settings.swap_buttons`. Holding a button while the setting changes must do nothing bad: only the press counts.
- [ ] A switch on the settings page: "Swap confirm and back (Nintendo controllers)".
- [ ] Vibration: do not build it. The app opens only `/dev/input/js*`, for reading; vibration needs write access to `/dev/input/event*`. Write this under "Not planned".

**Tests:** with the swap, buttons 0 and 1 change places, and 4, 5 and the axes stay; without it, all is as before; an old settings file without the field loads.

### Task 31: Decky: install updates by itself (medium, in parts)

**Read first:** `docs/context/decky.md`; all of `integrations/decky/main.py`, `test_main.py` and `src/index.tsx`

Already there: `_check` looks for updates and sends the event `updates`. `outdated()` returns a list of `{"tool": ..., "latest": ...}`. The command `update TOOL` updates one tool. After an install, the panel says "Restart Steam to see new versions."

**Part A: `main.py`**

- [ ] The setting: `settings.json` in `decky.DECKY_PLUGIN_SETTINGS_DIR`, `{"auto": false}`. A missing or damaged file means `false`. Write to a temporary file in the same folder, then `os.replace`. Methods `get_auto()` and `set_auto(on)`; `set_auto` accepts only `True` or `False`.
- [ ] `game_runs(proc="/proc")`: true if a process has a `cmdline` whose first word ends with `/reaper` and whose second is `SteamLaunch`. Words are split by `\0`. Skip a process that is gone or cannot be read. This is `is_game` in `src/core/processes.blood`.
- [ ] `_install(found)`: for each tool, stop if `game_runs()` is true; then `await self._run("update", tool)` in its own `try`. Collect `{"tool", "latest", "ok", "why"}`. At the end, `decky.emit("installed", results)`, if there are any.
- [ ] `_check`: after the event `updates`, and only if `get_auto()` is true, call `_install` with **all** found updates, not only the new ones, so that what waited for a game is tried again. Remember (tool, version) that failed, and do not try it again until Decky restarts.
- [ ] A failure in `_install` must not end `_check`.
- [ ] Tests in `test_main.py`, with its stub program: switch off; a game runs; no game runs; one of two fails and the other is installed; a damaged settings file; a failed one is not tried again.

**Part B: the panel**

- [ ] In `index.tsx`: a `ToggleField` "Install updates when no game runs", with `get_auto` and `set_auto`. If saving fails, show the old value.
- [ ] Listen to `installed`, beside the listener for `updates`, and remove it in the same place. Show each tool with its version, or the reason if it failed, and one toast when all are done.
- [ ] Use the line about restarting Steam that is there. Add no button that restarts Steam.
- [ ] Run `cd integrations/decky && npm test && npm run build`.

**Tests:** see part A.

### Task 32: Storage overview (easy, after tasks 5, 15 and 18)

**Read first:** the part "space" in `draw_system` in `src/ui/system.blood`; the jobs `Sizes` and `FreeSpace` in `src/jobs.blood`; `size_of` in `src/core/install.blood`; `backup_dir` and `shader_caches` in `src/core/cleanup.blood`; `list` in `src/core/prefixes.blood`

- [ ] `pub struct Storage { pub tools: u64, pub prefixes: u64, pub shaders: u64, pub backups: u64, pub cache: u64 }`, and a job `MeasureStorage` that fills it for all launchers.
- [ ] Count each folder once: collect the paths, replace each by `paths.canonicalize`, drop the same ones, and drop a path that is inside another of the same group. Put this in a function with its own test.
- [ ] The sources: `scan.installed_tools`, `prefixes.list`, `shader_caches` of each Steam launcher, `backup_dir(dirs, data)`, and `dirs.cache`. A folder that is not there counts 0.
- [ ] In the part "space": a button "Measure", then five lines with the size and a button that opens the page or part where the user can clean up. The free space is already there.

**Tests:** a tool folder and a link to it count once; a folder inside another counts once; a missing folder gives 0.

### Task 33: "Fix my game" button (medium, after tasks 6 and 20, in parts)

**Goal:** one button runs the checks that are already there and lists what to do.

**Read first:** `help_page` in `src/ui/editor.blood`; `read_log` and `report_of` in `src/core/help.blood`; `problems` in `src/core/status.blood`; `problems` in `src/core/cleanup.blood`; `best` in `src/core/community.blood`

**Part A: the list.** New file `src/core/fix.blood`. It reads what it is given and changes nothing.

- [ ] `pub enum Fix { None, FixLink, ResetPrefix, Component(str), InstallTool, OpenLink(str), OpenPage(str) }` and `pub struct Finding { pub key: str, pub words: Vec<str>, pub fix: Fix }`. `key` is a translation key.
- [ ] `pub fn findings(...) -> Vec<Finding>` takes the results that exist already, in this order:

| Order | From | A finding if | Fix |
|---|---|---|---|
| 1 | `s.problems` of this game | there is one; if `missing`, the tool | `InstallTool` for a missing version, else `OpenPage("options")` |
| 2 | `s.system.checks` | `ok` is false | `OpenPage("system")` |
| 3 | `cleanup.problems` | there is one | `FixLink` for `BadLink`; `ResetPrefix` for `NoDrive` and `NoRegistry`; `None` for `NoRights` |
| 4 | causes of the log | there is one | `Component` for a known DLL of task 6, `ResetPrefix` for `log_prefix`, else `None` |
| 5 | anti-cheat | `.Blocked` | `OpenLink(source)`, if there is one |
| 6 | player reports | `best` names a kind other than the one in use | `OpenPage("tool")` |

- [ ] Each result is an `Option`: `.None` means turned off or not readable. Leave it out and go on. Do not name the same `key` with the same `words` twice.
- [ ] Tests in `fix_tests.blood`: nothing found; two problems in the right order; one result is `.None` and the others stay; the same problem twice.

**Part B: the button**

- [ ] A button "Fix my game" at the top of `help_page`. It sends the jobs that read what is missing (`ReadHelp`, `ReadCommunity`), and shows the list when they have answered. Each row: what was found, what it means, and the button of its `Fix`, which sends the message that exists for it. Never fix without a click.
- [ ] Before a fix, one line says what it changes, such as "Backs up the prefix, then makes it new". Fixes that ask twice still do.
- [ ] If nothing is found: "No known problem was found", and the button for the Proton log.
- [ ] Keep what was done in `<config>/fixes.json`: time, game, key of the fix, and whether it worked; at most 50, `store.save`, in the form of `history.blood`. Write no launch options.
- [ ] Add these lines to the bug report through `shared(...)` in `help.blood`, so that private details are hidden.
- [ ] After a fix: "Start the game, close it, then look again." The button "Look again" runs the checks once more.
- [ ] Tests: no message is sent before a click; a failed fix is kept as failed; 51 fixes keep 50; the report has no home folder in it.

**Tests:** see each part.

### Task 34: Better recommendations (medium, in parts)

**Read first:** `recommend` in `src/editor.blood` and in `src/state_editor.blood`; `best_build` in `src/core/system.blood`; `best` in `src/core/community.blood`; `Setup`, `working` and `remember` in `src/core/help.blood`

**Part A: choose, with a reason.** New file `src/core/advice.blood`. No window.

- [ ] `pub enum Why { Worked, Players { yes: u32, all: u32 }, Usual }` and `pub struct Advice { pub tool: str, pub options: Option<str>, pub why: Why }`.
- [ ] `pub fn choose(working: Option<Setup>, reports: Option<Reports>, usual: Option<str>, installed: Vec<str>, refused: Vec<str>) -> Option<Advice>`. Take the first that fits:
  1. `working`, if its tool is in `installed`. Its options come with it.
  2. The reports: of `reports.versions` (the most used first), the first that is in `installed`. The numbers are those that `best` gives. If `best` gives nothing, skip this.
  3. `usual`, which is today's `best_build`.
- [ ] A tool in `refused` is skipped in each of the three. Names must be the same text: do not match parts of a name.
- [ ] Save answers in `<config>/answers.json`: key `history.key(launcher, app_id)`, then `{"tool": "yes" or "no"}`. `refused(dirs, launcher, app_id)` gives the tools with "no". Use `store.load` and `store.save`.
- [ ] Tests: each of the three sources; a version that is not installed is skipped; a "no" skips the first and gives the next; no reports; nothing fits gives `.None`.

**Part B: the window**

- [ ] `recommend` uses `advice.choose`. The editor already holds the working setup and the reports if they were read. If they were not, it uses what is there and does not wait.
- [ ] Show the reason in one sentence: "This setup worked for you before", "14 of 16 players said it works", or "The newest installed version". Add the keys in all 14 places, with gaps for the numbers, as other keys with `{}` or similar do.
- [ ] It fills in the draft, as now. The game changes only when the user saves, and the history keeps the way back.
- [ ] After the user saved a recommended setup and the game was started, the editor asks "Did it work?" with "Yes" and "No". "Yes" also marks the setup as working, with the message that exists. "No" offers the next advice. The answer stays on this computer.
- [ ] Tests: a "no" is not offered again for this game, but is for another; the draft changes and `s.pending` does not.

**Tests:** see each part.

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

- There: backup; restore; open the folder; delete unused prefixes; size of a game's prefix
- Task 18: size of all prefixes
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

- There: missing DLL found in the log; DLL overrides
- Task 6: DLLs; Visual C++; DirectX; .NET; Media Foundation; list per game; remove; Protontricks; show the prefix first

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

- There: graphics card; gaming tools; processor; graphics driver; kernel; desktop; Wayland or X11; memory; free disk space for each Steam library and the cache folder
- Task 16: instruction set; Vulkan version; Mesa version; NVIDIA version; storage type

**3. Diagnostics**

- There: Vulkan; 32-bit libraries; missing packages with the command; report to copy; report without the window
- Task 16: conflicting drivers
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

- There: install; update; uninstall one; uninstall all versions of a tool (leaving locked and used ones); categories; installed list; versions; a certain version; newest stable; previews and nightly builds; both side by side; update one or all; look for new versions; missing GE-Proton versions; links; niche and legacy filter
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

- There: help; list; search by name and description; outdated; `cache clear`; install; uninstall; update one or all; JSON; for one launcher; versions; used by Decky; `version`; `sync`
- Task 35: use with Flatpak
- Not planned: Meta Package Manager: the work is in that project
- Task 40 (confirm): several launchers in one command

**12. Preferences**

- There: all five themes; language; controller navigation; update check at the start and how often; HTTP and SOCKS proxy; speed limit; GitHub mirror; niche and legacy tools; clear lists and archives; system check page
- Task 30: confirm button; vibration
- Task 31: background updates
- Not planned: GitHub and GitLab token
- Task 40 (confirm): moving the default prefix

**13. Maintenance**

- There: native, Flatpak and Snap Steam; separate libraries; notifications; progress; cancel; partial downloads; cached lists; clean the cache; mirror; check size and digest; installation guide in `README.md`; F1 opens the README
- Task 8: show duplicate names; games they affect
- Task 27: repair the names; continue an interrupted repair; shared folders
- Task 40 (confirm): troubleshooting guide

**14. Distribution**

- There: GitHub releases; AppImage; native packages (deb, rpm, pacman); GPL-3.0
- Task 35: Flathub
- Task 40 (confirm): packages by the community, such as the AUR

## To try by hand

Tests cover these, but they need a person and real devices or programs.

- [ ] Move through the window with a real controller.
- [ ] Install versions from files with a real file manager: "open" (Ctrl+O), and copy then Ctrl+V on the page of versions. Both work in the window with stand-ins. If the file manager offers only a list of addresses and no text, the message is "No copied file found. Press Ctrl+O to choose a file."

## Limits of Blood 0.0.28

Nothing to do here until the library changes.

- No file can be dropped on the window. The button "install from a file" does the same.
- A copied file is found only if the file manager also offers its path as text: `ui.desktop.clipboard_read_files` answers "unsupported" on Linux.
- The mouse wheel scrolls less on X11, and the scroll bar shows the place but cannot be dragged.

## Decided

- No GitHub token (2026-12-29).
- Never ignore the proxy setting and connect directly.
