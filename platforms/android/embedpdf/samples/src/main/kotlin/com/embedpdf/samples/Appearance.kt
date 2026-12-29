package com.embedpdf.samples

import android.content.Context
import android.util.Log
import androidx.activity.compose.LocalActivity
import androidx.compose.foundation.clickable
import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.safeDrawingPadding
import androidx.compose.foundation.text.BasicText
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.Surface
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.DisposableEffect
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.runtime.collectAsState
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.produceState
import androidx.compose.runtime.remember
import androidx.compose.runtime.rememberCoroutineScope
import androidx.compose.runtime.setValue
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import com.embedpdf.AssetLocaleLoader
import com.embedpdf.CommandDefinition
import com.embedpdf.CommandHandler
import com.embedpdf.FormFieldSettingsPatch
import com.embedpdf.FormSettingsPatch
import com.embedpdf.I18nConfig
import com.embedpdf.I18nEventLocaleChanged
import com.embedpdf.I18nEventLocaleLoadFailed
import com.embedpdf.I18nParamNumber
import com.embedpdf.LocaleInfo
import com.embedpdf.LocalePack
import com.embedpdf.PdfException
import com.embedpdf.PdfViewer
import com.embedpdf.Registration
import com.embedpdf.SearchBlendMode
import com.embedpdf.SearchHighlightPatch
import com.embedpdf.SearchSettingsPatch
import com.embedpdf.ViewerConfig
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.commands
import com.embedpdf.compose.PdfReader
import com.embedpdf.form
import com.embedpdf.i18n
import com.embedpdf.models.PdfReaderModel
import com.embedpdf.search
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.json.JSONObject

// How the reader looks, and the languages it speaks.

/** The reader in the app's colors, light and dark. */
@Composable
fun BrandedReader(model: PdfReaderModel) {
    // region theme
    val colors = if (isSystemInDarkTheme()) {
        darkColorScheme(primary = Color(0xFF80CBC4))
    } else {
        lightColorScheme(primary = Color(0xFF00696D))
    }
    MaterialTheme(colorScheme = colors) {
        Surface(Modifier.fillMaxSize()) { PdfReader(model) }
    }
    // endregion
}

/** A reader whose search and form colors suit the document: [darkPages] when its pages are dark. */
@Composable
fun ThemedReader(model: PdfReaderModel, darkPages: Boolean) {
    // region change-colors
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
    // endregion
}

/** A reader clear of the system bars, the display cutout and the keyboard. */
@Composable
fun EdgeToEdgeReader(model: PdfReaderModel) {
    // region insets
    PdfReader(model, Modifier.fillMaxSize().safeDrawingPadding())
    // endregion
}

/** A viewer that starts in the device's language. */
fun configInTheDeviceLanguage(context: Context): ViewerConfig {
    // region i18n-config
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
    // endregion
    return config
}

/** Words of the app's own, and a word of the package's changed. */
suspend fun addWords(viewer: PdfViewer) {
    // region add-translations
    val i18n = viewer.i18n()
    i18n.addTranslations(
        mapOf(
            "Read aloud" to "Vorlesen", // the labelKey of a command of your own
            "commands.zoom.fitWidth" to "Ganze Breite", // in place of the package's own
        ),
        code = "de",
    )
    println(i18n.t("app.pages", params = mapOf("count" to I18nParamNumber(3.0)))) // "3 pages"
    // endregion
}

/** A list of the languages, which switches to the one you tap. */
@Composable
fun LanguagePicker(viewer: PdfViewer, onError: (String) -> Unit) {
    // region language-picker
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
    // endregion
}

/** Logs each change of language. */
suspend fun CoroutineScope.logLanguages(viewer: PdfViewer) {
    // region language-events
    val i18n = viewer.i18n()
    launch {
        i18n.observeEvents().collect { event ->
            when (event) {
                is I18nEventLocaleChanged -> println("now ${event.event.locale}")
                is I18nEventLocaleLoadFailed -> println("${event.event.locale} didn't load")
            }
        }
    }
    // endregion
}

// region dark-mode-command
/** Registers the button once. */
suspend fun addDarkModeCommand(viewer: PdfViewer, toggle: () -> Unit): Registration =
    viewer.commands().register(
        CommandDefinition(
            id = "app:dark-mode",
            labelKey = "Dark mode",
            handler = CommandHandler(
                active = { JSONObject(it.appStateJson).optBoolean("isDark") },
                run = { withContext(Dispatchers.Main) { toggle() } }, // isDark = !isDark
            ),
        ),
    )

/** Call it with each new value: `LaunchedEffect(isDark) { showDarkMode(viewer, isDark) }`. */
suspend fun showDarkMode(viewer: PdfViewer, isDark: Boolean) {
    // Add your app's other members here: this replaces them all.
    viewer.commands().setAppState(JSONObject().put("isDark", isDark).toString().encodeToByteArray())
}
// endregion

// region full-screen
@Composable
fun FullScreen(isFull: Boolean) {
    val window = LocalActivity.current?.window ?: return
    if (!isFull) return
    DisposableEffect(window) {
        val bars = WindowInsetsControllerCompat(window, window.decorView)
        bars.systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
        bars.hide(WindowInsetsCompat.Type.systemBars())
        onDispose { bars.show(WindowInsetsCompat.Type.systemBars()) }
    }
}
// endregion
