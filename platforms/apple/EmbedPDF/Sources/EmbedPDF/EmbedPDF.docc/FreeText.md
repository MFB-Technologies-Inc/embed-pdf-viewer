# Text boxes and callouts

Put typed text on a page, point at something with a callout, style single words, and build the
editor and toolbar your users type with.

A text box is a free text annotation. Create one from a ``FreeTextAnnotationDraft`` like any other
kind; <doc:Annotations> covers the calls and fields every annotation shares. A callout is the same
annotation with a line that points at something:

@Snippet(path: "EmbedPDF/Snippets/FreeText/CreateTextBoxes")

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

The three colors are easy to mix up: `color` is the border here, and a callout's line and its ending, not the text.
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

Give `box` as it is before the turn, with `rotation`. To move or resize a turned box, change `box`.
On a callout only the text box turns. The line's `from` end and its knee stay. When you turn or move a callout
that exists, `to` follows the box. In a draft, give `to` where the turned box is.

Acrobat shows a box at any angle, but straightens it when someone edits its text there, unless it's a quarter turn.

## Fonts

`fontFamily` takes the 14 standard PDF fonts, by these exact names. Every PDF app has them, so
nothing is embedded in the file. The engine draws them with faces of its own, so a box looks the same on every device.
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
<doc:AnnotationTools> shows for a style panel. A box from another app can have a font that isn't one of them. It keeps that
font until you change `fontFamily`, so show the name as the current choice and don't offer it for other boxes.

> Important: You can't add a font. The standard ones draw Western European text only: English, French,
> German, Spanish and their neighbors, with `€` and curly quotes. Hebrew, Arabic, Greek, Cyrillic,
> Chinese, Japanese, Thai, emoji, and letters such as `ł`, `ő` and `ế` draw as empty boxes. The write
> succeeds and nothing reports it. `contents` keeps the right characters, so check the text before
> you create the box if your users write in those scripts.

If you need such text on the page, draw it yourself and place the picture as a stamp, which
<doc:Stamps> covers. The cost is that nobody can edit it as text afterward.

These follow from the same limit:

- The viewer has no call for the fonts a document uses, or whether their license allows new text.
- `fontFamily` can't name a font the document embeds, but the `family` of a rich text run can, when it's a TrueType
  or OpenType font. It's used only if its license flags allow editing, it still has its Unicode character table, which many PDFs
  leave out, and it has every character of the text that asks for it. Otherwise that text is drawn in
  Helvetica, and no call tells you. Give the font's family name, such as `Roboto`, not `Roboto-Regular`. Type 1, CFF and
  Type 3 fonts, and fonts the PDF only names, never work.
- Most PDFs embed only the characters they use. A box in such a font keeps it while it has every character of the new
  text. One it lacks sends the whole text to Helvetica, though `fontFamily` still reads the old name.
- A bold or italic run in an embedded font needs the bold or italic face in the PDF too. When only the regular one is
  there, the run draws regular.
- A run whose `family` the engine doesn't know throws no error. It keeps the name and draws in
  Helvetica, with its weight and slant.
- New text is drawn without kerning or ligatures, as Acrobat draws annotation text, and you can't turn them on.
- A typed name can become a signature's mark, but only in one of the 14 fonts: store it as a `.text` mark, as
  <doc:Signatures> does for initials. For a handwriting font, draw the name in your app and pass the image to
  ``SignatureCapability`` as a ``SignatureMark``.

The pages of a PDF are a separate matter. Text in an embedded font of any script renders. When a PDF
only names a font, the engine substitutes one the system has: on macOS, a page naming `STSong-Light`
drew its Chinese text. iOS ships other fonts, so try your own documents on a device. When such text stays blank, the fix is
in the PDF: embed the fonts where it's made, because your app can't add one.

## Callouts

``AnnotationCalloutLine`` is `.straight(from:to:)` or `.kneed(from:knee:to:)`. `from` is the point it
points at, and `to` is where the line meets the box. `lineEnding` draws an arrow or another mark at
`from`; <doc:Annotations> lists the endings.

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

`contents` always reads back as the plain text, with a `\n` between paragraphs. Every text box you
read has rich text: one written plain has one unstyled run per line. `fontFamily` and `fontSize` read the body's, so a run
with a font of its own shows it only here.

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

A key that isn't in the table, such as `bold`, is dropped without an error.

The body, and a paragraph's `properties`, also take `align` (`left`, `center`, `right`, `justify`) and
`dir` (`ltr`, `rtl`). You rarely write a `body`, because `fontFamily`, `fontSize`, `fontColor` and
`textAlign` set the same style. When a draft gives both, the member wins over the body.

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

The engine keeps the state of a text edit, and your app supplies the editor. No view in `EmbedPDFUI`
draws one, `PDFReaderView` included. Listen for `.editingChanged` on ``AnnotationCapability/events``:
show an editor over the annotation it names, and take the editor down when it names none.

@Snippet(path: "EmbedPDF/Snippets/Annotations/EditFreeText")

An edit starts in one of two ways:

- The user places a box with the `freeText` tool. The engine begins the edit itself, so a reader
  that offers this tool needs an editor, or the user gets an empty box and nowhere to type.
- Your app calls ``AnnotationDraftsCapability/beginTextEdit(_:)``, from a button for the selected
  annotation, say. A double tap in the reader zooms and never starts an edit.

> Important: Placing a box in an `EmbedPDFUI` reader with a quick tap can end the edit as soon as it
> starts, because the reader can pass such a tap to the engine twice. The empty box stays, selected.
> Keep a button that calls ``AnnotationDraftsCapability/beginTextEdit(_:)`` for the selected
> annotation, as the snippet does. Dragging out the box, or a slightly longer press, keeps the edit
> open.

Send the whole text to ``AnnotationDraftsCapability/draftContents(_:of:)`` on each keystroke. The
annotation takes it at once, and the engine writes it after a 250 ms pause in typing or when the edit
ends. A format on selected letters waits with it. A save, an export or any other change writes it first, so you never have
to wait for the pause. ``AnnotationDraftsCapability/endTextEdit()`` ends it, and so does any tap that reaches the page,
inside the box or outside it.

That's why the snippet lays its editor over the whole reader and not in the page overlay, whose taps
go on to the page too: there, tapping to move the cursor would close the editor. In a
`StageReaderView` of your own you can keep the editor in the overlay and claim its taps with
`overlayTakesTap`.

> Important: `draftContents` replaces the text as plain text. The next keystroke you send drops the
> styling of single words, including styling the box had before the edit. A format on the whole box
> stays. Style a range once the typing is done, or write styled text with
> ``AnnotationCapability/update(_:_:history:)-(AnnotationRef,AnnotationPatch,Bool)`` and the `richText`
> of a ``FreeTextAnnotationPatch``.

> Note: The page image still draws the annotation while it's edited, so give the editor an opaque
> background. The editor in the snippet uses the system font at its own size, not the annotation's.

A view that appears during an edit asks ``AnnotationDraftsCapability/editingRef()`` which box it is.

This gives a text view the box's font, size and color, and turns what the user styled in it into rich text:

@Snippet(path: "EmbedPDF/Snippets/FreeText/SaveStyledTyping")

The text looks close to the page, not the same. The system's fonts are other faces than the engine's, and no call tells
where the engine breaks lines, so widths and breaks can change when the page draws again. And without `draftContents`,
nothing is in the document until `save` has run: a save of the PDF before that misses the typing.

## Build a formatting toolbar

``AnnotationSelectionCapability/toggle(_:)`` turns bold, italic or underline on and off, and
``AnnotationSelectionCapability/update(_:)-(AnnotationPatch)`` sets the size, color or font. Both act
on whatever is selected. ``AnnotationSelectionCapability/props()`` tells the buttons what to show:

@Snippet(path: "EmbedPDF/Snippets/FreeText/FormatText")

| What's selected | What a format changes |
|---|---|
| One or more text boxes | All of the text in each. Words with a style of their own take the new value too. |
| A range of letters in the box being edited | Those letters only |
| A bare cursor in the box being edited | Nothing you type next: `draftContents` sends plain text |

A property that isn't about letters, such as `opacity` or the border, changes the whole box, even with a range of letters
selected. At a bare cursor, `props()` reports the style of the letter before it, or of the first letter at the start.

For the second row, report your editor's selection with
``AnnotationDraftsCapability/setTextSelection(_:in:)``, in UTF-16 units as `NSRange` counts them. A
`UITextView` or `NSTextView` gives you the range directly. SwiftUI's `TextEditor` reports its
selection only from iOS 18 and macOS 15.

This editor does so before each format. Command-B, I and U aren't bound for you, so it binds them to its buttons:

@Snippet(path: "EmbedPDF/Snippets/FreeText/FormatWhileTyping")

The next letter typed drops the format again, as under Edit text on the page, above.

`mixed` in ``AnnotationSelectionProps`` names the properties the selection doesn't agree on, such as
`bold` for a box with one bold word. `valuesJson` still holds a value for them, so check `mixed` first
and show a neutral state. Toggling a mixed format turns it on everywhere.

A bold box reads back `helvetica-bold` as its `fontFamily`, because the standard fonts keep their bold
and italic as fonts of their own.

## How it's stored

Acrobat keeps styled text the same way, so it shows the same formatting.

For readers who know PDF: `contents` is `/Contents`, `richText` is `/RC` and `/DS`, the border color
is in `/DA`, the fill is `/C`, `calloutLine` is `/CL` and `intent` is `/IT`. `fontColor` is the color of
the rich text's body. `rotation` and the box before the turn are in `/EMBD_Metadata`, and a quarter turn is in
`/Rotate` too.
