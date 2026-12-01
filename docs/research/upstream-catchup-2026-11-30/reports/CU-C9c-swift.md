# CU-C9c-swift: the Swift final checks on the final tip's engine

The Swift rows hold on the engine built from the final tip. `3bef8cf81`, with an Apple engine of
hash `94e28771f5a881c0`, passes 634 `EmbedPDFTests`, 147 `EmbedPDFModelsTests` and every
`EmbedPDFUITests` on the iOS simulator, macOS arm64 and macOS x86_64, the same counts CU-C9 had on
`ea2965b0e5754566`. Nothing failed and nothing was rerun. The coverage check fails on the same 7
members as at base, and its log is byte-identical to CU-C9's. CU-C9b's four Rust fixes
([`CU-C9b.md`](CU-C9b.md)) move no Swift result.

## Engine

`build-xcframework.sh` ran at `3bef8cf81` with `LIB_ROOT` at the staging root CU-C9 left in
`perf-compare/.work/fork/571ae44f46df1e02b06d0c2823e5370d4bd47521/runtime-src/out/embedpdf-runtime-staging`,
`EMBEDPDF_NM` Rust 1.100.0's `llvm-nm` and `CARGO_BUILD_JOBS=8`. No slice was rebuilt: the four
`libembedpdf.a` archives hash as CU-C9's table lists them. The build took 863 s and printed
`native graph verified`. `package-engine-framework.sh` wrote `EmbedPDFBindings.xcframework.zip`,
118,365,705 bytes, SwiftPM checksum
`de61111d3ba69deb9bf88318db845c20ae477a790ff65a612e816cc5cb73ba99` (`swift package
compute-checksum` agrees). `apple-engine-hash.sh` gives `94e28771f5a881c0` before and after the
build, the hash CU-C9b's table gives for `5783cbc9a`. Neither `Package.swift` was touched; the tests
read the local framework through `EMBEDPDF_PREBUILT_ENGINE=local`.

## Results

`scripts/cu-c9/swift-tests.sh . <logs> local`, unchanged, on simulator `iPhone 17`
(`8D9A9044-5872-498A-80F7-D88D9C2C4BD3`, iOS 27.2) and macOS through the staged consumer, Xcode
27.2. Each cell is `EmbedPDFTests`, `EmbedPDFModelsTests`, `EmbedPDFUITests`.
`scripts/cu-c9c-swift/rows.py` prints the table from the three log directories.

| Destination | Base `4fd07c5f4` | CU-C9 `a47b03f3f` | Now `3bef8cf81` |
|---|---|---|---|
| iOS simulator | 628, 147, 82 of 82 | 634, 147, 82 of 82 | 634, 147, 82 of 82 |
| macOS arm64 | 628, 147, 81 of 81 | 634, 147, 81 of 81 | 634, 147, 81 of 81 |
| macOS x86_64 | 628, 147, 81 of 81 | 634, 147, 81 of 81 | 634, 147, 81 of 81 |

`check-swift-api-coverage.py` exits 1 with the same 7 unaccounted members as base (`resolve_command_text`,
`page_list_calls`, `load_starts`, `wheel_by`, `scene_key_builds`, `page_state_reads`,
`settings_revision`); the manifest has 896 members, 756 ported, 140 exclusions, 0 pending. The skips
are CU-C9's on every destination: the pointer-latency and drag-lag tests, the three signature route
tests, and on macOS `theRepositoryRootManifestExportsOnlyTheFacadeAndItsUI`. The
`AttachmentModelTests.swift:65` flake did not appear; `importDownloadExportAndBothHomesUseOwnedBytes`
passed on all three.

## Evidence

Logs are in `tmp/cu1130/logs/CU-C9c-swift/` of the worktree `.claude/worktrees/c9-swift`. sha256,
first 8 hex digits.

| Check | Command | Exit | Log | sha256 |
|---|---|---|---|---|
| framework | `heavy-build.sh CU-C9c-swift -- env LIB_ROOT=… EMBEDPDF_NM=… CARGO_BUILD_JOBS=8 bash platforms/apple/build-xcframework.sh` | 0 | `build-xcframework.log` | `416320bb` |
| package | `package-engine-framework.sh`; `swift package compute-checksum` | 0, 0 | `package.log`, `checksum.txt` | `4cf652e3`, `f9dc3834` |
| engine hash | `apple-engine-hash.sh`, before and after the build | 0, 0 | `apple-engine-hash.log`, `apple-engine-hash-after.log` | `f83f2258`, `f83f2258` |
| coverage | `check-swift-api-coverage.py`; `coverage-counts.py` | 1, 0 | `coverage.log`, `coverage-counts.txt` | `8f2de6f8` (CU-C9's base and head: `8f2de6f8`), `d4a2f358` |
| Swift | `heavy-build.sh CU-C9c-swift -- bash scripts/cu-c9/swift-tests.sh . <logs>/run local` | 0, 0, 0 | `run/{ios,macos-arm64,macos-x86_64}.log` | `57426643`, `c9b47414`, `2c46c6a8` |
| table | `rows.py` over CU-C9's `base` and `head` and this `run` | 0 | `rows.md` | `f509d3ea` |

## Cleanup

Deleted after the runs: `platforms/apple/.build`, both `xcframework` directories, the worktree's
`target` and the `scripts/__pycache__` the coverage check left. Kept: the worktree and its branch,
the fork tree and its staging slices, and the logs.
