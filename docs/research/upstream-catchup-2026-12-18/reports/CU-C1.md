# CU-C1: merge of upstream 401af2f8db

`research/catchup-2026-12-18-plugins` in the container clone `/workspaces/embed-pdf-viewer`
(`embed-pdf-catchup1218`, aarch64) gains two commits on `0c71224f6`:

- `439fef15a` merge: upstream 401af2f8db (server-ordered sync, offline sync storage, viewer sync
  connection, signature trust and document verdicts, runtime 2efde111cd). Parents `0c71224f6` and
  `401af2f8db`. The gitlink `packages/engine/runtime/runtime-src` is
  `e7735d39292448b5ab725bf468625a9ec4eeb2da` (R1218).
- `56cf9574f` docs(engine-runtime): config-eh.gn now carries two of the three exception flags.

Nothing was pushed. Nothing built PDFium.

## Step 1: sync script

`packages/engine/runtime/runtime-src` was not checked out in the clone (`git submodule status`
printed `-97f36fbb2...`), so the script would have refused to run. I ran
`git submodule sync` and `git submodule update --init` on that path first; it checked out
`97f36fbb2` from the fork. Then:

```
git -C packages/engine/runtime/runtime-src fetch /workspaces/runtime catchup/2026-12-18-runtime
scripts/sync-upstream.sh --from upstream-401af2f8db --runtime-commit e7735d39292448b5ab725bf468625a9ec4eeb2da
```

Output, as expected: `upstream-401af2f8db 401af2f8d pins runtime 2efde111c`, `merging runtime
e7735d392 into research/multi-platform-rust-core` (a fast-forward of the submodule's local branch),
then the viewer merge stopping with `merge conflicts left (runtime-src and .gitmodules are already
resolved): packages/engine/services/src/worker-host/WorkerHost.ts pnpm-lock.yaml`. Exit 1.
`git ls-files -s packages/engine/runtime/runtime-src` gave `160000 e7735d392... 0`, and the
submodule's HEAD is `e7735d392` on `research/multi-platform-rust-core`.

## Step 2: `WorkerHost.ts`

Three conflict hunks, resolved as the table says:

| Hunk | Resolution |
|---|---|
| Fields (`WorkerHost.ts:379`) | The fork's `rehearsal: RustSessionRehearsal \| null` with its doc comment, then upstream's `stagedChanges` and `restoring` WeakMaps. |
| `handleDocumentCheckPasswordPermissions` (`WorkerHost.ts:2620`) | The fork's `rehearsal?.owns(req.docId)` short-circuit first, then upstream's body unchanged. Upstream still restores `lockedSync` on unlock: it reads `this.lockedSync.get(key)` when unlocking, deletes the key, and hands the sync to `this.keepSync(session, sync, security.pdfPermissionsBits, protection)` inside a try that disposes the session on a failed restore. Nothing of it moved into `restoring`, so the fork's old `keepSync(session, kept)` lines went and upstream's stayed. |
| Shutdown (`WorkerHost.ts:2793`) | Upstream's `for (const [key, session] of this.sessions) this.disposeSession(key, session);`, then `this.rehearsal?.destroy(); this.rehearsal = null;`. |

`handleClose` merged cleanly: the fork's `this.rehearsal?.close(req.docId)` sits before upstream's
loop over `disposeSession`. `pnpm run typecheck` in `packages/engine/services` passes;
`prettier --check` on the file passes.

## Step 3: rehearsal open path

No change was needed, and `RustSessionRehearsal.ts` is not in the merge. The rehearsal open
(`WorkerHost.ts:1043-1056`, `RustSessionRehearsal.openFatMemory` at
`RustSessionRehearsal.ts:75`) forwards only `docId`, the bytes and `password`. It passes no `sync`
at all, so neither the new `SyncOpenRequest.order` (`'client' | 'server'`) nor its `recovery`
field reaches the Rust side. `syncStorage` itself is a client-side option and never crosses the
worker wire (`packages/engine/core/src/wire/worker-protocol.ts:279-290` has no storage member).
This matches 12-14 CU-C6-D2, which also needed no code change. The cost of leaving it stands as
CU-C6-D2 wrote it: a rehearsal document opened with sync on accepts a listener that never fires.

## Step 4: lockfile

`git checkout --theirs pnpm-lock.yaml`, then `pnpm install --lockfile-only` (resolved 2770, done
in 5.7s). It warned about two unmet peers: `xml-core 3.1.0` in `packages/core/trust-lists` wants
`@xmldom/xmldom@^0.9.10` and found 0.9.8; `@angular/build 20.2.2` in `packages/viewer/angular`
wants `vitest@^3.1.1` and found 2.1.9. Both come from upstream's manifests.

The importer grep printed `10`: the eight fork-only importers survive and upstream's
`packages/core/trust-lists` and `cloudpdf/server` are present. Against upstream's lockfile the
regenerated one differs by 403 insertions and 16 deletions.

`pnpm install --frozen-lockfile`: "Lockfile is up to date, resolution step is skipped", exit 0.
It warned that the `cloudpdf-server` bin could not be linked because
`cloudpdf/server/dist/bin/cloudpdf-server.js` is not built yet; that is a build output, not a
lockfile problem.

## Step 5: libraries and build

`/workspaces/pdfium/lib-4e1acb1cf` already existed from CU-C1R, holding `linux-arm64` only. I kept
it and did not run the `cp -a` (into an existing directory it would have nested a second copy).
`diff -rq` against `packages/engine/runtime/build/libpdfium` showed the two identical before the
fetch, and its `BUILD-METADATA.json` names sha `4e1acb1cf86b755e852b53fe590a7241fb3484ca`.

`grep -c 2efde111cd packages/engine/runtime/engine-runtime-build.json` printed `16`.

`bash packages/engine/runtime/scripts/fetch-libpdfium.sh linux-arm64` downloaded
`libembedpdf-runtime-linux-arm64-2efde111c.tar.gz` (4921k) from the upstream release, verified
its sha256 (the script exits on a mismatch) and exited 0. The new `BUILD-METADATA.json` names
`2efde111cd1f919f0c865b2697cbdee19c0e140f`.

`cargo build --workspace` (through `heavy-build.sh`): `Finished dev profile ... in 55.98s`, exit 0.
One warning: `unused dependency uniffi` in the `epdf-uniffi-bindgen-cs` manifest, which no merge
file touches.

## Step 6: TS rows

`pnpm exec turbo run test --force --continue --concurrency=6 --filter='./packages/**'`: 96 of 99
tasks passed, exit 1. Failed: `@embedpdf/core-fonts#test`, `@embedpdf/core-trust-lists#test`,
`@embedpdf/engine#test`.

`@embedpdf/engine`: 10 failed, 3002 passed, 15 skipped (3037). Two causes:

- Six native-runtime cases failed because `packages/engine/runtime/npm/linux-arm64/lib` still held
  the native runtime built at CU-C0 (`cmp` showed its `libembedpdf.so` equal to the `4e1acb1cf`
  copy). Step 5 fetches the new library into `build/libpdfium` but does not rebuild the addon. The
  six were the two `sync-refusal.test.ts` "server refusals on native ... outside the pending
  budget" cases, two `sync-restore.test.ts` "restoring at open (native)" cases, and the two
  `attachments.test.ts` "native extraction ... enforces the full 64-bit decoded size limit" cases
  (`the embedded file decodes to more than 65536 bytes, the limit`). I copied the old addon to
  `/workspaces/pdfium/npm-linux-arm64-lib-4e1acb1cf/` and ran
  `pnpm --filter @embedpdf/engine-runtime run build:target linux-arm64` (cmake-js link only, no
  PDFium build, no tracked file changed). The rerun of `attachments`, `sync-refusal`,
  `sync-restore` and `signatures` then gave 4 failed, 183 passed: all six native cases pass. The
  rebuilt addon stays in place.
- Four wasm-runtime cases still fail: `signatures.test.ts` "sign: a file that ends at "%%EOF"
  with no line ending is signed" and "sign: a saved edit of such a file keeps its revisions, and
  is signed after", for both `bytes` and `layerBytes`
  (`the sealed bytes do not carry a whole-revision signature on the field`, and
  `runSignatureConformance.ts:958` expecting a line ending after the source). These are the
  runtime fixes of embedpdf/runtime #157 and #162 (`%%EOF` without a line ending). The wasm
  payload in `packages/engine/runtime/npm/wasm32/lib` is the published one marked
  `432e73ec0ae8452c`, built on the old runtime; `runtime-payload-hash.sh` now gives
  `be1a6e4630604d2b`, which is not published. They clear once a payload is built from R1218 (the
  slices are in `/workspaces/pdfium/archives-c1218`) or the train publishes one. I did not build
  it: no step of CU-C1 or CU-C2 asks for it.

`@embedpdf/core-trust-lists`: 2 failed, 544 passed, 1 skipped. The two failures were
`test/adobe/port.test.ts` "looks up a shared issuer name once" and "looks up a shared key once",
with `SecuritySettings.xml can't be read: the embedded file decodes to more than 268435456 bytes,
the limit`, the same stale native addon. After the rebuild `vitest run test/adobe/port.test.ts`
gives 46 passed. `test/live/real-lists.test.ts` (1 test) is skipped: it needs the network.

`@embedpdf/core-fonts`: 1 failed, 19 passed. `test/standard-fonts.test.ts:90` "are what the fork
font data gives" ran `generate-standard-fonts.mjs --check`, which reads
`runtime-src/third_party/freetype/src/src/psnames/pstables.h`. That file comes from gclient
(`DEPS:431`), not from git, so a plain submodule checkout lacks it. The test is
`it.skipIf(!existsSync(FONT_DATA))`: it skipped before, because runtime-src was not checked out
until Step 1. Environment only, not the merge.

`pnpm --filter @embedpdf/tooling-plugin-conformance run test:harness`: 110 passed, 1 failed, both
before and after the addon rebuild. The failure is `test/harness.test.ts:346` "the turn meter pins
lifecycle settlement and cleanup ordering", case `a-failed-open-rejects-on-its-turn`: measured
`1:12:@@settled`, pinned `1:11:@@settled` at `tooling/plugin-conformance/test/harness.test.ts:288`.
Every other turn case matches. Upstream's `packages/core/main/src/kernel.ts` adds awaits on the open
and close paths for the viewer sync connection (`connectSync`, `engineCall(session,
connected.ready)`, `if (finishing) await finishing;`), so the failed open settles one turn later in
the TS kernel. The harness pins TS turn counts, so this is upstream behaviour. I left the pin alone:
re-baselining it, and matching the Rust kernel's turn, belongs to the task that ports the viewer
sync connection. The case does not touch the rehearsal path.

## Step 7: merge commit

`git add packages/engine/services/src/worker-host/WorkerHost.ts pnpm-lock.yaml
packages/engine/runtime/runtime-src`, then the commit with the brief's message: `439fef15a`.
`git ls-tree HEAD packages/engine/runtime/runtime-src` gives `e7735d392...`. The worktree is clean.

## Step 8: exception-handling comment

CU-C1R kept upstream's `config-eh.gn` (its report: "`git checkout 2efde111cd --`"; the file holds
`-fwasm-exceptions` and `-sSUPPORT_LONGJMP=wasm`). I replaced the sentence at
`packages/engine/runtime/build/compile.esm.sh:34-36` with the brief's text, rewrapped at the
file's width (now `compile.esm.sh:34-38`), and committed `56cf9574f`.

## Open items

- The wasm payload is stale (`432e73ec0ae8452c` against `be1a6e4630604d2b`): four engine signature
  cases fail until a payload built on R1218 is in `npm/wasm32/lib`.
- The harness turn pin for `a-failed-open-rejects-on-its-turn` needs re-baselining to `1:12` when
  the kernel's sync connection is ported.
- `core-fonts` "are what the fork font data gives" needs runtime-src's gclient deps (freetype) or
  stays red in this clone.
- The native addon in `npm/linux-arm64/lib` is now built on `2efde111cd`; the old one is in
  `/workspaces/pdfium/npm-linux-arm64-lib-4e1acb1cf/`.
- This report is the docs copy of the CU-C1 task report.
