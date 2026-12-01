# Decisions, upstream catch-up 2026-12-01

New Rust-only divergences go first, newest on top. One line each, with the job and commit.

## Divergences needing the user

(none yet)

## Rulings

- D-1 (controller, 2026-12-01): `forms.repeat` goes into the Rust core and all four wrappers, as the plan recommends. Provisional until the user confirms; cost if wrong is about two days of wrapper work dropped from CU-C7 and CU-C8.
- D-2 (controller, 2026-12-01): signing `finish()` is ported into the plugin crates and exposed in the browser and Swift only. Provisional until the user confirms.
- D-3: no push, merge or release without the user's go-ahead.
