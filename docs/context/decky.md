# Decky plugin (`integrations/decky/`)

- `main.py`: backend; it runs the `proton-manager` command and reads its `--json` output.
- `src/index.tsx`: the panel in Steam's Game Mode.
- `test_main.py`: backend tests. `npm test` runs them; `npm run build` checks types and builds.
- Put logic in the command line of the app, not here.
- `dist/` and `node_modules/` are not in git.
