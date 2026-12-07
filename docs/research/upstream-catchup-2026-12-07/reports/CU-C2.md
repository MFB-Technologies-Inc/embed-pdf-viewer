# CU-C2: upstream merge and start state

`research/catchup-2026-12-07-plugins` merges upstream main `00d5eaf190` as `3abb49188`, with
`runtime-src` at CU-C1's runtime tip `15ef16e5f`. Only the submodule pointer conflicted, as the
plan's probe said, and `sync-upstream.sh` resolved it. No follow-up commit was needed: upstream
changed no Rust and no runtime export, so `cargo build --workspace --locked` is green with no edit
and `cargo test --workspace` passes all 3,805 tests, as at `30d1e2535`. 35 of 36 engine `:check`
scripts and 2 of 4 plugin checks pass, against 36 of 36 and 4 of 4 at the baseline. Both failures
come from upstream TypeScript the Rust side has not caught up with: the release's API version
`3.6` (#1206) and the cross-signed trust path (#1209). CU-C3 regenerates both. Decisions are in
[`../decisions/CU-C2.md`](../decisions/CU-C2.md).

## Commits

| Commit | Summary |
|---|---|
| `36af1bf8c` | `docs(catchup): CU-C0/CU-C1 record fixes` (below) |
| `3abb49188` | Merge `catchup/upstream-00d5eaf190` (= `00d5eaf190`); `runtime-src` to `15ef16e5f` |
| the commit that adds this file | CU-C2 report, decisions and scripts |

Made in the container worktree `/workspaces/wt/CU-C2` with the container git identity, and brought
to the host as a bundle.

## Merge

```
scripts/sync-upstream.sh --from catchup/upstream-00d5eaf190 --runtime-commit 15ef16e5f0c4701eebf2f81f05feb11ed7c3ab46
```

The script fetched the fork's `research/multi-platform-rust-core` (`b1b66a3f9`), fast-forwarded the
worktree's copy to `15ef16e5f` (fetched from CU-C1's bundle first, CU-C2-D1), merged the viewer with
`--no-commit`, set the pointer over git's submodule conflict (git itself suggested `756731b45`),
found no other conflict, and committed. `.gitmodules` did not conflict. It ran without `--push`
and ends with "payload 3ef1d6e429d8bbaa isn't published yet".

Upstream brought 25 commits (16 non-merge) since `7b7201308`. Against `36af1bf8c` the merge changes
262 files, 3,359 insertions and 668 deletions; 156 of the files are under `packages/`, the plan's
counts. `pnpm-lock.yaml`, `Cargo.toml`, `Cargo.lock`, `rust-toolchain.toml` and `.devcontainer/` are
untouched (CU-C2-D2), and `python3 .devcontainer/check-pins.py` at the merge prints "Development
image pins match the repository." with the same log hash as CU-C0 (`41498074`).

## Start state

All in the container: `scripts/prep.sh` on each checkout, then `scripts/run-suites.sh`
(`prep-extra.sh`, the workspace build, `suite.sh` at the head, then at the baseline). The head
`3abb49188` runs on PDFium linux-arm64 `d70edea37` (upstream release) and wasm32-eh `756731b45`; the
baseline `30d1e2535` on linux-arm64 `42f70f654` and wasm32-eh `b1b66a3f9` (CU-C2-D3). Neither has a
published wasm32 payload, so both build one without the Rust core.

| Check | Baseline `30d1e2535` | Head `3abb49188` |
|---|---|---|
| `cargo build --workspace --locked` | (not run separately) | exit 0 in 26.6 s; one warning, the unused `uniffi` dependency in `epdf-uniffi-bindgen-cs`, as at CU-C0 |
| `cargo test --workspace --no-fail-fast` | 3,805 passed, 0 failed, 2 ignored | 3,805 passed, 0 failed, 2 ignored |
| engine `:check` scripts | 36 of 36 | 35 of 36: `changes:check` fails |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 2 of 4: `vectors:check` and `coverage:check` fail |
| TS `turbo run test` over `packages/**` | 96 of 98 tasks; 11,243 passed, 3 failed, 22 skipped | 97 of 98 tasks; 11,316 passed, 2 failed, 22 skipped |

The TS counts sum vitest's per-package `Tests` lines (`scripts/ts-counts.py`).

### Failures at the head, with causes

`changes:check` prints `DIFFERS changes/kinds.json`. Regenerated, the only change is
`"apiVersion": "3.5"` to `"3.6"`. `API_VERSION` is read from `@embedpdf/engine-core`'s
`package.json` (`packages/engine/core/src/wire/apiVersion.ts:31`), which the release PR #1206
(`0ab6fa729`, "chore: version packages") moved from `3.5.0` to `3.6.0`. No `*_SINCE` constant
changed.

`vectors:check` reports one stale file, `vectors/core/signature-trust.json`, and `coverage:check`
stops behind it ("the generators failed under coverage; fix vectors:check first"). Regenerated, 9 of
its 96 cases change, all in the settled verdict's `resolved` member: `trust-expired-signer`,
`trust-ca-without-basic-constraints`, `trust-ca-without-cert-sign`, `trust-issuer-not-ca`,
`trust-tampered-signer`, `trust-aki-issuer-only`, `trust-ca-critical-not-ber`,
`trust-ca-path-length-only` and `trust-policy-two-certificates`. Each loses `withoutIssuer` and its
`reason` changes from "no certificate was found that issued …" to the path builder's own reason
("The certificate is either not yet valid or expired", "One of intermediate certificates is not a
CA certificate", "No valid certificate paths found", "Policy mapping prohibited"). That is #1209
(`dc26f0b86`, "Trust a path through an anchor when a cross-signed copy of it is offered") in
`packages/core/signature/src/trust.ts`, the only commit in the range that touches that file. We
read the change as a failing path now being judged on why it fails, not reported as missing an
issuer; CU-C3 confirms that against the code. The Rust side is `signature-core`'s `trust.rs`,
CU-C4's work.

Both generators were run once to read these diffs, and the files restored (CU-C2-D4); the logs are
`head/regen-changes.log` and `head/regen-plugin-vectors.log`. `test:harness` and `typecheck` pass:
unlike 2026-12-01, no upstream fixture type gained a member the harness lacks.

### Failures at both commits

`@embedpdf/core-signature` fails the same 2 tests as on 2026-12-01: `answers another program made
(certomancer) > OpenSSL reads the same answers the same way` and `OpenSSL as the reader > the test
authority's answers verify, and say what the checker reads in them`, both with "certificate.pem:
WARNING: Status times invalid." That is OpenSSL refusing an OCSP answer's validity window: the
assertions that fail are `packages/core/signature/test/revocation/interop.test.ts:126`, in the test
that starts at `interop.test.ts:119`, and `interop.test.ts:248`, in the one at `:225`. The
certomancer fixture's OCSP answer was valid only until `2026-11-14T21:39:30Z`
(`interop.test.ts:67`).

The baseline also fails `@embedpdf/viewer` `test/fullscreen.test.ts > full screen > fills the screen
with the viewer's own box, not the page, through a transform around it`. Run alone,
`pnpm --filter @embedpdf/viewer test` at the baseline passes 612 of 612. This is the full-screen
timing flake 2026-11-30 and 2026-12-01 saw under the parallel turbo run; the head passed it in its
suite run.

## Not done here

CU-C1 left the Rust wasm payload's link against the new `EM_JS` function to this job. It is not in
CU-C2's job text and nothing in these suites links it: both checkouts built wasm32 without the Rust
core. One thing found on the way for whoever links it: `scripts/publish-engine-payload.mjs` accepts
a fork stamp from an archive at another commit only when the commits between change files outside
the build (`scripts/lib/payload-notes.mjs:153-159`). `756731b45..15ef16e5f` changes
`patches/embedpdf-runtime/apple/build.patch`, `scripts/embedpdf-runtime/apply-patches.sh` and
`unapply-patches.sh`, none of them on that list, so the `756731b45` wasm32-eh archive will be refused
for a pin at `15ef16e5f`. The fix is a wasm32-eh build of `15ef16e5f` (`scripts/build-wasm32-eh.sh`,
about 3 minutes of compile plus the sync, per CU-C1), the reverse CU-C1-D9 names.

## Record fixes

`36af1bf8c` corrects four points in the CU-C0 and CU-C1 records. `reports/CU-C1.md` gave a false
cause for the runtime commit count: `42f70f654..d70edea37` is 22 commits, 18 non-merge, 4 merges, 3
on the first-parent line, and the plan's 21 was simply off by one. The same report now says that
`docs/embedpdf/fork-ledger.md` also shows new blob ids in the fork delta, only from upstream's edits
outside the fork's hunks (the fork's two hunks change the same lines before and after).
`reports/CU-C0.md` and `decisions/CU-C1.md` name the container git identity by its address, and host
paths in this run's records are written `~/repos/...`. The headers of `scripts/slices/slices-run.sh`
and `slices.sh` mark the lines that describe the 2026-12-01 and 2026-11-30 runs.

## Evidence

Hashes are sha256, first 8 hex digits. Logs are in `/workspaces/logs/CU-C2/` in the container.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Merge | `scripts/sync-upstream.sh --from … --runtime-commit …` | 0 | `sync-upstream.log` | `dece12a2` |
| Pin check at the merge | `python3 .devcontainer/check-pins.py` | 0 | `check-pins.log` | `41498074` |
| Prep | `[WASM32_EH_PIN=…] scripts/prep.sh` | 0, 0 | `prep-head.log`, `prep-base.log` | `7983014e`, `cbca2c0d` |
| Addon and browsers | `scripts/prep-extra.sh` | 0, 0 | `prep-extra-head.log`, `prep-extra-base.log` | `432aa0c5`, `4e572e0f` |
| Workspace build | `cargo build --workspace --locked` | 0 | `cargo-build.log` | `81ebf7f4` |
| cargo, head and base | `suite.sh … cargo` | 0, 0 | `head/cargo.log`, `base/cargo.log` | `b40c43e7`, `d6c1632b` |
| engine `:check` | `suite.sh … engconf` | | `head/engconf.all`, `base/engconf.all` | `6cc5aaa4`, `27a10bbd` |
| plugin checks | `suite.sh … plugconf` | | `head/plugconf.all`, `base/plugconf.all` | `fbb1c659`, `0778cdb1` |
| TS tests | `suite.sh … ts` | 1, 1 | `head/ts.log`, `base/ts.log` | `72096775`, `3e292251` |
| Viewer rerun, base | `pnpm --filter @embedpdf/viewer test` | 0 | `base/viewer-rerun.log` | `e7fbab7a` |
| `changes` regenerated, head | `pnpm run -s changes` in `tooling/engine-conformance` | 0 | `head/regen-changes.log` | `fff75ee0` |
| Plugin vectors regenerated, head | `pnpm run -s vectors` in `tooling/plugin-conformance` | 0 | `head/regen-plugin-vectors.log` | `8529492d` |

The baseline's `engconf.all` (`27a10bbd`) and `plugconf.all` (`0778cdb1`) hash as 2026-12-01's
baseline did, because those files list only script names and results.

## Container

Container `embed-pdf-catchup1207`, volume `embedpdf-catchup1207` at `/workspaces`. Use `docker exec
embed-pdf-catchup1207 bash -c '…'`; `source /workspaces/scripts/env.sh <checkout> <target-dir>` sets
the cargo and PDFium variables. Additions to [CU-C1's table](CU-C1.md#container):

| Path | Contents |
|---|---|
| `/workspaces/wt/CU-C2` | Worktree on `research/catchup-2026-12-07-plugins`, prepped: dependencies, PDFium linux-arm64 `d70edea37`, wasm32-eh `756731b45`, a wasm32 payload without the Rust core, the linux-arm64 addon, all package builds, FreeType source. `runtime-src` at `15ef16e5f`. Target `/workspaces/target`. |
| `/workspaces/wt/base` | Worktree detached at `30d1e2535`, prepped on its own pins (linux-arm64 `42f70f654`, wasm32-eh `b1b66a3f9`). Target `/workspaces/target-base`. |
| `/workspaces/scripts/` | This run's `scripts/` |
| `/workspaces/freetype-src` | FreeType, as `runtime-src/DEPS` pins it |
| `/workspaces/logs/CU-C2/` | Logs; `head/` and `base/` hold the suite output |

Playwright's browsers are in `/home/node/.cache/ms-playwright` inside the container, not the volume;
`scripts/prep-extra.sh` puts them back after a container rebuild.

## Scripts

`scripts/` gains 2026-12-01's `prep.sh`, `prep-extra.sh`, `suite.sh`, `freetype-src.sh` and
`ts-counts.py` with a header line added and otherwise unchanged, `clang-shim.sh` and
`cargo-by-crate.py` unchanged, and `run-suites.sh` with the baseline moved to `30d1e2535`.
