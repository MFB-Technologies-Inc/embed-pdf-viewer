# Text boxes and callouts

Put typed text on a page, point at something with a callout, style single words, and build the
editor and toolbar your users type with.

A text box is a free text annotation. Create one from a ``FreeTextAnnotationDraft`` like any other
kind; <doc:Annotations> covers the calls and fields every annotation shares. A callout is the same
annotation with a line that points at something:

@Snippet(path: "EmbedPDF/Snippets/FreeText/CreateTextBoxes")

> Important: Keep a copy of the original PDF before editing a text box from another app.
> Changing even `opacity`, `strokeWidth` or `interiorColor` can redraw it with a different
> font. If the original font resource is missing, the engine can write Helvetica in its
> place. Don't rely on undo to recover the original appearance.
> Save the edited PDF under a different name until you've checked how the box looks.

## Fields

`box` is the only member you have to give.

| Member | What it sets | Default |
|---|---|---|
| `box` | The text box in page points, before it's turned | required |
| `contents`, `richText` | The text, plain or styled | empty |
| `fontFamily` | The font, one of the 14 names below | `helvetica` |
| `fontSize` | Points, above 0 | 12 |
| `fontColor` | The text | black |
| `color` | The border | black |
| `interiorColor` | The fill | none |
| `textAlign` | `.left`, `.center`, `.right` or `.justify` | `.left` |
| `verticalAlign` | `.top`, `.middle` or `.bottom` | `.top` |
| `strokeWidth` | The border's width; 0 draws no border | 1 |
| `borderStyle`, `dashArray`, `cloudyIntensity` | A dashed border, as on <doc:Annotations>. A cloudy one is saved in the PDF but drawn solid | solid |
| `rotation` | Degrees clockwise about the middle of the box | none |
| `calloutLine`, `lineEnding` | A callout's line, and what's drawn at the end that points | none |

When you read a box from another app, keep the three colors separate. Use `fontColor` for
the letters, `interiorColor` for the fill and `color` for the border, callout line and ending.
`opacity` fades the border, the fill and the text together.

### Where the text sits

Text starts twice the border's width inside the box on every side, so a 1-point border leaves 2
points. Lines wrap at the box, and text that doesn't fit is cut off. Nothing grows the box or reports
the cut, so give a box room for what your user may type.

`.justify` is kept only in the rich text, because PDF's own alignment entry has no such value. An app
that reads just the plain text shows the box left-aligned. `verticalAlign` is the engine's own field
too: another app shows the box as the engine drew it, and may move the text to the top when it draws
the box again.

### Turned boxes

A box added on a turned page can already have a `rotation` of 90, 180 or 270 degrees.
Give `box` as it is before the turn, with `rotation`. To move or resize a turned box, change `box`.
On a callout only the text box turns. The line's `from` end and its knee stay. When you turn or move a callout
that exists, `to` follows the box. In a draft, give `to` where the turned box is.

Acrobat shows a box at any angle, but straightens it when someone edits its text there, unless it's a quarter turn.

## Fonts

For new boxes, `fontFamily` takes the 14 standard PDF fonts by these exact names. The engine
uses built-in faces without embedding their font programs.
Form fields take the same names; <doc:BuildingForms> shows where.

| Family | Names |
|---|---|
| Helvetica | `helvetica`, `helvetica-bold`, `helvetica-oblique`, `helvetica-bold-oblique` |
| Times | `times-roman`, `times-bold`, `times-italic`, `times-bold-italic` |
| Courier | `courier`, `courier-bold`, `courier-oblique`, `courier-bold-oblique` |
| Symbols | `symbol`, `zapf-dingbats` |

Any other name, `Helvetica` with a capital included, throws ``PDFError/Code/invalidInput``: "is not a
standard font and this host has no font registry". There's no call that lists the names. For a font
menu, take them from the table, or read the `options` of the `fontFamily` property as
<doc:AnnotationTools> shows for a style panel. Show an imported font as the current choice
if it has a name. Leave `fontFamily` out of updates unless you want to switch to a standard font.

> Important: You can't set how much of a font to embed. The standard Latin fonts
> cover Western European text, including `€` and curly quotes. Hebrew, Arabic, Greek, Cyrillic,
> Chinese, Japanese, Thai, emoji and letters such as `ł`, `ő` and `ế` can appear as empty boxes.
> A successful write can still have missing characters. Swift gets no list of them, and
> `contents` keeps the original text. Check the rendered result before you save.

If you need such text on the page, draw it yourself and place the picture as a stamp, which
<doc:Stamps> covers. The cost is that nobody can edit it as text afterward.

### Use a font in the PDF

For a face such as `Roboto-Regular`, set the rich text run's `family` to `Roboto`.
The viewer can't list the document's fonts, check their licenses for you or give you font
bytes, character coverage, ascent or descent.

The engine first looks for a matching face available for editing. Swift has no font
registration API, so the engine looks in the PDF for a TrueType or OpenType program.
It can use that program if the license allows editing, its Unicode mapping survives and it
covers the requested text. Type 1, bare CFF, Type 3 and a font name alone don't supply
such a program. If only the regular face is available, a bold or italic request can still
draw regular.

Many PDFs embed just the characters they use. If the text needs another character, the
engine can substitute a standard face even though the stored family name hasn't changed.
For a standard substitute, Times New Roman maps to Times, Courier New to Courier and Arial
to Helvetica. An unrecognized family falls back to Helvetica without an error. The engine
requests the corresponding bold and italic variant where available. If no face covers a
character, check for a missing glyph in the result.

- New text is drawn without kerning or ligatures, as Acrobat draws annotation text, and you can't turn them on.
- A typed name can become a signature's mark, but only in one of the 14 fonts: store it as a `.text` mark, as
  <doc:Signatures> does for initials. For a handwriting font, draw the name in your app and pass the image to
  ``SignatureCapability`` as a ``SignatureMark``.

### Check existing page text

An embedded font supplies its own glyphs. For ordinary Western page text in Helvetica,
Times or Courier without an embedded font, the engine uses built-in faces on every device. No installed copy
is needed. For other names and for Chinese, Japanese or Korean text, the engine can ask
the system. The available fonts differ between macOS and iOS. Test on a device.

If the PDF doesn't identify the character set, even an installed font may not help. A
built-in substitute can cover Western text when no installed face matches. Other characters
can be blank. Have the PDF producer embed the fonts if text is missing.

For horizontal text with widths in the PDF, the engine can center narrow substitute glyphs
or squeeze wide ones to keep the line in place. It skips that adjustment for standard font
names, the generic built-in substitute and an exact match.

## Callouts

``AnnotationCalloutLine`` is `.straight(from:to:)` or `.kneed(from:knee:to:)`. `from` is the point it
points at, and `to` is where the line meets the box. `lineEnding` draws an arrow or another mark at
`from`; <doc:Annotations> lists the endings.

In the PDF, `/Rect` encloses the callout and `/RD` locates the text box inside it.
`box` stays the text box. ``AnnotationInfo/rect`` takes in the line and its arrow as well. When you
move `box`, the line's `to` end follows it and `from` keeps pointing at the same spot.

A draft with a `calloutLine` gets the callout intent by itself. In a patch the two have to agree:

| To do this | Set in ``FreeTextAnnotationPatch`` |
|---|---|
| Move the line | `calloutLine` |
| Give a plain box a line | `intent: .value(.freeTextCallout)` and `calloutLine` |
| Make a callout a plain box | `intent: .value(.freeText)`, `calloutLine: .null` and `lineEnding: .null` |

A line without the callout intent throws ``PDFError/Code/invalidInput``. A box another app made as a typewriter reads the
intent `free-text-typewriter` and keeps it. You can't create one.

## Styled text

``AnnotationRichText`` holds paragraphs of runs. A run is a stretch of text, and its `style` names only
what differs from the body, the style of the whole box:

@Snippet(path: "EmbedPDF/Snippets/FreeText/StyledText")

Use `\n` in `contents` to start a new line. The engine also accepts `\r` and `\r\n` and reads them
back as `\n`. Normalize line breaks before comparing a draft with the saved text. The PDF stores
`\r` in `/Contents`. Every box reads back with rich text. A plain box has one
unstyled run per line. `fontFamily` and `fontSize` describe the body. Read the runs to find
individual font changes.

A style is a `[String: JSONValue]` with these keys:

| Key | Value |
|---|---|
| `family` | `Helvetica`, `Times`, `Courier`, `Symbol` or `Zapf Dingbats`, a common name for one, such as `Arial`, `Times New Roman` or `Courier New`, or a font the PDF embeds, as under Fonts, above |
| `weight` | 100 to 900; 400 is regular and 700 is bold |
| `italic` | `true` or `false` |
| `size` | Points |
| `color` | `"#rrggbb"` |
| `decoration` | An array of `underline` and `line-through` |
| `script` | `normal`, `sub` or `super` |
| `letterSpacing` | Extra points after each character |
| `horizontalScale` | The width of the characters, 1 for normal |

Use `weight` for bold. A `bold` key in a run has no effect.

The `body` sets paragraph defaults. Override them for one paragraph in its `properties`. Both accept `align` (`left`, `center`, `right`, `justify`) and `dir` (`ltr`, `rtl`).
For spacing, use these keys in points.

| Key | What to pass |
|---|---|
| `lineHeight` | A positive line height |
| `textIndent` | The first line's indent |
| `margins` | An object with `top`, `right`, `bottom` and `left` |

You rarely need to write a `body`. In a draft, `fontFamily`, `fontSize`, `fontColor` and
`textAlign` take precedence over the corresponding body values.

### Change the text

What an update does to the styles depends on what you send:

| You send | What happens |
|---|---|
| `contents` | New plain text in the body style. Styled words lose their style. |
| `richText` without a `body` | New text and runs. The body style stays. |
| `richText` with a `body` | New text, runs and body style. Whatever the `body` leaves out goes back to its default. |
| `fontFamily`, `fontSize`, `fontColor`, `textAlign` | A new body style. A run keeps what it set itself. |
| `contents` and `richText` | They have to be the same text, or it throws ``PDFError/Code/invalidInput``. |

> Important: A `body` replaces the whole body style. `["size": .number(18)]` on a blue Times box makes
> it 18-point black Helvetica. To change one thing, use the member, `fontSize` here, and leave `body`
> out.

## Edit text on the page

To replace a plain box's text in one step, pass `FreeTextAnnotationPatch(contents: "New text")`
to `update`. To let someone type on the page, put a SwiftUI `TextEditor` over the box.
The engine tracks the edit. No view in `EmbedPDFUI` supplies an editor, even `PDFReaderView`.

> Important: Use the plain editor below only when you can discard individual word styles.
> Each `draftContents` replaces the text in the body style. For styled typing, keep the
> attributed text in your app and use the styled example below instead.

An edit starts in one of two ways:

- With the default settings, the user places a box with the `freeText` tool. The engine begins the edit itself, so a reader
  that offers this tool needs an editor, or the user gets an empty box and nowhere to type.
- Your app calls ``AnnotationDraftsCapability/beginTextEdit(_:)``, from a button for the selected
  annotation, say. Check `editingRef()` before assuming the edit started. A double tap in the reader zooms and never starts an edit.

> Important: Placing a box in an `EmbedPDFUI` reader with a quick tap can end the edit as soon as it
> starts, because the reader can pass such a tap to the engine twice. The empty box stays, selected.
> Keep a button that calls ``AnnotationDraftsCapability/beginTextEdit(_:)`` for the selected
> annotation, as the snippet does. Dragging out the box, or a slightly longer press, keeps the edit
> open.

Import `EmbedPDF`, `EmbedPDFUI` and `SwiftUI`. The next three excerpts come from
`Snippets/Annotations/EditFreeText.swift`. Use the complete file for the reader screen, editor,
submission and recovery methods. The excerpts show how they fit together.

Create one store with `try await TextDrafts(session: session)` for each ready reader session. Keep
it in your document model while the document is open, including when you switch tabs.

The store records each revision before sending it to
``AnnotationDraftsCapability/draftContents(_:of:)``. While one call runs, it keeps only
the newest waiting text for each box. `drain()` sends one revision at a time and checks
that the same box is still being edited before each call. The document owns the task so
closing the view can't cancel a submission.

@Snippet(path: "EmbedPDF/Snippets/Annotations/EditFreeText", slice: "store")

The editor uses that binding to show what you type immediately. Put `FreeTextReaderScreen`
at the document root with the store and the same reader model. Its view task follows
`.editingChanged` on ``AnnotationCapability/events``. Retry refreshes the annotations
and reads the active box again.

@Snippet(path: "EmbedPDF/Snippets/Annotations/EditFreeText", slice: "reader")

The recovery area stays visible outside the editor. Keep the root mounted to receive
`.writeFailed` even after the editor closes.

Reopen a box to compare its text with the draft. Use My Draft checks the current box, its
formatting, permission to edit and the draft revision before submitting. Confirm Text checks a
match without sending plain text again. A changed box requires another comparison.

`submit` blocks a second operation, locks the reader and releases the lock in `defer`. The check
and write are separate calls. Keep other writers from changing the box during submission.

@Snippet(path: "EmbedPDF/Snippets/Annotations/EditFreeText", slice: "recovery")

The engine writes submitted text after a 250 ms pause or when the edit ends. A format on
selected letters waits with it. Saving, exporting or making another change flushes submitted
text first. A page tap can end editing before your app sends the last revision.

Before saving, finish editing and require `!store.busy && store.drafts.isEmpty`. Done calls
``AnnotationDraftsCapability/endTextEdit()`` and checks that the box still exists, has no pending
change and contains the submitted text. It removes only the revision it checked.

If a box has gone away, open the draft list. You can copy the text, but copying leaves the draft
unconfirmed. To save without submitting a draft, end the edit, wait for typing to finish and
choose Keep Separately From the PDF for that draft. This doesn't undo text already sent to the
engine. Tell the user which drafts the PDF leaves out. Save both `drafts` and `setAside` in your
app before closing the document. Read the target again when you reopen the file.

Any tap that reaches the page ends the edit, inside the box or outside it.

That's why the snippet lays its editor over the whole reader and not in the page overlay, whose taps
go on to the page too: there, tapping to move the cursor would close the editor. In a
`StageReaderView` of your own you can keep the editor in the overlay and claim its taps with
`overlayTakesTap`.

A whole-box format stays when you type. A format applied to selected letters is lost the
next time you send plain text, so apply it after the last keystroke.

> Note: The page image still draws the annotation while it's edited, so give the editor an opaque
> background. The editor in the snippet uses the system font at its own size, not the annotation's.

A view that appears during an edit asks ``AnnotationDraftsCapability/editingRef()`` which box it is.

### Save styled typing

> Important: Keep the user's attributed text outside the editor view. Ending the edit can
> dismiss the view before the write succeeds. Keep that draft on failure or cancellation.
> Read the box again before retrying so you can reconcile changes that arrived meanwhile.
> If typing continued during the write, keep the newer draft too.

Start with a plain box. Create `StyledBox` with a ref from the same document as its
annotation capability. Keep both with that reader session and read the box again if the
session changes. Run `save(_:)` from your document model and show its result or error.

Use a `StyledBox` for one editing session. After a successful save, create another `StyledBox`
from the same ref before starting the next edit. If the save fails, keep the attributed draft and
compare it with a fresh read before trying again.

The sample matches the box's alignment, size, color and approximate font.
It writes bold, italic, underline and color changes with the `richText` of a
``FreeTextAnnotationPatch`` through ``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)``.
Preserve any other run styles yourself before using this on already styled text.

@Snippet(path: "EmbedPDF/Snippets/FreeText/SaveStyledTyping")

Check `lockedContents` separately. `canUpdate` alone doesn't tell you whether the user
can edit the text. The example requires both update rights and unlocked contents.
Serialize saves for a box. Compare the returned runs with what you intended before releasing
the matching draft. The check before `update` can't prevent another writer changing the box
during the call. Without `draftContents` the PDF misses this typing until the update succeeds.
System fonts can differ from the page fonts, and no call gives you the engine's line breaks.

## Build a formatting toolbar

``AnnotationSelectionCapability/toggle(_:)`` changes bold, italic or underline and throws
on a refused change. ``AnnotationSelectionCapability/update(_:)-(AnnotationPatch)`` sets
the size, color or font and returns a batch result. Show each entry in `failed` with its
annotation ref and error.

Both calls act on the current selection. Keep it fixed while submitting a change. Retain
one `FormatSubmission` per session in the document model so closing the toolbar doesn't
cancel the write. This toolbar formats whole boxes and disables itself during typing and
submission. It reads ``AnnotationSelectionCapability/props()`` again after success or
failure. Check the current style before retrying a toggle.

@Snippet(path: "EmbedPDF/Snippets/FreeText/FormatText")

| What's selected | What a format changes |
|---|---|
| One or more text boxes | All of the text in each. Words with a style of their own take the new value too. |
| A range of letters in the box being edited | Those letters only |
| A bare cursor in the box being edited | Nothing you type next: `draftContents` sends plain text |

A property that isn't about letters, such as `opacity` or the border, changes the whole box, even with a range of letters
selected. At a bare cursor, `props()` can show an active format even though typing will be plain.
It normally reads the preceding letter or the first at the start. Disable range formatting buttons
when the selection is empty.

For the second row, report your editor's selection with
``AnnotationDraftsCapability/setTextSelection(_:in:)``, in UTF-16 units as `NSRange` counts them. A
`UITextView` or `NSTextView` gives you the range directly. SwiftUI's `TextEditor` reports its
selection only from iOS 18 and macOS 15.

Use this example when the user finishes typing before formatting words. Keep the warning visible
while the editor is open. Each subsequent keystroke sends plain text and removes individual word
styles. For an editor that preserves those styles as the user types, use Save styled typing above.

On iOS 18 or macOS 15 and later, replace the return expression in `editor(for:)` with the
following. Keep the editor inside the view keyed by `ObjectIdentifier(store)` so a box
with the same reference in another document starts with a fresh selection.

```swift
return FormattingEditor(
  annotations: store.annotations, box: box, text: store.binding(for: box),
  busy: store.busy, submit: store.format)
  .disabled(store.locked)
  .id(box.annotationRef)
```

The reader blocks page taps and the Done button during formatting. Keep other controls
from changing the box or selection too. The editor rechecks the box, selection and text
before toggling. These calls aren't atomic. A change between calls can apply a format to
whole boxes. The buttons also bind Command-B, Command-I and Command-U.

@Snippet(path: "EmbedPDF/Snippets/FreeText/FormatWhileTyping")

`mixed` in ``AnnotationSelectionProps`` names the properties the selection doesn't agree on, such as
`bold` for a box with one bold word. `valuesJson` still holds a value for them, so check `mixed` first
and show a neutral state. Toggling a mixed format turns it on everywhere.

A bold Helvetica box reads back `helvetica-bold` as its `fontFamily`, because the standard fonts keep their bold
and italic as fonts of their own.

## How it's stored

Acrobat keeps styled text the same way, so it shows the same formatting.

For readers who know PDF: `contents` is `/Contents`, `richText` is `/RC` and `/DS`, the border color
is in `/DA`, the fill is `/C`, `calloutLine` is `/CL` and `intent` is `/IT`. `fontColor` is the color of
the rich text's body. `/EMBD_Metadata` stores `verticalAlign` as `/VerticalAlignment`, along with
`rotation` and the box before the turn. A quarter turn is in `/Rotate` too.
