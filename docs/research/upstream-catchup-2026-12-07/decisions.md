# Decisions ledger, upstream catch-up 2026-12-07

One line per decision, newest divergences first. Details in `decisions/CU-C<n>.md`. No Rust-only
divergence has been taken in this run.

| Id | Decision | Divergence |
|---|---|---|
| CU-C1-D8 | Runtime `15ef16e5f` adds `patches/embedpdf-runtime/apple/build.patch` so `gn gen` works for `ios-*` after S21 | no (fork build script) |
| CU-C1-D9 | wasm32-eh and android-arm64 archives name `756731b45`; only ios-arm64 was rebuilt at `15ef16e5f` | no |
| CU-C1-D1 | Runtime merge made on the host with `merge-tree` and `commit-tree`, bundled to the container | no |
| CU-C1-D2 | No fork ledger or sync note for the merge | no |
| CU-C1-D3 | linux-arm64 PDFium from upstream's `d70edea37` release | no |
| CU-C1-D4 | wasm32-eh built twice, the merge and `b1b66a3f9` | no |
| CU-C1-D5 | The `pdfium-sys` probe saves twice | no |
| CU-C1-D6 | Upstream's no-crypto test runs unmodified in a `00d5eaf190` worktree over the wasm32-eh library | no |
| CU-C1-D7 | CU-C0 and CU-C1 records committed on `research/catchup-2026-12-07-plugins` in the container | no |
