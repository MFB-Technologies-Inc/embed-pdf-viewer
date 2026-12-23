package com.embedpdf

import uniffi.epdf_plugin_actions.ActionsConfig
import uniffi.epdf_plugin_i18n.I18nConfig
import uniffi.epdf_plugin_interaction.FeedbackConfig
import uniffi.epdf_plugin_measurement.MeasurementConfig
import uniffi.epdf_plugin_redaction.RedactionConfig
import uniffi.epdf_plugin_render.RenderConfig
import uniffi.epdf_plugin_search.SearchConfig
import uniffi.epdf_plugin_signature.SignatureConfig
import uniffi.epdf_plugin_stage.StageConfig
import uniffi.epdf_plugin_stamp.StampConfig
import uniffi.epdf_viewer_host.StandardCommandList

/**
 * A chained way to build a [ViewerConfig]. Every method returns a changed copy,
 * so a builder is a plain value:
 *
 * ```kotlin
 * val viewer = PdfViewer(ViewerConfigBuilder().interaction().annotation().search(SearchConfig()))
 * ```
 *
 * An unset field is the engine's default for an absent field: a plugin is left
 * out (`false` or `null`, read by `Session::build` in
 * `crates/epdf-viewer-host/src/session.rs`, which installs a plugin only when
 * it is set), `scope` is `null`, which follows each file's permission flags
 * and allows what they don't govern, and there is no identity and no sync. A
 * builder with no calls builds a config equal to `ViewerConfig()`.
 *
 * The builder exists so that a plugin field added to `ViewerConfig` is one new
 * method here and no change for a caller. `ViewerConfig(...)` with named
 * arguments keeps working. `ViewerConfigBuilderTest` fails when the two drift
 * apart.
 * @sample com.embedpdf.samples.readerConfig
 */
public class ViewerConfigBuilder(
    /** The config to start from, to change a few of its fields; `ViewerConfig()` leaves every plugin out. */
    config: ViewerConfig = ViewerConfig(),
) {
    // A copy, since `ViewerConfig`'s fields are mutable.
    private val config = config.copy()

    /** The [ViewerConfig] the calls so far describe. */
    public fun build(): ViewerConfig = config.copy()

    private inline fun changing(change: ViewerConfig.() -> ViewerConfig): ViewerConfigBuilder =
        ViewerConfigBuilder(config.change())

    /**
     * The capability scope every document opens with. `null` follows each
     * file's permission flags and allows what they don't govern; `["*"]` is
     * everything.
     *
     * @sample com.embedpdf.samples.limitedScope
     */
    public fun scope(scope: List<String>?): ViewerConfigBuilder = changing { copy(scope = scope) }

    /**
     * Who opens every document: what annotations are attributed to, what
     * `:self` scopes are checked against, and the account a server-ordered
     * document's [SyncStorage] belongs to. A `:group=` scope is checked
     * against the record's group, not this identity. `null` opens as nobody.
     */
    public fun identity(identity: SyncIdentity?): ViewerConfigBuilder = changing { copy(identity = identity) }

    /**
     * The annotation sync every document keeps unless its
     * [PdfViewer.open] says otherwise, and [connect], which connects each
     * document opened in [order] to the app's transport before its plugins
     * exist (see [SyncConnect]). Without it the app calls [PdfViewer.sync]
     * itself. `null` keeps no sync.
     *
     * A server-ordered document's close doesn't wait for what you send from
     * [DocumentSync.Server.pendingFlow]: what the server hasn't answered stays
     * in [DocumentSync.Server.pending]. Keep your transport open until the
     * [SyncCleanup] runs.
     */
    public fun sync(order: SyncOrder?, connect: SyncConnect? = null): ViewerConfigBuilder =
        changing { copy(sync = order?.let { ViewerSyncConfig(it, connect?.let { SyncConnectorBridge(order, it) }) }) }

    /**
     * What the names of the annotations every document makes start with,
     * unless its [PdfViewer.open] gives a prefix of its own: nonempty text
     * without a null character, else the open throws `invalid-input`. `null`
     * for the engine's own names.
     */
    public fun annotationNamePrefix(prefix: String?): ViewerConfigBuilder =
        changing { copy(annotationNamePrefix = prefix) }

    /** Installs the metadata plugin ([enabled]), or leaves it out. */
    public fun metadata(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(metadata = enabled) }

    /**
     * Installs the search plugin with [config]: text search, one session per
     * document. With [stage] installed too, search reveals each hit.
     */
    public fun search(config: SearchConfig): ViewerConfigBuilder = changing { copy(search = config) }

    /** Installs the render plugin with [config]: page rasters as pixels you own. */
    public fun render(config: RenderConfig): ViewerConfigBuilder = changing { copy(render = config) }

    /** The pointer hub that selection, link, annotation, form and measurement need. */
    public fun interaction(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(interaction = enabled) }

    /**
     * Installs the feedback plugin with [config]: haptics for the plugins that
     * use them. Left out, those plugins skip feedback.
     */
    public fun feedback(config: FeedbackConfig): ViewerConfigBuilder = changing { copy(feedback = config) }

    /** Installs the stage plugin with [config]: the viewport lens, one per document. */
    public fun stage(config: StageConfig): ViewerConfigBuilder = changing { copy(stage = config) }

    /** Needs [interaction]. */
    public fun selection(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(selection = enabled) }

    /** Needs [interaction]. */
    public fun link(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(link = enabled) }

    /**
     * Installs the annotation plugin. [settingsJson] is registered over the
     * defaults; `""` is the defaults. Needs [interaction].
     */
    public fun annotation(settingsJson: String = ""): ViewerConfigBuilder = changing { copy(annotation = settingsJson) }

    /**
     * Installs the history plugin ([enabled]), or leaves it out: undo and redo
     * of each document's changes.
     */
    public fun history(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(history = enabled) }

    /**
     * Installs the outline plugin ([enabled]), or leaves it out: the
     * document's bookmarks. It uses [stage], [actions], [link], [selection]
     * and [i18n] when they're installed.
     */
    public fun outline(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(outline = enabled) }

    /**
     * Installs the attachment plugin ([enabled]), or leaves it out: the
     * document's embedded files and, with [annotation], its file attachment
     * annotations. It uses [stage] when it's installed.
     */
    public fun attachment(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(attachment = enabled) }

    /** Needs [interaction]. */
    public fun form(config: FormConfig): ViewerConfigBuilder = changing { copy(form = config) }

    /** Needs [annotation]. */
    public fun redaction(config: RedactionConfig): ViewerConfigBuilder = changing { copy(redaction = config) }

    /** Needs [interaction] and [annotation]. */
    public fun measurement(config: MeasurementConfig): ViewerConfigBuilder = changing { copy(measurement = config) }

    /**
     * Installs the stamp plugin with [config]: the workspace's stamp
     * libraries. Placing a stamp needs [annotation].
     */
    public fun stamp(config: StampConfig): ViewerConfigBuilder = changing { copy(stamp = config) }

    /**
     * Installs the page edit plugin ([enabled]), or leaves it out: rotate,
     * move, delete, insert and extract pages.
     */
    public fun pageEdit(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(pageEdit = enabled) }

    /**
     * Installs the view manager plugin ([enabled]), or leaves it out:
     * workspace panes that divide the open documents, as split views and tab
     * strips.
     */
    public fun viewManager(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(viewManager = enabled) }

    /**
     * Installs the shell plugin ([enabled]), or leaves it out: which named
     * surfaces and menus are open, per document. Your app still draws them.
     */
    public fun shell(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(shell = enabled) }

    /**
     * Installs the i18n plugin with [config]: the workspace's locale packs and
     * the translated strings the plugins' labels use.
     */
    public fun i18n(config: I18nConfig): ViewerConfigBuilder = changing { copy(i18n = config) }

    /**
     * Installs the commands plugin ([enabled]), or leaves it out: the
     * workspace's command registry. [standardCommands] needs it.
     */
    public fun commands(enabled: Boolean = true): ViewerConfigBuilder = changing { copy(commands = enabled) }

    /**
     * The owners' standard command lists, joined in upstream's order. Needs
     * [commands]; the clipboard and file parts go to the viewer's commands
     * platform.
     */
    public fun standardCommands(lists: List<StandardCommandList>): ViewerConfigBuilder =
        changing { copy(standardCommands = lists) }

    /**
     * Installs the actions plugin with [config]: the PDF action engine, a
     * dispatcher per document.
     */
    public fun actions(config: ActionsConfig): ViewerConfigBuilder = changing { copy(actions = config) }

    /** Needs [form]. */
    public fun signature(config: SignatureConfig): ViewerConfigBuilder = changing { copy(signature = config) }
}

/**
 * A [ViewerConfig] described by builder calls chained in [block]:
 * `viewerConfig { interaction().selection() }`. Each call returns a new
 * builder, so the block's result is what is built.
 * @sample com.embedpdf.samples.readerConfigInABlock
 */
public fun viewerConfig(block: ViewerConfigBuilder.() -> ViewerConfigBuilder): ViewerConfig =
    ViewerConfigBuilder().block().build()
