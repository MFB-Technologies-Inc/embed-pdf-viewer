# CU-P1: the viewer's own UI and the policy

An action can open a website, show a message, move the view or print without a UI adapter now. The app's newest
adapter that has a handler gets the request, then the function the app gave the viewer, then the host's own way
(`crates/plugins/actions/src/services/ui.rs`). The rules say `allow` where they said `adapter`, and a script's
message has a row of its own, `alert`.

33 of the 35 red cases are green: `actions-submit` replays 10 of 10, `actions-asks` 29 of 29 and
`actions-dispatcher` 30 of 31. The two CU-P4 cases that waited for this, `activate-dispatches-through-actions` and
`activation-through-link-and-actions`, are green too. Two cases stay red:

- `script-print-goes-to-the-adapter-for-every-origin` (`actions-script`) stops at the script's world, which lacks
  `fields[].pages`. That is CU-P2's. Its subject is covered by
  `a_scripts_print_reaches_the_adapter_whatever_the_print_rule_says` in `crates/plugins/actions/tests/behavior.rs`.
- `a-user-execute-arms-the-open-sequence` (`actions-dispatcher`) needs the opening's `view`, also CU-P2's.

`a-submit-for-the-forms-listeners` was red for a member of the suite's own mock, `flagsRaw`, which
`ActionSubmitRequest` no longer has. The mock lost it, and so did the one behind `the-document-home` in
`actions-submit`. Those two cases are all that changed in the vectors, and only by that member.

## The print rule

The fork's own check is gone (D-1). Without a kernel printer, which is every native host today, the app's handler
gets each script's `print()`, whatever the `print` rule says. With a printer, the rule decides for every origin.
No vector has a printer, so `crates/plugins/actions/src/lifecycle/document_events.rs` tests that. The document's
own permission still stops a print first.

## What a native app sees change

- `uri`, `print` and `submitForm` read `allow` for `user` where they read `adapter`. A stored policy that says
  `adapter` works as before, and one without an `alert` row gets the default row.
- `ActionPolicy` and `ActionPolicyPatch` have an `alert` member. The three bindings need generating again, and the
  .NET mapping needs the member (CU-H).
- A script's `print()` reaches `ActionUiHandler.print` for `hover` and `lifecycle` too. The user asked only when
  `context.origin` and `context.phase` are both `User`. A start-up script that a click started arrives with the
  origin `User` and the phase `Boot`, so an app that looks at the origin alone prints what the document asked for
  by itself. The same holds for `alert`.
- `open_uri` gets a complete address: `www.a.test` arrives as `https://www.a.test`. An address without a scheme
  that isn't `//host` or `www.`, such as `example.com/x` or `/x`, is refused. It used to arrive as written.
- A refused address says `this address must not open` instead of `scheme not allowed`, and is `blocked` with no
  handler installed too, where it was `no-executor`.
- `set_ui_adapter(None)` turns the viewer's own way off until that registration is unregistered. Dropping the
  registration doesn't turn it on again.
- Handlers stack. Unregistering the newest brings back the one before. A handler that is overwritten without
  `unregister()` used to be dropped. It now stays until the document closes and gets what the newer one doesn't
  implement: after a handler with `alert: false`, alerts still go to the old one.
- A script's message or page change that nobody takes gives a `no-adapter` diagnostic. A handler that said it
  implements neither got silence before.
- A submit that a start-up script asks for counts as `lifecycle`, so the default rules stop it even when a click
  started the script.
- The messages of `no-adapter` and `no-submit-sink` are upstream's new ones.

## Open

A native host still opens and shows nothing itself, so an app needs its handler until CU-H adds the platform
callbacks. No Stage registers a page navigator before CU-P2: until then a script's page change without a handler
is reported as `no-adapter`. `rule_allows` and `starts_scripts` have no caller before CU-P2 either.
