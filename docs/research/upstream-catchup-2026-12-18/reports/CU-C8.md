# CU-C8: integration

The signature track (`research/catchup-2026-12-18-signature`, `8e028b691`) is merged into the sync
track (`research/catchup-2026-12-18-plugins`, `1c0d708b6`) as `b0085e7eb`, a real merge. Every Rust,
conformance and wasm row is green on the merged tree. `packages/**` fails the same five tests it
failed at CU-C1 and nothing else. The four wasm `%%EOF` cases (CU-C2-D1) pass on a payload linked
locally from the R1218 slice, so they clear when CU-C12 publishes one (CU-C8-D3).

Three things are not green. Against the Rust kernel's snippet build, upstream's 24 viewer signature
tests lose four to CU-SC5-D2 (CU-C8-D2) and one to three per run, varying, to a render lag of up to
27 ms that the core-wasm throttle causes (CU-C8-D1). The .NET parity gate is not re-pinned, because its manifest was already stale
before this catch-up and a fresh gate run needs an R1218 payload (CU-C8-D4). The C# viewer build has
the known D-4 error, which belongs to CU-C10 and CU-C11.

## Commits

| Commit | Summary |
|---|---|
| `b0085e7eb` | `merge: the 2026-12-18 signature trust port` |
| `dd7ed8181` | `fix(epdf-viewer-host)`: a snapshot loses its tag without its members moving, and the closed guard is called defensive |
| `d71c66a0e` | `docs(epdf-kernel)`: the sync connection and the viewer's sync settings |
| `645bb9209` | `docs(epdf-signature-core)`: the mutation pass counts tests, not kills |
| `067be1465` | `feat(rust-viewer-bundle)`: export `trustedCertificates` and `combineTrust`, and typecheck with the engine's inline transport |
| `88bd7baf3` | `test(core-wasm)`: a TypeScript and a Rust peer under one server end with equal snapshots |
| `f4df65dd5` | `test(plugin-conformance)`: `coverage.json` and `rust-coverage.json` measured on the merged tip |
| `0642d9632` | `docs(research)`: CU-C8 integration report, decisions CU-C8-D1 to D4, and its scripts |
| `a78818aff` | `test(core-wasm)`: fix round 1, a refused Rust edit returns under one server, and a refused edit leaves no undo record |
| `33a0b9500` | `fix(rust-viewer-bundle)`: fix round 1, `fonts` is a top-level option in the published types |
| the commit that adds this row | fix round 1: decisions CU-C8-D1 and D2, this report, the Step 3 scripts |

## The merge

`git merge --no-ff` conflicted in two files, fewer than the brief expected (`git show
--remerge-diff b0085e7eb`): `crates/epdf-viewer-host/src/session.rs`, where the session keeps both `on_closed` and `connecting`
from the sync side and `signature_trust` from the signature side, and `decisions.md`, which keeps
both sides' entries (35 headings, 29 and 8 with 2 shared). Five other files both sides changed merged on their own: `crates/epdf-viewer-host/src/lib.rs` and
`tests/viewer_host.rs`, `crates/epdf-engine/src/host.rs` and `tests/common/mod.rs`, and
`packages/core-wasm/src/proxy.ts`. The engine's `error.rs` and `Cargo.lock` changed on one side
only. The CU-C1 Step 4 lockfile check passes: the grep count is 10 and
`pnpm install --frozen-lockfile` changes nothing. No other file conflicted.

## Rows

All on the merged tree, in container `embed-pdf-catchup1218` (arm64). The start is the CU-C1 and
CU-C7 numbers.

| Row | Result |
|---|---|
| `cargo test --workspace --no-fail-fast` | 4,823 passed, 0 failed, 2 ignored, 447 binaries |
| `cargo fmt --all --check`, clippy `--workspace --all-targets -D warnings` | clean; clippy on `epdf-web` for `wasm32` clean |
| plugin-conformance `cargo test` | 91 passed in 6 binaries, as at CU-C7 |
| `wire_contract` | 22 passed |
| `vectors:check`, `replay:check` | 128 files current; 16,392 cases in 128 files replayed |
| `audit:kernel` | 107 cases, 911 steps, 137 refusals, 0 unmatched, 0 crashes |
| `coverage:check`, `rust-coverage:check` | stale on the merge; both files regenerated (`f4df65dd5`), then exit 0 |
| `test:harness`, plugin-conformance typecheck | 111 of 111; clean |
| engine `:check` | 36 of 36, including `signature-ltv`, `signature-protection` and `wire` |
| engine-conformance typecheck | the 2 known `TS2352` in `src/generate-change-vectors.ts`, red since the 2026-11-30 catch-up |
| core-wasm vitest, `test:gc`, typecheck | 895 passed, 1 skipped in 32 files; 18 of 18; clean |
| `epdf-web` (wasm32) | 82 passed, 14 binaries |
| `epdf-node` addon | 6 checks passed |
| `packages/**` (turbo `--force`) | 13,133 passed, 5 failed, 23 skipped; 97 of 99 tasks |
| rust-viewer-bundle `build:all`, typecheck; rust-kernel-eval typecheck | exit 0; clean after `067be1465`; clean after `067be1465` |
| C# bindings | cdylib built, `generate-bindings.sh` wrote 25 files; `dotnet build` 0 warnings, 1 error, the known D-4 `PdfViewer.Documents.cs(37,78)` CS1503 |

The five `packages/**` failures are the four `%%EOF` cases on the shipped wasm payload (CU-C2-D1)
and `core-fonts`' `test/standard-fonts.test.ts:90`, which reads a gclient file the checkout lacks
(CU-C1 Step 6). `core-trust-lists`, red at CU-C1 on a stale addon, passes.

The workspace test needed `-j 6`: at the default the linker was killed for memory
(`ld terminated with signal 9`).

## Ledger carries

- `scripts/cu-c8/{wasm,run,ts,red}.sh` now point at this run's paths. `ts.sh` still calls the
  2026-12-14 `ts-counts.py`, unchanged. `red.sh`'s Kotlin and .NET lines, `slice-x64.sh` and the
  Kotlin and .NET scripts were not used and still carry 12-14 paths; CU-C9 to CU-C11 own them.
- `%%EOF`: `scripts/cu-c8/wasm-r1218.sh` and `wasm-r1218-eh-link.sh` link a payload from the R1218
  `wasm32-eh` slice (`e7735d392`) with emsdk 4.0.0 and the Rust core. `scripts/cu-c8/eof.sh` runs
  `packages/engine/main/test/signatures.test.ts` on both: shipped `432e73ec0ae8452c` 57 of 61,
  local 61 of 61. The shipped payload was put back and compared byte for byte. CU-C8-D3.
- Layer opens and `DEFAULT_LOCAL_SCOPE`: no path does a layer open on the merged tree. TypeScript
  routes only `open.fatMem` to Rust (`packages/engine/main/src/worker/WorkerHost.ts:1040-1043`), and
  nothing in `epdf-web`, `epdf-node`, core-wasm, the kernel or the plugins opens a layer.
- The `combineTrust` redirect. The bundle's `dist/index.js` defines `combineTrust` as
  `({$trust:{kind:"combine",ports:[...e]}})` and lacks upstream's "holds no certificate that can be
  read". The eval app imports nothing from `@embedpdf/core-signature`, so
  `scripts/cu-c8/eval-probe.sh` builds a one-line probe through
  `examples/rust-kernel-eval/vite.config.ts`: `kind: "combine"` and `kind: "certificates"`, no
  upstream text.
- `crates/epdf-viewer-host/src/native_engine.rs:2205` removed `tag` with `Map::remove`, a
  `swap_remove` under `preserve_order`. The engine's `sync.snapshot` answer
  (`crates/epdf-engine/src/host.rs:2436-2450`) is `{base, records, resources}` with no `tag`, so
  nothing moved; `dd7ed8181` makes it `shift_remove` all the same.
- The kernel README gains "Connecting annotation sync" (`d71c66a0e`), the signature-core README
  says "four tests" and "two tests" (`645bb9209`), and the `Connecting::closed` comment and
  CU-C6e-D1 now say only an unreachable `is_current` branch would allow the stale `closed`
  (`dd7ed8181`, the paragraph moved from D3 to D1).

## Step 3: the viewer on the Rust kernel

The brief names `examples/rust-kernel-eval`. The checks drove a snippet build instead:
`scripts/cu-c8/rust-snippet/rust-tests.sh` builds `entry.ts` (the snippet door with `initKernel`)
through the bundle's own Vite config, so it is the bundle's code and redirects, served as the
`/embedpdf.js` upstream's viewer tests load. That lets upstream's `signature-trust.test.ts` and
`signature-unsaved-edits.test.ts` run unchanged but for the artifact, which the eval app can't host:
it is one fixed page that calls `EmbedPDF.init` with its own options, while those tests bring their
own pages that import `/embedpdf.js`. The eval app's own redirect is proved separately
(`scripts/cu-c8/eval-probe.sh`). The cost is that the eval app's page itself was only typechecked
and built, not driven.

The two-tab case of `scripts/cu-c8/two-tab/two-tab.sh` (two viewers exchanging client-order changes
over a `BroadcastChannel`) was not extended or rerun, so the two-viewer case is dropped from this
job. The server-order cases it would have gained are covered by `rust-sync.mjs` below (one viewer
against a stub server) and by Step 4 (two engines under one server), not by two viewers under one
server.

Signatures, final run (`fix round 1`): 20 of 27 pass, the 24 upstream cases plus three CU-C8 adds.
The same upstream files pass 24 of 24 against a fresh TypeScript snippet build. Passing on Rust: a
trusted signer reads "Trusted" with "Acme seal" named and "Show certificates" lists `Test signer`,
`Acme Test Root`; the qualified rows; the status bar is off with `signatures: true` and on with
`'signatures.statusBar': true`; an edit hides the verdict. The CU-C8 cases: `combineTrust()` and
`combineTrust(combineTrust())` each read "Not checked" with no gap and no source, and a failed check
shows "Validation failed" in the inspector, the panel row and the bar, with "Try again" in the bar,
and "Try again" checks again and shows the verdict. The failed check is forced through a seam in
`entry.ts` that makes the engine's `signatures.list()` reject, because no trust port can fail a
check on the Rust kernel (CU-C8-D2). The seven failures are four CU-SC5-D2 cases (CU-C8-D2) and,
in that run, three render-lag cases (CU-C8-D1, measured by `scripts/cu-c8/rust-snippet/d1-lag.sh`).

`scripts/cu-c8/rust-snippet/rust-sync.mjs` drives `serverSync` with a stub server. All seven checks
pass: it connects, `pending()` holds one edit, an answer settles it, a refused edit returns to the
server's row, a refused create is gone, an IndexedDB reload restores the unanswered edit with one
pending, and answering that settles it.

## Step 4

`packages/core-wasm/test/sync-mixed-peer.test.ts` gains a server-order case. A TypeScript and a
Rust peer submit to one `Room`. Round one: all four creates settle and the snapshots match. Round
two: the server refuses the TypeScript peer's edit of its note and takes the Rust peer's edit of
the square; then the Rust peer edits the square again and the server refuses that. Each refused
submission's answer returns `settled`, each refused edit returns to the server's row, and both
peers show the same contents for both annotations. On each refusing side, `{ undoOf }` of the
refused edit is `skipped` (no undo record), and on the Rust side `{ undoOf }` of the accepted
square edit below it takes the square back to `from rust` on both peers. Round three: a refused Rust
create disappears. Both end with no pending, equal snapshots, 4 records and 1 resource. Removing
the refusal of the Rust edit fails the test.

## Step 5: benches

Rust `sync_bench`, sync off, at `b4a7ff6d73` (the 12-14 end, its own library `4e1acb1cf`) and at
the merged tip, two runs each, 5 rounds, run one at a time on a quiet container. Over 37 steps the
tip/base ratio of medians runs from 0.93 to 1.05, median 1.00. Two runs of the same build differ by
0.89 to 1.06 (base) and 0.91 to 1.12 (tip), so nothing here is a regression. 12-14 recorded 0.84 to
1.05.

| Step | base ms | tip ms |
|---|---|---|
| heavy `thread` | 28.12 | 28.12 |
| heavy `many` | 22.41 | 22.33 |
| heavy `restore` | 13.27 | 13.26 |
| links `open` | 252.23 | 251.90 |
| empty `rotateFirst` | 192.11 | 199.80 |

All modes at the tip (median ms): heavy `thread` 28.9 off, 52.3 enabled, 52.9 with a listener;
heavy `apply` 42.0; links `rotateFirst` 64.2 off, 132.8 enabled. Upstream's TypeScript
`sync-bench.test.ts` on the same machine: heavy `thread` 58.1 off, 89.5 enabled; links
`rotateFirst` 55.3 off, 279.0 enabled.

Upstream's `sync-recovery-bench.test.ts` has no Rust counterpart; it ran on the TypeScript engine
over both runtimes:

| Scenario | wasm write / reopen ms | native write / reopen ms | batches |
|---|---|---|---|
| queue | 535.8 / 152.2 | 371.0 / 156.2 | 1,000 |
| shared | 460.3 / 21.8 | 407.5 / 17.5 | 32 |
| history | 3,316.7 / 4,600.5 | 3,237.9 / 4,345.4 | 21 |
| waiting | 1,279.1 / 1,266.0 | 1,242.7 / 1,288.3 | 101 |
| large | 816.4 / 206.1 | 693.8 / 178.4 | 4 |

`scripts/cu-c8/bench.sh` runs all of it.

## Step 6

Not done; CU-C8-D4. The manifest's binding-source hash did not match the tree before this catch-up
either, and `tooling/dotnet-parity/README.md:1-16` asks for a fresh gate run on a matching runtime
graph, which this container doesn't have.

## Left open

- CU-C2-D1 and CU-C8-D4 clear with CU-C12's payload.
- `epdf-uniffi-bindgen-cs`' manifest warns `unused dependency uniffi`, as at CU-C1.
