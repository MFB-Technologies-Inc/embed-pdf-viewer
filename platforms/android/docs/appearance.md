# Colors, layout and languages

The reader takes its colors from your Material theme, its marks on the page from the plugins'
settings, and its words from string resources. This guide says which is which, and what you can't
change. A theme restyles [`PdfReader`](compose-reader.md#use-the-ready-made-reader). To change which
controls it has or where they sit, [compose the pieces](compose-reader.md#compose-the-pieces)
instead.

## Set the theme

Wrap the reader in your `MaterialTheme` and a `Surface`. The reader has no background of its own, so
the area around the pages shows whatever is behind it. The `Surface` also sets the color of text and
icons. Without one they're black, which disappears on a dark screen. A `Scaffold` does the same job.

<!-- sample: Appearance.kt#theme -->
```kotlin
val colors = if (isSystemInDarkTheme()) {
    darkColorScheme(primary = Color(0xFF80CBC4))
} else {
    lightColorScheme(primary = Color(0xFF00696D))
}
MaterialTheme(colorScheme = colors) {
    Surface(Modifier.fillMaxSize()) { PdfReader(model) }
}
```

The Material colors in use are these:

| Color | Where |
|---|---|
| `primary` | selected text, at 30%, and the outline of the current thumbnail |
| `surfaceVariant` | the background of a thumbnail |
| `onSurfaceVariant` | notes and secondary text |
| `error` | error messages |
| the defaults of `FilterChip`, text fields, buttons, dialogs and the bottom sheet | the tool picker, the search bar, and the rest of the controls |

Fonts and shapes come from the theme too, for the controls. Text in the PDF keeps the document's
fonts. While someone types in a form field, it shows in the device's default font.

## Change the colors on the page

Marks over the page have settings of their own, which the theme doesn't touch:

| Mark | Setting | Default |
|---|---|---|
| Search hit | `SearchHighlightPatch.color` | `#ffd500` |
| Active search hit | `SearchHighlightPatch.activeColor` | `#ff9632` |
| How hits mix with the page | `SearchHighlightPatch.blendMode` | multiply |
| Tint of a form field anyone may fill in | `FormFieldSettingsPatch.anyoneTintColor` | `#0891b2` |
| Tint of the other fields in no group | `FormFieldSettingsPatch.tintColor` | none |
| Strength of that tint | `FormFieldSettingsPatch.tint` | `0.16`, and `0` for none |
| Edge of a required field that's still empty | `FormFieldSettingsPatch.required` | none |
| Text while you type in a field | `FormFieldSettingsPatch.color` | `#1f2a44` |
| Placeholder of an empty field | `FormFieldSettingsPatch.placeholder` | `rgb(31 42 68 / 0.55)` |

> Important: Below API 29 a search hit covers the word it found with the default settings, because
> Compose can't multiply there and paints the plain color. Only `NORMAL`, `SCREEN`, `OVERLAY`, `DARKEN` and
> `LIGHTEN` work on those versions. Set `DARKEN`, as the sample does: dark text stays readable under it.

Set them when a document is ready, and again whenever they should change. They apply to
every open document, and at once, except the three tints: a form that's on screen keeps its old ones until
you call `refresh()` on its form. In this reader, your app says with `darkPages` whether the document has dark
pages:

<!-- sample: Appearance.kt#change-colors -->
```kotlin
val phase by model.phase.collectAsState()
val session = (phase as? PdfReaderModel.Phase.Ready)?.session
LaunchedEffect(session, darkPages) {
    if (session == null) return@LaunchedEffect
    try {
        if (session.search != null) {
            val highlight = SearchHighlightPatch(
                color = if (darkPages) "#1a73e8" else "#ffd500",
                activeColor = if (darkPages) "#d93025" else "#ff9632",
                // Darken works on every Android version, but can't show a hit on a black page.
                blendMode = if (darkPages) SearchBlendMode.SCREEN else SearchBlendMode.DARKEN,
            )
            session.viewer.search(session.document).updateSettings(SearchSettingsPatch(highlight = highlight))
        }
        if (session.form != null) {
            val fields = FormFieldSettingsPatch(required = "#d93025") // no edge unless you give one
            session.viewer.form(session.document).updateSettings(FormSettingsPatch(fields = fields))
        }
    } catch (e: PdfException) {
        Log.w("Reader", e.detail) // the document closed, say
    }
}
PdfReader(model, Modifier.fillMaxSize())
```

A color is CSS text: `#rgb`, `#rrggbb` or `#rrggbbaa`, `rgb()`, or a basic name. In a layout of your
own, `TextSelectionOverlay` takes a `tint`, and `SearchHighlightOverlay` takes `color`, `activeColor`
and `blendMode`.

A few settings exist and draw nothing here. The viewer's `accent`, `pageBackground` and `pageShadow`,
and the form's `background` and `focus.color`, have no effect in the Compose reader. A field you're
typing in is always white. For a page shadow, use `pageOverlay`. It
sits on top of the page, so draw outside the page's bounds, in the room that
[`pageFrame`](viewing.md#choose-a-layout) makes.

### Colors saved in the PDF

The color of an annotation is part of the annotation. It's saved in the file, other people see it,
and no theme changes it. Set it with [the tool's defaults](annotations.md) before the user draws.

## Support dark mode

Give `MaterialTheme` a dark color scheme and keep the `Surface`. The controls and the area around the
pages follow. The pages don't: a PDF's page is drawn as the file says, usually black on white, and
there's no setting that inverts it. Hits on a white page are easiest to see in the default colors, so
only change them for documents with dark pages. Those need another `blendMode` too, as in the sample
above: the default multiplies, and black stays black.

## Fit the screen

The reader goes by the width of your app's window, so it follows split screen, folding and rotation.
It doesn't measure the space you give it: in a narrow pane of a wide window, panels still open
beside the pages.

| Window width | Panels |
|---|---|
| 600 dp or more | beside the pages, 320 dp wide, at the start edge |
| under 600 dp | in a bottom sheet, with 480 dp of content. Swipe it down or tap outside to close it |

The limit and the sizes are fixed. One panel is open at a time. In the bottom sheet, a tap on a
bookmark or a thumbnail closes it, so the page shows. For another limit, or a third layout for very
wide screens, compose the pieces and choose with `BoxWithConstraints`. `OutlinePanel` and
`ThumbnailStrip` fit in a `ModalBottomSheet` of your own: give the panel a height, and hide the sheet
in its callback.

### Keep clear of the system bars

The reader adds no padding for the status bar, the navigation bar, a cutout or the keyboard. From
Android 15 an app that targets API 35 draws behind them, so pad it:

<!-- sample: Appearance.kt#insets -->
```kotlin
PdfReader(model, Modifier.fillMaxSize().safeDrawingPadding())
```

`safeDrawingPadding` includes the keyboard, so the reader ends above it. The reader doesn't scroll to
the field being typed in when the keyboard comes up, though, so a field near the bottom can end up out
of view. Scrolling to it keeps the edit going. In a `Scaffold`, give the reader its content padding
instead: `Modifier.padding(padding).consumeWindowInsets(padding).imePadding()`.

## Choose the languages

Words come from three places:

| Words | Where they live | Follows |
|---|---|---|
| The reader's controls, panels and TalkBack labels, and its messages for a file or page that won't open | string resources, in English only | the app's language |
| The reason a password, search, tool, undo, bookmark or attachment action failed | the library, in English | nothing: you can't translate it in `PdfReader` |
| Names of commands, tools and history steps | the i18n plugin | `setLocale` |

### Translate the reader

Apart from those reasons, every string of the reader is a resource whose name starts with `embedpdf_`.
Give one the same name in your app and yours wins. To add a language, copy the
[strings you need][strings] into that language's folder:

[strings]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/research/multi-platform-rust-core-impl-plugins/platforms/android/embedpdf/compose/src/main/res/values/strings.xml

```xml
<!-- app/src/main/res/values-de/strings.xml -->
<resources>
    <string name="embedpdf_search">Suchen</string>
</resources>
```

The names can change in an update, so check them when you take one. The built-in tool names cover
pointer, pan, ink, highlight and note. Any other tool shows its id until you pass a `toolLabel`.

### Translate the commands

The i18n plugin comes with the standard commands' names in English (`en`), Dutch (`nl`), German (`de`),
French (`fr`), Spanish (`es`), Simplified Chinese (`zh-CN`), Swedish (`sv`) and Japanese (`ja`). A pack for a
dialect reads the same names, so `nl-BE` is in Dutch. `zh-TW` and `zh-HK` are Traditional Chinese and don't
read the Simplified ones. You choose which languages to offer, and add your own words:

<!-- sample: Appearance.kt#i18n-config -->
```kotlin
// The languages the app offers. An empty pack still gets the package's own command labels.
val packs = listOf(
    LocalePack(code = "en", name = "English", translations = mapOf("app.pages.one" to "{count} page", "app.pages.other" to "{count} pages")),
    LocalePack(code = "de", name = "Deutsch", translations = emptyMap()),
)
val onDemand = listOf("ar") // read from assets/embedpdf/locales/ar.json when first chosen
val offered = packs.map { it.code } + onDemand
// There's no helper that matches languages: here the language alone decides.
val locales = context.resources.configuration.locales
val device = List(locales.size()) { locales[it].language }.firstOrNull { it in offered }
val config = ViewerConfigBuilder()
    .i18n(
        I18nConfig(
            locale = device ?: "en",
            fallbackLocale = "en",
            locales = packs,
            lazyLocales = onDemand,
            loader = AssetLocaleLoader(context.assets),
        ),
    )
    .commands()
    .build()
```

For Chinese, `language` is only `zh`, which doesn't match a `zh-CN` pack: compare the region or the script as well.

A language has to be registered before `setLocale` can switch to it, a built-in one too. An empty
`LocalePack` is enough. A language in `lazyLocales` loads when it's first chosen, with the plugin's
loader. `AssetLocaleLoader` reads `assets/embedpdf/locales/<code>.json`:

```json
{
  "code": "ar",
  "name": "العربية",
  "direction": "rtl",
  "translations": {
    "app": { "pages": { "one": "صفحة واحدة", "other": "{count} صفحة" } }
  }
}
```

The file's `code` has to be the one in `lazyLocales`. With another one, such as `ar-EG` in `ar.json`,
`setLocale("ar")` waits until another `setLocale` replaces it, and no event reports it.

In code the keys are flat, with dots. In the file they can be nested. `t` looks in the current
language, then in the fallback one, with your words before the package's in each. When neither has the
key, it returns your `fallback`, or the key itself. Braces take a
parameter, and a number called `count` picks the plural form:

<!-- sample: Appearance.kt#add-translations -->
```kotlin
val i18n = viewer.i18n()
i18n.addTranslations(
    mapOf(
        "Read aloud" to "Vorlesen", // the labelKey of a command of your own
        "commands.zoom.fitWidth" to "Ganze Breite", // in place of the package's own
    ),
    code = "de",
)
println(i18n.t("app.pages", params = mapOf("count" to I18nParamNumber(3.0)))) // "3 pages"
```

The keys of the built-in names follow the commands' ids: `page:next` is `commands.page.next`, and `tool:ink` is `commands.tool.ink`. Five
don't match word for word: `commands.zoom.fitWidth`, `commands.zoom.fitPage`, `commands.view.rotateClockwise`,
`commands.view.rotateCounterclockwise` and `commands.annotation.disarmStamp`. A translator can start from
[the package's `en.json`][command strings], which has them all.

[command strings]: https://github.com/MFB-Technologies-Inc/embed-pdf-viewer/blob/0.0.0-android.15/crates/plugins/i18n/src/strings/en.json

`addTranslations` also needs a registered language, and overrides the package's own words. The
sentences for [commands that can't run](commands-and-tools.md#say-why-a-command-cant-run) are English
only. Translate them under `commands.notAllowed.default`, `commands.turnedOff` and
`commands.locked.default`.

The names of history steps aren't in the packs, so the undo button says "Undo change" until you
[add them](views-without-compose.md#localize-labels-and-summaries).

The labels of a style panel aren't in the packs either. They stay English until you add the
`annotation.style.*` keys, as [Annotations](annotations.md) shows.

### Let people switch

<!-- sample: Appearance.kt#language-picker -->
```kotlin
val scope = rememberCoroutineScope()
var switches by remember { mutableIntStateOf(0) }
val languages by produceState(emptyList<LocaleInfo>(), viewer, switches) {
    value = try {
        viewer.i18n().locales()
    } catch (e: PdfException) {
        emptyList() // no i18n plugin, or the viewer closed
    }
}
Column {
    for (language in languages) {
        BasicText(
            language.name, // the bare code until a language on demand has loaded
            Modifier.clickable {
                scope.launch {
                    try {
                        viewer.i18n().setLocale(language.code)
                        switches++ // reads the list again, for the name of a language that just loaded
                    } catch (e: PdfException) {
                        // A newer choice replaced this one, or it didn't load. The old language stays.
                        if (e.code != PdfException.Code.OPERATION_CANCELLED) onError(e.detail)
                    }
                }
            },
        )
    }
}
```

This changes the i18n plugin's words only. Change the app's language along with it, or the reader's
controls stay in the old one. While a language loads,
`loadingLocale()` returns its code, and one that doesn't load leaves the current one in place. Listen
for both outcomes:

<!-- sample: Appearance.kt#language-events -->
```kotlin
val i18n = viewer.i18n()
launch {
    i18n.observeEvents().collect { event ->
        when (event) {
            is I18nEventLocaleChanged -> println("now ${event.event.locale}")
            is I18nEventLocaleLoadFailed -> println("${event.event.locale} didn't load")
        }
    }
}
```

Labels you've already read don't change by themselves. Read the commands again, as
[`rememberCommands`](commands-and-tools.md#build-a-toolbar) does.

To add one language later, call `register(pack)`. To change the fallback, use
`updateSettings(I18nSettingsPatch(...))`. Its `locales` replaces the list you configured and removes the packs you
leave out of it. Packs from `register` and languages loaded on demand stay.

### Right-to-left languages

The reader's controls mirror with Compose's layout direction, which follows the app's language. The
pages don't follow it: a PDF page looks the same in every language, and pages side by side run left to
right unless you set the stage's `direction` to `RTL` ([Choose a layout](viewing.md#choose-a-layout)).
An overlay on a page must therefore measure from the left. Use `AbsoluteAlignment` and
`absoluteOffset`, as [the selection menu](compose-reader.md#show-a-menu-for-the-selection) does.

`direction()` on the i18n capability gives the direction of its language. Nothing applies it for you.
If that language can differ from the app's, set `LocalLayoutDirection` from it.
