# Browser bridge bugs Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md) and the index, [`2026-12-15-open-bugs.md`](2026-12-15-open-bugs.md).** The index holds the triage evidence and the decisions (D1 to D6) the tasks refer to.

**Goal:** A browser call behaves as upstream when its signal has already aborted, when its import options are not a plain object, and when `importValues()` or `finish()` gets an odd input.

**Architecture:** The bridge marks an already aborted signal on every member, not only two. One helper in `plugin-conformance` turns that mark into a fired `AbortSignal`, and every harness arm that takes a signal uses it, so each plugin refuses in upstream's order (rights first, then the cancel). The import, `importValues` and `finish` fixes are local to `rehydrate.ts` and `proxy.ts`.

**Tech Stack:** Rust (`plugin-conformance`, plugin harnesses, `epdf-web`), TypeScript (`packages/core-wasm`), vitest.

**Spec:** issues #101, #104, #110 and #102.

## Global Constraints

- Branch from `research/multi-platform-rust-core-impl-plugins` at `b187013aa9` or later. Line numbers are from that commit; find each site by its symbol.
- Node, Rust, Kotlin and .NET run in the dev container (amd64 for Kotlin). Only Swift runs on the host.
- The failing test comes first. Run it and see it fail for the stated reason.
- No stress or repeat runs on a laptop. They go through GitHub Actions.
- Commit by explicit path, one commit per task, no AI attribution. No push, merge or pull request without approval.
- One changeset per directly affected package. `platforms/**` changes go in the next release notes instead.
- `packages/**` outside `packages/core-wasm` is the reference and does not change in this plan.
- After a Rust change, rebuild with `pnpm --filter @embedpdf/core-wasm build:wasm` before vitest.
- Vector replay keeps its own `{"$abortSignal": name}` form: `pnpm --filter @embedpdf/tooling-plugin-conformance run replay:check` must stay green.

## Review Focus

1. A signal aborts after the call has started: today's behavior (the promise's `abort`) must stay as it is. Pinned in Task 2.
2. A user without the right calls with an aborted signal: the answer is upstream's, the refusal or the cancel, whichever it gives first. Pinned in Task 2.
3. An app passes an aborted signal with a custom `reason`. The reason reaches the rejection as upstream's does. Pinned in Task 1.
4. `openAll()` and `unlock()` with an aborted signal. Pinned in Task 3.
5. `importValues()` called while the fields still load, followed by `setValue()`. Pinned in Task 5.

## Test harness for this plan

Tasks 2 to 6 compare two kernels. Create `packages/core-wasm/test/support/both-kernels.ts` in Task 2:

```ts
/** The Rust kernel behind the bridge, or upstream's TypeScript kernel, over one local engine. */
export type Which = 'rust' | 'ts';
/** A started kernel with interaction, annotation, form, history, metadata and signature. */
export function bootKernel(which: Which, engine: Engine): Promise<Kernel>;
/** How a call ended. `sync: true` when it threw instead of returning a promise. */
export interface Ended { ok: boolean; code?: string; message?: string; sync?: boolean; value?: unknown }
export function ended(call: () => unknown): Promise<Ended>;
```

For `'ts'`, take `createKernel` from `@embedpdf/core` and the plugins from `@embedpdf/plugin-*`. Build the form fixture as `packages/core-wasm/test/literal-keys.test.ts` does.

### Task 1: The bridge marks any already aborted signal

**Files:**
- Modify: `packages/core-wasm/src/proxy.ts:289-291` (`SIGNAL_ARG`) and `:1129-1145` (`preAbortedSignalArgs`)
- Modify: `crates/plugin-conformance/src/harness.rs`
- Test: `crates/plugin-conformance/src/harness.rs` (unit tests)

**Interfaces:**
- Produces, Rust: `pub fn with_call_signal<T: Clone + 'static>(options: Option<&Value>, run: impl FnOnce(AbortSignal) -> Promise<T>) -> Promise<T>`. The signal has fired already when `options.signal.$signal.aborted` is `true`, with its `reason`. The returned promise's `abort` fires it later.
- Produces, TypeScript: `preAbortedSignalArgs(args: unknown[]): unknown[] | undefined`, with no member name and no table.

- [ ] **Step 1: Write the failing Rust tests** `a_marked_signal_has_fired_before_the_call_runs` (inside `run`, `signal.aborted()` is `true` and its reason is `json!("why")`), `an_unmarked_signal_fires_with_the_promise` (`aborted()` is `false` in `run`, `true` after `promise.abort(None)`), and `no_options_is_a_live_signal`.
- [ ] **Step 2: Run** `cargo test -p plugin-conformance with_call_signal`. Expected: does not compile, `with_call_signal` not found.
- [ ] **Step 3: Implement `with_call_signal`** from `signal_of` in `crates/plugins/signature/src/harness.rs:532`, then make that file's four `signal_of` call sites and the form harness's `with_own_signal` (`crates/plugins/form/src/harness/mod.rs:204`) use it. Delete both old helpers.
- [ ] **Step 4: Drop the table.** `preAbortedSignalArgs` returns a copy of `args` in which each top-level argument that is an object holding an aborted `AbortSignal` in `signal` has that signal replaced by `abortedSignal(reason)`. Copy with a spread, as now. `sign` keeps its own path.
- [ ] **Step 5: Keep unconverted arms safe.** Until Task 2 lands, the mark would reach the plugin as data. So Tasks 1 and 2 land in one merge, and Step 4 is committed with Task 2.
- [ ] **Step 6: Run** `cargo test -p plugin-conformance -p epdf-plugin-signature -p epdf-plugin-form`. Expected: PASS. Commit the Rust part: `refactor(harness): one helper gives a call its signal`.

### Task 2: Every harness arm passes the caller's signal

**Files:**
- Modify: `crates/plugins/{annotation,form}/src/harness/mod.rs` and `crates/plugins/{i18n,link,measurement,metadata,page-edit,redaction,search,selection,attachment,outline,render,stamp,signature}/src/harness.rs`
- Modify: `packages/core-wasm/src/proxy.ts` (Task 1, Step 4)
- Create: `packages/core-wasm/test/support/both-kernels.ts`, `packages/core-wasm/test/aborted-signal.test.ts`

**Interfaces:**
- Consumes: `with_call_signal` from Task 1.

- [ ] **Step 1: Write the inventory.** In the test file, `const CALLS: { plugin: string; member: string; args: (signal: AbortSignal) => unknown[] }[]`, one row per promise-returning member whose upstream contract takes `OperationOptions` (`git grep -n OperationOptions -- 'packages/plugin/*/src/contract*'` gives 149 lines, imports excluded). Include the annotation facets (`selection`, `draft`, `text`, `stamps`, `links`, `comments`). A member that can't be set up in this fixture goes in `SKIPPED: Record<string, string>` with its reason, and a test fails when a contract member is in neither.
- [ ] **Step 2: Write the failing test** `'%s.%s with a signal that has already aborted ends as upstream'`: run each row on both kernels with `AbortSignal.abort('why')`, and `expect(rust).toEqual(ts)` on `{ ok, code, sync }`. Then `expect(downloadOf(rustKernel))` has the same form values, annotation count and metadata as before the call.
- [ ] **Step 3: Add** `'a user without the right gets the same refusal'` (scope `['doc.open', 'doc.render']`, `form.setValue` and `annotation.delete`) and `'a signal that aborts after the call started ends as before'` (`form.duplicate`, rejects `operation-cancelled`).
- [ ] **Step 4: Run** `npx vitest run test/aborted-signal.test.ts` in `packages/core-wasm`. Expected: FAIL for at least `form.setValue`, `form.importValues`, `form.reset` and `metadata.update`, which resolve.
- [ ] **Step 5: Convert the arms.** Replace each `None` or `none()` signal with `with_call_signal(arg(args, n), |signal| ...)`, `n` being the options' index in the upstream contract. Pass options to the capability through `without_signal` where it forwards them to the engine. `outline`, `render` and `stamp` also read `$abortSignal` for replay: keep that and fall back to the mark.
- [ ] **Step 6: Rebuild and run** the new test, the whole `core-wasm` suite, `cargo test` for each changed crate, and `replay:check`. Expected: PASS.
- [ ] **Step 7: Commit** `fix(core-wasm,harness): a call whose signal has already aborted does nothing, as upstream`.

### Task 3: `documents.open()`, `openAll()` and `unlock()` take the signal

**Files:**
- Modify: `crates/plugin-conformance/src/scenario.rs:158-185` (the `open`, `openAll` and unlock arms)
- Test: `packages/core-wasm/test/aborted-signal.test.ts`

- [ ] **Step 1: Write failing tests.** `open` with an aborted signal rejects `operation-cancelled`, and `kernel.documents.list()` is empty. A signal aborted while the open runs rejects the same way and leaves no document. `openAll` and `unlock` end as upstream does.
- [ ] **Step 2: Run them.** Expected: the first fails because `open` resolves.
- [ ] **Step 3: Use `docs.open_with_signal(source, options, signal)`** (`crates/epdf-kernel/src/kernel.rs:2773`) through `with_call_signal`, and `unlock_with_signal` for the unlock. Both exist and the native host already uses them.
- [ ] **Step 4: Run** the test file and `cargo test -p plugin-conformance -p epdf-kernel`. Expected: PASS. Commit `fix(core-wasm): an aborted signal cancels documents.open()`.

### Task 4: Imports copy their options once (#104)

**Files:**
- Modify: `packages/core-wasm/src/rehydrate.ts:337-362` (`PREPARE`)
- Test: `packages/core-wasm/test/import-options.test.ts`

- [ ] **Step 1: Write failing tests**, each on both kernels. `'undo takes back an import whose options are a class instance'`: with `new (class { get z() { return 1; } })()`, the annotation count goes 0, 1, and 0 after `history.undo()`. `'an attribution getter that answers once is kept'`: for `{ get attribution() }` answering `'session'` once, the engine receives `'session'`. The same two for `form.import`, checking the `opId` the engine receives.
- [ ] **Step 2: Run them.** Expected: the first leaves 1 annotation after the undo.
- [ ] **Step 3: Add an `import` entry to `PREPARE`**: `([bundle, options, ...rest]) => [bundle, isObject(options) ? { ...options } : options, ...rest]`. Upstream reads the own enumerable members with a spread too (`packages/plugin/annotation/src/write/crud.ts:287`).
- [ ] **Step 4: Run** the file. Expected: PASS. Commit `fix(core-wasm): an import reads its options once, as upstream`.

### Task 5: `importValues()` answers as upstream (#110)

**Files:**
- Modify: `packages/core-wasm/src/proxy.ts:896-920`, `crates/plugins/form/src/harness/mod.rs:427`
- Test: `packages/core-wasm/test/import-values.test.ts`

- [ ] **Step 1: Write failing tests**, with upstream's kernel as the expected value: `{ plain: undefined, nope: 'q' }` lists both names in `skipped`, `plain` with `a text field can't take this value`; `null` rejects with a `TypeError`; a getter that throws `boom` rejects and does not throw; `importValues({ $undefined: true, plain: 'c' })` then `setValue(plain, 'd')` while the fields load leaves `d`.
- [ ] **Step 2: Run them.** Expected: all four fail.
- [ ] **Step 3: Send the map as entries.** The bridge passes `[[name, value], ...]` with `null` standing for `undefined` in a third element, `[name, null, true]`. The harness arm builds the map from that, so no name is ever read as a mark, and the `$undefined` case in `proxy.ts` goes. Wrap the bridge's read in a promise so a throw rejects.
- [ ] **Step 4: Run** this file and `literal-keys.test.ts`. Expected: PASS. Commit `fix(core-wasm): importValues() skips, refuses and rejects as upstream`.

### Task 6: `finish()` refuses a limit it would drop (#102, decision D2)

**Files:**
- Modify: `packages/core-wasm/src/rehydrate.ts:327-338` (`finishOptions`), `packages/core-wasm/src/proxy.ts:182` (`SIGNS`)
- Modify: `packages/core-wasm/test/signature-input-shapes.test.ts`

- [ ] **Step 1: Write failing tests.** For `certify` and `lock`, each inherited and non-enumerable: `finish()` rejects `invalid-input` with ``finish() can't read `certify`: pass it as an own enumerable member`` (or `lock`), and the document has no signature. `finish({ signer: { name: 'x', signedAt: new Date(NaN) } })` returns a promise that rejects with the error `sign()` gives for the same signer, and does not throw. `certify: undefined` as an inherited member is not refused.
- [ ] **Step 2: Run them.** Expected: the first four sign the document, and the fifth throws `RangeError: Invalid time value` synchronously.
- [ ] **Step 3: Implement.** In `finishOptions`, throw when `options[name] !== undefined` and `name` is not an own enumerable member. Add `'finish'` to `SIGNS`, which turns a throw into a rejection; check that the annotation plugin's `finish()` still returns what it did. Change the existing test that pins the silent drop, and say in its comment that this differs from upstream.
- [ ] **Step 4: Run** the file. Expected: PASS. Commit `fix(core-wasm): finish() refuses a certify or lock it would drop`.
