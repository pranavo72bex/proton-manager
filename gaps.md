# Improvement loop

No feature added to Proton-manager, and new ones wait. The goal now is to refine what is there: fewer
bugs, less RAM, CPU and disk use, and a clearer window.

## One round

1. **Pick** the top open item below. If the list is empty, look for new ones: use the app as a beginner
   would, read one module closely, or measure.
2. **Measure** before the change, in a release build. For a bug, write the failing test first.
3. **Change** one thing, as small as possible. No new feature, setting or dependency.
4. **Prove** it:
   - `cargo test --workspace --locked`
   - `cd core && cargo kani` after a change in `core/`
   - `cargo run` and a look at the window after a change on screen
5. **Measure** again. Undo an optimization that gains nothing you can measure.
6. **Record** it: remove the item, add what you noticed on the way, and update the table if a number moved.

Then start the next round. Order: lost data and wrong results, then major UX, then RAM, CPU and disk, then
minor UI. Stop and ask before a change that removes something users have or alters a saved file.

## Kani

Kani checks every input up to a size, where a test checks a few. It suits small, pure rules: numbers, bytes
and short text. It cannot check the window, files or network, and is too slow for code that builds a
`String`; use a test over every short text there, as `core/src/lib.rs` does.

- A rule worth a proof moves to `core/`, without its file or network code. `core/` keeps no dependencies.
- A proof states what must always hold, such as "never panics" or "the result stays inside the folder".
- When Kani finds a failing input, fix the code and keep that input as a normal test.

## Measurements

| What | How | Now |
|------|-----|-----|
| Program size | `stat -c %s target/release/proton-manager` | not measured |
| RAM, window idle for 1 minute | `VmRSS` in `/proc/<pid>/status` | not measured |
| CPU, window idle for 1 minute | `pidstat -p <pid> 60 1` | not measured |
| CPU, same with a controller connected | `pidstat -p <pid> 60 1` | not measured |
| Command line start | `time proton-manager list` | not measured |
| Cache on disk | `du -sh ~/.cache/proton-manager` | not measured |

## Open

First: fill the table, so that later rounds have numbers to compare with.

**Correctness**
- Proof: `date` in `src/community.rs` never panics and orders archives by date.
- Proof: launch options that `usable` in `src/community.rs` accepts hold no character that starts another
  shell command.
- Proof: no controller event makes `Pad::read` in `src/gamepad.rs` panic.

**UX**
- Go through first start, install, choosing a version for a game, and a failed download without a network.
  Add each place where the next step is unclear.

**RAM, CPU and disk**
- `Cargo.toml` has no `[profile.release]`: try `lto`, `codegen-units = 1` and `strip`, and compare the size
  and build time.
- A connected controller is polled every 16 ms while the window is active (`src/ui.rs`): try waiting for
  its events instead.
- OptiScaler downloads its 70 MB again for each game (`src/optiscaler.rs`): keep one copy in the cache, which
  **Clear release cache** also removes.
- A changed catalog stays in memory until the app closes (`src/catalog.rs`): measure if it matters.

**UI**
- Check each page at the smallest window size, in the longest language, and in the light, dark and OLED
  themes. Add what is cut off or hard to read.

## Not planned

To stay a helper: game stores other than Epic, accounts, playtime and cover-art browsing.
