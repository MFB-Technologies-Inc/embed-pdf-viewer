# Build a signing flow

A contract goes to a buyer and a seller. Each opens it on their own device, fills in their own
fields, signs, and can't change anything else. This page builds that. A sender prepares the
document, your server decides whose turn it is, and each signer gets a viewer that is limited to
their part.

The samples need the form and signature plugins, as in
[Fill forms and handle signatures](forms-and-signatures.md). They run in a suspend function with a
started `viewer` and its open `document`.

## Put fields in groups

Every field can belong to a group, such as `buyer`. The PDF stores the group's id with the field.
Other PDF apps ignore it. Who the group is and which color its fields show in is your app's to say:

<!-- sample: SigningFlow.kt#name-groups -->
```kotlin
// The PDF holds only the ids. The names and colors are your app's, for this open document.
viewer.form(document).setGroups(
    listOf(
        FormGroupInput(id = "buyer", label = "Dana Smith", color = "#1a73e8"),
        FormGroupInput(id = "seller", label = "Lanternfield Ltd", color = "#188038"),
    ),
)
```

`setGroups` writes nothing into the PDF and lasts while the document is open. Send the same list to
the sender's device and to each signer's, and everyone sees the same names and colors. A group you
leave out still works, with one of eight colors and no label. `groups()` reads the list. Each call replaces the whole list, an
empty one clears it, and none needs a permission. Call it right after `open`, before the page is on screen, or the
colors change in front of the user.

A field is for one of three:

| `assignment` | Who fills it in |
|---|---|
| `FormFieldAssignmentGroup("buyer")` | Whoever may fill in that group's fields |
| `FormFieldAssignmentAnyone` | Whoever may fill in at least one field, so every signer |
| `FormFieldAssignmentUnassigned` | Whoever may fill in every field, so the sender |

`groupId` is the short form of the first. A field you create without either is unassigned, whatever
group you're in yourself. Naming both throws `invalid-input`, and so does `Anyone` on a signature
field or on one with the purpose `date-signed`, which belong to one signer. `groupId` is `null` both for a field for anyone
and for an unassigned one, so read `assignment` to tell the two apart.

## Place the fields

<!-- sample: SigningFlow.kt#place-fields -->
```kotlin
val form = viewer.form(document)
if (!form.canSetGroup("buyer")) return

suspend fun place(family: FormFieldFamily, name: String, purpose: String, top: Double, height: Double) {
    val field = form.create(
        FormCreateFieldInput(
            family = family,
            name = name,
            page = page,
            bounds = Rect(x = 72.0, y = top, width = 200.0, height = height),
            purpose = purpose,
            groupId = "buyer",
        ),
    )
    // The day of signing is written by finish, so nobody types it.
    val isDate = purpose == "date-signed"
    form.update(field.fieldRef, FormFieldPatch(required = !isDate, readOnly = isDate))
}
place(FormFieldFamily.TEXT, "buyer.name", purpose = "name", top = 520.0, height = 24.0)
place(FormFieldFamily.TEXT, "buyer.date", purpose = "date-signed", top = 556.0, height = 24.0)
place(FormFieldFamily.SIGNATURE, "buyer.signature", purpose = "signature", top = 592.0, height = 48.0)

// A field for anyone takes the right to put fields in every group.
if (form.canAssign(FormFieldAssignmentAnyone)) {
    form.create(
        FormCreateFieldInput(
            family = FormFieldFamily.TEXT,
            name = "delivery.date",
            page = page,
            bounds = Rect(x = 320.0, y = 520.0, width = 200.0, height = 24.0),
            assignment = FormFieldAssignmentAnyone,
        ),
    )
}
```

Give each signer one signature field: it's the place their digital signature goes. For their
initials, or their mark in more places, use image fields, which the signature covers.

`purpose` says what a field is for. `name` is filled in from the signer's identity and `date-signed`
with the day they sign. `purposes()` lists the ones the viewer knows. The rest of creating a field
is in [Build forms](build-forms.md).

To let the sender place fields by hand, call `setDesignGroup("buyer")` and activate one of the
signing tools: `signer-signature`, `signer-initials`, `signer-name`, `signer-email`,
`signer-organization`, `signer-organization-title` or `signer-date-signed`. Each places a field with
that purpose in the group you set, required except for the date. `setDesignAssignment` does the same
for `Anyone`, but `signer-signature` and `signer-date-signed` then place nothing. `setDesignGroup(null)`, where it starts, places
fields in no group, and `setDesignGroup("buyer")` is short for
`setDesignAssignment(FormFieldAssignmentGroup("buyer"))`. Both throw `permission-denied` for a group the user may not place
fields for. `designGroup()` and `designAssignment()` say who the next fields are for.

This toolbar has a button for each signer and for each kind of field, for a `PdfReaderModel` with `Feature.FORMS` and
`Feature.TOOLS`:

<!-- sample: SigningScreens.kt#sender-toolbar -->
```kotlin
/** A button for each signer, then one for each kind of field. A tap on the page places that field. */
@Composable
fun SenderToolbar(session: PdfReaderModel.Session, signers: List<FormGroupInput>) {
    val scope = rememberCoroutineScope()
    var groups by remember(session) { mutableStateOf(emptyList<FormGroup>()) }
    // The signers this sender may place fields for.
    var allowed by remember(session) { mutableStateOf(emptySet<String>()) }
    var current by remember(session) { mutableStateOf<String?>(null) }
    LaunchedEffect(session, signers) {
        attempt {
            val form = session.viewer.form(session.document)
            form.setGroups(signers)
            form.observeEvents().map { }.onStart { emit(Unit) }.collect {
                groups = form.groups()
                allowed = groups.map { it.id }.filter { form.canSetGroup(it) }.toSet()
                current = form.designGroup()
            }
        }
    }
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        for (group in groups.filter { it.id in allowed }) {
            val mark = if (group.id == current) "✓ " else ""
            BasicText(
                mark + (group.label ?: group.id),
                Modifier.clickable {
                    scope.launch { attempt { session.viewer.form(session.document).setDesignGroup(group.id) } }
                },
            )
        }
    }
    val tools = session.tools
    if (tools != null && current != null) ToolPicker(tools, FIELD_TOOLS.keys.toList(), label = { FIELD_TOOLS.getValue(it) })
}

val FIELD_TOOLS = mapOf(
    ToolId("signer-signature") to "Signature",
    ToolId("signer-initials") to "Initials",
    ToolId("signer-name") to "Name",
    ToolId("signer-date-signed") to "Date",
)
```

`attempt` is a function of your own that catches a `PdfException` and logs it. The tools turn on
design mode, and the reader draws nothing over the fields while it's on.
[Draw them yourself](build-forms.md#draw-the-fields-in-design-mode), or the sender can't see where they are.

Move fields that exist already with `moveToGroup`, or with `assign` for any of the three:

<!-- sample: SigningFlow.kt#assign -->
```kotlin
val form = viewer.form(document)
form.refresh()
val fields = form.fields().filter { it.name.startsWith("seller.") }.map { it.fieldRef }
// One step to undo, whatever the number of fields. `null` instead of an id takes them out of any group.
form.moveToGroup(fields, "seller")
```

A sender whose scope isn't `["*"]` needs `doc.forms.modify`, and `fields:set-group:group=buyer` for
each group they put fields in. Giving a field to anyone needs `fields:set-group:all`. Taking one out
of a group needs no more than `doc.forms.modify`, and neither does the group in the sender's own
`identity`. `canSetGroup` and `canAssign` answer before you show a control. Written out, the sender's scope is:

<!-- sample: SigningFlow.kt#sender-scope -->
```kotlin
val scope = listOf(
    "doc.open",
    "doc.render",
    "doc.annotate.read",
    "doc.annotate.modify", // to move, resize and restyle the boxes
    "doc.forms.modify",
    "doc.download",
    "fields:set-group:group=buyer",
    "fields:set-group:group=seller",
    "fields:set-group:all", // only when some fields are for anyone
)
```

Turn sideways scans upright before anyone signs. A page turned after the first signature
[breaks it](signatures.md#warn-before-a-save-breaks-a-signature).

Then [save the document](opening-and-saving.md) and hand it to your server. The PDF holds each field's group, purpose,
format, value and whether it's required, and the marks and signatures. The labels and colors from `setGroups` and each
user's scope and identity are only in your app. A [form design](build-forms.md#copy-a-design-to-another-document) you export carries the groups too, so an imported form keeps who
fills in what. Other PDF apps show plain form fields that anyone can fill in there until a signature locks them, and check the
signatures like any others. So check the file your server gets back.

## Open it for a signer

Build a viewer for the one signer. The scope and the identity are fixed when the viewer is made, so
the next person on the same device needs a new one.

<!-- sample: SigningFlow.kt#signer-config -->
```kotlin
val config = ViewerConfigBuilder()
    .identity(signer) // SyncIdentity(userId = "u_381", displayName = "Dana Smith")
    .scope(
        listOf(
            "doc.open",
            "doc.render",
            "doc.annotate.read", // to show the notes and stamps the signature covers
            "doc.download", // to save the signed file
            "fields:fill:group=$groupId",
            "fields:sign:group=$groupId",
        ),
    )
    .render(RenderConfig())
    .stage(StageConfig())
    .interaction()
    .form(FormConfig())
    .signature(SignatureConfig(mode = SignatureMode.FINISH))
    .build()
```

Start it, call [`setSigner`](forms-and-signatures.md#sign-with-an-android-keystore-key) with that
person's key, open the document and call `setGroups`.

On screen, pass the same to a `PdfReaderModel` with `Feature.FORMS`, and set the key and the groups before you show it:

<!-- sample: SigningScreens.kt#signer-model -->
```kotlin
/** The reader one signer gets: their own fields, and nothing else to change. */
fun signerModel(signer: SyncIdentity, groupId: String, actionScope: CoroutineScope) = PdfReaderModel(
    features = setOf(PdfReaderModel.Feature.SEARCH, PdfReaderModel.Feature.FORMS),
    configure = { builder ->
        builder
            .identity(signer)
            .scope(
                listOf(
                    "doc.open",
                    "doc.render",
                    "doc.annotate.read",
                    "doc.download",
                    "fields:fill:group=$groupId",
                    "fields:sign:group=$groupId",
                ),
            )
            .signature(SignatureConfig(mode = SignatureMode.FINISH))
    },
    actionScope = actionScope,
)

/** Opens the contract. Show `PdfReader(model)` once this returns true, so nobody sees the colors change. */
suspend fun openForSigner(
    model: PdfReaderModel,
    contract: ByteArray,
    groups: List<FormGroupInput>,
    key: SignatureSigner,
): Boolean {
    model.open(contract, name = "contract.pdf")
    val session = (model.phase.value as? PdfReaderModel.Phase.Ready)?.session ?: return false
    session.viewer.setSigner(key)
    session.viewer.form(session.document).setGroups(groups)
    return true
}
```

The model adds the render, stage, interaction and form plugins itself.

Keep `doc.annotate.read` in. Without it the pages show no text boxes, stamps or comments that are
already in the PDF, and the person signs over things they never saw.

The scope names the group, so this signer fills in and signs the buyer's fields and any field for
anyone. The viewer checks every change against it, whatever your UI does. Leave `doc.forms.modify`
and `pdf.permissions` out: the first can delete and recreate any field, and the second grants what
the file allows to everybody, which can include `doc.forms.modify`. Have your server work out the
scope for the signed-in person. It limits what this viewer does, not what someone does with the file
elsewhere, so check the file you get back.

> Important: Groups decide who changes a field, not who sees it. Every signer sees every value.
> When one signer must not see another's answers, give each their own document.

Add `doc.sign` when the signer's own signing should
[store validation data](signatures.md#keep-a-signature-checkable-for-years), which belongs to the
document and not to a group. Next to `fields:sign:group=buyer` it doesn't let them sign anyone else's
field. Or leave it out, and add the data once at the end with a viewer that has it.

> Important: Either way, give every signer's `SignatureConfig` a
> [`timestampAuthority`](signatures.md#add-a-timestamp). The configuration above has none. Validation data
> needs a timestamp you trust, and you can't add one to a signature afterwards. A later one can stand in for it,
> [with conditions](signatures.md#keep-a-signature-checkable-for-years).

## Fill in the signer's part

Their fields stand out in the group's color. Other people's take no input.

What your app knows, the signer needn't type. Call this once, when they start:

<!-- sample: SigningFlow.kt#prefill -->
```kotlin
val form = viewer.form(document)
form.refresh()
val result = form.prefill()
for (field in result.failed) println("${field.name}: ${field.error.message}")
```

It writes the identity's `displayName` into empty `name` fields and today's date into empty
`date-signed` fields. It leaves filled fields and fields for anyone alone, and `skipped` says why.
`SyncIdentity` has no email address, organization or title, so for those purposes nothing is
written: set them with `setValue`. `finish` doesn't run it, so a name the signer emptied stays empty, and comes back in
`missing` when it's required.

`canFill(field)` and `signatures.canSign(field)` answer for one field, after what a signature
locked. No single call lists the groups a user may fill in, so ask per field. A refused write throws
`permission-denied` from `setValue`. In a batch, `setValues` puts the field in `failed` and applies
the others, and `importValues` puts it in `skipped`.

### Show what's left

<!-- sample: SigningFlow.kt#progress -->
```kotlin
val form = viewer.form(document)
val signatures = viewer.signatures(document)
suspend fun count() {
    val check = form.validate()
    show(check.required.size - check.missing.size, check.required.size)
}
coroutineScope {
    val changed = Channel<Unit>(Channel.CONFLATED)
    // UNDISPATCHED subscribes before the first count, so a change made during it still arrives.
    launch(start = CoroutineStart.UNDISPATCHED) {
        form.observeEvents().collect { changed.trySend(Unit) }
        changed.close() // the document closed
    }
    // Marks arrive as signature events, everything else as form events.
    launch(start = CoroutineStart.UNDISPATCHED) {
        signatures.observeEvents().collect { changed.trySend(Unit) }
    }
    form.refresh()
    count()
    for (change in changed) count()
}
```

`validate()` counts this signer's required fields. A signature field counts once it holds a mark, and
the date of signing never does, since nobody types it. A required field for anyone is in every signer's `missing` until
someone fills it in. A **Next** button goes to the first one that's missing:

<!-- sample: SigningFlow.kt#next -->
```kotlin
val form = viewer.form(document)
val next = form.validate().missing.firstOrNull() ?: return false
val box = next.widgets.firstOrNull()?.annotationRef?.let { form.widgetAnchor(it) }
if (box != null) viewer.stage(document).reveal(box.page, StageRevealOptions(rect = box.bounds))
// Opens a text field's editor. A checkbox, a list or a signature field takes no cursor.
form.focus(next.fieldRef)
```

`focusNext(FormFocusNextOptions(empty = true, wrap = true))` also moves on, but it stops at optional
fields too. On Android only text fields take the cursor, so it passes over checkboxes, choices,
images and signature fields. That's why the sample scrolls to the field itself.

To point at the field on the page, draw a tag beside it in the reader's `pageOverlay`:

<!-- sample: SigningScreens.kt#tag -->
```kotlin
/** Pins a tag beside the first required field that is still empty. It moves with scroll and zoom. */
@Composable
fun TaggedReader(model: PdfReaderModel, session: PdfReaderModel.Session) {
    val next by produceState<Pair<FormFieldFamily, FormWidgetAnchor>?>(null, session) {
        attempt {
            val form = session.viewer.form(session.document)
            form.refresh()
            // Marks and values both change what's missing, so read again whenever the viewer changes.
            session.viewer.observeStateRevisions().onStart { emit(0) }.conflate().collect {
                val field = form.validate().missing.firstOrNull()
                val box = field?.widgets?.firstOrNull()?.annotationRef?.let { form.widgetAnchor(it) }
                value = if (field != null && box != null) field.family to box else null
            }
        }
    }
    PdfReader(
        model,
        Modifier.fillMaxSize(),
        pageOverlay = { visiblePage, shown ->
            val info = shown.pageInfo(visiblePage)
            val (family, box) = next ?: return@PdfReader
            if (info != null && box.page == visiblePage.page) {
                val rect = visiblePage.localRect(box.bounds, info)
                Box(Modifier.fillMaxSize(), contentAlignment = AbsoluteAlignment.TopLeft) {
                    BasicText(
                        if (family == FormFieldFamily.SIGNATURE) "Sign" else "Fill in",
                        Modifier
                            .absoluteOffset(rect.right.dp + 4.dp, rect.top.dp)
                            .background(Color.Yellow)
                            .padding(4.dp),
                    )
                }
            }
        },
    )
}
```

### Collect the mark

A tap on their signature field makes it the target. Ask for the drawing and call `place`, as in
[Draw a signature without a certificate](forms-and-signatures.md#draw-a-signature-without-a-certificate).
In `FINISH` mode the mark is drawn and nothing is sealed. Placing another replaces it, and
`clearField` takes it out. To offer a mark they made before, see
[Keep a person's signature](signatures.md#keep-a-persons-signature-for-next-time).

### One bar for all of it

The counter, **Next** and **Finish** share one read of `validate()`. **Next** is on while something is missing, and
**Finish** once nothing is and no signing runs:

<!-- sample: SigningScreens.kt#finish-bar -->
```kotlin
/** Counts what's left, goes to the next field, and finishes once the person agrees. */
@Composable
fun SigningBar(session: PdfReaderModel.Session, askForConsent: suspend () -> Boolean, onSigned: suspend () -> Unit) {
    val scope = rememberCoroutineScope()
    var check by remember(session) { mutableStateOf<FormValidationResult?>(null) }
    var canFinish by remember(session) { mutableStateOf(false) }
    LaunchedEffect(session) {
        attempt {
            val form = session.viewer.form(session.document)
            val signatures = session.viewer.signatures(session.document)
            form.refresh()
            // isBusy() has no event, so read everything again whenever the viewer changes.
            session.viewer.observeStateRevisions().onStart { emit(0) }.conflate().collect {
                check = form.validate()
                canFinish = signatures.canFinish() && !signatures.isBusy()
            }
        }
    }
    val current = check ?: return
    val next = current.missing.firstOrNull()
    Row(horizontalArrangement = Arrangement.spacedBy(16.dp)) {
        BasicText("${current.required.size - current.missing.size} of ${current.required.size}")
        BasicText(
            "Next",
            Modifier.clickable(enabled = next != null) { scope.launch { attempt { next?.let { goTo(session, it) } } } },
        )
        BasicText(
            "Finish",
            Modifier.clickable(enabled = canFinish && next == null) {
                scope.launch {
                    attempt {
                        // The words the person agrees to are yours.
                        if (!askForConsent()) return@attempt
                        // The form layer's finish writes text that is still in an open editor first.
                        when (val result = session.form?.finish()) {
                            is SignatureFinishResultSigned -> onSigned()
                            is SignatureFinishResultIncomplete ->
                                (result.missing.firstOrNull() ?: result.invalid.firstOrNull()?.field)?.let { goTo(session, it) }
                            null -> Unit
                        }
                    }
                }
            },
        )
    }
}

/** Scrolls to a field, and opens its editor if it's a text field. */
private suspend fun goTo(session: PdfReaderModel.Session, field: FormField) {
    val form = session.viewer.form(session.document)
    val box = field.widgets.firstOrNull()?.annotationRef?.let { form.widgetAnchor(it) }
    if (box != null) session.viewer.stage(session.document).reveal(box.page, StageRevealOptions(rect = box.bounds))
    form.focus(field.fieldRef)
}
```

## Finish the signer's part

Ask for consent first. What the signer agrees to is your app's own text, and the viewer asks
nothing. Then call `finish` as in
[Finish a signer's part](forms-and-signatures.md#finish-a-signers-part). It works in this order:

1. Finds their unsigned signature field, the first in document order unless you name one.
2. Writes today's date into their `date-signed` fields, in each field's own date pattern. It writes no other value.
3. Writes what the form plugin still holds as typed text.
4. Checks their required fields, the form's own rules, and that the signature field holds a mark. If
   something is wrong it returns `SignatureFinishResultIncomplete`, and the key isn't asked.
5. Prepares the document, which from here takes no change from anyone, and checks it once more.
6. Signs with the key, then adds validation data if that is set up.

`canFinish()` is false once they've finished, so use it to show the button. `isBusy()` is true while
`finish` runs: keep the form still until it's done. The date stays written when a later step fails,
and you can call `finish` again.

An edit made before step 5 is part of what is checked and signed. From then on it throws `conflict`. In a form without
groups, a field filled in or emptied at that very moment makes `finish` prepare again, up to three times in all. Then it throws
`conflict` with "the form kept changing".

| Throws | When |
|---|---|
| `not-found` | No signature field is left for this person, or the one you named doesn't exist. |
| `permission-denied` | The field isn't theirs to sign, or `certify` without `doc.sign.certify`. A Keystore key that needs the user to authenticate, or is no longer valid, throws it too. |
| `invalid-input` | There's no signer. |
| `conflict` | The field is signed, another `finish` or a prepared signing is under way, or the form kept changing. |
| `operation-failed` | The key or the timestamp authority failed, or a script in the form didn't run to its end during the check. A key prompt the person cancels throws `operation-cancelled` if your signer throws it. |

Nothing is signed after any of these.

### Which fields finish locks

The signature makes the signer's part final, in this viewer and in other PDF apps:

- A signature field in a group locks every other field of the group except signature fields, and
  every filled-in field for anyone. An empty one stays open for the next signer.
- A signature field in no group locks every filled-in field that's in no group, except signature
  fields. A second person can then fill in the rest and sign, and both signatures hold.
- A signature field with a lock of its own in the PDF keeps that one.

Name a lock to choose for yourself:
`SignatureFinishOptions(lock = SignatureFinishLockFields(SignatureFieldLock(SignatureFieldLockAction.INCLUDE, fields = listOf("price", "currency"))))`.
Don't lock another signature field: that [breaks the earlier signatures](signatures.md#lock-fields), also when the lock
was already in the PDF.
`ALL` ends the flow: it covers fields added later too, so no later signer can sign and no document timestamp
can be added. `EXCLUDE` does the same, except in the fields it names. Neither is for the last of several signers:
they lock the earlier signature fields too, which breaks those signatures. Use `ALL` only when the document has
one signature field and you don't want [a document timestamp](signatures.md#keep-a-signature-checkable-for-years).
With `EXCLUDE`, name every other signature field. Otherwise use `INCLUDE`.
`SignatureFinishLockWithout` adds no lock of `finish`'s own and leaves
[the one `sign` uses](signatures.md#lock-fields).

## Hand over to the next signer

Save incrementally and send the file to your server. The viewer doesn't order the signers: your
server does, by giving the next person their scope when the one before is done. They open the new
file, see the finished part locked, and do the same for theirs. This signs the seller's part without a screen, and then
checks the finished file with a viewer of your own:

<!-- sample: SigningFlow.kt#second-signer -->
```kotlin
val viewer = PdfViewer(signerConfig(seller, "seller"))
val finished = try {
    viewer.start()
    viewer.setSigner(sellersKey)
    val document = viewer.open(signedByBuyer, name = "contract.pdf")
    viewer.form(document).setGroups(groups)
    viewer.form(document).prefill()
    val signatures = viewer.signatures(document)
    signatures.refresh()
    val field = signatures.unsignedFields().firstOrNull { signatures.canSign(it.field) }?.field ?: return null
    signatures.place(SignatureMarkSource(mark), SignaturePlaceTargetField(field))
    // Incomplete means the seller has something left to fill in. Nothing is signed then.
    if (signatures.finish() !is SignatureFinishResultSigned) return null
    viewer.save(document, SaveMode.INCREMENTAL)
} finally {
    viewer.close()
}

val checker = PdfViewer(ViewerConfigBuilder().interaction().form(FormConfig()).signature(SignatureConfig()))
try {
    checker.start()
    checker.setTrust(TrustAnchors.fromBytes(companyRoot))
    val document = checker.open(finished, name = "contract.pdf")
    for (verdict in checker.signatures(document).validate()) {
        println("${verdict.signature.fieldName}: ${verdict.shownSummary}, ${verdict.signerName}")
    }
} finally {
    checker.close()
}
return finished
```

`signerConfig` is [the config above](#open-it-for-a-signer), as a function. On screen the seller draws the mark and calls
`finish` as the buyer did.

When the last one is done, [check the signatures](signatures.md#check-the-signatures) and, if you
left it for the end, call `addValidationInfo()` for all of them. One signature that no timestamp you
trust covers fails that call for all.

> Important: All valid doesn't mean that everyone signed. A field nobody signed has no verdict, and two
> certificates can carry the same name. For each person, find the verdict of their field, and check that its
> `shownSummary` is `VALID` and that the first certificate in its `path` is the one you expect from them, byte for byte.

One person who fills in a form and signs it needs none of the groups. Use `FINISH` mode, a mark and
`finish` with the default scope. Without a certificate, use `VISUAL` mode and check the form with
`validateValues()` yourself.
