# CU-ID: the held documentation branches

The three `docs/*-next-release-2026-12-28` branches are merged, one merge commit each, with no conflict. We read
every change against the merged Rust, the wrappers and upstream at `b220b1d59a`. Two statements were wrong, both in
the Android branch, and are corrected. None was dropped, and none is still waiting for code.

| Platform | Files | Hunks | Corrected | Dropped |
|---|---|---|---|---|
| Apple | 22 | 50 | 0 | 0 |
| Android | 26 | 62 | 2 | 0 |
| .NET | 15 | 36 | 0 | 0 |

## Corrected

| Where | It said | Why that's wrong |
|---|---|---|
| `platforms/android/docs/links-and-actions.md:658` | `OpenSequence.OFF` doesn't stop the document-level scripts | False since CU-P2. They still run, but only define their functions: `starts_scripts` in `crates/plugins/actions/src/services/policy.rs` and `starting_once` in `crates/plugins/actions/src/scripting/realm.rs`. The sentence is older than the branch, in a paragraph the branch changes. |
| `platforms/android/embedpdf/embedpdf/src/main/kotlin/com/embedpdf/Stamp.kt:169` | A placement on one page lands even when its caller is cancelled | Not true before this catch-up either. `place_asset` in `crates/plugins/stamp/src/ffi.rs` passes the cancel on since `3ab766f2f7`, and `place_on` checks it before it writes. |

## What the rest rests on

| Subject | Receipt |
|---|---|
| applying redactions and exporting annotations check their permissions | `redaction.apply` and `annotations.export` in `crates/epdf-viewer-host/src/native_engine.rs`; `protected_capabilities` in `crates/epdf-engine/src/features/signature/protection.rs`. CU-E2's `ProtectedDocument` still arrives as `permission-denied` (`crates/epdf-kernel/src/error.rs:289`). |
| who a stamped or restored import belongs to, `importedBy` | `import_annotations` in `crates/epdf-engine/src/features/annotation/transfer.rs`, `stamp_creation` and `restore_attribution` in `crates/epdf-engine/src/features/annotation/write/create.rs` |
| the scripts of one form write share the time; what a timeout does | `remaining_budget` in `crates/plugins/form/src/scripting/controller.rs`, `crates/plugins/form/src/write/values.rs`, `crates/plugins/form/src/write/reset.rs` |
| `groupedParts`, `finishCreationDraft`, a cancelled stamp on several pages | `crates/plugins/annotation/src/comments/build.rs`, `crates/plugins/annotation/src/write/drafts.rs`, `crates/plugins/stamp/src/write/placement.rs` |
| Apple's form fields and form settings, Android's zoom, turned pages, bookmarks and search colors, `OutlineModel.ActivateAsync` | the wrapper sources, which this catch-up didn't change there |

Three kinds of claim we could not check by reading. The .NET times (imports in
`platforms/dotnet/docs/articles/import-export.md:161`, scripts in `platforms/dotnet/docs/articles/actions.md:369`) were
measured before this catch-up and not again. No later commit touches the import code, and
[#246](https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/issues/246), behind the script times, is still open.
That listing is no longer slow rests on `eea50683aa`, without a new measurement. What other PDF apps show of a group
is the PDF standard's rule, not a test of ours.

The samples and snippets use members that exist, with the right argument names and number types. We compiled none.
`platforms/android/docs/check-samples.py` passes: 434 Kotlin fences in 29 files.

## Still to change, by the wrapper tasks

CU-P1 to CU-P3 made these passages false or incomplete, and the branches don't correct them. This is what we met while
reading the articles about actions, not a full list. `CU-P1.md` and `CU-P2.md` explain the first seven:

| Subject | Apple (CU-SW), `platforms/apple/EmbedPDF/Sources/EmbedPDF/EmbedPDF.docc/LinksAndActions.md` | Android (CU-KT), `platforms/android/docs/links-and-actions.md` | .NET (CU-NET), `platforms/dotnet/docs/articles/actions.md` |
|---|---|---|---|
| `auto` starts when the Stage first shows a page, not at a handler or a click | `LinksAndActions.md:203-205`, `LinksAndActions.md:224-229`, `LinksAndActions.md:252-254` | `links-and-actions.md:587-592`, `links-and-actions.md:608-615` | `actions.md:422-426`, `actions.md:438-443`, `actions.md:457-460` |
| start-up scripts run as the document opens, and with `off` or a blocked `javascript` row they only define functions | `LinksAndActions.md:352-355` | `links-and-actions.md:406` (and its sample) | `actions.md:205-206`, `actions.md:334-336`, `actions.md:516-517` |
| the print handler gets every print a script asks for | `LinksAndActions.md:178` | `links-and-actions.md:334` | `actions.md:347-348` |
| a page change that no handler takes goes to the Stage, under the `goto` rule | `LinksAndActions.md:179` | `links-and-actions.md:335`, `links-and-actions.md:655` | `actions.md:349` |
| the default policy says `allow` for `user` where it said `adapter`, and has an `alert` row | `LinksAndActions.md:166-167` | `links-and-actions.md:288-289`, `links-and-actions.md:324` | `actions.md:253-254`, which name only a handler |
| an address without a scheme is refused, except `www.` and `//host`, which arrive complete | `LinksAndActions.md:142-143` | `links-and-actions.md:427-430` | `actions.md:33-34` |
| handlers stack, a second one doesn't replace the first | `LinksAndActions.md:138-140` | `links-and-actions.md:432-433` | `actions.md:217-218` |

Three more:

- `platforms/dotnet/docs/articles/actions.md:210-211` says that the alert of a calculation counts as the person's when a
  hover script caused it. Since CU-P3 it counts for what caused it.
- `platforms/android/docs/forms-and-signatures.md:305` says that the script engine starts when the cursor first enters a
  field. In a document with start-up scripts it starts as the document opens.
- A document with a start-up script that fills in a field has unsaved changes at once, without a handler or a click.
  `LinksAndActions.md:212-213`, `links-and-actions.md:595` and `actions.md:430-431` are right, but matter to more apps now.

The generated pages under `docs/content/native` and `website/src/content/docs/native` still have the old text of all
three branches, until somebody generates them again.
