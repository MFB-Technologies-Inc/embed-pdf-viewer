// Install three languages, start in the device's, and add words of your own.

import EmbedPDF
import Foundation

// `en`, `de` and `fr` are among the eight languages the package has command labels in,
// so a pack only needs your own strings.
let packs = [
  LocalePack(code: "en", name: "English", translations: ["review.approve": "Approve"]),
  LocalePack(code: "de", name: "Deutsch", translations: ["review.approve": "Freigeben"]),
  LocalePack(code: "fr", name: "Français", translations: ["review.approve": "Approuver"]),
]
let device = Bundle.preferredLocalizations(
  from: packs.map(\.code), forPreferences: Locale.preferredLanguages)

let viewer = try PDFViewer(
  ViewerConfigBuilder().stage(StageConfig())
    .commands().standardCommands([.stage])
    .i18n(I18nConfig(locale: device.first ?? "en", fallbackLocale: "en", locales: packs)))
try await viewer.start()

let i18n = try await viewer.i18n()
let commands = try await viewer.commands()
do {
  let approval = try await commands.register(
    CommandDefinition(
      id: "review:approve", labelKey: "review.approve",
      handler: CommandHandler(run: { _ in print("Approved") })))

  defer { approval.unregister() }

  // snippet.switch
  for language in try await i18n.locales() {
    try await i18n.setLocale(language.code)
    let zoom = try await commands.resolve("zoom:in")
    let approve = try await commands.resolve("review:approve")
    print(language.name, zoom?.label ?? "", approve?.label ?? "")
  }
  // snippet.end

  // snippet.strings
  // A dictionary under the same key replaces the package's own word.
  try await i18n.addTranslations(
    ["commands.zoom.in": "Größer", "found.one": "{count} Treffer", "found.other": "{count} Treffer"],
    to: "de")
  try await i18n.setLocale("de")
  print(try await i18n.t("commands.zoom.in"))
  print(try await i18n.t("found", params: ["count": .number(value: 3)]))
  // snippet.end
}

try await viewer.destroy()
