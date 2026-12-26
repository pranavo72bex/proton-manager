# Window and text

- `src/main.rs`: window and icons. `src/ui.rs`: the main interface.
- `src/ui/editor.rs`: editor for one game or several. `health.rs`: System page. `shelf.rs`: All launchers page.
- `src/theme.rs`: palettes. Take colours from there.
- `src/i18n.rs`: `t("key")`. English is `locales/en.json`; every other locale needs the same keys.
- `src/gamepad.rs`: controller input.
- Keep logic that needs no window in the other modules, where it can be tested.
- Tests do not show the window. Look at a visual change with `cargo run`.
