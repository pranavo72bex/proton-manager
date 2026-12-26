# Feature gaps against ProtonPlus

Checked on 2026-12-26. Add new gaps under "Open".

Not tested: a real gamepad, the Decky plugin inside Decky Loader, TinkerGame and
SteamTinkerLaunch inside Steam, and Epic's Linux launcher with a real installation. The last check of the window used a made-up Steam library, so no real
game was started.

## Open

- **Changing the runner**: works in Lutris, Faugus and Proton-Autogen. Heroic and Bottles games are
  listed, started and opened, but their runner is set in those launchers.
- **Decky plugin**: checks and updates when asked, not in the background. It must be built and copied
  by hand; no release contains it.
- **Gamepad**: up and down reach only the rows on screen; the right stick scrolls.

Not planned, to stay a helper: game stores other than Epic, accounts, playtime and cover-art browsing.
