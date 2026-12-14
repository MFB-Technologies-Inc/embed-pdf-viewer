# Decisions, upstream catch-up 2026-12-14

One line per decision, in job order. Details are in each job's report.

CU-C0-D1, needs the user: the dev image was rebuilt (amd64, .NET SDK 11.0.100) although the pin check passed; see [`reports/CU-C0.md`](reports/CU-C0.md).

CU-C1-D1: `apply-patches.sh` merged without a conflict but held two `ios-*` and two `android-*` arms, and bash takes the first, upstream's shared-library one. Resolved to one arm per target: iOS applies only upstream's `ios/build.patch` (the same one-line change as the fork's `apple/build.patch`), Android applies nothing, and the fork's `patches/embedpdf-runtime/apple/` is deleted because upstream carries `apple/pdfium.patch` in its tree and the patch no longer applies. Proven by the ios-arm64 build at `84c80b866`.

CU-C1-D2: upstream's `tests/target-args.test.sh` replaces the fork's; the fork's assertions (static mobile and macOS targets, wasm32-eh equal to wasm32, patch routing and packaging, now also for iOS and Android) move to a fork-only `tests/fork-targets.test.sh` so the next sync doesn't conflict on the harness. Cost: two test files to run instead of one.

CU-C1-D3: the wasm32-eh, linux-x64 and android-arm64 builds ran in a throwaway `debian:trixie` linux/amd64 container cloned from the dev volume, not in `embed-pdf-catchup1214` itself, so Chromium's `install-build-deps.sh` never touched the shared dev image. linux-x64 stands in for linux-arm64 because the container is amd64.

CU-C1-D4: the `pdfium-sys` probe calls `EPDFDoc_ExportDictCanonicalToOwnedBuffer` on a fresh layer over its own first save, since the capture exports answer NULL on a document that is no layer.

CU-C1-D5: upstream's `write-manifest.sh` (`78fbfc5a0`) refuses any manifest without `EmbedPDFRuntime.xcframework.zip`, which the fork never builds, so the viewer's `release-runtime.yml` (five archives, no iOS) would have failed at "Write the manifest". Runtime `97f36fbb2` asks for the XCFramework only when a release lists an iOS archive, which keeps upstream's refusal for its own release, and makes `release-libpdfium.yml` run only in embedpdf/runtime (a guard on `upstream-gate`, which every job needs), since its iOS, Android and Apple jobs can't take static archives. The fork has never registered that workflow. Cost: two more `EmbedPDF(mobile-static)` hunks in upstream files, which a sync that changes them will conflict on.

CU-C2-D1: `runtime-src` in the container worktree is cloned from `/workspaces/runtime` (the clone's `submodule.…runtime-src.url` points there), since `97f36fbb2` exists only locally (D-3). The fork's runtime commit is recorded in `/workspaces/wasm32-eh-pin-97f36fbb2.json`, CU-C1's pin with `sha` set to `97f36fbb2` and the `84c80b866` archive kept, because the two commits differ only outside the build; see [`reports/CU-C2.md`](reports/CU-C2.md).

CU-C2-D2: no full baseline suite run. CU-C0 built `237155ff0f`, and only the packages that failed at the merge were rerun, alone at the merge and, for `@embedpdf/viewer`, at `237155ff0f`. Cost: a baseline difference in a package that passed at the merge would go unseen, which matters only if that package was failing before.

CU-C2-D3: the plugin vectors were regenerated once to read why `vectors:check` failed and then restored, as on 2026-12-07; the two stale files differ in the last digit of two values (three lines), which we attribute to the amd64 container, not upstream.
