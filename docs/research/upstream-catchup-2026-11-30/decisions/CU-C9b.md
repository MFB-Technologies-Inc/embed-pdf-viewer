# CU-C9b decisions: the whole-branch review's findings, and the final checks

Job CU-C9b of the 2026-11-30 catch-up. Ledger lines are in [`../decisions.md`](../decisions.md);
the results are in [`../reports/CU-C9b.md`](../reports/CU-C9b.md).

## CU-C9b-D1. A predicted submit reads as the engine reads it, checked against the prediction vector

Decision: `node_read_of` in `crates/plugins/annotation-core/src/engine/text.rs` gets a
`submit-form` arm that nests `url`, `fields` and every flag in `payload`, the flags through
`submit_flags_read_of`, a JSON port of `decodeSubmitFormFlags(encodeSubmitFormFlags(action))`
(`packages/engine/core/src/dto/PdfAction.ts:421-430`). It is a port, not a call into
`crates/epdf-engine/src/features/actions/write.rs`, because `epdf-annotation-core` builds for
wasm32 and `epdf-engine` links PDFium. Two tests hold it: `engine_cross_check.rs` in
`epdf-annotation-core` runs four submit writes through both copies, and
`a_widgets_written_actions_predict_as_the_prediction_vector_reads_them` in `epdf-plugin-form`
replays every `forms.updateWidget` that writes `actions` in
`tooling/engine-conformance/vectors/changes/form-prediction.json` (CU-C5's) through
`widget_after_patch`, the six submit cases among them. That test compares values, not member
order: the engine's read prints `subtype` second, while `nodeReadOf` prints it after the payload,
so a strict comparison fails on the JavaScript case in TypeScript too. No vector was regenerated:
no generator changed, and the plugin vectors hold no widget submit write.
Reason: the vector already records what the engine answers for the six writes; replaying it is
the cheapest check that the plugin predicts the same.
Cost: the plugin's prediction is held to the engine vector by one Rust test, not by `replay:check`
(CU-C6b's known gap stays).
Reverse: revert `1eb19a417` and `b5f518b9b`.

## CU-C9b-D2. The painter memo is keyed by the row's `Rc` and holds the row and field weakly

Decision: `Core::painter_in` (`crates/plugins/form/src/services/looks.rs`) takes the view's
`Rc<Value>` row and field and keeps one `Drawing` per row pointer in `Core::drawings`, handing
back the kept painter while `Weak::ptr_eq` holds for both, as `looks.ts:228-238` does with its
`WeakMap`. The painter's closure captures copies of the two values, not the `Rc`s. A ghost's row
and field (`tool_paint_of`) are new `Rc`s on every call, as the TypeScript's are new objects.
Reason: Rust has no ephemeron. A closure holding the row's `Rc` while the map holds the closure
would keep every row alive forever. The `Weak` holds keep a dead row's allocation, so a pointer is
never reused while its entry lives.
Cost: an entry whose row is gone stays until the next miss drops it (`retain` on insert), and a
miss copies the row and field once, as every call did before.
Reverse: revert `805731418`.

## CU-C9b-D3. `takes_image_of` uses the format module's `lone_script_of`

Decision: `engine.rs`'s own `lone_script_of` is deleted and `takes_image_of` calls
`engine/format.rs`'s, which already refused a root without a `next` array as
`packages/engine/core/src/forms/format.ts:173` does.
Reason: two copies of one TypeScript function had drifted once already.
Cost: none.
Reverse: revert `040b48f26`.

## CU-C9b-D4. Finding 4 is wrong: the TypeScript doesn't bump the cache sequence on open

Decision: no code change to `open_with`. Only the stale perf note at
`crates/epdf-engine/src/features/signature/reader.rs:240-241` is rewritten (`379699073`).
Reason: `DocumentSession.ts:245` is in `install`, not in an open. `openFromHandle`
(`DocumentSession.ts:176-189`) leaves `cacheSeqCounter` alone, and `fieldLocksOf`
(`packages/engine/services/src/features/forms/internal/signatureLocks.ts:20-36`) caches per
session and `cacheSeq` exactly as `DocumentSession::field_locks` does. Rust's `install`
(`crates/epdf-engine/src/session/document.rs`) already calls `invalidate_derived`. A session
closed and opened again could read the old locks in both implementations; bumping only in Rust
would be a new divergence.
Cost: none for parity. That shared reopen gap is upstream's.
Reverse: none needed.

## CU-C9b-D5. Finding 5 diverged: a draft the ghost's tool refuses now throws from the page items

Decision: `AnnotationLender::tool_paint_of` answers `Result<Option<LentPaint>, Error>`, and the
ghost's items, `list_page_items` and `page_items_with_scenes` pass the error on. The harness's
`listPageItems` throws it, and a scripted lender's throw reaches it the same way. The form's
`tool_paint_of` returns what `form_field_of_draft` refuses instead of `.ok()?`.
Reason: `toolPaintOf` (`packages/plugin/form/src/write/lending.ts:241-262`) calls
`formFieldOfDraft` with no `try`, and the ghost asks it inside `listPageItems`
(`packages/plugin/annotation/src/tools/ghost.ts:162`), so TypeScript throws there. It is
reachable: `checkField` (`packages/plugin/form/src/tools/definitions.ts:263-280`) checks a tool's
purpose, placeholder, format and `takesImage` but not its `groupId`, and `draftAssignment`
refuses an empty one. The new test uses that tool.
Cost: `list_page_items` and `page_items_with_scenes` change signature, and the trait method too.
No FFI crate calls them, so Kotlin, .NET and Swift are untouched; `core-wasm` reaches
`listPageItems` through the harness and now throws where TypeScript does.
Reverse: revert `e5a1a409e`.

## CU-C9b-D6. The first final run is discarded

Decision: the suite and the clippy run started at `b5f518b9b`'s parent were killed and rerun.
Reason: I checked out `51ce568a7` in the job's worktree for a few seconds, to hash the engine at
the old tip, while both ran there. Clippy then failed on `sharing.rs:628`, the old test against
the new source.
Cost: a second run of both.
Reverse: none needed.

## CU-C9b-D7. The worktree's `runtime-src` comes from the container's runtime clone

Decision: `git submodule update --init` with the submodule URL set to `/workspaces/runtime`,
which holds `571ae44f4`, before `freetype-src.sh`.
Reason: `prep.sh` failed at `freetype-src.sh` with no `runtime-src/DEPS`; a fresh worktree has no
submodule checkout.
Cost: none.
Reverse: none needed.

## CU-C9b-D8. Kotlin, .NET and Swift are not rerun on the new engines

Decision: no platform suite ran again. The final table keeps CU-C8's and CU-C9's rows, measured
on engines built from the sources before `1eb19a417`.
Reason: the brief reruns them only for an FFI change, and no FFI crate changed: no record, no
function, no wrapper. All three engine hashes moved (`ea2965b0e5754566` to `94e28771f5a881c0`,
`b22fb3ccbd1eac5f` to `7643382728463156`, `e2eb231ee87a0895` to `2447aa12b8d05a1f`), because they
cover the crates' sources.
Cost: the published engines will carry five behaviour changes no platform test has run against.
Needs the user: whether CU-C10 reruns the Kotlin JVM, .NET linux-arm64 and Swift suites on the
engines it builds.
Reverse: run them in CU-C10.
