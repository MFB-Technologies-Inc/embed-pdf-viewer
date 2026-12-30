# Plugin conformance vectors

The TypeScript kernel and plugins are the oracle. The generators here drive them and write what they
did to `vectors/`; `crates/plugin-conformance` replays the frozen files against the Rust port and fails on
the first difference. The generator emits schema 2; the checked-in vectors and Rust replay still use
schema 1 until the vector regeneration and Rust harness migration. `multiplatform-plugins-plan.md` is why; this file is the contract both halves
implement.

```sh
pnpm --filter @embedpdf/tooling-plugin-conformance run vectors          # write
pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check    # fail if stale, orphaned or unreplayed
pnpm --filter @embedpdf/tooling-plugin-conformance run coverage         # write vectors/coverage.json
pnpm --filter @embedpdf/tooling-plugin-conformance run coverage:check
pnpm --filter @embedpdf/tooling-plugin-conformance run replay:check     # run the Rust tests, prove every case replayed
pnpm --filter @embedpdf/tooling-plugin-conformance run rust-coverage    # write vectors/rust-coverage.json
pnpm --filter @embedpdf/tooling-plugin-conformance run rust-coverage:check
pnpm --filter @embedpdf/tooling-plugin-conformance run differential -- --crate geometry --runs 1000 --seed 42
pnpm --filter @embedpdf/tooling-plugin-conformance run test:harness    # runtime invariants
pnpm --filter @embedpdf/tooling-plugin-conformance run audit:kernel    # every kernel scenario and refusal
cargo test -p plugin-conformance                                        # replay the kernel
PLUGIN_CONFORMANCE_ONLY=open-all PLUGIN_CONFORMANCE_VERBOSE=1 cargo test -p plugin-conformance
```

## Files

Each script above that runs a source file runs an entry in `src/cli/`, and the entry always runs its
check. The checks themselves are library modules in `src/checks/`. Run one of those directly, under
any spelling of its path, and it exits 2 and names the script to use. A module that imports a check
(each entry, each test) imports `src/as-library.ts` first, which marks the process as using the
checks as libraries; `src/library-guard.ts` says why this looks at no paths.

Every module in `src/suites/` exports `suites`, and `src/cli/generate.ts` discovers them, so a new
plugin's generator is one new file there. A suite writes one vector file:

```json
{ "schemaVersion": 2, "kind": "scenario" | "function", "describes": "...", "cases": [...] }
```

`vectors` prints one line per file it changed, comparing cases by `name` and by the
`canonicalKey` of the whole case: `core/x.json: +2 -0 ~5 (changed: a, b, c, d, e)`, with at most
10 changed names and `and N more` after them. Cases that share a name match by occurrence, and the
second and later print as `name#2`, `name#3`. Object member order alone is not a change.

The file is stored zstd-compressed at level 3, as `vectors/<suite>.json.zst`, and everything that
names a suite still uses the `.json` name: `assert_suite("plugins/actions.json")` reads
`plugins/actions.json.zst`. Compressed, the corpus is about 4 MB instead of 231 MB, and git can't
show a readable diff of it, so review a regeneration from the lines above. `vectors:check`
compares decompressed text, never compressed bytes, so a file another zstd build wrote is still
current. Numbers in that text compare as replay compares them (see "Canonical JSON"), because
another platform's `Math.sin` can round the last digit differently; anything else must match
exactly. `vectors` leaves a file alone when only such a rounding differs. The cost is that a real
change within the tolerance doesn't show as stale. `vectors:check` also fails when a suite is on
disk both plain and compressed; a `vectors` run removes the plain file. Node 22.15 or later is
needed for `zlib.zstdCompressSync`.
`vectors/environment.json`, `vectors/coverage.json` and `vectors/rust-coverage.json` stay plain JSON.

`vectors:check` also fails on a file under `vectors/` that no suite writes, which is what a deleted
or renamed suite leaves behind, and on a file no Rust test replays. It reads the second from the
source: some `.rs` file under `crates/` must hold the path as a string literal
(`"plugins/actions.json"`), as every `assert_suite` call does. A literal in a test that never runs
would still pass, so treat that scan as a fast offline lint.

`replay:check` is the proof. It runs `cargo test --tests --no-fail-fast` over `plugin-conformance`
and every workspace crate with a normal or dev dependency on it, read from `cargo metadata` at run
time, with `PLUGIN_CONFORMANCE_RECEIPTS` set to a fresh temporary directory,
`PLUGIN_CONFORMANCE_RUN_ID` set to a fresh id, `PLUGIN_CONFORMANCE_HEAD` set to
`git rev-parse HEAD`, `PLUGIN_CONFORMANCE_DIRTY` set to `1` when `git status --porcelain` prints
anything and `0` when it prints nothing, and `PLUGIN_CONFORMANCE_ONLY`, `PLUGIN_CONFORMANCE_MEMBER_ORDER` and
`PLUGIN_CONFORMANCE_MEMBER_ORDER_ALLOW` removed. Each `assert_suite` call writes a receipt: the run
id, the commit and whether the tree had uncommitted changes, the SHA-256 of the vector text it replayed, the cases it ran, how many failed,
whether member order was compared, whether the allowlist was replaced, the ledger observations it
applied (`exceptions`) and the `member-order-allow.json` paths that skipped a member-order
difference (`memberOrderAllowed`).
It then compares those receipts with the case names of every suite in `src/suites/`. It fails on a
vector file no test replayed, a case that never ran, a receipt from a filtered run, a receipt for a
file no suite writes, a case that ran but no suite writes (a stale vector file), a receipt it
cannot parse, a receipt that counts failed cases, one written with member order off or the
allowlist replaced, one from another run, one that names no commit or another commit, one whose
record of uncommitted changes is missing or differs from the checkout's, one whose vector hash differs
from the vector file in the checkout, a `divergences.json` entry with `observedBy` that no receipt
lists in its `exceptions` (an observation that never applied), a `member-order-allow.json` path
that no receipt lists for its file and case (an allowance with no effect), or a used allowance the
allowlist does not hold. It also fails when cargo fails, and prints both results. The cost is a
test run of every crate that depends on `plugin-conformance`. `-- --receipts <dir>` skips cargo and
reads `<dir>` as it is. Fill it with a single cargo run on a clean tree that sets
`PLUGIN_CONFORMANCE_RUN_ID`, `PLUGIN_CONFORMANCE_HEAD` and `PLUGIN_CONFORMANCE_DIRTY=0`. A directory
from an older run fails when the commit has moved since or any vector file it replayed has changed,
even when every receipt in it carries the same run id. It also fails when its receipts or the
checkout have uncommitted changes, since nothing ties those changes to the receipts. The cost is
that `--receipts` only works on a clean tree; a plain `replay:check` on a tree with changes still
passes, because it replays that tree itself. If either git command fails (a "dubious ownership"
refusal inside a container, say), the check fails with git's message instead of comparing nothing.
The `--receipts` directory gets an exemption only when it is inside the repository (after resolving
symlinks) and `git status` prints it as one untracked directory, `?? <dir>/`, which git does only
when it tracks nothing under it. Even then the exemption covers just the untracked `*.json` files
directly in it, the files the check reads as receipts. Any other untracked file there counts as a
change, at any depth, and so does every tracked change: a staged deletion under the directory, an
edit to a tracked file in it. A directory inside an untracked parent gets no exemption, because git
prints only the parent. The cost is that a saved directory must hold nothing but receipts; a stray
`*.partial` from an interrupted run makes the tree dirty.

What a saved directory proves is consistency, not provenance. Receipts are not signed, so the commit
and the clean-tree flag in them are what `PLUGIN_CONFORMANCE_HEAD` and `PLUGIN_CONFORMANCE_DIRTY` said
when they were written, taken on trust. `--receipts` shows that one run's receipts agree with each
other and with the checkout; only a plain `replay:check`, which sets both variables from git itself,
is the gate.

`rust-coverage` records which Rust lines the replay reaches. It needs `cargo-llvm-cov` (written
against 0.9.1, `cargo install cargo-llvm-cov --locked`) and the `llvm-tools-preview` rustup
component. It runs `cargo llvm-cov` twice: once with only the replay targets (each plugin crate's
`tests/conformance.rs` and `plugin-conformance`'s `tests/kernel.rs`) of the crates `replay:check`
runs, once with `--tests` over every crate it reports on. It reports on the crates the replay
links: the ones `replay:check` runs and every workspace member they reach through normal,
non-optional dependencies (`reachedPackages`), so `epdf-kernel`, `epdf-text-core` and
`epdf-engine` are counted with the plugins. Binding crates behind an optional feature
(`epdf-ffi`) are not built for the tests and are not in it. `vectors/rust-coverage.json` gives
each source file's `replayLines` (lines replay hit / lines llvm-cov maps) and `unitOnlyLines`, the
lines some test reaches and replay does not. Files matching a glob in
`crates/plugin-conformance/rust-coverage-exclude.json` (replay adapters, C ABI glue, the replay
runner, the PDFium bindings) are left out, each with its reason, and so are the lines of inline
`#[cfg(test)]` modules. Both runs drop `PLUGIN_CONFORMANCE_ONLY`,
`PLUGIN_CONFORMANCE_MEMBER_ORDER`, `PLUGIN_CONFORMANCE_MEMBER_ORDER_ALLOW` and
`PLUGIN_CONFORMANCE_RECEIPTS`. It is a record, not a threshold: `rust-coverage:check` fails only
when the file would change. Both runs together cost an instrumented build and test run of every
reported crate.

`vectors/environment.json` records the ICU and Unicode versions of the Node that wrote the vectors
(`process.versions.icu`). ICU decides `Intl.PluralRules` (i18n plurals) and `localeCompare` (render
tiles, sorting), so another Node can write other vectors from the same TypeScript. A full write
updates the file and says when the version changed. `vectors:check` compares it with the running
Node: when every file still matches it only warns, and when some file is stale it says the ICU
differs, so a stale plural is not mistaken for a TypeScript change.

A function case is `{name, fn, args, outcome}`: a pure function called with canonical arguments.
The Rust side looks `fn` up in the table its test passes to `assert_suite`. Use this family for
everything that has no lifecycle: geometry, reducers called directly, tile planning, layout. It is
cheaper to grow than scenarios and it is where most arithmetic should be pinned.

A scenario case is `{name, covers, plugins, engine, steps, platform?, settings?, snapshot?, reason?, allowUnmatched?, awaitCalls?, trace}`.

`"snapshot": "none"` records no state, so the case is compared only through its outcomes,
settlements, committed state changes, document events, engine calls and callbacks. Final state is not compared. Such a case
has to carry a `reason` saying what it compares instead; the TypeScript type and the generator both
refuse one without it. Suites share one reason across the cases it is true for. The Rust runner
ignores the field.

## Scenarios

`plugins` lists `{factory, config}`. A factory is a name a plugin registers with `registerPlugin`
on the TypeScript side and returns from `HarnessPlugin::factories` on the Rust side. The runner
always prepends a stateless spy plugin, `@@conformance/spy`, which subscribes to the documents
capability during `connect`. It records opened, openFailed, locked, closed, activeChanged,
pagesChanged, unsavedChangesChanged and idChanged events. A stateless spy adds no state slice.

`steps` run in order. After each one the runner drains every queued microtask (one real
`setImmediate` in Node, `rt::run_until_stalled` in Rust) and records a trace entry.

`awaitCalls: true` makes the TypeScript runner wait, in real time, for each `call` step's returned
promise to settle before it drains. WebCrypto answers from libuv's thread pool, which no number of
microtask turns reaches, so without it a `crypto.subtle` result would land in whichever later step
happened to be running. The Rust runner ignores the field: a Rust step already runs until nothing
is left. The `core/signature-*` suites and `plugins/signature.json` set it, and a call that has not
settled after 5 real seconds fails the generator.

| op        | fields                        | does                                                                                                                                                                                      |
| --------- | ----------------------------- | ----------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `call`    | `target`, `method?`, `args?`  | calls a function; `target` is `"kernel"`, `"documents"`, `{token, doc?}` (resolved with `kernel.capability`) or `{ref}` (a function an earlier outcome returned, called without `method`) |
| `emit`    | `doc`, `event`                | the fake engine delivers a document event to that handle's subscribers                                                                                                                    |
| `settle`  | `label`, `value?` or `error?` | settles the oldest pending engine call or callback deferred under `label`                                                                                                                 |
| `advance` | `ms`                          | advances the fake clock, firing timers in order and draining after each                                                                                                                   |
| `abort`   | `promise`, `reason?`          | calls `abort` on a returned `AbortablePromise`                                                                                                                                            |
| `cancel`  | `signal`                      | aborts the signal a call was given as `{"$signal": {"name": ...}}`                                                                                                                        |
| `drain`   |                               | nothing; records an entry                                                                                                                                                                 |

Object methods can use a dotted path (`selection.list`). Resolve each member once
at invocation time and call with the final containing object as `this`. Flat calls
and the function-ref restriction remain unchanged.

`meter: n` on any step but `advance` counts microtask turns. Right after the step's synchronous
action the runner logs a `@@turn` callback with argument `i` for each of `n` turns, and every tracked
promise that settles while the meter runs also logs `@@settled` with its promise number, from the
`.then` reaction the runner attached to it. `settled` only orders promises within a step, so a
promise that settles four turns early still matches; where `@@settled` lands among the `@@turn`
entries does not. `kernel/turns.json` uses it to pin the turn each document transition settles on.

A trace entry has:

| field            | holds                                                                                                                             |
| ---------------- | --------------------------------------------------------------------------------------------------------------------------------- |
| `outcome`        | `{returned}`, `{threw}` or `{promise: n}` for a `call` step                                                                       |
| `settled`        | `{promise, resolved}` or `{promise, rejected}` for each tracked promise that settled during the step, in settlement order         |
| `stateChanges`   | `{slice, previous, next}` from every instrumented plugin state cell's `onChange`, after commit; identity transitions emit nothing |
| `documentEvents` | `{event, value}` from the documents capability's public lifecycle event sources                                                   |
| `engine`         | the fake engine's call log for the step: `{doc, path, pon?, args}` and `{abort, reason}`                                          |
| `callbacks`      | `{fn, args}` for every call of a scripted callback or a probe hook                                                                |
| `reports`        | errors the kernel's `report` sink received                                                                                        |
| `status`         | `kernel.status()`                                                                                                                 |
| `engineState`    | per opened handle, `{subscribers}`: a leaked subscription shows here                                                              |
| `state`          | the whole `getState()` tree, or the slices `snapshot` names (`"@@core"` adds `core`), or nothing with `"snapshot": "none"`        |

If `createKernel` throws, the trace is a single entry with that outcome and status `unconstructed`.
Construction callbacks, state changes and reports are retained in the first trace entry. State-change
subscriptions use the real context and are owned by its cleanup scope; the runner never wraps a
context with a replacement dispatcher.

### The app around the kernel

`platform` is what the app passes as `createKernel({ platform })`: `openUri`, `saveFile`,
`pickFile` and `alert`, each a scripted callback, so the vector records what the kernel asked the
app and in which order. `addresses` answers `addressOf`, a read that isn't logged; an address it
lacks must not open. `settings` is `createKernel({ settings })`, with its functions as `$fn`. A case
that says neither runs as an app without them does: no address opens.

The probe plugin takes `aroundDownload: true`, which logs `<id>.before` and `<id>.read` around each
read of the document's file, and `afterSave`, which logs `<id>.saved` once the app has the file and
then finishes as it says.

### Arguments

Arguments are canonical JSON, decoded before the call. `{"$token": name}` is a token.
`{"$ref": n}` is a function an earlier outcome returned. `{"$fn": name, ...}` is a scripted
callback: every call logs `{fn: name, args}` and answers with `throws`, `defer` (a promise a
`settle` step settles), `rejects`, `resolves` or `returns`, checked in that order; `seq` gives one
answer per call and repeats the last. An interaction handler, a listener, an open thunk: each is a
`$fn`, or an object of them.

A callback can also do something before it answers. `calls` lists calls it makes, each a `call`
step without its `op`; `asks` names a function of its last argument, which it calls. What each of
them gave is logged as a `@@called` callback. `{"$file": {name, type, bytes}}` is a file the app
picked, and a file handed to the app prints the same way. `{"$signal": {"name": ...}}` is an abort
signal that a `cancel` step fires, and `{"$signal": {"aborted": true}}` one that has fired already.

A Rust member the port doesn't have yet answers `not_ported(task, what)`
(`crates/plugin-conformance/src/harness.rs`), so its cases fail with
`[harness] not ported (CU-K3): ...` instead of not compiling. The port replaces it.

Answers are not arguments. A `$fn`'s `returns` and `resolves`, a fake-engine response `value`, a
`settle` value, an `emit` event and a document's `security`, `pages` and `namedPages` reach the
Rust plugin as the JSON itself (`Callback::call`, `fake_engine.rs`), while the TypeScript decodes
them. The two agree on `$undefined`, `$number` and `$bytes`, which are how the Rust kernel holds
those values, and on a nested `$fn`, which the adapter that reads it turns into a function. They
would not agree on `$error`, `$map`, `$set`, `$token` or `$ref`, so the generator refuses a case
that puts one in an answer.

### Canonical JSON

`src/canonical.ts` defines it and `crates/plugin-conformance/src/canonical.rs` compares it.

- `undefined` is omitted as an object member and `{"$undefined":true}` anywhere else.
- `NaN` and the infinities are `{"$number": "NaN"}` and so on. `-0` is `0`.
- Bytes are `{"$bytes": base64}`, a `Map` is `{"$map": [[k, v], ...]}`, a `Set` is `{"$set": [...]}`.
- An error is `{"$error": {name, message, ...own enumerable members}}`, so `EngineError.code` and
  `PermissionDenied.required` are compared. Messages are compared exactly.
  Only an `Error` (from any realm) is written this way. A thrown or rejected value that is not
  one, `throw 'text'` or a rejection with a plain object, is written as its own canonical form, so
  it never compares equal to an `Error` with the same message.
- A function in an outcome is `{"$ref": n}`, numbered in the order the runner first sees it; one
  in state or in callback arguments is `{"$function": true}`. A promise is `{"$promise": n}`.
- Array order is compared, and so is object member order, except for a trace entry's own members
  (the runner's envelope) and the paths `crates/plugin-conformance/member-order-allow.json` names.
  `PLUGIN_CONFORMANCE_MEMBER_ORDER=0` turns the order check off. The allow-list holds the places a
  typed Rust value can't follow the TypeScript: where it passes a caller's object through (stage
  cameras, pointer samples, rich text and patch inputs), or where one type takes its order from
  whichever function built it (a page scale, a number format, an annotation's paint). Each entry
  is a vector file, a case and `{ "path", "divergence" }`: the path with its array indexes written
  `[]`, and the `crates/plugin-conformance/divergences.json` id that says why. An entry without
  one, or citing an id the ledger lacks, fails every replay at load. A new mismatch fails the run:
  fix the order, or, only if it is one of those two kinds, add the path by hand with its id. Each
  cause has its own `MO-` entry with a test that pins it (`MO-acrojs-event`,
  `MO-richtext-paragraph`, `MO-ui-group-options`, `MO-submit-request`), so a path from a new cause
  needs a new ledger entry and pin. No entry covers the builder-order kind yet.
  `pnpm run member-order:allow` never edits the list. It reruns the replay, with
  `PLUGIN_CONFORMANCE_MEMBER_ORDER=1`, its own allowlist in `PLUGIN_CONFORMANCE_MEMBER_ORDER_ALLOW`,
  and `PLUGIN_CONFORMANCE_ONLY` and `PLUGIN_CONFORMANCE_RECEIPTS` removed, until no new path
  fails, then writes the failing paths the list lacks to `member-order-candidates.json`
  (gitignored) and prints them. `--fresh` starts from no allowance, so it also prints the entries
  no case needs any more. Delete those freely. `replay:check` fails on such an entry, so one left
  behind does not pass unnoticed.
- Numbers compare as `f64`. Two integers below 2^53 in magnitude compare exactly, so an epoch in
  milliseconds off by one fails. Any other pair compares within one part in 10^12, which absorbs a
  last-bit difference in a transcendental and nothing a coordinate could carry.

A Rust capability printed as an outcome lists its members in the order the TypeScript object
literal defines them (`HarnessPlugin::members`), because that order numbers the refs.
A member that is not a method prints through `HarnessPlugin::describe_member`, which the runner
calls in the same order, so any ref it registers numbers in place. The actions plugin's
`scriptRealm` (`{transaction, budget}`) is the one such member so far. The TypeScript needs no
counterpart: canonical JSON already prints a nested object.

## The divergence ledger

`crates/plugin-conformance/divergences.json` lists each kept Rust divergence from the TypeScript
that a vector case observes or a Rust test pins, once, by `id`, with a `summary`, the `reason` it
is kept and when it was `decided` (`crates/plugin-conformance/src/exceptions.rs` documents the
fields). Kept divergences that nothing pins yet are not in it: `docs/research/divergence-ledger-audit.md`
lists them, and each enters the ledger once a test pins it. An entry needs `observedBy`,
`pinnedBy`, or both, and a malformed entry fails every replay at load.

`observedBy` names the vector cases that show the divergence. Each is a `file` and `case` and one
of two forms. `movedCallback` says Rust logs `callback` in trace step `actualStep` where the
TypeScript logs it in `expectedStep`, and replay moves it back before comparing. `valueAt` says
that at `path` (`$[<step>]`, then the path a replay failure prints) the TypeScript holds
`expected` and Rust holds `actual`, and replay puts `expected` there. The rest of the trace still
compares exactly. An observation whose trace no longer shows the divergence, or whose case never
ran, fails the replay. `replay:check` also fails when no receipt lists an entry with `observedBy`
in its `exceptions`.

`pinnedBy` is `<path from the workspace root>::<test fn>`. Load checks only that the file defines
`fn <test fn>(`. That proves the named test exists, not that any checked command ran it.

`differentialSkip` lists `{ "fn", "when" }`: differences on `fn` that `differential` does not
count as a mismatch, because they are this divergence. The predicate is code in
`src/differential/<crate>.ts`, keyed by the entry's `id`, and `when` says in words what it
accepts. It sees the input and both outcomes, it can call the TypeScript again, and it can ask the
function server what the platform math library answers, so it accepts the difference the entry
describes and nothing else; a function the entry does not name compares as before. A skip without
a predicate, a predicate without a skip, or a skip whose `fn` no crate's suites hold fails the run,
so removing the entry removes the allowance. A skip for a function of another crate's table is
left to that crate's run.

`PLATFORM-MATH-COS-SIN` and `PLATFORM-MATH-ATAN2` are the two that use it. Rust takes `cos`, `sin`
and `atan2` from the platform math library and the TypeScript from the JavaScript runtime, and the
two can round the last bit differently. The canonical comparison's relative tolerance of `1e-12`
absorbs one ulp in most outputs, but not in three cases. A safe-integer output compares exactly
(`rotateAbout` about a pivot at `y = -4915517297019373`). The ulp can flip a branch
(`normalizePdfQuad`'s sort of near-tied corners). And it can survive cancellation in the
translation terms: `rotateAbout({ x: 0, y: 7e11 }, 5e-323)` with a cosine one ulp below 1 moves
its last member from 0 to 2^-13 (about 1.2e-4). No fixed bound covers those.

So the rule in `src/differential/platform-math.ts` uses the platform library's actual answers. On
a mismatch in a function the entry names, it records the distinct `Math` calls the TypeScript
makes on the input and asks `function-server` for the platform's answer to each (a `{"math"}`
request, numbers as the bits of the double, so `-0` and NaN cross exactly). Each answer must be the
runtime's or a double next to it; one further out refuses the input and names the call and both
values. The TypeScript then runs once more with exactly those answers, and a call that run makes
for the first time is asked for in turn, for at most four reruns. Rust's outcome is accepted only
when it equals that run under the same canonical comparison. A port that reorders near-tied
corners, or moves the translation by anything other than the library's own last bit, still fails,
even where some other one-ulp answer would have reached its outcome. A server that cannot answer,
or an input with no `Math` call, allows nothing.

The rule assumes the ported code calls the library as the probe does: `f64::cos`, `f64::sin` and
`y.atan2(x)` on the arguments the TypeScript passes. The probe reports the library, not the port's
call of it, so it does not guard a Rust wrapper that changes the call itself. Its cost is one
server round trip per distinct call and one rerun of the TypeScript, paid only on a mismatch in a
ledgered function. Each entry's `pinnedBy` test (`crates/plugins/geometry/tests/platform_math.rs`)
holds the recorded input to the same rule with Rust's own answers, so it passes on a platform whose
library agrees with the runtime and on one a ulp away.

`differential` prints, per function, how many inputs a ledger skip allowed, and in its last line
the total and the count per entry:
`37 functions, 370000 inputs, 0 mismatched, 5 allowed by the ledger (PLATFORM-MATH-ATAN2 5)`.

`differential` calls each function of a crate's function suites on the TypeScript and, through
`crates/conformance-function-server`, on the Rust, with inputs fast-check generates from the
arbitraries in `src/differential/<crate>.ts`, and compares the outcomes canonically. On a mismatch
it prints the shrunk input as a function case to paste into the suite. `geometry` is the only
crate so far.

Shrinking evaluates at most `--shrink-limit` candidates per mismatch, 10000 by default. fast-check
shrinks a double by halving its distance to the target in the order of doubles, so a mismatch that
needs two values within a few ulps of each other, such as a near-tie in `normalizePdfQuad`'s sort,
moves a few ulps per step and never finishes. Past the limit the remaining candidates count as
passing without being run, and the case printed is the last input that failed, judged again with
the ledger as any case is. The output then says
`shrinking stopped after 10000 attempts; this case may not be minimal`: the input reproduces the
mismatch, but a smaller one may exist. Otherwise it says `shrunk in <n> attempts`. The limit is a
count, not a time, so a seed prints the same case on any machine; a non-default limit is named in
the first line, since the case repeats only with it. The run still exits 1. The mutations recorded
in `docs/research/conformance-verification.md` shrink to the end in at most 3023 attempts.

The last full runs, with their seeds, counts and the mismatches they found, are recorded in
`docs/research/conformance-verification.md`.

## The fake engine

`src/fake-engine.ts` and `crates/plugin-conformance/src/fake_engine.rs` answer `engine-core`'s
`Engine` and `DocumentHandle` contract from `engine`:

```json
{
  "documents": {
    "a": {
      "id": "a",
      "local": true,
      "security": {
        "allows": ["doc.render"],
        "passwordPrompt": { "state": "none" }
      },
      "pages": [
        {
          "index": 0,
          "ref": { "kind": "objectNumber", "objectNumber": 1 },
          "...": "a PageLayout"
        }
      ],
      "responses": [{ "path": "metadata.get", "value": { "title": "x" } }]
    }
  },
  "responses": [
    {
      "path": "open",
      "args": [{ "kind": "bytes", "id": "a" }, {}],
      "defer": "open-a"
    }
  ]
}
```

Every asynchronous call is logged and answered by the first entry whose `path`, `pon` and `args`
match; `args` compares canonically, and an entry without it matches any arguments. An entry with
`times` is consumed that many times; one without is sticky. It answers with `value`, `error`, or
`defer: label`. A successful response may also carry `events`: they publish synchronously, in order,
before its promise resolves, including when a later `settle` completes a deferred response.
Publication stays bound to the originating open handle; a same-id reopen owns a distinct stream
and page registry, even when old responses settle or retained old methods run afterwards. An
error publishes none. Event listeners are isolated through the runner's report sink, and the
cursor is the highest observed `origin.serverId`.

Pages are addressed by `PageRef.objectNumber`. `page(ref)` is a synchronous address without data;
its service calls check the current page registry and reject `EngineError(NotFound)` for a missing
page. A layout event replaces that registry before listeners run. `pages.list` answers a current
`{pageCount, pages, namedPages}` snapshot. Each `PageLayout` uses page-space boxes, `pdfCropBox`,
`tabOrder` and the current ref spelling. Page services log `page.<service>.<method>` with `pon`.

All shared document and page services exist, including render policy, actions, attachments,
redaction, signatures, outline, page forms and page measure. Only the current contract's service
members exist: `metadata.get` and `metadata.custom.get` are methods, while `metadata.read`,
`forms.applyEffects`, `pages.move` and `page.geometry` are absent. The exhaustive service-member
tables are checked against the upstream interfaces. `forms.submit` is optional and requires
`services: ["forms.submit"]`.

`local: true` applies the local-engine brand to the document and pages and exposes fonts, pieceInfo,
version, downloadLayer, downloadToFile and raw page render/appearance methods. `services` can expose
individual local extensions for targeted fixtures; real local-engine checks require the brand.
`lacks` deliberately produces a malformed handle by hiding a named member; it does not make a
required upstream member optional.

`objectNumbers` seeds held numbers; `take()` removes one and `held` counts those remaining. A
successful `reserve(count)` fills the fake pool to that count with deterministic increasing numbers,
refusing nonpositive or noninteger counts. This is a table fake, without a background refill or
remote editing session; it does not reproduce local scheduling or object-number loss transports.
`with(facts)` returns the same table handle and `setWorkingSet` accepts hints without changing answers.

Fallbacks are `open` (document keyed by input id), `pages.list` (the registry), `render.getPolicy`
(`continuous`), `objectNumbers.reserve` (the deterministic fake pool), `close` and `destroy` (void).
Every other unanswered call rejects `FakeEngineUnmatched`, and generation refuses the trace unless
`allowUnmatched` is set. Named responses always take precedence over fallbacks.

An `open` that no entry answers and whose input `id` keys no document falls back to
`defaultDocument`, when the engine spec names one: `{"defaultDocument": "workshop", "documents":
{"workshop": {...}}}`. It is for a plugin that opens scratch documents under ids it mints (the
stamp asset engine), where the case cannot know the id in advance. Without it that open rejects
with `FakeEngineUnmatched`.

An error the engine rejects with, from an entry's `error` or from a `settle` step that settles an
engine call's `defer`, is the class a real engine throws. One named `PermissionDenied` is built as
`engine-core`'s `PermissionDenied` (`makeEngineError`; `engine_error` on the Rust side, which sets
`ErrorClass::PermissionDenied`), because the kernel's `toPluginError` maps refusals by class and
not by name. Every other error, and every error a `settle` step hands to a scripted callback or a
vector hands in as an argument, stays a plain `Error` with the name and members it spells.

Synchronous reads come from `security` and are not logged, because how often a selector runs is not
behaviour. `allows` takes a list or `"*"`. `allowsAnnotation` takes create/update/delete/set-group overrides; create defaults to
`allows('doc.annotate.create')`, update/delete to `allows('doc.annotate.modify')`, and set-group to
false. `allowsField` similarly takes fill/sign/set-group overrides; the defaults use
`doc.forms.fill`, `doc.sign` and false. `fieldRights` exposes those coarse defaults. These are
fixture decisions, not a second implementation of the engine's collaboration resolver. Security
reads are `state`, `scope`, `identity` and `passwordPrompt`. Successful `security.unlock` updates
`state` from its `DocumentUnlockResult.security` and derives `passwordPrompt` with the shipping
helper before settling. A `security.rawScope` fixture delegates capability, collaboration and
field authorization to the shipping scope resolvers with the current state's PDF bits; its
expanded `scope` and authorization getters therefore reflect an unlock. Explicit decision
fixtures (`allows`, `allowsAnnotation`, `allowsField`) remain available for targeted cases.

Every call returns an `AbortablePromise`. An abort is logged as `{abort: <index of the call>, reason}`
and rejects with `AbortError`. An answer that arrives after an abort is still mapped (an `open`
still makes its handle) and then ignored, as the TypeScript's `resolve(map(value))` does.

## The probe

`src/probe.ts` and `crates/plugin-conformance/src/probe.rs` are a plugin configured entirely by the
vector, for testing the kernel without any real plugin's behaviour. The config is documented on
`ProbeConfig`; every hook logs as `<id>.<hook>`.

Every probe uses the upstream `create(ctx) -> { api, connect? }` contract. `state` is cloned per
instance; `createThrows` tests construction failure. `connect` configures a synchronous connection:
state/active watches, a replacement state, staged-page reads, declared sibling `tryGet`, document
and capability listeners, and owned cleanup (which may throw, reject or defer). `sameAs` returns an
earlier probe definition; instrumentation preserves its object identity.

The API reaches `PluginContext` directly: `replaceState`, `mergeState` and `sameState` use named pure
transitions through `ctx.state.update`; there is no action adapter. `getPage(pon)` reads an object
number and `pageOf(refOrIndex)` resolves a ref or display index. Events, waitFor, serialQueue,
latest, acquire, permissions and guarded document calls use their public context members. The `API`
array in `src/suites/kernel.ts` defines capability function-reference order and must match `probe.ts`.

### Schema 2 and Rust replay migration

`SCHEMA_VERSION` is 2 for every envelope; function-case payloads are unchanged. Rust must reject
unknown versions and explicitly migrate its trace type, parser, comparison, probe member order,
fake handle contracts and scenario inputs. Schema 1 action records cannot be translated losslessly:
`stateChanges` reports committed state, and `documentEvents` reports public lifecycle events. There
is no record for a same-identity transition, and no fabricated core actions. State snapshots still
record request order, pending tabs, leases' results and committed pages. Construction logs now land
in the first trace entry. The checked-in vectors are intentionally not regenerated by this change.

The kernel scenarios change from 110 to 106: 97 names survive, nine cases are renamed/replaced, and
four are retired. The replacements preserve surviving behavior through the current API:

| Former case                            | Current case                             | Coverage                                                           |
| -------------------------------------- | ---------------------------------------- | ------------------------------------------------------------------ |
| close-during-init                      | close-during-policy                      | Close joins the real final async bring-up read, then cancels       |
| close-during-init-then-init-fails      | close-during-policy-then-policy-fails    | Late failure still cancels after close                             |
| close-joins-a-pending-init-on-its-turn | close-joins-a-pending-policy-on-its-turn | Open and close settlement timing at that await boundary            |
| effect-setup-failure-rolls-back        | connection-setup-failure-rolls-back      | Throwing synchronous connect rolls back                            |
| dispatch-and-watch                     | state-transitions-and-watch              | Replacement/merge/identity transitions and committed notifications |
| a-listener-dispatching-mid-pass        | a-listener-updating-state                | A state listener applies another transition                        |
| connect-dispatches-and-listens         | connect-updates-and-listens              | State write, staged pages and lifetime-owned listeners             |
| controller-geometry-and-pages          | controller-pages                         | Live getPage/pageOf/assertPageRef and scope resolution             |
| page-space-at-the-origin               | invalid-page-identities                  | Ref misses and valid zero-top pdfCropBox metadata                  |

Retired definitions: `destroy-during-start` deferred a workspace `init` before another plugin;
`destroy-during-the-last-init` deferred the final `init` before effects; `destroy-during-a-start-that-fails`
rejected that pending init after destroy; `a-plugin-with-no-reducer` dispatched SET into a definition
with `reduce: null`. Upstream commit `4fc1a32af` deletes init/effects/reducers/dispatch and makes
construction and connect synchronous (`packages/core/main/src/types.ts` PluginDef; `kernel.ts` start
and bringUp). Those hook boundaries cannot be deferred in a conforming probe. The surviving start
failure, destroy, rollback, state identity and pending engine-read cases remain active.

Only the coordinate-conversion portions of the two page cases are retired: upstream `c053c3d33`
deletes `ctx.geometry` and its PageSpace cache. Current getPage/pageOf preserve layouts, including
nonzero `pdfCropBox` and zero-top PDF crops; those reads are active. No local geometry bridge replaces
it. `audit:kernel` executes all 106 cases and checks every refusal's step, error name, code and message;
success cases must have none. `test:harness` checks lifecycle outcomes, cleanup, page reads and exact
callback turns. Other suite-input migrations and regenerated vectors follow separately.

## Instance ids

The kernel numbers every document instance `<id>#<n>` from one counter shared by every kernel in
the process, so a raw trace would depend on how many cases ran before it. Before each case the
runner reads the counter (it opens a document in a throwaway kernel) and afterwards rewrites every
`<id>#<n>` with `n` above that base to `n - base`. That is what a kernel whose counter starts at
zero writes, and the Rust kernel counts per kernel. The first reading also pushes the counter past
1,000, so a latest-lane run id (`<lane>#<n>`, counted per lane from one) is never mistaken for an
instance id. Slice lease ids of workspace plugins (`<plugin>#<n>`) are counted per store and are not
rewritten either.

## Module state

Two generator-side rules keep module-level state from leaking between suites and cases. Neither
has a Rust counterpart, because the Rust side builds a fresh kernel and fresh plugin state for
every case. `src/staleness.ts` imports every suite module before it emits any, as `generate.ts`
does, because a scenario suite may name a factory another suite's module registers. And a stamp
case loads its own copy of the stamp source tree: `src/loader/instance-hook.mjs` is a resolve hook
that carries a `?stamp-instance=N` query from the importing module down to every module under
`packages/plugin/stamp/src`, so the asset engine's module-level id counter starts over per case.

## Time and ordering

The generator runs under `@sinonjs/fake-timers` 15.4.0 with `now: 0`, faking `setTimeout`,
`setInterval`, `Date` and `performance`, and nothing that would change microtask order. The Rust
runtime's clock (`crates/epdf-kernel/src/rt.rs`) reproduces its rules: delays truncate to whole
milliseconds, a zero delay scheduled while the clock advances becomes one, and timers fire by
(deadline, insertion order).

Microtask order is the hazard every port meets first. Two chains that the TypeScript interleaves
must interleave the same way in Rust, and the rules that get them there are in `rt.rs`: a spawned
future's first poll is inline, awaiting any promise costs a turn, and `rt::returned(future)` adds the
turn a JavaScript caller spends resuming after an `async` function it awaited. The kernel's first
replay had 13 of 43 cases out of order until those rules were in place, and every one of them was a
missing turn.

The other hazard is reference identity. A pure session transition that returns `state` means
"no change": the state cell skips its notification. `watch` compares with `Object.is`, so a selector
returning a fresh object fires on every change, while one returning a retained member fires when
that member is replaced. Rust needs an explicit comparison with the same observable behavior.

## Adding a plugin

1. Add `src/suites/<id>.ts`: `registerPlugin('<id>', {factory, tokens})` and export `suites`.
2. Run `vectors`, then `coverage`, and read `vectors/coverage.json` for the plugin's files. Every
   uncovered line is either reached by a new case or explained in `multiplatform-plugins-status.md`.
   A file's `unsnapshottedOnly` ranges are lines that only `snapshot: "none"` cases reach. They
   count as covered, but no vector compares the state they leave behind, so a reducer listed there
   wants a case that snapshots its slice. The top-level `unloaded` list names ported files no
   generator imports at all, which c8 would otherwise leave out of the report; a file of the new
   plugin that shows up there is either type-only or untested.
3. In the plugin's crate, implement `HarnessPlugin` behind the `harness` feature and add a test
   that calls `assert_suite` for each of its vector files.

## Fixtures

`fixtures/signature/fixtures.json` holds the keys, certificates, CMS blobs and recorded signatures
the `core/signature-*` vectors are made from. Key generation, ECDSA and RSA-PSS signatures are
random, so `fixtures/signature/generate.ts` runs once and its output is committed; the suite only
reads it, and `vectors:check` stays deterministic. Re-running the script replaces every key and
changes every vector that embeds one. The Rust test host reads the same file for the keys its
scripted WebCrypto hands out.

Current text-layout and frame fixtures (Task12b2a):

- A `page.text.layout` response/settlement stores `{ "$textLayout": snapshot }`, where
  `snapshot` is a current page-space `PageGeometrySnapshot`: runs use `start`,
  glyphs use `loose`/`tight` with `space`/`empty`, and quads have semantic corner
  names. The fake reconstructs **shipping** `createTextLayout(snapshot)` in its
  existing result mapper, for both immediate and deferred success. Only this
  method interprets the marker. Rust Task13 must reconstruct its text-layout
  implementation from the same recorded snapshot; JSON never embeds functions.
- A scenario's `clock: { frames: true }` passes the current kernel HostClock:
  monotonic fake `performance.now()`, fake timer `after`, and 16 ms `nextFrame`.
  Without it the host is frameless. The shipping instance clock owns lifetime
  cancellation. The retired stage `config.scheduler` is never passed to a plugin.
- Pure cases record named shipping transitions and their positional arguments.
  Selection layout probes record page-space geometry, including converted points
  and grids. Geometry normalizer cases call engine `normalizePdfQuad` with four
  recorded PDF-space points; page-transform cases carry current page size/scale.
- Seven historical definitions are retired: four `pdfToContentMatrix` cases
  (`origin`, `offset`, `negative`, `extra-members-ignored`, removed in c053c3d33),
  selection `reduceSelection/page-loaded{,-again}` (4fc1a32af removes loaded-page
  session state; current page-mirror scenarios retain loading coverage), and
  search `unknown-action` (4fc1a32af removes action dispatch; no shipping unknown
  action transition). Exact historical definitions: `git show
6bba125f9:tooling/plugin-conformance/src/suites/{geometry,selection,search-reducer}.ts`.
  Other old geometry targets have current shipping replacements, including
  engine page/PDF conversions and quad normalization; they remain active.

Run `node --import=tsx --conditions=development --test test/current-suites.test.ts`
from this package to audit all 1,287 owned definitions and the text-layout/frame
seams. The explicit refusal table includes deliberately malformed grid inputs
and the independently reproduced shipping paged-empty camera refusal
(`stage/src/services/scene.ts:itemRect`); Task13 must preserve the observation
without an accidental Rust panic, and Task14 owns any upstream follow-up.

### Current live annotation fixture port

`annotation-live` registers the shipping annotation plugin under its real `annotation`
id/token. It is a distinct fixture factory from the legacy `annotation` factory while
unmigrated suites remain. Its helpers use the reviewed `annotation-current-fixtures`
records, page-space layouts, immutable object/base-index refs, explicit object-number
pools, flat `annotations.list` answers and real `apply` ChangeOps. Typed confirmation
builders construct complete result/event envelopes before execution. They never inspect
or reinterpret calls. Confirmed events publish before their call settles, and a local
`origin.tx.id` equals the actual queue request's `opId`; deferred dependent writes must
be confirmed in document order. No old annotation service method is restored.

This factory supplies deterministic host entropy only to the shipping UUID generator's
16-byte `Uint8Array` requests. At case start its counter is zero. Each request gets
zero bytes with a big-endian uint32 counter in bytes 12–15, starting at 1. Other crypto
requests delegate unchanged. The shipping UUIDv7 generator writes the fake clock's
48-bit millisecond time and UUID version/variant bits into those bytes. A hold gets its
ID when staged, before its timer sends it. One sequence serves every document in that
case; it resets for the next case. Case-end cleanup restores the exact prior own-property
descriptor (or deletes the temporary own property when the method was inherited), without
changing the prototype. The same cleanup applies to runner/construction errors and
refusals. Only `[annotation]` console errors are routed to the scenario callback log;
other errors still reach the host console and the independent live audit.

Task13 must reconstruct this explicit fixture port, the current nested capability nouns
and dotted method traversal with the final containing object as receiver. Resolve getters
at invocation time, once per segment; retain ordinary getter errors and the rule that
function refs accept no method. Keep the schema 2 trace envelope: this addition changes
method paths, records, session state, pending/confirmed sequencing and result payloads,
not the envelope version. `plugins/annotation-reconciliation.json` is a new suite target
for the later vector/replay task; no vector is written by this migration. All 115 original
live definitions map to 149 current cases: nine renames, no retirements and 34 additions.
The first 49 definitions and all 25+2 historical reconciliation mappings are in
`historical/task-12b2b1b-i/`; the remaining 66 definitions and whole-family accounting are
in `historical/task-12b2b1b-ii/`. Current comments/grouping/hover/markup/tools use direct
nouns and explicit typed answers; the hover fixture lends widgets through `lend`, never
through an annotation engine list. `born` uses the shipping drawing bounds for confirmed
creates. Named malformed BinarySource cases preserve exact errors plus valid recovery;
ordinary cases never accept accidental missing methods, stale refs or callback failures.

Run `node --import=tsx --conditions=development --test test/annotation-live.test.ts
test/annotation-live-ii.test.ts` from this package for the current live boundary. The tests
assert actual successful state, current ops/results/events, complete per-kind read schemas,
exact intended refusals/diagnostics and global cleanup. Legacy annotation helpers/UUID
shims remain solely for the eight B2/B3/C consumer files listed in `family.json`; those
owners migrate them, then global closure removes the bridge. Its three compiler diagnostics
remain deferred and its obsolete surface is never a current replay target.

The direct live tests additionally pin a narrow failure-callback reentry edge. A refused
create first emits its write-failed occurrence, then processes dependent refusals and
notifies the changed view. Ordinary disappearance/refusal synchronously forgets its
selection/draft. Re-entering move/up from the failure callback is safe, and its dependent
update is aborted. This special reentry can leave an internal selected ID for a missing
record; public selection/get/anchor/chrome/render reads are empty or disabled, and the
draft is null. Preserve that exact current ordering/observation in Task13; it is separate
from the ordinary H3 cleanup assertions and is not evidence of a public H3 crash.

### Current form core and shared UUID host input

`form-core.ts` calls the current shipping index, prediction, projection and selection
functions. Its 101 original cases map to 99 current pure cases and two actual-kernel
status cases in `form-core-lifecycle.ts`; a third lifecycle case independently checks
pending values, successful confirmation, rollback and field permission refusal without
an annotation plugin. Complete archived inputs, exact mappings, intentional malformed
inputs and reconstruction details are in [the form history](historical/task-12b2b2-i/README.md).

`form-current` is an isolated registration of the actual form plugin, with its real id,
token and settings/create/state/connect. It takes complete current records from
`form-current-fixtures.ts`, with explicit `FormSnapshot.widgets`, flat field properties
and current refs. Its typed static value-set answers carry a full ChangeResult,
FormMutationMeta and `forms.valueSet` event before settlement. It adds no old method
aliases or console wrapper. The original `form-fixtures.ts` remains for the deferred
stamp/signature consumers; it is not the current replay API.

`case-entropy.ts` now owns the existing annotation fixture's UUID host input. Annotation
and form factories join one sequence per case, across both factory orders and every
document. The byte algorithm, delegation and exact descriptor/absence cleanup are
unchanged. Annotation keeps its scoped console owner; form installs no console hook.
Run `node --import=tsx --conditions=development --test test/form-current.test.ts` for
current form semantics, shared entropy, exact diagnostic expectations and archival
accounting. No vectors or Rust replay code are updated by these input migrations.

### Current form fill and design inputs

`form-fill.ts` and `form-design.ts` retain all 60 original names with current
shipping behavior. [The fill/design history](historical/task-12b2b2-ii/README.md)
links exact BASE source/inputs, the exhaustive before/after digest manifest,
removed-door replacements and the verified upstream no-annotation handler
refusal limitation. The separately accounted scripting46/actions13 complete the current form family
alongside core102 + fill31 + design29.

`form-live-fixtures.ts` builds complete typed static apply answers and current
page-space rows over the reviewed factory. Its distinct diagnostic host records
only `[form]` console errors, installed before annotation and restored after it;
that fixed order, current bundle/ref-map schemas and the form-owned widget lender
are Task13 replay seams. Shared entropy and the reviewed current factories are
unchanged. Run `node --import=tsx --conditions=development --test test/form-live.test.ts`
for independent operations/results/permission/event/schema/lifecycle assertions.

### Current form scripting and actions inputs

All original220 form cases now map to current shipping behavior; current221
includes the additional lifecycle case. [The scripting/actions history](historical/task-12b2b2-iii/README.md)
contains all59 remaining archives, before/current digests, aggregate accounting,
removed-door evidence and Task13 host contracts. `form-script-fixtures.ts` uses
an actual detached actions realm for direct controller effects, and the reviewed
current form factory for native writes. Independent assertions pin complete
K/V/C/F results and sandbox inputs, native ops/facts/public values, authority,
exact diagnostics and host cleanup. Run
`node --import=tsx --conditions=development --test test/form-script.test.ts`.
The deferred form helper remains solely for stamp/signature consumers; both
legacy bridges and the68 deferred compiler diagnostics remain open. Preserve
the separately observed form-pipeline print policy gap and action-executor M14
gate; no source behavior is changed here.

The `no-sandbox-host` replacement now tests the actual enabled lazy default
realm with no injected factory and an explicitly authored form
`validation: 'none'`. Normal/detached no-run transactions and native confirmed
values are checked with empty diagnostics. Default VM execution is a separate
D/12c/13 coverage gap: the current tsx loader injects `__name` into the prelude
and the real default VM rejects it. No factory/prelude substitution is hidden
in the fixture; the original no-realm assumption remains archived.

### Current measurement oracle

`measurement-current` registers the shipping measurement plugin with its real
settings/create/state/connect and reuses `annotation-live`, interaction and the
reviewed shared case entropy. `measurement-fixtures.ts` authors complete current
page-space viewports, scale results/facts and static annotation confirmations
before execution; it never translates an obsolete runtime request.

The measurement suite retains61 original names and adds3 explicit `pageScaleOf`
projections. Pure cases call actual named model/scale functions with recorded
current argument tuples, including direct page size. Current engines require
`page.measure`; former optional-service inputs are archived and their live
replacements use the required service with persistent scales. The retained
shipping missing-service defensive branch has no active live malformed-engine
vector in this slice. The local fallback transition is covered directly.

Run `node --import=tsx --conditions=development --test test/measurement.test.ts`.
Exact original family inputs/source/channel history is under
`historical/task-12b2b3/`; current measurement mappings, partial-behavior
retirements, source evidence and Task13 replay contracts are under
`historical/task-12b2b3-i/`. Keep schema2 and exact named thrown/rejected/returned/
callback/report outcomes, stable-born refs, mutation metadata and current
float-derived labels. Legacy annotation/form/stamp fixtures remain for deferred
consumers until their owners migrate them.
