# Known limits

What the package doesn't do, so you can plan around it before you build.

Each row names the article with the details, and the workaround when there is one.

## Files and output

| Limit | What to do instead |
|---|---|
| No printing | Print a saved copy with the system's print API, or an extract when the PDF's password or restrictions stop that: <doc:OpeningAndSaving> |
| No flattened copy | None. ``PageEditCapability/extract(_:)`` keeps annotations editable: <doc:Pages> |
| The whole file is in memory on open and on save, with no streaming | Close documents you aren't showing: <doc:SeveralDocuments> |
| A render is pixels on opaque white, with no image encoder | Encode the `CGImage` with ImageIO: <doc:Rendering> |
| No server engine | The engine runs on the device only: <doc:Security> |
| No call adds, changes or removes a password | None: <doc:OpeningAndSaving> |
| A thumbnail's long side is always 512 pixels | Render the page at the scale you want: <doc:Rendering> |
| A signed document refuses a `.rewrite` save | Extract the pages: <doc:Pages> |
| A redacted document can still hold some of what was removed, also after a rewrite | Delete the annotations and replies under the marks before you apply, then share an extracted copy: <doc:Redaction> |
| In some files, redacted words, pictures or drawings stay where the page no longer shows them, also in an extracted copy | Share pictures of the pages: <doc:Redaction> |
| Marking a page for redaction leaves the margins the PDF crops off, with what's in them | Share pictures of the pages: <doc:Redaction> |
| Marking search matches can miss some when another search starts meanwhile | Don't let the user search until ``RedactionCapability/markMatches(_:on:)`` returns: <doc:Redaction> |
| Marking a selection for redaction skips pages whose text isn't loaded, and on a long document returns only some of the marks | Load the text of every selected page first, then apply what ``RedactionCapability/pending(on:)`` returns: <doc:Redaction> |
| Applying redactions doesn't check the person's permissions | Ask ``RedactionCapability/canApply()`` first: <doc:Redaction> |
| Copied pages show the layers their PDF hides | Look through the result: <doc:Pages> |
| Most links from page to page break in copied pages | Test the links in the result: <doc:Pages> |
| A rewrite keeps a deleted page that an outline item, link, form field or tag still points to, and an extract or an insert can bring along pictures, drawings and words from pages you left out | Share pictures of the pages you keep: <doc:Pages> |
| A rewrite keeps some removed attachments | Extract the pages: <doc:AttachmentsAndMetadata> |

## Fonts

No call registers a font, sets a fallback, or lists the fonts a document uses. In the standard fonts, a text box
draws Western European characters. Others, Hebrew and Arabic included, become empty boxes, and nothing reports it.
New text has no kerning or ligatures, and no setting adds them.
Text in the PDF whose font isn't embedded depends on the fonts of the system, so check yours on a
device. <doc:FreeText> has the names you can use.

## Pages and viewing

Page labels, page boxes, tab order and named pages aren't exposed, and nothing converts to the PDF's own
bottom-up coordinates (<doc:Concepts>). A document has one stage, so it can't show in two independent
views. The reader has no scrollbars, no dark pages and no lock for a view setting: <doc:ViewingPages> and
<doc:Theming> say what you can change. It always draws the annotations the user may see, and it can't hand
its page pictures to a drawing layer of yours: <doc:Rendering> has the calls to draw pages yourself.

The zoom tool does nothing until you add a handler for it: <doc:ViewingPages>.

`SearchModel` searches with the default options. Use ``SearchCapability`` for the others: <doc:Text>.

## Editing

| Limit | What to do instead |
|---|---|
| Separate calls can't be joined into one undo step | <doc:UndoAndRedo> |
| Listing thousands of annotations takes seconds | List the pages you show, or read an export: <doc:Annotations> |
| No check that a value is unchanged before a write, and no operation id for a safe retry. The form import takes an `opId`, but only to name it in its events | Read again before you write: <doc:UndoAndRedo> |
| Metadata edits, a form repair and applied redactions can't be undone | <doc:UndoAndRedo> |
| An attached file's bytes and a placed stamp's picture can't be replaced | Delete it and add another: <doc:Annotations>, <doc:Stamps> |
| No way to draw an annotation yourself in place of the engine | Lay a view over the page: <doc:ViewingPages> |
| No standard stamps in the package | Import a library: <doc:Stamps> |
| No call writes a total the way a scale does | Add up the values and write the text yourself: <doc:Measurements> |
| Clearing a scale can put wrong values on measurements | Undo the scale instead: <doc:Measurements> |

## Forms and signing

`FormLayer`'s controls can't be replaced, and only its text boxes take the cursor. Some field settings
go in as JSON only, and there's no helper that turns a `Date` into a field's text: <doc:BuildingForms>.
A form on screen doesn't follow every settings change by itself, and changes to a field's box send no event:
<doc:FormsAndSignatures>.
In a checkbox field with several boxes, a tap on "No" checks "Yes", and moving values turns a checked "No" into
"Yes". Use a radio group: <doc:FormData>. Form data has no FDF or XFDF form: <doc:FormData>. XFA forms never run.

> Important: With JavaScript on, a write that runs more than one script fails with
> ``PDFError/Code/operationFailed``, and so do checking and finishing a form with a filled-in date or time field.
> <doc:FormsAndSignatures> has the details.

The package has no signature pad, no test certificate authority and no standalone document timestamp. It
doesn't read the EU or Adobe trusted lists on the device, and iOS can't list the system's root
certificates. The protection a signature gives a document can't be turned off. See <doc:Signatures>.

## Permissions and sync

The scope and the identity belong to the viewer, so a document that needs another scope needs another
viewer. There's no read-only switch: write a scope without the edit permissions (<doc:Permissions>). A
thrown ``PDFError`` has no field for the permission that was missing: only its `detail` mentions it.

Sync needs a transport, a server and a ``SyncStorage`` of your own, and it covers annotations, not form
fields or stacking order. A change to some odd annotations from other apps, such as a text box that names no
font or a highlight without its lines, can't be applied, nor can a snapshot that holds one:
<doc:SyncingAnnotations>.

## Interface

`PDFReaderView` takes no colors or layout options. It draws no outline or handles around a selected
annotation, no selection handles on text, no mark on links, and no editor for text boxes. It has no
panels for comments, styles, stamps, signatures or page organizing. The articles show the calls to build
each. Only `HistoryControls` and `AttachmentPanel` bind keys: <doc:Commands>.

VoiceOver can't read a page's text, its drawn annotations or its links. Form fields have labels.

The viewer's setup takes no tools or commands of your own, and no colors or fillable fields for forms. Register the
tools and commands, and call ``FormCapability/updateSettings(_:)``, once the viewer or document is open:
<doc:AnnotationTools>, <doc:Commands> and <doc:FormsAndSignatures>.

You can't write a plugin of your own. Commands, tools, action executors and overlays are the places to
add behavior: <doc:Concepts>.
