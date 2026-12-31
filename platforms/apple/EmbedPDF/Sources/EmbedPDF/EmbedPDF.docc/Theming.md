# Theming

Which colors in the reader you can change, where each one is set, and what dark mode does.

SwiftUI supplies the controls and their corner shapes. The reader has no theme or corner radius
setting. Set the accent and font on the view, and choose the colors over a page through the
plugins that draw there.

Give both screens in this guide `.id(url)` where you present them. Save edits before changing files.

@Snippet(path: "EmbedPDF/Snippets/Theming/ThemeTheReader")

## Every color

| What | Default | Change it with |
|---|---|---|
| Buttons, toggles and progress | the accent color | `.tint(_:)`, or the app's accent color |
| Selected text | the accent color at 30% | the app's accent color; `tint:` on a `TextSelectionOverlay` of your own |
| Search hits | `#ffd500`, and `#ff9632` for the active one, multiplied with the page | `highlight` in ``SearchSettingsPatch``; `color:`, `activeColor:` and `blendMode:` on a `SearchHighlightOverlay` of your own |
| Behind the pages | nothing: what's under the reader shows | `.background(_:)` on the reader, which is also behind the search bar, the password prompt and messages |
| Under a page while it renders | a spinner | `pageBackground(_:)` on a `StageReaderView` of your own |
| The current thumbnail's outline | the accent color | the app's accent color; `outline:` on a `ThumbnailCell` |
| A form field's tint, edge, placeholder and typed text | no tint color for the user's own fields, `#0891b2` for one anyone fills, a color for each group, and `#1f2a44` for typed text | `fields` in ``FormSettingsPatch``; a group's color with ``FormCapability/setGroups(_:)`` |
| The box of a field being edited | white | nothing |
| Errors | red. The messages for a PDF that can't be opened and a page that can't be drawn are in the text colors | nothing |

> Important: `.tint(_:)` reaches the controls but not selected text or the thumbnail outline. Those
> draw SwiftUI's `Color.accentColor`, which comes from the `AccentColor` in your asset catalog. Set
> your brand color there and both follow, except on a Mac whose user has picked an accent color in System
> Settings: theirs wins.

For a serif face, apply `.fontDesign(.serif)` as above. The search field, password field and
Unlock button inherit your font. The search count, prompt heading and error messages set their
own text styles, such as `.headline` and `.caption`, which follow Dynamic Type.

`PDFReaderView` takes no color parameters of its own. For those marked "of your own" in the table,
compose the reader from its parts instead; the `EmbedPDFUI` article on building your own reader shows
how. The cost is that you then run the models yourself.

## Change colors while the app runs

``SearchCapability/updateSettings(_:)`` and ``FormCapability/updateSettings(_:)`` apply at once, to
every document in the viewer, and `resetSettings()` on the same capability goes back to what the
viewer started with. The colors are CSS strings: `#7c3aed`, or `rgb(124 58 237 / 0.5)`.

``PDFViewer/updateSettings(_:)`` has an `accent`, a `pageBackground` and a `pageShadow`. They're hints
for an interface you draw yourself, and no view in the package reads them. They start as `#3858e9`, `#ffffff` and
`0 6px 18px rgb(0 0 0 / 0.18)`. In your own view, treat `pageShadow` set to `"none"` as no shadow.

The search hits are multiplied with the page, which hides them on a dark or a dark scanned one. Set `blendMode` to `.normal` there, with translucent
colors so that the text shows through.

## Dark mode

The controls follow the system. The pages don't: a page is drawn with the colors in the file, so
white paper stays white, and there's no setting that inverts it. The search colors stay the same too,
because they're drawn on that paper. Form fields open a white editor in both modes.

A background behind the pages is yours to set, as in the snippet. Use one that switches with the
appearance, such as a color from your asset catalog: the search bar and messages have it behind them too,
and their text is dark in light mode.

`preferredColorScheme(_:)` on your screen keeps the controls light or dark whatever the system does, and changing it switches them at once:

@Snippet(path: "EmbedPDF/Snippets/Theming/NightButton")

## Colors saved in the PDF

A highlight, a drawing or a text box carries its color in the file, and everyone who opens the PDF
sees it. So do a redaction's fill and label, a form field's own border and background, and a stamp's colors. No theme setting touches those. Set the color a tool starts with through its defaults
(<doc:AnnotationTools>), and change an existing annotation with an update (<doc:Annotations>).

The accent color, search colors and field tints are the other kind. They're only on screen, never
saved and never in a rendered page image.
