# Window and text (`proton-manager-blood/src/`)

- A click becomes a message (`msg.blood`). `state*.blood` changes the state and puts slow work in `outbox`; `app.blood` gives it to `jobs.blood` and hands the result back.
- `ui.blood`: the window. `ui/shell.blood`: header and sidebar. `ui/editor.blood`: editor for one game or several. `ui/system.blood`: System page.
- `ui/style.blood`: palettes. Take colours from there.
- `i18n.blood`: `t("key")`. English is `locales/en.json`; every other locale needs the same keys.
- `core/gamepad.blood`: controller input.
- The window and the state must not need files, internet or programs. They may only ask the read-only `core/look.blood`.
- Tests read the drawn tree, not the pixels. Look at a visual change with `blood build && ./proton_manager`.
