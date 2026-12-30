# CU-P2: opening scripts and who started an effect

A document that opens goes to the page it names, runs its start-up scripts, runs the rest of its opening action, and
then lets the first page's own open action go. Everything it starts carries what started it, so the Stage can refuse a
move once the app or the user chose a page.

The task owned 121 red cases and two that CU-P1 left. All are green except `reset-recalculates` in `form-scripting`,
which also needs CU-P3's reset context. `core/acrojs`, `actions-opening`, `actions-lifecycle`, `actions-script`,
`actions-dispatcher`, `stage-opening`, `form-purposes` and `stamp-placement` replay in full. `CU-P2-D1` to `CU-P2-D4`
in `decisions-kernel.md` say where Rust differs.

## Where it is

The latch is in `crates/plugins/stage/src/services/placement_latch.rs`. A page the app goes to, a restored view and
anything the user does to the camera count as chosen. The app's own zoom doesn't. Each lens has its own latch, and only the main
one runs the document's navigation.

The start-up scripts always run in the realm, since later scripts need their functions. What they change and ask for
counts once (`starting_once` in `crates/plugins/actions/src/scripting/realm.rs`): not again after a fault makes the
realm run them anew, and not at all once the opening is over or when a setting keeps them out. They use none of the
script nodes one dispatch may run.

`this.pageNum` is the page that shows. An action's script gets it with that page's annotations, read together, so
scrolling in between can't mix two pages.

The form plugin has one change, in `crates/plugins/form/src/scripting/controller.rs`: it passes the document's pages
to `script_fields_from_snapshot`, so a field knows its page. Its behaviour is CU-P3's.

## Upstream tests outside the vectors

| Upstream | Rust |
|---|---|
| `packages/plugin/stage/test/opening-page.integration.test.ts:173` | `gives_way_to_a_page_the_app_went_to_right_after_the_first_one_showed`, `crates/plugins/stage/tests/opening.rs` |
| `packages/core/acrojs/test/annots.test.ts:118` | none: it runs `prelude.js` in a script engine |
| `packages/core/acrojs/test/prelude.test.ts:131` | none, for the same reason |

No crate has a script engine to run the last two. Upstream's own suite runs them on the prelude that
`prelude_is_the_generated_file` pins.

`crates/plugins/actions/tests/opening.rs` and `crates/plugins/stage/tests/opening.rs` also hold what no vector looks
at: a document opened again, one closed while its script engine loads, a realm built anew, a sidebar beside the main
view, and a page chosen while the document loads. Two tests in `crates/plugins/actions/tests/behavior.rs` ran start-up
scripts with the opening `off`. Those scripts have no effects now, so the tests use the default opening.

## What a native app sees change

- With `auto`, the opening starts when the Stage first shows a page. It used to wait for a UI handler or a click, so
  an app with neither never opened on the document's page.
- A page the app or the user chose stays. The document's own `goto` is then `inert`, with `the app or the user already
  chose a page`, and a script's page change is a `ui-effect-suppressed` diagnostic.
- The document's page is there at once, without a scroll.
- Start-up scripts run as the document opens, before `/OpenAction`. A document without any loads no script engine.
- With the opening `off`, the document trigger off, or `javascript` not allowed for `lifecycle`, start-up scripts only
  lend their functions. Their messages, field changes and submits used to come with the first click.
- With the document trigger off, `/OpenAction` stays out too.
- The opening's result covers the start-up scripts: a failed one makes it `partial`, with a diagnostic.
- What a rule stops a script from is in the result of its run, besides the event.
- A script's page change goes to the Stage without a UI handler.
- `reset_view` before the first view shows takes the place of a page asked for earlier.
- A custom script sandbox gets `pages` on each field, the shown page as `document.pageNumber`, and the annotations of
  two pages when the script belongs to another page than the one that shows.

## Open

The form plugin still dispatches without saying that a script caused the trigger. That is CU-P3's, with
`dispatch_with`. The Android, Apple and .NET guides describe the old `auto`, and the exported comment on
`ActionsConfig.open_sequence` changed, so the bindings need generating again.
