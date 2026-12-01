# CU-C0: image, container, history

No image rebuild. `embedpdf-dev:latest` is `a3b58f11b8e0` (`embedpdf-dev:20261127-d670a1cbfb10`, the
image 2026-11-30 used), and `python3 .devcontainer/check-pins.py` exits 0 at `8981b9b5d`
("Development image pins match the repository.", log hash `41498074`, the same as the 2026-11-30
run). Upstream `2011f746d..7b7201308` touches nothing under `.devcontainer/`, `rust-toolchain.toml`
or the root `Cargo.toml`, so the merge in CU-C2 should not move a pin. CU-C2 runs the check again on
the merged tree.

Container `embed-pdf-catchup1201`, image `embedpdf-dev:latest` (`a3b58f11b8e0`), volume
`embedpdf-catchup1201` at `/workspaces`, `--init`, `sleep infinity`, user `node`, `NPM_TOKEN=""`.
Git identity `Andrew Roan <roanutil@users.noreply.github.com>` is set globally. The layout is
2026-11-30's (`../../upstream-catchup-2026-11-30/reports/CU-C2.md`, "CU-C0: image, container,
history") with `1130` read as `1201`; what CU-C1 put in it is listed in [`CU-C1.md`](CU-C1.md#container).

The viewer clone `/workspaces/embed-pdf-viewer` comes from a 321 MB bundle of the host's
`catchup/upstream-7b7201308`, `research/catchup-2026-12-01-plan` and
`research/multi-platform-rust-core-impl-plugins`, all three kept as local branches (`7b7201308`,
`d3a161233`, `8981b9b5d`). The `hostbundle` remote was removed with the bundle; `fork` and `upstream`
point at GitHub, and `refs/remotes/upstream/7b7201308` names the target. The clone is not shallow,
`2011f746d` is an ancestor of `7b7201308`, 3,586 commits are reachable from `7b7201308`, and the range
`2011f746d..7b7201308` is 38 commits, as the plan says.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Pin check at `8981b9b5d` | `python3 .devcontainer/check-pins.py` | 0 | `/workspaces/logs/CU-C0/check-pins.log` | `41498074` |
