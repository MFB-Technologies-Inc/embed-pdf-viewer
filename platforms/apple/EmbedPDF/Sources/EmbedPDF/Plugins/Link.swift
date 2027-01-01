public import EmbedPDFBindings

/// Where a link points, in the file's own coordinates: `.goto`, `.uri`,
/// `.gotoRemote` (another file), `.launch`, `.javascript`, `.named` or
/// `.unsupported`.
///
/// It's the form the engine's file readers write. The link plugin carries
/// targets in page space instead, as ``PageLinkTarget``.
public typealias PdfLinkTarget = EmbedPDFBindings.PdfLinkTarget
/// An explicit destination in the file's own coordinates: a page, a
/// location with y going up from the bottom, and a fit mode (`.xyz`,
/// `.fit`, `.fitH`, `.fitV`, `.fitR`, `.fitB`, `.fitBH`, `.fitBV`).
///
/// ``PageDestination`` is the same destination in page space.
public typealias PdfDestination = EmbedPDFBindings.PdfDestination
/// Where a link or an outline item points, in page space: `.goto` with a
/// ``PageDestination``, `.uri`, `.gotoRemote`, `.launch`, `.javascript`,
/// `.named` or `.unsupported`.
///
/// ``LinkItem``'s `targetJson` is this record as JSON.
public typealias PageLinkTarget = EmbedPDFBindings.PageLinkTarget
/// A place in a document, in page space: the page it goes to and a fit
/// mode (`.xyz`, `.fit`, `.fitH`, `.fitV`, `.fitR`, `.fitB`, `.fitBH`,
/// `.fitBV`).
///
/// Coordinates are points from the top-left of the visible box of the page
/// it goes to, y down, not of the page the link sits on. A `nil` `x`, `y` or
/// `zoom` keeps the viewer's current value.
public typealias PageDestination = EmbedPDFBindings.PageDestination
/// An annotation's identity: its page and either its object number in the
/// file (`.objectNumber`) or its index among the base PDF's annotations on
/// that page (`.index`).
public typealias AnnotationRef = EmbedPDFBindings.AnnotationRef
/// One clickable link area on a page.
///
/// `id` is stable per page. `bounds` is in page space: points from the
/// page's top-left, y down. `targetJson` is the ``PageLinkTarget`` record as
/// JSON, and `annotationJson` the ``AnnotationRef`` record when the link is
/// an annotation. `hasAction` means the link carries an action tree, which
/// runs instead of the target when the actions plugin is installed.
/// `attached` marks a link grouped under another annotation.
public typealias LinkItem = EmbedPDFBindings.LinkItem
/// Whether a link's annotation has enter and exit actions for the pointer.
public typealias LinkHoverFlags = EmbedPDFBindings.LinkHoverFlags
/// A bare target (`.target`, as JSON) or a link named by its page and id
/// (`.link`).
public typealias LinkInput = EmbedPDFBindings.LinkInput
/// What activating a target would do: `.destination` (a page of this
/// document, as ``PageDestination`` JSON), `.uri`, `.named`, or `.reported`
/// for a target the plugin can't follow, such as a `goto` to a page the
/// document doesn't have.
public typealias LinkResolution = EmbedPDFBindings.LinkResolution
/// What an activation did, or hands to you to do.
///
/// `.revealed` means the stage scrolled to the destination. `.destination`
/// means there was no stage to scroll, so the ``PageDestination`` JSON is
/// yours to show. `.named` is yours to carry out. The plugin never opens
/// a URL itself. For `.uri`, check the scheme, show the destination and ask
/// before opening it. Handle it once. `.openedUri(address:)` means the viewer
/// queued the whole address for the ``ViewerURIOpener`` you set with
/// `PDFViewer.setPlatform(_:)`. `address` holds what the PDF says. Don't
/// open it again.
/// `.dispatched` means the link's action tree went to the actions plugin, and
/// `.reported` is a target the plugin can't follow.
public typealias LinkActivation = EmbedPDFBindings.LinkActivation
/// What ``LinkCapability/events`` delivers: `.activated` after any
/// activation, and `.loaded` when a page's links were read.
public typealias LinkEvent = EmbedPDFBindings.LinkEvent
/// A link or target was activated: the target, as ``PageLinkTarget`` JSON,
/// and what the activation did.
public typealias LinkActivatedEvent = EmbedPDFBindings.LinkActivatedEvent
/// A page's links were read, the first time or again after an annotation
/// on the page changed. A failed read sends none.
public typealias LinkLoadedEvent = EmbedPDFBindings.LinkLoadedEvent

/// A document's links: where they are, what they target, and activating
/// them. Get one with `PDFViewer.link(for:)`; the viewer needs
/// `ViewerConfig(interaction: true, link: true)`. Taps reach links once
/// `registerTapHandler()` has run. It keeps the viewer
/// alive. After its document closes, every call throws `instance-closed`.
///
/// The plugin never opens a URL itself. Handle a `.uri` once, from the
/// return value or from `events`. Check the scheme, show the destination
/// and ask before opening it. With a ``ViewerURIOpener`` set, an address
/// the viewer queues for it gives you `.openedUri(address:)`. There's nothing
/// more for you to do. If the viewer rejects the address before it reaches
/// the opener, you get `.reported`.
///
/// Targets cross as the engine's JSON: `LinkItem.targetJson` is the page-space
/// `PageLinkTarget` record (`{"kind": "uri", "uri": …}`), and a
/// `.destination` resolution or activation carries the `PageDestination`
/// record.
public struct LinkCapability: Sendable {
  /// Where loading the page's links stands. Always `"ready"` with the
  /// annotation plugin installed.
  ///
  /// - Returns: `"idle"`, `"loading"`, `"ready"`, `"error"` or `"forbidden"`.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func status(for page: PageRef) async throws(PDFError) -> String {
    try await bridged { try await handle.status(page: page) }
  }

  let handle: LinkHandle
  let viewer: PDFViewer

  /// Empty until the page loads (`ensureLoaded`).
  public func links(on page: PageRef) async throws(PDFError) -> [LinkItem] {
    try await bridged { try await handle.links(page: page) }
  }

  /// The link with this id on the page, or `nil` when the page has none
  /// with it or its links aren't loaded yet.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func link(_ id: String, on page: PageRef) async throws(PDFError) -> LinkItem? {
    try await bridged { try await handle.link(page: page, id: id) }
  }

  /// The smallest link under a page point.
  public func link(at point: Point, on page: PageRef) async throws(PDFError) -> LinkItem? {
    try await bridged { try await handle.linkAt(page: page, point: point) }
  }

  /// Every link in the document, loading pages as needed.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for a link whose annotation
  ///   names no page, rather than dropping it, or
  ///   ``PDFError/Code/instanceClosed`` when the document is closed.
  public func allLinks() async throws(PDFError) -> [LinkItem] {
    try await bridged { try await handle.allLinks() }
  }

  /// Reads the page's links, if they aren't read yet, and returns when
  /// they're ready.
  ///
  /// With the annotation plugin installed it returns at once: that plugin
  /// owns the links.
  ///
  /// - Throws: ``PDFError/Code/notFound`` for a page the document doesn't
  ///   have, a ``PDFError`` when the read fails (``status(for:)`` then says
  ///   `"error"`), or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func ensureLoaded(_ page: PageRef) async throws(PDFError) {
    try await bridged { try await handle.ensureLoaded(page: page) }
  }

  /// Whether the page's links have been read and are current. Always `true`
  /// with the annotation plugin installed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isLoaded(_ page: PageRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isLoaded(page: page) }
  }

  /// What activating a target would do, with no side effect.
  public func resolve(targetJSON: String) async throws(PDFError) -> LinkResolution {
    try await bridged { try await handle.resolve(targetJson: targetJSON) }
  }

  /// What activating a typed target would do, with no side effect.
  public func resolve(_ target: AnnotationLinkTarget) async throws(PDFError) -> LinkResolution {
    try await resolve(targetJSON: try target.json())
  }

  /// Follows a link as a tap does, and fires `.activated` on ``events``.
  ///
  /// A `goto` scrolls the stage when the viewer has one, and a link with an
  /// action tree runs it through the actions plugin when that's installed.
  /// The link runs against its own page.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when the page has no link with
  ///   that id, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func activate(_ link: LinkItem) async throws(PDFError) -> LinkActivation {
    try await bridged { try await handle.activate(input: .link(page: link.page, id: link.id)) }
  }

  /// Follows a bare target, given as ``PageLinkTarget`` JSON, and fires
  /// `.activated` on ``events``.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when `targetJSON` isn't JSON,
  ///   or ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activate(targetJSON: String) async throws(PDFError) -> LinkActivation {
    try await bridged { try await handle.activate(input: .target(targetJson: targetJSON)) }
  }

  /// Follows a typed target and fires `.activated` on ``events``.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func activate(_ target: AnnotationLinkTarget) async throws(PDFError) -> LinkActivation {
    try await activate(targetJSON: try target.json())
  }

  /// `nil` when no link is under the point.
  public func activate(at point: Point, on page: PageRef) async throws(PDFError) -> LinkActivation? {
    try await bridged { try await handle.activateAt(page: page, point: point) }
  }

  /// A label for the link's target, for a tooltip: the URL, the action's
  /// name, `Go to destination`, or `Link`.
  ///
  /// - Throws: ``PDFError/Code/notFound`` when the page has no link with
  ///   that id, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func label(for link: LinkItem) async throws(PDFError) -> String {
    try await bridged { try await handle.label(input: .link(page: link.page, id: link.id)) }
  }

  /// A label for a target that isn't a link on a page (an annotation's
  /// link, an outline entry): the URL, `Go to destination`, ...
  public func label(forTargetJSON targetJSON: String) async throws(PDFError) -> String {
    try await bridged { try await handle.label(input: .target(targetJson: targetJSON)) }
  }

  /// A label for a typed target, for a tooltip: the URL, the action's name
  /// or `Go to destination`.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func label(for target: AnnotationLinkTarget) async throws(PDFError) -> String {
    try await label(forTargetJSON: try target.json())
  }

  /// Whether the active tool lets taps follow links: it enables `link-nav`,
  /// as `pointer`, `pan` and `form-fill` do.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isNavigationEngaged() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isNavigationEngaged() }
  }

  /// Let taps on the interaction hub follow links, as the web's link
  /// anchors do: under a `link-nav` tool, a tap that goes down and up on one
  /// link activates it, and the outcome arrives on `events`. Handle a `.uri`
  /// once. Check the scheme, show the destination and ask before opening it.
  /// Don't open an `.openedUri` again. A reader that forwards its pointer
  /// samples with `InteractionCapability.dispatchPointer` calls this once
  /// per document.
  /// A drag that starts on a link still scrolls.
  public func registerTapHandler() async throws(PDFError) -> Registration {
    Registration(handle: try await bridged { try await handle.registerTapHandler() })
  }

  /// Finishes when the document closes (at once if it already has) or the
  /// viewer is destroyed. Each read is a new subscription.
  public var events: AsyncStream<LinkEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: LinkEventListener where Event == LinkEvent {
  func onEvent(event: LinkEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The links of an open document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.link` isn't
  ///   set, ``PDFError/Code/notFound`` when the viewer has no such document,
  ///   ``PDFError/Code/notReady`` when it hasn't finished opening, or
  ///   ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func link(for document: DocumentInfo) async throws(PDFError) -> LinkCapability {
    let handle = try await bridged { try await host.link(documentId: document.id) }
    return LinkCapability(handle: handle, viewer: self)
  }
}
