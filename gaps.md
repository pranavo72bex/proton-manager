# Improvement loop

No feature added to Proton-manager, and new ones wait. The goal now is to refine what is there: fewer
bugs, less RAM, CPU and disk use, and a clearer window.

## One round

1. **Pick** the top open item below. If the list is empty, look for new ones: use the app as a beginner
   would, read one module closely, or measure.
2. **Compare** with the last point of the graph below: it is the "before". For a bug, write the failing test
   first.
3. **Change** one thing, as small as possible. No new feature, setting or dependency.
4. **Prove** it:
   - `cargo test --workspace --locked`
   - `cd core && cargo kani` after a change in `core/`
   - `cargo run` and a look at the window after a change on screen
5. **Measure** with `packaging/measure.py`, which adds a point to the graph. Undo an optimization that gains
   nothing you can measure, and remove its row.
6. **Record** it: remove the item and add what you noticed on the way.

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

![Measurements of each round](docs/measurements.svg)

Every round adds one point to this graph, which the README shows too, even when nothing got faster: that
shows a round made nothing worse.

```sh
cargo build --release --locked
packaging/measure.py "what this round changed"
```

It takes under a minute and opens the window; leave it alone and close heavy programs meanwhile. The
numbers go to `docs/measurements.csv`. Compare only rounds from the same computer. Four runs of the
same build differed by 2 MB of RAM, 0.1 ms of CPU and 0.1 ms of start, so a smaller change is noise. Repeat a run whose
result surprises you, and remove the row of the bad one.

Not in the graph: CPU use with a controller connected, as that needs the controller. Measure it by hand for
the item below.

## Open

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
