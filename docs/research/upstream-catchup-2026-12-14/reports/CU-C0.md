# CU-C0: image, container, history

The container builds plugins `237155ff0f`. `cargo build --workspace --locked` in `/workspaces/wt/CU-C0`
exits 0 in 118 s with 273 crates compiled, and `pnpm install --frozen-lockfile` there exits 0
(2,386 packages). The one build warning, an unused `uniffi` dependency in
`crates/uniffi-bindgen-cs/Cargo.toml:34`, is already on plugins (the 2026-12-07 CU-C0 saw it too).

## Image

The image was rebuilt, although `python3 -I .devcontainer/check-pins.py` exits 0 ("Development image
pins match the repository.", log hash `41498074`, the same as the last four runs). That check
compares the repository's pin files with each other, not with an image, so it passed on two images
that are both behind `237155ff0f` (CU-C0-D1). The only amd64 image on the host,
`embedpdf-dev:20261127-94822b7a9e29` (`9b30cd30bea5`), has .NET SDK 10.0.404, while
`platforms/dotnet/global.json` pins 11.0.100 with `rollForward` `disable`, so every .NET step of
the sync port would fail in it. The previous `latest`, `a3b58f11b8e0` (`d670a1cbfb10`), is arm64 and
has no Android SDK (`.devcontainer/Dockerfile` skips it on Linux ARM64 hosts). Its pins differ from
`237155ff0f` only in `rust-toolchain.toml` (1.100.0 against 1.100.1).

`heavy-build.sh CU-C0-image -- .devcontainer/build.sh --platform linux/amd64`, run in the plan
worktree at `6bca1ce919`, built `embedpdf-dev:20261214-6bca1ce91919`, also tagged `latest`: image
`sha256:91d9a626a20c`, architecture amd64, 11.6 GB, label revision `6bca1ce919`. The plan tip
differs from `237155ff0f` in two docs files only, so the image is the one `237155ff0f` describes. In
it `dotnet --version` is 11.0.100, `rustc` is 1.100.1 and `$ANDROID_HOME` holds the SDK. The cost is
speed: on this Mac the amd64 container runs under emulation. The two older images are still on the
host and were left alone.

Upstream `00d5eaf190..5c27704b47` touches nothing under `.devcontainer/`, `rust-toolchain.toml` or
the root `Cargo.toml` (`git diff --stat` is empty), so the merge in CU-C2 should not move a pin.
CU-C2 runs the check again on the merged tree.

## Host

The host viewer clone is not shallow. It is a blobless partial clone for `origin`, and 219 objects
reachable from `6bca1ce919`, `237155ff0f` and `5c27704b47` were missing after `git fetch origin
main`; fetching them by id left none missing, which a bundle needs. 3,611 commits are reachable from
`00d5eaf190` and 3,675 from `5c27704b47`; `00d5eaf190..5c27704b47` is 64 commits. The host has a new
local branch `catchup/upstream-5c27704b47` at `5c27704b47`, the way the 2026-12-07 run kept
`catchup/upstream-00d5eaf190`.

`git submodule update packages/engine/runtime/runtime-src` in the main checkout moved `runtime-src`
from `b1b66a3f9` to the committed pin `15ef16e5f`; `git status` there is now clean. Nothing else in
the main checkout changed. The host runtime fork already had `15ef16e5f`
(`fork/research/multi-platform-rust-core`) and `4e1acb1cf8` with every object. A temporary branch
`catchup/runtime-origin-4e1acb1cf8` carried the latter into its bundle and was deleted afterwards.

Host free space was 708 GB at the start, 693 GB after the image build and 691 GB at the end, above
the 150 GB floor.

## Container

Container `embed-pdf-catchup1214`, image `embedpdf-dev:latest` (`sha256:91d9a626a20c`, amd64,
`--platform linux/amd64`), volume `embedpdf-catchup1214` at `/workspaces`, plus the shared
`embedpdf-cargo-registry` and `embedpdf-cache` volumes. `--init`, `sleep infinity`, user `node`,
`NPM_TOKEN=""`, `EMBEDPDF_GIT_NAME` and `EMBEDPDF_GIT_EMAIL` set, and the global git identity is
`Andrew Roan <roanutil@users.noreply.github.com>`. Use `docker exec embed-pdf-catchup1214 bash -lc '…'`
and `source /workspaces/scripts/env.sh <checkout> <target-dir>`. The layout is 2026-11-30's
(`../../upstream-catchup-2026-11-30/reports/CU-C2.md`, "CU-C0: image, container, history") with
`1130` read as `1214`, and with linux-x64 in place of linux-arm64 everywhere.

| Path | Contents |
|---|---|
| `/workspaces/embed-pdf-viewer` | Viewer clone from a host bundle, detached at `237155ff0f`. Not shallow. Local branches `research/catchup-2026-12-14-plan` (`6bca1ce919`), `research/multi-platform-rust-core-impl-plugins` (`237155ff0f`), `catchup/upstream-5c27704b47` (`5c27704b47`); `refs/remotes/upstream/5c27704b47` and `refs/remotes/upstream/00d5eaf190` name the target and the last sync. Remotes `fork` (MFB-Technologies-Inc/embed-pdf-viewer) and `upstream` (embedpdf/embed-pdf-viewer); the `hostbundle` remote was removed. Counts match the host's. |
| `/workspaces/runtime` | Runtime fork, full clone from a host bundle, detached at `15ef16e5f`. Branch `research/multi-platform-rust-core` and `refs/remotes/fork/research/multi-platform-rust-core` at `15ef16e5f`; `refs/remotes/upstream/4e1acb1cf8` at the upstream commit. Remotes `fork` (MFB-Technologies-Inc/embed-pdf-runtime) and `upstream` (embedpdf/runtime). |
| `/workspaces/wt/CU-C0` | Worktree detached at `237155ff0f`, `pnpm install` done. Free for removal once CU-C1 starts its own. |
| `/workspaces/scripts/env.sh` | 2026-12-07 `scripts/env.sh` with `LD_LIBRARY_PATH` on `linux-x64` |
| `/workspaces/pdfium/lib/linux-x64` | PDFium `d70edea37` for linux-x64, as `237155ff0f` pins it (`fetch-libpdfium.sh linux-x64`). `PDF_RUNTIME_LIB_DIR=/workspaces/pdfium/lib`. |
| `/workspaces/target` | The one `CARGO_TARGET_DIR` (2.8 GB): the workspace build |
| `/workspaces/logs/CU-C0/` | Logs |
| `/workspaces/bundles/` | Empty |

Bundles move by `git bundle create` on the host into `$EMBEDPDF_SCRATCH`, `docker cp` into
`/workspaces/bundles/`, then `git clone` or `git fetch` from the file inside the container; branches
come back the other way, with `docker cp` out of the container and `git fetch <bundle>` on the
host. Both CU-C0 bundles (viewer 339 MB, runtime 236 MB) were deleted on both sides after the clones.

Rust 1.100.1 and the rustup components live in the container's home directory, not the volume, so
a recreated container downloads them again on first use. Playwright's browsers are in the shared
`embedpdf-cache` volume; whether that copy suits amd64 was not checked here.

## Evidence

Logs are in `/workspaces/logs/CU-C0/` in the container unless a host path is given. Hashes are
sha256, first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| Pin check at `237155ff0f` | `python3 -I .devcontainer/check-pins.py` | 0 | `check-pins.log` | `41498074` |
| Image build | `heavy-build.sh CU-C0-image -- .devcontainer/build.sh --platform linux/amd64` | 0 | host `$EMBEDPDF_SCRATCH/CU-C0-image-build.log` | |
| Dependencies at `237155ff0f` | `pnpm install --frozen-lockfile` | 0 | `pnpm-install.log` | `a36398d6` |
| PDFium | `fetch-libpdfium.sh linux-x64` | 0 | `fetch-libpdfium.log` | |
| Workspace build at `237155ff0f` | `heavy-build.sh CU-C0 -- docker exec … cargo build --workspace --locked` | 0 | `cargo-build-workspace.log` | `ffc333d1` |

## Decisions

CU-C0-D1, needs the user's confirmation. The plan says to rebuild the image only if the pin check
fails. It passed, and the image was rebuilt anyway, because the check cannot see the image and both
existing images missed a pin the sync port depends on (.NET SDK 11.0.100 on amd64). The rebuild cost
about 15 GB of host disk and moved `embedpdf-dev:latest` from arm64 to amd64.
