# Decisions, upstream catch-up 2026-12-01

New Rust-only divergences go first, newest on top. One line each, with the job and commit.

## Divergences needing the user

(none yet)

## Rulings

- D-1 (controller, 2026-12-01): `forms.repeat` goes into the Rust core and all four wrappers, as the plan recommends. Provisional until the user confirms; cost if wrong is about two days of wrapper work dropped from CU-C7 and CU-C8.
- D-2 (controller, 2026-12-01): signing `finish()` is ported into the plugin crates and exposed in the browser and Swift only. Provisional until the user confirms.
- D-3: no push, merge or release without the user's go-ahead.

## Job decisions

Full text (reason, cost, how to reverse) in [`decisions/`](decisions/).

- CU-C1-D1: the runtime merge `b1b66a3f9` is made in the container's blobless fork clone and fetched to the host from a merge-only bundle.
- CU-C1-D2: no fork ledger or sync note for the merge; upstream's 12 files miss the fork's 27 and the fork delta is unchanged.
- CU-C1-D3: linux-arm64 PDFium is upstream's `runtime-42f70f654…` release archive (`90deed32…`, the value `7b7201308` pins), not a fork build.
- CU-C1-D4: wasm32-eh is built for the merge and again for `571ae44f4`, because 2026-11-30's `571ae44f4` host copy is gone.
- CU-C1-D5: the probe adds `EPDFForm_HasFieldValuesList` and the six-argument `EPDFForm_AttachWidget`; a negative control against the `571ae44f4` archive fails to link.
- CU-C1-D6: CU-C0 and CU-C1 records are committed on `research/catchup-2026-12-01-plugins` in `/workspaces/wt/CU-C2`, reaching the host as a bundle.
