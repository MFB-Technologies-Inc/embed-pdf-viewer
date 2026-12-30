# Links and actions

A PDF can carry instructions: a link to a web page, a button that submits a form, a script that
runs when the document opens. The `Link` plugin follows links. The `Actions` plugin decides which
of the other instructions run, and hands the ones that leave the viewer to your app.

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#options)]

`Link` needs `Interaction`. `Actions` needs no other plugin, but submitting or resetting a form and
showing or hiding fields need `Form`, going to a place in the document needs `Stage`, and showing or
hiding annotations, or a script that changes them, needs `Annotation`. The rest of the examples take
`links` from <xref:EmbedPDF.PdfViewer.GetLinkAsync*> and `actions` from
<xref:EmbedPDF.PdfViewer.GetActionsAsync*>, both for one open document.

## Open web links safely

> [!IMPORTANT]
> An address in a PDF is untrusted input. Whoever made the file chose it. Open `http`, `https`,
> `mailto` and `tel` addresses only, and show the address to the person before you open it. Passing
> it straight to `Process.Start` with `UseShellExecute` lets a document start a program or open a
> file.

Send every address that comes out of a document through one function. Here `confirm` shows the
address in your own dialog and answers whether to go on:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#web-links)]

The text of a link can say one site and its address another, so show the address and not the
text. `Uri.IdnHost` is the host in the ASCII form that gives away look-alike letters. On MAUI, swap
`Process.Start` for the platform's launcher.

The viewer checks only one of the two ways an address reaches you. <xref:EmbedPDF.IActionUiHandler>
gets addresses that passed the viewer's list of the same four schemes. One that starts with `www.` or `//`
arrives there as `https://...`, and any other address without a scheme, such as `/help`, is refused.
<xref:EmbedPDF.LinkActivation.Uri> is the document's own text, unchecked. The function above treats
both alike, and refuses an address with no scheme.

You can also set one place for every document's addresses, with or without `Actions`: an
<xref:EmbedPDF.IViewerUriOpener> on [your viewer
platform](opening-and-saving.md#save-through-your-own-dialog). It gets the same checked addresses. A UI
handler goes first for the documents that have one, so nothing opens twice.

An address of your own site can stay in your app, as a view of yours. `showInApp` gets the path of one,
and the rest go to the browser as before:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#app-links)]

The document chose that path, and nobody was asked. Let it only show something, never change or send
anything, and accept only the paths you know.

The viewer never passes an address with a scheme of your own, such as `acme:invoice/42`, to `OpenUri`. For
a link, read it from the `TargetJson` of <xref:EmbedPDF.LinkEvent.Activated>, as
`{"kind":"uri","uri":"acme:invoice/42"}`. A button or a bookmark with one raises only a
[diagnostic](#watch-what-runs).

## Read and follow links

A page's links load on demand. Here `page` is a <xref:EmbedPDF.PageRef>:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#list)]

`GetLabelAsync` gives a short name for a tooltip or a screen reader. `GetAllLinksAsync` reads the
whole document, `GetLinkAtAsync` finds the link under a point, the smallest where several overlap, and
`ResolveAsync` says where a target leads without going there.

A <xref:EmbedPDF.LinkItem> has its `Bounds` in page space, its target as `TargetJson`, and an `Id` with
which `GetLinkAsync` finds it again on its `Page`. A link has no look of its own on the page, so an
underline or a border is yours to draw at its `Bounds`. The hub's cursor doesn't change over one either:
ask `GetLinkAtAsync` as the pointer moves, and show a hand when there's a link and
`IsNavigationEngagedAsync` is `true`.

`GetStatusAsync` answers `idle`, `loading`, `ready`, `error` or `forbidden` for a page, so you can tell
an empty list from one that isn't there yet. <xref:EmbedPDF.LinkEvent.Loaded> comes when a page's links
are read, also again after an edit.

Nothing makes a link reachable without a pointer. For the keyboard and a screen reader, put a
focusable element of your own over each link's `Bounds`, named with its label, and call
`ActivateAsync(link)` when it's pressed.

> [!IMPORTANT]
> With the `Annotation` plugin installed, links come from its list, and `EnsureLoadedAsync` doesn't
> wait for that. Await <xref:EmbedPDF.AnnotationCapability.WhenSyncedAsync*> once after the open.
> Until then every call here can find no links, and a tap on one does nothing. `GetStatusAsync` always
> says `ready` then, and `Loaded` never comes.

This lists the document's links beside the pages. `addRow` is your own, and gets the text of a row and
what a click on it does:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#link-list)]

Without the `Actions` plugin, a web address comes back as <xref:EmbedPDF.LinkActivation.Uri> and nothing
opens: pass it to `WebLinks.OpenAsync`. With an `IViewerUriOpener` set, it comes back as
<xref:EmbedPDF.LinkActivation.OpenedUri> instead. Your opener has the address then, so don't open it again.

`GetAllLinksAsync` does the same in one call. A canceled token ends only your wait for it: the reads of
all pages have started by then and go on. `ActivateAsync` also takes a target by itself, as its JSON or an
<xref:EmbedPDF.AnnotationLinkTarget>, for a place no link on a page points at.

When you draw the pages yourself, follow the link under a tap. `point` is in page points:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#follow)]

The answer is `null` when no link is there. Otherwise it says what happened:

| <xref:EmbedPDF.LinkActivation> | What happened | What your app does |
|---|---|---|
| `Revealed` | The stage moved to the destination | Nothing |
| `Destination` | The link leads inside the document, and neither `Stage` nor `Actions` took it | Show that page |
| `Uri` | The link has a web address, and nobody opened it | Check it, show it, open it |
| `OpenedUri` | The address went to your viewer platform | Nothing, or it opens twice. If your opener fails, <xref:EmbedPDF.PdfViewer.ObserveReportedErrors*> says so |
| `Named` | The link asks for a command, such as `NextPage` or `Print` | Run your own, or ignore it |
| `Reported` | The link points at something the viewer never follows | Nothing, or tell the person |
| `Dispatched` | The link went to the `Actions` plugin, which ran or refused it | Nothing: an address goes to its UI handler, or to your viewer platform |
| `None` | Nothing to follow | Nothing |

The viewer never follows a link to another file (`goto-remote`), a link that launches a program
(`launch`), or a script on a link when `Actions` isn't installed. They arrive as `Reported`, with
the target as JSON. Don't follow them either. The other values of its `kind` are `goto`, `uri`, `named`,
`javascript` and `unsupported`. You can [create](annotations.md#links) the first three of those.

With `Actions` installed, almost every link comes back as `Dispatched`, since a link usually holds
its target as an action. What became of it is in the [events](#watch-what-runs).

> [!IMPORTANT]
> With `Actions` but no `Stage`, a link to a place in the document does nothing and reports
> `NoExecutor` when the link holds an action. If you draw the pages yourself, register an
> [executor](#run-or-replace-an-action) for `goto`. Its node's JSON has the `destination`. A link
> that holds a plain destination comes back as `Destination` instead, so handle that too.

If you send [pointer events](viewing.md#pointer-touch-and-wheel) to the viewer, taps can follow
links by themselves. Register the tap handler once for each document, and read what happened from
the events:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#taps)]

The same events can feed a usage log. An address can hold a name or a token, so this keeps only the
host:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#link-log)]

`StageReaderModel` registers it for you when you give it a <xref:EmbedPDF.LinkCapability>. Taps
follow links while the active tool leaves them live, which the pointer and pan tools do. Under both,
a tap skips a link attached to another annotation, such as a highlight.
<xref:EmbedPDF.LinkCapability.IsNavigationEngagedAsync*> tells you whether the current one does. To
add a link to a page, or to follow one attached to another annotation, see
[Annotations](annotations.md#follow-a-link).

## What a PDF may do by default

The policy has one row per kind of action and one column for what started it: the person clicked,
the pointer moved over something, or the document did it by itself as it opened, closed or turned
a page.

| Action | Clicked (`User`) | `Hover` | By itself (`Lifecycle`) |
|---|---|---|---|
| Go to a place in the document | runs, with `Stage` installed | the same | the same |
| The named commands `NextPage`, `PrevPage`, `FirstPage` and `LastPage` | runs, with `Stage` installed | the same | the same |
| Show or hide fields or annotations | runs, with `Form` installed for fields and `Annotation` for annotations | the same | the same |
| Reset the form | runs, with `Form` installed | the same | the same |
| JavaScript actions | off until you [turn it on](#run-document-javascript), then runs | the same | the same |
| Open a web address | your UI handler, or your viewer platform | reported, not opened | reported, not opened |
| Print | your UI handler | blocked | blocked |
| Submit the form | your submit handler | blocked | blocked |
| Show a script's alert, when no UI handler takes it | your viewer platform | the same | reported, not shown |

A UI handler gets every alert, whatever the `Alert` row says, also from a script that ran as the document
opened or the pointer moved. [The handler](#handle-web-links-alerts-and-printing) decides which to show.
The row is for the <xref:EmbedPDF.IViewerAlertPresenter> of
[your viewer platform](opening-and-saving.md#save-through-your-own-dialog), which gets the alerts no handler
takes. The `Print` row stops actions only: a script's own `print()` reaches your handler whatever it says.

Any other named command, such as `GoBack`, `Find` or `SaveAs`, does nothing, although
`CanExecuteNamedAsync` answers `true` for it. To handle those, register [an
executor](#run-or-replace-an-action) for `named`, which then answers the four above too.

Launching a program, opening another PDF, importing data, and playing a sound or a movie never
run, and no setting turns them on. 3D views, renditions, article threads, layer switches and page
transitions aren't supported.

Without a handler or a viewer platform, an action that needs one does nothing and reports why. An app that
installs `Actions` and nothing else can't be made to open a site, print or send a form.

This is where to change each of these:

| | Your own way | Off |
|---|---|---|
| Web addresses | [`OpenUri`](#handle-web-links-alerts-and-printing) | `Block` for `Uri` in [the policy](#change-the-policy) |
| Alerts | `Alert` | An `Alert` that does nothing |
| Opening actions | `OpenSequence` says [when](#opening-and-closing-actions) | `OpenSequence.Off` |
| Scripts | [An engine](#run-document-javascript) | `Enabled` left at `false`, the default |

## Handle web links, alerts and printing

Implement <xref:EmbedPDF.IActionUiHandler> for what the document asks of your window:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#ui-handler)]

`Print` gets an <xref:EmbedPDF.ActionUiContext> only when a script asks, and it says who started that
script. A Print action, such as a Print button's, comes without one. The policy has let it through
already, so print it. The sample leaves out what a script asks for by itself, as the document opens
for example.

`Print` can call the method behind your own Print button, and
[the `document:print` command](commands-and-panels.md#install-the-standard-commands) can too.

The viewer calls every member on its kernel thread and waits for it, so hand the work to your UI
thread and return. An exception from `OpenUri`, or from a `Print` that an action asked for, stops
the rest of the run, though scripts and resets have run by then. A call of yours, such as
`ExecuteAsync`, then throws a <xref:EmbedPDF.PdfException> named `HostError`, and a click on a
button only reports `TriggerFailed` in the events. A followed link reports nothing at all. An
exception from `Alert`, `GotoPage` or a script's own `print()` fails only the script: the run ends
as `Partial` and nothing throws. So catch and log inside the handler. Two arguments need care:
`page` in `GotoPage` is whatever the script passed, so check it against the page count, and an
alert's text is the document's, so show it as a message from the document. `Title` is the script's own
too, or `null`, and `Icon` its number for the icon. The script doesn't wait for your dialog, so a second
alert can come while the first is open: put them in a queue. `OpenUri` isn't told which document asked, so
give each document a handler of its own if you need to know.

To show only the alerts a person caused, use this for `Alert` instead. A field's script that runs
because someone changed a value counts as theirs. The document's start-up scripts have the phase
`Boot`, also when a click is what starts them, as it can in an app without the `Stage`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#quiet-alerts)]

This leaves out the alerts of opening and hover scripts. A calculation counts for whatever changed the
value it follows, so the ones an opening script sets off are left out too.

Install the handler for each document you open. `documentUi` and `inbox` are your two handlers:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#handlers)]

The viewer keeps a handler until you call `Unregister` on the registration or the document closes. UI
handlers stack: a second one for the same document goes first, and the first is back when you
unregister the second. If your UI can't open addresses, show alerts or change the page, say so with
<xref:EmbedPDF.ActionUiSupport>. What a handler leaves out goes to the one before it. Failing that,
your viewer platform gets an address or an alert, under the policy's row, and the `Stage` a page
change. Passing `null` takes every handler out, and until you unregister what it returned, the `Stage`
follows no script to a page. Installing a UI handler also starts the document's [opening
actions](#opening-and-closing-actions), unless the `Stage` has shown a page and started them already.

## Receive form submissions

The viewer sends nothing anywhere. A submit button resolves the fields it names and calls your
<xref:EmbedPDF.IActionSubmitHandler>, and the request is yours to make:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#submit-handler)]

`ActionSubmitRequest.Url` is the address the document wants the values sent to. It's as untrusted
as a link, and it gets everything the person typed. Send to an endpoint of your own, or compare the
address with a list you keep. `Format` and `Method` say what the document asked for, but the viewer
builds no request body: it gives you names and values. Throwing from `Submit` marks the action as
failed. A request that fails later is yours to report.

A form is submitted with its required fields still empty, because nothing checks them. Await
[`ValidateValuesAsync`](forms-and-signatures.md#check-the-form) in `SendAsync` before you send, not in
`Submit`, which can't wait for the viewer.

The `doc.forms.submit` permission doesn't stop your handler from being called. To turn submissions
off, install no handler or block them in the policy.

To hear of a submission without taking it over, read
<xref:EmbedPDF.FormCapability.ObserveSubmits*>. It gives the same entries and address, before the submit
handler gets them. While you read it, a submission counts as taken, so the button's action succeeds with no
handler installed too.

## Change the policy

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#policy)]

A row you leave out keeps its value. Set the same patch in <xref:EmbedPDF.ActionsConfig.Policy> to
start with it. Settings are shared by every document in the viewer, and [no event](concepts.md#settings)
reports a change to them.

| <xref:EmbedPDF.ActionPolicyDecision> | Effect |
|---|---|
| `Allow` | Runs. For a web address, a print or a submission it still goes to your handler |
| `Adapter` | A web address, a print or a submission goes to your handler, which decides. Every other action runs, as with `Allow` |
| `Report` | Doesn't run, and a diagnostic says so |
| `Block` | Doesn't run, quietly |

There's no "ask first" decision. For a web address, a print or a submission, ask in the handler, as
`confirm` does above. The other actions have no handler to ask in, so set `Block` or `Report` to stop
them.

A change counts from the next action. This tries one: it stops page moves, asks for one and prints what
became of it, `Blocked` here:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#try-rule)]

The rule stays, for every document, until you set `User` back to what it was.

## Run or replace an action

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#execute)]

An <xref:EmbedPDF.ActionDispatchResult> has a status for the whole run and one per node, with a
detail for a node that failed. `ExecuteNamedAsync` takes `Print` too. It counts as a click of your user
unless you pass another `Origin`. These buttons use it, and gray out what the policy stops. `addButton`
is your own:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#named-buttons)]

The <xref:EmbedPDF.ActionContext> of `ExecuteAsync` has the same `Origin`, which picks the column of the
policy, beside the `Source` and the `Event` it came from. `CanDispatchAsync` says whether an
<xref:EmbedPDF.ActionTrigger> of that kind may run under your settings, not whether there's an action
for it: `GetActionTreeAsync` shows that.

`GetActionTreeAsync` reads an action without running it, from the
document, a page, an annotation, a field or an outline item. The last three take a
<xref:EmbedPDF.PdfObjectRef>, which holds JSON: `{"kind":"objectNumber","objectNumber":22}` with the
outline item's object number, or `{"kind":"fqn","name":"total"}` for a field. An annotation's takes
the first shape too, with the annotation's object number, and its page is the
<xref:EmbedPDF.PageRef> you pass beside it. For
an outline item, a shape the engine doesn't know gives `null`, the same as no action; for an
annotation it throws `invalid-input`. Run what it returns with `ExecuteAsync`, and ask
`CanExecuteAsync` first if you need to gray out a button.

An executor replaces the viewer's own handling of one kind of action: `goto`, `reset-form`,
`javascript`, or `named` for all named actions but `Print`. One you register for `uri`, `hide` or
`submit-form` is never asked, without an error: web addresses, printing and submissions go to your
handlers. Here `executor` is this class:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#executor)]

It runs on the thread pool, so it may take its time and call the viewer, with one exception: never
wait there for `SaveAsync`, `PrepareCloseAsync` or another action. Those wait for the action you're
in, so neither ever finishes. The policy is still checked first. The last executor registered for a
kind wins. Disposing the registration doesn't bring the viewer's own handling back: actions of that
kind then do nothing, so keep it for the life of the document.

## Run document JavaScript

Forms use scripts to add up totals, format numbers and check input. They're off by default, and
the viewer ships no JavaScript engine of its own. Add the `EmbedPDF.Scripting.Jint` package and
turn them on:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#scripting)]

`ForCurrentTimeZone` gives scripts your local time. The offset is fixed for the viewer's lifetime,
so a clock change during a long session isn't picked up; a plain `ActionsConfig` gives them UTC.
Setting `Enabled` without an engine makes every script fail with a message that starts
`[actions] no script sandbox`. Changing `Enabled` later, with `UpdateSettingsAsync`, counts for the
documents you open after that. `IsScriptingEnabledAsync` on the capability says whether scripts are on
for this document, so you can tell the user when totals aren't calculated. It's `true` without an
engine too, although every script then fails.

With scripts off, a total shows the value the file was saved with, whatever your user fills in. With them
on, it follows. Here `subtotal` is a field that the script of `total` reads:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#total)]

Once on, scripts also run without a click: when the pointer moves over a button, and as the document
opens, saves or prints. `Block` for `JavaScript` in an <xref:EmbedPDF.ActionPolicyPatch> stops
those, but it covers actions only.

> [!IMPORTANT]
> A field's own scripts run each time a value is set, whatever the policy, the open sequence and the
> triggers say. The document's start-up scripts always run too, before the first script of any kind.
> With `OpenSequence.Off`, the `Document` trigger off or `Block` for `JavaScript` under `Lifecycle`,
> they only define their functions: they change no field, show no alert and send no form. Leaving
> JavaScript off stops them all. To keep button scripts and stop field scripts, set
> `Validation = FormValidation.None` on the form's <xref:EmbedPDF.FormConfig>. Then values aren't
> checked as they're set, totals aren't calculated, and `ValidateValuesAsync` and `FinishAsync` still
> run the field scripts.

A script can read and write field values, show or hide fields, read annotations and, with the
`Annotation` plugin and a scope that allows it, change them, show an alert, move to a page, and ask
to print, reset or submit the form. A submission always goes through the policy and your handler.
The others don't:

- A script's reset ignores the policy, so `ResetForm` set to `Block` doesn't stop it.
- A print from any script reaches your handler's `Print` whatever the policy says. Decide there by the
  `Origin` and the `Phase`.
- A move to a page reaches your handler's `GotoPage` from any script, whatever the policy says. Without a
  handler that takes it, the `Stage` moves, under the `Goto` row.

Refuse the print in your handler, and leave JavaScript off for a file whose resets you can't accept.
A script can't reach the network: `app.launchURL`, `getURL` and `mailDoc` do nothing and report
`BlockedNetwork`. It has no file access and no .NET types. The API is the part of Acrobat's
JavaScript that forms use. A few calls outside it, such as `app.beep`, report `UnsupportedApi` and
the script goes on. Any other missing call throws, which stops the script and raises `ScriptFailed`.

XFA scripts never run.

### Give form scripts enough time

All the scripts that one write to a form runs share the time limit, 50 ms by default: a
date format's checks, every calculation and every number format. When the time runs out, nothing is
written. `SetValueAsync`, `ValidateValuesAsync` and
[`FinishAsync`](signature-workflows.md#finish-a-signers-part) throw `operation-failed`, and
`SetValuesAsync` and `ImportValuesAsync` list the entries in `Failed`. `ResetAsync` doesn't throw: it
returns an empty list, and only `ScriptFailed` in the [events](#watch-what-runs) says why.

> [!IMPORTANT]
> Raise the limit for forms with dates or many calculated fields. The first date script in a process
> also waits while .NET compiles the script engine. In one test on Linux, on 29 December 2026 with a
> build newer than `0.0.0-dotnet.12`, the first date set failed in more than half of the new
> processes with 50 ms, and in none with 1,000. It took 0.4 seconds, most of it outside the limit.
> The next took 13 ms. A form with 30 small calculations failed on nearly every write with 50 ms.
> With 1,000, 60 worked, and 120 failed on the first write, so try your largest form in a new
> process.

Pass this as `JavaScript` in the <xref:EmbedPDF.ActionsConfig> above:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#script-time)]

The cost is that a script that never ends takes that long to fail, and every other call to the viewer
waits for it, those on other documents too. So don't set it much higher than your forms need.

### Limits

Each document gets a JavaScript realm of its own, on a background thread. A script that passes a
limit fails, and the document stays usable. Scripts past the 16th in one run are skipped instead:
their nodes in `Executed` are `Inert`, and no `ScriptFailed` comes.

| Limit | Default | Set with |
|---|---|---|
| Time per script, or for all the scripts of one write to a form | 50 ms | `ActionsJavaScriptConfig.Budget` |
| Effects per script, such as setting a field | 256 | `ActionsJavaScriptConfig.Budget` |
| Output per script | 1 MiB | `ActionsJavaScriptConfig.Budget` |
| Scripts in one run of actions | 16 | `ActionsJavaScriptConfig.MaxScriptNodesPerDispatch` |
| Memory one script allocates | 64 MiB | <xref:EmbedPDF.Scripting.Jint.JintScriptEngineOptions> |
| Stack of a realm's thread | 16 MiB | <xref:EmbedPDF.Scripting.Jint.JintScriptEngineOptions> |
| One regular expression | 300 ms | <xref:EmbedPDF.Scripting.Jint.JintScriptEngineOptions> |

`MaxMemoryBytes` and `MaxStackBytes` in the budget have no effect. Set memory and stack in the Jint
options.

> [!NOTE]
> These limits contain a careless script. Jint runs in your process, so they aren't a security
> boundary like a separate process. For files from people you don't know, leave JavaScript off
> unless the form needs it.

To use another engine, implement <xref:EmbedPDF.IScriptEngineFactory> and
<xref:EmbedPDF.IScriptEngine>, and try it with <xref:EmbedPDF.ScriptEngineCheck.RunAsync*>, which
runs one script and returns its alerts and its error.

### What scripts know about the person

A script can read a name, a login name, an email address and a company through Acrobat's `identity`
object. From the viewer's `Identity`, the name is `DisplayName` and the login name is `UserId`; the
other two read as empty text. Without a `DisplayName`, the name is `UserId` too. Set your own to
keep the real ones from the document. Set both, since one you leave out still comes from `Identity`:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#identity)]

You can set it only on an open document. With `Headless` its start-up scripts may have read the real
ones by then, and with `Auto` too once the `Stage` shows a page, so set it before that. To keep a name
from every script, leave it out of the viewer's `Identity`.

## Opening and closing actions

A document can name a page to open at and an action to run on opening. With `OpenSequence.Auto`, the
default, both wait until somebody may be looking: the `Stage` shows a page, you install a UI handler,
or the person does something, whichever comes first. To hear what an opening script asks for, install
the handler before you give the `Stage` its size. The first save, print or `PrepareCloseAsync` runs
them too, so a server that opens and saves a file runs its opening action unless you choose `Off`.
`Headless` runs them as the document opens. `Off` never runs them. The document goes to its page first
and runs the action after that. Changing `OpenSequence` with `UpdateSettingsAsync` counts for every
document whose opening actions haven't run yet, except one opened with `Off`. An action the policy
stopped doesn't run later either. Open the document again for both.

An opening action that resets the form makes an edit, and so does an opening script that fills in a
field, so a document can have unsaved changes before your user touches it.

A PDF that prints itself as it opens does so with a Print action or with a script. The action comes
without a context and needs a rule. The script's request comes with the origin `Lifecycle`, whatever
the rule, so the check in `DocumentUi.Print` above would drop it. This handler prints both:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#self-printing-ui)]

Set the rule and the handler before the `Stage` shows the document. The opening runs once, and a print
that finds no handler is lost:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#print-on-open)]

The cost is that every document you give this handler can open your print dialog by itself, so use it
only for files you trust to.

> [!IMPORTANT]
> The page the document names doesn't move a view that your app or the person has already placed, by
> going to a page or by [restoring a reading position](viewing.md#restore-a-reading-position). The rest
> of the opening action still runs, and the node that would have gone there is `Inert` in the result. So
> go to your own page whenever you like, and leave `OpenSequence` as it is.

To stop every action a document starts by itself, turn the triggers off too. With JavaScript on,
that still leaves [the scripts no policy stops](#run-document-javascript):

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#no-lifecycle)]

`Document` covers saving, printing and closing, and with it off the opening actions don't run either. `Page`
covers turning pages. Only the `Stage`
plugin reports those, so without it a page's own actions never run, except the first page's with
`OpenSequence.Headless`, and no diagnostic says so. If your app draws the pages itself, send them:
call <xref:EmbedPDF.ActionsCapability.DispatchAsync*> with a `new
ActionTrigger.Page(PageEventKind.Open, page)` when a page opens, and the same with `Close`,
`Visible` and `Invisible`. What you do for the first page depends on `OpenSequence`:

- `Auto`: sending a page event doesn't start the document's opening actions. To run them first, start
  reading `ObserveEvents`, install your UI handler, wait for `OpenSequenceCompleted`, and then send
  the first page's `Open`. Without a handler, that event waits for the person's first click, a save,
  a print or `PrepareCloseAsync`.
- `Headless`: the viewer runs the first page's `Open` action itself. Send only `Visible` for that
  page, or its `Open` action runs twice.
- `Off`: send the first page's events right away.

`Annotation`
covers the pointer entering, leaving, pressing and releasing a button, and a field gaining or losing
focus. The click action of a link or a button always runs. Many buttons keep their action on the
release instead, so turning `Annotation` off stops those.

`CloseAsync` doesn't run the document's closing action. Ask for it first if you want it:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#close)]

`SaveAsync` runs the document's before and after save actions by itself. Around your own printing,
`RunDocumentVerbAsync` with `DocumentVerb.Print` runs the print ones and calls your operation in
between. Use it for a print your app starts. When the document asks for one, the viewer has already
run the action before printing by the time it calls your handler's `Print`, and runs the one after it
once `Print` returns. Print directly there, or both run twice.

> [!WARNING]
> Never call `SaveAsync`, or run another action, inside that operation. Each waits for the other,
> and the document's saves and actions hang for good, with no error. Save the bytes to print before
> the call.

## Watch what runs

Blocked and failed actions don't throw. They show up in the events, which is where to look when a
button does nothing:

[!code-csharp[](../../samples/EmbedPDF.Docs.Samples/Actions.cs#events)]

| <xref:EmbedPDF.ActionsEvent> | When |
|---|---|
| `Executed` | An action was handled, with a status per node, the action as its `Tree` and what set it off as its `Source`. For one the policy sets to `Block`, this is the only sign: its node is `Blocked` |
| `DiagnosticReported` | An action was refused or had no handler |
| `ScriptDiagnosticReported` | A script called something blocked or unsupported |
| `ScriptFailed` | A script threw, made a call the API lacks, or passed a limit of its own |
| `OpenSequenceCompleted` | The opening actions finished |

Actions have no permission of their own. What they do keeps its usual one: printing needs
`doc.print`, setting, resetting or hiding fields needs `doc.forms.fill`, and hiding an annotation
needs `doc.annotate.modify`. One that isn't allowed doesn't run and nothing throws. Its node is `Blocked`
for a print, `Failed` for a hide, and `Inert` for a reset, and only the first two say in `Detail` which
permission was missing, for an annotation as `annotations:update`. Writing scripts into a form needs
`doc.forms.script`: see [Designing forms](designing-forms.md#scripts-and-calculations).

## A PDF you can't trust

With the defaults, an untrusted PDF can move the reader to a page, hide a field or a
comment, or reset the form. It can't run a script, open a site, print, start a program or send data.
What you add is what it gains, so before you open files from strangers:

1. Leave JavaScript off, or accept that Jint runs in your process.
2. Send every address through [one check](#open-web-links-safely) and show it before opening it.
3. Install a submit handler only if your forms use one, and choose the endpoint yourself.
4. Turn off the triggers and the open sequence if nothing should happen without a click. With
   JavaScript on, [field scripts](#run-document-javascript) still run when a value is set.
5. Treat file names, metadata, alerts and annotation text as text. Never render them as HTML.
6. Take updates of the packages promptly. Native code reads the file inside your own process, so a
   hole in it is a hole in your app. On a server that opens strangers' files, do that in a process of
   its own, with few rights and a memory limit.

## What the viewer contacts

The viewer sends no usage data and downloads no resources. Every request it makes goes to an address
your app gave it:

| Request | When | How to control it |
|---|---|---|
| The document | You open a URL | <xref:EmbedPDF.IDocumentFetcher> |
| A timestamp authority | Signing, and adding a document timestamp, if you set <xref:EmbedPDF.SignatureConfig.TimestampAuthority> or pass an authority to the call | <xref:EmbedPDF.PdfViewer.SetSignatureTransport*> |
| Your revocation route | Signing and adding validation information, if you set <xref:EmbedPDF.SignatureConfig.Revocation> | The same transport |
| Your revocation route | Checking signatures, on open too, if you set <xref:EmbedPDF.SignatureConfig.ValidationRevocation> | The same transport |

Nothing else. It doesn't follow the addresses inside a certificate or a PDF, doesn't download trust
lists (see [Trust from your own server](forms-and-signatures.md#trust-from-your-own-server)),
doesn't fetch fonts, and ships no stamps to download: the stamp library starts empty and
<xref:EmbedPDF.FileStampLibraryStore> writes to a directory you name. Sync and form submissions
travel over connections your app opens. Restoring NuGet packages is the only network use at build
time.

To check this for your own app, run it behind a logging proxy and open, sign and save a document.
`HttpClient` uses the system proxy by default.
