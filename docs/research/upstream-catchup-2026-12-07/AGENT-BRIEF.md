# Agent brief, upstream catch-up 2026-12-07

Every agent on this run reads this file first, then the plan,
`docs/superpowers/plans/2026-12-07-upstream-catchup.md` (on branch
`research/catchup-2026-12-07-plan`). The plan's decisions D-1 to D-3 are ruled; don't reopen them.

## Where things are

- Host paths come from environment variables, which every agent sets before it starts: the host
  viewer repo is `$EMBEDPDF_VIEWER_REPO`, the host runtime fork `$EMBEDPDF_RUNTIME_REPO` (remotes
  `fork`, `origin` = embedpdf/runtime), and the host scratch directory that holds `heavy-build.sh`
  is `$EMBEDPDF_SCRATCH`; the session usage file is `$EMBEDPDF_USAGE_FILE`. Scripts that need one
  stop with a message naming it when it is unset.
- Plan branch tip (base for the catch-up branch): `research/catchup-2026-12-07-plan`, a few doc
  commits on top of plugins `30d1e2535`. `research/catchup-2026-12-07-plugins` starts from it.
- Dev container `embed-pdf-catchup1207`, volume `embedpdf-catchup1207` at `/workspaces`, image
  `embedpdf-dev:latest` (or a rebuild if CU-C0 needs one). Same layout as the 2026-11-30 run
  (`docs/research/upstream-catchup-2026-11-30/reports/CU-C2.md`, "Container layout"), with every
  `1130` read as `1207`. One worktree per job under `/workspaces/wt/<job>`.
- Records: `docs/research/upstream-catchup-2026-12-07/` on the catch-up branch: `reports/CU-C<n>.md`,
  `decisions.md` (ledger, one line per decision, newest divergences first) and `decisions/CU-C<n>.md`,
  `results/`, `scripts/`. Reuse `docs/research/upstream-catchup-2026-12-01/scripts/` (and the 11-30 ones)
  where they fit; copy, don't edit, the old ones.
- Previous runs' reports show what each job's rows and commands looked like. Read the 2026-12-01
  report for the matching job (`docs/research/upstream-catchup-2026-12-01/reports/CU-C<n>.md`)
  before starting; its `scripts/` are the ones to copy. This run's CU-C4 is signing (12-01's CU-C5
  is the closest), CU-C5 is the kernel close work, CU-C6 to CU-C8 match 12-01's.

## Decisions

Ruled by the user on 2026-12-07; don't reopen them. D-1: `contentsSizeBytes` (sign, finish,
prepare) and `maxCmsBytes` (CMS signer service) in all four wrappers: browser, Swift, Kotlin,
.NET. D-2: parity with upstream #1204 in the browser Rust viewer, proved by a `core-wasm` test;
native viewers need nothing. D-3: no push, merge or release without the user's go-ahead.

## Rules

1. Node, TypeScript, Rust, Kotlin (non-emulator) and .NET work runs in the container
   (`docker exec embed-pdf-catchup1207 bash -c '...'`). Nothing Node (`node`, `npm`, `npx`, `pnpm`,
   `corepack`, or scripts that call them) ever runs on the Mac. Swift, Xcode and the Android
   emulator run on the Mac; cargo on the Mac only for Apple targets.
2. Every heavy build or test suite goes through `$EMBEDPDF_SCRATCH/heavy-build.sh <JOB> -- <command>` on the host
   (it wraps `docker exec` too). Exit 75 means under 150 GB free: wait 10 minutes and retry. It holds one lock, so heavy steps run one at a time.
3. Clean as you go: one `CARGO_TARGET_DIR` per container, delete probes, coverage builds, one-off
   payloads and bundles once used. Stop builds when the host has under 150 GB free.
4. Git: commit by explicit path, never `-A` or `-a`. Never `git stash`, `git worktree prune` or
   `git worktree repair`; remove only your own worktree by exact path. Container git identity is
   `roanutil@users.noreply.github.com`. No Claude attribution anywhere: no
   Co-Authored-By trailer, no session URL, no "Generated with" footer.
5. No push to any remote, no merge or fast-forward into `research/multi-platform-rust-core-impl-plugins`,
   and never touch `research/multi-platform-rust-core-impl` (frozen). Branches come from the
   container to the host as git bundles.
6. `packages/**` keeps upstream's TypeScript behaviour. The only allowed TS differences are the ones
   already on plugins (see `crates/plugin-conformance/divergences.json` and
   `docs/research/divergence-ledger-audit.md`). `packages/core-wasm` is port code and may change.
   A fix that needs any other TS change is skipped with the reason and reported as a question.
7. Rust matches the TS reference. A new Rust-only divergence is allowed only if it is unavoidable,
   and then it is listed first in `decisions.md` and in your final report as needing the user.
8. Nothing in the repo names other projects, companies or people (a GitHub URL that needs an
   organization name is the one exception), and nothing cites an external ticket id.
9. Prose you write (reports, decisions, release notes) follows the house voice: no em dashes, exact
   commits and paths, prose over bullets, name the cost of a recommendation.
10. Usage limits: between steps, read the usage file `$EMBEDPDF_USAGE_FILE`
    (`rate_limits.five_hour.used_percentage`, `rate_limits.seven_day.used_percentage`). At 90 or
    more on either, stop: commit what is done (WIP commit if needed), write where you stopped into
    your report, and end with `PAUSED: <job> <what is left>`.
11. Use scripts for every number in a report, never mental arithmetic.

## What to return

End with a short report: commits made (branch, hash, one line each), what passes and fails with
counts, decisions taken and any that need the user, and the exact state for the next job (branch
tip, container paths, bundles). Start the last line with `DONE:`, `PAUSED:` or `BLOCKED:`.
