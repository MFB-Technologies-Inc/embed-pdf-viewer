package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_plugin_i18n.I18nEventListener
import uniffi.epdf_plugin_i18n.I18nHandle
import uniffi.epdf_plugin_i18n.localePackFromJson

/**
 * The i18n plugin's settings, from [I18nCapability.settings]: the startup
 * `locale` (`null` starts in `fallbackLocale`), the `fallbackLocale` tried
 * when a key is missing from the current locale, and the `locales` available
 * at once.
 */
public typealias I18nSettings = uniffi.epdf_plugin_i18n.I18nSettings
/**
 * A change to [I18nSettings] for [I18nCapability.updateSettings]. A `null`
 * field stays as it is; `clearLocale` unsets the startup locale and wins over
 * `locale`. `locales` replaces the configured list: a pack left out of it is removed,
 * while one from [I18nCapability.register] or a lazy one stays. To add one, use [I18nCapability.register].
 */
public typealias I18nSettingsPatch = uniffi.epdf_plugin_i18n.I18nSettingsPatch
/**
 * The i18n plugin's config, for [ViewerConfigBuilder.i18n].
 *
 * `locale` is the startup locale and may name a lazy pack; it defaults to
 * `fallbackLocale`, which defaults to `en`. `locales` are available at once.
 * `lazyLocales` are the codes `loader` serves the first time the app switches
 * to one; [AssetLocaleLoader] serves them from an app's assets.
 */
public typealias I18nConfig = uniffi.epdf_plugin_i18n.I18nConfig
/**
 * One locale's strings: its BCP 47 `code` (`en`, `zh-Hans`), native display
 * `name`, text direction `dir` (`null` reads as left to right) and flat
 * `translations`.
 *
 * Keys are flat: `zoom.in`, with plural forms as `key.one` and `key.other`. A
 * value fills `{name}` slots from the parameters you pass to
 * [I18nCapability.t]. `LocalePack.decode` reads one from a locale file.
 */
public typealias LocalePack = uniffi.epdf_plugin_i18n.LocalePack
/**
 * A locale as a language switcher sees it, from [I18nCapability.locales]:
 * its `code`, display `name` (the bare code until a lazy pack has loaded),
 * text `direction`, and whether its strings are `loaded`.
 */
public typealias LocaleInfo = uniffi.epdf_plugin_i18n.LocaleInfo
/** Which way a language's text runs: `LTR`, or `RTL` as Arabic and Hebrew do. */
public typealias TextDirection = uniffi.epdf_plugin_i18n.TextDirection
/**
 * A value for a `{slot}` in a translation, passed to [I18nCapability.t]:
 * [I18nParamText] or [I18nParamNumber]. A number named `count` picks the
 * plural form.
 */
public typealias I18nParam = uniffi.epdf_plugin_i18n.I18nParam
/** A text value for a `{slot}`. */
public typealias I18nParamText = uniffi.epdf_plugin_i18n.I18nParam.Text
/** A number value for a `{slot}`. One named `count` picks the plural form. */
public typealias I18nParamNumber = uniffi.epdf_plugin_i18n.I18nParam.Number
/**
 * Something the i18n plugin reports, from [I18nCapability.observeEvents]:
 * [I18nEventLocaleChanged] or [I18nEventLocaleLoadFailed].
 */
public typealias I18nEvent = uniffi.epdf_plugin_i18n.I18nEvent
/** The language changed and the new one shows. `event` is a [LocaleChangedEvent]. */
public typealias I18nEventLocaleChanged = uniffi.epdf_plugin_i18n.I18nEvent.LocaleChanged
/**
 * A lazy locale failed to load, and the current language stays. `event` is a
 * [LocaleLoadFailure].
 */
public typealias I18nEventLocaleLoadFailed = uniffi.epdf_plugin_i18n.I18nEvent.LocaleLoadFailed
/** The `locale` code now showing, such as `es`, and the `previousLocale`. */
public typealias LocaleChangedEvent = uniffi.epdf_plugin_i18n.LocaleChangedEvent
/**
 * Why a lazy locale didn't load: the `locale` code, and the `error` as a
 * [PluginErrorInfo] that keeps the code the loader failed with.
 */
public typealias LocaleLoadFailure = uniffi.epdf_plugin_i18n.LocaleLoadFailure

/**
 * Serves lazy locale packs. `load` is called on the viewer's kernel thread:
 * return at once, do the work elsewhere, and answer through the completion
 * from any thread. Always answer: a dropped completion fails the switch with
 * `operation-failed` only once it's garbage collected, and the switch waits until then. [AssetLocaleLoader] serves packs from an app's assets.
 */
public typealias LocaleLoader = uniffi.epdf_plugin_i18n.LocaleLoader
/**
 * Where a [LocaleLoader] answers one load. Call `finish(pack)` with the
 * [LocalePack], or fail it with [fail]; the first answer wins. A pack whose
 * keys don't form a tree fails the switch with `operation-failed`, and the
 * `LocaleLoadFailed` event gives `invalid-input` as the reason.
 */
public typealias LocaleLoadCompletion = uniffi.epdf_plugin_i18n.LocaleLoadCompletion

/**
 * A locale file in the web's shape (`{code, name, direction?, translations}`).
 * Throws `invalid-input` for a file that isn't one.
 */
public fun uniffi.epdf_plugin_i18n.LocalePack.Companion.decode(json: String): LocalePack =
    try {
        localePackFromJson(json)
    } catch (e: Exception) {
        throw PdfException.from(e)
    }

/**
 * Fails the load with [error], keeping its code (see [HostFailure]) in the
 * `LocaleLoadFailed` event.
 */
public fun LocaleLoadCompletion.fail(error: Throwable) {
    failWith(HostFailure(error))
}

/**
 * The viewer's locale packs and translations. There is one per viewer and it
 * works before any document opens. Get it with [PdfViewer.i18n]; the viewer
 * needs `ViewerConfig(i18n = I18nConfig(...))`. After `destroy`, every call
 * throws `instance-closed`.
 */
public class I18nCapability internal constructor(
    private val handle: I18nHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): I18nSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: I18nSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * The current locale's translation, then the fallback locale's, then
     * [fallback], then [key] itself. A number named `count` in [params] picks
     * a plural form.
     */
    public suspend fun t(key: String, params: Map<String, I18nParam> = emptyMap(), fallback: String? = null): String =
        viewer.call { handle.t(key, params, fallback) }

    /** Whether the current locale or the fallback locale has a string for [key]. */
    public suspend fun hasKey(key: String): Boolean = viewer.call { handle.hasKey(key) }

    /** The current locale's code, such as `en`. */
    public suspend fun locale(): String = viewer.call { handle.locale() }

    /** Which way the current language's text runs. */
    public suspend fun direction(): TextDirection = viewer.call { handle.direction() }

    /** Registered packs, then lazy ones not loaded yet. */
    public suspend fun locales(): List<LocaleInfo> = viewer.call { handle.locales() }

    /** The code a [setLocale] is loading, if any. */
    public suspend fun loadingLocale(): String? = viewer.call { handle.loadingLocale() }

    /**
     * Returns once the locale is usable. Throws `not-found` for an unknown
     * code, `operation-failed` when the pack fails to load and
     * `operation-cancelled` when a newer call supersedes this one. Cancelling
     * the calling coroutine doesn't cancel the switch.
     */
    public suspend fun setLocale(code: String) {
        viewer.call { handle.setLocale(code) }
    }

    /** Dropping the registration keeps the pack; [Registration.unregister] removes it. */
    public suspend fun register(pack: LocalePack): Registration = Registration(viewer.call { handle.registerLocale(pack) })

    /** Flat keys (`"zoom.in"`); later keys win. */
    public suspend fun addTranslations(translations: Map<String, String>, code: String) {
        viewer.call { handle.addTranslations(code, translations) }
    }

    /**
     * Locale changes and load failures. Completes when the viewer is
     * destroyed. Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<I18nEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : I18nEventListener {
                override fun onEvent(event: I18nEvent) {
                    channel.trySend(event)
                }
            },
        )
    }
}

/** The i18n capability. Throws `unsupported` when the viewer was built without the i18n plugin. */
public suspend fun PdfViewer.i18n(): I18nCapability = I18nCapability(call { host.i18n() }, this)
