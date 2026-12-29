# Links and actions

Read and follow a document's links, and decide what its buttons, scripts and Submit actions may do.

Two plugins share this. The link plugin finds the links and follows them, and it's all most readers
need. The actions plugin runs everything else a PDF can attach to a click, a page or the document
itself. Leave it out and none of that runs.

## Read the links

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/ReadLinks")

A ``LinkItem`` has its page, its `bounds` in page points and its target, which `targetJson` holds as JSON. Links load a page at a time,
so call ``LinkCapability/ensureLoaded(_:)`` before ``LinkCapability/links(on:)`` or
``LinkCapability/link(at:on:)``, which finds the one at a point. ``LinkCapability/allLinks()`` loads
every page itself, which takes a while in a long document.

The `kind` in `targetJson` says where the link goes. `goto` is a place in this document, `uri` an address, and
`named` a viewer action such as `NextPage`. The rest are only reported and never followed: `goto-remote` (another
PDF file), `launch` (a program), `javascript`, and `unsupported` for any other.

With the annotation plugin in the viewer, which `PDFReaderModel` adds unless you pass `features` without
`.tools`, the links come from its list instead, and neither call waits for it. Wait for
``AnnotationCapability/whenSynced()`` there, or a page can read as having no links just after opening.

A scope without `doc.annotate.read` doesn't hide the links: without the annotation plugin they load all
the same.

## Follow a link

`activate` does what can be done inside the viewer and tells you the rest. In a reader it arrives in
`onLinkActivation`, and in a viewer without one it's what `activate` returns:

| ``LinkActivation`` | What happened | Your part |
|---|---|---|
| `.revealed` | the stage moved to a place in the document | nothing |
| `.destination` | a place in the document, with no stage to move | go there yourself |
| `.uri` | an address | check it, then open it |
| `.named` | a viewer action such as `NextPage` | do it, or ignore it |
| `.reported` | another file, a program or a script | show it, or ignore it |
| `.dispatched` | the actions plugin took it | see its events |
| `.none` | nothing to follow | nothing |

> Warning: `.uri` is exactly what the PDF says, `javascript:` and `file:` included. The link plugin
> doesn't check it. Open only the schemes you expect, as the snippet does with `http`, `https`,
> `mailto` and `tel`. An address with no scheme, such as `example.com`, fails that check too.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/ReadLinks", slice: "follow")

With the actions plugin installed, the address of a link that carries an action goes to `openUri` on your
``ActionUiHandler`` instead of coming back as `.uri`, and so do the addresses of buttons and bookmarks. Call one
function of yours from both places, so that every website gets the same check.

A tap follows a link under the `pointer`, `pan` and `form-fill` tools, and under a tool of yours that
enables `link-nav`. A link carried by another annotation, such as a stamp, is the exception: under a tool that can
edit annotations, as `pointer` and `pan` can, the tap selects the annotation instead. ``LinkCapability/isNavigationEngaged()`` says whether one is active. If you draw
your own pages, call ``LinkCapability/registerTapHandler()`` once per document; the reader does.

### Hear every followed link

``LinkCapability/events`` delivers `.activated` for each link followed through the plugin, by a tap, by a button of yours
or from code, so it's the one place to count them:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/HearFollowedLinks")

`targetJson` is the link's target, such as `{"kind":"uri","uri":"https://example.com"}`, and `activation` is what
became of it, as in the table above. With the actions plugin that's `.dispatched` for most links, but the target is
still there. The event only reports the link and can't stop it. An address can hold a name or a token: decide what
you keep of it.

## Show where links are

The reader doesn't mark links. It follows a tap on one, but gives VoiceOver and the keyboard nothing
to land on. Lay buttons over the pages from the same data to fix both:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/LinkButtons")

A tap on a button reaches the reader too. With the `.links` feature the reader would follow the link as well, and
the address would open twice, or a Submit link would submit twice. So the snippet leaves `.links` out of `features` and
adds the link plugin by itself. When you list `features`, add `.forms` if you show forms.

`label` is the address, the name of the action, "Go to destination", or "Link" for another file, a program or
a script. It's in English, so give a better one when you know it.

## Make a link

A link is an annotation, so you make one with a draft. Any other annotation can act as a link too:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/AddALink")

<doc:Annotations> lists the targets, places in the document included.
To let a tap follow the link on a shape, use a tool without `annotation-edit`, or call
``LinkCapability/activate(_:)-(AnnotationLinkTarget)`` from a button of your own.
``AnnotationThreadsCapability/clearLink(_:)`` takes a link off a shape. The ``ToolID/link`` tool draws
a link area by hand; give the new annotation its target with a ``LinkAnnotationPatch``.

## Run a document's actions

Install the actions plugin with ``ViewerConfigBuilder/actions(_:)``. Form buttons that reset or hide
fields then work, links with an action go through it, and a page or document can act when it opens.
Whatever touches the world outside the page asks your ``ActionUiHandler``:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/HandleActions")

The handler's methods run on the viewer's kernel thread. Hand the work to the main actor and return.
Set it for each document you open. `ActionUiSupport` says which of `alert` and `gotoPage` you
implement. With either `false`, what a script asks for there is dropped, and no diagnostic says so.

`openUri` gets the address and its options: `isMap`, for a link that wants the point that was clicked, and `origin`,
what set it off. It doesn't get the document, so keep that in the handler you make for each one. A second
``ActionsCapability/setUIHandler(_:support:)`` replaces the first from the next action on. Unregistering the first
afterwards leaves the second in place.

Here the address has been checked: only `http`, `https`, `mailto` and `tel` get through, trimmed. One
with no scheme passes as it is, so `URL(string:)` needs `https://` put in front. The PDF still wrote it.
Ask before you open it.

### The policy

What runs depends on the action and on what set it off: a click (`user`), the pointer moving over
something (`hover`), or a page or the document opening, closing or saving (`lifecycle`).

| Action | `user` | `hover` | `lifecycle` |
|---|---|---|---|
| `goto`, `named`, `hide`, `resetForm`, `javascript` | `.allow` | `.allow` | `.allow` |
| `uri` | `.adapter` | `.report` | `.report` |
| `print`, `submitForm` | `.adapter` | `.block` | `.block` |

`.allow` runs it, `.adapter` hands it to your app, `.report` only says so in a diagnostic, and
`.block` does nothing, silently. JavaScript is allowed here but still off: scripts need an
engine first, as "Scripts" below explains.

A script's own requests don't all follow the table:

| A script asks to | What decides |
|---|---|
| Submit the form | The `submitForm` row |
| Print | The `print` row for the script of an action. A form field's own script needs only `doc.print` |
| Show an alert or go to a page | Nothing: every request reaches your handler |
| Hide or reset fields | The `javascript` row that let the script run, not `hide` or `resetForm` |

So an alert can come up as the document opens or the pointer moves. The sample above ignores the ones whose
`origin` isn't `.user`. A field's own script that runs because someone entered a value counts as `.user`. Those scripts,
which calculate, check and format fields, run whatever the `javascript` row says, once scripts are on.

Some never run, and no policy changes that: starting a program, opening another PDF or an embedded
one, playing a sound or a movie, and importing data. They come back `.blocked`.

Pass an ``ActionPolicyPatch`` in ``ActionsConfig``, or change it later with
``ActionsCapability/updatePolicy(_:)``, which applies to every open document. You name only the cells
that differ.

Actions have no permission of their own, and what they do keeps its usual one. Printing needs `doc.print`, setting,
resetting or hiding a field needs the right to fill it in, and hiding an annotation needs `doc.annotate.modify`.
A submission is the exception, as "Submit" below explains.

### Actions that run by themselves

`openSequence` decides when the document's own open actions run. `.auto`, the default, waits for your
first ``ActionsCapability/setUIHandler(_:support:)`` or the first click, and runs them before a save,
a print or ``ActionsCapability/prepareClose()`` if neither has happened. `.headless` runs them at open,
and `.off` never does. `triggers` turns off the document, page or annotation events as a group; a click
still works. `document: false` doesn't stop the open actions: only an `openSequence` of `.off` does.

> Important: A document can name the page it opens at, and going there is part of the open actions. With `.auto`
> that can come after your app has restored the reader's place, when you set the UI handler or at the first click,
> and it moves the view away. Read ``ActionsCapability/events`` into a constant, then set the handler, wait
> for `.openSequenceCompleted` on that stream, and restore the place. The event comes once, so a stream you ask for
> afterwards can miss it. `.off` avoids it too, but skips the document's other
> open actions.

For the actions a document attaches to closing or saving, call ``ActionsCapability/prepareClose()``
before you close it. ``PDFViewer/save(_:mode:)`` runs the save actions itself, before and after.

> Warning: Don't call `save` inside ``ActionsCapability/runDocumentVerb(_:operation:)``. Each waits for
> the other, and neither returns. That call is for work of your own that the viewer doesn't know is a
> save or a print, such as printing with the system.

### Report pages you draw yourself

Only the stage plugin reports pages. Without it the actions a PDF attaches to a page never run, except the first
page's under `.headless`, and no diagnostic says so. If your app draws the pages, report them with
``ActionsCapability/dispatch(_:)``:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/ReportPages")

The actions run as `lifecycle` in the policy. Don't do this beside the stage plugin, or each action runs twice.

What you do for the first page depends on `openSequence`, so that the document's own open actions come first:

- `.auto`: reporting a page doesn't start them. Read ``ActionsCapability/events`` into a constant, set the UI handler,
  wait for `.openSequenceCompleted` on that stream, and then report the page. Without a handler, that event waits for the
  user's first click, a save, a print or ``ActionsCapability/prepareClose()``.
- `.headless`: the viewer runs the first page's `.open` actions itself. Report only `.visible` for that page, or they
  run twice.
- `.off`: report the page right away.

`dispatch` also takes `.activate` for a click on an annotation you draw yourself, and `.annotation` for its pointer and
focus events. ``ActionsCapability/canDispatch(_:)`` says whether `triggers` has that group on.

### Submit

The viewer never sends a form anywhere. A Submit action hands the values and the address to your
``ActionSubmitHandler``, and the request is yours to make:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/SubmitAForm")

Without a handler, the action is `.blocked` with a `noSubmitSink` diagnostic. It also needs the form
plugin, which collects the values. `url`, `method` (`post` or `get`) and `format` are what the PDF asks for. Your
request needn't follow them, and turning the entries into that format is part of it.

Nothing checks the required fields before a submission. Call ``FormCapability/validate()`` in the task that sends
the request, before it does, and tell the user what's missing instead of sending.

The `doc.forms.submit` permission doesn't keep your handler from being called. To turn submissions off, install no
handler, or set `submitForm` to `.block` in the policy.

### Print

The package doesn't print. A print action, once allowed, calls your handler's `print`, and runs the
document's own print actions before and after it. <doc:OpeningAndSaving> shows how to hand the saved PDF to the system.

### Run, preview or replace an action

``ActionsCapability/actionTree(for:)`` reads the actions behind a link, a field, a page, a bookmark or
the document without running them, and ``ActionsCapability/execute(_:context:)`` runs a tree and
returns each step's outcome. ``ActionsCapability/executeNamed(_:context:)`` runs one by name.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/RunAnAction")

The `origin` you pass picks the policy's column. As `.lifecycle`, the opening action here can't print or open an
address. As `.user` it could, so don't pass that for something the user didn't ask for. An opening page that the
file names without an action has no tree.

``ActionsCapability/registerExecutor(for:_:)`` puts your own code behind `goto`, `named`, `reset-form` or
`javascript` actions. It isn't called for the others, nor for the named `Print`. The last one
registered wins, and the policy still applies. Unregistering it doesn't bring a built-in executor
back, so replace `goto` or `reset-form` only for the life of the document.

### Events

| ``ActionsEvent`` | Use it for |
|---|---|
| `.executed` | what ran, with each step's status |
| `.diagnosticReported` | why something didn't: `noAdapter`, `noExecutor`, `noSubmitSink`, `blocked` |
| `.scriptFailed`, `.scriptDiagnosticReported` | errors and warnings from a script |
| `.openSequenceCompleted` | the open actions are done |

## Scripts

The actions plugin runs a document's JavaScript through the script engine you give it, set on
the ``ActionsConfig`` that the actions plugin installs with. Build that config with
``EmbedPDFBindings/ActionsConfig/forCurrentTimeZone(policy:triggers:openSequence:javascript:)``
to capture the device's current UTC offset for script dates. You can pass `policy`, `triggers`,
`openSequence` and `javascript` as needed. The offset stays fixed for the viewer's lifetime.

The package ships a script engine on JavaScriptCore. Pass
`ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory())` as `javascript`.
Without `javascript` every script is skipped, and one attached to an action gives a `noExecutor` diagnostic.
``ActionsCapability/isScriptingEnabled()`` is `false`. With `enabled: true` and no `engine` it's `true`,
and every script fails: writing a form field that has one throws ``PDFError/Code/operationFailed``.

A script can read and change fields and annotations, go to a page, ask to print, show an alert and submit the form. It
can't reach your app's objects, files or the network. ``JavaScriptCoreEngineFactory`` runs it inside your app's
process, on a queue of its own and in a bare `JSContext`, so what it can still do is use up its time budget.

> Important: JavaScriptCore has no public execution time limit, so
> ``JavaScriptCoreEngineFactory`` enforces a script's time budget by abandoning its realm. A
> runaway script keeps one thread busy until the app exits. Memory and stack budgets aren't
> enforced. JavaScript on a real document also needs the form and annotation plugins, whose
> engine paths the script world reads.

A script gets 50 ms unless you set another `budget`, and one action runs 16 scripts at most. To keep
form calculations but not the scripts that opening, turning a page or closing sets off, block the
lifecycle column: `ActionPolicyPatch(javascript: PartialActionPolicyRow(lifecycle: .block))`.

> Warning: That doesn't stop the scripts a PDF keeps for the whole document. They run just
> before the first script that does, such as a field's own script at a form write, or the script of a link
> or button at a click, and they can show an alert and change other fields. No policy stops them when a
> form's fields have scripts. For a file you don't trust, leave `javascript` out.

### Scripts can't open websites

`app.launchURL`, `getURL` and `mailDoc` do nothing in a script, and no setting turns them on. The script goes on, and
each call gives a `.scriptDiagnosticReported` event with the code `.blockedNetwork`. The event names the function but not
the address, so your app can't open it instead. An ordinary web link still works, and so does a button whose action
is a web address.

### What scripts know about the person

A script can read a name, a login name, a company and an email address from `identity`, and it can write
them into a field that a Submit action sends. The viewer fills them from the ``SyncIdentity`` of the
viewer that opened the document:

| A script reads | It gets |
|---|---|
| `identity.name` | `displayName`, or `userId` when there's no name |
| `identity.loginName` | `userId` |
| `identity.corporation`, `identity.email` | an empty string |

Without an identity all four are empty. If your user IDs are private, such as an email address or a key in your
database, give scripts something else:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/ScriptIdentity")

An ``ActionsScriptIdentity`` counts from the next script that runs, in every document of the viewer, those you open
later included. You can set it only once a document is open, so with an `openSequence` of `.headless` the first
document's opening scripts can still read the values in the table. A member you leave out keeps the value from the
table, so pass an empty string to hide one. `clearIdentity: true` in the patch goes back to
the table.

Scripts are a reason to be careful with files you don't know. <doc:Security> has the settings for those.
