# CU-C0: setup

The catch-up starts from plugins `b4a7ff6d73`. Release train run 50393513902 succeeded on
`707d4d9c9c` and added its Apple pin `ecf2bd699a` and one docs commit.
`research/catchup-2026-12-18-plugins` starts at the plan tip `01b647558`.

Container `embed-pdf-catchup1218` runs arm64 on `embedpdf-dev:latest` (built from `7aa3e8928e`;
`python3 -I .devcontainer/check-pins.py` exits 0 at the starting tip). Its clone lives in volume
`embedpdf-catchup1218`; the crate registry and `~/.cache` volumes are shared. Upstream history
reaches `5c27704b47`, and `upstream-57832c36e4` pins the target. Kotlin (CU-C9) gets its own amd64
container, because the Android SDK and NDK exist only for x86_64 Linux.

Baseline, `cargo test -p <crate>` at the starting tip:

| Crate | Passed | Failed |
|---|---|---|
| `epdf-engine` | 2043 | 0 |
| `epdf-viewer-host` | 267 | 0 |
| `epdf-kernel` | 230 | 0 |

The host had 652 GiB free after the build.

## Retarget

The target moves to upstream `401af2f8db`, the head of upstream `main` on 2026-12-21. It descends
from the old target `57832c36e4`, and `upstream-401af2f8db` pins it. It pins runtime `2efde111cd`,
the head of `embedpdf/runtime` `embedpdf/main`; the starting tip pins the fork merge `97f36fbb2`.
The upstream runtime has no `main` branch, so the fetch names `embedpdf/main`.

The runtime fork is cloned into `/workspaces/runtime` (branch `embedpdf/main`, with
`origin/research/multi-platform-rust-core` at `97f36fbb2`), and upstream `2efde111cd` is fetched
into it for CU-C1R.

Signature baseline at the starting tip:

| Command | Passed | Failed | Ignored |
|---|---|---|---|
| `cargo test -p epdf-engine --test "signature_*"` | 60 | 0 | 0 |
| `cargo test -p epdf-signature-core` | 60 | 0 | 1 |
| `cargo test -p epdf-plugin-signature` | 39 | 0 | 0 |

The ignored test is `tests/no_harness_build.rs` in `epdf-signature-core`. The host had 646 GiB free.
