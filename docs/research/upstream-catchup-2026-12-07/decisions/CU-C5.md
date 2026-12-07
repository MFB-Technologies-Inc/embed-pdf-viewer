# CU-C5 decisions

Decisions made while porting #1211 into `epdf-kernel` and `epdf-plugin-signature`. None adds a
Rust-only divergence. One is a question for the user (CU-C5-D5).

## CU-C5-D1. The lifetime race is `cancellable::race`; `cancellable` keeps three arguments

Decision: `crates/epdf-kernel/src/cancellable.rs` gains `race(capability, signal, task, lifetime)`,
upstream's four-argument `cancellable` (`packages/core/main/src/cancellable.ts`). `cancellable`
stays the three-argument call and passes `None` for the lifetime.
Reason: at `d54fb0a04`, 282 lines in 69 files outside the kernel call `cancellable` with three arguments.
Behaviour is upstream's in both: the race stops at most once, and its promise carries an `abort`
member, so a race nested in another passes a cancel through.
Cost: every `cancellable` with a signal now returns a promise with an `abort` member
(`has_abort()` true), as TypeScript's `Object.assign(raced, { abort })` does. No vector or test
changed with it (`cargo test --workspace`, `replay:check`).
Reverse: fold `race` back into `cancellable` with an `Option<AbortSignal>` fourth argument.

## CU-C5-D2. `is_open` and `while_open` live on `ControllerContext`

Decision: `ControllerContext::is_open()` and `ControllerContext::while_open(task)` in
`crates/epdf-kernel/src/plugin.rs`. The crate-private `SessionView` trait gains `closing()`, which
`Session` answers from `Phase::Closing`.
Reason: the Rust `ControllerContext` is the TypeScript `PluginContext` that `create` receives, and
it already holds the lifetime, the lease and the session. No public trait changes, so `epdf-web`,
`epdf-uniffi`, `epdf-capi` and `packages/core-wasm` compile unchanged. Upstream's
`packages/core/main/src/testing.ts` half has no Rust counterpart: the Rust kernel has no
`createTestContext`.
Cost: none.
Reverse: revert `a623dc483`.

## CU-C5-D3. The plugin's validation tests replace the validator through the `harness` feature

Decision: `harness::replace_validator` puts a test's validator in the place of
`validate_signatures` on one thread (`crates/plugins/signature/src/sync/validation.rs`), and
`harness::validate_now` starts one of the plugin's own judgements. `tests/validation.rs` runs the
whole plugin on a kernel over the fake engine (case `nothing-signed-reads`, so the load starts no
judgement) and closes with `documents.close('a')`.
Reason: upstream's tests replace `validateSignatures` with `vi.mock` and drive `createValidation`
over a test context. The seam is the Rust form of the mock, compiled only with `harness`, which a
shipping host turns off. The tests also check the kernel's reports, which upstream's unit tests
don't: a state write after the close would be one.
Cost: one thread-local read per judgement in a `harness` build.
Reverse: drop the seam and `tests/validation.rs`.

## CU-C5-D4. `validation.integration.test.ts` is two vectors and the unit tests, not a real-engine test

Decision: the four integration tests have no Rust test of their own. Two new signature-plugin
cases, `close-during-the-plugins-own-judgement` and `close-overtakes-validate`, close the document
while a judgement waits for a deferred `signatures.analyze`; the unit tests cover a close while the
validator waits on something that isn't the engine, and a store subscriber that closes as the
verdicts land.
Reason: upstream's integration tests sign on a real engine with a live test signer and hold the
trust anchors. The signature crate's tests run on the fake engine, and a plugin vector whose
validation reads a CMS depends on WebCrypto's thread pool (the header of
`tooling/plugin-conformance/src/suites/signature-plugin.ts`). The 2026-12-01 run made
`finish.integration.test.ts` generator cases the same way.
Cost: no Rust test drives the real `validate_signatures` with a trust port that waits. The close
reaches it through the same `while_open` race the unit tests pin.
Reverse: a Rust test over the `validation-info-added` engine with a pending `anchors` port.

## CU-C5-D5. Question: the browser's init-only JS plugins get neither `isOpen` nor `whileOpen`

Decision: nothing added to the JS plugin context `packages/core-wasm/src/kernel.ts` builds
(`makeContext`). Asked of the user.
Reason: the brief says a wrapper that defines plugins in its own language is a question, not a
change. `core-wasm` runs init-only TypeScript plugins with a reduced context that already lacks
`cancellable`, `latest` and `doc`. Upstream gives `init` the full context, so an app plugin that
calls `ctx.isOpen()` there throws "is not a function" in the Rust viewer.
Cost of adding them: `isOpen` needs the instance's close state across the bridge; `whileOpen` can be
a race on the document's close in JavaScript. Neither is needed by any plugin this repo ships.
Reverse: n/a.

## CU-C5-D6. The two vectors cover part of CU-C6's coverage list

Decision: kept in CU-C5.
Reason: they are the harness proof the brief asks for ("a validation settling after close
publishes nothing in the harness"). They reach `packages/plugin/signature/src/sync/validation.ts`'s
background exits for a closed document, which CU-C3's gap list gave CU-C6 (`:100-101`). `:73-78`,
`validate()` after a close it didn't wait for, is still CU-C6's.
Cost: CU-C6 re-measures before writing cases for those lines.
Reverse: n/a.
