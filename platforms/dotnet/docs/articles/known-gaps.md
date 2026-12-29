# Known gaps

These are the places where the .NET packages stop short today, and what to do about each. The guides
mention a limit where you'd meet it; this page has the ones that decide what you can build.

## Defects to work around

- Applying redactions skips the permission check. Someone who may only comment can apply a mark, on a
  certified document too. [Ask `CanApplyAsync` first](permissions.md#applying-redactions-isnt-checked).
- A saved file can keep what you removed. `SaveMode.Rewrite` still holds a deleted page or
  attachment, or a deleted or redacted annotation or form field, when something else in the file
  refers to it, and a picture or drawing when something else lists it, such as another page.
  `ExtractAsync` and a partial insert can bring along content of the pages you left out. A rewrite
  also keeps tag titles and other text that no page shows. [When a rewrite isn't
  enough](redaction.md#when-a-rewrite-isnt-enough) says what to share instead.
- Copied pages lose links and show hidden layers. In inserted, duplicated and extracted pages, a link
  to a page that's copied later in the call, or not at all, stops working, and a layer the source hides
  is visible.
  [Insert and copy pages](document-structure.md#insert-and-copy-pages) has the details.
- One bad bookmark hides the outline. When the engine can't follow a bookmark, such as one that runs
  a script or whose page was deleted, every read that includes it throws `invalid-state`.
  [Outline](document-structure.md#outline) lists the cases.
- Field scripts that run more than once in a change. With JavaScript on, setting a field with a date
  format, for example, fails with `operation-failed` and sets nothing.
  [Run document JavaScript](actions.md#run-document-javascript) says which forms are affected.

## Fonts

The viewer has no way to register a font, set a fallback font or list the fonts it can draw with.
New text in a text box, a form field or a redaction label uses the 14 fonts every PDF reader has,
and any other `FontFamily` throws `invalid-input`. The exception is a run of rich text, which can
name [a font the PDF embeds](drawing-tools.md#style-words). Kerning and ligatures are never applied
to new text, and there's no setting for them, or for how much of a font a save puts into the PDF.

> [!IMPORTANT]
> Those fonts cover Western European text only. Hebrew, Arabic, Chinese, Japanese, Korean, Greek,
> Cyrillic, Thai and letters such as the Polish `ż` are stored correctly and drawn as empty boxes. No
> error tells you. If your users write in those scripts, check what they type, or place the text
> as a picture with a [stamp](stamps.md#place-a-picture).

New text in a box or a field that already uses an embedded font is a case of its own, since most files
embed only the letters they show. A form field keeps its font for the letters it has and draws the
others in Helvetica, in the same line. A text box moves all its text to Helvetica as soon as one letter
is missing. Many files also leave out the table that says which letters the font has, and then
Helvetica is used for everything. No error or event tells you, and the box still reads as having its
old font.

Text already in a PDF draws in any script when the file embeds its fonts, which most files do. When
it doesn't, the engine substitutes a font installed on the machine, or one of its own for Western
European text. In any other script the letters can be missing: on a Linux container with no fonts,
Chinese text that isn't embedded comes out blank. For Chinese, Japanese and Korean, install a font
for the script in your container image. Greek, Cyrillic and Hebrew can stay blank even then.

The viewer also can't list the fonts a document uses, or say whether a font's embedding license
allows new text in it. So a font picker offers the 14 names, not the document's own fonts.

Only the separate [engine reader](engine-reader.md#fonts) takes fonts of yours, when it starts. It
reads and renders, so it doesn't help with new text.

## Output

- Printing. There's no call that prints, and the `document:print` command stays hidden. Save the
  document and give the bytes to the system's print path, and ask
  `AllowsAsync(DocumentPermission.Print)` first. A document's own request to print can reach your app
  through [a handler](actions.md#handle-web-links-alerts-and-printing).
- Flattening. Nothing turns annotations or fields into page content. The `doc.download.flattened`
  permission exists, but no call uses it.
- PNG and JPEG. A render is raw pixels. [Save a picture](rendering.md#save-a-picture) has a PNG
  writer in plain .NET.
- Streamed saves. `SaveAsync` returns the whole file as a `byte[]`.
- Opening a large file in parts. A file, a stream and a URL are all read into memory before the
  document opens, so plan memory for the file's size, and more while it's being saved.
- Passwords. You can open and save a protected PDF, but no call adds, changes or removes a password.
- A redacted copy of a signed document. The rewriting save that would drop the removed content is
  refused, and the other kind keeps it. [Signed documents](redaction.md#signed-documents) has the way
  out.
- An unsaved-changes flag. [Count the edits
  yourself](opening-and-saving.md#know-when-theres-something-to-save).

## Pages

<xref:EmbedPDF.PageInfo> has a page's number, position, size and rotation. The viewer has no call
for page labels (the `iv` or `A-3` a document prints on its pages), the tab order of a page, its crop
box, or a PDF's named page templates. The [engine reader](engine-reader.md) reads the first three, and
nothing changes them.

A page draws on white, as the file says, with no dark or inverted rendering. The viewer can't switch a
PDF's optional layers on or off. It doesn't recognize text in a scanned page, so there's nothing to
search, select or redact by search.

## Editing

- Several edits as one undo step. A call that takes a list, such as deleting or copying many
  annotations, is one step, with [three exceptions](document-structure.md#what-an-undo-covers).
  Separate calls are separate steps, and you can't group them.
- Undo for everything. Metadata edits and a button's picture aren't recorded, and applying
  redactions, signing or repairing a form [clears the
  history](document-structure.md#what-an-undo-covers).
- Sync past annotations. [Sync](sync.md) doesn't carry form values, metadata or the outline, and
  changing the pages pauses it until everyone opens the saved file. The transport is yours to write,
  and so is any storage.
- Conflict checks. No write takes the version you last read. If two parts of your app edit the same
  annotation, the later write wins.
- Safe retries. Apart from an annotation's name (`Common.Nm`), no write takes an id that makes a
  second attempt harmless. After a failure you can't place, read the document before you write
  again.

## Annotations and stamps

- Drawing an annotation your own way. There's no hook that replaces how the engine draws a kind.
  Render without annotations and draw all of them, or draw yours over the page.
- Replacing the picture in a stamp, or the file in an attachment. Delete it and add a new one.
- Standard stamps. No "Approved" or "Draft" stamps ship with the packages. Import a PDF whose pages
  are your stamps, as [Stamps](stamps.md#offer-a-library) shows.
- Feedback during a gesture. The shape a tool is drawing, a stamp's ghost and the selection's handles
  aren't data you can read, and neither are the guide lines and the angle while something snaps.
  [What the packages don't draw](drawing-tools.md#what-the-packages-dont-draw)
  says how to show your own.

## Forms and signing

- Controls. The packages draw no form controls. The form tells you what goes where, and
  [your app draws them](forms-and-signatures.md#draw-your-own-controls).
- A list of what's left to fill in. No call lists it for the whole document. `GetFillItemsAsync` gives
  one page's fields, each with `CanFill`, `Required` and `Empty`, so go through the pages.
  `FocusNextAsync` can skip the filled fields, but not the optional ones.
- Dates. A field's date pattern is a string. No call formats or parses a date with it.
  [Convert the pattern](designing-forms.md#dates-and-times) to a .NET one yourself.
- XFA. The viewer never runs an XFA form. Regular fields in the same file still work.
- FDF and XFDF. Neither is read or written. Form answers and annotations travel
  [in formats of their own](import-export.md).
- Signature pad. There's no pad, no dialog and no handwriting font.
  [Collect the mark yourself](signature-workflows.md#draw-a-signature-without-a-certificate) as
  strokes or a picture. A typed name works too, in one of the 14 fonts, as [a stamp you
  keep](signature-workflows.md#keep-a-persons-signature).
- Signing without a field, facts under the signer's key and timestamps on other data. None has a call.
  [What a signing can't do on .NET](signature-workflows.md#what-a-signing-cant-do-on-net) says what
  to do instead.
- The time of signing. It comes from the machine's clock, and no option sets it.
  [A timestamp](signature-workflows.md#keep-a-signature-checkable-for-years) proves one.
- Earlier versions of a document. [`ReadRevisionAsync`](forms-and-signatures.md#see-what-changed-after-signing)
  gives the version a signature sealed. No call reads any other.
- Test certificates. No test certificate authority or timestamp service is included.
  [Test without a certificate authority](signature-workflows.md#test-without-a-certificate-authority)
  shows how to make a certificate.
- A document timestamp by itself. One is added only
  [with validation data](signature-workflows.md#keep-a-signature-checkable-for-years).
- Protection of signed documents. The engine refuses a change that a certification or a lock
  forbids, except applying redactions, and no setting turns that off.
- Qualified signatures. A verdict says whether you trust the signer, never that a certificate is
  [qualified under EU rules](forms-and-signatures.md#why-a-signer-isnt-trusted).

## Interface and hosting

- Alpine and older Linux. The native engine needs glibc 2.35 or later, and there's no build for
  musl: see [Runtimes](installing.md#runtimes).
- Views. The packages ship none. `EmbedPDF.Models` has the state behind a reader's pages, search,
  selection, tools, thumbnails, outline, attachments and undo. For everything else, such as comments,
  forms, redaction and signing, your views call the capability.
- Locked view settings. You can't stop a command from changing the layout or zoom. Leave the control
  out, or [turn the command off](commands-and-panels.md#turn-commands-off).
- Two views of one document. A document has one scroll position and zoom. For a second,
  [open the file twice](viewing.md#two-views-of-one-document).
- A plugin of your own. You can't register one. You can add
  [commands](commands-and-panels.md#add-your-own-command),
  [tools](commands-and-panels.md#make-a-tool-of-your-own),
  [action executors and a script engine](actions.md#run-or-replace-an-action), and
  [languages](commands-and-panels.md#translate-your-interface).
- A scope per document. The scope and the person belong to the viewer, so documents with different
  rights need [a viewer each](permissions.md#choose-a-scope).
- A cloud engine. The engine always runs in your process, and there's no client for a remote one.

## NativeAOT

NativeAOT publishing is supported on `linux-x64` and `linux-arm64` only. On the other runtime
identifiers, publish framework-dependent. If you publish NativeAOT there anyway, test the
published binary yourself.

`EmbedPDF.Scripting.Jint` reports trim and AOT warnings when you publish NativeAOT: IL2104 and
IL3053 for the Jint assembly, and IL2026 from some of Jint's own members. They come from Jint's .NET
interop and JSON paths, which the package never turns on, and scripts run in the native binary. An
app that needs no document JavaScript leaves the package out and publishes with no warnings.
