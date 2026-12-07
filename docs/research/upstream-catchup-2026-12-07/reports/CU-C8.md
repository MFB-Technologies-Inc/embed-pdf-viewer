# CU-C8: Swift on the Mac

`research/catchup-2026-12-07-swift`, cut from `research/catchup-2026-12-07-platforms` at
`53f862192`, gives Swift D-1's room options. All three Swift runs pass at head: 108
`EmbedPDFUITests`, 647 `EmbedPDFTests` and 183 `EmbedPDFModelsTests` on the iOS simulator, with 122,
647 and 183 on macOS arm64 and x86_64. At `30d1e2535` the same runs pass 643 `EmbedPDFTests`; the
other counts are equal. The difference is the four new tests, one of which is a route test that
skips without the routes, as the other three route tests do. The coverage check exits 0 at head and
base with byte-identical output. No Rust or Kotlin or .NET file changed, and no new Rust-only
divergence. Decisions are in [`../decisions/CU-C8.md`](../decisions/CU-C8.md).

## Commits

| Commit | Summary |
|---|---|
| `5246fed61` | `Signature.swift`: the four aliases document `contentsSizeBytes` and `maxCmsBytes`; `SignatureTests.swift` gains three tests, `roomOf` and `CountingSigner`; `SignatureTransportTests.swift` gains one route test |
| the docs commit | this report, `decisions/CU-C8.md`, the ledger, `scripts/cu-c8/` |

## Swift API

No method changed. `SignatureSignInput`, `SignaturePrepareInput`, `SignatureFinishOptions` and
`SignatureTimestampAuthority` are aliases of the UniFFI records
(`platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Signature.swift:201, :209, :235, :332`), so the
regenerated bindings give the first three `contentsSizeBytes: UInt32? = nil` and the fourth
`maxCmsBytes: UInt32? = nil`. `sign(_:with:)`, `prepareSignature(_:)` and `finish(_:with:)` take
those records, so the room reaches all three. The alias docs carry the ranges and defaults in
Kotlin's words (CU-C8-D1). `SignatureSigner` gets no `maxCmsBytes` (R10).

```swift
var input = SignatureSignInput(field: field, mark: mark)
input.contentsSizeBytes = 32768
try await signatures.sign(input)
try await signatures.prepareSignature(SignaturePrepareInput(field: field, contentsSizeBytes: 32768))
try await signatures.finish(SignatureFinishOptions(contentsSizeBytes: 32768))
SignatureTimestampAuthority(url: url, maxCmsBytes: 20000)
```

## Tests

| Test | What it proves |
|---|---|
| `SignatureTests.aRoomAskedForReachesTheFile` (`platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SignatureTests.swift:427`) | 32768 asked of `sign` and `finish` is the byte-range gap of the saved signature (`roomOf`, `SignatureTests.swift:506`, not `SignatureInfo.contentsSizeBytes`, per CU-C7-D3); 32768 asked of `prepareSignature` is the prepared `contentsSizeBytes` |
| `SignatureTests.aRoomOutOfRangeIsRefusedBeforeTheKeySigns` (`SignatureTests.swift:457`) | 128 is refused with "and 128 were asked for: pass \`contentsSizeBytes: 4096\`" and 5 MiB with "contentsSize must be an integer in [256, 4194304]"; nothing pending, nothing signed, `CountingSigner` (`SignatureTests.swift:513`) at 0 calls |
| `SignatureTests.anAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns` (`SignatureTests.swift:482`) | an authority with `maxCmsBytes` 5 MiB is `invalid-input` with "maxCmsBytes must be a whole number of bytes from 1 to 4194304", 0 signer calls |
| `SignatureTransportTests.anAuthoritysMaxCmsBytesSizesTheRoom` (`platforms/apple/EmbedPDF/Tests/EmbedPDFTests/SignatureTransportTests.swift:320`) | through upstream's `timestampRoute`: the room is 16384 with no `maxCmsBytes` and 24576 with 20000, and the timestamp validates |

RED, CU-C8-D2: the tests compiled against the engine the branch pins,
`apple-engine-d180c7cfc165e8bc`, which `30d1e2535` also pins.

```
xcodebuild build-for-testing -scheme EmbedPDF-Package -destination id=8D9A9044-5872-498A-80F7-D88D9C2C4BD3   # download mode
SignatureTests.swift:430:13: error: value of type 'SignatureSignInput' has no member 'contentsSizeBytes'
SignatureTests.swift:438:94: error: extra argument 'contentsSizeBytes' in call
SignatureTests.swift:445:113: error: extra argument 'contentsSizeBytes' in call
SignatureTests.swift:467:15: error: value of type 'SignatureSignInput' has no member 'contentsSizeBytes'
SignatureTests.swift:487:77: error: extra argument 'maxCmsBytes' in call
SignatureTransportTests.swift:324:98: error: extra argument 'maxCmsBytes' in call
** TEST BUILD FAILED **
```

The same log had one error of the test's own, an `await` inside `expectNoDifference`'s autoclosure
at `SignatureTransportTests.swift:331`, fixed before GREEN.

GREEN: the local framework, with the routes reached through `routes-bridge.py` (CU-C8-D3).

```
EMBEDPDF_PREBUILT_ENGINE=local TEST_RUNNER_EMBEDPDF_SIGNATURE_ROUTES=http://127.0.0.1:47801 \
  xcodebuild test ... -only-testing:EmbedPDFTests/BaseSuite/SignatureTests -only-testing:EmbedPDFTests/BaseSuite/SignatureTransportTests
✔ Test aRoomAskedForReachesTheFile() passed after 0.025 seconds.
✔ Test aRoomOutOfRangeIsRefusedBeforeTheKeySigns() passed after 0.007 seconds.
✔ Test anAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns() passed after 0.006 seconds.
✔ Test anAuthoritysMaxCmsBytesSizesTheRoom() passed after 0.068 seconds.
✔ Test run with 51 tests in 3 suites passed after 4.171 seconds.
** TEST SUCCEEDED **
```

The three route tests already on the branch ran and passed in the same run; the 2026-12-01 run did
not run them. The helper's `/log` afterwards showed 4 timestamp queries, each with an
8-octet nonce.

## Results, base against head

Base is `30d1e2535` in `.claude/worktrees/c8-1207-base` on the pinned engine; head is `5246fed61`
on the local framework. `scripts/cu-c8/swift-tests.sh`: iOS simulator `iPhone 17`
(`8D9A9044-5872-498A-80F7-D88D9C2C4BD3`) in place, macOS through a consumer staged by
`stage-mac-consumer.py`. Xcode 27.2 (27B52). Each Swift cell is `EmbedPDFUITests`,
`EmbedPDFTests`, `EmbedPDFModelsTests`, counted by `swift-counts.py`.

| Check | Base `30d1e2535` | Head `5246fed61` |
|---|---|---|
| `check-swift-api-coverage.py` | exit 0; 910 members, 762 mapped, 148 exclusions | exit 0, the same (log byte-identical) |
| iOS simulator | 108, 643, 183, all passed (second run, CU-C8-D4) | 108, 647, 183, all passed |
| macOS arm64 | 122, 643, 183, all passed | 122, 647, 183, all passed |
| macOS x86_64 | 122, 643, 183, all passed | 122, 647, 183, all passed |

The coverage check counts members, not record fields, so the two fields add no row. Base and head
skip the same tests on each destination except the new route test: `PointerLatencyTests`,
`StageReaderDragLagTests`, the route tests, and on macOS
`theRepositoryRootManifestExportsOnlyTheFacadeAndItsUI`. The first base iOS run failed
`importDownloadExportAndBothHomesUseOwnedBytes` on its 60-second limit
(`platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/AttachmentModelTests.swift:65`), the known flake;
the second passed (CU-C8-D4).

## Slices and framework

`scripts/cu-c8/slices.sh`, seeded from the `b1b66a3f9` fork tree under `perf-compare/.work/fork/`,
built runtime `15ef16e5f` with its `patches/embedpdf-runtime/apple/build.patch`. Every
`BUILD-METADATA.json` names `15ef16e5f0c4701eebf2f81f05feb11ed7c3ab46`. ios-sim-arm64 got past
`gn gen` too, which CU-C1 had left untested.

| Target | Build | `libembedpdf.a` sha256 |
|---|---|---|
| `ios-arm64` | 129 s (with the deps sync) | `8e137b1173c05b2df45d52e90845edd8c57212847ad97ac226970dd78b32ac50` |
| `ios-sim-arm64` | 45 s | `1543782d74f176de973cfc66faa44aa7f8284ff066e83ff2d41e2e40ba826697` |
| `darwin-static-arm64` | 44 s | `4a37236c9cbdd018b851c7aabe2ae5f9e92e85c64e4247db1e3d286c97dac204` |
| `darwin-static-x64` | 46 s | `2b7b31e8b662016434d928091c30f9dbda9380b2ad69288f0b4c1b2041b5704f` |

`slice-exports.sh` with `EXPECT=""` and Rust 1.100.0's `llvm-nm`, against the `b1b66a3f9` slices:
every archive exports 605 `EPDF` and 433 `FPDF` names, with no difference, as CU-C1 found for
ios-arm64. The tarballs and `SHA256SUMS` are in
`~/repos/embed-pdf-runtime-builds/c1207-15ef16e5f/apple/`. `build-xcframework.sh` (`LIB_ROOT` the
new staging root, `EMBEDPDF_NM` that `llvm-nm`, `CARGO_BUILD_JOBS=8`) took 13 min 40 s and printed
`native graph verified`. `package-engine-framework.sh` wrote `EmbedPDFBindings.xcframework.zip`,
120,940,427 bytes, SwiftPM checksum
`19eb884047098a4e917dcf055ee5a1fa2d46e397160ed1d4ee8611fa6045a88e`. `apple-engine-hash.sh` gives
`7892f8d1f9b5aa6e` at head and `202859fe4fb8dcb3` at base; both trees still pin
`apple-engine-d180c7cfc165e8bc`. `apple-crates.py` finds `APPLE_CRATES` complete: none missing,
none extra.

## Not run

The publish script and any release (D-3). `EmbedPDFBindingsSmokeTests`, which exists only in
`EMBEDPDF_LOCAL_ENGINE=1` mode. A Swift mutation run (CU-C8-D2). The route tests on macOS and at
base. No Rust row: no Rust file changed since CU-C7's `16809ecc6` rows.

## Evidence

Mac logs are in `tmp/cu1207/logs/CU-C8/` of `.claude/worktrees/c8-1207-swift` (untracked). sha256,
first 8 hex digits.

| Check | Log | sha256 |
|---|---|---|
| slices | `slices.log` | `c2d68069` |
| slice exports | `slice-exports.log` | `415c4e34` |
| RED | `red/build-for-testing-download.log` | `789d3c2c` |
| framework | `build-xcframework.log`, `package.log` | `2031f4cb`, `565b0337` |
| coverage | `coverage-base-30d1e2535.log`, `coverage-head.log` | `c24f7933`, `c24f7933` |
| `APPLE_CRATES` | `apple-crates.log` | `fa581261` |
| GREEN | `green/ios-signature.log` | `2e74be4b` |
| Swift base | `base/{ios,macos-arm64,macos-x86_64}.log`, `base2/ios.log` | `65cf6889`, `60d2c32b`, `80d7c169`, `6c5a52f4` |
| Swift head | `head/{ios,macos-arm64,macos-x86_64}.log` | `c6419377`, `12df174e`, `9589d00e` |

Scripts: [`../scripts/cu-c8/`](../scripts/cu-c8/). `swift-tests.sh`, `fixtures.sh`,
`stage-mac-consumer.py`, `swift-counts.py`, `coverage-counts.py`, `apple-crates.py` and
`slice-exports.sh` are copies of the 2026-12-01 CU-C8 scripts; `slices.sh` reads its two paths from
`$HOME`; `routes-bridge.py` is new.

## Release-note lines

Swift: `SignatureSignInput`, `SignaturePrepareInput` and `SignatureFinishOptions` take
`contentsSizeBytes: UInt32?`, the bytes to reserve for the signature (256 to 4 MiB).
`SignatureTimestampAuthority` takes `maxCmsBytes: UInt32?`, the largest token the authority
returns, which sizes the room when `contentsSizeBytes` is not given. A room out of range is refused
before your `SignatureSigner` is called. Both default to `nil`, so existing calls are unchanged.

## Left for CU-C9 and CU-C10

CU-C9 pins the Apple engine: `7892f8d1f9b5aa6e` at head, or whatever the tree hashes to after
CU-C9's own changes, built from the slice tarballs above. A rerun of the head column needs
`build-xcframework.sh` again, about 14 minutes; `platforms/apple/.build`, both xcframeworks and the
worktree's `target` were deleted after the runs.

For CU-C10: host worktrees `.claude/worktrees/c8-1207-swift` (its branch is the deliverable) and
`.claude/worktrees/c8-1207-base`, the fork tree
`perf-compare/.work/fork/15ef16e5f0c4701eebf2f81f05feb11ed7c3ab46/`, the fixtures `fixtures.sh`
copied into both worktrees (untracked), the derived data under the session scratchpad, and the
slice tarballs once CU-C9 is done. `SignatureTransportTests.swift:2` already had `@testable import
EmbedPDF` at `30d1e2535`, against the `@_spi` rule; this job did not change it.
