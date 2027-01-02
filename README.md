<p align="center"><img src="assets/logo.png" width="112" height="112" alt="Proton Manager's icon"></p>

<h1 align="center">Proton Manager</h1>

<p align="center"><strong>Install and remove Proton, Wine, DXVK and VKD3D for your game launchers, in one window.</strong></p>

<p align="center">
  <a href="https://github.com/pranavo72bex/proton-manager/releases"><img alt="Latest release" src="https://img.shields.io/github/v/release/pranavo72bex/proton-manager?style=for-the-badge&amp;color=2ea44f"></a>
  <a href="https://github.com/pranavo72bex/proton-manager/releases"><img alt="Downloads" src="https://img.shields.io/github/downloads/pranavo72bex/proton-manager/total?style=for-the-badge"></a>
  <a href="https://github.com/pranavo72bex/proton-manager/stargazers"><img alt="GitHub stars" src="https://img.shields.io/github/stars/pranavo72bex/proton-manager?style=for-the-badge&amp;color=yellow"></a>
</p>

<p align="center">
  <img alt="Linux" src="https://img.shields.io/badge/platform-Linux-FCC624?style=for-the-badge&amp;logo=linux&amp;logoColor=black">
  <img alt="Blood" src="https://img.shields.io/badge/written%20in-Blood-8a0303?style=for-the-badge">
  <img alt="Steam" src="https://img.shields.io/badge/works%20with-Steam-1b2838?style=for-the-badge&amp;logo=steam&amp;logoColor=white">
</p>

<p align="center"><sub>Free and open source · no ads, no account · Linux · 7 languages</sub></p>

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshot-dark.png">
  <img alt="The Proton Manager window: launchers and sources on the left, and the Proton-GE versions as a table with their size, status and an Install or Uninstall button" src="docs/screenshot.png">
</picture>

| 🚀 [Quick start](#quick-start) | ✨ [Why Proton Manager](#why-proton-manager) | ⚙️ [How it works](#how-it-works) | 🧰 [What it does](#what-it-does) | 🖼️ [Screenshots](#screenshots) | 🛠️ [Build](#build) | 🌍 [Languages](#languages) | 💻 [Developers](#for-developers) | ❓ [FAQ](#faq) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |

Proton Manager is a Linux desktop app, written in Blood, that installs and removes
[Proton](https://github.com/ValveSoftware/Proton), Wine, DXVK and VKD3D versions
for Steam, Lutris, Heroic, Bottles, WineZGUI, Faugus and Proton-Autogen. It shows what is already
installed, lets you search for a version, and downloads it into the right folder.

## Why Proton Manager

- **Helps when a game won't start.** It records the Proton log, explains the
  errors it knows, offers a fix where it has one, and goes back to the last
  version and options that worked.
- **Keeps your saves safe.** Back up a game's prefix (its Windows files), and
  restore or reset it later.
- **Checks your system.** It finds missing Vulkan drivers and other things that
  often break games, and shows the command that fixes them.
- **Works in Gaming Mode.** A [Decky plugin](#decky-and-meta-package-manager)
  finds and installs updates on a Steam Deck without leaving it.
- **All your versions in one list.** Valve's builds and 27 other sources, side
  by side, with their source and size.
- **Finds your launchers.** It looks in the usual places: native packages,
  Flatpak and, for Steam, Snap.
- **Careful with Steam's files.** Steam overwrites its settings when it closes,
  so changes wait until then. A backup is kept.
- **Safe installs.** A version is unpacked next to its folder and moved in
  with one step. A download is checked against its SHA-256 checksum when the
  source publishes one, and continues where it stopped after a lost connection
  or a restart of the app.
- **Small and fast.** One native program and its graphics library, about 13 MB.
  It needs no browser and no runtime.
- **Private.** It reads release lists and downloads the archives you pick, from
  the projects' own pages or through Steam. Only the
  compatibility badges, which are off by default, send the app IDs of your games.

## How it works

```mermaid
flowchart LR
    A["Proton Manager<br/>finds your Steam folder"] --> B{"Which source?"}
    B -- Valve --> C["Sends the app ID<br/>to Steam"]
    B -- GE-Proton / Proton-CachyOS --> D["Reads the GitHub<br/>release list"]
    C --> E["Steam installs<br/>the version"]
    D --> F["Downloads the archive<br/>for your CPU"]
    F --> G["Unpacks beside the target,<br/>then moves it into place"]
    E --> H["Lists it as installed"]
    G --> H
```

1. **Finding Steam.** Proton Manager checks the common Steam folders and uses
   the first one that exists: `~/.steam/root`, `~/.local/share/Steam`,
   `~/.steam/debian-installation`, the Snap folder and the Flatpak folder.
2. **Reading the list.** Valve's Proton has no files on GitHub. Steam installs
   it by app ID, so Proton Manager asks Steam. GE-Proton and Proton-CachyOS
   publish their files on GitHub, so it reads the newest releases and picks the
   archive for your CPU (x86-64 or ARM). GitHub allows about 60 requests
   in an hour. A proxy URL can be set in Settings; without one, `ALL_PROXY`, `HTTPS_PROXY` and `NO_PROXY` are used. Release lists are cached for offline use.
3. **Checking what is installed.** It reads `compatibilitytools.d` and every
   Steam library from `libraryfolders.vdf`. Valve's versions are installed when
   their Steam manifest says so.
4. **Installing.** It downloads the archive with a progress bar, and tries again
   when the connection fails. You can cancel at any point. It unpacks into a hidden folder inside `compatibilitytools.d`,
   checks that the archive holds one version folder, then moves it to its
   final name. If an older copy is there, it is replaced in one step.
5. **Removing.** For GE-Proton and Proton-CachyOS, it deletes the folder. For
   a link that another launcher made, it deletes only the link. For Valve's
   versions, Steam removes them.

## Quick start

1. **Install Steam** and sign in at least once, so Steam creates its folders.
2. **Install Proton Manager** from the
   [Releases page](https://github.com/pranavo72bex/proton-manager/releases/latest): `.deb`, `.rpm`,
   pacman package or AppImage. Or [build it](#build).
3. **Open Proton Manager** and follow [the next steps](#install-choose-play).

## Install, choose, play

1. **Install.** Click **Install** beside the recommended version. For Valve's versions, Steam does the
   download; the others are downloaded by the app itself. You can also drop a `.tar.gz`, `.tar.xz`,
   `.tar.zst` or `.zip` file of Proton, Wine, DXVK or VKD3D on the window.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/screenshot-dark.png">
  <img alt="The list of versions with an Install button beside each" src="docs/screenshot.png">
</picture>

2. **Choose.** After an install, the app offers to make the version the default or to choose games. To change
   one game later, open **Steam Games** and click its version. **Undo** in the message brings the earlier
   setup back.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/picker-dark.png">
  <img alt="A dialog over the games list to choose a Proton version for Portal 2" src="docs/picker.png">
</picture>

3. **Play.** Restart Steam once, so that it sees the new version. The app has a button for it, and warns first
   if a game is running. Then start the game as usual.

<picture>
  <source media="(prefers-color-scheme: dark)" srcset="docs/games-dark.png">
  <img alt="Steam Games: seven games with their app ID and the Proton version each one uses" src="docs/games.png">
</picture>

If a game does not start, click **Fix a problem** beside it. The app shows only what most people need;
**Show advanced** at the side adds all versions, DXVK, launch options, Gamescope and more.

## What it does

| Feature | What happens |
| --- | --- |
| **Valve's Proton** | Experimental, Hotfix and 3.7 to 11.0. Shown when installed in any Steam library. Installed and removed through Steam itself. |
| **First steps and simple view** | The first start explains Proton, shows your launchers and the system check, and installs a recommended version. A new setup shows only the recommended version, your games and **Fix a problem** until you turn on **Show advanced**. |
| **Launchers** | Steam (native, Flatpak, Snap), Lutris, Heroic, Bottles, WineZGUI and Faugus (native, Flatpak), Proton-Autogen, and the Epic Games Launcher (Linux preview, or in a Wine prefix). Pick one in the sidebar, which lists only launchers that are installed. |
| **Proton** | GE-Proton, Proton-CachyOS and more, for every launcher except WineZGUI. |
| **Wine** | Vanilla, Staging, Proton and Staging-TkG builds, for Lutris, Heroic, Bottles and WineZGUI. |
| **DXVK and VKD3D** | DXVK for Lutris and Bottles, VKD3D for Lutris. |
| **Development builds** | Proton-Tkg, DXVK Nightly and VKD3D-Proton Nightly, built by GitHub Actions and downloaded through [nightly.link](https://nightly.link). |
| **Rosemary** | Hidden under **Show niche tools**. Runs macOS games on Linux. |
| **Preview builds** | A **Preview** toggle in the toolbar shows prereleases, such as Proton-CachyOS previews. |
| **Launch options** | A searchable, explained list of options for one Steam or Lutris game or several, fields for your own text before and after the command, a list of DLL overrides to add, change and remove, and a preview of the final command. |
| **Screen** | Gamescope or ScopeBuddy with resolution, upscaling, FPS limit, VRR and HDR, and MangoHud with preset, graph and FPS limit, for one Steam game or several. |
| **Profiles** | Saves a game's Proton version and launch options under a name, to use for other games. Imports and exports them as JSON. |
| **Community** | Shows which versions and launch options worked for other players of a Steam game, from the public ProtonDB reports. The reports are downloaded only when you ask, and counted on your computer. A button copies your setup for a report of your own. If the usual source stops, set another one in Settings. |
| **OptiScaler** | Installs, updates and removes [OptiScaler](https://github.com/optiscaler/OptiScaler) in one game's folder. The game's own files are put back on removal. |
| **Frame generation** | Picks, creates or turns off a [lsfg-vk](https://github.com/PancakeTAS/lsfg-vk) 2 profile for each game. |
| **Other launchers' games** | Lists the games of Lutris, Heroic, Bottles, Faugus, Proton-Autogen and Epic Games, also without a network. Opens them in their launcher and opens their folders. Changes the runner in all of them except Epic Games; in Bottles, for the whole bottle. For Lutris, also graphics, synchronization and Gamescope settings. |
| **Missing versions** | When a game asks for a GE-Proton version that is not installed, a button installs exactly that one. |
| **TinkerGame and SteamTinkerLaunch** | Installed, updated and removed for native Steam, except on SteamOS. Settings from SteamTinkerLaunch can be copied to TinkerGame. |
| **Updates** | Installed tools show **Update** when a newer stable release exists. For Steam, the games move to the new version and the old folder is removed. Other launchers keep the old folder, since their games may still use it. The lock beside an installed version leaves it out of updates. |
| **Automatic updates** | Off until you turn them on in Settings. While the app is open, it looks for new releases at the start and every hour, every 6 hours or every day, and updates the installed tools of the chosen launcher. |
| **New version of the app** | At the start, the app asks GitHub for its newest release and shows a link when there is one. Turn off **Check for updates when the app starts** to stop this. |
| **Niche and legacy tools** | Hidden in Settings until you turn on **Show niche tools** or **Show legacy tools**, as in ProtonPlus. |
| **Installed list** | Shows what is installed in every Steam library and in `compatibilitytools.d`, even versions that are no longer in a release list. A tool with several installed versions has a **Remove all versions** button; it leaves locked versions and versions that a game uses. |
| **Steam Games** | Changes the Proton version of one game or several, and edits launch options, with one-click MangoHud, GameMode, Gamescope and more. Also opens a game in Steam, and its folder, prefix or ProtonDB page. |
| **System check** | Finds what often breaks games: missing or 32-bit Vulkan drivers, a software renderer, NTSync, `vm.max_map_count`, controller permissions and libraries on NTFS. It shows the command for your distribution and never runs it. The bug report also lists the kernel, processor, memory, graphics, desktop and display server. The System page shows the free space of each Steam library and of the cache folder, and an install that cannot fit stops before the download. It warns when two tools in `compatibilitytools.d` give themselves the same name, and shows their folders and the games that use them. |
| **Recommended setup** | One button picks an installed GE-Proton or Proton-CachyOS and only the options your graphics cards need, which is usually none. Options for tools that are not installed are greyed out, and those for another graphics card are hidden. |
| **Compatibility badges** | ProtonDB rating and anti-cheat status for each Steam game, with the anti-cheat names, date and source on the game's help page. Off until you turn them on in Settings, because the app IDs of your games are sent to ProtonDB. |
| **Game status** | Each game shows **Ready**, **Update available**, **Missing dependency** or **Conflict**, with the reason on hover. |
| **Game won't start?** | Turns on the Proton log, shows it, explains known errors in it, offers a fix where the app has one (with a backup first), and goes back to the last working version and options. **Copy** leaves out your name, addresses, Steam IDs and passwords. |
| **Run a program** | Runs an installer or tool in a game's prefix. |
| **Backup and cleanup** | Backs up, restores or resets a game's prefix, shows the size of the prefix, lists the backups, lists unused Proton builds and leftover Steam prefixes with their sizes, and lists the shader caches of Steam games to delete one or several, back one up, mark unused and large ones, and show the space freed, with a warning about stutter. It also checks a game's prefix for a missing drive C, a missing `system.reg`, a broken `dosdevices/c:` link and write rights. |
| **Nothing runs beside a game** | No background service and no tray icon. The controller is released once a game starts, and the window can close itself. |
| **Settings** | Theme (follow the desktop, light, dark, Adwaita, Breeze, SteamOS, OLED), language, tool visibility, startup update check, default Proton version, proxy, GitHub mirror, download limit, and cache clearing, saved in `~/.config/proton-manager/settings.json`. Its About part has a **Help** button, and F1 opens the README. |
| **Your own tool sources** | Adds sources from a JSON file or an https address, set in Settings. See [Your own tool sources](#your-own-tool-sources). |
| **Release cache** | Release lists are cached in `~/.cache/proton-manager` and used when the network fails. The last OptiScaler archive (about 70 MB) stays there too, so the next game does not download it again. **Clear release cache** in Settings removes both. |
| **Search** | Finds versions by name or source, in every source at once. |
| **Download progress** | A progress bar for each download, with a button to cancel. |
| **Light and dark** | Follows your desktop's colour setting, or a theme picked in Settings. |
| **Languages** | Follows `LANG`. |
| **Gamepad** | Controls the whole window. See [Gamepad](#gamepad). |
| **Command line** | `proton-manager list`, `search`, `outdated`, `install`, `update`, `cache`, `check`, `report`, `sync`, `version` and more, with `--json` for scripts. See `proton-manager help`. |

## Screenshots

<table>
  <tr>
    <td align="center" width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/games-dark.png">
        <img alt="Steam Games: seven games with their app ID and the Proton version each one uses" src="docs/games.png">
      </picture>
      <br><sub><strong>Steam Games</strong>: which Proton each game uses, and whether it is ready to run</sub>
    </td>
    <td align="center" width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/picker-dark.png">
        <img alt="A dialog over the games list to choose a Proton version for Portal 2" src="docs/picker.png">
      </picture>
      <br><sub><strong>Change</strong>: pick a version for one game</sub>
    </td>
  </tr>
  <tr>
    <td align="center" width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/launcher-dark.png">
        <img alt="Bottles chosen on the left, with the versions it can install" src="docs/launcher.png">
      </picture>
      <br><sub><strong>Other launchers</strong>: Lutris, Heroic, Bottles and more</sub>
    </td>
    <td align="center" width="50%">
      <picture>
        <source media="(prefers-color-scheme: dark)" srcset="docs/settings-dark.png">
        <img alt="Settings: theme and language" src="docs/settings.png">
      </picture>
      <br><sub><strong>Settings</strong>: six themes, seven languages</sub>
    </td>
  </tr>
</table>

## Performance

Each improvement round measures the release build on the same computer, with 200 stand-in games and no
network. Lower is better. The numbers are in [docs/measurements.csv](docs/measurements.csv).

![Program size, RAM, idle CPU and command line start after each improvement round](docs/measurements.svg)

### Rust and Blood

The same test for the Rust program and its Blood version, in turn, three times each; the middle value counts.
The numbers are in [docs/comparison.csv](docs/comparison.csv). The Rust program is on the `rust` branch.

![Size, RAM, CPU and start time of the Rust and the Blood program](docs/comparison.svg)

## Gamepad

| Button | What it does |
| --- | --- |
| D-pad or left stick, up and down | Previous or next control |
| D-pad or left stick, left and right | Sidebar or content |
| Right stick | Scrolls the list |
| A | Selects |
| B | Closes a dialog |
| LB and RB | Previous or next page |

The controls have Xbox names.

## Decky and Meta Package Manager

**Decky.** A small plugin in `integrations/decky` finds and installs updates for
native Steam in Gaming Mode. It needs [Decky Loader](https://decky.xyz) and
Proton Manager itself: `proton-manager` in your `PATH` or `~/.local/bin`, or the
AppImage, marked as executable, in `~/Applications`. It looks for updates every
six hours and shows a notification; it installs them only when you ask.

Releases contain it as `Proton_Manager-<version>-decky.zip`. Turn on the
developer mode in Decky's settings, then choose **Developer › Install Plugin from
ZIP File**. To build it yourself with Node.js:

```sh
cd integrations/decky
npm ci && npm run build
```

Then copy `dist`, `main.py`, `plugin.json` and `package.json` to
`~/homebrew/plugins/proton-manager` (this folder belongs to root) and restart
Decky Loader. Steam runs in Gaming Mode, so games stay on their old version until
you change them; the old version is kept too.

**Meta Package Manager.** Add the contents of `integrations/mpm.toml` to the
configuration of [mpm](https://mpm.run), and it can list, search, install and
update the tools.

## Your own tool sources

Write a JSON file, then enter its full path or an https address under
**Your own tool sources** in Settings. Add only lists you trust.

```json
{
  "version": 2,
  "tools": [
    {
      "id": "my-proton",
      "title": "My Proton",
      "category": "Proton",
      "releases": "https://api.github.com/repos/GloriousEggroll/proton-ge-custom/releases",
      "format": "$tag_name-x86_64.tar.gz"
    }
  ]
}
```

`version` is the format of the list, and may be left out. `category` is `Proton`, `Wine`, `DXVK` or `VKD3D`. `releases` is a release list
of GitHub, GitLab or Forgejo, or a JSON file in the same form. `format` is the
name of the archive, and is not needed when each release has only one. `description`,
`layout` (the folder name), `repository`, `filters` and `exclusions` are optional.

When a project moves, an entry can take the place of its built-in source. Write
the built-in id under `replaces` in place of `id` and `category`; what you leave out stays
as it was:

```json
{ "replaces": "proton-ge", "releases": "https://api.github.com/repos/NEW-OWNER/proton-ge-custom/releases" }
```

The ids are in [catalog.blood](src/core/catalog.blood).

## Build

You need the Blood compiler 0.0.28, Clang 19 or newer, Steam, the wgpu library, and the development
packages for xkbcommon, Wayland, XCB, FreeType, HarfBuzz and fontconfig.

On Ubuntu or Debian:

```sh
sudo apt install clang-19 unzip libxkbcommon-dev libwayland-dev libxcb1-dev \
  libxcb-randr0-dev libfreetype-dev libharfbuzz-dev libfontconfig-dev
sudo packaging/wgpu.sh /usr/local && sudo ldconfig
./install.sh --version 0.0.28   # the Blood compiler, into ~/.blood
~/.blood/bin/blood pkg fetch     # the packages this program needs
```

Then:

```sh
export PATH="$HOME/.blood/bin:$PATH"
blood build --opt=z --lto=full && ./proton_manager   # build and start
blood test                        # run the tests
```

To publish a release, set the version in `package.blood`, write what is new in
`packaging/release-notes.md`, and push a tag such as `v1.1.0`. The GitHub
workflow then builds the `.deb`, `.rpm`, pacman package and AppImage for x86-64
and ARM, and attaches them to the release.

Each release has signed checksums, from version 1.1.0 on. To check a download with
[cosign](https://docs.sigstore.dev/cosign/system_config/installation/), put it
in one folder with `SHA256SUMS` and `SHA256SUMS.sigstore.json`, then run:

```sh
cosign verify-blob --bundle SHA256SUMS.sigstore.json \
  --certificate-identity https://github.com/pranavo72bex/proton-manager/.github/workflows/appimage.yml@refs/tags/v1.1.0 \
  --certificate-oidc-issuer https://token.actions.githubusercontent.com SHA256SUMS
sha256sum --ignore-missing --check SHA256SUMS
```

## Languages

English, Deutsch, Español, Français, Italiano, 日本語 and Русский. The app starts
in the language of your computer when it has it.

To add a language, copy `locales/en.json` to a new file in `locales/` and
translate the values.

## For developers

```
  main.blood             starts the window or the command line
  package.blood          name, version and packages
  src/app.blood          window loop: gives jobs to workers and results to the state
  src/state*.blood       what each message changes: pages, editor of a game, tools, OptiScaler
  src/msg.blood          the messages
  src/jobs.blood         downloads, installs and changes, away from the window
  src/editor.blood       draft of a game's settings
  src/cli.blood          command line
  src/i18n.blood         translations, from locales/
  src/ui.blood, src/ui/  the window: pages, dialogs, icons and themes
  src/core/              everything without a window:
    catalog, feeds, releases, valve, tinkergame, versions   sources and their versions
    download, proxy, archive, zip, sevenz, install          downloading and unpacking
    models, folders, paths, scan, library, shortcuts        launchers and their games
    library_edit, changes, vdf, yaml, lutris_sqlite, sqlite_read  changing the launchers' files
    options, overlay, optiscaler, lsfg, runner              settings and tools of a game
    compat, community, status, help, system, processes      ratings, problems and system check
    history, profiles, cleanup, prefixes                     earlier setups, profiles, backups, prefixes
    store, settings, log                                    the app's own files
    look                                                    the only way for the window to read the disk
    gamepad, portal, graphics                               controllers, file dialogs, graphics drivers
  src/**/*_tests.blood   tests, beside the code they test
  src/bench.blood        speed tests, for `blood bench`
  offline.py             the whole program against stand-in launchers and a local server
  loop.py                lets a model do the tasks of gaps.md one by one; tested by loop_test.py
integrations/decky/      Decky plugin
packaging/               packages, build machine setup and measurements
```

Tests need no launcher, no account and no internet. They run against stand-in
launchers and a local download server. Close Steam first.

```sh
export PATH="$HOME/.blood/bin:$PATH"
blood test
blood check
blood lint
blood build --opt=z --lto=full
```

After a change that could affect speed or size, run `packaging/wgpu.sh target/wgpu` once and then
`packaging/measure.py "what changed"`. It adds a round to the graph. [gaps.md](gaps.md) lists what is still open.

The app uses Blood's `ui` package for the window. The makers of Blood say that its `https` code is not yet
checked by experts. So every download with a published SHA-256 checksum is checked, and one without
shows a warning.

A prefix backup is a normal `.tar.gz` file with several compressed parts. `tar xzf` reads all of it. Version 1.1.1
and older of this app restore only the first part, so restore new backups with a new version.

## FAQ

<details>
<summary><strong>Why do I need to restart Steam?</strong></summary>

Steam reads `compatibilitytools.d` when it starts. A new GE-Proton or
Proton-CachyOS folder waits there until Steam starts again. Valve's versions
are installed by Steam, so it sees them at once.

</details>

<details>
<summary><strong>My launcher was not found. What now?</strong></summary>

Start the launcher once, so it creates its folders, then open Proton Manager
again. If the launcher is in a place that is not in the list, open an issue with the
path.

</details>

<details>
<summary><strong>Does uninstall delete my game files?</strong></summary>

No. Uninstall removes only the Proton version from `compatibilitytools.d` (or
asks Steam to remove its own copy). Your games and save files stay where they
are. Steam games that used that version go back to Steam's default.

</details>

<details>
<summary><strong>Which CPU does it support?</strong></summary>

It picks the x86-64 or ARM archive to match your computer.

</details>

## License and credits

Proton Manager is free software under the [GPL-3.0-or-later](LICENSE).

Its list of sources and several features follow
[ProtonPlus](https://github.com/Vysp3r/ProtonPlus) (GPL-3.0). The icons come from
[Easy Download Manager](https://github.com/pranavo72bex/Easy-Download-Manager).

This project is not affiliated with Valve, Proton AG or the launchers it supports.
To report a security problem, see [SECURITY.md](SECURITY.md).
