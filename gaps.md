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

Of the 151 MB of RAM, about 30 MB is the app's program file and 20 MB its own data. Most of the rest is graphics
drivers, which the app cannot shrink.

The release program stops unwinding on a panic (`panic = "abort"` in `Cargo.toml`), so a panic in any task ends
the app instead of only that task. This made the program 5.4 MB smaller.

Not in the graph: the CPU time to open the window, and CPU use with a controller connected, as that needs the
controller. Of the 0.6 s to open, the app's own work is about 0.05 s; the rest is creating the window and the
graphics driver. With 2000 games in Steam it was 4.4 s until the launch options were read only once.

## Open

**Correctness**
- None open.

**UX**
- None open.

**RAM, CPU and disk**
- A connected controller is read every 16 ms while the window is active (`read_gamepads` in `src/ui.rs`). Try waiting
  for its events instead. This needs a real controller to test.
- Each return to the window reads the launchers, versions and games again on the main thread: about 20 ms with 200
  installed games and 100 ms with 2000. The `epic` scan in `src/launcher.rs` looks for the Epic launcher in every
  Steam prefix, now one path per prefix: 5.6 ms less with 2000 prefixes. `find_launchers` also reruns `System::read`
  (which can run `vulkaninfo` and `lspci`, about 46 ms for `lspci` here) each time. Not worth a background task unless
  someone reports a stall.

**Dependencies**
- `zbus` 5.19 (through gpui, not our own code) has a denial-of-service advisory, GHSA-pw6x-mf6v-82h4: another program
  of the same user can cut the app off from D-Bus. No data is at risk. The fix needs zbus 6.9, so wait for gpui.

**UI**
- None open. The pages, the version picker, the welcome guide and every tab of the game options were last checked
  at the smallest size, in Russian, on 2026-12-27; the language and download lists were not.

## Not planned

To stay a helper: game stores other than Epic, accounts, playtime and cover-art browsing.
