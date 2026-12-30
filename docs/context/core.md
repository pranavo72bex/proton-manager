# Sources and archive rules

- `proton-manager-blood/src/core/catalog.blood`: the table of sources: names, variants and install folders.
- `core/versions.blood`: comparing versions. `core/archive.blood`, `zip.blood`, `sevenz.blood`: unpacking.
- Archives and lists from the internet are untrusted: refuse unsafe names, links out of the folder and sizes over the limits.
- `core/random_tests.blood` feeds random input to the parsers. Keep it passing when you change one.
- Quick check of one test: `blood test -k "part of its name"`
