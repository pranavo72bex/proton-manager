# Open gaps

The move from Rust to Blood is done. The Rust code is on the `rust` branch. This file lists only what is still open; remove an entry when it is done.

## To try by hand

Tests cover these, but they need a person and real devices or programs.

- [ ] Move through the window with a real controller.
- [ ] Install versions from files with a real file manager: "open" (Ctrl+O), and copy then Ctrl+V on the page of versions. Both work in the window with stand-ins. If the file manager offers only a list of addresses and no text, the message is "No copied file found. Press Ctrl+O to choose a file."

## Packages

- [ ] Let GitHub run the checks and the package workflow once. The jobs do not start: GitHub reports a failed payment or a spending limit (Billing & plans). On 2026-12-30 the deb, rpm and Arch packages for x86_64 were built by hand from the same files, and the program from the Arch package answered `--version`. The AppImage and the aarch64 packages were never built.

## Limits of Blood 0.0.25

Nothing to do here until the library changes.

- No file can be dropped on the window. The button "install from a file" does the same.
- A copied file is found only if the file manager also offers its path as text: `ui.desktop.clipboard_read_files` answers "unsupported" on Linux.
- The mouse wheel scrolls less on X11, and the scroll bar shows the place but cannot be dragged.

## Decided

- No GitHub token (2026-12-29).
- Never ignore the proxy setting and connect directly.
