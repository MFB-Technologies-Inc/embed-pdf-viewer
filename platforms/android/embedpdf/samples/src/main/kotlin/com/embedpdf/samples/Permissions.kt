package com.embedpdf.samples

import com.embedpdf.CommandsSettingsPatch
import com.embedpdf.DocumentInfo
import com.embedpdf.DocumentPermission
import com.embedpdf.FormField
import com.embedpdf.NotAllowedMode
import com.embedpdf.PdfViewer
import com.embedpdf.SyncIdentity
import com.embedpdf.ViewerConfigBuilder
import com.embedpdf.commands
import com.embedpdf.form
import com.embedpdf.models.PdfReaderModel

// Permissions: scopes for common roles, and what the interface shows without them.

/** A reader whose user may change only the annotations they made. */
fun ownAnnotationsReader(userId: String, displayName: String): PdfReaderModel {
    // region own-annotations
    val model = PdfReaderModel(
        configure = { builder ->
            builder
                // `self` compares this userId with the one stored on each annotation.
                .identity(SyncIdentity(userId = userId, displayName = displayName))
                .scope(
                    listOf(
                        DocumentPermission.OPEN.value,
                        DocumentPermission.RENDER.value,
                        DocumentPermission.TEXT_SELECT.value,
                        DocumentPermission.TEXT_SEARCH.value,
                        DocumentPermission.FORMS_READ.value,
                        DocumentPermission.DOWNLOAD.value,
                        // Create, change and delete their own; read everyone's.
                        "annotations:*:self",
                    ),
                )
        },
    )
    // endregion
    return model
}

/** The fields a signer in one group may fill in. */
suspend fun fieldsForGroup(viewer: PdfViewer, document: DocumentInfo): List<FormField> {
    // region fillable-fields
    val form = viewer.form(document)
    form.refresh()
    // Asks about each field, so it covers the group, a signature's lock and the scope at once.
    return form.fields().filter { form.canFill(it.fieldRef) }
    // endregion
}

/** A config whose user fills in and signs only the buyer's fields. */
fun buyerConfig(userId: String): ViewerConfigBuilder {
    // region group-fields
    val config = ViewerConfigBuilder()
        .identity(SyncIdentity(userId = userId, groupId = "buyer", groups = listOf("buyer")))
        .scope(
            listOf(
                DocumentPermission.OPEN.value,
                DocumentPermission.RENDER.value,
                DocumentPermission.ANNOTATE_READ.value, // to show the notes, stamps and text boxes
                DocumentPermission.DOWNLOAD.value,
                "fields:fill:group=buyer",
                "fields:sign:group=buyer",
            ),
        )
    // endregion
    return config
}

/** A reader that only shows the document. */
fun readOnlyReader(): PdfReaderModel {
    // region read-only
    val model = PdfReaderModel(
        // No TOOLS and no FORMS, so there is no control for either.
        features = setOf(
            PdfReaderModel.Feature.SEARCH,
            PdfReaderModel.Feature.SELECTION,
            PdfReaderModel.Feature.LINKS,
        ),
        configure = { builder ->
            builder.scope(
                listOf(
                    DocumentPermission.OPEN,
                    DocumentPermission.RENDER,
                    DocumentPermission.TEXT_SEARCH,
                    DocumentPermission.TEXT_SELECT,
                    DocumentPermission.TEXT_COPY,
                    // Without these the pages render with no annotations and no field values.
                    DocumentPermission.ANNOTATE_READ,
                    DocumentPermission.FORMS_READ,
                ).map { it.value },
            )
        },
    )
    // endregion
    return model
}

/** Turns one command and one category off for everybody, and shows refused ones disabled. */
suspend fun turnCommandsOff(viewer: PdfViewer, document: DocumentInfo) {
    // region turn-off-commands
    val commands = viewer.commands()
    commands.setDisabledCommands(listOf("document:download", "tool:snapshot"))
    commands.setDisabledCategories(listOf("snapshot")) // copy, save and clear, not the tool
    // A command the session isn't allowed to run is hidden by default. Show it disabled instead.
    commands.updateSettings(CommandsSettingsPatch(notAllowed = NotAllowedMode.DISABLE))

    commands.refusal("document:download", document)?.let { refusal ->
        println("${refusal.reason}: ${refusal.message}") // TURNED_OFF, and a sentence for the user
    }
    // endregion
}
