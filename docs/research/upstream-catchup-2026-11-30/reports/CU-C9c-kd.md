# CU-C9c-kd: Kotlin and .NET on engines from the final tip

Every Kotlin and .NET row CU-C8 measured ran again at `3bef8cf81`, on engines built from the tree
after CU-C9b's fixes (`1eb19a417` to `3bef8cf81`). Nothing is worse than the previous final. One
linux-arm64 `EmbedPDF.Viewer.Tests` case failed once on net10.0 and passed on every rerun of the
same build. linux-x64's known net10.0 failure did not happen this time. The tree hashes to the
engines CU-C9b named: .NET `0.0.0-engine.7643382728463156` and Android
`android-engine-2447aa12b8d05a1f`. Neither is published, so both engine checks exit 1, as
expected. No source changed; there are no decisions.

## Results

`scripts/cu-c9c-kd/rows.py` prints the table from the logs. The base and previous-final cells are
copied from the "Final results" table of [`../decisions.md`](../decisions.md), matched by check
name; the last column is this run. Swift is not here: a separate job reran it on the Mac at the
same time.

| Check | Base `4fd07c5f4` | Previous final | Now, `3bef8cf81` |
|---|---|---|---|
| .NET `EmbedPDF.Tests`, linux-arm64 | 36 of 36 each | 36 of 36 each | 36 passed of 36 each |
| .NET `EmbedPDF.Viewer.Tests`, linux-arm64 | 1,165 passed, 4 skipped of 1,169 each | 1,171 passed, 4 skipped of 1,175 each | net10.0: 1,170 passed, 4 skipped, 1 failed of 1,175; net11.0: 1,171 passed, 4 skipped of 1,175 (`TheExecutorAdapterReleasesTheNodeItWasGiven`); rerun on the same build, the test alone passed 40 of 40 times and the whole suite 3 of 3 times (net10.0: 1,171 passed, 4 skipped of 1,175 each time) |
| .NET `EmbedPDF.Models.Tests`, linux-arm64 | 163 passed, 1 skipped each | 163 passed, 1 skipped each | 163 passed, 1 skipped of 164 each |
| .NET parity self-test, linux-arm64 | 16 of 16 | 16 of 16 | 16 of 16 |
| .NET packaging unit tests, linux-arm64 | OK | OK | OK |
| C# API coverage | 889 members (748 ported, 141 exclusions) | 903 (758 ported, 145 exclusions) | linux-arm64 903 (758 ported, 145 exclusions); linux-x64 903 (758 ported, 145 exclusions) |
| .NET `pack.sh`, `validate.sh`, linux-arm64 | PASS | PASS | PASS |
| .NET `EmbedPDF.Tests`, linux-x64 | not run | `EmbedPDF.Tests` 36 of 36 each | 36 passed of 36 each |
| .NET `EmbedPDF.Viewer.Tests`, linux-x64 | `JintScriptEngineTests` on net10.0: 20 of 21 (`ADeepRecursionIsABudgetFailure`) | `Viewer.Tests` 1,171 passed and 4 skipped of 1,175 on net11.0, 1,170 and 1 failed on net10.0 (`ADeepRecursionIsABudgetFailure`, as at base) | 1,171 passed, 4 skipped of 1,175 each |
| .NET `EmbedPDF.Models.Tests`, linux-x64 | not run | `Models.Tests` 163 and 1 skipped each | 163 passed, 1 skipped of 164 each |
| .NET parity, packaging, `pack.sh`, `validate.sh`, linux-x64 | not run | parity 16 of 16; packaging OK (4 skipped); C# coverage 903; pack and validate PASS | parity 16 of 16; packaging OK (skipped=4); pack and validate PASS |
| .NET `pack.sh`, `validate.sh`, osx-arm64 | not run | PASS | PASS |
| .NET `pack.sh`, `validate.sh`, osx-x64 | not run | PASS | PASS |
| `check-dotnet-engine.sh` | container exit 0, `current 0.0.0-engine.1524e55c9d8cb1bf` | container exit 69 (`gh` has no token); Mac exit 1 at `d5a4e55b0`: pinned `0.0.0-engine.1524e55c9d8cb1bf`, the tree hashes to `0.0.0-engine.b22fb3ccbd1eac5f`, unpublished (CU-C8-D11) | Mac exit 1 at `3bef8cf81`: pinned `0.0.0-engine.1524e55c9d8cb1bf`, the tree hashes to `0.0.0-engine.7643382728463156`, unpublished |
| Kotlin JVM tests, six modules | 965 tests, 0 failures, 1 skipped | 971 tests, 0 failures, 1 skipped (`FormAssignmentTest`'s 6) | 971 tests, 0 failures, 1 skipped |
| Kotlin `apiCheck` | exit 0 | exit 0 after `apiDump` | exit 0 |
| Kotlin API coverage | 882 members (746 ported, 136 exclusions) | 896 (756 ported, 140 exclusions), on the Mac after the last row; the container's final run counted 895 before it | exit 0; 896 (756 ported, 140 exclusions) |
| Android Python unit tests | OK | OK | OK |
| `test-command-context.sh` | 1 of 1; the checksum gate rejects the corrupted copy | the same | exit 0; 1 of 1; the checksum gate rejects the corrupted copy |
| `build-aar.sh`, 16 KB checks | exit 0; `LOAD` alignment `0x4000` for both `.so` in both ABIs; test APK 16 KB aligned; `bindings-release.aar` 44,284,633 bytes | the same; `bindings-release.aar` 44,865,606 bytes, sha256 `9d443dc62eaac3154828c54f3b43e6023ad7d449f905519107da839371a3412f` | exit 0; `LOAD` alignment `0x4000` for 4 `.so` (both in both ABIs); test APK 16 KB aligned; `bindings-release.aar` 44,873,171 bytes, sha256 `c87ccb89c1e86f874e7f4a546d3798e25a06802e5ab593f9c42dc373a6a17d77` |
| Android emulator, `Pixel_4` `ps16k` | 18 tests, 1 failure (`embedpdf` 9, `javascript` 5, `compose` 4) | 19 tests, the same 1 failure (`embedpdf` 10 with the new device test) | 19 tests, 1 failure (`embedpdf` 10, `javascript` 5, `compose` 4): `DeviceKeyStoreTest.aKeyThatNeedsTheUserIsPermissionDeniedUserNotAuthenticated`; device CP31.260623.012, page size 16384 |
| `check-android-engine.sh` | not in the final table | not in the final table | Mac exit 1: pinned `android-engine-a68efb050e37eb5b`, the tree hashes to `android-engine-2447aa12b8d05a1f`, unpublished |

## The two .NET differences

`ActionsTests.TheExecutorAdapterReleasesTheNodeItWasGiven` failed once on linux-arm64 net10.0, at
`platforms/dotnet/EmbedPDF.Viewer.Tests/ActionsTests.cs:163`, which is `Assert.True(completion.Disposed)`.
It is a race in the test, not the engine. `ExecutorAdapter.Start`
(`platforms/dotnet/EmbedPDF.Viewer/Plugins/Actions.cs:279-322`) calls `completion.Executed()` from
a `Task.Run`, and `Answer` disposes the completion only afterwards, in its `finally`
(`platforms/dotnet/EmbedPDF.Viewer/Plugins/Actions.cs:324-338`). The test's `RecordingCompletion` sets its
answer with `RunContinuationsAsynchronously`, so the test can check `Disposed` before that dispose
runs. The run that failed shared the machine with the Kotlin rows and the Swift job's
`build-xcframework.sh`. On the same build, `scripts/cu-c9c-kd/repeat.sh` passed the test alone 40
of 40 times and the whole suite on net10.0 3 of 3 times, each with 1,171 passed and 4 skipped of
1,175. Nothing under `platforms/dotnet` changed after CU-C8 (`git diff d5a4e55b0 3bef8cf81 --
platforms ':!platforms/apple'` is empty), so the race was in CU-C8's tree too. Fixing it (wait for
the dispose, not just the answer) is a .NET test change outside this job, which only reran rows.
Leaving it costs an occasional red run on a loaded host.

On linux-x64, `JintScriptEngineTests.ADeepRecursionIsABudgetFailure` passed on net10.0 this time.
It failed at `4fd07c5f4` and at CU-C8's final, under the same Rosetta container. One pass says it
is timing-dependent there, not fixed; the row should still be read as a known host flake.

## Where each step ran

`scripts/cu-c9c-kd/` holds copies of CU-C8's `kotlin.sh`, `dotnet.sh` and `emulator.sh` with only
the log root changed, plus `container.sh`, `mac.sh`, `repeat.sh` and `rows.py`. Everything ran
through `heavy-build.sh`.

The checkout in the containers was `/workspaces/wt/CU-C9b`, clean at `3bef8cf81`. CU-C8's
`libs-setup.sh` added linux-x64 and the `571ae44f4` Android slices to its
`packages/engine/runtime/build/libpdfium`. In `embed-pdf-catchup1130`, .NET linux-arm64 used
`CARGO_TARGET_DIR=/workspaces/target`. In `cu-c8-x64-1130`, the Kotlin rows and .NET linux-x64
used `/workspaces/target-c8-x64` and the .NET in `/workspaces/tools/dotnet-x64`. `validate.sh` got
each container's image id as `EPDF_IMAGE_ID`. `container.sh` removes `platforms/dotnet/*/bin` and
`obj` before each .NET run, so the x64 parity row did not trip on an arm64 app host as CU-C8's
first did. It also points the worktree's `target` link back at `/workspaces/target` after x64.

The Mac used a detached worktree, `.claude/worktrees/c9c-kd` at `3bef8cf81`, and none of the Swift
job's paths. `mac.sh engine` ran both engine checks with the user's `gh`. `mac.sh dotnet` ran
`pack.sh` and `validate.sh` for osx-arm64 and osx-x64 (under Rosetta), with CU-C8's .NET installs
and darwin archives in the session scratch dir. `mac.sh stage` copied the container AAR build's
`jniLibs` and generated Kotlin into the worktree. `mac.sh emulator` ran CU-C8's three modules on
`Pixel_4` (`ps16k`). No Node tool ran on the Mac.

## Evidence

Logs are in `/workspaces/logs/CU-C9c-kd/` in the container; the Mac's are copied under `mac/`.
sha256, first 8 hex digits:

| Log | sha256 |
|---|---|
| `dotnet-final-linux-arm64/summary.txt` | `59e350b6` |
| `dotnet-final-linux-x64/summary.txt` | `d008dffe` |
| `kotlin-final/summary.txt` | `06834060` |
| `mac/dotnet-final-osx-arm64/summary.txt` | `e0397484` |
| `mac/dotnet-final-osx-x64/summary.txt` | `ba29c09b` |
| `mac/emulator-final/summary.txt` | `9e4497f4` |
| `mac/engine/summary.txt` | `45d898d6` |
| `mac/aar.txt` | `55923bc8` |
| `repeat/TheExecutorAdapterReleasesTheNodeItWasGiven-net10.0.txt` | `a9a9f3ac` |
| `repeat/EmbedPDF.Viewer.Tests-net10.0.txt` | `5b202e65` |
| `table.md` | `1c1b827d` |

## Cleanup

`container.sh` removed the .NET `bin` and `obj` after the x64 run. The emulator is stopped. The
host worktree `.claude/worktrees/c9c-kd` and its `bindings/src/main` copies, the `pack/` output
directories under each .NET log, and the bundle are removed at the end of the job. Kept:
`/workspaces/wt/CU-C9b` with its Gradle `build/` directories and the AAR, both target dirs and the
logs.
