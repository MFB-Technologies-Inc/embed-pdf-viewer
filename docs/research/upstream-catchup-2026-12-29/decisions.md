# Decisions, upstream catch-up 2026-12-29

One entry per decision or known-red item, in job order. Details are in each job's report under
`reports/`. The five decisions taken before the work, D-1 to D-5, are in the
[plan](../../superpowers/plans/2026-12-29-upstream-catchup.md#decisions).

## Known red

| Entry | What is red at the starting tip `5cc1a41818` | Owner |
|---|---|---|
| CU-C0-D1 | `rust-coverage:check`: `tooling/plugin-conformance/vectors/rust-coverage.json` was stale | closed by CU-I in `8b17a9ba2a` |
| CU-C0-D2 | `@embedpdf/core-fonts`, `test/standard-fonts.test.ts` "are what the fork font data gives" | none: this checkout lacks a file it reads |
| CU-C0-D3 | `tooling/dotnet-parity` gate | none here: its README asks for a fresh capture first |
| CU-C0-D4 | engine-conformance `typecheck`: two `TS2352` in `src/generate-change-vectors.ts` | open since the 2026-11-30 catch-up |

## Decisions

### CU-C0-D1: `rust-coverage.json` stays stale until the integration

The file was last measured in `f4df65dd5c`, and fixes under `crates/` have merged since, so its line
ranges have moved. Regenerating it at the starting tip changes 429 lines and takes the replayed lines
from 73,592 of 136,148 to 73,647 of 136,259. We didn't commit that. The plan regenerates coverage
only on the integration branch, and every port moves the ranges again. The cost is that
`rust-coverage:check` says nothing until CU-I.

### CU-C0-D2: the font data test fails wherever `runtime-src` is checked out without its gclient files

The test reads `third_party/freetype/src/src/psnames/pstables.h` in
`packages/engine/runtime/runtime-src`. That file comes from gclient, so a plain submodule checkout
doesn't have it. The test skips itself when `runtime-src` is absent, but CU-M needs the submodule.
CU-C1 of the 2026-12-18 catch-up found the same thing.

### CU-C0-D3: the .NET parity gate is recorded, not re-pinned

`tooling/dotnet-parity/run.mjs` stops at once: the manifest names packed viewer tarballs under
`/tmp/j6-restored-packed` that only existed in the container of its last capture. Its pins also
belong to runtime `1461b0c5`. That is CU-C8-D4 of the
[2026-12-18 decisions](../upstream-catchup-2026-12-18/decisions.md) again, and new hashes over old
records would still be the wrong fix.

### CU-C0-D4: the two `TS2352` errors stay

`tooling/engine-conformance/src/generate-change-vectors.ts:1475` and
`tooling/engine-conformance/src/generate-change-vectors.ts:1848` convert an object whose keys
TypeScript only knows as `string` to a `Record` with named keys, and `tsc` refuses the conversion.
The generator runs through `tsx`, which doesn't check types, and `changes:check` passes, so the
vectors aren't affected. We leave both, as every catch-up since 2026-11-30 has. The cost is that
`engine-typecheck` stays red, and a new type error there shows only in the comparison with the
baseline.

### CU-C0-D5: the baseline's wasm payload is linked here, because none is published for the tip

`runtime-payload-hash.sh` gives `57e998dc53468d12` at the starting tip and no release has it. The
newest one is `runtime-payloads-16ed1595a1f74815`, built at `9aeb3728f0`, and `crates/epdf-engine`
has changed since. We linked the payload with `scripts/link-wasm-payload.sh` from the published
`wasm32-eh` slice of runtime `2efde111cd`. Its `libembedpdf.a` has the sha256 the release notes of
`16ed1595a1f74815` give (`e893cbc1...`), so PDFium is the same and only the Rust core is newer.

The cost: a linked payload has no `.payload-source` marker, so `fetch-payload.sh` never replaces it.
Whoever changes the runtime or `crates/epdf-engine` has to run the script again. Since CU-M that is
`scripts/wasm-payload.sh` (CU-M-D1).

### CU-M-D1: one script links the wasm payload, and it needs `CARGO_TARGET_DIR`

CU-C0 and CU-R each had one. We kept `scripts/wasm-payload.sh`, because it links the local slices the
rest of this catch-up needs, and deleted `link-wasm-payload.sh`; it is in the history at `105e7b5773`.
The one we kept now deletes the old payload first, `wasm-inline.js` included. The cost: until
`@embedpdf/engine-runtime` is built again, that file is missing.

### CU-M-D2: unpacked headers are touched

`fetch-libpdfium.sh` unpacks with the archive's file times. `crates/pdfium-sys/build.rs` runs again
only when a header is newer than its last run, so a slice packed before that run leaves the old
bindings in place without a word. `scripts/wasm-payload.sh` and `scripts/native-runtime.sh` touch the
headers after unpacking. `tar -m` in `fetch-libpdfium.sh` would fix it for everybody, but that file is
part of the payload hash, so the change belongs with a release and not here.

### CU-M-D3: the lockfile starts from upstream's

`pnpm install --lockfile-only` on the fork's old lockfile picked `svelte` 5.63.1, which neither side
had locked. On upstream's it adds only the fork's own tooling. We committed the second one.

### CU-V-D1: a member the Rust doesn't have fails its case with the task's name

A harness member the port lacks panics with `not ported (CU-K3): ...`, so a missing capability is a red
case and never a compile error. A case has a platform only when it asks for one, which leaves the older
cases measuring what they did before. The cost: most of the new plugin cases stop at K3's message and
hide their own failure until K3 lands. Replay after K3 before you plan K4 or the plugin tasks.

### CU-V-D2: `ChangeAuthority::require` gets a step in CU-E2

It answers `Forbidden` where upstream answers `ProtectedDocument`
(`crates/epdf-engine/src/features/changes/applier.rs:57`). The difference is older than this catch-up,
and only the error code is wrong: the change is refused either way. We put it in CU-E2 because
`signing-field.json` is the vector that sees it. The cost is that a signature task changes the answer of
every change kind.

### CU-V-D3: one timestamp case is replaced

`only-a-document-timestamp-may-leave-the-field-out` tested a rule #1289 removed. In
`timestamp-field.json` it became `a-timestamp-carries-no-appearance`. The new rule, that any signing may
leave the field out, is in `signing-field.json`.

### CU-V-D4: `signing-field.json` records the wording of two refusals

It holds the messages of `SignatureRefused` and `ProtectedDocument`, and `lockedBy`. It doesn't hold
`Forbidden`'s, because the Rust words that one per layer (`permission denied (engine-local)`). The cost:
a wrong `Forbidden` message passes.

### CU-V-D5: sync drops, aborts and the printer stay Rust tests

A vector would need members for a second author, a clock and a printer that only these tests use. The
port tasks write them as Rust tests from the lists in `reports/CU-V.md`. The cost: nothing notices when
upstream changes those rules next time, except a reader of the upstream diff.

### CU-V-D6: the probe listens to `idChanged` everywhere

Its cleanup takes one more turn, which moved two cases of `kernel/turns.json.zst` and two numbers in
`tooling/plugin-conformance/test/harness.test.ts` with no upstream cause. Making it opt-in would have
kept them still, and would have missed the `view-manager` case that shows the event.

### CU-I-D1: three kinds of invalid BER stay unreadable

`crates/plugins/signature-core/src/der.rs` refuses three things that `asn1js` reads: an indefinite length with nothing
after it, an end-of-contents element not written `00 00`, and a member that runs past its definite parent when bytes
follow. A signature written that way reads as unreadable here, never as valid. The refusals predate this catch-up. The
cost: upstream may show details of such a signature where we show none.

### CU-I-D2: the evidence tests are re-pinned for three catch-ups at once

`tooling/plugin-conformance/test/*.test.ts` outside `test:harness` had 11 failures of 782 at `5cc1a41818`, because the
2026-12-07 and 2026-12-18 catch-ups didn't re-pin them. All 782 pass now. The scripts are in `scripts/cu-i/`, and the
cases the last three catch-ups added are in `tooling/plugin-conformance/historical/catchup-2026-12-18/` and
`tooling/plugin-conformance/historical/catchup-2026-12-29/`. The cost: a cause from the two older catch-ups can be told
from this one's only by reading the case. No script in `package.json` runs these tests, so they'll drift again
unless somebody adds one.

### CU-I-D3: what upstream's viewer still can't do on the Rust kernel

`scripts/cu-i/viewer-rust.sh` runs `packages/viewer/main/test` unchanged against the viewer on the Rust kernel. It
showed these bugs, all older than this catch-up, and CU-I fixed them:
a second viewer on a page, the members `canOpenFiles`, `getTextItem`, `getFamilyOfCss`, `getWidgetFontCss` and the
annotation plugin's `duplicate`, the snapshot tool, commands run with a `File`, and an app's `PluginError` losing its
code. These differences stay:

- `identify` and `declineIdentity` of a cloud document's grant (upstream `0639329d7a`, 2026-10-27) aren't ported, so the
  visitor form of a grant doesn't show. That is a feature of its own. `NOT_PORTED` in
  `packages/core-wasm/test/members.test.ts` names the two, and the test fails for any other member upstream adds.
- An app's own plugin with a `create`, a `state` or `settings` is refused (`UNSUPPORTED` in
  `packages/core-wasm/src/kernel.ts`), and the viewer that lists one shows no document.
- A function inside `appState` reaches a command as `{ "$fn": ... }`. The Rust setting holds JSON only, accepted as C5-M3
  on 2026-11-03.
- An app trust port that calls `trustedCertificates()`'s result reads as a gap (CU-C8-D2 of the 2026-12-18 catch-up).
- React may throw `Capability "render" requires an active document.` once while a document is replaced, and then draw
  again. It comes from telling the viewer of changes once a frame: with the change told at once, the error is gone.
- The kernel's wasm loads before `<embedpdf-viewer>` is defined. `packages/rust-viewer-bundle` starts loading it on
  import and defines the element after it, so an element in the page's HTML shows its document a little later than
  upstream's, and code that looks at the element at once finds one that isn't defined yet. A page that imports the
  bundle and shows no viewer still downloads the kernel. An element from the HTML uses the engine's default routing;
  only `createViewer` turns `rustRouting` on.
- An element that got a JavaScript property (`src`, `config`, `theme`) before it was defined shows its viewer in our
  bundle. In upstream's snippet it doesn't: `packages/viewer/main/src/kernel/element.ts` defines the element before
  `packages/viewer/main/src/doors/snippet.ts` registers the engine, so the element mounts at once and throws
  `[embedpdf] no engine: this build has no default engine`. We ran `dist/embedpdf.js` and saw it. `elementAfterEngine` in
  `packages/rust-viewer-bundle/vite.config.ts` moves the definition while it builds, and `packages/viewer` stays as
  upstream has it. The build stops if upstream rewrites either place, so a later catch-up may have to adjust it.
- What the plugins report in the background with `console.error` or `console.warn` (`src/console.rs` of the annotation,
  form, signature and stamp plugins) doesn't reach the browser's console: Rust writes it to stderr, which wasm32 drops.
  Upstream prints it. This is older than the catch-up, and we found it by reading.

The cost: a page written for upstream's viewer that uses one of these can't move to the Rust kernel unchanged.
