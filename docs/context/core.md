# core (crate `proton-core`)

Provider table and archive rules: names, variants and install folders. All in `core/src/lib.rs`, with its tests.

- No UI, file or network code here; the crate has no dependencies. Keep it so.
- Kani proofs sit at the end of the file. They cover safe folder names, version comparison, escaping,
  line splitting, archive extensions and archive dates. Keep them passing when you change those functions.
- Quick check without a display: `cargo test -p proton-core`
