# Feature gaps against ProtonPlus

## Ideas: easier for beginners

The app already has a recommended setup for each game, a system check and "Game won't start?". These
would help people who do not know what Proton is. Most useful first.

- **First start guide**: on the first start, explain Proton in one sentence, show the launchers found and
  the system check, then offer one button that installs a recommended version.
- **Recommended version in the list**: mark one source as "Start here", so that a beginner need not choose
  between Proton-GE, CachyOS and the others.
- **Next step after an install**: installing a version does not make a game use it. Ask "Use it for all
  games, some games, or not now?".
- **Restart Steam button**: the app only says that Steam must be restarted. Offer a button that does it,
  after a warning if a game is running.
- **Simple view**: show only the recommended version, the games and "Fix a problem". Everything else, such
  as DXVK, launch options and Gamescope, stays behind "Show advanced".
- **Fix button for known errors**: where the Proton log names a cause the app can solve, such as a broken
  prefix, offer the fix beside the explanation, with a backup first.
- **Undo after a change**: a short "Undo" in the message after a change to a game, so that trying things
  feels safe. The earlier setups are kept today, but only inside the game's page.
- **Plain words**: explain prefix, DXVK, VKD3D, Wine and Gamescope on hover, in every language.
- **No launcher found**: the message only says to install one. Add a button that opens Steam's page in
  the software store.
- **Errors with a next step**: every error says what to do, with a "Try again" or "Copy details" button.
- **Short guide with pictures**: "Install, choose, play" in the README and linked from the app.

## Ideas: quality of life

Not in the app today, checked in the code. Most useful first.

- **Drag and drop**: drop a tool archive on the window to install it. The app cannot install a local archive
  today, and the archive does not say which kind of tool it holds.

## Ideas: future-proofing

- **Built-in sources**: their addresses are compiled in, so a renamed or moved project needs a new release
  of the app. Let the tool catalog replace a built-in source.
- **Community reports**: they come from one GitHub repository. Allow another address if it stops.
- **GPUI**: pinned to an exact pre-release (`=0.3.12`). Plan regular upgrades, so that fixes for Wayland
  and new drivers are not missed.

Not planned, to stay a helper: game stores other than Epic, accounts, playtime and cover-art browsing.
