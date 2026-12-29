package com.embedpdf.samples

import android.content.ActivityNotFoundException
import android.content.Context
import android.content.Intent
import android.net.Uri
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.runtime.Composable
import androidx.compose.runtime.LaunchedEffect
import androidx.compose.ui.platform.LocalContext

// Opening a link a PDF asked for.

// region open-link
/** Opens a web, mail or phone link in the app that handles it. Returns false when it opened nothing. */
fun openLink(context: Context, uri: String): Boolean {
    // The PDF chose this address, so only schemes you expect get through. Schemes ignore case.
    val link = Uri.parse(uri.trim()).normalizeScheme()
    if (link.scheme !in setOf("http", "https", "mailto", "tel")) return false
    return try {
        // The flag lets you pass any Context. Without it, only an Activity can start another.
        context.startActivity(Intent(Intent.ACTION_VIEW, link).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK))
        true
    } catch (_: ActivityNotFoundException) {
        false // No app on this device handles it.
    }
}
// endregion

// region ask-first
/** Shows [address] before it opens. Links to your own site open a screen of the app. */
@Composable
fun AskBeforeOpening(address: String?, onOwnPage: (Uri) -> Unit, onDone: () -> Unit) {
    val link = address?.let { Uri.parse(it.trim()).normalizeScheme() } ?: return
    // Compare the whole host: `example.com.evil.test` starts with yours.
    if (link.scheme == "https" && link.host.equals("www.example.com", ignoreCase = true)) {
        LaunchedEffect(link) {
            onOwnPage(link)
            onDone()
        }
        return
    }
    val context = LocalContext.current
    AlertDialog(
        onDismissRequest = onDone,
        title = { Text("Open this link?") },
        text = { Text(address) },
        confirmButton = {
            TextButton(onClick = {
                openLink(context, address)
                onDone()
            }) { Text("Open") }
        },
        dismissButton = { TextButton(onClick = onDone) { Text("Cancel") } },
    )
}
// endregion
