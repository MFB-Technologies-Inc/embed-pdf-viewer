# Handle links and actions

A PDF can point your user at a web address, another file or a program, and it can carry actions
that run when a page opens or a button is pressed. The viewer moves inside the document by itself.
Everything that would leave it comes to your app, which decides: through a
[`ViewerUriOpener`](#open-every-address-in-one-place), or as an outcome you handle. This guide covers both, and ends
with [every network request the packages can make](#know-every-network-request).

## Open links safely

A `LinkActivationUri` holds the address exactly as the PDF spells it. Nothing has checked it. An
`Intent` with an unchecked address can reach any app on the device that registered a scheme, so a
hostile file could aim at one of those, or at your own deep links. Let through only the schemes you
expect:

<!-- sample: SafeLinks.kt#open-link -->
```kotlin
/** Opens a web, mail or phone link in the app that handles it. Returns false when it opened nothing. */
fun openLink(context: Context, uri: String): Boolean {
    // The PDF chose this address, so only schemes you expect get through. Schemes ignore case.
    val link = Uri.parse(uri.trim()).normalizeScheme()
    if (link.scheme !in setOf("http", "https", "mailto", "tel")) return false
    return try {
        // The flag lets you pass any Context. Without it, only an Activity can start another.
        context.startActivity(Intent(Intent.ACTION_VIEW, link).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        true
    } catch (_: ActivityNotFoundException) {
        false // No app on this device handles it.
    }
}
```

Call it from `onLinkActivation` in [the reader](compose-reader.md#use-the-ready-made-reader). Without a
reader, call it where you [follow a link](#follow-a-link-from-code). An address with no scheme, such as `example.com`, opens nothing. The
check says nothing about where a web address leads. If your users open files from strangers, show the
address and ask first. This keeps links to your own site in the app and asks about the rest. Set `address` from `onLinkActivation`, and from
[`openUri`](#handle-web-links-alerts-and-print) if you have the actions plugin, so every website gets the same check:

<!-- sample: SafeLinks.kt#ask-first -->
```kotlin
/** Shows [address] before it opens. Links to your own site open a screen of the app. */
@Composable
fun AskBeforeOpening(address: String?, onOwnPage: (Uri) -> Unit, onDone: () -> Unit) {
    val link = address?.let { Uri.parse(it.trim()).normalizeScheme() } ?: return
    // Compare the whole host: `example.com.evil.test` starts with yours.
    if (link.scheme == "https" && link.host.equals("www.example.com", ignoreCase = true)) {
        LaunchedEffect(link) {
            onOwnPage(link)
            onDone()
        }
        return
    }
    val context = LocalContext.current
    AlertDialog(
        onDismissRequest = onDone,
        title = { Text("Open this link?") },
        text = { Text(address) },
        confirmButton = {
            TextButton(onClick = {
                openLink(context, address)
                onDone()
            }) { Text("Open") }
        },
        dismissButton = { TextButton(onClick = onDone) { Text("Cancel") } },
    )
}
```

An address such as `/help` is relative to where the PDF came from, which nothing here knows, so let it open nothing.

### Open every address in one place

Give the viewer a `ViewerUriOpener`, and it hands over each address the user follows, in a link, a bookmark or an action,
once. You need no reader callback and no actions handler for it. [`AppPlatform`](opening-and-saving.md#save-through-your-app)
is one that also saves and picks files:

<!-- sample: Platform.kt#set-platform -->
```kotlin
// Once, before the first open. The viewer keeps it until you set another one or null.
viewer.setPlatform(platform)
```

The `address` is whole, `https://www.example.com` where the PDF says `www.example.com`, and its scheme is `http`, `https`,
`mailto` or `tel`. The viewer passes no other on. It's still the PDF's choice, so ask first if your users open files from strangers.
Calls come one at a time, and the next address waits until yours returns.

With an opener set, a plain link and a bookmark report `LinkActivationOpenedUri` instead of `LinkActivationUri`. Don't open that
one yourself, or it opens twice. An exception you throw is reported by `observeReportedErrors()` as `openUri failed`, without your
message, so log it in the opener.

## Read the links on a page

[`LinkCapability`] needs the `link` plugin, which the reader's `LINKS` feature installs. In a suspend
function, pass an open `document` and a `page` from `viewer.pages(document)`.

[`LinkCapability`]: https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/embedpdf/com.embedpdf/-link-capability/index.html

<!-- sample: LinksAndActions.kt#read-links -->
```kotlin
val links = viewer.link(document)
links.ensureLoaded(page) // links() is empty until the page's links have loaded
for (link in links.links(page)) {
    println("${links.label(link)} at ${link.bounds}")
}
```

`bounds` is in [page space](concepts.md#page-coordinates). `label` gives the address, the name of the
action, "Go to destination", or "Link". It's English whatever the viewer's language. A link without a target isn't in the list, and a tap on it does nothing.
A link to a named place reads as the page and spot that name stands for.
`link(point, page)` finds the link under a point, the smallest one where several overlap, and `link(id, page)` finds one again by its `id`.
`allLinks()` loads every page's links first, which takes a while in a long document, and cancelling it doesn't stop the reading.

`status(page)` is `idle`, `loading`, `ready`, `error` or `forbidden`, and `isLoaded(page)` says whether it's ready. `LinkEventLoaded` comes when a page's
links were read.

With the annotation plugin installed, as the reader's `TOOLS` feature does, `ensureLoaded` and
`allLinks()` don't wait: the annotations hold the links, and they load after the open. Call
`viewer.annotations(document).refresh()` first. `status` always says `ready` then, and `LinkEventLoaded` never comes.

This list beside the reader goes page by page, so leaving the screen stops it:

<!-- sample: LinksAndActions.kt#link-list -->
```kotlin
@Composable
fun LinkList(session: PdfReaderModel.Session, modifier: Modifier = Modifier) {
    val scope = rememberCoroutineScope()
    val rows by produceState(emptyList<Pair<LinkItem, String>>(), session) {
        value = emptyList() // another document's links don't go away by themselves
        try {
            val links = session.viewer.link(session.document)
            // With the reader's TOOLS on, the annotations hold the links.
            if (session.overlay != null) session.viewer.annotations(session.document).refresh()
            for (page in session.pages) {
                links.ensureLoaded(page.page)
                value += links.links(page.page).map { it to links.label(it) }
            }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
        }
    }
    LazyColumn(modifier) {
        items(rows) { (link, label) ->
            TextButton(onClick = {
                scope.launch {
                    try {
                        // The reader's onLinkActivation gets the outcome, as it does for a tap.
                        session.viewer.link(session.document).activate(link)
                    } catch (e: PdfException) {
                        Log.w("Reader", e.detail)
                    }
                }
            }) { Text(label) }
        }
    }
}
```

## Follow a link from code

`activate` does what a tap does and returns the outcome. It takes a link, a target, or a point and its page, and answers `null` when there's no link at
the point.

> Important: While a `PdfReader` or `StageReader` with the link plugin shows the document, its
> `onLinkActivation` gets the same outcome. Open the address there, and ignore what `activate` returns, or
> it opens twice.

Without a reader, handle each outcome:

<!-- sample: LinksAndActions.kt#follow-link -->
```kotlin
when (val outcome = viewer.link(document).activate(link)) {
    is LinkActivationRevealed -> {} // the stage has already scrolled there
    is LinkActivationUri -> openLink(context, outcome.uri)
    is LinkActivationOpenedUri -> {} // your ViewerUriOpener has it: don't open it again
    is LinkActivationNamed -> println("the link asks for ${outcome.name}")
    is LinkActivationDestination -> println("show ${outcome.destinationJson} yourself")
    is LinkActivationReported -> println("not followed: ${outcome.targetJson}")
    is LinkActivationDispatched -> {} // the actions plugin has it
    is LinkActivationNone -> {}
}
```

| Outcome | What happened | What's left for you |
|---|---|---|
| `LinkActivationRevealed` | the pages scrolled to the target | nothing |
| `LinkActivationDestination` | the target is in this document, but no `stage` plugin can show it | go to `destinationJson` in your own view |
| `LinkActivationUri` | nothing | [check the address](#open-links-safely) and open it |
| `LinkActivationOpenedUri` | your [`ViewerUriOpener`](#open-every-address-in-one-place) got the address | nothing |
| `LinkActivationNamed` | nothing | carry out `name`, such as `NextPage` or `Print`, if you want to |
| `LinkActivationReported` | nothing | tell the user, or ignore it |
| `LinkActivationDispatched` | the link's action went to the actions plugin | nothing here: see [below](#decide-what-a-pdf-may-do) |
| `LinkActivationNone` | nothing: no call returns it today | nothing |

`resolve(target)` says where a target leads without going there. It doesn't look at the link's
action or at whether a stage can show the place, so it never answers dispatched or revealed. To hear
every activation, whoever started it, collect `observeEvents()` for `LinkEventActivated`. It carries the `targetJson` and the `activation`, so you can
count which links people follow:

<!-- sample: LinksAndActions.kt#followed-links -->
```kotlin
viewer.link(document).observeEvents().collect { event ->
    if (event is LinkEventActivated) record(event.event.targetJson)
}
```

The event is also where an address of your own scheme, such as `acme:invoice/42`, can be read: with the actions plugin, no handler gets it. A button or
a bookmark with such an address raises no link event, only a `BLOCKED` diagnostic.

What the link points at decides the outcome. `targetJson` is a `PageLinkTarget`:

| Target | Outcome |
|---|---|
| a place in this document | `LinkActivationRevealed` or `LinkActivationDestination` |
| a page this document doesn't have | `LinkActivationReported` |
| a web address | `LinkActivationUri`, or `LinkActivationOpenedUri` with a [`ViewerUriOpener`](#open-every-address-in-one-place) |
| a named action | `LinkActivationNamed` |
| another PDF, a program to launch, a script, an unknown kind | `LinkActivationReported`, never followed |

A named action can also be a command only some apps know. It's read, and kept in the file.

The table changes when you install the actions plugin. A link that carries an action (`hasAction`)
then runs through it and reports `LinkActivationDispatched`, a web link included. Its address goes to
your [UI handler](#handle-web-links-alerts-and-print), not to `onLinkActivation`. Without a
handler, nothing opens.

### Know when a tap follows a link

A tap follows links under the `POINTER`, `PAN` and `FORM_FILL` tools. Under any other tool it goes to
the tool. `isNavigationEngaged()` says which it is now. A
[tool of your own](commands-and-tools.md#make-a-tool-of-your-own) keeps links live when its `enables`
list has `link-nav`. Under `ToolId.LINK` a tap selects the link, to move it or give it another target.

A link attached to another annotation, such as one made with [`setLink`](annotations.md#attach-a-link), is an
exception: its `LinkItem` has `attached` set. A tap doesn't follow it under `POINTER` or `PAN`, and no event
arrives, although `isNavigationEngaged()` is `true`. Under `FORM_FILL` it does. Otherwise pass the
item to `activate` from a button of your own.

### Make links visible and reachable

The reader draws nothing over a link, and gives TalkBack nothing to land on. Most PDFs show their
links in the text, but a person who can't see the page can't find them. Build buttons from the links
and place them in the page overlay:

<!-- sample: LinksAndActions.kt#link-buttons -->
```kotlin
/** A button TalkBack can reach for each link on a page. Use it in a page overlay. */
@Composable
fun LinkButtons(visiblePage: StageVisiblePage, session: PdfReaderModel.Session) {
    val info = session.pageInfo(visiblePage) ?: return
    val scope = rememberCoroutineScope()
    val links by produceState(emptyList<Pair<LinkItem, String>>(), session, visiblePage.page) {
        value = try {
            // With the reader's TOOLS on, the annotations hold the links, and ensureLoaded doesn't wait for them.
            if (session.overlay != null) {
                val annotations = session.viewer.annotations(session.document)
                if (annotations.status() != ResourceStatus.READY) annotations.refresh()
            }
            val links = session.viewer.link(session.document)
            links.ensureLoaded(visiblePage.page)
            links.links(visiblePage.page).map { it to links.label(it) }
        } catch (e: PdfException) {
            Log.w("Reader", e.detail) // the document closed, say
            emptyList()
        }
    }
    Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
        for ((link, label) in links) {
            val rect = visiblePage.localRect(link.bounds, info)
            // Semantics only: a touch still goes to the reader under it.
            Box(
                Modifier
                    .absoluteOffset(rect.left.dp, rect.top.dp)
                    .size(rect.width().dp, rect.height().dp)
                    .semantics {
                        role = Role.Button
                        contentDescription = label
                        onClick {
                            scope.launch {
                                try {
                                    // The reader's onLinkActivation gets the outcome, as it does for a tap.
                                    session.viewer.link(session.document).activate(link)
                                } catch (e: PdfException) {
                                    Log.w("Reader", e.detail)
                                }
                            }
                            true
                        }
                    },
            )
        }
    }
}
```

Give the box a border or a background to highlight links as well.

## Decide what a PDF may do

Without the actions plugin, a document's actions don't run, apart from the links above. Install it
with `actions(ActionsConfig())` for form buttons, page actions and
[scripts](plugins.md#enable-pdf-javascript). Its policy then decides for each kind of action, by what
set it off: the user, a pointer passing over something, or the document itself, as when it opens or
closes.

| Action | User | Hover | Document |
|---|---|---|---|
| go to a place in this document (`goto`) | `ALLOW` | `ALLOW` | `ALLOW` |
| next, previous, first or last page (`named`) | `ALLOW` | `ALLOW` | `ALLOW` |
| show or hide fields (`hide`), reset a form (`resetForm`) | `ALLOW` | `ALLOW` | `ALLOW` |
| run a script (`javascript`), once you've [turned scripts on](plugins.md#enable-pdf-javascript) | `ALLOW` | `ALLOW` | `ALLOW` |
| open a web address (`uri`) | `ALLOW` | `REPORT` | `REPORT` |
| print (`print`), send a form (`submitForm`) | `ALLOW` | `BLOCK` | `BLOCK` |
| show a script's message (`alert`) | `ALLOW` | `ALLOW` | `REPORT` |

`ALLOW` runs it, and `ADAPTER` hands it to your app alone. Addresses, prints and forms leave the viewer, so `ALLOW` gives those to your app too. `REPORT` stops it with an
[event](#watch-what-actions-do), and `BLOCK` stops it silently. Launching a program, opening another
PDF, playing sound or video and importing form data never run, whatever the policy says.

Change the rows you need. This config can't send a form, never runs what the document wants on
opening, and ignores page actions:

<!-- sample: LinksAndActions.kt#action-policy -->
```kotlin
val config = ViewerConfigBuilder()
    .stage(StageConfig())
    .actions(
        ActionsConfig(
            // Rows and columns you leave out keep their defaults.
            policy = ActionPolicyPatch(submitForm = PartialActionPolicyRow(user = ActionPolicyDecision.BLOCK)),
            openSequence = OpenSequence.OFF,
            triggers = TriggerGates(document = true, page = false, annotation = true),
        ),
    )
    .build()
```

You can change it later, for every open document from its next action on:

<!-- sample: LinksAndActions.kt#update-policy -->
```kotlin
viewer.actions(document).updatePolicy(
    ActionPolicyPatch(uri = PartialActionPolicyRow(user = ActionPolicyDecision.BLOCK)),
)
```

There's no `ASK`. Leave the row as it is and ask in your handler, which can do nothing.

The `alert` row decides for a [`ViewerAlertPresenter`](opening-and-saving.md#save-through-your-app). With the default, it gets no message
from the document's own opening. A UI handler with an `alert` gets every message, whatever the row says, also from a script that runs as the document opens or a
pointer moves. So drop the ones nobody asked for by their `origin`, and by a `phase` of `BOOT`, as in the
[sample below](#handle-web-links-alerts-and-print). A field's own script that runs because someone entered a value counts as `USER`.
With `setUiHandler(handler, ActionUiSupport(alert = false))` the handler gets none, and the messages go to an earlier handler or to the
presenter. To drop them all, also set the `alert` row to `BLOCK`.

What decides about the other things a script asks for:

| A script asks to | What decides |
|---|---|
| Send the form | The `submitForm` row |
| Print | Your handler, by the request's `origin` and `phase`. The `print` row doesn't stop it |
| Go to a page | `gotoPage` in your handler, which gets every request. Without one the `goto` row decides, and the stage goes there |
| Show a message | `alert` in your handler, which gets every one. Without one the `alert` row decides |
| Hide or reset fields | The `javascript` row that let the script run, not `hide` or `resetForm` |

To keep scripts for clicks but not run the document's own as it opens, block their `lifecycle` column:

<!-- sample: LinksAndActions.kt#block-opening-scripts -->
```kotlin
viewer.actions(document).updatePolicy(
    ActionPolicyPatch(javascript = PartialActionPolicyRow(lifecycle = ActionPolicyDecision.BLOCK)),
)
```

Pass the same patch as `policy` in `ActionsConfig` to have it in place from the first document. The document-level scripts still
run before the first later script, so the functions they define are there.

The rows don't cover the scripts of form fields, which check, format and calculate values. With
JavaScript on, those run even when `javascript` is `BLOCK`. A form one of them sends does follow the `submitForm` row. To stop them
when a value is written, set `validation` to `FormValidation.NONE` in the
[form settings](forms-and-signatures.md#change-how-fields-look-and-what-can-be-filled-in). Totals then aren't
calculated and dates aren't checked, and `validateValues()` still runs the scripts. To stop field scripts
altogether, leave JavaScript off.

To see what a rule does, change it and run one action with two origins:

<!-- sample: LinksAndActions.kt#try-a-rule -->
```kotlin
val actions = viewer.actions(document)
actions.updatePolicy(ActionPolicyPatch(uri = PartialActionPolicyRow(user = ActionPolicyDecision.BLOCK)))
val link = PdfActionTree.decode(
    """{"root":{"type":"uri","subtype":"URI","uri":"https://example.com","isMap":false,"next":[]},"incomplete":false,"warnings":[]}""",
)
for (origin in listOf(ActionOrigin.USER, ActionOrigin.LIFECYCLE)) {
    val result = actions.execute(link, ActionContext(origin, ActionSourceApi, ActionTriggerEventActivate))
    println("$origin: ${result.status}, ${result.diagnostics.map { it.message }}")
}
```

Both runs are blocked, the click without a word and the document's own with a diagnostic.

### Handle web links, alerts and print

The plugin opens no browser and shows no dialog. To open addresses and show messages, a
[`ViewerPlatform`](opening-and-saving.md#save-through-your-app) for the whole viewer is enough. A UI handler is for one document. It goes
first, prints, and says who asked. What the document asks for reaches your app like this:

| The document wants to | What the viewer does by itself | Do it your way | Turn it off |
|---|---|---|---|
| Open a website | Gives it to your `ViewerUriOpener`, or does nothing | `openUri`, or `onLinkActivation` for a plain link | `BLOCK` in the `uri` row, and no opener |
| Show a script's alert | Gives it to your `ViewerAlertPresenter`, or does nothing | `alert` | `BLOCK` in the `alert` row and a handler without `alert`, or no JavaScript |
| Print | Nothing | `print` | A scope without `doc.print`, or a `print` that does nothing. `BLOCK` in the `print` row stops only the document's Print actions, not a script |
| Send a form | Collects the values | An [`ActionSubmitHandler`](#take-a-form-submission) | No handler, or `BLOCK` in the `submitForm` row |
| Act as it opens | Runs it | [`openSequence`](#know-when-actions-run-by-themselves) and the `lifecycle` column | `OpenSequence.OFF` |

Give each document a handler:

<!-- sample: LinksAndActions.kt#ui-handler -->
```kotlin
class AppActionHandler(
    private val context: Context,
    private val showMessage: (String) -> Unit,
    private val printDocument: () -> Unit,
    private val showPage: (Int) -> Unit,
) : ActionUiHandler {
    // The viewer calls these on its own thread: hand the work to the main one and return.
    private val main = Handler(Looper.getMainLooper())

    override fun openUri(uri: String, options: ActionUriOptions) {
        main.post { openLink(context, uri) }
    }

    override fun alert(message: String, options: ActionAlertOptions) {
        // A script can also call this as the document opens, or as a pointer passes over a field.
        // The document's own scripts can run at a click, and then only the phase tells.
        if (options.origin == ActionOrigin.USER && options.phase == ScriptPhase.USER) main.post { showMessage(message) }
    }

    override fun print(context: ActionUiContext?) {
        // No context: a Print action that the `print` row let through. Otherwise a script asks, whatever the row says.
        val byUser = context == null || (context.origin == ActionOrigin.USER && context.phase == ScriptPhase.USER)
        if (byUser) main.post { printDocument() }
    }

    // Zero-based, and whatever number the script gave: check it against the page count.
    override fun gotoPage(page: Double, context: ActionUiContext) {
        main.post { showPage(page.toInt()) }
    }
}
```

<!-- sample: LinksAndActions.kt#install-ui-handler -->
```kotlin
// One document's handler. Do this after each open; unregister() takes it out again.
val registration = viewer.actions(document).setUiHandler(handler)
```

An address that reaches `openUri` has already passed the plugin's own check: `http`, `https`,
`mailto` and `tel` go through, and anything else is stopped. `www.example.com` and `//example.com` arrive with `https:` in
front. Any other address without a scheme, such as `example.com`, is refused. It's still the PDF's choice. A handler that throws
fails the action. A bookmark's address and a button's come here like a link's. The options hold the `origin`, and `isMap` for a link that wants the point that was
tapped. They don't name the document, so keep it in the handler you make for each one.

Handlers stack. A second `setUiHandler` goes first and leaves the one before in place, and what the second doesn't support goes on
to it. To replace a handler, call `unregister()` on its registration. `setUiHandler(null)` takes all of them out and turns off what the
viewer does by itself for this document until you unregister that. A `ViewerPlatform` still runs.

An alert's text comes from the PDF, and so does the `title` in its options. Show them as plain text, and say in the dialog that the document sent them. The
options also have an `icon` number, the `phase` and the `origin`. The script runs on, so a second alert can come while the first is open: queue them.
Other text from the file is plain text too, such as titles and comments. Escape it before you put it in a `WebView`.

`print` is called for a print action and for every script's `print()`, and only when the document
[allows printing](permissions.md). For a print action the `context` is `null`, and the `print` row has already let it through, so print. For a
script, look at the `context`: a person asked only when `origin` and `phase` are both `USER`. There's no printing in the packages, so give the saved bytes to a
[print adapter of your own](opening-and-saving.md#share-or-print-a-copy), which may print without the annotations. When your own button prints, save first, then hand the bytes to Android's
print service inside `runDocumentVerb(DocumentVerb.PRINT) { … }`. The document's before-print and
after-print actions run around the block. What the before-print action changes isn't in the bytes you
saved. Saving needs no such call: `viewer.save` runs its own actions itself.

For a print action, the document's print actions already run around your handler's `print`. Don't use
`runDocumentVerb` there, or they run twice.

> Important: Inside the block, don't save (`save`, `saveLayer`), run an action (`dispatch`, `execute`,
> `executeNamed`, or the form capability's `activate`), or call `prepareClose` or `runDocumentVerb` again. They wait for the block to end and
> the block waits for them, so neither finishes, and later saves and actions wait too.

### Take a form submission

A submit button collects the fields and stops there. Nothing is sent unless you install a handler and
make the request yourself. It needs the form plugin. The handler belongs to one document, so set it after each `open`.

<!-- sample: LinksAndActions.kt#submit-handler -->
```kotlin
class AppSubmitHandler(
    private val allowedHost: String,
    private val send: (Uri, List<FormSubmissionEntry>) -> Unit,
) : ActionSubmitHandler {
    override fun submit(request: ActionSubmitRequest) {
        // The PDF chose this address too, and no scheme check has run on it.
        val address = Uri.parse(request.url.orEmpty())
        require(address.scheme == "https" && address.host == allowedHost) { "won't send a form to $address" }
        // Returning accepts the submission. Queue the request: this is the viewer's thread.
        send(address, request.entries)
    }
}
```

<!-- sample: LinksAndActions.kt#install-submit-handler -->
```kotlin
viewer.actions(document).setSubmitHandler(handler)
```

Nothing checks the required fields before a submission. Before you send, call `validate()` on the document's `FormCapability`, or
`validateValues()` to run the fields' own rules too, and tell the user what's missing. Both suspend, so call them in the
coroutine that makes the request and not in `submit`.

Each `FormSubmissionEntry` has the field's full `name` and its `value` as it was when submitted: a `FormSubmissionValueText`, a
`FormSubmissionValueValues` for a list with several choices, or `FormSubmissionValueNameOnly`.

`method`, `format` and `charSet` say how the PDF wants the data sent. Without a handler the action
is blocked and reports `NO_SUBMIT_SINK`, unless something collects `observeSubmits()` of the document's `FormCapability`. That flow
only tells you what was submitted. Its `url` is as unchecked as the one above.

## Run an action from code

`actionTree` reads the actions of a document, page, annotation, field or bookmark without running
them, so you can look before you run anything. `canExecute` asks the policy about the first action.

<!-- sample: LinksAndActions.kt#run-action -->
```kotlin
val actions = viewer.actions(document)
val event = DocumentTriggerEvent.OPEN
val tree = actions.actionTree(ActionTreeSourceDocument(event)) ?: return // it has none
println("starts with ${tree.rootType()}: ${tree.json()}")

val context = ActionContext(ActionOrigin.LIFECYCLE, ActionSourceDocument, ActionTriggerEventDocument(event))
if (actions.canExecute(tree, context)) {
    val result = actions.execute(tree, context)
    println("${result.status}: ${result.nodes.map { it.nodeType to it.status }}")
}
```

The origin you pass picks the policy's column. `LIFECYCLE` is the document's own, so this opening action
can't print or open a web address. With `USER` it could. Use this with `OpenSequence.OFF`, or the action
runs again in the viewer's own opening sequence.

`executeNamed("NextPage")` runs a named action without a tree. It takes `NextPage`, `PrevPage`, `FirstPage`, `LastPage` and `Print`, and counts as a click
unless you pass a context. Any other name does nothing. `canExecuteNamed` asks the policy, for a button that's off when the rules forbid it. It doesn't
know the names, so it's `true` for one that does nothing. The button takes the document's `ActionsCapability`, so that closing the document doesn't make `follow` throw:

<!-- sample: LinksAndActions.kt#named-button -->
```kotlin
/** Get [actions] once, with `viewer.actions(document)`, and keep it. */
@Composable
fun NamedActionButton(viewer: PdfViewer, actions: ActionsCapability, name: String, label: String) {
    val scope = rememberCoroutineScope()
    val canRun by remember(actions, name) {
        viewer.follow { actions.canExecuteNamed(name) }
    }.collectAsState(false)
    TextButton(
        enabled = canRun,
        onClick = {
            scope.launch {
                try {
                    actions.executeNamed(name)
                } catch (e: PdfException) {
                    Log.w("Reader", e.detail) // the document closed, say
                }
            }
        },
    ) { Text(label) }
}
```

The result's status is `EXECUTED`,
`PARTIAL`, `INERT`, `REFUSED` or `CANCELLED`, and `nodes` has one entry for each action in the chain. A
chain that couldn't be read whole is refused. Nothing is rolled back when a later action fails. A step the user has no permission for fails,
and an event says so. A run can't be stopped: cancelling your coroutine leaves the steps going.

### Replace how an action runs

Register an executor for `goto`, `named`, `reset-form` or `javascript` to run that kind yourself. The
stage plugin registers its own for the first two, so this fits a viewer that shows pages its own way:

<!-- sample: LinksAndActions.kt#executor -->
```kotlin
val registration = viewer.actions(document).registerExecutor(
    "goto",
    object : ActionExecutor {
        override fun execute(node: PdfActionNode, context: ActionContext, completion: ActionExecutorCompletion) {
            // The viewer's thread again. Answer through `completion`, now or later.
            try {
                show(node.json())
                completion.executed()
            } catch (e: Exception) {
                completion.failed(e.message ?: e.toString()) // an exception that gets out stops the viewer
            }
        }
    },
)
```

Catch everything in `execute`: an exception that leaves it
[stops the viewer](concepts.md#errors).

The policy is asked first. The latest executor for a kind wins, with a `DUPLICATE_EXECUTOR` event.
Web addresses, printing and submissions never reach one: they go to the handlers above. Nor does
hiding, which the form and annotation plugins carry out.

### Know when actions run by themselves

`triggers` in `ActionsConfig` turns off a family of them, and `openSequence` the opening actions. A click
always runs its action.

| Trigger | Runs when | Turn it off with |
|---|---|---|
| opening | the document opens | `openSequence = OpenSequence.OFF`, or `TriggerGates(document = false, …)` |
| document | it closes, saves or prints | `TriggerGates(document = false, …)` |
| page | a page opens, closes, appears or disappears | `TriggerGates(page = false, …)` |
| annotation | a pointer enters, leaves or presses it, or focus moves | `TriggerGates(annotation = false, …)` |

`openSequence` sets when a document's opening actions run. `AUTO`, the default, runs them when the stage first shows
a page, which is usually as soon as the document is on screen. A UI handler, or an action the user sets off, such as a press on a
button, starts them too if it comes first. Scrolling and zooming don't count. If they're still waiting when you save, print through `runDocumentVerb` or call
`prepareClose()`, they run before that, unless the document triggers are off. A plain `close` drops them. `HEADLESS` runs them at once, and `OFF` never does. Page
actions wait for the opening ones.

The document goes to its opening page first, unless you or the user already chose one, and then runs its other opening actions, once. What a rule stopped then doesn't run after you loosen the rule: open the
document again. An `openSequence` changed with `updateSettings` reaches the documents whose opening actions haven't run yet, and one opened under
`OFF` counts as run. An opening script that fills a field is an edit, so a document can have unsaved changes before the user did anything.

A PDF that prints itself, such as a shipping label, needs two things in place before the stage shows its first page: this rule in the
config, and a handler that prints. The opening runs once, and a print that finds no handler is dropped.

<!-- sample: LinksAndActions.kt#self-print -->
```kotlin
val config = ActionsConfig(
    policy = ActionPolicyPatch(print = PartialActionPolicyRow(lifecycle = ActionPolicyDecision.ADAPTER)),
)
```

The handler of the [sample above](#handle-web-links-alerts-and-print) drops a print that a script asks for as the document opens. This
one prints it too:

<!-- sample: LinksAndActions.kt#self-print-handler -->
```kotlin
/** Prints what the document asks for, also as it opens. Only for files of your own. */
class SelfPrintHandler(private val printDocument: () -> Unit) : ActionUiHandler {
    private val main = Handler(Looper.getMainLooper())

    override fun print(context: ActionUiContext?) {
        val byUser = context == null || (context.origin == ActionOrigin.USER && context.phase == ScriptPhase.USER)
        val byDocument = context?.origin == ActionOrigin.LIFECYCLE // a script that runs as it opens, say
        if (byUser || byDocument) main.post { printDocument() }
    }

    override fun openUri(uri: String, options: ActionUriOptions) {}
    override fun alert(message: String, options: ActionAlertOptions) {}
    override fun gotoPage(page: Double, context: ActionUiContext) {}
}
```

<!-- sample: LinksAndActions.kt#install-self-print -->
```kotlin
// Before anything shows the document: the opening runs once, as soon as its first page is on screen.
viewer.actions(document).setUiHandler(
    handler,
    ActionUiSupport(openUri = false, alert = false, gotoPage = false),
)
```

`PdfReader` shows the pages as soon as it can, so hold it back: open the document in your model, wait for `Phase.Ready`, set the handler on
its session's `viewer` and `document`, and only then put `PdfReader` on screen. Every document of that viewer can then print by itself, so use the rule and the handler only for files of your own. If a script does the
printing, turn JavaScript on too.

An opening action often goes to a page. A page that you or the user chose stays all the same, and so does a place you
[put the reader back to](compose-reader.md#return-to-where-the-reader-was): the opening's own page change is then reported as `inert`.
`ActionsEventOpenSequenceCompleted` says when the opening actions have run. Page actions wait for them, except under `OFF`.

Page events come from the stage plugin. Without it, as in an app that draws its own page images, a page's
actions don't run, and nothing says so. Report the events yourself with `dispatch`. This suspend function's
part runs when the user turns from the `previous` page to the `current` one:

<!-- sample: LinksAndActions.kt#page-events -->
```kotlin
val actions = viewer.actions(document)
if (previous != null) { // null for the first page shown
    actions.dispatch(ActionTriggerPage(PageEventKind.CLOSE, previous))
    actions.dispatch(ActionTriggerPage(PageEventKind.INVISIBLE, previous))
}
actions.dispatch(ActionTriggerPage(PageEventKind.VISIBLE, current))
val opened = actions.dispatch(ActionTriggerPage(PageEventKind.OPEN, current))
println("page actions: ${opened.status}") // problems come back here and as events, not thrown
```

`OPEN` and `CLOSE` are for the current page, `VISIBLE` and `INVISIBLE` for every page that comes on screen or
leaves it. Set your UI handler before the first one, so the opening actions run ahead of the page's. With
`OpenSequence.HEADLESS` the viewer sends `OPEN` for the first page itself: leave that one out. Don't report
pages with the stage plugin on, or their actions run twice. The policy and the `page` trigger still
apply, and `canDispatch` says whether the trigger is on.

The viewer doesn't run closing actions by itself. Ask before you close:

<!-- sample: LinksAndActions.kt#prepare-close -->
```kotlin
viewer.actions(document).prepareClose()
viewer.close(document)
```

## Handle a PDF you can't trust

The defaults already refuse the dangerous parts. A file can't start a program or open another file,
and it can't send a form or reach the network. Four things are left for you.

Check every web address before you open it, as [above](#open-links-safely).

Leave scripts off unless your documents need them. They're off by default, and a script engine isn't
in the main package. With them [on](plugins.md#enable-pdf-javascript), a script can change fields and
annotations, go to a page, and ask your app to print, show an alert or send a form. It can't read
files or make a request itself: `app.launchURL`, `doc.getURL` and `doc.mailDoc` are blocked and
reported. A script has 50 ms by default, and all the scripts of one form write share it, but the
memory and stack budgets aren't enforced on Android, only the sandbox's own limits. `OpenSequence.OFF`
stops the document's opening actions. Its document-level scripts still run, before the first script of
any kind does, but only to define their functions: they change no field, show no alert and send no form.

Take SDK updates soon after they come out. The engine reads a hostile file inside your app's own process, so a flaw in it is
a flaw in your app.

A script can also read who the user is. It gets the id and the display name from the viewer's
`identity`, the id twice when there's no name, or empty text without an identity. The organization and
email are empty unless you set them here. Replace the name and id if a document shouldn't know them. You can do that only once the
document is open, and a script that runs as it opens may have read them by then. So for documents you don't trust, also set
`openSequence = OpenSequence.OFF`, or give the viewer an `identity` that says nothing:

<!-- sample: LinksAndActions.kt#script-identity -->
```kotlin
viewer.actions(document).updateSettings(
    ActionsSettingsPatch(
        javascript = ActionsJavaScriptSettingsPatch(
            // Empty text gives a script nothing. A field left out keeps what you set before,
            // or else what the document's user says.
            identity = ActionsScriptIdentity(name = "Reader", loginName = "", corporation = "", email = ""),
        ),
    ),
)
```

`allows(DocumentPermission(...))` and the policy are separate checks, and an action needs both. A
form field's scripts are held to the permissions only. Printing needs the document's print
permission, and an action that changes a field needs the right to fill it. `canExecute` and
`canDispatch` answer for the policy and the triggers, not for what the action would go on to change.
The `doc.forms.script` permission is about writing scripts into a form, not running them, and
`doc.forms.submit` doesn't guard your submit handler: use the `submitForm` row.

## Watch what actions do

<!-- sample: LinksAndActions.kt#action-events -->
```kotlin
val actions = viewer.actions(document)
launch {
    actions.observeEvents().collect { event ->
        when (event) {
            is ActionsEventExecuted -> println("ran: ${event.event.result.status}")
            is ActionsEventDiagnosticReported -> println("${event.event.code}: ${event.event.action}")
            is ActionsEventScriptFailed -> println("script failed: ${event.event.error}")
            else -> {}
        }
    }
}
```

| Event | Tells you |
|---|---|
| `ActionsEventExecuted` | an action finished, with its `tree`, its `result` and the `source` that started it. A step stopped by `BLOCK` shows only here |
| `ActionsEventDiagnosticReported` | something didn't run: `BLOCKED`, `NO_ADAPTER` (no UI handler), `NO_EXECUTOR`, `NO_SUBMIT_SINK`, `NO_COMMIT_SINK`, `INCOMPLETE_TREE`, `TRIGGER_DISABLED` and others |
| `ActionsEventScriptDiagnosticReported` | a script used something that's blocked or missing |
| `ActionsEventScriptFailed` | a script threw, ran out of budget or gave a bad answer |
| `ActionsEventOpenSequenceCompleted` | the opening actions have run, once per document |

## Know every network request

The packages declare no network permission, contain two HTTP clients, and use each only as below. Your
app adds [`INTERNET`](getting-started.md#package-your-app) if it needs any of this.

| Request | When | Goes to |
|---|---|---|
| Download a document (`GET`) | you call `open(url)`, or retry it | the URL you pass, and wherever it redirects. Replace the client with [a fetcher of your own](opening-and-saving.md#fetch-documents-yourself) |
| Timestamp (`POST`) | a signing or a document timestamp, with `timestampAuthority` set | the authority's address, from your `SignatureConfig` or from the `timestampAuthority` of one signing |
| Revocation answers to store in the file (`POST`) | after a signing and in `addValidationInfo`, with `revocation` set | your route |
| Revocation answers for a check (`POST`) | signatures are checked, also when a signed document opens, with `validationRevocation` set | your route |

The three signature requests are off by default, and fail unless you also call
[`setSignatureTransport`](forms-and-signatures.md#configure-signature-http-requests). Certificates
carry addresses of their own for revocation answers. The packages never contact those. They send them
to your route, as data. Your server decides which to fetch, and it should have a list: the addresses
come from whoever made the certificate.

These make no request at all:

- Trust lists. You supply every certificate, from assets, a key store or
  [your own server](forms-and-signatures.md#trust-from-your-own-server).
- Fonts. There's no font download and no setting for one.
- Stamps. No standard stamps come with the package, so the stamp library starts empty. You import a
  PDF of your own, and `FileStampLibraryStore` keeps it in the directory you name.
- Sync and form submissions. Your transport or your handler sends those.
- Scripts and usage reports. Scripts are blocked, and there are no usage reports.

At build time, Gradle fetches the packages from the repository you chose in
[Choose your dependency](getting-started.md#choose-your-dependency). The native engine is inside them,
so nothing more is downloaded at run time.

To check this yourself, run your app through a debugging proxy and open, sign and close a document.
Android apps don't trust the proxy's certificate by default, so give your debug build a network
security configuration whose `<debug-overrides>` trusts `user` certificates. The
strongest check is to leave out `INTERNET`: every request then fails, and everything else still works.
