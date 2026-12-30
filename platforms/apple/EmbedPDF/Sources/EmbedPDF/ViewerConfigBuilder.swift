public import EmbedPDFBindings

/// A chained way to build a `ViewerConfig`. Every method returns a changed
/// copy, so a builder is a plain value:
///
///     let viewer = try PDFViewer(
///       ViewerConfigBuilder().interaction().annotation(settingsJSON: "").search(SearchConfig()))
///
/// An unset field is the engine's default for an absent field: a plugin is
/// left out (`false` or `nil`, `ViewerConfig`'s `#[uniffi(default = ...)]` in
/// `crates/epdf-viewer-host/src/api.rs`, read by `Session::build` in
/// `session.rs`, where `if config.metadata` and `if let Some(search) = ...`
/// install a plugin only when it is set) and `scope` is `nil`, which the
/// engine takes as its default local scope (`DEFAULT_LOCAL_SCOPE`,
/// `native_engine.rs`): the file's permission flags decide, and what they
/// don't govern is allowed.
/// A builder with no calls builds a config equal to `ViewerConfig()`.
///
/// The builder exists so that a plugin field added to `ViewerConfig` is one
/// new method here and no change for a caller. `ViewerConfig(...)` keeps
/// working as it is. One method per field is checked by
/// `ViewerConfigBuilderTests`, which fails when the two drift apart.
public struct ViewerConfigBuilder: Sendable {
  private var config: ViewerConfig

  /// Starts from `ViewerConfig()`: every plugin left out.
  public init() { config = ViewerConfig() }

  /// Starts from `config`, to change a few of its fields.
  public init(_ config: ViewerConfig) { self.config = config }

  /// The `ViewerConfig` the calls so far describe.
  public func build() -> ViewerConfig { config }

  private func changing(_ change: (inout ViewerConfig) -> Void) -> ViewerConfigBuilder {
    var copy = self
    change(&copy.config)
    return copy
  }

  /// The capability scope every document opens with. `nil` follows the
  /// file's permission flags and allows what they don't govern; `["*"]` is
  /// everything.
  public func scope(_ scope: [String]?) -> ViewerConfigBuilder { changing { $0.scope = scope } }

  /// Who opens every document: what annotations are attributed to, what
  /// `:self` scopes are checked against, the group new annotations go into,
  /// and the account a ``SyncStorage`` belongs to. `nil` opens as nobody.
  public func identity(_ identity: SyncIdentity?) -> ViewerConfigBuilder { changing { $0.identity = identity } }

  /// The annotation sync every document keeps unless its open says
  /// otherwise, and how each one connects to your app's transport.
  ///
  /// `connect` runs for each document opened in `order`, before the viewer
  /// creates its plugins; see ``SyncConnect``. A document opened with
  /// another `sync:`, or `.off`, isn't connected. Without `connect` the
  /// documents keep the order alone and your app calls
  /// ``PDFViewer/sync(for:)`` itself. `nil` keeps no sync.
  ///
  /// A server-order document's close doesn't wait for what you send from
  /// ``ServerDocumentSync/observePending()``: what the server hasn't
  /// answered stays in ``ServerDocumentSync/pending()``. Keep your transport
  /// open until the ``SyncCleanup`` for what it sends.
  public func sync(_ order: SyncOrder?, connect: SyncConnect? = nil) -> ViewerConfigBuilder {
    changing { config in
      config.sync = order.map { order in
        ViewerSyncConfig(order: order, connector: connect.map { SyncConnectorBridge(order: order, connect: $0) })
      }
    }
  }

  /// What the names of the annotations every document makes start with,
  /// unless its open gives a prefix of its own. The same rules as
  /// `PDFViewer.open`'s `annotationNamePrefix`. `nil` keeps the engine's
  /// own names.
  public func annotationNamePrefix(_ prefix: String?) -> ViewerConfigBuilder {
    changing { $0.annotationNamePrefix = prefix }
  }

  /// Installs the metadata plugin (`enabled`), or leaves it out.
  public func metadata(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.metadata = enabled } }

  /// Installs the search plugin with `config`: text search, one session per
  /// document. With ``stage(_:)`` installed too, search reveals each hit.
  public func search(_ config: SearchConfig) -> ViewerConfigBuilder { changing { $0.search = config } }

  /// Installs the render plugin with `config`: page rasters as pixels you
  /// own.
  public func render(_ config: RenderConfig) -> ViewerConfigBuilder { changing { $0.render = config } }

  /// The pointer hub that selection, link, annotation, form and measurement need.
  public func interaction(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.interaction = enabled } }

  /// Installs the feedback plugin with `config`: haptics for the plugins that
  /// use them. Left out, those plugins skip feedback.
  public func feedback(_ config: FeedbackConfig) -> ViewerConfigBuilder { changing { $0.feedback = config } }

  /// Installs the stage plugin with `config`: the viewport lens, one per
  /// document.
  public func stage(_ config: StageConfig) -> ViewerConfigBuilder { changing { $0.stage = config } }

  /// Needs `interaction`.
  public func selection(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.selection = enabled } }

  /// Needs `interaction`.
  public func link(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.link = enabled } }

  /// Installs the annotation plugin. `settingsJSON` is registered over the
  /// defaults; `""` is the defaults. Needs `interaction`.
  public func annotation(settingsJSON: String = "") -> ViewerConfigBuilder {
    changing { $0.annotation = settingsJSON }
  }

  /// Installs the history plugin (`enabled`), or leaves it out: undo and
  /// redo of each document's changes.
  public func history(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.history = enabled } }

  /// Installs the outline plugin (`enabled`), or leaves it out: the
  /// document's bookmarks. It uses `stage`, `actions`, `link`, `selection`
  /// and `i18n` when they're installed.
  public func outline(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.outline = enabled } }

  /// Installs the attachment plugin (`enabled`), or leaves it out: the
  /// document's embedded files and, with `annotation`, its file attachment
  /// annotations. It uses `stage` when it's installed.
  public func attachment(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.attachment = enabled } }

  /// Needs `interaction`.
  public func form(_ config: FormConfig) -> ViewerConfigBuilder { changing { $0.form = config } }

  /// Needs `annotation`.
  public func redaction(_ config: RedactionConfig) -> ViewerConfigBuilder { changing { $0.redaction = config } }

  /// Needs `interaction` and `annotation`.
  public func measurement(_ config: MeasurementConfig) -> ViewerConfigBuilder { changing { $0.measurement = config } }

  /// Installs the stamp plugin with `config`: the workspace's stamp
  /// libraries. Placing a stamp needs `annotation`.
  public func stamp(_ config: StampConfig) -> ViewerConfigBuilder { changing { $0.stamp = config } }

  /// Installs the page edit plugin (`enabled`), or leaves it out: rotate,
  /// move, delete, insert and extract pages.
  public func pageEdit(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.pageEdit = enabled } }

  /// Installs the view manager plugin (`enabled`), or leaves it out:
  /// workspace panes that divide the open documents, as split views and tab
  /// strips.
  public func viewManager(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.viewManager = enabled } }

  /// Installs the shell plugin (`enabled`), or leaves it out: which named
  /// surfaces and menus are open, per document. Your app still draws them.
  public func shell(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.shell = enabled } }

  /// Installs the i18n plugin with `config`: the workspace's locale packs
  /// and the translated strings the plugins' labels use.
  public func i18n(_ config: I18nConfig) -> ViewerConfigBuilder { changing { $0.i18n = config } }

  /// Installs the commands plugin (`enabled`), or leaves it out: the
  /// workspace's command registry. ``standardCommands(_:)`` needs it.
  public func commands(_ enabled: Bool = true) -> ViewerConfigBuilder { changing { $0.commands = enabled } }

  /// The owners' standard command lists, joined in upstream's order. Needs
  /// `commands`; the clipboard part goes to
  /// `PDFViewer.setCommandsPlatform(_:)`, and files go there or to a
  /// ``ViewerFileSaver``.
  public func standardCommands(_ lists: [StandardCommandList]) -> ViewerConfigBuilder {
    changing { $0.standardCommands = lists }
  }

  /// Installs the actions plugin with `config`: the PDF action engine, a
  /// dispatcher per document.
  public func actions(_ config: ActionsConfig) -> ViewerConfigBuilder { changing { $0.actions = config } }

  /// Needs `form`.
  public func signature(_ config: SignatureConfig) -> ViewerConfigBuilder { changing { $0.signature = config } }
}

extension PDFViewer {
  /// `PDFViewer(_:documentFetcher:)` for a config described by a builder.
  public convenience init(_ builder: ViewerConfigBuilder, documentFetcher: any DocumentFetcher = URLSessionDocumentFetcher()) throws(PDFError) {
    try self.init(builder.build(), documentFetcher: documentFetcher)
  }
}
