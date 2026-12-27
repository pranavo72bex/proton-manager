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
same build differed by 2 MB of RAM, 0.1 ms of CPU and 0.1 ms of start, and two later runs by 0.2 ms of CPU, so a
smaller change is noise. Repeat a run whose result surprises you, and remove the row of the bad one.

Of the 155 MB of RAM, about 35 MB is the app's program file and 20 MB its own data. Most of the rest is graphics
drivers, which the app cannot shrink.

Not in the graph: the CPU time to open the window, and CPU use with a controller connected, as that needs the
controller. Measure them by hand for the items below.

## Open

**Correctness**
- None open.

**UX**
- None open.

**RAM, CPU and disk**
- A connected controller is read every 16 ms while the window is active (`read_gamepads` in `src/ui.rs`). Try waiting
  for its events instead. This needs a real controller to test.
- Opening the window takes about 0.6 s of CPU, nearly all on the main thread, and still 0.55 s with no games.
  Profile it to split the app's own work from the graphics driver's.
- Each return to the window reads the launchers, versions and games again on the main thread
  (`watch_gamepads` in `src/ui.rs`): about 130 ms with 2000 games in a debug build on a fast disk. Time it on a
  slow disk; if it stalls the window, read in the background.
- OptiScaler downloads its 70 MB again for each game (`src/optiscaler.rs`): keep one copy in the cache, which
  **Clear release cache** also removes.
- A changed catalog stays in memory until the app closes (`src/catalog.rs`): measure if it matters.

**UI**
- None open. The pages were last checked at the smallest size on 2026-12-27, with the version picker
  and the launch options; the other dialogs were not.

## Not planned

To stay a helper: game stores other than Epic, accounts, playtime and cover-art browsing.
