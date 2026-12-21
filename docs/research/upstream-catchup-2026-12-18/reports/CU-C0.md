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
