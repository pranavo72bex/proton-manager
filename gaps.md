# Open gaps

The move from Rust to Blood is done. The Rust code is on the `rust` branch. This file lists only what is still open; remove an entry when it is done.

## To try by hand

Tests cover these, but they need a person and real devices or programs.

- [ ] Move through the window with a real controller.
- [ ] Install versions from files with a real file manager: "open" (Ctrl+O), and copy then Ctrl+V on the page of versions. Both work in the window with stand-ins. If the file manager offers only a list of addresses and no text, the message is "No copied file found. Press Ctrl+O to choose a file."

## Packages

- [ ] Let GitHub run the checks and the package workflow once. The jobs do not start: GitHub reports a failed payment or a spending limit (Billing & plans). The packages were never built.

## Differences from the Rust app: may they stay?

- [ ] A file cannot be dropped on the window: Blood 0.0.25 only reserves a name for it. The button "install from a file" does the same.
- [ ] Every address without `https` is refused, also for the community reports.
- [ ] The comment lines of a Lutris file are kept.
- [ ] When one change of a group cannot be saved, the others are taken back.
- [ ] A download larger than 4 GB is refused, and an installed version is safely on the disk before the app says so.
- [ ] A `config.vdf` that cannot be read stops a change.
- [ ] A version that is being removed cannot be chosen for a game.
- [ ] The question before a delete is forgotten after any other click.
- [ ] Files that an archive marks as writable for everybody (mode 666) become 644.
- [ ] From the Blood library: the mouse wheel scrolls less on X11, the scroll bar shows the place but cannot be dragged, the report uses a font with fixed width. Some error texts are shorter.

## Decided

- No GitHub token (2026-12-29).
- Never ignore the proxy setting and connect directly.
