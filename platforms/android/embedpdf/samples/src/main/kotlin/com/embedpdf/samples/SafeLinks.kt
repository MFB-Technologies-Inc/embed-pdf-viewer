package com.embedpdf.samples

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri

// Opening a link a PDF asked for.

// region open-link
/** Opens a web, mail or phone link in the app that handles it. Returns false when it opened nothing. */
fun openLink(context: Context, uri: String): Boolean {
    // The PDF chose this address, so only schemes you expect get through. Schemes ignore case.
    val link = Uri.parse(uri.trim()).normalizeScheme()
    if (link.scheme !in setOf("http", "https", "mailto", "tel")) return false
    return try {
        context.startActivity(Intent(Intent.ACTION_VIEW, link))
        true
    } catch (_: ActivityNotFoundException) {
        false // No app on this device handles it.
    }
}
// endregion
