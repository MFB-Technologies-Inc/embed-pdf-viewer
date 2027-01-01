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
every page itself. Both lists omit links without a target.

The `kind` in `targetJson` says where the link goes. `goto` is a place in this document, `uri` an address, and
`named` a viewer action such as `NextPage`. Without the actions plugin, the rest are only reported: `goto-remote` (another
PDF file), `launch` (a program), `javascript`, and `unsupported` for other kinds or
a damaged action the engine can't read completely.

With the annotation plugin installed, links come from its records. `PDFReaderModel` installs
it with `.tools`. Wait for ``AnnotationCapability/whenSynced()`` and check that
``AnnotationCapability/status()`` is `.ready` before reading the links. A failed or forbidden
read can otherwise look like a page with no links. The link plugin's own readiness checks
don't report that failure.

Where links overlap, ``LinkCapability/link(at:on:)`` gives the smallest, and it's `nil` where there's none.
``LinkCapability/link(_:on:)`` finds a link again by its `id`. ``LinkCapability/status(for:)`` is `idle`, `loading`, `ready`,
`error` or `forbidden` for a page, and ``LinkCapability/isLoaded(_:)`` says whether it's ready. With the annotation plugin both
always say ready.

Without the annotation plugin, refresh your list or overlay on `.loaded` in ``LinkCapability/events``.
It arrives when a page loads, including a reload after an edit. With the annotation plugin
there's no link load event. Follow ``AnnotationCapability/events`` for edits instead.

This list uses a reader with `.tools` and `.links` enabled.
Give it `.id(ObjectIdentifier(session.reader))` so each document starts with an empty list.
It takes a snapshot at open.
Reload after edits using the events above. It reads one page at a time because
cancelling the task that awaits ``LinkCapability/allLinks()`` doesn't stop the reading:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/LinkList")

A scope without `doc.annotate.read` doesn't hide the links: without the annotation plugin they load all
the same.

## Follow a link

``LinkCapability/activate(_:)-(LinkItem)`` follows a link you have, and ``LinkCapability/activate(at:on:)`` finds the one at a
point and follows it, or answers `nil`. To preview a `LinkItem`, pass `item.targetJson` to
``LinkCapability/resolve(targetJSON:)``. For an `AnnotationLinkTarget` use ``LinkCapability/resolve(_:)``.
The ``LinkResolution`` is `.destination`, `.uri`, `.named` or `.reported`. Resolution checks
that the page exists. It ignores actions and whether a stage can show the destination.
Activation can dispatch an action, move the stage or use your opener.

`activate` returns the outcome. While the reader listens, its `onLinkActivation` receives the
same outcome even for a call from code. Handle the address once. For example, the link list
above leaves the return value to the reader's callback.

Check cancellation before calling `activate`. Once an action starts, cancelling the task
doesn't stop it.

| ``LinkActivation`` | What happened | Your part |
|---|---|---|
| `.revealed` | the stage moved to a place in the document | nothing |
| `.destination` | a place in the document, with no stage to move | go there yourself |
| `.uri` | an address | check the scheme, show the destination and ask before opening it |
| `.openedUri` | the viewer queued the address for your ``ViewerURIOpener`` | don't open it again |
| `.named` | a viewer action such as `NextPage` | do it, or ignore it |
| `.reported` | a missing page, another file, a program or a script | show it, or ignore it |
| `.dispatched` | the actions plugin took it | see its events |
| `.none` | nothing to follow | nothing |

> Warning: `.uri` is exactly what the PDF says, `javascript:` and `file:` included. The link plugin
> doesn't check it. Open only the schemes you expect, as the snippet does with `http`, `https`,
> `mailto` and `tel`. An address with no scheme, such as `example.com`, fails that check too.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/ReadLinks", slice: "follow")

Show the address and its ASCII host name and ask before opening it. Link text can say something
else, and different hosts can use letters that look alike. Inside your app, allow only known paths that display
information without changing anything.

With the actions plugin installed, the address of a link that carries an action goes to `openUri` on your
``ActionUiHandler`` instead of coming back as `.uri`, and so do the addresses of buttons and bookmarks. Call one
function of yours from both places, so that every website gets the same check. This one opens just the help page in the app:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/OpenAddresses")

For addresses beginning with `www.`, the example adds `https://`. For `//`, it adds `https:`.
Ignore a relative path such as `/help` unless you know which site it belongs to.
To disable websites, leave the platform opener unset, ignore `.uri`
and set the `uri` row of the policy below to `.block`.

An address with a scheme of your own, such as `acme:invoice/42`, never reaches `openUri`.
For a link, read `targetJson` on `.activated`. For a button or bookmark, look at the tree in
`.executed` on ``ActionsCapability/events``. It still contains the address when the step is
blocked. The address check reports a `blocked` diagnostic. A policy of `.block` stops
the step silently.

A PDF can store a destination directly. Its target has kind `goto` and `hasAction` is `false`.
If the page exists, following it returns `.revealed` with a stage and `.destination` without
one, even with the actions plugin installed. A missing page gives `.reported`.

### Open addresses in one place

A ``ViewerURIOpener`` opens the addresses of links, bookmarks and actions, in every document of the viewer. Set it with
``PDFViewer/setPlatform(_:)`` before you open one:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/SetAPlatform")

The viewer passes on only `http`, `https`, `mailto` and `tel`. It expands the same `www.`
and `//` prefixes to HTTPS. Other addresses without a scheme give `.reported`.
The PDF supplied the address, so ask before you open it.

For a web link the viewer passes to your opener directly, `activate` returns `.openedUri`.
``LinkCapability/events`` reports the same. A link sent to the actions plugin reports
`.dispatched` instead. The `address` in `.openedUri` is the
text of the PDF, to show or to count, never to open. It also doesn't say that the address opened: when your opener throws,
``PDFViewer/observeReportedErrors()`` reports `openUri failed` without your error's text. Show a
useful failure message in your app and keep the address and error text out of logs.

Use the optional `documentID` in `openURI` to choose the window for your dialog. Provide a
fallback when it's `nil`. Requests arrive one at a time. The next address waits for your
method to return, including any wait for the user.

The viewer retains the platform. Hold the viewer weakly if you need it there. Calling
`setPlatform(nil)` removes the opener, alert presenter, file picker and saver together. Replacing
the platform drops queued addresses and messages. A file already handed to a saver stays with it.
To change the document fetcher, create another viewer (<doc:OpeningAndSaving>).

### Choose which taps follow links

A tap follows a link under the `pointer`, `pan` and `form-fill` tools, and under a tool of yours that
enables `link-nav`. A link carried by another annotation, such as a stamp, is the exception: under a tool that can
edit annotations, as `pointer` and `pan` can, the tap selects the annotation instead. ``LinkCapability/isNavigationEngaged()`` says whether one is active. If you draw
your own pages, call ``LinkCapability/registerTapHandler()`` once per document; the reader does.

Under ``ToolID/link``, and any other tool that selects links without enabling `link-nav`, a tap selects the link, to
move it or give it another target, and doesn't follow it.

### Hear every followed link

``LinkCapability/events`` delivers `.activated` for each link followed through the plugin, by a tap, by a button of yours
or from code, so you can count them here. Use `showTarget` for an on-screen display only:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/HearFollowedLinks")

`targetJson` is the link's target, such as `{"kind":"uri","uri":"https://example.com"}`, and `activation` is what
became of it, as in the table above. With the actions plugin that's `.dispatched` for most links, but the target is
still there. The event only reports the link and can't stop it. An address can hold a name or a token.
Keep the target and activation details out of logs.

## Show where links are

The reader doesn't mark links. Give this view an open `PDFReaderModel` made with
`features: [.search, .selection, .tools]` and `configure: { $0.link() }`. Ask about unsaved
changes before opening another document (<doc:OpeningAndSaving>). Lay buttons over the links
so VoiceOver and the keyboard can reach them. In `askToOpen`, show the address and ask for
confirmation. Give `AccessibleLinksScreen` the identity `.id(ObjectIdentifier(session.reader))`
so old buttons disappear before a new page can accept a tap. Refresh after link edits.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/LinkButtons")

A tap on a button reaches the reader too. With the `.links` feature the reader would follow the link as well, and
the address would open twice, or a Submit link would submit twice. So the parent leaves `.links` out of `features` and
adds the link plugin by itself. When you list `features`, add `.forms` if you show forms.

`label` is the address, the name of the action, "Go to destination", or "Link" for another file, a program or
a script. It's in English, so give a better one when you know it. `help(_:)` shows it as a tooltip on the Mac.

## Make a link

Creating a link takes the same permission as creating another annotation. Check
``AnnotationCapability/canCreate()`` before you offer the tool. A link you create with a draft
stores an action, even for a place in this PDF. With the actions plugin, activating the
stored link returns `.dispatched`. You can also attach a target to a shape.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/AddALink")

<doc:Annotations> lists the targets, places in the document included.
To let a tap follow the link on a shape, use a tool without `annotation-edit`, or call
``LinkCapability/activate(_:)-(AnnotationLinkTarget)`` from a button of your own.
``AnnotationThreadsCapability/clearLink(_:)`` takes a link off a shape. The ``ToolID/link`` tool draws
a link area by hand; give the new annotation its target with a ``LinkAnnotationPatch``.

## Run a document's actions

Install the actions plugin with ``ViewerConfigBuilder/actions(_:)`` to run link actions and
actions attached to a page or document. Add the form plugin to reset or hide fields and the
annotation plugin to hide annotations.

Use an ``ActionUiHandler`` for addresses, printing, alerts and page requests from scripts.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/HandleActions")

The handler's methods run on the viewer's kernel thread. Hand the work to the main actor and return.
Before showing a dialog or printing, check that the requesting document is still open.
Use that document even if another tab is now active.
Set it for each document you open. `ActionUiSupport` says which of `openUri`, `alert` and `gotoPage` you
implement, all of them unless you say otherwise. What you leave out goes to the handler you set before this one, and then the viewer's own
way: a page change to the stage, an address or an alert to the platform you set with ``PDFViewer/setPlatform(_:)``. Say
`openUri: false` in a handler that is only there to print, or it takes every address and your ``ViewerURIOpener`` gets none.

`openUri` gets the address and its options: `isMap`, for a link that wants the point that was clicked, and `origin`,
what set it off. It doesn't get the document, so keep that in the handler you make for each one. Handlers
stack: a second ``ActionsCapability/setUIHandler(_:support:)`` goes in front of the first and doesn't replace it, so unregister the
one you're done with. Passing `nil` takes out all of them, and also turns the viewer's own way off until you unregister what that call
returned. The viewer can still queue addresses and alerts for the platform.
Your ``ActionSubmitHandler`` is different: there's one, a second replaces it, and `nil` takes it away.

`openUri` accepts only `http`, `https`, `mailto` and `tel`. It receives a complete address,
with the same prefix rules as the platform opener. Ask before opening it.

An alert's `message` and its optional `title` are the document's words. Show them as plain text, in a dialog that
says the document is speaking. The options also have the `icon` number the script asked for, its `phase` and its `origin`. A script doesn't
wait for your alert, so queue them: a second one can arrive while the first is open.

Treat comments, titles, metadata and file names the same way. Display plain text. If you
insert any of it into HTML for a `WKWebView`, escape it first.

In `gotoPage`, the script supplies a zero-based page number. Check that it's a whole number
from zero up to but excluding the current page count before using it as an index.

| The document wants to | It reaches | Turn it off with |
|---|---|---|
| Open a website | `openUri` or your ``ViewerURIOpener``, or `.uri` for a plain link without one | `.block` in the `uri` row, no opener, and nothing done for `.uri` |
| Print | `print` | A scope without `doc.print`, or no handler that prints. `.block` in the `print` row stops a Print action, not a script |
| Submit a form | Your ``ActionSubmitHandler`` and ``FormCapability/submissions`` | Set the `submitForm` row to `.block`, or leave both unused |
| Show a script's alert | `alert`, or your ``ViewerAlertPresenter`` | `ActionUiSupport(alert: false)` and `.block` in the `alert` row, or no JavaScript |
| Act as it opens | Nothing of yours: it runs by itself | An `openSequence` of `.off` |

### The policy

What runs depends on the action and on what set it off: a click (`user`), the pointer moving over
something (`hover`), or a page or the document opening, closing or saving (`lifecycle`).

| Action | `user` | `hover` | `lifecycle` |
|---|---|---|---|
| `goto`, `named`, `hide`, `resetForm`, `javascript` | `.allow` | `.allow` | `.allow` |
| `uri` | `.allow` | `.report` | `.report` |
| `print`, `submitForm` | `.allow` | `.block` | `.block` |
| `alert`, a script's message | `.allow` | `.allow` | `.report` |

`.allow` runs it, `.adapter` does the same, `.report` only says so in a diagnostic, and
`.block` does nothing, silently. JavaScript is allowed here but still off: scripts need an
engine first, as "Scripts" below explains. No policy decision asks for confirmation.
Ask in your handler before acting.

A script's own requests don't all follow the table:

| A script asks to | What decides |
|---|---|
| Submit the form | The `submitForm` row |
| Print | Your handler's `print`. It gets every request, whatever the `print` row says, once `doc.print` is allowed |
| Show an alert | Your handler's `alert`, which gets every one. Without it the `alert` row, and then your ``ViewerAlertPresenter`` |
| Go to a page | Your handler's `gotoPage`, which gets every one. Without it the `goto` row, and then the stage |
| Hide or reset fields | The `javascript` row that let the script run, not `hide` or `resetForm` |

So with a handler an alert can come up as the document opens or the pointer moves. The sample above ignores the ones whose
`origin` or `phase` isn't `.user`: a person asked only when both are. A field's own script that runs because someone entered a value counts as `.user`, and one that
runs because the document changed the value counts as `.lifecycle`. Those scripts,
which calculate, check and format fields, run whatever the `javascript` row says, once scripts are on.

Without a handler that has `alert`, a message the row stops with `.report` gives a `blocked` diagnostic, and one it lets
through that nobody shows gives `noAdapter`.

Some never run, and no policy changes that: starting a program, opening another PDF or an embedded
one, playing a sound or a movie, and importing data. They come back `.blocked`. Actions for
3D views, renditions, article threads, layer switches and page transitions are inert.

Pass an ``ActionPolicyPatch`` in ``ActionsConfig``, or change it later with
``ActionsCapability/updatePolicy(_:)``, which applies to every open document. You name only the cells
that differ. To see what a change does, run one action with two origins:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/TryARule", slice: "rule")

The click is now blocked without a word, and the `lifecycle` run is blocked with a diagnostic.

Actions have no permission of their own, and what they do keeps its usual one. Printing needs `doc.print`, setting,
resetting or hiding a field needs the right to fill it in, and hiding an annotation needs `doc.annotate.modify`.
A submission is the exception, as "Submit" below explains.

### Actions that run by themselves

`openSequence` decides when the document's open actions run. With `.auto`, the default, the
first of these starts them: the stage shows a page, you set a UI handler, you dispatch
the document's `.open` trigger, or an action or trigger runs with `.user` origin.
A tap on blank paper doesn't count. If still pending,
they run before a save, print or ``ActionsCapability/prepareClose()``. Closing without that
call drops pending open actions. Use `.headless` to run them at open or `.off` to skip them.

`triggers` controls document, page and annotation events separately. With `document: false`,
document open actions stop, but page open actions can still run.
Passing `TriggerGates(annotation: false)` as `triggers` stops pointer release actions, so
some buttons stop working. An explicit `.activate` trigger still runs.

The document goes to its opening page first, and then runs its other open actions. They run once. What a rule stopped
then doesn't run when you loosen the rule, only when the document is opened again. You can change `openSequence` with
``ActionsCapability/updateSettings(_:)``, which reaches the documents whose open actions haven't run yet. One opened under `.off`
counts as run. An opening script
that fills a field is an edit like any other, so a document can have unsaved changes before anyone touched it.

A shipping label prints itself with a Print action or with a script. For an action, open the `lifecycle` column for
printing:

```swift
ActionsConfig(policy: ActionPolicyPatch(print: PartialActionPolicyRow(lifecycle: .adapter)))
```

A script needs `javascript`, as "Scripts" below shows, and no rule: its request always reaches your handler, with the origin
`.lifecycle`. So a `print` that checks for `.user` drops it. Let `.lifecycle` through there, and print when there's no context at all, because
that's a Print action the policy already allowed.

Every document that viewer opens can then print by itself, so use it only for files of your own.

> Important: The open actions run once, and a print with no handler is lost. Set the handler before the stage
> shows a page: open the document, set the handler, and only then show the reader. A `PDFReaderModel` shows
> its document by itself, so open such a file with a ``PDFViewer`` and a `StageReaderModel` of your own.

A document can name the page it opens at, and going there is part of the open actions. A page that your app or the user
chose by then stays, and so does a place you restored. The document's page change is then `.inert`.

> Warning: Inside an executor or the operation you pass to
> ``ActionsCapability/runDocumentVerb(_:operation:)``, never wait for another action, a save,
> `prepareClose()` or another document verb on the same document. They wait for your work to
> finish and can block every later save. Return first so the user can save their edits.

Call ``ActionsCapability/prepareClose()`` before closing to run close actions.
``PDFViewer/save(_:mode:)`` runs the save actions itself. Use `runDocumentVerb` for your own
operation, such as printing from a toolbar. It runs the document's before actions, your work
and the after actions, skipping the last if your work throws. A Print action already wraps
your handler's `print` this way. Don't wrap it again.

### Report pages you draw yourself

Only the stage plugin reports pages. Without it the actions a PDF attaches to a page never run, except the first
page's under `.headless`, and no diagnostic says so. If your app draws the pages, report them with
``ActionsCapability/dispatch(_:)``:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/ReportPages")

When several pages show, send `.close` and `.open` only when the current page changes.
Send `.invisible` for each page leaving the view and `.visible` for each entering it, even
when the current page stays the same.

The actions run as `lifecycle` in the policy. Don't do this beside the stage plugin, or each action runs twice.

What you do for the first page depends on `openSequence`, so that the document's own open actions come first:

- `.auto`: reporting a page alone doesn't start the sequence. Subscribe to ``ActionsCapability/events``
  before setting the UI handler. Wait for `.openSequenceCompleted` before reporting the first page.
  Without a handler, if document triggers are enabled, start the pending sequence with
  `let result = try await actions.dispatch(.document(event: .open))`. Wait for the result
  and check its `steps` and `diagnostics` before reporting the page.
- `.headless`: the viewer runs the first page's `.open` actions itself. Report only `.visible` for that page, or they
  run twice.
- `.off`: report the page right away.

`dispatch` also takes `.activate` for a click on an annotation you draw yourself, and `.annotation` for its pointer and
focus events. ``ActionsCapability/canDispatch(_:)`` says whether `triggers` has that group on.

### Submit

The viewer never sends a form anywhere. A Submit action hands the values and the address to your
``ActionSubmitHandler``, and the request is yours to make. Set a handler for each document.
Pause input and finish pending edits before submission. Keep the form unchanged until the
check finishes. For a known form, pass the entries you expect in submission order as `expected`.
Use the answers the user confirmed, including the selected checkbox's state name. The sample
refuses any difference, including a change in order.
The sample uses a fresh ephemeral session without signing in. If the server requires
authentication, sign in with the document's account through that session before calling
`session.data(for:delegate:)`. See <doc:OpeningAndSaving#Fetch-documents-yourself>.
Supply `enqueue` from your app to schedule work for that document and return immediately.
Show missing and invalid answers in the form. Keep answers, addresses and validation
messages out of logs. Wait for the work to finish before closing the document.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/SubmitAForm")

Returning from `submit` accepts the request. Check the server response separately.
Show delivery failures in your app. For example, the sample prints “Submission failed.”
for a refused redirect.
The policy runs first. If it allows the submission
but the form plugin is missing, the Submit node is `.blocked` with `noSubmitResolver`.
If the form supplies the values but there's no handler or stream listener, the node is
`.blocked` with `noSubmitSink`.
`url`, `method` (`post` or `get`) and `format` are what the PDF asks for. Your
request needn't follow them, and turning the entries into that format is part of it.

When you install a handler and listen to ``FormCapability/submissions``, both receive the
same submission. Send it from only one of them.

See <doc:FormsAndSignatures> for why a submission arrives outside `form.events`, how a
checkbox can submit its stored state instead of its export value and how `validateValues()`
checks the current form separately from the entries collected for the submission.

The `doc.forms.submit` permission doesn't keep your handler from being called. To turn submissions off, set
`submitForm` to `.block` in the policy or leave both the handler and the stream unused.

### Print

An allowed Print action calls your handler's `print` between the document's before-print
and after-print actions. Only a script supplies a context. An `origin` and `phase` of
`.user` indicate a user request. Without a context, the policy allowed a Print action.

Hand the request to the main actor and return immediately. Don't wait for a save or
start another print action inside the handler. Work in a task may finish after the
after-print actions.

For your toolbar or a replacement you register for `document:print` (<doc:Commands>), prepare
the PDF before ``ActionsCapability/runDocumentVerb(_:operation:)`` and present the dialog inside
its operation. See <doc:OpeningAndSaving> for permissions and what the prepared copy leaves out.

### Run, preview or replace an action

``ActionsCapability/actionTree(for:)`` reads the actions behind a link, a field, a page, a bookmark or
the document without running them, and ``ActionsCapability/execute(_:context:)`` runs a tree and
returns each step's outcome. ``ActionsCapability/executeNamed(_:context:)`` runs one by name: `NextPage`, `PrevPage`, `FirstPage`,
`LastPage` or `Print`. With the stage, any other name does nothing and gives an `executorInert` diagnostic. It counts as a click unless you
pass a context. ``ActionsCapability/canExecute(_:context:)`` and ``ActionsCapability/canExecuteNamed(_:context:)`` ask the policy
first, to disable a button of yours. For a complete tree, `canExecute` checks
only the first step. A later one can be blocked, and a permitted action can still fail a
permission check. The named check can accept an unknown name such as `"GoBack"`.

The stage supplies the executors for `goto` destinations and `named` page commands.
If you draw your own pages without a stage, register both kinds yourself. Otherwise these
actions report `noExecutor` and leave the view where it is.

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/RunAnAction")

The `origin` you pass picks the policy's column. As `.lifecycle`, the opening action here can't print or open an
address. As `.user` it could, so don't pass that for something the user didn't ask for. The policy reads nothing else:
`source` and `event` tell your events, and a script in the run, what started it. An opening page that the
file names without an action has no tree.

Read the result's `status` (`.executed`, `.partial`, `.inert`, `.refused` or `.cancelled`),
nodes and diagnostics. When `tree.isIncomplete()` returns `true`, the run is `.refused`
before the first step. A failed step, including a permission denial, appears in the result.
Earlier changes stay. Cancelling the Swift task doesn't stop the run.

If your handler throws from `openUri` or from `print` for a Print action, the run stops and
`execute` throws. A trigger reports the failure in its diagnostics. A throw from `alert` or
`gotoPage` during a JavaScript action fails that script step.

``ActionsCapability/registerExecutor(for:_:)`` puts your own code behind `goto`, `named`, `reset-form` or
`javascript` actions. It isn't called for the others, nor for the named `Print`. The last one
registered wins, and the policy still applies. Unregistering it doesn't bring a built-in executor
back, so replace `goto` or `reset-form` only for the life of the document.

The viewer calls your executor's `execute` on its kernel thread. Return immediately.
For asynchronous work, call the completion exactly once from any thread when you finish.
The action waits for that answer. Don't wait for another action or save on the same document.

### Events

| ``ActionsEvent`` | Use it for |
|---|---|
| `.executed` | what ran, with each step's status, its action tree and what started it |
| `.diagnosticReported` | why something didn't: `noAdapter`, `noExecutor`, `noSubmitSink`, `blocked` |
| `.scriptFailed`, `.scriptDiagnosticReported` | errors and warnings from a script |
| `.openSequenceCompleted` | the open actions are done |

This logs diagnostic codes. An action stopped by `.block` produces none, so look for `.blocked`
steps in `.executed` as well:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/TryARule", slice: "log")

### Read the submits as a stream

``FormCapability/submissions`` gives the same submits as an `AsyncStream`. Pass a `show` closure
that displays each entry's `name` and `value` in your form:

@Snippet(path: "EmbedPDF/Snippets/LinksAndActions/ReadSubmissions")

With a stream listener alone, the Submit node is `.executed` even if you send nothing.
If you also install a handler, the stream receives the submission first. A handler that
throws makes the node `.failed` even though the listener received the values.

## Scripts

The actions plugin runs a document's JavaScript through the script engine you give it, set on
the ``ActionsConfig`` that the actions plugin installs with. Build that config with
``EmbedPDFBindings/ActionsConfig/forCurrentTimeZone(policy:triggers:openSequence:javascript:)``
to capture the device's current UTC offset for script dates. The default offset is zero (UTC).
You can pass `policy`, `triggers`,
`openSequence` and `javascript` as needed. The offset stays fixed for the viewer's lifetime.

The package ships a script engine on JavaScriptCore. Pass
`ActionsJavaScriptConfig(enabled: true, engine: JavaScriptCoreEngineFactory())` as `javascript`.
Without `javascript` every script is skipped, and one attached to an action gives a `noExecutor` diagnostic.
``ActionsCapability/isScriptingEnabled()`` is `false`. With `enabled: true` and no `engine` it's `true`,
and every script run fails. A field write that needs the script can throw ``PDFError/Code/operationFailed``.

A script can read and change fields and annotations, go to a page, ask to print, show an alert and submit the form. It
can't reach your app's objects, files or the network. ``JavaScriptCoreEngineFactory`` runs it inside your app's
process, on a queue of its own and in a bare `JSContext`, so what it can still do is use up its time budget.

> Important: JavaScriptCore has no public execution time limit, so
> ``JavaScriptCoreEngineFactory`` enforces a script's time budget by abandoning its realm. A
> runaway script keeps one thread busy until the app exits. Memory and stack budgets aren't
> enforced. JavaScript on a real document also needs the form and annotation plugins, whose
> engine paths the script world reads.

While the engine evaluates a script, other calls on the viewer's kernel thread wait across all tabs. The default
time budget is 50 ms, shared by the scripts of one form write. Raising it can delay other
calls. A dispatch runs at most 16 script nodes by default. Set `maxScriptNodesPerDispatch`
to change that limit. By default a script can produce 256 effects
and 1 MiB of output. Exceeding either limit fails the script.

To keep form calculations but not the scripts that opening, turning a page or closing sets off, block the
lifecycle column: `ActionPolicyPatch(javascript: PartialActionPolicyRow(lifecycle: .block))`.

> Warning: The scripts a PDF keeps for the whole document still run then, before the first script of any
> kind does, but only to define their functions: they change no field, show no alert and send no form. No
> policy stops the scripts of a form's fields, which run at each form write and can change other fields. For
> a file you don't trust, leave `javascript` out.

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
later included. You can set it only once a document is open, so the first
document's opening scripts can still read the values in the table: with an `openSequence` of `.headless` always, and with `.auto` when the
stage shows a page before you set it. A member you leave out keeps the value from the
table, so pass an empty string to hide one. `clearIdentity: true` in the patch goes back to
the table.

Scripts are a reason to be careful with files you don't know. <doc:Security> has the settings for those.
