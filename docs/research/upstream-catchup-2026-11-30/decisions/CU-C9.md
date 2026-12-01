# CU-C9 decisions: Swift on the Mac

Job CU-C9 of the 2026-11-30 catch-up. Ledger lines are in [`../decisions.md`](../decisions.md);
the results are in [`../reports/CU-C9.md`](../reports/CU-C9.md).

## CU-C9-D1. The Apple slices are built in shell from a clone of the `9472117ed` fork tree

Decision: `scripts/cu-c9/slices.sh`, a copy of the 2026-11-27 script, cloned
`perf-compare/.work/fork/9472117edbc7d9d980888c2418573081a76f532f/` with `cp -cR` into
`fork/571ae44f46df1e02b06d0c2823e5370d4bd47521/`, checked out `571ae44f4` and ran the fork's
`build-target.sh` and `package-target.sh` for `ios-arm64`, `ios-sim-arm64`, `darwin-static-arm64`
and `darwin-static-x64`. The one change from the old script: the pin is fetched from
`~/repos/embed-pdf-runtime` (`RUNTIME_REPO`), because a host worktree has no `runtime-src`
submodule checked out. The four tarballs and `SHA256SUMS` are copied to
`~/repos/embed-pdf-runtime-builds/c1130-571ae44f4/apple/`.
Reason: the slices for the merge exist on no release until CU-C10 publishes `runtime-<sha>`, and
`buildFork`'s Node driver may not run on the Mac.
Cost: the framework this job tested is built from slices only this machine has. The release train
builds its own.
Reverse: none needed.

## CU-C9-D2. Swift names for the ten form calls

Decision: the calls take the names CU-C8 gave the coverage rows (`validateValues`, `isDesigning`,
`layerMode`, `canAssign`, `purposes`, `assign`, `designAssignment`, `setDesignAssignment`,
`setFieldImage`, `prefill`). `assign` takes its assignment with a `to:` label,
`assign(_ fields:to:)`, and `canAssign(_:)`, `setDesignAssignment(_:)` and
`setFieldImage(_:image:)` follow `canSetGroup(_:)` and `setButtonImage(_:image:)`. `assign`,
`setFieldImage` and `prefill` are `@discardableResult`, as `moveToGroup` and `setButtonImage` are.
`FormFieldAssignment` is the generated enum under a typealias (`.group(groupId:)`, `.anyone`,
`.unassigned`); `FormField.forAnyone` is gone with no shim (D-1).
Reason: the file's existing calls set the pattern; `assign(fields, .anyone)` reads worse than
`assign(fields, to: .anyone)`.
Cost: the label differs from Kotlin's and .NET's positional second argument.
Reverse: rename before `0.0.0-swift.14` ships.

## CU-C9-D3. `ToolID` names `form-image` and the seven signer tools

Decision: `ToolID` gains `formImage`, `signerSignature`, `signerInitials`, `signerDateSigned`,
`signerName`, `signerEmail`, `signerOrganization` and `signerOrganizationTitle`, in the form plugin's
registry order (`crates/plugins/form/src/tools/definitions.rs`), and `ToolID.named` and the wire list
in `WireValueTests.swift` list them.
Reason: `WireValueTests.everyBuiltInToolIsANamedCase` failed on all three destinations in the first
head run: the catch-up registers eight tools `ToolID.named` didn't have. CU-C8's work list didn't
name this because Kotlin and .NET keep no list of tool constants.
Cost: eight more public constants. Kotlin and .NET still have none, as before.
Reverse: drop the constants and the test rows.

## CU-C9-D4. The base runs on the pinned engine, the head on the local framework; the pin stays

Decision: the base column is `4fd07c5f4` in a detached worktree (`.claude/worktrees/c9-swift-base`),
with `swift-tests.sh … download` reading the pinned `apple-engine-fa855fc030c10b9f` and the
fixtures copied by `fixtures.sh`. The head column is the job's branch with
`EMBEDPDF_PREBUILT_ENGINE=local`, set only in the test script's environment. Neither
`Package.swift` was touched: both still pin `apple-engine-fa855fc030c10b9f`.
Reason: the plan gives re-pinning to CU-C10, after the user approves the release; the base needs no
build of its own when its released engine exists.
Cost: until CU-C10 publishes `apple-engine-ea2965b0e5754566` (the tree's hash) and re-pins, the
branch's Swift package doesn't compile against its pinned engine, which lacks `FormFieldAssignment`
and the other new bindings. Only local-engine builds pass.
Reverse: none needed; CU-C10 re-pins.

## CU-C9-D5. A head run is counted when all three destinations pass in one run

Decision: the head column is the third full run. The first failed
`AttachmentModelTests.importDownloadExportAndBothHomesUseOwnedBytes` on iOS on its 60-second limit
(`AttachmentModelTests.swift:65`) and `everyBuiltInToolIsANamedCase` everywhere (CU-C9-D3); the
second failed `everyNamedCaseIsListed`, whose wire list missed the new tools; the third passed
everything. The first two runs' logs are kept (`head-first/`, `head-second/`).
Reason: the attachment test is the timing flake both 2026-11-27 runs recorded; the other two were
real and fixed.
Cost: three runs of about 15 minutes each.
Reverse: none needed.
