# Browser harness: abort for sign, duplicate and repeat, and i18n settings (implementation plan)

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development (recommended) or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.
>
> **Before starting, read [`docs/conventions/agent-workflow.md`](../../conventions/agent-workflow.md).** It holds the rules every task here assumes: node tooling never runs on the host; Rust, Kotlin and .NET run in the dev container (amd64 for Android); Swift and Xcode run on the host; no `git stash`, explicit-path commits, no push, merge or PR without the maintainer's approval; no AI attribution. Agents without `superpowers:` skills follow its "Executing a plan" section.

**Goal:** A browser app on the Rust kernel can cancel `signature.sign`, `form.duplicate`, `form.duplicateWidgets` and `form.repeat` with an `AbortSignal`, and can read, write and hear i18n settings, through the capability and through `kernel.settingsOf(I18nToken)`, with each locale loader a function.

**Architecture:** The proxy (`packages/core-wasm/src/proxy.ts:893-904`) takes a caller's `signal` out of the arguments and calls `abort_promise` on the returned promise instead. Each harness arm therefore makes an `AbortSignal` of its own, passes it to the capability, and returns the promise with `.with_abort(...)` firing that signal, as `finish` does since `c842b0598` (`crates/plugins/signature/src/harness.rs:587-593`). For i18n, the harness prints settings with each loader as a reusable `{"$ref": n, "reusable": true}`, one ref per loader, the way `crates/plugins/annotation/src/harness/mod.rs:287-337` hands out a stamp preview, and wires `onSettingsChanged` to `I18nCapability::on_settings_changed`. `kernel.settingsOf(token)` reads the settings store's raw JSON (`crates/epdf-web/src/exports.rs:520-528`), where an i18n loader is a `{"$i18nLoader": n}` handle; a new opt-in `HarnessPlugin` hook lets the i18n harness answer that path with the same JSON as its `getSettings` member, and take writes through its own config reader, and `packages/core-wasm/src/kernel.ts` decodes the answer so the refs become functions.

**Tech Stack:** Rust (`epdf-plugin-signature`, `epdf-plugin-form`, `epdf-plugin-i18n`, `plugin-conformance`), `wasm-bindgen-test` in `crates/epdf-web/tests`, vitest in `packages/core-wasm`.

**Spec:** https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/79 and https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/81 (bodies saved for this run in the session scratchpad as `issues/79.json` and `issues/81.json`).

## Global Constraints

- No TypeScript behavior changes under `packages/**`; that tree is the upstream reference. `packages/core-wasm` is port code and may change: this plan adds a test there and changes `packages/core-wasm/src/kernel.ts` (Task 4). Nothing else under `packages/**` changes.
- Node, pnpm and npm never run on the Mac host. Run them in the repo's `.devcontainer` (`docker exec -w /workspaces/embed-pdf-viewer embed-pdf bash -lc '<command>'`, or the job container checked out on this branch). Rust tests also run in the devcontainer.
- `epdf-web` wasm tests: `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown`. Without `--test <name>`, the lib target reports "no tests to run!" and exits non-zero; only the integration binaries matter. This plan always passes `--test form_repeat`.
- `core-wasm` vitest suites need the wasm payload: run `pnpm --filter @embedpdf/core-wasm build:wasm` after any Rust change before running them.
- `cargo fmt -p <crate>` only, never a workspace-wide `cargo fmt`. Revert any reformatting of lines the task did not touch.
- Commits carry no AI attribution and no `Co-Authored-By` trailer. Commit messages follow the repo's `type(scope): summary` form (see `git show c842b0598`).
- Changesets: none required. Every changed file is under `crates/**` (no npm package) or `packages/core-wasm` (`"private": true` in `packages/core-wasm/package.json:3`); `.agents/skills/embedpdf-changesets/SKILL.md` skips private packages and tests. Record that reason in the PR body.
- Doc and comment prose: no em dashes.
- Every line number cited, in comments, commits or the PR, carries its file path.

## Review Focus

1. A loader replaced under the same code (`updateSettings({ loaders: { nl: other } })`): `getSettings().loaders.nl` must call `other`. A bare `{"$ref": n}` would let the proxy's answer reuse (`packages/core-wasm/src/proxy.ts:912-926`, which blanks bare ref ids) hand back the old function. Pinned by Task 3's test.
2. A loader that throws synchronously, called through `getSettings().loaders.<code>()`: the call throws, as the TypeScript `loader()` does, rather than answering a rejected promise. Pinned by Task 3's test.
3. Default settings (`i18nPlugin()` with no config): `getSettings()` is `{ locale: null, fallbackLocale: 'en', locales: [], loaders: {} }`, with `loaders` present and empty. Pinned by Task 3's test.
4. Conformance replay order: `.with_abort(...)` makes the arm's promise an `AbortablePromise`, which `await` adopts with two extra turns (`crates/epdf-kernel/src/rt.rs:596-601`). A vector that awaits `sign`, `duplicate`, `duplicateWidgets` or `repeat` next to an event could reorder. Pinned by running the `conformance` suites of `epdf-plugin-signature` and `epdf-plugin-form` in Tasks 1 and 2.
5. `duplicate`, `duplicateWidgets` and `repeat` cancelled while the engine is answering: upstream rejects `operation-cancelled` but the staged change still reaches the engine. The port must match, not invent a rollback. Pinned by Task 2's tests asserting the op was applied; see "Issue #79 versus upstream" under Task 2 for the receipts.

---

### Task 1: `signature.sign` honors the caller's abort

**Files:**
- Modify: `crates/plugins/signature/src/harness.rs` (the `"sign"` arm at `crates/plugins/signature/src/harness.rs:557`)
- Test: `crates/epdf-web/tests/form_repeat.rs`

**Interfaces:**
- Consumes: `SignatureCapability::sign(&self, input: SignFieldInput, options: OperationOptions) -> Promise<Value>` (`crates/plugins/signature/src/write/sign.rs:393`); `OperationOptions { signal: Option<AbortSignal> }` (`crates/plugins/signature/src/contract.rs:180-182`); `Promise::with_abort` (`crates/epdf-kernel/src/rt.rs:598`).
- Produces (test helpers in `crates/epdf-web/tests/form_repeat.rs`, used by Task 2):
  - `fn engine_calls() -> Vec<String>` (exists).
  - `async fn run_until(asked: &js_sys::Promise, call: &js_sys::Promise)`: the `Promise.race` block lifted out of `a_finish_aborted_while_the_key_is_asked_for_seals_nothing`; panics with what `call` settled to if it settles first.
  - `async fn settled_within_two_seconds(call: &js_sys::Promise) -> Value`: the second `Promise.race` block lifted out of the same test; answers `{resolved}`, `{rejected}` or `{pending: true}`.
  - `fn asked(name: &str) -> js_sys::Promise`: a promise that `globalThis[name]()` resolves (the `keyAsked` setup, generalized).

- [ ] **Step 1: Lift the helpers and write the failing test**

Move the two race blocks and the `asked` promise out of `a_finish_aborted_while_the_key_is_asked_for_seals_nothing` into the helpers above; that test keeps its assertions unchanged. Add:

```rust
/// `sign` as `finish`: cancelled while its key function asks, it rejects
/// `operation-cancelled` and signs nothing, even when the key arrives.
#[wasm_bindgen_test]
async fn a_sign_aborted_while_the_key_is_asked_for_seals_nothing() {
    let log = js_sys::Array::new();
    let (kernel, _, signature) = kernel_with(&log, true).await;
    settle(&kernel, &signature, "refresh", json!([])).await;
    js_sys::Reflect::set(&js_sys::global(), &"holdKey".into(), &true.into()).unwrap();
    let key_asked = asked("keyAsked");
    let from = engine_calls().len();
    let outcome = invoke(&kernel, &signature, "sign",
        json!([{ "field": field(2), "signingKey": { "$fn": "js:pin" } }]));
    let id = outcome["promise"].as_u64().unwrap_or_else(|| panic!("sign: {outcome}")) as u32;
    let promise = kernel.promise(id).unwrap();
    run_until(&key_asked, &promise).await;
    kernel.abort_promise(id, None).unwrap();
    // answer the key with the same port the finish test uses
    let settled = settled_within_two_seconds(&promise).await;
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    let calls = engine_calls()[from..].to_vec();
    assert!(calls.iter().all(|p| p == "signatures.list" || !p.starts_with("signatures.")),
        "nothing prepared or signed: {calls:?}");
    assert!(applied().is_empty(), "{:?}", applied());
}
```

Update the module doc at `crates/epdf-web/tests/form_repeat.rs:1-5` to name `sign` alongside `finish`.

- [ ] **Step 2: Run it to verify it fails**

Run: `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test form_repeat -- a_sign_aborted`
Expected: FAIL on the `operation-cancelled` assertion (the sign goes on once the key arrives), or on "nothing prepared or signed". If it fails in `run_until` with "settled before it asked for the key", the input is wrong, not the arm: fix the input (for example give `mark`) until the key is asked.

- [ ] **Step 3: Give the `sign` arm its own signal**

In the `"sign"` arm, build `SignFieldInput` first with `sign_input(&field(), h)?`, then `let signal = AbortSignal::new();`, call `cap.sign(input, OperationOptions { signal: Some(signal.clone()) })` and return it with `.with_abort(move |reason| signal.abort(Error::abort(reason)))`, as the `"finish"` arm at `crates/plugins/signature/src/harness.rs:587-593` does. `AbortSignal` is already imported (`crates/plugins/signature/src/harness.rs:27`).

- [ ] **Step 4: Run the test and the signature suites**

Run: the Step 2 command without the filter.
Expected: every `form_repeat` test passes, including `a_finish_aborted_while_the_key_is_asked_for_seals_nothing`.

Run: `cargo test -p epdf-plugin-signature --test conformance --test behavior`
Expected: `test result: ok` for both (Review Focus 4).

- [ ] **Step 5: Format, lint, commit**

Run: `cargo fmt -p epdf-plugin-signature -p epdf-web && cargo clippy -p epdf-plugin-signature --all-targets -- -D warnings`
Expected: no diff outside the touched lines; no warnings.

```bash
git add crates/plugins/signature/src/harness.rs crates/epdf-web/tests/form_repeat.rs
git commit -m "fix(signature-harness): a browser sign() aborted by its caller seals nothing"
```

### Task 2: `form.duplicate`, `form.duplicateWidgets` and `form.repeat` honor the caller's abort

**Files:**
- Modify: `crates/plugins/form/src/harness/mod.rs` (arms at `crates/plugins/form/src/harness/mod.rs:444-448`, `crates/plugins/form/src/harness/mod.rs:449-453` and `crates/plugins/form/src/harness/mod.rs:454-463`)
- Test: `crates/epdf-web/tests/form_repeat.rs`

**Issue #79 versus upstream (decided 2026-12-02: match upstream).** Issue #79 asks each test to expect `operation-cancelled` "and no change". For these three verbs upstream does not give "no change": it stages the change first and only then waits on the signal, and `change.result` carries no abort, so a cancel rejects the call while the op still reaches the engine. The receipts:

- `duplicate`: `packages/plugin/form/src/write/fields.ts:319-323` stages `forms.copy`, then awaits `answer(change, options)`, which is `ctx.cancellable(options?.signal, change.result)` at `packages/plugin/form/src/write/fields.ts:173-183`.
- `duplicateWidgets`: `packages/plugin/form/src/write/fields.ts:331` stages, then `packages/plugin/form/src/write/fields.ts:334` awaits `ctx.cancellable(options.signal, change.result)`.
- `repeat`: `packages/plugin/form/src/write/fields.ts:380-385` stages `forms.repeat`, then `packages/plugin/form/src/write/fields.ts:386` awaits `answer(change, options)`.
- `packages/core/main/src/cancellable.ts:13-43` rejects on abort and calls `task.abort?.(...)`, which a plain `change.result` does not have.

The tests below therefore assert both the rejection and that the op was applied. `sign` (Task 1) differs: its seal checks the signal before it writes (`crates/plugins/signature/src/write/sign.rs:372-374`), so there "no change" holds. The PR body quotes this section.

**Interfaces:**
- Consumes: Task 1's `asked`, `run_until`, `settled_within_two_seconds`; `FormCapability::duplicate(&self, refs: Vec<Value>, options: Value, signal: Option<AbortSignal>) -> Promise<Value>` (`crates/plugins/form/src/write/fields.rs:188`); `FormCapability::duplicate_widgets(&self, refs: Vec<Value>, options: Value, signal: Option<AbortSignal>) -> Promise<Value>` (`crates/plugins/form/src/write/fields.rs:250`); `FormCapability::repeat(&self, reference: Value, options: Value, signal: Option<AbortSignal>) -> Promise<Value>` (`crates/plugins/form/src/write/fields.rs:295`).
- Produces: `fn with_own_signal(run: impl FnOnce(Option<AbortSignal>) -> Promise<Value>) -> Outcome` in `crates/plugins/form/src/harness/mod.rs`, next to `without_signal` (`crates/plugins/form/src/harness/mod.rs:194`). Doc comment: the proxy takes a caller's `signal` out and aborts the returned promise instead, so the verb gets a signal of the harness's own that this abort fires.

- [ ] **Step 1: Extend the stub engine**

In `STUB_ENGINE` (`crates/epdf-web/tests/form_repeat.rs:24-94`): while `globalThis.holdApply === true`, `apply` records the ops as now, then answers a promise that `globalThis.answerApply` resolves, calling `globalThis.applyAsked()` first. Add `objectNumbers.reserve`, `heldObjectNumbers()` and `takeObjectNumber()` as `crates/epdf-web/tests/picture_buttons.rs:51-74` has them, numbers from 20 up, so `duplicate` of field 1 and `duplicateWidgets` of widget 101 get their numbers. `kernel_with` resets `holdApply` to `false`. Update the stub's doc comment to say both.

- [ ] **Step 2: Write the failing tests**

```rust
/// A repeat cancelled while the engine answers rejects `operation-cancelled`.
/// The op already went, as upstream's `answer` lets it
/// (`packages/plugin/form/src/write/fields.ts:173-183`).
#[wasm_bindgen_test]
async fn a_repeat_aborted_while_the_engine_answers_rejects_cancelled() {
    // form_kernel; holdApply = true; apply_asked = asked("applyAsked");
    // invoke "repeat" [field(1), { "pages": "all", "as": "boxes" }];
    // run_until(&apply_asked, &promise); abort_promise(id, None);
    // call globalThis.answerApply with the held answer (the stub's own forms.repeat answer);
    // settled = settled_within_two_seconds(&promise)
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    assert_eq!(applied().len(), 1, "the op still reached the engine");
}

#[wasm_bindgen_test]
async fn a_duplicate_aborted_while_the_engine_answers_rejects_cancelled() {
    // the same, with "duplicate" [[field(1)], {}]
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    assert_eq!(applied()[0]["type"], "forms.copy");
}

#[wasm_bindgen_test]
async fn a_widget_duplicate_aborted_while_the_engine_answers_rejects_cancelled() {
    // the same, with "duplicateWidgets" [[widget ref of 101 on page 1], {}]
    assert_eq!(settled["rejected"]["$error"]["code"], "operation-cancelled", "{settled}");
    assert!(!applied().is_empty(), "the copy still reached the engine");
}
```

The held `apply` resolves with what it would have answered unheld, so the answer is the only thing that differs from the unheld path. Each test's doc comment cites its upstream line from "Issue #79 versus upstream" above.

- [ ] **Step 3: Run them to verify they fail**

Run: `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test form_repeat -- aborted_while_the_engine`
Expected: all three FAIL on the `operation-cancelled` assertion, `settled` showing `{"resolved": ...}`.

- [ ] **Step 4: Route the three arms through `with_own_signal`**

`"duplicate"` becomes `with_own_signal(|signal| cap.duplicate(refs, options, signal))`, `"duplicateWidgets"` the same with `cap.duplicate_widgets(refs, options, signal)`, `"repeat"` the same with `cap.repeat(value(args, 0), options, signal)`. `with_own_signal` makes `AbortSignal::new()`, passes `Some(signal.clone())`, and returns `Outcome::Promise(promise.with_abort(move |reason| signal.abort(Error::abort(reason))))`. Import `epdf_kernel::signal::AbortSignal`. Keep `without_signal` on the options: a vector's `signal` member is still the caller's, not the harness's.

- [ ] **Step 5: Run the tests and the form suites**

Run: the Step 3 command without the filter.
Expected: every `form_repeat` test passes.

Run: `cargo test -p epdf-plugin-form --test conformance --test behavior`
Expected: `test result: ok` for both (Review Focus 4).

- [ ] **Step 6: Format, lint, commit**

Run: `cargo fmt -p epdf-plugin-form -p epdf-web && cargo clippy -p epdf-plugin-form --all-targets -- -D warnings`
Expected: no diff outside the touched lines; no warnings.

```bash
git add crates/plugins/form/src/harness/mod.rs crates/epdf-web/tests/form_repeat.rs
git commit -m "fix(form-harness): a browser duplicate(), duplicateWidgets() or repeat() aborted by its caller rejects cancelled"
```

### Task 3: i18n `getSettings` and `onSettingsChanged` answer in the browser

**Files:**
- Modify: `crates/plugins/i18n/src/harness.rs` (the throwing arm at `crates/plugins/i18n/src/harness.rs:284-289`)
- Modify: `crates/plugins/i18n/README.md:83-85` (that paragraph only, including its stale `getTranslator` claim)
- Create: `packages/core-wasm/test/i18n-settings.test.ts`

**Interfaces:**
- Consumes: `I18nCapability::get_settings(&self) -> Rc<I18nSettings>` (`crates/plugins/i18n/src/controller.rs:178`); `I18nCapability::on_settings_changed(&self, listener: impl Fn(&I18nSettingsChanged) -> Result<(), Error> + 'static) -> Unsubscribe` (`crates/plugins/i18n/src/controller.rs:204`); `I18nSettings` (`crates/plugins/i18n/src/contract.rs:79-91`); `LocaleLoader = Rc<dyn Fn() -> Result<Promise<Locale>, Error>>` (`crates/plugins/i18n/src/contract.rs:67`); `Harness::is_live`, `Harness::register_fn`, `Harness::ref_was_released` (`crates/plugin-conformance/src/harness.rs:336`, `crates/plugin-conformance/src/harness.rs:380`, `crates/plugin-conformance/src/harness.rs:461`).
- Produces, in `crates/plugins/i18n/src/harness.rs`:
  - `fn settings_json(settings: &I18nSettings, h: &Harness) -> Value`: `{ locale, fallbackLocale, locales, loaders }` in that order (`packages/plugin/i18n/src/contract.ts:67-89`); `locale` is `null` for `None`; `loaders` keeps the record's order, each value `loader_ref(h, loader)`.
  - `fn loader_ref(h: &Harness, loader: &LocaleLoader) -> Value`: on a scripted harness, a fresh `h.register_fn`. On a live one, `{"$ref": id, "reusable": true}`, the same id while the same `Rc` (by `Rc::ptr_eq`) is asked for again and `!h.ref_was_released(id)`, kept in a `thread_local!` list beside `TRANSLATOR_FN` (`crates/plugins/i18n/src/harness.rs:76-82`) that drops released entries on each call. The registered function calls `loader()`: `Err` is `Outcome::Threw`, `Ok(promise)` is `Outcome::Promise` of the `Locale` as JSON.

- [ ] **Step 1: Write the failing test**

`packages/core-wasm/test/i18n-settings.test.ts`, set up as `packages/core-wasm/test/lifecycle.test.ts:1-27` is (no PDFium, `engine: {} as Engine`, `setWasmKernel(WasmKernel)` in `beforeAll`, destroy in `afterEach`). Token: `I18nToken` from `@embedpdf/plugin-i18n`.

```ts
test('getSettings hands out each loader as a function, and onSettingsChanged hears a change', async () => {
  const nl = vi.fn(async () => ({ code: 'nl', name: 'Nederlands', translations: { hi: 'hoi' } }));
  const other = vi.fn(async () => ({ code: 'nl', name: 'Nederlands', translations: { hi: 'dag' } }));
  const broken = () => { throw new Error('no pack'); };
  // build([i18nPlugin({ fallbackLocale: 'en', loaders: { nl, de: broken } })]); await k.start();
  const i18n = k.capability(I18nToken);
  const first = i18n.getSettings();
  expect(first).toMatchObject({ locale: null, fallbackLocale: 'en', locales: [] });
  expect(Object.keys(first.loaders)).toEqual(['nl', 'de']);
  expect(i18n.getSettings()).toBe(first);
  await expect(first.loaders.nl()).resolves.toMatchObject({ code: 'nl', translations: { hi: 'hoi' } });
  expect(nl).toHaveBeenCalledTimes(1);
  expect(() => first.loaders.de()).toThrow('no pack');          // Review Focus 2

  const heard: unknown[] = [];
  const off = i18n.onSettingsChanged((event) => heard.push(event));
  i18n.updateSettings({ loaders: { nl: other } });
  expect(heard).toHaveLength(1);
  expect(heard[0]).toMatchObject({ changedKeys: ['loaders'] });
  const next = i18n.getSettings();
  expect(next).not.toBe(first);
  await next.loaders.nl();
  expect(other).toHaveBeenCalledTimes(1);                         // Review Focus 1
  off();
  i18n.resetSettings();
  expect(heard).toHaveLength(1);
});

test('the default settings have no loaders', async () => {
  // build([i18nPlugin()]); await k.start();
  expect(k.capability(I18nToken).getSettings())
    .toEqual({ locale: null, fallbackLocale: 'en', locales: [], loaders: {} }); // Review Focus 3
});
```

If the listener is called after `updateSettings` returns rather than inside it, await one microtask before the `heard` assertions and say so in a comment; do not change the shim to make it synchronous.

- [ ] **Step 2: Build the payload and run the test to verify it fails**

Run: `pnpm --filter @embedpdf/core-wasm build:wasm && pnpm --filter @embedpdf/core-wasm exec vitest run test/i18n-settings.test.ts`
Expected: both tests FAIL with `[i18n harness] getSettings: returns functions the replay does not print; no vector calls it`.

- [ ] **Step 3: Implement the two arms**

Replace the throwing arm with `"getSettings" => Outcome::Returned(settings_json(&cap.get_settings(), h))` and an `"onSettingsChanged"` arm that takes `h.callback(arg(&args, 0)...)`, subscribes through `cap.on_settings_changed`, calls the callback with `json!({ "settings": settings_json(&event.settings, &h), "changedKeys": event.changed_keys })`, maps `Answer::Throws` to `Err`, and returns the unsubscribe as a registered ref. That is `listen`'s shape (`crates/plugins/i18n/src/harness.rs:58-73`), which cannot serve here because `I18nSettingsChanged` is not `Serialize`; `crates/plugins/signature/src/harness.rs:600-609` is the same arm in the signature harness. Update the module doc at `crates/plugins/i18n/src/harness.rs:1-13` with one sentence: settings print each loader as a function ref; no vector calls `getSettings` or `onSettingsChanged`, so the replay never prints one.

- [ ] **Step 4: Rebuild and run the test, then the i18n suites**

Run: the Step 2 command.
Expected: 2 passed.

Run: `cargo test -p epdf-plugin-i18n`
Expected: `test result: ok` for `conformance`, `behavior`, `ffi` and `ffi_settings`.

- [ ] **Step 5: Rewrite the README paragraph, including the stale `getTranslator` claim**

`crates/plugins/i18n/README.md:83-85` says the harness refuses `getSettings`, `onSettingsChanged` and `getTranslator`. After Step 3 it refuses none of them, and `getTranslator` has been answered since `translator_fn` landed (`crates/plugins/i18n/src/harness.rs:84-103`). No vector calls any of the three (checked against `tooling/plugin-conformance/vectors/plugins/i18n/plugin.json.zst` on 2026-12-02). Replace exactly those three lines, and nothing else in the file, with this text (drafted with the `writing-style` skill, maintainer register):

```md
The harness replays every member a vector calls. `getTranslator` answers a function, and
`getSettings` and `onSettingsChanged` answer settings whose loaders are functions; each crosses
to the browser kernel as a ref it can call. No vector calls any of the three, so the replay never
prints those refs. `tests/behavior.rs` covers them through the typed API.
```

Run: `grep -c $'\u2014' crates/plugins/i18n/README.md` before and after the edit.
Expected: the same count both times (the new lines add no em dash).

- [ ] **Step 6: Format, lint, commit**

Run: `cargo fmt -p epdf-plugin-i18n && cargo clippy -p epdf-plugin-i18n --all-targets -- -D warnings && pnpm exec prettier --check packages/core-wasm/test/i18n-settings.test.ts`
Expected: no diff outside the touched lines; no warnings; prettier reports the file formatted.

```bash
git add crates/plugins/i18n/src/harness.rs crates/plugins/i18n/README.md packages/core-wasm/test/i18n-settings.test.ts
git commit -m "fix(i18n-harness): browser getSettings and onSettingsChanged hand out loaders as functions"
```

### Task 4: `kernel.settingsOf(I18nToken)` hands out loaders as functions, before and after `start()`

`settingsOf(token).getSettings()` reads the settings store's JSON as text (`crates/epdf-web/src/exports.rs:520-528`), and `packages/core-wasm/src/kernel.ts:271-281` only `JSON.parse`s it, so an i18n loader arrives as `{"$i18nLoader": n}` (`crates/plugins/i18n/src/settings.rs:23`). The write path has the mirror bug: `updateSettings` encodes a function as `{"$fn": "js:<id>"}` (`packages/core-wasm/src/kernel.ts:282-283`) and `crates/epdf-web/src/exports.rs:543-558` stores that as is, which the loader table cannot decode (`crates/plugins/i18n/src/settings.rs:98-140` reports it and drops the loader). The listener at `crates/epdf-web/src/exports.rs:584-590` prints the raw store too.

The fix must work before `start()`, when no capability exists. It does not need one: the loader table that reads the handles is made when the plugin is built (`crates/plugins/i18n/src/lib.rs:72-73`, `settings::register`), which is the harness adapter's `build` call (`crates/plugins/i18n/src/harness.rs:209-215`), and `WasmKernel::new` makes a fresh set of adapters per kernel (`crates/epdf-web/src/exports.rs:355`). So the i18n adapter keeps its registration's table and reads and writes the store through it, exactly as the controller does (`crates/plugins/i18n/src/controller.rs:186-189`: `table.encode`, `store.update_settings`, `table.release_unnamed`). No TypeScript change outside `packages/core-wasm` is needed.

**Files:**
- Modify: `crates/plugins/i18n/src/lib.rs:72-86` (expose the table alongside the plugin)
- Modify: `crates/plugins/i18n/src/harness.rs` (`pub struct I18n` becomes stateful; `impl HarnessPlugin for I18n`)
- Modify: the five places that construct the unit `I18n`: `crates/epdf-web/src/adapters.rs:19`, `crates/plugins/i18n/tests/conformance.rs:18`, `crates/plugins/outline/tests/conformance.rs:20`, `crates/plugins/commands/tests/lists.rs:113`, `crates/plugins/commands/tests/conformance.rs:15`
- Modify: `crates/plugin-conformance/src/harness.rs` (trait `HarnessPlugin` at `crates/plugin-conformance/src/harness.rs:96-137`, and `Harness`)
- Modify: `crates/epdf-web/src/exports.rs:520-596`
- Modify: `packages/core-wasm/src/kernel.ts:266-293` (`settingsApi`)
- Test: `packages/core-wasm/test/i18n-settings.test.ts`

**Interfaces:**
- Consumes: Task 3's `fn settings_json(settings: &I18nSettings, h: &Harness) -> Value`; `fn config(raw: &Value, h: &Harness) -> Result<I18nConfig, Error>` (`crates/plugins/i18n/src/harness.rs:173`); `LoaderTable::{encode, decode, release_unnamed}` (`crates/plugins/i18n/src/settings.rs:50`, `crates/plugins/i18n/src/settings.rs:68`, `crates/plugins/i18n/src/settings.rs:98`); the settings handle `crates/epdf-web/src/exports.rs:598-600` returns (`get`, `update_settings`); `wire.decode(value: unknown): unknown` (`packages/core-wasm/src/proxy.ts:449`).
- Produces:
  - `pub fn i18n_plugin_with_table(config: I18nConfig, warn: WarnSink) -> (AnyPlugin, Rc<LoaderTable>)` in `crates/plugins/i18n/src/lib.rs`; `i18n_plugin_warning_to` calls it and drops the table.
  - `#[derive(Default)] pub struct I18n { table: RefCell<Option<Rc<LoaderTable>>> }`; `build` stores the table it gets. Call sites construct `I18n::default()`.
  - On `HarnessPlugin`, two defaulted methods, each with a one-line doc comment:
    - `fn settings_view(&self, _token: &str, _settings: &Settings, _h: &Harness) -> Option<Value> { None }`: the registration's settings as JavaScript reads them, for a plugin whose store holds handles only it can read. `None` leaves the store's JSON as it is.
    - `fn update_settings_view(&self, _token: &str, _settings: &Settings, _changes: &Value, _h: &Harness) -> Option<Result<(), Error>> { None }`: the write, for the same plugins. `None` writes the JSON to the store as it is.
    (`Settings` is the handle type `crates/epdf-web/src/exports.rs:598` returns, from `epdf_kernel::settings`.)
  - On `Harness`: `pub fn settings_view(&self, token: &str, settings: &Settings) -> Option<Value>` and `pub fn update_settings_view(&self, token: &str, settings: &Settings, changes: &Value) -> Option<Result<(), Error>>`, each asking the adapters in order (as `try_describe` does at `crates/plugin-conformance/src/harness.rs:582-584`) and answering the first `Some`.
  - `I18n` answers only for `token == "i18n"` with a stored table. `settings_view`: `table.decode(&settings.get(), None, &|_| {})`, then `settings_json`. The controller already reports a value that does not decode when it reads one, so the view stays silent. `update_settings_view`: `config(changes, h)?`, then `settings.update_settings(&table.encode(&config))` and `table.release_unnamed(settings)`. A loader decodes to the table's own `Rc`, so Task 3's `loader_ref` hands out the same reusable ref the capability's `getSettings` does.

- [ ] **Step 1: Write the failing test**

Add to `packages/core-wasm/test/i18n-settings.test.ts`:

```ts
test('settingsOf(I18nToken) reads, writes and hears loaders as functions, before and after start', async () => {
  const nl = vi.fn(async () => ({ code: 'nl', name: 'Nederlands', translations: { hi: 'hoi' } }));
  const other = vi.fn(async () => ({ code: 'nl', name: 'Nederlands', translations: { hi: 'dag' } }));
  const de = vi.fn(async () => ({ code: 'de', name: 'Deutsch', translations: { hi: 'hallo' } }));
  // const k = build([i18nPlugin({ loaders: { nl } })]); no start() yet
  const settings = k.settingsOf(I18nToken);
  const early = settings.getSettings();
  expect(typeof early.loaders.nl).toBe('function');              // before start
  expect(settings.getSettings()).toBe(early);
  await early.loaders.nl();
  expect(nl).toHaveBeenCalledTimes(1);
  settings.updateSettings({ loaders: { nl, de } });               // a write before start
  await k.start();

  // The pre-start write went through the loader table: the capability has `de`.
  await k.capability(I18nToken).getSettings().loaders.de();
  expect(de).toHaveBeenCalledTimes(1);

  const heard: { settings: { loaders: Record<string, unknown> } }[] = [];
  const off = settings.onSettingsChanged((event) => heard.push(event));
  settings.updateSettings({ loaders: { nl: other } });
  expect(typeof heard[0].settings.loaders.nl).toBe('function');
  expect(typeof settings.getSettings().loaders.nl).toBe('function'); // after start
  await k.capability(I18nToken).getSettings().loaders.nl();
  expect(other).toHaveBeenCalledTimes(1);
  off();
});
```

- [ ] **Step 2: Build the payload and run the test to verify it fails**

Run: `pnpm --filter @embedpdf/core-wasm build:wasm && pnpm --filter @embedpdf/core-wasm exec vitest run test/i18n-settings.test.ts -t settingsOf`
Expected: FAIL at the first assertion with `expected 'object' to be 'function'`. If it fails earlier because `settingsOf` throws before `start()`, stop and report: that is a kernel gap outside this plan.

- [ ] **Step 3: Keep the table in the adapter**

Add `i18n_plugin_with_table` in `crates/plugins/i18n/src/lib.rs` and make `I18n` the `Default` struct above; `build` calls `i18n_plugin_with_table` and stores the table. Update the five call sites to `I18n::default()`.

Run: `cargo test -p epdf-plugin-i18n -p epdf-plugin-outline -p epdf-plugin-commands --tests`
Expected: `test result: ok` throughout (the struct change alone changes no behavior).

- [ ] **Step 4: Add the hook and the i18n implementation**

Add the two trait methods and the two `Harness` methods named in Interfaces to `crates/plugin-conformance/src/harness.rs`, and implement them for `I18n`. No other adapter implements them, so every other plugin's `settingsOf` answers exactly as before.

- [ ] **Step 5: Route `exports.rs` through the hook**

In `crates/epdf-web/src/exports.rs`, for `Some(name)` only:
- `get_settings`: answer `self.harness.settings_view(&name, &settings)` when it is `Some`, else the store JSON as now.
- `update_settings`: when `self.harness.update_settings_view(&name, &settings, &changes)` is `Some(result)`, map its `Err` through `thrown` and return; else write the store as now.
- `on_settings_changed`: the listener captures a clone of the harness, the name and the settings handle, and prints `json!({ "settings": view, "changedKeys": event.changed })` where `view` is `harness.settings_view(...)` or, when that is `None`, `&*event.settings` as now.

`settings_revision` and `reset_settings` stay as they are: the revision still moves with the store, and a reset writes the registered JSON, whose handles the table still holds (the registered value names them, so `release_unnamed` keeps them).

- [ ] **Step 6: Decode the answers in `kernel.ts`**

In `settingsApi` (`packages/core-wasm/src/kernel.ts:266-293`), `value = JSON.parse(next)` becomes `value = wire.decode(JSON.parse(next))`, and the `onSettingsChanged` listener passes `wire.decode(JSON.parse(json))`. Leave the revision and text checks as they are: the reusable refs keep the text identical while the loaders are, so `getSettings()` still answers the same object until a setting changes.

- [ ] **Step 7: Rebuild and run the tests**

Run: `pnpm --filter @embedpdf/core-wasm build:wasm && pnpm --filter @embedpdf/core-wasm test:wasm`
Expected: every file passes, including `test/i18n-settings.test.ts` (3 tests now) and `getSettings crosses once per settings revision` in `packages/core-wasm/test/kernel.test.ts:121`, which guards the other plugins' `settingsOf`.

Run: `cargo test -p plugin-conformance -p epdf-plugin-i18n -p epdf-plugin-outline -p epdf-plugin-commands`
Expected: `test result: ok` throughout.

- [ ] **Step 8: Format, lint, commit**

Run: `cargo fmt -p plugin-conformance -p epdf-plugin-i18n -p epdf-plugin-outline -p epdf-plugin-commands -p epdf-web && cargo clippy -p plugin-conformance -p epdf-plugin-i18n --all-targets -- -D warnings && pnpm exec prettier --check packages/core-wasm/src/kernel.ts packages/core-wasm/test/i18n-settings.test.ts && pnpm --filter @embedpdf/core-wasm typecheck`
Expected: no diff outside the touched lines; no warnings; prettier reports both files formatted; `typecheck` prints nothing.

```bash
git add crates/plugin-conformance/src/harness.rs crates/plugins/i18n/src/lib.rs crates/plugins/i18n/src/harness.rs crates/plugins/i18n/tests/conformance.rs crates/plugins/outline/tests/conformance.rs crates/plugins/commands/tests/lists.rs crates/plugins/commands/tests/conformance.rs crates/epdf-web/src/adapters.rs crates/epdf-web/src/exports.rs packages/core-wasm/src/kernel.ts packages/core-wasm/test/i18n-settings.test.ts
git commit -m "fix(epdf-web): settingsOf(i18n) reads, writes and hears locale loaders as functions"
```

### Task 5: Whole-branch verification

**Files:** none changed.

- [ ] **Step 1: Run every suite the branch touched**

Run, in the devcontainer:

```bash
CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --tests
cargo test -p epdf-plugin-signature -p epdf-plugin-form -p epdf-plugin-i18n -p epdf-plugin-outline -p epdf-plugin-commands -p plugin-conformance
pnpm --filter @embedpdf/core-wasm build:wasm
pnpm --filter @embedpdf/core-wasm test:wasm
pnpm --filter @embedpdf/core-wasm typecheck
git diff --check research/multi-platform-rust-core-impl-plugins...HEAD
```

Expected: every integration binary of `epdf-web` reports `test result: ok`; the six crates report `ok`; `test:wasm` passes both the main and the `test:gc` runs; `typecheck` prints nothing; `git diff --check` prints nothing.

- [ ] **Step 2: Confirm the scope rules**

Run: `git diff --name-only research/multi-platform-rust-core-impl-plugins...HEAD`
Expected: only `crates/plugins/signature/src/harness.rs`, `crates/plugins/form/src/harness/mod.rs`, `crates/plugins/i18n/src/harness.rs`, `crates/plugins/i18n/src/lib.rs`, `crates/plugins/i18n/README.md`, `crates/plugins/i18n/tests/conformance.rs`, `crates/plugins/outline/tests/conformance.rs`, `crates/plugins/commands/tests/lists.rs`, `crates/plugins/commands/tests/conformance.rs`, `crates/plugin-conformance/src/harness.rs`, `crates/epdf-web/src/adapters.rs`, `crates/epdf-web/src/exports.rs`, `crates/epdf-web/tests/form_repeat.rs`, `packages/core-wasm/src/kernel.ts`, `packages/core-wasm/test/i18n-settings.test.ts`. Nothing else under `packages/**`, no `.changeset/` file. `git log research/multi-platform-rust-core-impl-plugins..HEAD --format=%B | grep -ciE 'claude|codex|co-authored-by|generated with'` prints `0`.

## Decisions (settled 2026-12-02)

1. `duplicate`, `duplicateWidgets` and `repeat` match upstream: a cancel rejects the call and the staged op still lands. The receipts are in Task 2, "Issue #79 versus upstream".
2. `duplicateWidgets` is in Task 2.
3. The stale `getTranslator` claim in `crates/plugins/i18n/README.md:83-85` is fixed in Task 3, Step 5.
4. `kernel.settingsOf(I18nToken)` is in scope as Task 4, before `start()` as well as after.

## Left for later

The other form arms that pass `None` for a signal (`setValue`, `create`, `update`, `delete` and more, `crates/plugins/form/src/harness/mod.rs:401-480`), the signature arms passing `none()`, and i18n `setLocale` (`crates/plugins/i18n/src/harness.rs:244-247`) have the same gap as #79 and want their own issue.
