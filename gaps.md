# Feature gaps against ProtonPlus

Checked on 2026-12-26. Add new gaps under "Open".

Not tested: a real gamepad, the Decky plugin inside Decky Loader, and TinkerGame and
SteamTinkerLaunch inside Steam. The last check of the window used a made-up Steam library, so no real
game was started.

## Open

- **More Kani (Rust model checker) tests**: `core/src/lib.rs` has three proofs, for folder names and
  version comparison. Add proofs for other logic that must hold for every input.
- **Epic Games Store**: Epic games are listed and started only through Heroic. Also support the
  official Epic Games Launcher. Its Linux version is a preview, supported by Epic only on Ubuntu 22.04,
  Fedora 43 and Debian 12 or newer, and it runs Windows games with GE-Proton. List its installed
  games, start them and choose their Proton version. Not known yet: whether the launcher lets that
  version be changed, and where it keeps its games. Source, not confirmed with Epic:
  [linuxcompatible.org](https://www.linuxcompatible.org/story/epic-games-launcher-for-linux-new-preview-brings-fortnites-path-and-aibuilt-client).

## Known limits

- **Changing the runner**: works in Lutris, Faugus and Proton-Autogen. Heroic and Bottles games are
  listed, started and opened, but their runner is set in those launchers.
- **TinkerGame from a Flatpak app for native Steam**: nothing to do, because Proton Manager has no
  Flatpak package.
- **Decky plugin**: checks and updates when asked, not in the background. It must be built and copied
  by hand; no release contains it.
- **Meta Package Manager**: `integrations/mpm.toml` goes into the user's own mpm configuration.
  Removing tools is left out, because a tool can have several installed versions.
- **Gamepad**: up and down reach only the rows on screen; the right stick scrolls.

Not planned, to stay a helper: game stores other than Epic, accounts, playtime and cover-art browsing.

## Already there

- Install, update and remove Proton, Wine, DXVK and VKD3D: 25 sources, including 4 Wine and 7 DXVK/VKD3D.
- Proton-CachyOS previews, and DXVK and VKD3D-Proton nightlies, installed beside stable versions.
- An **Update** button in the tool list, and **Update all**.
- Proton-Anime, Proton-HEVC and Rosemary behind **Show niche tools**; older tools behind **Show legacy tools**.
- An HTTPS mirror for GitHub downloads.
- Steam (native, Flatpak, Snap); Lutris, Heroic, Bottles and WineZGUI (native, Flatpak); Faugus (native).
- Proton version for one Steam game or several.
- Reading non-Steam shortcuts and writing their launch options (`src/shortcuts.rs`).
- Edits wait while Steam runs, with a banner that can close and reopen Steam.
