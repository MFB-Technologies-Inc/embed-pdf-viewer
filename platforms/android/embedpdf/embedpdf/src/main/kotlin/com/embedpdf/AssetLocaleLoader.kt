package com.embedpdf

import android.content.res.AssetManager
import kotlinx.coroutines.CoroutineScope
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.SupervisorJob
import kotlinx.coroutines.launch
import java.io.FileNotFoundException

/**
 * Serves lazy locale packs from `<code>.json` files in an app's assets, under
 * [directory], in the web's locale file shape. Pass it as
 * `I18nConfig(lazyLocales = listOf("es"), loader = AssetLocaleLoader(context.assets))`.
 * Reads off the kernel thread, on [Dispatchers.IO].
 *
 * A missing file, or one that isn't a locale pack, makes
 * [I18nCapability.setLocale] throw `operation-failed`. The `LocaleLoadFailed`
 * event says which: `operation-failed` for a missing file, `invalid-input` for
 * one that isn't a locale pack.
 *
 * The file's `code` has to be the code asked for. With another one, `setLocale` waits until a newer
 * call replaces it, and no event reports it.
 */
public class AssetLocaleLoader(
    private val assets: AssetManager,
    private val directory: String = "embedpdf/locales",
) : LocaleLoader {
    /**
     * Reads `<code>.json` under the loader's directory and answers
     * [completion] once. The viewer calls this on its kernel thread; it
     * returns at once and reads on [Dispatchers.IO].
     *
     * @param code the locale being loaded, one of the config's `lazyLocales`.
     *   The viewer can request it at startup, when your app switches to it, or
     *   when it becomes the fallback locale.
     */
    override fun load(code: String, completion: LocaleLoadCompletion) {
        scope.launch {
            val path = if (directory.isEmpty()) "$code.json" else "${directory.trimEnd('/')}/$code.json"
            val json = try {
                assets.open(path).use { it.readBytes().decodeToString() }
            } catch (e: FileNotFoundException) {
                completion.fail("no $path in the app's assets")
                return@launch
            } catch (e: Exception) {
                completion.fail(e)
                return@launch
            }
            try {
                completion.finish(LocalePack.decode(json))
            } catch (e: Exception) {
                completion.fail(e)
            }
        }
    }

    private companion object {
        val scope = CoroutineScope(SupervisorJob() + Dispatchers.IO)
    }
}
