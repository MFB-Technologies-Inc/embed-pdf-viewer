# CU-C0: setup and baseline

The starting tip is green on 55 of 59 rows. The four red ones are a stale `rust-coverage.json`, a
font test that needs a file this checkout lacks, the .NET parity gate, and two known type errors.
[`decisions.md`](../decisions.md) has an entry for each. The first two weren't on the plan's list of
expected reds.

## Pins

| What | Commit | Checked |
|---|---|---|
| Plugins, the starting tip | `5cc1a418187b29f5e5f2daa97cbd22eaed53de48` | `git ls-remote fork`, no newer commits |
| Upstream target | `b220b1d59a` | `git cat-file -t` answers `commit`; `upstream-b220b1d59a` pins it |
| `runtime-src` | `e7735d39292448b5ab725bf468625a9ec4eeb2da` | the submodule is checked out there, from the fork |
| Published runtime | `2efde111cd1f919f0c865b2697cbdee19c0e140f` | `engine-runtime-build.json` and `BUILD-METADATA.json` |

The rows ran at `2a209cc1ee`, which is the tip plus two commits that only add the plan.

## Container

`embed-pdf-catchup1229` runs arm64 on `embedpdf-dev:latest` (built from `7aa3e8928e`), with its clone
in volume `embedpdf-catchup1229`. Everything here ran on arm64. `target` in the clone is a link to
`/workspaces/target`, because `crates/epdf-web/scripts/build.sh` reads `<checkout>/target` whatever
`CARGO_TARGET_DIR` says.

`.devcontainer/setup.py` installed the packages with `--frozen-lockfile`, fetched the `linux-arm64`
and `wasm32-eh` slices and built the Node addon. Then it stopped: no wasm payload is published for
the tip (`57e998dc53468d12`). We linked one with `scripts/link-wasm-payload.sh` (CU-C0-D5) and ran
the rest of the setup steps by hand.

`.devcontainer/check-pins.py` exits 1 once `runtime-src` is checked out. It looks for `echo "3.1.72"`
in the fork's `emsdk-version.sh`, which now says `VERSION="3.1.72"`. The versions themselves agree
(3.1.72 and 4.0.0), so the image is right and the check's pattern is out of date. We left it alone.

## Baseline

`scripts/rows.sh CU-C0`, logs in `/workspaces/logs/CU-C0`. It ran in five parts, so that the runtime
build could use the machine between them. `rows.sh` then changed how it names failures and log files,
and we ran `engine-typecheck`, `rust-coverage:check` and `core-wasm-gc` again with the changed script.
The first two replaced their results here, and `core-wasm-gc` ran under a scratch label with the same
18 passed. The other rows are from the first version.

| Row | Result |
|---|---|
| `cargo-test` (`--workspace --no-fail-fast`) | 4,860 passed, 0 failed, 2 ignored, 449 binaries |
| `cargo-fmt`, `cargo-clippy` (`--workspace --all-targets -D warnings`) | clean |
| `plugin-conformance` | 91 passed, 6 binaries |
| `wire-contract` | 22 passed |
| `vectors:check` | 128 files current |
| `replay:check` | exit 0; 1,149 passed, 1 ignored, 182 binaries |
| `coverage:check` | current: statements 87,933 of 92,398, branches 17,396 of 19,149 |
| `rust-coverage:check` | red: the file is stale (CU-C0-D1) |
| `audit:kernel` | 107 cases, 911 steps, 137 refusals, 0 unmatched, 0 crashes |
| `test:harness`, `plugin-typecheck` | 111 passed; clean |
| engine-conformance `:check` | 36 of 36 |
| `engine-typecheck` | red: `TS2352` at `src/generate-change-vectors.ts:1475` and `:1848` (CU-C0-D4) |
| `node-addon-build`, `node-addon` | exit 0 |
| `wasm-build` | exit 0 |
| `core-wasm-test`, `core-wasm-gc` (together `test:wasm`) | 895 passed, 1 skipped; 18 passed |
| `core-wasm-typecheck` | clean |
| `epdf-web` (wasm32) | 82 passed, 14 binaries |
| `packages-test` | red: 13,170 passed, 1 failed, 23 skipped in 47 suites; 98 of 99 tasks (CU-C0-D2) |
| `packages-typecheck` | 102 of 102 tasks |
| `dotnet-parity` | red: stops before it compares anything (CU-C0-D3) |

The two ignored Rust tests are `hot_host_calls`, a measurement, and
`the_plugins_build_without_the_harness`, a nested cargo build.

Per package, for CU-M:

| Package | Passed | Failed | Skipped |
|---|---|---|---|
| `@embedpdf/angular` | 225 | 0 | 0 |
| `@embedpdf/core` | 1513 | 0 | 0 |
| `@embedpdf/core-acrojs` | 77 | 0 | 0 |
| `@embedpdf/core-annotation` | 830 | 0 | 0 |
| `@embedpdf/core-fonts` | 19 | 1 | 0 |
| `@embedpdf/core-form` | 15 | 0 | 0 |
| `@embedpdf/core-geometry` | 79 | 0 | 0 |
| `@embedpdf/core-js-sandbox` | 11 | 0 | 0 |
| `@embedpdf/core-signature` | 861 | 0 | 3 |
| `@embedpdf/core-stage` | 63 | 0 | 0 |
| `@embedpdf/core-text` | 18 | 0 | 0 |
| `@embedpdf/core-trust-lists` | 546 | 0 | 1 |
| `@embedpdf/core-ui` | 187 | 0 | 0 |
| `@embedpdf/engine` | 3012 | 0 | 15 |
| `@embedpdf/engine-core` | 1566 | 0 | 1 |
| `@embedpdf/plugin-actions` | 103 | 0 | 0 |
| `@embedpdf/plugin-annotation` | 401 | 0 | 0 |
| `@embedpdf/plugin-attachment` | 16 | 0 | 0 |
| `@embedpdf/plugin-commands` | 55 | 0 | 0 |
| `@embedpdf/plugin-fonts` | 24 | 0 | 0 |
| `@embedpdf/plugin-form` | 517 | 0 | 3 |
| `@embedpdf/plugin-history` | 87 | 0 | 0 |
| `@embedpdf/plugin-i18n` | 48 | 0 | 0 |
| `@embedpdf/plugin-interaction` | 28 | 0 | 0 |
| `@embedpdf/plugin-link` | 15 | 0 | 0 |
| `@embedpdf/plugin-measurement` | 23 | 0 | 0 |
| `@embedpdf/plugin-metadata` | 14 | 0 | 0 |
| `@embedpdf/plugin-outline` | 38 | 0 | 0 |
| `@embedpdf/plugin-page-edit` | 38 | 0 | 0 |
| `@embedpdf/plugin-redaction` | 25 | 0 | 0 |
| `@embedpdf/plugin-render` | 142 | 0 | 0 |
| `@embedpdf/plugin-search` | 28 | 0 | 0 |
| `@embedpdf/plugin-selection` | 75 | 0 | 0 |
| `@embedpdf/plugin-shell` | 7 | 0 | 0 |
| `@embedpdf/plugin-signature` | 182 | 0 | 0 |
| `@embedpdf/plugin-stage` | 316 | 0 | 0 |
| `@embedpdf/plugin-stamp` | 69 | 0 | 0 |
| `@embedpdf/plugin-view-manager` | 6 | 0 | 0 |
| `@embedpdf/react` | 180 | 0 | 0 |
| `@embedpdf/svelte` | 204 | 0 | 0 |
| `@embedpdf/viewer` | 689 | 0 | 0 |
| `@embedpdf/viewer-angular` | 31 | 0 | 0 |
| `@embedpdf/viewer-react` | 29 | 0 | 0 |
| `@embedpdf/viewer-svelte` | 29 | 0 | 0 |
| `@embedpdf/viewer-vue` | 27 | 0 | 0 |
| `@embedpdf/vue` | 212 | 0 | 0 |
| `@embedpdf/web` | 490 | 0 | 0 |

## Running the rows again

`BASE=CU-C0 bash docs/research/upstream-catchup-2026-12-29/scripts/rows.sh <label> [row...]` runs all
rows or the named ones, prints the table, and lists the failures that CU-C0 doesn't have and those
that went away. It also lists each row and package that passes fewer tests or skips more, and a run
of all rows lists the rows only CU-C0 has. `rows.sh --compare <label>` does the same over logs that
exist, for a run made in parts. `--list` names the rows. A parallel worktree sets `T=/workspaces/target-<track>`.
The script compares failures by name and drops line numbers, so a type error that only moved isn't
reported as new. The cost: two identical errors in one file count as one.
