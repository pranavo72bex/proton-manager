# Feature gaps against ProtonPlus

Checked on 2026-12-26. Every gap that was listed here is closed; add new ones above "Known limits".

Not tested: a real gamepad, the Decky plugin inside Decky Loader, and TinkerGame and
SteamTinkerLaunch inside Steam. The last check of the window used a made-up Steam library, so no real
game was started.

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

Not planned, to stay a helper: game stores, accounts, playtime and cover-art browsing.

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
