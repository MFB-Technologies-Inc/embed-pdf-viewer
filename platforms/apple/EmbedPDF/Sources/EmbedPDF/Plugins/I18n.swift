public import EmbedPDFBindings

/// The viewer's startup locale, fallback for missing keys, and immediately available locale packs.
/// A `nil` startup locale uses `fallbackLocale`.
public typealias I18nSettings = EmbedPDFBindings.I18nSettings
/// Changes to the viewer's locale settings. Leave a field `nil` to keep its value. `clearLocale`
/// clears the startup locale and takes precedence over `locale`.
public typealias I18nSettingsPatch = EmbedPDFBindings.I18nSettingsPatch
import Foundation

/// Locale packs and defaults you pass to `ViewerConfig.i18n`. The startup locale defaults to
/// `fallbackLocale`, which defaults to `en`. A `loader` fetches packs listed in `lazyLocales` on
/// demand.
public typealias I18nConfig = EmbedPDFBindings.I18nConfig
/// A language's code, display name, optional direction, and translations. Use flat keys like
/// `zoom.in` and plural suffixes like `.one` and `.other`. Direction defaults to left to right.
public typealias LocalePack = EmbedPDFBindings.LocalePack
/// A locale option for your language picker. `loaded` is `true` when all its strings are available.
/// A locale with only a lazy loader displays its code until the pack arrives.
public typealias LocaleInfo = EmbedPDFBindings.LocaleInfo
/// The reading order of a locale's text, left to right or right to left.
public typealias TextDirection = EmbedPDFBindings.TextDirection
/// A string or number you pass to fill a translation's placeholder. A number named `count` also
/// selects the plural form.
public typealias I18nParam = EmbedPDFBindings.I18nParam
/// Reports when a locale becomes active or a lazy locale pack fails to load.
public typealias I18nEvent = EmbedPDFBindings.I18nEvent
/// The active locale code after a switch and the code previously active.
public typealias LocaleChangedEvent = EmbedPDFBindings.LocaleChangedEvent
/// The locale code that failed to load and the error, including the code supplied by the loader.
public typealias LocaleLoadFailure = EmbedPDFBindings.LocaleLoadFailure
/// Fetches a locale pack on demand. The viewer calls `load` on its kernel thread. Return promptly,
/// and finish the load from any thread.
public typealias LocaleLoader = EmbedPDFBindings.LocaleLoader
/// Reports the result of a lazy load. Only the first answer takes effect. Dropping the completion
/// unanswered fails the switch with `operation-failed`. If the pack has conflicting flat keys,
/// the `.localeLoadFailed` event reports `invalid-input`. A pending switch to that locale throws
/// `operation-failed`.
public typealias LocaleLoadCompletion = EmbedPDFBindings.LocaleLoadCompletion

extension LocalePack {
  /// A locale file in the web's shape (`{code, name, direction?, translations}`).
  public static func decode(json: String) throws(PDFError) -> LocalePack {
    do {
      return try localePackFromJson(json: json)
    } catch {
      throw PDFError(error)
    }
  }
}

/// The viewer's locale packs and translations. There is one per viewer and
/// it works before any document opens. Get it with `PDFViewer.i18n()`; the
/// viewer needs `ViewerConfig(i18n: I18nConfig(...))`.
public struct I18nCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> I18nSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: I18nSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  let handle: I18nHandle
  let viewer: PDFViewer

  /// The current locale, then the fallback locale, then `fallback`, then the
  /// key itself. A `.number` named `count` picks a plural form.
  public func t(_ key: String, params: [String: I18nParam] = [:], fallback: String? = nil)
    async throws(PDFError) -> String
  {
    try await bridged { try await handle.t(key: key, params: params, fallback: fallback) }
  }

  /// Returns whether the active or fallback locale has a translation for `key`.
  public func hasKey(_ key: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasKey(key: key) }
  }

  /// Returns the active locale's code, such as `en`.
  public func locale() async throws(PDFError) -> String {
    try await bridged { try await handle.locale() }
  }

  /// Returns the active locale's reading direction. A locale with no direction reads left to right.
  public func direction() async throws(PDFError) -> TextDirection {
    try await bridged { try await handle.direction() }
  }

  /// Registered packs, then lazy ones not loaded yet.
  public func locales() async throws(PDFError) -> [LocaleInfo] {
    try await bridged { try await handle.locales() }
  }

  /// Returns the pending startup locale or switch target, or `nil` when neither is pending.
  /// The target's pack can already be loaded while it waits for the fallback pack. A fetch for
  /// the fallback alone is tracked separately.
  public func loadingLocale() async throws(PDFError) -> String? {
    try await bridged { try await handle.loadingLocale() }
  }

  /// Returns once the locale is usable. Throws `not-found` for an unknown
  /// code, `operation-failed` when the pack fails to load and
  /// `operation-cancelled` when a newer call supersedes this one.
  /// Cancelling the task doesn't cancel the switch.
  public func setLocale(_ code: String) async throws(PDFError) {
    try await bridged { try await handle.setLocale(code: code) }
  }

  /// Dropping the registration keeps the pack; `unregister()` removes it.
  public func register(_ pack: LocalePack) async throws(PDFError) -> Registration {
    Registration(handle: try await bridged { try await handle.registerLocale(pack: pack) })
  }

  /// Flat keys (`"zoom.in"`); later keys win.
  public func addTranslations(_ translations: [String: String], to code: String)
    async throws(PDFError)
  {
    try await bridged { try await handle.addTranslations(code: code, translations: translations) }
  }

  /// Finishes when the viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<I18nEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: I18nEventListener where Event == I18nEvent {
  func onEvent(event: I18nEvent) {
    continuation.yield(event)
  }
}

extension PDFViewer {
  /// Get the viewer's translation capability, even before opening a document. Throws `unsupported`
  /// if you created the viewer without the i18n plugin.
  public func i18n() async throws(PDFError) -> I18nCapability {
    let handle = try await bridged { try await host.i18n() }
    return I18nCapability(handle: handle, viewer: self)
  }
}

extension LocaleLoadCompletion {
  /// Fail the load with `error`, keeping its code (see
  /// `HostFailure.init(_:)`) in `.localeLoadFailed`.
  public func fail(_ error: any Error) {
    failWith(failure: HostFailure(error))
  }
}

/// Serves lazy packs from `<code>.json` files in a bundle, in the web's
/// locale file shape. Reads off the kernel thread.
public final class BundleLocaleLoader: LocaleLoader, @unchecked Sendable {
  let bundle: Bundle
  let subdirectory: String?

  /// Look up locale resources in `bundle`, defaulting to the main bundle. Pass a relative
  /// `subdirectory` if the files are grouped in a folder.
  public init(bundle: Bundle = .main, subdirectory: String? = nil) {
    self.bundle = bundle
    self.subdirectory = subdirectory
  }

  /// Read and decode `<code>.json` as UTF-8 off the kernel thread. The completion receives the pack
  /// or the failure to find, read, or decode it.
  public func load(code: String, completion: LocaleLoadCompletion) {
    let (bundle, subdirectory) = (bundle, subdirectory)
    DispatchQueue.global(qos: .userInitiated).async {
      guard let url = bundle.url(forResource: code, withExtension: "json", subdirectory: subdirectory) else {
        completion.fail(detail: "no \(code).json in \(bundle.bundlePath)/\(subdirectory ?? "")")
        return
      }
      do {
        let json = try String(contentsOf: url, encoding: .utf8)
        completion.finish(pack: try LocalePack.decode(json: json))
      } catch {
        completion.fail(error)
      }
    }
  }
}
