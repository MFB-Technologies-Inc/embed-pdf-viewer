# CU-C7: browser, Kotlin and .NET wrappers

D-1 is through the native wrappers. Kotlin and .NET take `contentsSizeBytes` on sign, prepare and
finish, and `maxCmsBytes` on the timestamp authority, through the UniFFI records in
`crates/plugins/signature/src/ffi/`. A 32768-byte room reaches the signed file. A room of 128 or
5 MiB is refused with upstream's text before the app's signer is called, and an authority's
`maxCmsBytes` grows the room a signing reserves (16384 without it, 24576 at 20000). The browser
needed no source change; two new tests hold its `maxCmsBytes` path. Every row the brief names
passes or has its cause listed, and none is worse than the base `30d1e2535`. win-x64 was not run.
No Rust-only divergence was added. Decisions are in [`../decisions/CU-C7.md`](../decisions/CU-C7.md).

## Commits

All on `research/catchup-2026-12-07-platforms`, cut at `7b10cc2ef` and made in container worktree
`/workspaces/wt/CU-C7` with the container git identity.

| Commit | Summary |
|---|---|
| `149bda2f0` | `feat(signature): contentsSizeBytes on the native sign, prepare and finish records, maxCmsBytes on the timestamp authority (D-1)` |
| `3ec5555de` | `feat(android): contentsSizeBytes and maxCmsBytes on the signature records, with tests (D-1)` |
| `835e0185a` | `feat(dotnet): ContentsSizeBytes on the signature inputs and finish options, MaxCmsBytes on the timestamp authority (D-1)` |
| `16809ecc6` | `test(core-wasm): httpTimestampAuthority maxCmsBytes sizes the room and is range-checked before the key signs (D-1)` |
| the commit that adds this file | CU-C7 report, decisions and scripts |

## Test first, per wrapper

Logs are in the container's `/workspaces/logs/CU-C7/`.

Rust. `crates/plugins/signature/tests/ffi.rs` gained `the_records_room_reaches_the_engines_prepare`
and `an_authoritys_max_cms_bytes_sizes_the_room_sign_prepares`; `crates/epdf-viewer-host/tests/viewer_host.rs`
gained `a_room_asked_for_reaches_the_file_over_pdfium`,
`a_room_out_of_range_is_refused_before_the_key_signs_over_pdfium` and
`an_authoritys_max_cms_bytes_out_of_range_is_refused_before_the_key_signs`. RED was 3 compile
errors in `ffi.rs` and 5 in `viewer_host.rs` (`tdd-red/`); GREEN was 24 passed in `ffi` and the
viewer-host suite passed (`tdd-green/`).

Kotlin. `SignatureTest.kt` gained `aRoomAskedForReachesTheFile`,
`aRoomOutOfRangeIsRefusedBeforeTheKeySigns` and
`anAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns`, and `SignatureRoutesTest.kt` gained
`anAuthoritysMaxCmsBytesSizesTheRoom` against upstream's `platforms/android/tests/signature-routes.mjs`.
RED is by mutation (CU-C7-D4): 4 failures (`kotlin-tdd-red/`): 8192 where 32768 was asked, 128 not
refused, the authority asked instead of `invalid-input`, and 16384 where 24576 was expected. GREEN
is `SignatureTest` 41 and `SignatureRoutesTest` 4, 0 failures (`kotlin-tdd-green/`).

.NET. `SignatureTests.cs` gained `ARoomAskedForReachesTheFile`, the theory
`ARoomOutOfRangeIsRefusedBeforeTheKeySigns` (128 and 5 MiB),
`AnAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns` and
`ANegativeRoomThrowsBeforeAnythingIsSent`, and `SignatureTransportTests.cs` gained
`AnAuthoritysMaxCmsBytesSizesTheRoom`. RED was CS0117 on every new property (`dotnet-tdd-red/`).
`PublicAPI.Unshipped.txt` gained the 8 accessor lines (`api1/`). GREEN is 45 of 45 on `net10.0`
and on `net11.0`, route tests included (`dotnet-tdd-green2/`).

Browser. `packages/core-wasm/test/signature-transport.test.ts` gained two tests: an
`httpTimestampAuthority`'s `maxCmsBytes` sizes the room `sign()` reserves (16384 without it, 24576
at 20000), and 5 MiB is refused before the key signs (the counting key signs 0 times). They pass
at once (62 of 62 in the file, `browser-green/`), since CU-C6 added the readers. Making
`authority_options_from_json` drop `maxCmsBytes` (`crates/plugins/signature/src/transport.rs:154`)
fails both (`browser-mutation/`); the line was restored.

Every out-of-range test asserts the app's signer was called 0 times. The refusal texts are
upstream's: "contentsSize must be an integer in [256, 4194304]" from the engine's prepare, "and 128
were asked for: pass `contentsSizeBytes: 4096`" from the raw key's measure, and "maxCmsBytes must
be a whole number of bytes from 1 to 4194304" as `invalid-input`.

## Rows, head against the base

Head is `16809ecc6`, base is `30d1e2535` in `/workspaces/wt/base`. Kotlin and linux-x64 ran in
`cu-c7-x64-1207`; the Mac rows ran from host worktrees (CU-C7-D9).

| Row | Base `30d1e2535` | Head `16809ecc6` |
|---|---|---|
| `cargo test --workspace` | 3,838 passed, 2 ignored (CU-C6 fix round) | 3,843 passed, 0 failed, 2 ignored |
| `cargo fmt --check`, clippy `-D warnings` on the touched crates | 0, 0 | 0, 0 |
| clippy, workspace | the unused `uniffi` in `epdf-uniffi-bindgen-cs` | the same, nothing else |
| `core-wasm` vitest | 224 (CU-C6) | 226 of 226, 19 files |
| `core-wasm` `test:gc`, typecheck | 16 of 16, 0 | 16 of 16, 0 |
| `epdf-web` tests | 81 in 14 binaries (CU-C6) | 81 passed, 0 failed, 14 binaries |
| Kotlin coverage, its unittest | 910 (762 ported, 148 exclusions), OK | the same |
| Kotlin `test-command-context.sh` | 1 of 1 | 1 of 1 |
| Kotlin JVM | 1,072, 0 failures, 1 skipped | 1,076, 0 failures, 1 skipped |
| `apiCheck` (and `apiDump` at the head) | 0 | 0, `embedpdf.api` unchanged |
| AAR build | 0, 45,464,245 bytes | 0, 45,611,063 bytes |
| 16 KB checks, both ABIs | `LOAD` 0x4000 for both `.so`, test APK aligned | the same |
| Android emulator smoke, Pixel_4 | 19 of 20; the one failure is `DeviceKeyStoreTest`'s lock screen (CU-C7-D11) | 19 of 20; the one failure is `DeviceKeyStoreTest`'s lock screen (CU-C7-D11) |
| `EmbedPDF.Tests`, linux-arm64 and linux-x64 | 36 of 36 per framework | the same |
| `EmbedPDF.Viewer.Tests`, both Linux RIDs | 1,181 passed, 4 skipped of 1,185 per framework | 1,186 passed, 5 skipped of 1,191 per framework |
| `EmbedPDF.Models.Tests`, both Linux RIDs | 163 passed, 1 skipped per framework | the same |
| parity self-test | 16 on each RID | 16 on each RID |
| C# API coverage | 910 (762 ported, 148 exclusions) on each RID | the same |
| packaging unittest | arm64 OK, x64 OK (4 skipped) | the same |
| `pack.sh`, linux-arm64, linux-x64, osx-arm64, osx-x64 | 0 on each | 0 on each |
| `validate.sh`, linux-arm64 and linux-x64 | PASS, PASS | PASS, PASS |
| `validate.sh`, osx-arm64 and osx-x64 | PASS, PASS | PASS, PASS |
| `check-dotnet-engine.sh` | container 69 (no `GH_TOKEN`); Mac 1, `3e66b9c4c028cb44` unpublished | container 69; Mac 1, `aa35c8b25147987a` unpublished |
| win-x64 | not run | not run |

The head's `test-command-context.sh` summary also lists `embedpdf: tests=45`; those are the TDD
run's result files left in the build directory, not tests the context row ran. The five extra
skipped .NET viewer tests at the head and four at the base are the route tests, skipped because the
full rows leave `EMBEDPDF_SIGNATURE_ROUTES` unset (CU-C7-D5). Both Linux validations first failed
on the missing `EPDF_IMAGE_ID` and were rerun with it (CU-C7-D6). The linux-x64 parity and C#
coverage rows first failed at head and base on arm64 apphosts in the shared worktree and were rerun
on a clean build (CU-C7-D10). The emulator ran on device build `CP31.260623.012` with 16 KB pages.

## Engine hashes

Nothing was re-pinned (CU-C7-D8). Both trees pin `android-engine-654c92d7643a0d83` and
`0.0.0-engine.e90141b75e703e38`, already behind the base's own hashes.

| Engine | Base | Head |
|---|---|---|
| Android | `021f1ce5d5f73c78` | `ea9df8fadccf7eb1` |
| .NET | `3e66b9c4c028cb44` | `aa35c8b25147987a` |

CU-C9 pins the head's hashes, or the hashes of whatever lands after CU-C8. The Android slices for
runtime `15ef16e5f` are built and kept (CU-C7-D7): arm64 sha256
`e1a8136718b3c6555c6144f8ec6f665ec3005762c32bc601841943a2509a85f6`, x64
`d820965e3f3eea798698d1df45e23585fd7068a1214a99ae75fc9619730b9734`.

## What CU-C8 has to add for Swift

The Swift records are generated from the same `records.rs` and `transport.rs`, so
`contentsSizeBytes: UInt32?` and `maxCmsBytes: UInt32?` arrive with defaults of `nil` and existing
calls keep compiling. CU-C8 needs the three tests Kotlin has (32768 reaches the file, 128 and 5 MiB
refused with 0 signer calls, an authority's out-of-range `maxCmsBytes` refused), the route test
(16384 then 24576), and a `roomOf` helper that reads the byte range, since
`SignatureInfo.contentsSizeBytes` is the CMS length (CU-C7-D3).

## Release-note lines

Browser: `httpTimestampAuthority({ maxCmsBytes })` now has tests showing it sizes the room `sign()`
reserves and is refused outside 1 byte to 4 MiB before the key signs. No API change.

Kotlin and Android: `SignatureSignInput`, `SignaturePrepareInput` and `SignatureFinishOptions` take
`contentsSizeBytes: UInt?`, the bytes to reserve for the signature (256 to 4 MiB).
`SignatureTimestampAuthority` takes `maxCmsBytes: UInt?`, the largest token the authority returns,
which sizes the room when `contentsSizeBytes` is not given. A room out of range is refused before
your `SignatureSigner` is called. Both default to `null`, so existing calls are unchanged.

.NET: `SignatureSignInput`, `SignaturePrepareInput` and `SignatureFinishOptions` gain
`int? ContentsSizeBytes`, and `SignatureTimestampAuthority` gains `int? MaxCmsBytes`, with the same
meaning and ranges. A negative value throws `RangeError` with `InvalidInput` before anything is
sent; any other out-of-range room is refused before your `ISignatureSigner` is called.

## Left for CU-C10

Container `cu-c7-x64-1207`, the container's `/workspaces/tools`, `/workspaces/target-x64` and
`/workspaces/target-x64-base`, host worktrees `.claude/worktrees/c7-1207-edit`, `c7-1207-head` and
`c7-1207-base-mac`, the Mac scratch target dir and .NET installs under the session scratchpad, and
the Pixel_4 emulator.
