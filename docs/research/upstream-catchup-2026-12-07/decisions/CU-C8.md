# CU-C8 decisions

No decision here is a Rust-only divergence. None needs the user.

## CU-C8-D1. Swift exposes the room through the generated records, documented on its aliases

Decision: no Swift method changes. `SignatureSignInput`, `SignaturePrepareInput`,
`SignatureFinishOptions` and `SignatureTimestampAuthority` are type aliases of the generated
UniFFI records (`platforms/apple/EmbedPDF/Sources/EmbedPDF/Plugins/Signature.swift`), so the
regenerated bindings give them `contentsSizeBytes: UInt32? = nil` and `maxCmsBytes: UInt32? = nil`
with no Swift wrapper code. The four aliases' doc comments now say what the fields do and their
ranges, in the words Kotlin's `Signature.kt` uses (`3ec5555de`).
Reason: `sign(_:with:)`, `prepareSignature(_:)` and `finish(_:with:)` already take those records
whole, as Kotlin's `SignatureCapability` does. `maxCmsBytes` stays off `SignatureSigner` (R10,
CU-C7-D2).
Cost: none at the call site, since both fields default to `nil` and are the last members. A caller
that builds a record by memberwise initialiser and names every argument still compiles.
Reverse: drop the doc lines; the fields come with the bindings either way.

## CU-C8-D2. RED is the published engine, which lacks the fields

Decision: the RED run compiles the new tests against the engine the branch pins,
`apple-engine-d180c7cfc165e8bc` (`platforms/apple/EmbedPDF/Package.swift:9`), the same one
`30d1e2535` pins, with `xcodebuild build-for-testing` in download mode. It fails with "extra
argument 'contentsSizeBytes' in call", "extra argument 'maxCmsBytes' in call" and "value of type
'SignatureSignInput' has no member 'contentsSizeBytes'". GREEN is the same tests on the local
framework built from this branch's Rust.
Reason: Swift has no wrapper code to mutate (CU-C8-D1), so the only thing missing before this job
is the field in the bindings Swift is given. That is the failure a compile against the old engine
shows, and it costs no extra framework build. The behaviour under the field (the room reaching the
file, the refusals before the key signs) is the Rust plugin's, proved RED by CU-C7's Rust tests.
Cost: no Swift run shows a wrong room or a call that reached the key; a mutation run would need a
second 15-minute framework build.
Reverse: mutate `into_core` in `crates/plugins/signature/src/ffi/records.rs` to drop the room,
rebuild the framework and run the three tests.

## CU-C8-D3. The route tests reach upstream's routes in the container through a relay

Decision: `scripts/cu-c8/routes-bridge.py` starts `platforms/android/tests/signature-routes.mjs`
in `embed-pdf-catchup1207` with `docker exec -i`, over CU-C7's built `packages/core/signature/dist`
in `/workspaces/wt/CU-C7`, and listens on `127.0.0.1:47801` on the Mac. Each connection is relayed
by its own `docker exec -i ... node -e` to the helper's port inside the container. The route rows
run with `TEST_RUNNER_EMBEDPDF_SIGNATURE_ROUTES=http://127.0.0.1:47801`.
Reason: Node never runs on the Mac, and the container publishes no port. The relay is Python on
the host and Node in the container, which the workflow allows.
Cost: one `docker exec` start per HTTP connection; the four route tests passed inside a 51-test run
that took 4.2 s (`green/ios-signature.log`). The full rows leave the routes unset, as CU-C7 did, so the route tests are
skipped there at head and at base alike.
Reverse: publish a port on a container that runs the helper.

## CU-C8-D4. The base iOS column is its second run

Decision: the base iOS row is the second run, `xcodebuild test` in place with the same simulator.
The first failed `importDownloadExportAndBothHomesUseOwnedBytes` on its 60-second limit
(`platforms/apple/EmbedPDF/Tests/EmbedPDFUITests/AttachmentModelTests.swift:65`).
Reason: the same flake the 2026-11-27, 2026-11-30 and 2026-12-01 runs recorded. This time it ran
while `package-engine-framework.sh` compiled the bindings outside the heavy-build lock. The second
run passed 108, 643 and 183 with nothing else building, and head passed every destination on its
first run.
Cost: the base iOS column is not one uninterrupted pass of `swift-tests.sh`.
Reverse: run `swift-tests.sh` on the base again with the host idle.
