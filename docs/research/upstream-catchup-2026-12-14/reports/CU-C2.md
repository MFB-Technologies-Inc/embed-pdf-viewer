# CU-C2: upstream merge and start state

`research/catchup-2026-12-14-plugins` merges upstream main `5c27704b47` as `9f7c2479f`, with
`runtime-src` at CU-C1's runtime tip `97f36fbb2`. Two paths conflicted, the two the plan's probe
named: the `runtime-src` pointer, which `sync-upstream.sh` set, and
`packages/engine/services/src/worker-host/WorkerHost.ts`, resolved by keeping both sides.
`cargo build --workspace --locked` fails where the plan said it would, at
`crates/pdfium/src/capture.rs:201`, on the canonical export's new sixth argument. 34 of 36 engine
`:check` scripts and 2 of 4 plugin checks pass. The TS packages pass 11,723 tests and fail 8; of the
8, only one fails at the merge and not at the plugins baseline `237155ff0f` in the same container,
and its cause is not settled (below). Decisions are in [`../decisions.md`](../decisions.md).

## Commits

| Commit | Summary |
|---|---|
| `9f7c2479f` | Merge `catchup/upstream-5c27704b47` (= `5c27704b47`) into `research/catchup-2026-12-14-plugins`; `runtime-src` to `97f36fbb2` |
| the commit that adds this file | CU-C2 report, decisions and scripts |

The branch starts at the plan branch tip `2688d489cc` (plugins `237155ff0f` plus doc commits), which
came into the container clone by a bundle of `6bca1ce919..research/catchup-2026-12-14-plan`. Both
commits were made in the container worktree `/workspaces/wt/CU-C2` with the container git identity
and came to the host as a bundle. Nothing was pushed.

## Merge

```
scripts/sync-upstream.sh --from catchup/upstream-5c27704b47 --runtime-commit 97f36fbb2
```

`runtime-src` in the worktree was cloned from `/workspaces/runtime`, the container's runtime fork
clone, which holds `97f36fbb2` (CU-C2-D1). The script fetched the fork's
`research/multi-platform-rust-core` from GitHub (`15ef16e5f`), fast-forwarded the submodule's copy
of that branch to `97f36fbb2`, merged the viewer with `--no-commit`, set the pointer over git's
submodule conflict (git suggested `84c80b866`, the merge without the scripts fix) and stopped on
`WorkerHost.ts`. `.gitmodules` did not conflict. After the resolution and `git commit --no-edit`, a
rerun of the same command printed "already has catchup/upstream-5c27704b47 5c27704b4" and exited 0.
It names payload `07828a120e99005c` as not published.

`WorkerHost.ts` conflicted in one hunk, the field list of `class WorkerHost`: plugins'
`private rehearsal: RustSessionRehearsal | null` and upstream's
`private readonly lockedSync = new Map<string, SyncOpenRequest>()` (#1235). Both fields stay, the
plugins one first. The imports of both merged without a conflict. The merge's change to the file
against the plugins side has exactly the changed lines of upstream's `00d5eaf190..5c27704b47` diff
of it (210 insertions, 18 deletions, compared sorted).

Upstream brought 64 commits (51 non-merge, 9 first-parent). Against `2688d489cc` the merge changes
202 files, 22,490 insertions and 640 deletions; 103 of the files are under `packages/`, the plan's
counts. `pnpm-lock.yaml`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` and `.devcontainer/` are
untouched, and `python3 -I .devcontainer/check-pins.py` at the merge prints "Development image pins
match the repository." with CU-C0's log hash `41498074`. `pnpm install --frozen-lockfile` exits 0
("Lockfile is up to date").

`packages/engine/runtime/engine-runtime-build.json` now pins upstream's own runtime release
`4e1acb1cf`, as upstream's main does. The fork's runtime commit is recorded in one place in this
job, the wasm32-eh pin `/workspaces/wasm32-eh-pin-97f36fbb2.json`: CU-C1's
`/workspaces/wasm32-eh-pin.json` with `sha` set to `97f36fbb262585df65131b8ba7ab56f807c74dfb`, still
naming the `84c80b866` archive and its sha256 `05c145f8…`. CU-C1 showed the two commits differ in
release scripts, a workflow, docs and tests only. `fetch-libpdfium.sh` reads only `url` and
`sha256`, so the field is a record, not a check.

## Start state

All in the container, through `heavy-build.sh CU-C2 -- … run-suites.sh`: `prep.sh` (dependencies,
PDFium linux-x64 `4e1acb1cf` from upstream's release, wasm32-eh from the pin above, a wasm32 payload
built without the Rust core because `07828a120e99005c` is not published, every package build,
FreeType), `prep-extra.sh` (the linux-x64 addon, Playwright's browsers), the workspace build, then
`suite.sh` with `engconf plugconf ts`. `suite.sh`'s cargo part was left out because the workspace
does not compile. There is no full baseline run (CU-C2-D2): CU-C0 built `237155ff0f` green, and the
packages that failed were rerun alone at the merge and, for `@embedpdf/viewer`, at `237155ff0f`.

| Check | Command | Exit | Result |
|---|---|---|---|
| Merge | `scripts/sync-upstream.sh --from … --runtime-commit 97f36fbb2`, then the rerun | 1, then 0 | stops on `WorkerHost.ts` as expected; rerun finds both merges done |
| Pin check | `python3 -I .devcontainer/check-pins.py` | 0 | pins match |
| Prep, merge | `WASM32_EH_PIN=… prep.sh` | 0 | `pnpm install --frozen-lockfile` clean, wasm32 built without the Rust core |
| Addon and browsers | `prep-extra.sh` | 0 | addon built, browsers installed |
| Workspace build | `cargo build --workspace --locked` | 101 | 1 error, `pdfium` (lib) |
| engine `:check` scripts | `suite.sh … engconf` | | 34 of 36 pass; `operations:check`, `wire:check` fail |
| plugin checks | `suite.sh … plugconf` | | 2 of 4 pass; `vectors:check`, `coverage:check` fail |
| TS `turbo run test` over `packages/**` | `suite.sh … ts` | 1 | 95 of 98 tasks; 46 packages, 11,723 passed, 8 failed, 24 skipped |
| `@embedpdf/viewer` alone, merge | `pnpm --filter @embedpdf/viewer test` | 1 | 608 passed, 4 failed |
| `@embedpdf/viewer-react` alone, merge | `pnpm --filter @embedpdf/viewer-react test` | 0 | 27 passed |
| `@embedpdf/viewer` alone, `237155ff0f` | `prep.sh`, then `pnpm --filter @embedpdf/viewer test` | 1 | 609 passed, 3 failed |
| Plugin vectors regenerated, merge | `pnpm run -s vectors` in `tooling/plugin-conformance` | 0 | 2 files differ, then restored |

The TS counts sum vitest's per-package `Tests` lines (`scripts/ts-counts.py`).

### Failures by cause

The canonical export's sixth argument (runtime#154, with #1239). The one build error:

```
error[E0061]: this function takes 6 arguments but 5 arguments were supplied
    --> crates/pdfium/src/capture.rs:201:13
 206 |                 &raw mut size,
     |                 ------------- argument #5 of type `*const i8` is missing
```

`pdfium-sys` generates its bindings from the new headers, so the call to
`EPDFDoc_ExportDictCanonicalToOwnedBuffer` lacks `skip_metadata_strings`. Every crate that depends on
`pdfium` is left unbuilt, so `cargo test` cannot run until this compiles. CU-C3 may stub it; CU-C4
owns it. The only warning is the unused `uniffi` dependency of `epdf-uniffi-bindgen-cs`, as at CU-C0.

The sync worker jobs (#1235, `75e39b9c5` "Add the contract of doc.sync and its worker jobs to
engine-core"). `packages/engine/core/src/wire/worker-protocol.ts` gains the request kinds
`sync.apply`, `sync.snapshot`, `sync.keyOf` and `sync.refOf`, 100 kinds against the 96 the
conformance tooling documents. `operations:check` prints "sync.apply: in worker-protocol.ts with no
row. Add one to operations.ts." for each of the four and asks for `multiplatform-plan.md` Section 2
and `multiplatform-port-order.md` Section 6 to move with it; `wire:check` stops in
`tooling/engine-conformance/src/generate-wire-vectors.ts:81` with "expected 96 request kinds, the
union has 100". Both belong to the sync port (CU-C5, CU-C6). `changes:check` passes: unlike
2026-12-07, `@embedpdf/engine-core` stays at `3.6.0`.

Floating-point output on amd64. `vectors:check` finds `vectors/core/annotation-geometry-basics.json`
and `vectors/core/geometry-affine.json` stale, and `coverage:check` stops behind it. Regenerated,
each changes in the last digit of one value: `6.4278760968653925` becomes `6.427876096865392` in the
first (1 line), `0.5623790762907029` becomes `0.562379076290703` in the second (2 lines). Nothing the
geometry and annotation-geometry suites read changed: `git diff 237155ff0f 9f7c2479f -- tooling/plugin-conformance packages/core
packages/models` is empty. The vectors were last written on arm64 containers and this one is amd64
(CU-C0), so we read this as the platform's math library rounding differently, not as an upstream
change. We did not prove it by running the generator at `237155ff0f` here. The files were restored
(CU-C2-D3). If CU-C3 confirms it, the generator's output depends on the host architecture and
whoever regenerates on amd64 will rewrite these two files.

OCSP fixture expiry, at both commits. `@embedpdf/core-signature` fails 2 of 632, the same 2 as on
2026-12-07: `answers another program made (certomancer) > OpenSSL reads the same answers the same
way` and `OpenSSL as the reader > the test authority's answers verify, and say what the checker
reads in them`, OpenSSL refusing an OCSP answer whose window ended `2026-11-14T21:39:30Z`
(`packages/core/signature/test/revocation/interop.test.ts:67`).

Timing under emulation, at both commits. `@embedpdf/viewer` fails the same 3 tests at the merge
(suite run and alone) and at `237155ff0f` alone, each a 20-second `page.waitForFunction` timeout:
`signature-long-term.test.ts > the sign dialog says when the verification information could not be
added` (`packages/viewer/main/test/signature-long-term.test.ts:240`),
`signature-timestamps.test.ts > an authority that does not answer` and `> an authority that refuses`
(`packages/viewer/main/test/signature-timestamps.test.ts:193`, `:208`). 2026-12-07's arm64 baseline
passed all 612, so the likely cause is the amd64 container under emulation. Two more failed only in the
parallel suite run and passed alone: `small-screens.test.ts > slides in with its layer still`
(3 animation frames, more than 5 expected) and `@embedpdf/viewer-react`
`components.test.ts > measures the variant React draws`.

Not settled, at the merge only. `packages/viewer/main/test/lazy-features.test.ts:196`, `a feature's
code > opens without fetching anything once fetched`, fails in both merge runs with
`expected [ '/encoder-worker.js', '/encoder-worker.js' ] to deeply equal []`, and passes at
`237155ff0f`. Nothing under `packages/viewer` changed, but the two runs did not use the same wasm32
payload: the baseline downloaded the published `a71ee91ade9cd7ce`, the merge built one without the
Rust core. The encoder worker belongs to the TS render path (`packages/engine/main/src/render/`), so
the payload difference may be the cause; upstream's engine changes may be. CU-C3 should rerun the
test at the merge with a payload built with the Rust core, or at the baseline with one built
without it, before calling it a regression.

## Evidence

Hashes are sha256, first 8 hex digits. Logs are in `/workspaces/logs/CU-C2/` in the container.

| Check | Log | sha256 |
|---|---|---|
| Merge, rerun | `sync-upstream.log`, `sync-upstream-rerun.log` | `fbb52828`, `fdcc17f8` |
| Pin check | `check-pins.log` | `41498074` |
| Prep, merge and baseline | `prep-head.log`, `base/prep-base.log` | `9ae332d5`, `f4952c59` |
| Addon and browsers | `prep-extra-head.log` | `1d63177c` |
| Workspace build | `cargo-build.log` | `7a3b0042` |
| engine `:check` | `head/engconf.all`; `head/engconf.operations:check.log`, `head/engconf.wire:check.log` | `d7954329`; `9664ea18`, `04ca2065` |
| plugin checks | `head/plugconf.all` | `fbb1c659` |
| TS tests | `head/ts.log` | `25b2d9fd` |
| Reruns at the merge | `head/viewer-rerun.log`, `head/viewer-react-rerun.log` | `8e2334ee`, `671a5819` |
| Viewer at `237155ff0f` | `base/viewer.log` | `477a582f` |
| Plugin vectors regenerated | `head/regen-plugin-vectors.log` | `dd314c04` |

`head/plugconf.all` hashes as 2026-12-07's head did because the file lists only script names and
results. The baseline's `prep.sh` exits 1 at its last step, `freetype-src.sh`, because
`/workspaces/wt/base` has no `runtime-src` checkout; the viewer test does not need FreeType.

## Container

Container `embed-pdf-catchup1214`, volume `embedpdf-catchup1214`. Additions to
[CU-C0's table](CU-C0.md#container) and CU-C1's:

| Path | Contents |
|---|---|
| `/workspaces/wt/CU-C2` | Worktree on `research/catchup-2026-12-14-plugins`, prepped: dependencies, PDFium linux-x64 `4e1acb1cf` (upstream release) and wasm32-eh `84c80b866` in `packages/engine/runtime/build/libpdfium`, a wasm32 payload without the Rust core, the linux-x64 addon, all package builds, FreeType source. `runtime-src` at `97f36fbb2`, cloned from `/workspaces/runtime`. Target `/workspaces/target`. |
| `/workspaces/wt/base` | Worktree detached at `237155ff0f`, prepped but for FreeType, with the published wasm32 payload `a71ee91ade9cd7ce`. No `runtime-src`. |
| `/workspaces/wasm32-eh-pin-97f36fbb2.json` | The wasm32-eh pin naming `97f36fbb2` (above) |
| `/workspaces/bin/clang` | `scripts/clang-shim.sh` |
| `/workspaces/scripts/` | This job's scripts beside CU-C0's `env.sh` |
| `/workspaces/bundles/plan-c2.bundle` | The plan branch bundle |

The container clone's config now has
`submodule.packages/engine/runtime/runtime-src.url=/workspaces/runtime`, so every worktree of
`/workspaces/embed-pdf-viewer` initializes `runtime-src` from the local runtime clone.

## Scripts

`scripts/` gains 2026-12-07's `prep.sh`, `prep-extra.sh`, `suite.sh`, `freetype-src.sh` and
`ts-counts.py` with a header line added and otherwise unchanged, `clang-shim.sh` unchanged, and a
new `run-suites.sh` that runs prep, the build and `suite.sh` at the merge only.
