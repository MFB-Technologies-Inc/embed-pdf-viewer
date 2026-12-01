# Decisions: upstream catch-up 2026-11-30

Every decision that resolved an ambiguity in this catch-up, one line each. Manager decisions are
`D-n` (the plan's "Decisions", ruled by the user on 2026-11-30); a job's decisions are `CU-Cn-Dn`,
with the full text (reason, cost, how to reverse) in [`decisions/`](decisions/).

Targets: upstream viewer `2011f746d182701e92b04327a04580b86daf9583`, upstream runtime `a0b1daa34`
(fork merge `571ae44f4`). Starting points: plugins `4fd07c5f4`, runtime pin `9472117ed`.

## NEW DIVERGENCE

None. CU-C1 to CU-C3 changed no Rust and no file under `packages/`; CU-C4, CU-C5, CU-C6a,
CU-C6b and CU-C7 changed Rust and port tooling only, and add none; CU-C8 changed the FFI
records and the wrappers, and adds none; CU-C9 changed the Swift wrapper only, and adds none. Failures at both `4fd07c5f4` and
the merge, upstream-owned and so not divergences: the 2 `current-suites.test.ts` evidence failures
(the kept M27 NaN divergence) and the 2 `@embedpdf/core-signature` OCSP fixtures that expired
`2026-11-25T00:00:00Z`.

## Manager decisions

- D-1. `forAnyone` in the wrappers follows upstream: `assignment` as a three-case enum, `groupId`
  kept, no shim. The core still reads and writes `/ForAnyone`.
- D-2. Port every plugin-layer change in a package with a Rust crate; framework and viewer-chrome
  arrive by the merge and need every plugin member they call reachable through `core-wasm`.
- D-3. Port #1181's script realm.
- D-4. Nothing pushes, fast-forwards or releases without the user's go-ahead.

## CU-C1

- [CU-C1-D1](decisions/CU-C1.md#cu-c1-d1-make-the-runtime-merge-in-the-containers-clone-then-bundle-it-to-the-host).
  The runtime merge `571ae44f4` was made in the container's clone and bundled to the host.
- [CU-C1-D2](decisions/CU-C1.md#cu-c1-d2-no-fork-ledger-or-sync-note-for-this-merge). No fork
  ledger or sync note; cost: the fork's docs don't mention this merge.
- [CU-C1-D3](decisions/CU-C1.md#cu-c1-d3-linux-arm64-pdfium-from-upstreams-release-not-a-fork-build).
  linux-arm64 from upstream's `a0b1daa34` release; cost: not built from the merge.
- [CU-C1-D4](decisions/CU-C1.md#cu-c1-d4-wasm32-eh-build-from-a-merge-only-bundle-cloning-the-fork).
  wasm32-eh built from a merge-only bundle; cost: the build needs network access.
- [CU-C1-D5](decisions/CU-C1.md#cu-c1-d5-the-probe-keeps-2026-11-27s-calls). The probe keeps
  2026-11-27's calls; cost: it doesn't exercise #135.

## CU-C2

- [CU-C2-D1](decisions/CU-C2.md#cu-c2-d1-the-branch-starts-at-the-plan-tip-not-at-plugins). The
  branch starts at the plan tip `85e7e86e5`; cost: it carries the plan's doc commits.
- [CU-C2-D2](decisions/CU-C2.md#cu-c2-d2-the-merge-ran-in-the-container-with-the-runtime-merge-fetched-from-the-bundle-first).
  `sync-upstream.sh` ran in the container after the submodule fetched the merge from the bundle;
  cost: the submodule branch names a commit only this machine has.
- [CU-C2-D3](decisions/CU-C2.md#cu-c2-d3-pnpm-lockyaml-stays-as-merged-no-re-resolve-commit). The
  lockfile stays as merged.
- [CU-C2-D4](decisions/CU-C2.md#cu-c2-d4-the-image-is-reused-the-clang-shim-stays-on-path). No image
  rebuild; the clang shim stays.
- [CU-C2-D5](decisions/CU-C2.md#cu-c2-d5-each-checkout-gets-its-own-wasm32-eh-archive-through-wasm32_eh_pin).
  `prep.sh` takes the wasm32-eh pin from `WASM32_EH_PIN`.
- [CU-C2-D6](decisions/CU-C2.md#cu-c2-d6-the-4fd07c5f4-baseline-is-measured-fresh). The baseline is
  measured fresh; cost: one more suite run.

## CU-C3

- [CU-C3-D1](decisions/CU-C3.md#cu-c3-d1-the-generators-follow-upstream-before-the-regeneration).
  Three generator files follow upstream (`1a8969b9e`); cost: `changes/kinds.json` drops
  `anyoneFieldsSince` before Rust does.
- [CU-C3-D2](decisions/CU-C3.md#cu-c3-d2-the-anyone-fields-change-cases-are-regenerated-as-they-are-and-rewritten-in-cu-c4).
  The `af:*` change cases are regenerated as they are and rewritten in CU-C4; cost: until then 15
  cases record `forAnyone` being ignored.
- [CU-C3-D3](decisions/CU-C3.md#cu-c3-d3-the-five-start-state-change_ops-failures-are-runtime-135-and-the-regeneration-closes-them).
  The five start-state failures are runtime #135; no Rust change.
- [CU-C3-D4](decisions/CU-C3.md#cu-c3-d4-work-is-routed-by-crate-and-pr-with-the-plans-jobs-as-the-frame).
  The work order routes by crate and PR; cost: CU-C4 and CU-C5 share the field row code.
- [CU-C3-D5](decisions/CU-C3.md#cu-c3-d5-the-evidence-archives-are-not-re-pinned-here). The evidence
  archives are re-pinned in CU-C6; cost: 24 extra evidence failures until then.

## CU-C4

- [CU-C4-D1](decisions/CU-C4.md#cu-c4-d1-the-takesimage-read-comes-forward-from-cu-c5). The
  `takesImage` read is done here, its writes stay in CU-C5; cost: CU-C5 builds on a read it didn't
  write.
- [CU-C4-D2](decisions/CU-C4.md#cu-c4-d2-lockedby-reads-the-locks-once-per-document-version-and-every-read-is-handed-them).
  `lockedBy` reads the session's lock cache, passed to every field read; cost: a forgotten argument
  reads no lock silently.
- [CU-C4-D3](decisions/CU-C4.md#cu-c4-d3-the-form-ffi-keeps-for_anyone-until-cu-c8-translated-to-the-assignment).
  The form FFI keeps `for_anyone`, translated, until CU-C8; cost: `false` on a grouped field
  unassigns it meanwhile.
- [CU-C4-D4](decisions/CU-C4.md#cu-c4-d4-the-new-runners-are-vectors-where-one-session-runs-them-rust-tests-where-they-hand-on).
  Runners split between change vectors and Rust tests; cost: `allowsField` after a signing and
  under `permit` untested.
- [CU-C4-D5](decisions/CU-C4.md#cu-c4-d5-a-field-row-read-without-assignment-takes-its-groups-and-a-draft-tells-null-from-absent).
  An older row reads its group's assignment; drafts tell `null` from absent; an import completes its
  bundle; cost: `FormFieldBaseRead` repeats the base.
- [CU-C4-D6](decisions/CU-C4.md#cu-c4-d6-the-engines-own-form_field_after-doesnt-predict-the-assignment).
  The engine's `form_field_after` predicts no assignment; the plugin's does.

## CU-C5

- [CU-C5-D1](decisions/CU-C5.md#cu-c5-d1-form-predictionjson-records-the-prediction-runner-itself).
  `form-prediction.json` records the whole prediction runner, 183 cases, op ids fixed; cost: a
  1.9 MB vector that checks engine answers only.
- [CU-C5-D2](decisions/CU-C5.md#cu-c5-d2-actionreadof-and-widgetactionsafter-live-in-epdf-engine-with-no-engine-caller).
  `actionReadOf` and `widgetActionsAfter` in `epdf-engine` for the plugins to be held to; cost: two
  functions the engine never runs.
- [CU-C5-D3](decisions/CU-C5.md#cu-c5-d3-the-engines-form_field_after-predicts-no-takesimage).
  The engine's `form_field_after` predicts no `takesImage`; the form plugin's will (CU-C6b).
- [CU-C5-D4](decisions/CU-C5.md#cu-c5-d4-the-image-field-runner-is-a-vector-where-one-session-runs-it-rust-tests-where-it-hands-on).
  Image-field runner split into 17 vector cases and 5 Rust tests; cost: the Rust tests check
  against the runner's expectations, not a recorded answer.
- [CU-C5-D5](decisions/CU-C5.md#cu-c5-d5-1184-and-1185-are-rust-round-trips-not-vectors).
  #1184 and #1185 as Rust round trips; cost: they pass on the pre-job code too, and older round
  trips compare no looks.
- [CU-C5-D6](decisions/CU-C5.md#cu-c5-d6-the-import-icon-pattern-names-javascripts-white-space).
  The import-icon pattern takes JavaScript's white space, not U+0085; cost: the form plugin's
  matcher still differs.
- [CU-C5-D7](decisions/CU-C5.md#cu-c5-d7-cu-c4s-unformatted-files-get-a-commit-of-their-own).
  `cargo fmt` of CU-C4's files committed alone (`6d674ca32`).

## CU-C6a

- [CU-C6a-D1](decisions/CU-C6a.md#cu-c6a-d1-the-stamp-plugins-disarm-drops-the-annotation-disarms-error).
  The stamp plugin's `disarm` keeps `()` and drops an error that can't happen; cost: one TS throw
  path unported until CU-C6b.
- [CU-C6a-D2](decisions/CU-C6a.md#cu-c6a-d2-the-kernels-allowsfield-memo-keys-on-the-whole-field).
  `allowsField` sends and memoizes the whole field; cost: one engine crossing per field, not per group.
- [CU-C6a-D3](decisions/CU-C6a.md#cu-c6a-d3-three-plugins-turn-tests-take-the-rust-ports-turns-over-the-measured-mirror).
  Attachment, outline and metadata turn tests take the Rust turns over the tsx-measured mirror;
  cost: not measured again on those TS plugins.
- [CU-C6a-D4](decisions/CU-C6a.md#cu-c6a-d4-generator-cases-for-the-new-plugin-code). New
  generator cases in six suites and harness support; cost: `page_model` reads the model twice, as TS does.
- [CU-C6a-D5](decisions/CU-C6a.md#cu-c6a-d5-the-armed-stamps-place-is-kept-as-the-callers-json).
  `ghostIn` is the caller's JSON; cost: no typed struct for CU-C6b and CU-C8 yet.
- [CU-C6a-D6](decisions/CU-C6a.md#cu-c6a-d6-work-left-for-cu-c6b-and-later-jobs). Form, signature,
  `today()`, FFI and evidence work left for CU-C6b and CU-C8; cost: 27 failures until then.

## CU-C6b

- [CU-C6b-D1](decisions/CU-C6b.md#cu-c6b-d1-the-day-of-signing-reads-the-devices-calendar-as-typescripts-absent-today-does).
  The day of signing reads the device's calendar through `ctx.clock.today()`, as TS's absent `today`; cost: `libc` and `windows-sys` in the kernel, the Windows path unbuilt.
- [CU-C6b-D2](decisions/CU-C6b.md#cu-c6b-d2-the-security-service-answers-fieldrights-in-the-kernel-contract).
  `fieldRights()` joins the kernel's security contract; cost: one more member every host answers.
- [CU-C6b-D3](decisions/CU-C6b.md#cu-c6b-d3-validatevalues-asks-whether-a-scratch-realm-can-be-minted-without-minting-one).
  `validateValues` asks for a scratch realm's presence without minting one; cost: one more actions host member.
- [CU-C6b-D4](decisions/CU-C6b.md#cu-c6b-d4-generator-cases-for-the-new-form-and-signature-code).
  `form-purposes.ts` (16 cases) and an image-field armed-mark case; cost: 17 more cases to regenerate.
- [CU-C6b-D5](decisions/CU-C6b.md#cu-c6b-d5-a-widgets-actions-are-read-in-annotation-core-and-a-submit-form-write-is-kept-as-written).
  Widget actions read in annotation-core; a `submit-form` write is kept as written; cost: its flags are not normalised.
- [CU-C6b-D6](decisions/CU-C6b.md#cu-c6b-d6-the-ffi-keeps-its-released-surface-until-cu-c8).
  The FFI keeps its released surface until CU-C8; cost: no native panel offers assignment or format meanwhile.
- [CU-C6b-D7](decisions/CU-C6b.md#cu-c6b-d7-the-evidence-archives-are-re-pinned-by-the-2026-11-27-sequence-and-the-catch-ups-new-cases-are-recorded).
  Evidence re-pinned by the 2026-11-27 sequence, the catch-up's 33 new cases recorded; cost: seven test files change.
- [CU-C6b-D8](decisions/CU-C6b.md#cu-c6b-d8-the-stamp-plugins-disarm-stays-).
  The stamp plugin's `disarm` stays `()` (CU-C6a-D1); cost: as there.
- [CU-C6b-D9](decisions/CU-C6b.md#cu-c6b-d9-work-left-for-cu-c8).
  Wrapper surface left for CU-C8, listed; cost: Swift, Kotlin and .NET lack the new calls until then.

## CU-C7

- [CU-C7-D1](decisions/CU-C7.md#cu-c7-d1-the-branch-fast-forwards-to-cu-c6bs-tip-there-is-no-plugins-tip-to-merge).
  The branch fast-forwards to `3cad9f3a5`; plugins is still `4fd07c5f4`, nothing to merge.
- [CU-C7-D2](decisions/CU-C7.md#cu-c7-d2-start-numbers-come-from-the-jobs-that-measured-them-where-they-did).
  Start numbers from CU-C2 and CU-C3 where they measured them; cost: the start column mixes three jobs' logs.
- [CU-C7-D3](decisions/CU-C7.md#cu-c7-d3-clippy-runs-on-the-11000-toolchain-in-its-own-target-directory).
  Clippy on 1.100.0 in its own target; cost: lints one patch behind the pin.
- [CU-C7-D4](decisions/CU-C7.md#cu-c7-d4-three-clippy-warnings-from-the-catch-ups-code-are-fixed).
  The catch-up's 3 clippy warnings fixed (`ff78b63a7`); no behaviour change.
- [CU-C7-D5](decisions/CU-C7.md#cu-c7-d5-epdf-webs-form_groups-test-speaks-the-field-assignment).
  `epdf-web`'s `form_groups` stub sends the field assignment (`11d2ab8fc`); test only.
- [CU-C7-D6](decisions/CU-C7.md#cu-c7-d6-a-lent-items-lentscene-reaches-javascript-as-the-scene).
  A lent item's `lentScene` answers its scene through `core-wasm` (`81ce0a512`), a gap older than the catch-up; cost: one closure per lent item in the render cache.
- [CU-C7-D7](decisions/CU-C7.md#cu-c7-d7-the-ui-checks-run-on-the-prepped-payload-not-the-rust-core-one).
  UI checks on the prepped payload, not the Rust-core one; cost: the browser's engine reads take the TypeScript fallback.
- [CU-C7-D8](decisions/CU-C7.md#cu-c7-d8-the-checks-press-and-type-in-the-viewer-and-use-the-viewers-handle-for-what-has-no-button).
  The checks press and type in the viewer and use its handle where the chrome has no button; cost: the signature panel's drawing pad is not exercised.
- [CU-C7-D9](decisions/CU-C7.md#cu-c7-d9-the-form-check-fixture-is-made-here).
  `required.pdf` made here for the form check; cost: one hand-written fixture.
- [CU-C7-D10](decisions/CU-C7.md#cu-c7-d10-the-starts-addon-row-is-rerun-through-a-shadow-root).
  The start's addon row rerun through a shadow root after CU-C8 repointed `/workspaces/wt/base/target`.
- [CU-C7-D11](decisions/CU-C7.md#cu-c7-d11-the-rust-viewers-typecheck-error-stays-as-at-the-start).
  The Rust viewer's `typecheck` error (`TS7016`, `#inline-transport`) stays, as at the start; it is upstream TS.
- [CU-C7-D12](decisions/CU-C7.md#cu-c7-d12-the-rust-coverage-record-is-regenerated).
  `rust-coverage.json` regenerated (`4f0ef3ad6`); cost: a 3,908-line generated diff, start not measured.

## CU-C8

- [CU-C8-D1](decisions/CU-C8.md#cu-c8-d1-a-worktree-a-target-dir-and-an-amd64-container-of-the-jobs-own-edits-come-in-from-a-host-worktree).
  Own worktree, `target-c8` and amd64 container `cu-c8-x64-1130`; edits synced from a host worktree;
  cost: one more target dir and container until CU-C11.
- [CU-C8-D2](decisions/CU-C8.md#cu-c8-d2-the-android-slices-are-built-locally-at-runtime-571ae44f4).
  Android slices built locally at `571ae44f4`; cost: the AAR uses slices only this machine has.
- [CU-C8-D3](decisions/CU-C8.md#cu-c8-d3-ffi-names-for-upstreams-new-members).
  `purposes`, `layer_mode`, `design_assignment`, and `set_field_image` for the plugin's
  `setButtonImage`; cost: a name upstream doesn't use.
- [CU-C8-D4](decisions/CU-C8.md#cu-c8-d4-the-assignment-crosses-as-a-three-case-enum-a-row-without-one-reads-as-unassigned).
  `FormFieldAssignment` replaces `for_anyone` everywhere (D-1), no shim; cost: D-1's source break.
- [CU-C8-D5](decisions/CU-C8.md#cu-c8-d5-the-settings-controls-are-typed-the-tools-setting-crosses-as-json).
  Assignment and format controls typed; `tools` as JSON; cost: `tools` untyped natively.
- [CU-C8-D6](decisions/CU-C8.md#cu-c8-d6-new-optional-members-of-output-records-get-uniffi-defaults).
  `RecordAccent.setting`, `AnnotationRecord.placeholder` and `.outline` default to `None`; cost: C#
  argument order differs from Rust's.
- [CU-C8-D7](decisions/CU-C8.md#cu-c8-d7-epdf-capi-needs-no-code). `epdf-capi` unchanged.
- [CU-C8-D8](decisions/CU-C8.md#cu-c8-d8-ten-form-members-get-coverage-rows-three-plugin-seams-are-excluded).
  Ten form coverage rows (Swift pending CU-C9), three seams and CU-C7's `page_items_with_scenes`
  excluded; cost: the Swift check still fails on the 7 members it fails on at `4fd07c5f4`.
- [CU-C8-D9](decisions/CU-C8.md#cu-c8-d9-three-epdf-web-tests-follow-the-catch-ups-rows).
  Stale `epdf-web` tests follow the catch-up's rows; `form_groups.rs` takes CU-C7's identical fix
  at the merge.
- [CU-C8-D10](decisions/CU-C8.md#cu-c8-d10-fmt-and-clippy-run-on-toolchain-11000). `fmt` and
  `clippy` on 1.100.0; cost: 1.100.0's lints.
- [CU-C8-D11](decisions/CU-C8.md#cu-c8-d11-the-net-engine-hash-moves-the-pin-does-not). The .NET
  engine hash moves, the pin stays for CU-C10.

## CU-C9

- [CU-C9-D1](decisions/CU-C9.md#cu-c9-d1-the-apple-slices-are-built-in-shell-from-a-clone-of-the-9472117ed-fork-tree).
  Apple slices built in shell at `571ae44f4` from a clone of the `9472117ed` fork tree; cost: the
  tested framework uses slices only this machine has.
- [CU-C9-D2](decisions/CU-C9.md#cu-c9-d2-swift-names-for-the-ten-form-calls). CU-C8's names for
  the ten calls, `assign(_:to:)`; cost: a label Kotlin and .NET don't have.
- [CU-C9-D3](decisions/CU-C9.md#cu-c9-d3-toolid-names-form-image-and-the-seven-signer-tools).
  `ToolID` names `form-image` and the seven signer tools; cost: eight more public constants.
- [CU-C9-D4](decisions/CU-C9.md#cu-c9-d4-the-base-runs-on-the-pinned-engine-the-head-on-the-local-framework-the-pin-stays).
  Base on the pinned engine, head on the local framework, the pin unchanged; cost: the package
  doesn't compile against its pin until CU-C10 publishes `apple-engine-ea2965b0e5754566`.
- [CU-C9-D5](decisions/CU-C9.md#cu-c9-d5-a-head-run-is-counted-when-all-three-destinations-pass-in-one-run).
  The head column is the third run, the first two kept; cost: two extra runs.
