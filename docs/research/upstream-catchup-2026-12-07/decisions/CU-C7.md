# CU-C7 decisions

No decision here is a Rust-only divergence. None needs the user.

## CU-C7-D1. The room crosses the native records as a whole number of bytes

Decision: `SignatureSignInput`, `SignaturePrepareInput` and `SignatureFinishOptions`
(`crates/plugins/signature/src/ffi/records.rs`) gain `contents_size_bytes: Option<u32>` with
`#[uniffi(default = None)]`, and `into_core` hands it to the plugin as a JSON integer
(`149bda2f0`). `SignatureTimestampAuthority` (`src/ffi/transport.rs`) gains
`max_cms_bytes: Option<u32>`, passed to `HttpTimestampAuthorityOptions` as `f64`. Kotlin reads them
as `UInt?` through its type aliases; .NET's hand-written records take `int?` and convert with
`WireInteger.ToUInt32` (`835e0185a`).
Reason: the work order's shape (`reports/CU-C3.md`, "CU-C7 and CU-C8"). The range checks stay in
`epdf-signature-core::room_for` and the engine's prepare, so 128 and 5 MiB are refused with
upstream's text on every platform, as CU-C6-D1 intended. A trailing defaulted field leaves every
existing constructor call in Kotlin, Swift and the Rust tests compiling.
Cost: a native caller can't pass the non-integer values the browser can (`"32768"`, `1.5`, `NaN`),
so those refusals are reachable only from JavaScript. A negative .NET value is refused before
anything is sent, as `RangeError` with `invalid-input`, which upstream has no counterpart for.
Reverse: widen the field to `f64` and drop the .NET conversion.

## CU-C7-D2. `maxCmsBytes` goes on the timestamp authority only

Decision: no native signer port gains `maxCmsBytes`. `SignatureSigner` (Kotlin) and
`ISignatureSigner` (.NET) stay as they are.
Reason: R10 and CU-C3-D5. The native signer port (`src/ffi/ports.rs:71`) is a raw key, whose room
`room_for` measures from its certificate; no wrapper has a remote CMS signer. The browser's
`remoteSigner` and `httpTimestampAuthority` already carry `maxCmsBytes` through the adapter
(CU-C6-D1).
Cost: a native app with a signing service has to give the room itself, through
`contentsSizeBytes`.
Reverse: add a CMS signer port to the uniffi surface, then the field.

## CU-C7-D3. A signed file's room is read from its byte range

Decision: the tests read the room a sealed signature holds as `(byteRange[2] - byteRange[0] -
byteRange[1] - 2) / 2`, as `packages/core-wasm/test/signature-room.test.ts` does, in Rust
(`room_of`), Kotlin (`roomOf` in `SignatureTestSupport.kt`) and .NET (`SignatureTests.RoomOf`). A
prepared signing's room is its `contentsSizeBytes`.
Reason: `SignatureInfo.contentsSizeBytes` is the length of the CMS the signature holds, not the
room. The first GREEN run read it and got 1355 for a 32768 room
(`/workspaces/logs/CU-C7/tdd-green/viewer-host.log`, first run).
Cost: none. CU-C8 needs the same helper in Swift.
Reverse: none needed.

## CU-C7-D4. Kotlin and the browser are proved RED by mutation

Decision: Rust and .NET are RED by compilation (the field or property is missing). Kotlin's wrapper
change is its type aliases and their documentation, so its RED is the four new Kotlin tests run
against a tree whose records drop the room and whose authority drops `max_cms_bytes`
(`scripts/cu-c7/mutate.sh`): all four fail, then pass on the real tree. The browser needed no
source change (CU-C6 added the readers), so its two new tests were checked by making
`authority_options_from_json` drop `maxCmsBytes` (`crates/plugins/signature/src/transport.rs:154`):
both fail, then pass once it is restored.
Reason: a compile failure in Kotlin would only repeat the Rust one, while the mutation shows that
the tests catch the room being lost on the way to the core.
Cost: two RED steps check behaviour, not the absence of the API.
Reverse: none needed.

## CU-C7-D5. The .NET route tests run once with upstream's routes, one framework at a time

Decision: the TDD runs (`scripts/cu-c7/dotnet-tests.sh`) start `platforms/android/tests/signature-routes.mjs`
in the container and set `EMBEDPDF_SIGNATURE_ROUTES`, so `AnAuthoritysMaxCmsBytesSizesTheRoom`
and the three older route tests run. They run `net10.0` and `net11.0` one after the other. The
full `dotnet.sh` rows leave the variable unset, as at the base, so the route tests are skipped
there (4 at the base, 5 at the head).
Reason: the helper's query counter is shared. With both frameworks against one helper,
`ACallWithoutAnAuthoritySendsNoQuery` read 3 queries where it counted 2 before
(`/workspaces/logs/CU-C7/dotnet-tdd-green/viewer-test.log`); one framework at a time, all 45 pass
on both (`dotnet-tdd-green2/`).
Cost: the full .NET rows still don't prove the room grows on a real token; the TDD log does.
Reverse: run the full rows with a helper per framework.

## CU-C7-D6. Linux `validate.sh` runs again with the container's image id

Decision: `dotnet.sh`'s validate step failed on Linux with "Linux validation requires the approved
container EPDF_IMAGE_ID" (`platforms/dotnet/packaging/package.py:327`). `scripts/cu-c7/validate-again.sh`
reruns it on the package `pack.sh` made, with `EPDF_IMAGE_ID` set to the image the row ran in and
`EPDF_HOST_OS=macOS`.
Reason: 2026-12-01's `dotnet.sh` names the requirement in its header but doesn't set it.
The image ids are `sha256:a3b58f11b8e0a1c7341e356de20b36888762a4d8ec545695ec1b12143ed2af5f`
(linux-arm64, `embed-pdf-catchup1207`) and
`sha256:9b30cd30bea5f8237c1d28b826bc905ecfeb4291c041bdc25b9e023138ff3d44` (linux-x64,
`cu-c7-x64-1207`). The result is appended to the row's `summary.txt`, under the failed first line.
Cost: the validation runs on a package packed in an earlier step, not in one pass with it.
Reverse: set both variables in `dotnet.sh`.

## CU-C7-D7. The Android slices are built locally at runtime `15ef16e5f`

Decision: `libembedpdf-runtime-android-arm64-15ef16e5f.tar.gz` (sha256 `e1a81367...`) and
`android-x64` (`d820965e...`) were built in a temporary `linux/amd64` `debian:trixie` container
from the host runtime repo's `catchup/2026-12-07-runtime` at `15ef16e5f`, the tree's
`runtime-src` pin (`scripts/cu-c7/slices/`, CU-C1's with android-x64 back). Copies are in
`~/repos/embed-pdf-runtime-builds/c1207-15ef16e5f/android/` and the container's
`/workspaces/pdfium/archives/android-15ef16e5f/`. The volume `cu-c7-1207-android` was removed.
The base fetched its own pin's slices (`b1b66a3f9`) from the release with its
`fetch-android-runtime.sh`.
Reason: no release has the `15ef16e5f` slices until CU-C9 publishes them; CU-C1 built android-arm64
only.
Cost: the AAR and the emulator run on slices nobody else has.
Reverse: CU-C9 re-pins.

## CU-C7-D8. Engine pins are left for CU-C9

Decision: no pin changes. At the base the trees already hash past their pins: Android
`021f1ce5d5f73c78` against `android-engine-654c92d7643a0d83`, .NET `3e66b9c4c028cb44` against
`0.0.0-engine.e90141b75e703e38`. At the head they are `ea9df8fadccf7eb1` and `aa35c8b25147987a`.
Reason: as 2026-12-01's CU-C7. No test needed a local pin.
Cost: `check-dotnet-engine.sh` and `check-android-engine.sh` stay red until CU-C9.
Reverse: none needed.

## CU-C7-D9. Layout

Decision: `research/catchup-2026-12-07-platforms` was cut at `7b10cc2ef` in
`/workspaces/wt/CU-C7`. Edits were made in the detached host worktree `.claude/worktrees/c7-1207-edit`
and copied with `scripts/cu-c7/sync.sh`; formatter and generator output came back with `pull.sh`.
Kotlin and linux-x64 ran in `cu-c7-x64-1207`, a `linux/amd64` container from
`embedpdf-dev:20261127-94822b7a9e29` on the same volume, with `kotlinc` 2.2.21, the JNA and
coroutines jars and .NET SDK 11.0.100 with runtime 10.0.15 in `/workspaces/tools`, and target dirs
`/workspaces/target-x64` and `/workspaces/target-x64-base`. The base for every platform row is
`/workspaces/wt/base` at `30d1e2535`. The Mac ran the emulator and osx rows from
`.claude/worktrees/c7-1207-head` (the branch, fetched from a bundle) and `c7-1207-base-mac`
(detached at `30d1e2535`), each with its tree's container-built `jniLibs` and bindings.
Reason: 2026-12-01's CU-C7-D1 layout.
Cost: a second container and three host worktrees, for CU-C10 to remove.
Reverse: none needed.

## CU-C7-D10. The linux-x64 parity and C# coverage rows run again on a clean build

Decision: in the first linux-x64 rows the parity self-test and the C# API coverage failed at head and
base alike: `dotnet run` found the arm64 apphosts the arm64 rows had left in
`platforms/dotnet/EmbedPDF.Parity/bin` and `platforms/dotnet/tools/EmbedPDF.ApiDump/bin` of the
shared worktree. `scripts/cu-c7/x64-tools-again.sh` removes those two projects' `bin` and `obj` and
runs both again in `cu-c7-x64-1207`; the results are appended to the linux-x64 summaries.
Reason: the failure is the layout (CU-C7-D9), not the tree.
Cost: the arm64 container builds those two projects again on its next run.
Reverse: give each container its own worktree.

## CU-C7-D11. The emulator's one failure is the lock screen

Decision: `DeviceKeyStoreTest.aKeyThatNeedsTheUserIsPermissionDeniedUserNotAuthenticated` fails on
the Pixel_4 emulator with "Secure lock screen must be enabled to create keys requiring user
authentication", at head and base. It is counted as an environment failure.
Reason: the emulator has no lock screen. 2026-12-01's CU-C7 recorded the same test the same way.
Cost: the user-authentication path is not run on a device in this run.
Reverse: set a lock-screen PIN on the emulator and run again.
