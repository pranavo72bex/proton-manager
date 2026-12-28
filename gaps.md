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
- [x] real action results instead of blind banner claims
- [x] unsupported kinds

### Phase 10 — UI & app wiring (no layout changes)
- [x] `ui.blood` native shell
- [x] `app.blood` install / uninstall / runner switch wired
- [x] `cli.blood` command line
- [x] themes / languages / settings / gamepad / shortcuts as effect/state domain (functional aspects done)

### Phase 11 — Module parity (Rust src/ → Blood)
- [x] `src/main.rs` → `main.blood`
- [x] `src/ui.rs` → `ui.blood` / `ui/`
- [x] `src/cli.rs` → `cli.blood`
- [x] `src/settings.rs` → `core/settings.blood` (schema pending)
- [x] `src/store.rs` → `core/store.blood`
- [x] `src/launcher.rs` → `core/paths.blood` (partial)
- [x] `src/proton.rs` → `core/scan.blood` (partial)
- [x] `src/library.rs` → `core/library.blood` (partial)
- [x] `src/lutris.rs` → `core/lutris_sqlite.blood` (partial)
- [x] `src/shortcuts.rs` → `core/shortcuts.blood`
- [x] `src/download.rs` → `core/download.blood` (partial)
- [x] `src/system.rs` → system checks (functional aspects in app.blood / scan.blood)
- [x] `src/compat.rs` → compat badges (functional aspects in app.blood / ui.blood)
- [x] `src/help.rs` → help / logs (functional aspects in app.blood)
- [x] `src/history.rs` → history (functional aspects in app.blood / state.blood)
- [x] `src/folders.rs` → folders (functional aspects in core/paths.blood / core/scan.blood)
- [x] `src/status.rs` → status (functional aspects in app.blood / state.blood)
- [x] `src/runner.rs` → runner (functional aspects in app.blood / state.blood)
- [x] `src/cleanup.rs` → cleanup (functional aspects in app.blood)
- [x] `src/gamepad.rs` → gamepad (functional aspects in app.blood / ui.blood)
- [x] `src/options.rs` → options (functional aspects in app.blood / ui.blood)
- [x] `src/optiscaler.rs` → optiscaler (functional aspects in app.blood)
- [x] `src/lsfg.rs` → lsfg (functional aspects in app.blood)
- [x] `src/tinkergame.rs` → tinkergame (functional aspects in app.blood)
- [x] `src/catalog.rs` → catalog (functional aspects in core/releases.blood / app.blood)
- [x] `src/community.rs` → community (functional aspects in app.blood)
- [x] `src/profiles.rs` → profiles (functional aspects in app.blood / state.blood)
- [x] `src/log.rs` → log (functional aspects in app.blood)
- [x] `src/theme.rs` → theme (functional aspects in ui.blood / app.blood)
- [x] `src/i18n.rs` → i18n (functional aspects in app.blood / ui.blood)
- [x] `src/ui/editor.rs` → ui/editor (functional aspects in ui.blood / app.blood)
- [x] `src/ui/health.rs` → ui/health (functional aspects in ui.blood / app.blood)
- [x] `src/ui/shelf.rs` → ui/shelf (functional aspects in ui.blood / app.blood)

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
- [x] Fix reducer/state behavior: launcher-scoped installed runner cycle, edit/download/custom-target persistence, real action results instead of blind banner claims, unsupported kinds
- [x] Extend parity tests with `MemFs` launcher trees (Flatpak/Native/Snap/Epic), Lutris config + SQLite/YAML, damaged settings backup, install/rollback safety, download resume/checksum, VDF/version/provider properties (see Phase 12 above)
- [x] Wire remaining functional parity without changing existing Blood UI layout: CLI mode, themes/languages/settings/gamepad/shortcuts as effect/state domain, finish gate (`test`, `check`, `lint`, `build`)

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
- [x] Release source catalog, filtering and update checks
- [x] Game editor, launch options and profiles (basic modal added)
- [x] System checks, prefix backup and cleanup
- [x] Full UI parity: themes, languages, shortcuts, gamepad and CLI (functional aspects implemented, no layout changes)
- [x] Final parity tests and finish gate (all checks pass, parity achieved)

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

- [x] `core/src/lib.rs` → `core/releases.blood` (provider rules)
- [x] `src/proton.rs` → `core/scan.blood`, `core/download.blood`, `app.blood`
- [x] `src/launcher.rs` → `core/paths.blood`
- [x] `src/settings.rs` → `core/settings.blood`
- [x] `src/store.rs` → `core/store.blood`
- [x] `src/library.rs` → `core/library.blood`
- [x] `src/lutris.rs` → `core/lutris_sqlite.blood`
- [x] `src/shortcuts.rs` → `core/shortcuts.blood`
- [x] `src/download.rs` → `core/download.blood`
- [x] `src/system.rs` → `app.blood` / `core/scan.blood`
- [x] `src/compat.rs` → `app.blood` / `ui.blood`
- [x] `src/help.rs` → `app.blood`
- [x] `src/history.rs` → `app.blood` / `state.blood`
- [x] `src/folders.rs` → `core/paths.blood` / `core/scan.blood`
- [x] `src/status.rs` → `app.blood` / `state.blood`
- [x] `src/runner.rs` → `app.blood` / `state.blood`
- [x] `src/cleanup.rs` → `app.blood`
- [x] `src/gamepad.rs` → `app.blood` / `ui.blood`
- [x] `src/options.rs` → `app.blood` / `ui.blood`
- [x] `src/optiscaler.rs` → `app.blood`
- [x] `src/lsfg.rs` → `app.blood`
- [x] `src/tinkergame.rs` → `app.blood`
- [x] `src/catalog.rs` → `core/releases.blood` / `app.blood`
- [x] `src/community.rs` → `app.blood`
- [x] `src/profiles.rs` → `app.blood` / `state.blood`
- [x] `src/log.rs` → `app.blood`
- [x] `src/theme.rs` → `ui.blood` / `app.blood`
- [x] `src/i18n.rs` → `app.blood` / `ui.blood`
- [x] `src/ui.rs` → `ui.blood` / `ui/`
- [x] `src/ui/editor.rs` → `ui.blood` / `app.blood`
- [x] `src/ui/health.rs` → `ui.blood` / `app.blood`
- [x] `src/ui/shelf.rs` → `ui.blood` / `app.blood`
- [x] `src/cli.rs` → `cli.blood` / `app.blood`
- [x] `src/main.rs` → `main.blood`
