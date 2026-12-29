# Translations

Show commands and your own strings in the user's language, and translate the text the SwiftUI views
draw.

Text comes from two places, and each has its own way in. Command labels and your own strings go
through the i18n plugin. The SwiftUI views' words are looked up in your app's string catalog, except a few on
form fields, which come from the i18n plugin too.

## Install the languages

Register a ``LocalePack`` for each language you offer, and start in the one the device prefers:

@Snippet(path: "EmbedPDF/Snippets/Translations/TranslateCommands")

The package brings its command labels in English, Dutch, German, French, Spanish, Simplified Chinese,
Swedish and Japanese (`en`, `nl`, `de`, `fr`, `es`, `zh-CN`, `sv`, `ja`). A code matches its language,
so `nl-BE` reads the Dutch ones. Traditional Chinese (`zh-TW`, `zh-Hant`) doesn't match `zh-CN`, and needs
strings of its own.

Two tools have no label in any of them and show their id: add `commands.tool.ink-eraser` and
`commands.tool.form-button` to your packs. A tool of your own needs one too, under its id.

> Important: A language has to be registered before you can switch to it, even one of those eight.
> ``I18nCapability/setLocale(_:)`` throws ``PDFError/Code/notFound`` otherwise. A pack with an empty
> `translations` is enough.

The plugin doesn't look at the device's settings. `Bundle.preferredLocalizations(from:forPreferences:)`
picks the best of your codes, as the snippet does.

## Look up a string

``I18nCapability/t(_:params:fallback:)`` looks in the current language, your strings before the
package's, then in `fallbackLocale`. After that comes `fallback`, and last the key itself, with a line
in the log.

`{name}` in a string is a slot for a parameter, and a slot you give no value stays as it is. A
`count` parameter picks a plural form by the language's rules: `found` reads `found.one` or
`found.other`.

@Snippet(path: "EmbedPDF/Snippets/Translations/TranslateCommands", slice: "strings")

``I18nCapability/addTranslations(_:to:)`` adds strings to a registered language, or replaces the
package's under the same key. It takes flat dotted keys. For nested JSON, such as strings from your server, make a pack with
`LocalePack.decode(json:)` and register that. Strings for a language in `lazyLocales` that hasn't loaded wait, and go on top of the
file's own once it has. For a language that's in `locales` as well, add them after the file has loaded, because the file
replaces what's there. To add a whole language while the app runs, pass a ``LocalePack`` to
``I18nCapability/register(_:)``, which replaces the pack of a code you've registered before.
``Registration/unregister()`` on what it returns takes the language out again. Switch to another one first: the
current language stays the current one, with its strings gone.

The keys for command labels are `commands.zoom.in`, `commands.page.next`
and so on: `commands.`, and the id with its colon as a dot. Four are written
differently: `commands.zoom.fitWidth`, `commands.zoom.fitPage`, `commands.view.rotateClockwise` and
`commands.view.rotateCounterclockwise`. ``I18nCapability/hasKey(_:)`` says whether the current or the fallback
language has a string, without a line in the log.

### Your own commands

A command's label is the string under its id, or else under its `labelKey`. Without the i18n plugin
the `labelKey` shows as it is, which is why `labelKey: "Approve"` works in an app with one language.

> Warning: Once the plugin is installed, a `labelKey` with no string behind it isn't shown. The label is
> then the command's id, such as `review:approve`. Add the string in the fallback language at least.

## Switch the language

``I18nCapability/locales()`` lists the languages with their names, for a picker, and
``I18nCapability/setLocale(_:)`` switches. Every command label changes with it:

@Snippet(path: "EmbedPDF/Snippets/Translations/TranslateCommands", slice: "switch")

The choice isn't stored. Keep the code yourself, from ``I18nCapability/locale()``, and pass it as `locale` next time. Without a `locale` the viewer
starts in `fallbackLocale`, which is `en` unless you set it. A picker marks the row with the same code, and each language also has its
`direction` and whether it's `loaded`.

``I18nCapability/events`` yields `.localeChanged`, with the new code and the previous one, and `.localeLoadFailed`, with the code and
the error.

When someone picks a second language before the first has loaded, the first `setLocale` throws ``PDFError/Code/operationCancelled``. Ignore
that one. Cancelling the task that waits in it doesn't stop the switch.

## Load a language when it's needed

Name codes in `lazyLocales` and give the config a ``LocaleLoader``. ``BundleLocaleLoader`` reads
`<code>.json` from your bundle:

```swift
I18nConfig(
  locale: "en", fallbackLocale: "en", locales: [english],
  lazyLocales: ["de", "fr"], loader: BundleLocaleLoader(subdirectory: "Locales"))
```

```json
{
  "code": "de",
  "name": "Deutsch",
  "translations": { "review": { "approve": "Freigeben" } }
}
```

Nested objects become dotted keys, here `review.approve`. The optional `direction` is `ltr` or `rtl`, and
any other spelling of that key is ignored.
Until its file has loaded, ``I18nCapability/locales()`` gives a lazy language its code as the name, so a
picker needs `Locale.current.localizedString(forIdentifier:)` or names of your own.
`setLocale` waits for the load, and ``I18nCapability/loadingLocale()`` names the one on its way. If it
fails, the old language stays and the call throws. Call it again to try the load once more.

A viewer that starts in a lazy language shows the fallback one until the file is in. To have words on screen from the start, put the
fallback language in both `locales` and `lazyLocales`: its strings from `locales` show first, and the file's then replace them all. For any
other language in both, the ones from `locales` don't show.

A fallback language in `lazyLocales` loads at the start, and every switch waits for it. If it can't be loaded, the other languages show without it, and
a string they miss reads as its key.

> Important: The `code` in the file must be the one you listed. With `es-ES` in the file for `es`, `setLocale`
> never returns and the language doesn't change.

## Words on form fields

A field with a known purpose shows its name as the placeholder, such as "Email", and VoiceOver reads a hint on
the day of signing. A field for anyone has a label too. These come from the i18n plugin, in the same eight
languages as the command labels. Without the plugin they're in English, whatever your string catalog says. To
reword them, add `form.purposes.email` and the like, `form.hints.date-signed` and `form.anyone` to a pack.

## The SwiftUI views

`EmbedPDFUI` ships its words in English only: "Search", "Bookmarks", "Unlock" and the rest. They're
SwiftUI string literals, which SwiftUI looks up in your app, not in the package. So a string catalog
in your app translates them, with the English text as the key:

```text
"Search" = "Suchen";
"Undo" = "Widerrufen";
```

These follow the app's language, not `setLocale`. The package has no list of the strings and Xcode
doesn't extract them for you, so go through the views you show. A release can reword one, and that
word goes back to English.

The `detail` of a ``PDFError`` is always English. It's for a log; write your own message for the user
from its `code`.

## Right-to-left languages

``I18nCapability/direction()`` is `.rtl` when the pack's `dir`, or a file's `direction`, says so, and nothing in the package acts
on it. SwiftUI mirrors the controls from the app's language by itself. If the user picks a language in
your app instead, set the `layoutDirection` environment value from it.

Pages never mirror: their coordinates start at the top left in every language. Whether a document's
pages run right to left is a stage setting (<doc:ViewingPages>).
