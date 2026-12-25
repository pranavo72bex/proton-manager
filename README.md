# Proton Manager

A Linux desktop app, written entirely in Rust, that installs and removes [Proton](https://github.com/ValveSoftware/Proton) versions for Steam.

## Features

- **Valve's Proton** (Experimental, Hotfix and 3.7 to 11.0), installed and removed through Steam itself
- **GE-Proton** and **Proton-CachyOS**, downloaded from their GitHub releases into `~/.steam/root/compatibilitytools.d`
- Lists what is installed, in every Steam library
- Search, download progress and cancel
- Light and dark, following the desktop
- English, German, Spanish, French, Italian, Japanese and Russian, following `LANG`

Restart Steam after installing GE-Proton or Proton-CachyOS so it sees the new version.

## Build

Needs a stable Rust toolchain, Steam, and the development packages for xkbcommon (with X11), Wayland, XCB and fontconfig.

```bash
cargo run --release   # build and start
cargo test
```

## Project structure

```
src/main.rs      window and icons
src/ui.rs        the interface
src/proton.rs    releases, install, uninstall
src/theme.rs     colours
src/i18n.rs      translations (locales/)
```

## Credits

The interface's colours, layout and icons are based on Easy Download Manager (EDM) by pranavo72bex, https://github.com/pranavo72bex/Easy-Download-Manager. The icons in `assets/icons` are GPL-3.0-or-later.
