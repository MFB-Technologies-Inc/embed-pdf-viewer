# How agents work in this repository

These are the maintainer's standing rules for any coding agent working on the
`research/multi-platform-rust-core-impl-plugins` branch and the plans under
`docs/superpowers/plans/`. They hold for every tool and every model. A plan's own Global
Constraints add to them; where a plan and this page disagree, stop and ask.

## Where work runs

Run everything you can in the dev container described in
[`.devcontainer/README.md`](../../.devcontainer/README.md). Use the macOS host only for what
can't run there: Xcode, `swift test`, `xcodebuild`, iOS simulators and macOS builds.

| Work | Where |
|---|---|
| `node`, `npm`, `npx`, `pnpm`, `yarn`, `corepack`, and any script or hook that calls them | Dev container only. Never on the host, not even once. |
| Rust (`cargo test`, `cargo clippy`, `cargo fmt`) | Dev container |
| Kotlin and Gradle (`platforms/android`) | Dev container built for **linux/amd64** |
| .NET | Dev container |
| Swift, Xcode, simulators, Apple engine publishing | Host |
| Python helper scripts under `scripts/` and `platforms/*/check-*.py` | Host is fine; run with `python3 -I` |

The Android SDK and NDK exist only in the amd64 image, because Google ships no Linux ARM64
host binaries. On Apple Silicon the default build is arm64 and has no SDK. Use an amd64
image (`docker image inspect -f '{{.Architecture}}' <image>` shows which one you have).

The standard container keeps its own clone in a Docker volume and does not see the host
checkout. Move commits between host and container without pushing: `git bundle create` on
one side, `docker cp`, then `git fetch` from the bundle on the other. A job may instead
bind-mount the repository at its host path, which lets worktree git work in both places.
Either way, say which one the job uses in its notes.

Container commits use the same git name and email as the host (`docker run -e
EMBEDPDF_GIT_NAME=... -e EMBEDPDF_GIT_EMAIL=...`, as the README shows).

## Disk

These builds fill a disk fast. Keep one shared `CARGO_TARGET_DIR` per container. Delete
probe crates, coverage targets, one-off wasm payloads and git bundles as soon as they've
served their purpose. Check host free space before a heavy build and stop below 150 GB free.
When a job closes, remove its container and its build volumes, after checking with
`docker inspect` that no other job mounts them.

## Git

- Branch from `research/multi-platform-rust-core-impl-plugins`. Never commit to, merge into
  or sync `research/multi-platform-rust-core-impl`: it's frozen.
- One worktree and one branch per plan. Never run `git worktree prune` or `git worktree
  repair`: other containers' worktrees look missing from yours, and a prune drops them.
  Remove only your own worktree, by exact path.
- Never use `git stash`. The stash list is shared by every worktree, and two agents once
  swapped each other's work through it. Use a WIP commit.
- Commit by explicit path. Never `git add -A`, `git add .` or `git commit -a`.
- Don't push, merge, fast-forward or open a pull request without the maintainer's approval
  for that action. Pushes go to the remote for `MFB-Technologies-Inc/embed-pdf-viewer`,
  never to `embedpdf/embed-pdf-viewer` (upstream).
- Never rewrite or force-push pushed history.

## Commits, pull requests and release notes

- No AI attribution anywhere: no `Co-Authored-By` trailer for an agent, no "Generated
  with" footer, no session link.
- This repository is public. Don't name other projects, downstream applications, people,
  chat messages or external ticket ids in code, comments, docs, test names, commit
  messages, branch names or pull request text. Describe a consumer's need as the
  library's own contract ("a downstream application").
- One changeset per directly affected package, per
  [`.agents/skills/embedpdf-changesets/SKILL.md`](../../.agents/skills/embedpdf-changesets/SKILL.md).
  `platforms/apple` and `platforms/android` have no `package.json`; their changes go in
  the next release notes under `docs/releases/` instead.

## Code

- The TypeScript under `packages/**` is the upstream reference. Don't change its behavior.
  `packages/core-wasm` is this port's own bridge and may change. If a fix would need a
  reference TypeScript change, skip it, say why, and let the maintainer decide.
- Format Rust with `cargo fmt -p <crate>`, never `rustfmt` on a file. Revert any
  reformatting of lines your change didn't touch.
- Swift tests never use `@testable import`. Make test-only API `@_spi(Testing) public` and
  import it with `@_spi(Testing) import`.
- Write the failing test first, run it, see it fail for the stated reason, then fix.
- When you find a performance risk or an optimization you don't make, leave an inline
  comment at that line: the cost, when it bites, and the possible fix.
- Upstream CI for the Rust crates is turned off on the fork. Run Rust tests locally in
  the container before calling a Rust change safe.

## Tests that need setup

- `epdf-web` wasm tests:
  `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown`.
  The lib target reports "no tests to run!" and exits non-zero on every branch; only the
  integration test binaries count.
- `packages/core-wasm` suites need the wasm payload. Rebuild it after Rust changes with
  `pnpm --filter @embedpdf/core-wasm build:wasm`, in the container.
- Android: run `PROFILE=dev bash platforms/android/build-aar.sh` once per checkout (the
  generated bindings are gitignored), then `build-aar.sh test` for the full gate.
- Swift: run `bash platforms/apple/build-xcframework.sh` once per checkout before
  `swift test`, which creates the gitignored test fixtures.

## Writing

Line numbers always carry their file path (`FormLayer.kt:199`, never "line 199"). Prose
for people to read (docs, READMEs, PR descriptions, release notes, issue comments) uses no
em dashes, gives exact versions, paths and PR numbers, and names the cost of what it
recommends.

## Executing a plan

Plans in `docs/superpowers/plans/` are written for an agent that has not seen the code.
Each opens with Global Constraints and a Review Focus list; both apply to every task. A
plan may name `superpowers:` skills; an agent without them works the tasks in order, one
commit per task, ticks each `- [ ]` step as it passes, and stops to ask when a step's
expected output doesn't match. Decisions recorded in a plan are the maintainer's: don't
reopen them. File and line references were checked when the plan was written. Recheck
them before editing, especially in a plan that runs after another plan changed the same
files.
