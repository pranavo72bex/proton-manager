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
  <img alt="Rust" src="https://img.shields.io/badge/written%20in-Rust-000000?style=for-the-badge&amp;logo=rust&amp;logoColor=white">
  <img alt="Steam" src="https://img.shields.io/badge/works%20with-Steam-1b2838?style=for-the-badge&amp;logo=steam&amp;logoColor=white">
</p>

<p align="center"><sub>Free and open source · no ads, no account · Linux · 7 languages</sub></p>

| 🚀 [Quick start](#quick-start) | ✨ [Why Proton Manager](#why-proton-manager) | ⚙️ [How it works](#how-it-works) | 🧰 [What it does](#what-it-does) | 🛠️ [Build](#build) | 🌍 [Languages](#languages) | 💻 [Developers](#for-developers) | ❓ [FAQ](#faq) |
| --- | --- | --- | --- | --- | --- | --- | --- |

Proton Manager is a Linux desktop app, written in Rust, that installs and removes
[Proton](https://github.com/ValveSoftware/Proton), Wine, DXVK and VKD3D versions
for Steam, Lutris, Heroic, Bottles, WineZGUI and Faugus. It shows what is already
installed, lets you search for a version, and downloads it into the right folder.

## Why Proton Manager

- **All your versions in one list.** Valve's builds and 22 other sources, side
  by side, with their source and size.
- **Finds your launchers.** It looks in the usual places: native packages,
  Flatpak and, for Steam, Snap.
- **Careful with Steam's files.** Steam overwrites its settings when it closes,
  so changes wait until then. A backup is kept.
- **Safe installs.** A version is unpacked next to its folder and moved in
  with one step. A cancelled or broken download leaves nothing behind.
- **Small and fast.** The window and the engine are written from scratch in
  Rust. It needs no browser and no runtime.
- **Private.** It reads release lists and downloads the archives you pick, from
  the projects' own pages or through Steam.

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
   archive for your CPU (x86-64 or ARM). A GitHub token and proxy URL can be set
   in Settings. Release lists are cached for offline use.
3. **Checking what is installed.** It reads `compatibilitytools.d` and every
   Steam library from `libraryfolders.vdf`. Valve's versions are installed when
   their Steam manifest says so.
4. **Installing.** It downloads the archive with a progress bar. You can cancel
   at any point. It unpacks into a hidden folder inside `compatibilitytools.d`,
   checks that the archive holds one version folder, then moves it to its
   final name. If an older copy is there, it is replaced in one step.
5. **Removing.** For GE-Proton and Proton-CachyOS, it deletes the folder. For
   a link that another launcher made, it deletes only the link. For Valve's
   versions, Steam removes them.

## Quick start

1. **Install Steam** and sign in at least once, so Steam creates its folders.
2. **Build Proton Manager** (or download the AppImage, [below](#build)).
3. **Open Proton Manager.** It shows the versions it can install and the ones
   you already have.
4. **Pick a version and click Install.** For Valve's versions, Proton Manager
   sends the request to Steam. For GE-Proton and Proton-CachyOS, it downloads
   the archive itself.
5. **Restart Steam** after installing GE-Proton or Proton-CachyOS, so Steam
   sees the new version in each game's properties.

## What it does

| Feature | What happens |
| --- | --- |
| **Valve's Proton** | Experimental, Hotfix and 3.7 to 11.0. Shown when installed in any Steam library. Installed and removed through Steam itself. |
| **Launchers** | Steam (native, Flatpak, Snap), Lutris, Heroic, Bottles and WineZGUI (native, Flatpak), and Faugus (native). Pick one in the sidebar. |
| **Proton** | GE-Proton, Proton-CachyOS and more, for every launcher except WineZGUI. |
| **Wine** | Vanilla, Staging, Proton and Staging-TkG builds, for Lutris, Heroic, Bottles and WineZGUI. |
| **DXVK and VKD3D** | DXVK for Lutris and Bottles, VKD3D for Lutris. |
| **Rosemary** | Hidden under **Show niche tools**. Runs macOS games on Linux. |
| **Preview builds** | A **Preview** toggle in the toolbar shows prereleases, such as Proton-CachyOS previews. |
| **Updates** | Installed tools show **Update** when a newer stable release exists. For Steam, the games move to the new version and the old folder is removed. Other launchers keep the old folder, since their games may still use it. |
| **Niche and legacy tools** | Hidden in Settings until you turn on **Show niche tools** or **Show legacy tools**, as in ProtonPlus. |
| **Installed list** | Shows what is installed in every Steam library and in `compatibilitytools.d`, even versions that are no longer in a release list. |
| **Steam Games** | Changes the Proton version of one game or several, and edits launch options, with one-click MangoHud, GameMode, Gamescope and more. Also starts a game and opens its folder, prefix or ProtonDB page. |
| **Settings** | Theme (follow the desktop, light, dark, Adwaita, Breeze, SteamOS, OLED), language, tool visibility, startup update check, default Proton version, GitHub token, proxy, GitHub mirror, download limit, and cache clearing, saved in `~/.config/proton-manager/settings.json`. |
| **Release cache** | Release lists are cached in `~/.cache/proton-manager` and used when the network fails. **Clear release cache** in Settings removes them. |
| **Search** | Type to filter the available versions. |
| **Download progress** | A progress bar for each download, with a button to cancel. |
| **Light and dark** | Follows your desktop's colour setting, or a theme picked in Settings. |
| **Languages** | Follows `LANG`. |
| **Command line** | `proton-manager list`, `install`, `uninstall`, `update` and more. See `proton-manager help`. |

## Build

You need a stable Rust toolchain, Steam, and the development packages for
xkbcommon (with X11), Wayland, XCB and fontconfig.

On Ubuntu or Debian:

```sh
sudo apt install libxkbcommon-dev libxkbcommon-x11-dev libwayland-dev \
  libx11-xcb-dev libfontconfig-dev
```

Then:

```sh
cargo run --release   # build and start
cargo test            # run the tests
```

The GitHub workflow builds an AppImage on every push to `main` and attaches it
to a release. Look on the
[Releases page](https://github.com/pranavo72bex/proton-manager/releases) for
`Proton_Manager-*.AppImage`.

## Languages

English, Deutsch, Español, Français, Italiano, 日本語 and Русский. The app starts
in the language of your computer when it has it.

To add a language, copy `locales/en.json` to a new file in `locales/` and
translate the values.

## For developers

```
core/            release rules: names, variants and install folders (no UI)
  src/lib.rs     provider table and archive rules, with tests
tests/offline.rs the whole program against stand-in launchers
src/main.rs      window and icons
src/ui.rs        the interface
src/proton.rs    releases, install, uninstall, Steam's files
src/launcher.rs  launchers and their folders
src/cli.rs       the command line
src/theme.rs     colours
src/i18n.rs      translations (locales/)
assets/          icon, logo and desktop entry
```

The `core` crate holds the rules for each source: which releases count, which
archive fits the machine, and what the install folder is called. It has no UI
code, so `cargo test -p proton-core` checks it without a display.

Tests need no launcher, no account and no internet. They run the real program
against stand-in launchers, a stand-in Steam and a local download server. Close
Steam first.

```sh
cargo test --workspace
cd core && cargo kani    # proofs; needs https://model-checking.github.io/kani
```

The app uses [gpui](https://github.com/zed-industries/zed) for the window.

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

