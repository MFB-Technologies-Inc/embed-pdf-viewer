# Engine-layer port map: upstream 57832c36e4..401af2f8db (signature, validation store, EOF, attachments)

Scope: `packages/engine/**` only (core, services, main tests). Left out: CHANGELOG and package.json bumps, `packages/engine/runtime/**` (the runtime pin to 28b5baf88 then 2efde111c, `engine-runtime-build.json`, `runtime-src`, `build/generate-functions.mjs`, `pdf-functions.generated.ts`), which `map-runtime.md` maps.

Every path:line below is `U:` (upstream at 401af2f8db), `O:` (upstream at 57832c36e4) or `F:` (plugins tip as of this plan, 01b647558e). Upstream diffs were read with `git diff 57832c36e4 401af2f8db -- packages/engine`.

## 0. Which PRs touch the engine

Of the PRs in range, only four change files under `packages/engine/**` beyond a README or a version bump. Found by checking which merge first contains each engine commit (`git merge-base --is-ancestor`):

| PR | Engine commits | Engine files |
|---|---|---|
| #1280 signature path cost | 209460ee82 (read each store entry once, at most 2000 per kind), 421d6a3d4e (reject incomplete stores before reads and writes) | `services/src/features/signature/internal/validationStore.ts`, `ValidationInfoMutator.ts`, `ValidationInfoReader.ts`, `core/src/errors/EngineErrorCode.ts`, `core/src/engine/DocumentSignaturesService.ts`, `main/test/signature-validation-info.test.ts` |
| #1282 qualified status | 9ec9345a80 (equivalent objects added with a document timestamp, policy 7), 1cd825abe5 (inline ADBE/ESIC extensions keep their old handling), 9818ae8011 (comments), 06335b1f2d (verify the timestamp's own revision after later validation data, policy 8) | `core/src/signature/analysis/evaluate.ts`, `core/src/signature/protection.ts`, `core/test/signature/analysis.test.ts`, `services/src/features/signature/SignatureAnalyzer.ts`, `main/test/helpers/miniPdf.ts`, `main/test/signature-adversarial.test.ts` |
| #1272 EOF without line ending | 16fe0402d5 (tests only; the fix is runtime#157 in the 28b5baf88 pin) | `core/src/conformance/runSignatureConformance.ts` |
| #1215 Linux uint64 | f863b3fd2a (test), bc21838aac (runtime generator, out of scope) | `main/test/attachments.test.ts` |

#1270, #1271, #1273, #1275, #1276, #1277, #1278, #1281 change nothing under `packages/engine/**`. #1277/#1278/#1279 add `@embedpdf/core-trust-lists` to the package list in `U:packages/engine/core/README.md:7` (TS-only text). #1279 also raises `GZIP_LIMIT_BYTES` to 283_000 in `U:packages/engine/main/test/worker-contents.test.ts:22` (worker bundle size, TS-only, no port).

## 1. The Rust homes as they are at F

| Upstream | Rust | Notes |
|---|---|---|
| `core/src/signature/analysis/evaluate.ts` | `F:crates/epdf-engine/src/features/signature/analysis/evaluate.rs` (1915 lines) | Transcribed function for function (module doc `F:…/analysis/evaluate.rs:1-10`). `StepContext` is split into a read-only `StepContext<'a>` (`F:…/analysis/evaluate.rs:329-341`) that borrows `input`, `changes` and `locks`, and a mutable `State` (`F:…/analysis/evaluate.rs:343-349`). `RoleIndex` (`F:…/analysis/evaluate.rs:291-297`) has no `pages` set; upstream's does (`U:packages/engine/core/src/signature/analysis/evaluate.ts:331`). |
| `core/src/signature/protection.ts` | `F:crates/epdf-engine/src/features/signature/protection.rs:15-24` | `SIGNATURE_POLICY_VERSION: u32 = 6`. |
| `core/test/signature/analysis.test.ts` | `F:crates/epdf-engine/src/features/signature/analysis/tests.rs` (1991 lines, in-crate) | JSON builders `change`, `signature`, `structure`, `edge`, `step_full` (`F:…/analysis/tests.rs:61-255`) mirror the TS ones; the last section is the push-button image one (`F:…/analysis/tests.rs:1770`). |
| `services/src/features/signature/SignatureAnalyzer.ts` | `F:crates/epdf-engine/src/features/signature/analyzer.rs` | `analyze_target` (`F:…/signature/analyzer.rs:291-401`), net step at `F:…/signature/analyzer.rs:344-354`, `walk_steps` :404, `open_prefix` :280, `compare` :448 (reads `unwritten_objects_to_read` from the older revision, `F:…/signature/analyzer.rs:514-518`). |
| `services/src/features/signature/internal/validationStore.ts`, `ValidationInfoReader.ts`, `ValidationInfoMutator.ts` | `F:crates/epdf-engine/src/features/signature/validation_info.rs` | `read_validation_store` :221-243, `add_to_validation_store` :245-262, `read` :265, `add` :272-310. |
| `EPDFDss_GetCount` / `EPDFDss_GetData` | `F:crates/pdfium/src/dss.rs:28-59` | `dss_data` always makes two calls (length, then data): two walks of the store per entry. |
| `core/src/errors/EngineErrorCode.ts` | `F:crates/epdf-engine/src/error.rs:61-65` (`EngineErrorCode::PayloadTooLarge`) | Doc comment only. |
| Wire `signatures.validationInfo` / `signatures.addValidationInfo` | `F:crates/epdf-engine/src/host.rs:1492-1541` | Errors leave as the envelope's `error` with `details`; no typed reply change needed. |
| `runSignatureConformance.ts` signing cases | `F:crates/epdf-engine/tests/signature_sign.rs` (module doc `F:…/tests/signature_sign.rs:1-9` names it the port of the signing cases) | Hand-ported, not a vector replay. Fixture bytes opener `sig_open_fixture_bytes` at `F:…/tests/signature_sign.rs:969-976`. |
| `main/test/signature-validation-info.test.ts` | `F:tooling/engine-conformance/src/generate-signature-ltv-vectors.ts:15` writes `vectors/signature/long-term.json`, replayed by `F:crates/epdf-engine/tests/signature_ltv.rs` | The vector records `analysis.policyVersion` as an output (`F:crates/epdf-engine/tests/signature_ltv.rs:361`). |
| `main/test/signature-adversarial.test.ts` | none | Never ported (no Rust file names it; `grep -rn signature-adversarial crates docs tooling` finds nothing). |
| `main/test/helpers/miniPdf.ts` | none for its `append` | `F:crates/epdf-engine/tests/common/sync_network.rs:649` has `mini_pdf` (one revision only). |
| `main/test/attachments.test.ts` | `F:crates/epdf-engine/tests/attachment_reader.rs` (vector replay plus Rust-only cases) | Budget case at `F:…/tests/attachment_reader.rs:247-265`. |

Wrappers: `epdf-web` runs upstream's TS engine (the services and core changes arrive by merge). `PayloadTooLarge` already maps to `INVALID_INPUT` in the kernel's plugin error mapping (`F:crates/epdf-kernel/src/error.rs:282`), and Swift, Kotlin and .NET read `policyVersion` as an integer (`F:platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ffi.cs:14`). No wire shape changes in this range (section 4).

## 2. Upstream file by file

### 2.1 `packages/engine/services/src/features/signature/internal/validationStore.ts` (#1280)

Upstream (`U:packages/engine/services/src/features/signature/internal/validationStore.ts`):
- `MAX_ENTRIES_PER_KIND = 2000` at :26, doc :20-25: "The most entries of one kind read from a document's security store. Real stores hold a few dozen. Each entry is found by walking the store from its start, so reading them all grows with the square of their count. A partial read could miss a withdrawal or let a write add an entry the document already holds."
- `export function checkStoreCount(kind, count): void` at :29-38. Error copied verbatim: code `PayloadTooLarge`, message `` `the document's security store exceeds the limit of ${MAX_ENTRIES_PER_KIND} entries for ${kind}` ``, `details: { limit: kind, max: MAX_ENTRIES_PER_KIND, value: count }`. Fires when `count > 2000` (2000 itself is allowed).
- `FIRST_BUFFER_BYTES = 64 * 1024` at :40 ("it holds any certificate and most answers whole").
- `readValidationStore(runtime, docPtr): { entries: ValidationInfo; counts: ValidationInfoCounts }` at :48-65: counts every kind with `EPDFDss_GetCount` and runs `checkStoreCount` on each BEFORE decoding any entry; then reads a kind only when its count is above 0. Counts include streams that cannot be decoded.
- `readKind(runtime, docPtr, kind, count)` at :67-103: one buffer of 64 KiB reused for every entry; `EPDFDss_GetData(doc, kind, index, buffer, capacity)` in one call; if the length is above the capacity, free, grow to exactly `length`, call again and require `written === length` (else `Unknown`, `` `failed to read entry ${index} of the document's ${kind}` ``, unchanged text). `length <= 0` skips the entry as before.

Rust (`F:crates/epdf-engine/src/features/signature/validation_info.rs`):

```rust
/// `MAX_ENTRIES_PER_KIND`: the most entries of one kind read from a
/// document's security store. ...
pub const VALIDATION_STORE_MAX_ENTRIES_PER_KIND: u32 = 2000;

/// `checkStoreCount`: the same limit applies to what the document holds and
/// what a write would leave in it.
fn check_store_count(kind: ValidationInfoKind, count: u32) -> Result<(), EngineError> {
    if count > VALIDATION_STORE_MAX_ENTRIES_PER_KIND {
        return Err(EngineError::with_message(
            EngineErrorCode::PayloadTooLarge,
            format!(
                "the document's security store exceeds the limit of {VALIDATION_STORE_MAX_ENTRIES_PER_KIND} entries for {}",
                kind.as_str()
            ),
        )
        .with_details(serde_json::json!({
            "limit": kind.as_str(), "max": VALIDATION_STORE_MAX_ENTRIES_PER_KIND, "value": count })));
    }
    Ok(())
}

/// `FIRST_BUFFER_BYTES`.
const FIRST_BUFFER_BYTES: usize = 64 * 1024;

/// `readValidationStore`: the entries and, per kind, the count of streams
/// the store names (undecodable ones included).
pub fn read_validation_store(
    doc: &pdfium::Document,
) -> Result<(ValidationInfo, ValidationInfoCounts), EngineError>;
```

`ValidationInfoCounts` (`F:…/signature/validation_info.rs:85-107`) gains `pub fn get(&self, kind) -> u32` and `fn set(&mut self, kind, u32)` (it has only `bump` and `any` today). `dss_count` returns `-1` for a bad kind or document (`F:packages/engine/runtime/runtime-src/public/epdf_signature.h:791`); clamp with `.max(0)` as `F:…/signature/validation_info.rs:225` does now.

`F:crates/pdfium/src/dss.rs` gains a single-walk read:

```rust
/// `EPDFDss_GetData` into `buffer`: one call when the entry fits, a second
/// after growing `buffer` to its length when it doesn't. `Ok(None)` when the
/// call answers 0. The header's contract (epdf_signature.h:797-801): nothing
/// is copied unless the buffer holds the whole entry; each call walks the
/// store up to `index`.
pub fn dss_data_into(&self, kind: i32, index: i32, buffer: &mut Vec<u8>)
    -> Result<Option<usize>, PdfiumError>;
```

`dss_data` can stay for other callers (only `read_validation_store` uses it today, per `grep -rn dss_data crates`; delete it if nothing else does at port time).

Where it already matches: the per-entry `Unknown` message (`F:…/signature/validation_info.rs:232-237`) is upstream's text. Where it diverges today: no count check, two walks per entry, no counts returned.

### 2.2 `packages/engine/services/src/features/signature/ValidationInfoMutator.ts` (#1280)

Upstream (`U:packages/engine/services/src/features/signature/ValidationInfoMutator.ts:47-66`): reads `{ entries: held, counts }`; for every kind and entry, skip an entry held already (byte for byte, earlier entries of the same call included), else `checkStoreCount(kind, counts[kind] + pending[kind].length + 1)`, push to `held` and `pending`; `added[kind] = pending[kind].length`. Only after every kind passed does it write: "Every kind must fit before the first write, including a batch that spans several kinds." (:60). Each write checks `throwIfAborted` first.

Rust `add` (`F:…/signature/validation_info.rs:272-310`) writes inside the loop (`F:…/signature/validation_info.rs:293-304`). Port: two passes, a `pending: ValidationInfo` and the counts from 2.1, `cancel.check()?` before each check and each write. Result shape unchanged (`ValidationInfoAddResult`). The host already runs this inside the request's write transaction (`F:crates/epdf-engine/src/host.rs:1516-1541`); whether a failed transaction alone already left nothing written is not verified, and the two-pass order is wanted regardless so a refusal does no PDFium write.

### 2.3 `packages/engine/services/src/features/signature/ValidationInfoReader.ts` (#1280)

`read()` returns `readValidationStore(...).entries` (`U:packages/engine/services/src/features/signature/ValidationInfoReader.ts:18-20`). Rust `read` (`F:…/signature/validation_info.rs:265-267`) takes `.0` of the new tuple. The reader now fails with `PayloadTooLarge` before decoding anything when any kind holds more than 2000.

### 2.4 `packages/engine/core/src/errors/EngineErrorCode.ts` and `core/src/engine/DocumentSignaturesService.ts` (#1280)

Doc text only. `U:packages/engine/core/src/errors/EngineErrorCode.ts:84-90`: "A payload passed one of its limits: an annotation bundle's bytes, counts or image pixels, or a security store's entries of one kind. Nothing was read past the limit and nothing was written. `details` has the `limit`, its `max` and the `value` found." Rust: extend `F:crates/epdf-engine/src/error.rs:61-64` with ", or a security store's entries of one kind".

`U:packages/engine/core/src/engine/DocumentSignaturesService.ts:96-97` (getValidationInfo): "The read fails with `PayloadTooLarge` if any one kind has more than 2,000 entries." `:106-108` (addValidationInfo): "If the store has or would have more than 2,000 entries of any one kind after deduplication, the whole write fails with `PayloadTooLarge`." Rust: the doc comments of `read` and `add` in `validation_info.rs` and the arm comments at `F:crates/epdf-engine/src/host.rs:1492-1496` and :1516-1522. No wrapper exposes `getValidationInfo` directly; the signature plugin's `addValidationInfo` (`F:crates/plugins/signature/src/write/validation_info.rs:207-216`) can now receive this error and already maps it to `INVALID_INPUT` (`F:crates/epdf-kernel/src/error.rs:282`). Whether the Swift/Kotlin/.NET `addValidationInfo` docs should name the new limit is a wrapper-map question; nothing in their types changes.

### 2.5 `packages/engine/core/src/signature/analysis/evaluate.ts` (#1282)

All in `F:crates/epdf-engine/src/features/signature/analysis/evaluate.rs`, in the TS order.

**`unwrittenObjectsToRead`** (`U:…/analysis/evaluate.ts:122-152`). New doc: "Compare the old annotation list, resources and catalog against their replacements even when the original object was left untouched." Two additions before and inside the page loop: (a) `before.root` when `before.root !== after.root` and the step did not write it; (b) for a page change, the OLD `/Resources` ref when old and new are refs to different objects and the old one is not written. Rust `unwritten_objects_to_read(changes, before, after)` (`F:…/analysis/evaluate.rs:104-133`) keeps its signature (it already takes `before` and `after`), adds both, still sorts. Upstream's output is insertion-ordered; the Rust sort is an existing, harmless divergence (the transport reads them all).

**`evaluateStep(input, timestampStep?)`** (`U:…/analysis/evaluate.ts:154-178`) and new **`inspectStep(input, earlier?)`** (:180-229). `timestampStep` is used only when `timestampStep.older >= input.older && timestampStep.newer === timestampStep.older + 1 && timestampStep.newer < input.newer`; it is judged with the outer step's `restrictions` and `levelOverride`, and its context becomes `earlier` only when that judgement is `permitted`.

Rust, keeping one name per upstream function and upstream's arity:

```rust
/// `evaluateStep`. When a later revision follows a document timestamp,
/// `timestamp_step` can supply the adjacent pair that added it.
pub fn evaluate_step(input: StepInput, timestamp_step: Option<StepInput>) -> RevisionAnalysis;
```

`StepContext` borrows its changes and locks (`F:…/analysis/evaluate.rs:351-385`), so `inspectStep` returning its context does not transcribe. Shape that does: a private owner of what a context borrows,

```rust
/// What a `StepContext` borrows: the checked changes and the restrictions in force.
struct Prepared { changes: Vec<ObjectChange>, level: ModificationLevel, locks: Vec<DocumentFieldLock> }
impl Prepared { fn new(input: &StepInput) -> Self; }
/// `inspectStep`'s rule run over a built context.
fn run_rules(ctx: &StepContext<'_>) -> RevisionAnalysis;
```

and `evaluate_step` builds the stamp's `StepInput { restrictions: input.restrictions.clone(), level_override: input.level_override, ..stamp }`, its `Prepared`, its context with `earlier: None`, runs it, keeps `Some(&stamp_ctx)` only on `StepVerdict::Permitted`, then builds and runs the outer context with that `earlier`. Callers to update: `F:crates/epdf-engine/src/features/signature/analyzer.rs:344` and :426 (`None` for `walk_steps`, upstream passes nothing there either), `F:crates/epdf-engine/src/features/signature/analysis/tests.rs:241`.

**`StepContext`** (`U:…/analysis/evaluate.ts:338-386`) gains `readonly timestampFields = new Set<number>()` and `readonly movedCatalog: boolean`, and its constructor takes `earlier?: StepContext`. After the role indexes, for each newly signed `{ sig, fieldObjectNumber }` it adds the field to `timestampFields` when all hold (`U:…/analysis/evaluate.ts:369-383`): `sig.kind === 'timestamp'`, `sig.coverage === 'whole-revision'`, `sig.subFilter === 'ETSI.RFC3161'`, `after.sigFields` has it, `before.fieldByObj` does not, `isTimestampWidget(this, field)`, and either `sig.revisionIndex === input.newer` or (`earlier` and `sig.revisionIndex === earlier.input.newer` and `retainedTimestamp(this, earlier, field)`). Then `movedCatalog = isTimestampCatalogCopy(this)`. Rust fields on the read-only half (both are fixed at construction):

```rust
struct StepContext<'a> {
    // ... as today ...
    /// `timestampFields`: new document-timestamp fields whose objects this step may carry.
    timestamp_fields: HashSet<u32>,
    /// `movedCatalog`: the catalog was copied to add timestamp validation data.
    moved_catalog: bool,
}
impl<'a> StepContext<'a> {
    fn new(input: &'a StepInput, changes: &'a [ObjectChange], level: ModificationLevel,
           locks: &'a [DocumentFieldLock], earlier: Option<&StepContext<'_>>) -> Self;
}
```

Build the struct with empty values, then compute `timestamp_fields`, then `moved_catalog` (it reads `timestamp_fields` and `allows(Fill)`). `newly_signed` (`F:…/analysis/evaluate.rs:393-406`) already returns `(field, sig)`. For `ctx.after.pages.has(P.num)` either add `pages: HashSet<u32>` to `RoleIndex` (as upstream's has) or read `ctx.input.after.pages`; the former matches upstream.

New free functions (`U:…/analysis/evaluate.ts:590-751`), each with its TS name in its doc line:

```rust
/// `named`.
fn named(value: Option<&PdfValue>, name: &str) -> bool;
/// `TIMESTAMP_WIDGET_KEYS`.
const TIMESTAMP_WIDGET_KEYS: &[&str] = &["Type", "FT", "Subtype", "P", "V", "Rect", "T", "F", "AP", "DR"];
/// `isTimestampWidget`: only a new, invisible document timestamp can explain these additional PDF objects.
fn is_timestamp_widget(ctx: &StepContext<'_>, field: u32) -> bool;
/// `retainedTimestamp`: only carry over objects the timestamp itself introduced or updated. ...
fn retained_timestamp(ctx: &StepContext<'_>, stamp: &StepContext<'_>, field: u32) -> bool;
/// `isEsicDeclaration`: compare the complete declaration, including optional type names.
fn is_esic_declaration(value: Option<&PdfValue>) -> bool;
/// `addedDictionary`.
fn added_dictionary<'a>(ctx: &StepContext<'a>, n: u32, parent: u32, label: &str) -> Option<&'a ObjectChange>;
/// `isTimestampCatalogCopy`: the original catalog stays unwritten. Its copy may only add validation data and the extension declaration.
fn is_timestamp_catalog_copy(ctx: &StepContext<'_>) -> bool;
/// `copiedResources`: only the wrapper was copied. A changed resource below it still needs its own rule.
fn copied_resources<'a>(ctx: &StepContext<'a>, page: &ObjectChange) -> Option<&'a ObjectChange>;
```

Exact conditions to carry over (all from `U:…/analysis/evaluate.ts`):
- `isTimestampWidget` :608-640: the change is `added`, its new value a dict, not truncated, `usageIncomplete` false; `/FT /Sig`, `/Subtype /Widget`, `/P` a ref to a page of `after`, `/V` a ref, `/Rect` an array of exactly four numbers all `0`, some new usage edge with `parent === P` and label starting `Annots/[`, no key outside `TIMESTAMP_WIDGET_KEYS`; and `addedDictionary(ctx, V, field, 'V')` is a dict with `/Type /DocTimeStamp` and `/SubFilter /ETSI.RFC3161`.
- `retainedTimestamp` :642-679: `stamp.timestampFields` has the field; `after.root` and `after.acroForm` equal the stamp's `after`; if `root !== before.root` then `stamp.movedCatalog`. The objects compared are `{field, V, P}`, plus `root` when either step wrote it, plus `acroForm` when nonzero, plus the new root's `/Extensions` ref and the page's `/Resources` ref when this step wrote them. Each must be in both steps, neither truncated nor usage-incomplete, same `change`, same `generation.new`, and `pdfValueEquals(current.value.new, original.value.new)`. Rust `acro_form` is `u32` with 0 for none (`F:crates/epdf-engine/src/features/signature/analysis/types.rs:139`), which matches TS's falsy check.
- `isEsicDeclaration` :682-695: a dict whose keys are only `Type` (absent or `/Extensions`) and `ESIC`; `ESIC` a dict whose keys are only `Type` (absent or `/DeveloperExtensions`), `BaseVersion` (`/1.7`) and `ExtensionLevel` (number `1`).
- `addedDictionary` :697-715: `added`, not truncated, not usage-incomplete, new value a dict, exactly one new usage edge, that edge's `parent` and `label` match and its `via` is absent or empty.
- `isTimestampCatalogCopy` :717-751: `before.root !== after.root`, `allows('fill')`, `timestampFields` non-empty, `pagesRoot` and `acroForm` unchanged, the step did not write `before.root`; the trailer (object 0) `/Root` was `before.root` and is `after.root`; `unwritten[before.root]` read `ok` as a dict with `/Type /Catalog` and no `/DSS` or `/Extensions`; `addedDictionary(ctx, after.root, 0, 'Root')`; the copy's `/DSS` is a ref with `addedDictionary(ctx, DSS, after.root, 'DSS')`, `isEsicDeclaration(copy.Extensions)`, and the copy minus `DSS` and `Extensions` equals the old catalog. Rust needs a way to build that `Entries` without two keys: add `pub fn without(&self, keys: &[&str]) -> Entries` to `Entries` (`F:crates/epdf-engine/src/features/signature/analysis/pdf_value.rs:14-55`).
- `copiedResources` :1045-1057: page's old and new `/Resources` are refs; the step did not write the old one; `unwritten[old]` read `ok` as a dict; `addedDictionary(ctx, new, page, 'Resources')` exists and its new value equals the old one.

Changed rules (Rust lines are where the change goes):

| Upstream | Change | Rust |
|---|---|---|
| `ruleTrailer` `U:…/analysis/evaluate.ts:753-784` | The "different catalog" refusal is skipped when `ctx.movedCatalog` (:764-771). Message unchanged: `the trailer points at a different catalog`. | `F:…/analysis/evaluate.rs:660-663` |
| `ruleCatalog` `U:…/analysis/evaluate.ts:812-875` | (a) at the top, after the identical check: if `movedCatalog`, `claimAll(c, 'catalog-housekeeping')`, `permitted(c, 'catalog-housekeeping', 'catalog copied to add timestamp validation data')`, return (:816-820). (b) before the `/Perms` check: when `Extensions` changed, the old value had none, the new one is a ref, and `timestampFields` is non-empty, and `addedDictionary(ctx, ref, root, 'Extensions')` passes `isEsicDeclaration`, then `claimAll(extension, 'catalog-housekeeping')` and `permitted(extension, 'catalog-housekeeping', 'ESIC document timestamp declaration')` (:848-860). The old "inline ADBE/ESIC" path is untouched (1cd825abe5). | (a) after `F:…/analysis/evaluate.rs:716-719`; (b) before `F:…/analysis/evaluate.rs:756` |
| `acroFormProblem` `U:…/analysis/evaluate.ts:901-936` | Inside the "not append-only" branch (:912-925): when `movedCatalog`, both `/Fields` are arrays of refs and the new one is one longer, drop `timestampFields` from the new refs; if what is left equals the old refs in order, there is no problem (return `null`, which also skips the strangers check). Message unchanged: `/AcroForm /Fields is not append-only`. | `F:…/analysis/evaluate.rs:817-824` |
| `ruleSignatureFieldAdded` `U:…/analysis/evaluate.ts:1059-1158` | The page condition becomes: `Annots` changed, and either it is the only change or the change is exactly `{Annots, Resources}` with `copiedResources` (:1098-1102). After the `appended.every(newWidgets)` check and before the `moved` check: when `resources`, require `appended` non-empty and every appended ref in `timestampFields`, then `claimAll(resources, rule)` and `permitted(resources, rule, 'unchanged page resources copied with a timestamp widget')` (:1110-1114). | `F:…/analysis/evaluate.rs:1037-1056` |

`ctx.claimAll(c, rule)` upstream is `st.claim_all(c, rule, true)` in Rust; `ctx.permitted(c, rule, text)` is `st.permitted(c, rule, Some(text.into()))` (`F:…/analysis/evaluate.rs:424`, :457).

### 2.6 `packages/engine/core/src/signature/protection.ts` (#1282)

`U:packages/engine/core/src/signature/protection.ts:37-41`: doc adds "Version 7 recognizes equivalent catalog and resource dictionaries and the extension declaration accompanying a document timestamp. Version 8 checks their original revision when a later update adds validation data." and `SIGNATURE_POLICY_VERSION = 8`. Rust: `F:crates/epdf-engine/src/features/signature/protection.rs:15-24`, append the two sentences with their commits (9ec9345a80, 06335b1f2d) in the existing style, set `8`.

Literal `6`s that are outputs and must follow (inputs carrying `policyVersion` in request authorities can stay; the engine does not check them):
- `F:crates/epdf-engine/tests/signature_analyze.rs:40` and `F:crates/epdf-engine/tests/signature_read.rs:34`: use `SIGNATURE_POLICY_VERSION`, as `F:crates/epdf-engine/tests/signature_protection.rs:97` does.
- `F:crates/epdf-engine/tests/signature_compat_v4.rs:50` asserts the expectations file says 6 (upstream's file still does, `U:packages/engine/main/test/fixtures/signature-compat/policy-expectations.json`, 11 entries at 6). Keep that. `F:…/tests/signature_compat_v4.rs:77` compares the analysis with `!= json!(6)`: upstream's corpus test checks `toBeGreaterThanOrEqual(expectedPolicy.policyVersion)` (`U:packages/core/signature/test/compatibility-corpus.test.ts:247-248`). Change to `analysis["policyVersion"].as_u64() < entry["policyVersion"].as_u64()`.
- Vectors that record the version as an output: `F:tooling/engine-conformance/vectors/signature/long-term.json` (35) and `F:tooling/engine-conformance/vectors/signature/protection.json` (13). Regenerate both with the upstream TS after the merge (`signature-ltv`, `signature-protection`). `validation-info.json` and `timestamp-field.json` hold the number too; regenerate them in the same run (same generator as long-term). The `changes/*`, `forms/*` and `pages/mutate.json` vectors carry it only inside request authorities and need no regeneration for this.

### 2.7 `packages/engine/services/src/features/signature/SignatureAnalyzer.ts` (#1282)

`U:packages/engine/services/src/features/signature/SignatureAnalyzer.ts:254-298`: the net step's input is kept as `netInput`; `let net = evaluateStep(netInput)`. When `net.verdict === 'forbidden' && untilRevision - sinceRevision > 1`, it picks the LAST timestamp in `after.signatures` with `kind === 'timestamp'`, `coverage === 'whole-revision'`, `revisionIndex !== null`, and `sinceRevision < revisionIndex < untilRevision` (comment: "Only a timestamp strictly inside the window can supply missing evidence. Read at most one extra pair, even in a file with many timestamps."). If one exists at `at`, it opens prefixes `at - 1` and `at`, reads both structures, `compare`s them, and re-evaluates `net = evaluateStep(netInput, { older: at - 1, newer: at, before, after, ...compare })`. The comment at :228 changes to "A timestamp may need its own pair as evidence for the net state below."

Rust (`F:crates/epdf-engine/src/features/signature/analyzer.rs:312-354`): collect the candidate `at` from `after.signatures` before `after` moves into the `StepInput` (or clone the input: `StepInput` is `Clone`, `F:crates/epdf-engine/src/features/signature/analysis/types.rs:365`), evaluate once with `None`, then on the forbidden path open the pair with `open_prefix` (`at < until_revision`, so never the target itself), `read_structure` both, `compare(&from, &to, &prior, &stamped)?`, and call `evaluate_step(net_input, Some(StepInput { older: at - 1, newer: at, changes, unwritten, before: prior, after: stamped, health: Some(health), restrictions: None, level_override: None }))`. `undone` (`F:…/signature/analyzer.rs:341-342`) is computed from the first changes, as upstream does. `walk_steps` is unchanged upstream and stays unchanged.

Cost: at most two extra prefix opens and one extra diff, only on a forbidden net verdict over a window of two or more revisions with a timestamp inside.

### 2.8 `packages/engine/core/src/conformance/runSignatureConformance.ts` (#1272)

Two new tests in `runSigningTests` (`U:packages/engine/core/src/conformance/runSignatureConformance.ts:908-974`) and two helpers (:1627-1640):
- `isLineEnding(byte)`: `0x0a` or `0x0d`.
- `withoutLastLineEnding(bytes)`: strips trailing line endings; throws `the fixture must end in "%%EOF" and a line ending` if there were none or the bytes before them are not `%%EOF`.

The fixture is `unsigned_sigfield.pdf` (field `sig`, text field `group.total`, `U:packages/engine/main/test/signatures.test.ts:45-49`); at F it ends `%%EOF\n`.

There is no Rust engine code change: revisions come from PDFium (`F:crates/epdf-engine/src/features/signature/reader.rs:179-201` reads `doc.revision(i)`), and the save and the signing candidate are PDFium's. The fix is runtime#157, which reaches the Rust build only through the runtime pin (fetched headers and library, `F:crates/pdfium-sys/build.rs:4-12`). The tests fail until that pin lands, which upstream's commit message says of its own tests ("These tests fail on the previous pin, 4e1acb1cf").

### 2.9 `packages/engine/main/test/attachments.test.ts` (#1215)

`U:packages/engine/main/test/attachments.test.ts:118-150` `native extraction to a %s enforces the full 64-bit decoded size limit` (`buffer`, `file`): a 64 KiB deflated file; limit `size - 1` is `PayloadTooLarge` with `details: { limit: size - 1 }`; `size` reads; `2 ** 32 + 1` reads (truncated to 32 bits it would allow one byte). The bug was the TS native binding generator typing `uint64_t` as `i32` on LP64 Linux.

Rust already matches: `Attachment::extract(max_decoded_bytes: u64)` (`F:crates/pdfium/src/annot.rs:1450`) goes through bindgen, which types `uint64_t` as `u64` on every target; the host reads `maxDecodedBytes` as `Option<u64>` (`F:crates/epdf-engine/src/host.rs:1784`, :1797); `extract_error` writes `details: { limit }` (`F:crates/epdf-engine/src/features/files/attachments.rs:238-247`). The `file` destination (`AttachmentReader.readFile` with a path) is a server path with no Rust equivalent; record it as not applicable. Port the `buffer` half as a regression test.

### 2.10 `packages/engine/main/test/helpers/miniPdf.ts` (#1282)

`appendWholeRevisionSignature` is exported and takes `kind: 'signature' | 'timestamp' = 'signature'` (`U:packages/engine/main/test/helpers/miniPdf.ts:125-148`); the timestamp header is `/Type /DocTimeStamp /Filter /Adobe.PPKLite /SubFilter /ETSI.RFC3161`, the signature one `/Type /Sig /Filter /Adobe.PPKLite /SubFilter /ETSI.CAdES.detached`. Rust: a new `crates/epdf-engine/tests/common/mini_pdf.rs` porting `pdf`, `append` (dense xref sections, free entries for unallocated numbers, `/Prev` chain) and `append_whole_revision_signature(signed: &[u8], value_num: u32, objects: &[(u32, &str)], kind: WholeRevisionKind) -> Vec<u8>`. Objects as an ordered slice, since TS iterates `Record<number, string>` in ascending numeric order.

## 3. Tests: every new upstream test and its Rust target

| Upstream test | Rust target | Notes |
|---|---|---|
| `U:packages/engine/core/test/signature/analysis.test.ts:2068` `a later validation store update preserves the timestamp revision evidence` | `F:crates/epdf-engine/src/features/signature/analysis/tests.rs`, new section `// ── evaluateStep: document timestamp revisions (#1282) ──` after :1991, `fn a_later_validation_store_update_preserves_the_timestamp_revision_evidence` | Needs a `timestamp_step(options)` builder (port of :1945-2063; options as a small struct with `Default`) that calls `super::unwritten_objects_to_read` to choose which of `kept(1, original)`, `kept(40, resources)` to hand over, and a `step_pair(final, stamp)` helper calling `evaluate_step(final, Some(stamp))`. Mutations go through the JSON (`value.new`, `value.truncated`, `newer`). |
| :2107 `existing inline extension declarations remain permitted` | same file, `fn existing_inline_extension_declarations_remain_permitted` | `ADBE` and `ESIC` inline at `ExtensionLevel 5`. |
| :2115 `a private indirect ESIC declaration for a document timestamp` | `fn a_private_indirect_esic_declaration_for_a_document_timestamp` | |
| :2128 `a new object with the same page resources, including the same child references` | `fn a_new_object_with_the_same_page_resources_including_the_same_child_references` | Uses `edge_via` (`F:…/analysis/tests.rs:65`). |
| :2149 `a replacement catalog preserves its entries and the order of all existing fields` | `fn a_replacement_catalog_preserves_its_entries_and_the_order_of_all_existing_fields` | |
| `U:packages/engine/main/test/signature-adversarial.test.ts:362` `adding revocation data after a document timestamp preserves the original signature` | new `crates/epdf-engine/tests/signature_adversarial.rs`, `fn adding_revocation_data_after_a_document_timestamp_preserves_the_original_signature` | Module doc says it ports only this case of the file (the rest never was). Needs `common/mini_pdf.rs` (2.10), the `document`, `page`, `acroForm`, `CATALOG`, `SIG_FIELD` builders (`U:…/signature-adversarial.test.ts:120-140`), a `sign` helper over `sig_prepare`/`sig_call_with_payload` (`F:crates/epdf-engine/tests/common/mod.rs:117-128`) with `FAKE_CMS = [0x30, 3, 2, 1, 1]`, `signatures.addValidationInfo` with one CRL payload, a download, and `signatures.analyze` with `since: { signatureIndex: 0 }`. Asserts: `permitted` on the stamped file; the saved file keeps the stamped bytes as its prefix and analyzes `since.revisionIndex 1`, `until.revisionIndex 3`, `permitted`; adding `/Rotate 90` to page 3 after that is `forbidden`. |
| `U:packages/engine/main/test/signature-validation-info.test.ts:105-124` `a store past the limit for %s refuses reads and writes` (Certs, OCSPs, CRLs) | new `crates/epdf-engine/tests/signature_validation_store.rs`, `fn a_store_past_the_limit_refuses_reads_and_writes` looping the three kinds (or three tests named by kind) | Needs a `with_store(entries, key)` builder (port of `U:…/signature-validation-info.test.ts:39-71`) and `entry_at(i) = [0x30, 0x04, 0x04, 0x02, i >> 8, i & 0xff]`. Asserts `error.code == "PayloadTooLarge"` and `details == { "limit": kind, "max": 2000, "value": 2001 }` for both `signatures.validationInfo` and `signatures.addValidationInfo`. |
| :126 `only new entries count toward the limit, and a refused batch writes nothing` | same file, `fn only_new_entries_count_toward_the_limit_and_a_refused_batch_writes_nothing` | 1999 CRLs; batch `{ certificates: [e0], crls: [e1999, e2000] }` refused with `value: 2001` and counts stay `{ crls: 1999 }`; `[e1999, e1999, e0]` adds 1 then 0; `[e2000]` refused; the store reads 2000 CRLs, the last equal to `e1999`. |
| :152 `a store of exactly 2000 entries is read whole` | same file, `fn a_store_of_exactly_2000_entries_is_read_whole` | The first entry is 100_000 bytes, larger than the 64 KiB first buffer, so the grow path runs. Not DER: it goes straight into the file, not through `addValidationInfo`. |
| `U:packages/engine/core/src/conformance/runSignatureConformance.ts:908` `sign: a file that ends at "%%EOF" with no line ending is signed` | `F:crates/epdf-engine/tests/signature_sign.rs`, `fn a_file_that_ends_at_eof_with_no_line_ending_is_signed` | Coverage `whole-revision`, `revisionIndex 1`; the download keeps the source as its prefix and the next byte is a line ending; reopened, 2 revisions. Depends on the runtime pin. |
| :944 `sign: a saved edit of such a file keeps its revisions, and is signed after` | same file, `fn a_saved_edit_of_such_a_file_keeps_its_revisions_and_is_signed_after` | `forms.setValue` on `group.total` to `saved`, download, reopen (2 revisions), sign (`revisionIndex 2`). Depends on the runtime pin. |
| `U:packages/engine/main/test/attachments.test.ts:118` `native extraction to a %s enforces the full 64-bit decoded size limit` | `F:crates/epdf-engine/tests/attachment_reader.rs`, `fn a_decode_budget_reads_the_full_64_bit_limit` | Buffer half only (2.9). A 64 KiB `/FlateDecode` file built in the test (the TS `pdfWithFile`/`deflatedZeros`, `U:…/attachments.test.ts:60-115`). `epdf-engine` has no deflate crate (`F:crates/epdf-engine/Cargo.toml`), so write a zlib stream of stored blocks by hand (header `78 01`, two stored blocks for 65,536 bytes, Adler-32 trailer, about 20 lines) rather than add a dependency. |

`worker-contents.test.ts` (gzip budget) stays TS-only.

## 4. Wire changes per wrapper

None. Reasons, per surface:
- Engine wire: `signatures.validationInfo` and `signatures.addValidationInfo` keep their request and reply shapes; the new refusal is an ordinary `error` envelope with `code: "PayloadTooLarge"` and `details { limit, max, value }`. `signatures.analyze` keeps its shape; only `policyVersion` moves from 6 to 8.
- `epdf-web` / `core-wasm`: the web runs upstream's TS engine, which brings 2.1 to 2.7 by merge.
- `epdf-uniffi`, Swift, Kotlin, .NET: no generated type changes. `DocumentProtection.PolicyVersion` is an `int` read through `WireInteger.ToInt` (`F:platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature.Ffi.cs:14`). `PayloadTooLarge` already maps to `INVALID_INPUT` for plugin calls (`F:crates/epdf-kernel/src/error.rs:282`).
- Literal 6 in a native test input: `F:crates/epdf-viewer-host/src/native_engine.rs:1828` is an input to `take_protection`, so it can stay.

## 5. Proposed sub-tasks

Each is one commit with its own tests. Commands run in the dev container. Order: 1 and 2 are independent; 3 depends on 2; 4 depends on 3 and on the upstream merge being in the branch (its generators run the upstream TS); 5 depends on the runtime pin (`map-runtime.md`); 6 is independent.

1. **feat(epdf-engine): a security store holds at most 2000 entries of one kind, read in one walk each** (2.1 to 2.4). `pdfium::Document::dss_data_into`, counts-first `read_validation_store`, `check_store_count`, two-pass `add`, doc comments on `error.rs`, `validation_info.rs`, `host.rs` arms. Tests: the three of `signature_validation_store.rs` (new). Run: `cargo test -p epdf-engine --test signature_validation_store --test signature_ltv` and `cargo test -p epdf-engine --lib features::signature::validation_info`. Estimate 0.5 day.
2. **feat(epdf-engine): recognize equivalent objects added with a document timestamp** (2.5 rules and helpers, the `StepContext` fields, `unwritten_objects_to_read`, `evaluate_step(input, timestamp_step)` with the pair path inside `evaluate_step`; policy version stays 6 in this commit or moves to 7, matching 9ec9345a80). Tests: the five `analysis.test.ts` cases in `analysis/tests.rs`. Run: `cargo test -p epdf-engine --lib features::signature::analysis`. Estimate 1.5 days (most of it the transcription of five interlocking predicates and the 120-line test builder).
3. **feat(epdf-engine): verify a timestamp's own revision when later validation data follows** (2.7 analyzer, 2.6 policy 8 and its doc, the output literals in `signature_analyze.rs`, `signature_read.rs`, `signature_compat_v4.rs`). Tests: `signature_adversarial.rs` with `common/mini_pdf.rs`. Run: `cargo test -p epdf-engine --test signature_adversarial --test signature_analyze --test signature_read --test signature_compat_v4 --test signature_protection`. Estimate 0.75 day.
4. **test(engine-conformance): regenerate the signature vectors under policy 8**. `pnpm --filter @embedpdf/tooling-engine-conformance run signature-ltv` and `run signature-protection` in the container, then `cargo test -p epdf-engine --test signature_ltv --test signature_protection`. Update the generator's doc table where it says "policy 5" (`F:tooling/engine-conformance/src/generate-signature-ltv-vectors.ts:15`, :375) only if the regenerated output changes the description; otherwise leave it. Any verdict that moves in `long-term.json` is a finding to read before accepting. Estimate 0.25 day.
5. **test(epdf-engine): sign a file that ends at %%EOF with no line ending** (2.8). Two tests in `signature_sign.rs`. Run: `cargo test -p epdf-engine --test signature_sign`. Lands after the runtime pin. Estimate 0.25 day.
6. **test(epdf-engine): a decode budget above 32 bits is read whole** (2.9). Run: `cargo test -p epdf-engine --test attachment_reader`. Estimate 0.1 day.

Before handing in: `cargo fmt --all -- --check` and `cargo clippy -p epdf-engine -p pdfium --all-targets -- -D warnings` in the container.

Total: about 3.5 days of work, plus review.

## 6. What could not be verified

- No test was run and no code was compiled; everything above is from reading the two trees.
- Whether any verdict in `long-term.json` changes under policy 8. The forbidden cases there (`iso-p1+information-only`, `iso-p1+store-only`, `iso-p1+timestamp-only`, `iso-p1-pdf20+store-only`, `ours-certified-p1-b-t+lt-no-vri+lta`, `pyhanko-certified-p1-b-lta`) are no-changes certifications, where the fill-level rules do not run, so no change is expected; the regeneration in sub-task 4 settles it.
- Whether the current Rust `add` already leaves nothing written when an entry fails mid-batch, through the host's transaction rollback. The two-pass port makes the question moot.
- That PDFium's size check counts a stored-block zlib stream the same as upstream's compressed zeros; the limit is on decoded bytes, so it should.
- That the EOF tests pass on the fork's PDFium build once the runtime pin lands; the Rust signing path uses the same PDFium save as the TS engine, but the fork's `assert_sealed_signature` (`F:crates/epdf-engine/src/features/signature/mutator.rs:752-753`) is a Rust port whose handling of a revision ending exactly at `%%EOF` was not traced.
- The cloud test in 16fe0402d5 (`cloudpdf/engine/test/signatures-cloud.test.ts`) is outside `packages/engine` and was not mapped.
