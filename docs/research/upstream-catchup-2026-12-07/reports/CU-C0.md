# CU-C0: image, container, history

No image rebuild. `embedpdf-dev:latest` is `a3b58f11b8e0` (`embedpdf-dev:20261127-d670a1cbfb10`, arm64,
the image the 2026-12-01 run used), and `python3 .devcontainer/check-pins.py` exits 0 at `30d1e2535`
("Development image pins match the repository.", log hash `41498074`, the same as the last three
runs). Upstream `7b7201308..00d5eaf190` touches nothing under `.devcontainer/`, `rust-toolchain.toml`
or the root `Cargo.toml` (`git diff --stat` is empty), so the merge in CU-C2 should not move a pin.
CU-C2 runs the check again on the merged tree.

The container builds the plan tip. `cargo build --workspace --locked` in `/workspaces/wt/CU-C2`
(`295b2efb1`, which differs from `30d1e2535` only in two docs files) exits 0 in 36 s, 262 crates
compiled, against the PDFium that `30d1e2535` pins (linux-arm64 `42f70f654`, in
`/workspaces/pdfium/prev`). Its one warning, an unused `uniffi` dependency in
`epdf-uniffi-bindgen-cs`'s manifest, is already on plugins.

## Host

The host viewer clone was shallow (one entry in `.git/shallow`, `a69307fc8`), so only 3,564 commits
were reachable from `7b7201308`. `git fetch --deepen=500 origin main` made it whole:
`git rev-parse --is-shallow-repository` is `false`, 3,586 commits are reachable from `7b7201308`
(the 2026-12-01 run's count) and 3,611 from `00d5eaf190`. The range `7b7201308..00d5eaf190` is 25
commits, 9 first-parent and 16 non-merge, as the plan says. The host has a new local branch
`catchup/upstream-00d5eaf190` at `00d5eaf190` for CU-C2's `sync-upstream.sh --from`.

`git submodule update packages/engine/runtime/runtime-src` moved the host checkout's `runtime-src`
from `571ae44f4` to the committed pin `b1b66a3f9`. Host free space was 660 GB at the start and
653 GB at the end of CU-C1.

## Container

Container `embed-pdf-catchup1207`, image `embedpdf-dev:latest` (`a3b58f11b8e0`), volume
`embedpdf-catchup1207` at `/workspaces`, `--init`, `sleep infinity`, user `node`, `NPM_TOKEN=""`,
`EMBEDPDF_GIT_NAME` and `EMBEDPDF_GIT_EMAIL` set. The container git identity
(`roanutil@users.noreply.github.com`) is set globally. The layout is 2026-11-30's
(`../../upstream-catchup-2026-11-30/reports/CU-C2.md`, "CU-C0: image, container, history") with
`1130` read as `1207`; [`CU-C1.md`](CU-C1.md#container) lists what is in it now.

The viewer clone `/workspaces/embed-pdf-viewer` comes from a 317 MB bundle of the host's
`catchup/upstream-00d5eaf190`, `research/catchup-2026-12-07-plan` and
`research/multi-platform-rust-core-impl-plugins` (`00d5eaf190`, `295b2efb1`, `30d1e2535`), all three
kept as local branches. The `hostbundle` remote was removed and the bundle deleted; `fork` and
`upstream` point at GitHub, and `refs/remotes/upstream/00d5eaf190` names the target. The clone is not
shallow, `7b7201308` is an ancestor of `00d5eaf190`, and the counts match the host's.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Pin check at `30d1e2535` | `python3 .devcontainer/check-pins.py` | 0 | `/workspaces/logs/CU-C0/check-pins.log` | `41498074` |
| Workspace build at `295b2efb1` | `cargo build --workspace --locked`, `PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/prev` | 0 | `/workspaces/logs/CU-C0/cargo-build-workspace.log` | `2ab185bc` |
