# CU-C2 decisions

Decisions made while merging upstream viewer `00d5eaf190` into `research/catchup-2026-12-07-plugins`
and measuring the start state against `30d1e2535`. None is a Rust-only divergence.

## CU-C2-D1. `runtime-src` gets `15ef16e5f` from CU-C1's bundle

Decision: before `scripts/sync-upstream.sh` ran, `git submodule update --init` checked out
`runtime-src` at `b1b66a3f9` in `/workspaces/wt/CU-C2`. That clone fetched `d70edea37` from
embedpdf/runtime (the bundle's one missing prerequisite) and then `catchup/2026-12-07-runtime` from
`/workspaces/bundles/runtime-catchup-2026-12-07.bundle`. The script then fast-forwarded the clone's
`research/multi-platform-rust-core` from the fork's `b1b66a3f9` to `15ef16e5f` and committed the
viewer merge with the pointer at `15ef16e5f`.
Reason: a fetch straight from `/workspaces/runtime` fails, because that clone is blobless and its
promisor fetch is off ("could not fetch 2045815ee… from promisor remote"). The bundle carries
both runtime commits and nothing else. 2026-12-01's CU-C2-D1 did the same.
Cost: the pointer names a commit only this machine has until the user allows the runtime push (D-3).
Reverse: reset the branch to `36af1bf8c` and the submodule clone's branch to `b1b66a3f9`.

## CU-C2-D2. `pnpm-lock.yaml` stays as merged

Decision: the merge leaves `pnpm-lock.yaml` as it was on plugins.
Reason: upstream's range does not touch it, and `pnpm install --frozen-lockfile` at the merge
reports "Lockfile is up to date, resolution step is skipped" (`/workspaces/logs/CU-C2/prep-head.log`).
Cost: none.
Reverse: none needed.

## CU-C2-D3. The `30d1e2535` baseline is measured fresh, on its own pins

Decision: the baseline columns come from `/workspaces/wt/base`, detached at `30d1e2535`, prepped with
`WASM32_EH_PIN=/workspaces/wasm32-eh-pin-b1b66a3f9.json` and its own linux-arm64 pin (`42f70f654`),
target `/workspaces/target-base`. Neither checkout has a published wasm32 payload (runtime states
`3ef1d6e429d8bbaa` at the head, `c3a82b80b983bd20` at the baseline), so both build wasm32 without the
Rust core, as `scripts/prep.sh` does when the fetch fails. The two suites ran one after the other.
Reason: the expired OCSP fixtures and the full-screen flake depend on the day and the run, so only a
same-day baseline tells a merge failure from one that was already there.
Cost: one more suite run (about 20 minutes) and a second target dir (`/workspaces/target-base`).
Reverse: none needed.

## CU-C2-D4. The two failing checks are measured, not fixed

Decision: `changes:check` and the plugin `vectors:check` (with `coverage:check` behind it) stay
failing. To name the cause, each generator ran once in `/workspaces/wt/CU-C2`, the diff was read,
and the vector files were restored with `git checkout --`.
Reason: regenerating vectors is CU-C3's job, and the brief keeps Rust fixes out of CU-C2.
Cost: CU-C3 starts from two known diffs instead of finding them.
Reverse: none needed.
