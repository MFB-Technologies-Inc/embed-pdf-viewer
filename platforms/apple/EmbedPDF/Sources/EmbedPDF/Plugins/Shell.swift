public import EmbedPDFBindings
import Foundation

/// A surface's state: its `id`, whether it's `open`, its `exclusive` tag,
/// its props as a JSON object (`propsJson`, `nil` when it has none), and
/// `focusRequest`.
///
/// `focusRequest` counts the opens that asked for focus since the surface
/// opened, and is 0 once it closes. When it rises, move focus into the
/// surface.
public typealias ShellSurface = EmbedPDFBindings.ShellSurface
/// How a surface opens: an `exclusive` tag, props as a JSON object
/// (`propsJson`), and whether to raise its `focusRequest` (`focus`).
public typealias ShellOpenOptions = EmbedPDFBindings.ShellOpenOptions
/// Everything a document's shell holds, for persist and restore: every
/// surface it has seen, closed ones included, and the open menus in opening
/// order. It leaves out `focusRequest`.
public typealias ShellSnapshot = EmbedPDFBindings.ShellSnapshot
/// A surface opened: its `id` and the props it opened with.
public typealias ShellSurfaceOpenedEvent = EmbedPDFBindings.ShellSurfaceOpenedEvent
/// A surface closed, by `close`, `toggle`, `closeAll`, an exclusive open of
/// another surface, or a snapshot.
public typealias ShellSurfaceClosedEvent = EmbedPDFBindings.ShellSurfaceClosedEvent
/// The menu, by `id`, that opened or closed.
public typealias ShellMenuEvent = EmbedPDFBindings.ShellMenuEvent
/// What ``ShellCapability/events`` delivers: `.surfaceOpened`,
/// `.surfaceClosed`, `.menuOpened` or `.menuClosed`, each carrying its event
/// record.
public typealias ShellEvent = EmbedPDFBindings.ShellEvent

/// Which named surfaces (panels, sheets, inspectors) and menus are open in
/// one document. Pure state: your views decide what a surface looks like
/// and bind to this. Get one with `PDFViewer.shell(for:)`; the viewer needs
/// `ViewerConfig(shell: true)`. A surface's props are a JSON object, given
/// as text or as any `Encodable` that encodes to an object. After its
/// document closes, every call throws `instance-closed`.
public struct ShellCapability: Sendable {
  let handle: ShellHandle
  let viewer: PDFViewer

  /// Whether the surface is open. `false` for one never opened.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isOpen(_ id: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isOpen(id: id) }
  }

  /// `nil` for a surface never opened. The TypeScript plugin keeps
  /// surfaces in a plain object and reads `surfaces[id]`, so an id naming
  /// an `Object.prototype` member (`"constructor"`, `"toString"`) is found
  /// there; it is found here too, closed, with no tag or props.
  public func surface(_ id: String) async throws(PDFError) -> ShellSurface? {
    try await bridged { try await handle.surface(id: id) }
  }

  /// The open surfaces. Integer-like ids come first, then the rest in the
  /// order they were first opened.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func openSurfaces() async throws(PDFError) -> [ShellSurface] {
    try await bridged { try await handle.openSurfaces() }
  }

  /// A tagged open closes every other open surface with the same tag.
  public func open(_ id: String, exclusive: String? = nil, propsJSON: String? = nil) async throws(PDFError) {
    let options = ShellOpenOptions(exclusive: exclusive, propsJson: propsJSON)
    try await bridged { try await handle.openSurface(id: id, options: options) }
  }

  /// Opens a surface with props from any `Encodable` that encodes to a JSON
  /// object.
  ///
  /// A tagged open closes every other open surface with the same tag.
  /// Opening a surface that's already open replaces its tag and props.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when `props` doesn't encode to
  ///   a JSON object, or ``PDFError/Code/instanceClosed`` when the document
  ///   is closed.
  public func open<Props: Encodable & Sendable>(_ id: String, exclusive: String? = nil, props: Props)
    async throws(PDFError)
  {
    try await open(id, exclusive: exclusive, propsJSON: try encoded(props))
  }

  /// Closes a surface. A surface that isn't open is ignored.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func close(_ id: String) async throws(PDFError) {
    try await bridged { try await handle.closeSurface(id: id) }
  }

  /// Opens a closed surface, as `open(_:exclusive:propsJSON:)` does, or
  /// closes an open one.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when `propsJSON` isn't a JSON
  ///   object, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func toggle(_ id: String, exclusive: String? = nil, propsJSON: String? = nil) async throws(PDFError) {
    let options = ShellOpenOptions(exclusive: exclusive, propsJson: propsJSON)
    try await bridged { try await handle.toggleSurface(id: id, options: options) }
  }

  /// Opens a closed surface with props from any `Encodable`, or closes an
  /// open one.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when `props` doesn't encode to
  ///   a JSON object, or ``PDFError/Code/instanceClosed`` when the document
  ///   is closed.
  public func toggle<Props: Encodable & Sendable>(_ id: String, exclusive: String? = nil, props: Props)
    async throws(PDFError)
  {
    try await toggle(id, exclusive: exclusive, propsJSON: try encoded(props))
  }

  /// Change a surface's props without reopening it.
  public func updateProps(of id: String, propsJSON: String) async throws(PDFError) {
    try await bridged { try await handle.updateSurfaceProps(id: id, propsJson: propsJSON) }
  }

  /// Changes a surface's props, from any `Encodable`, without reopening it.
  /// A surface never opened is ignored.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when `props` doesn't encode to
  ///   a JSON object, or ``PDFError/Code/instanceClosed`` when the document
  ///   is closed.
  public func updateProps<Props: Encodable & Sendable>(of id: String, props: Props) async throws(PDFError) {
    try await updateProps(of: id, propsJSON: try encoded(props))
  }

  /// Closes every open surface. Menus stay open.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func closeAll() async throws(PDFError) {
    try await bridged { try await handle.closeAllSurfaces() }
  }

  /// Whether the menu is open.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func isMenuOpen(_ id: String) async throws(PDFError) -> Bool {
    try await bridged { try await handle.isMenuOpen(id: id) }
  }

  /// In opening order; the last is topmost.
  public func openMenus() async throws(PDFError) -> [String] {
    try await bridged { try await handle.openMenus() }
  }

  /// Opens a menu on top of any that are open, which stay open. A menu
  /// that's already open stays where it is.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func openMenu(_ id: String) async throws(PDFError) {
    try await bridged { try await handle.openMenu(id: id) }
  }

  /// Closes one menu, leaving the others open. A menu that isn't open is
  /// ignored.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func closeMenu(_ id: String) async throws(PDFError) {
    try await bridged { try await handle.closeMenu(id: id) }
  }

  /// Opens a closed menu, or closes an open one.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func toggleMenu(_ id: String) async throws(PDFError) {
    try await bridged { try await handle.toggleMenu(id: id) }
  }

  /// Closes every menu, as a click outside or Escape does.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func closeAllMenus() async throws(PDFError) {
    try await bridged { try await handle.closeAllMenus() }
  }

  /// Everything this document's shell holds, for persist and restore.
  public func snapshot() async throws(PDFError) -> ShellSnapshot {
    try await bridged { try await handle.snapshot() }
  }

  /// Puts back what ``snapshot()`` returned, with every `focusRequest` at 0.
  ///
  /// ``events`` gets an event for each surface and menu that opens or
  /// closes.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` when a surface's props aren't a
  ///   JSON object, or ``PDFError/Code/instanceClosed`` when the document is
  ///   closed.
  public func applySnapshot(_ snapshot: ShellSnapshot) async throws(PDFError) {
    try await bridged { try await handle.applySnapshot(snapshot: snapshot) }
  }

  /// Surface and menu events. Finishes when the document closes (at once
  /// if it already has) or the viewer is destroyed.
  /// Each read is a new subscription.
  public var events: AsyncStream<ShellEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }

  private func encoded(_ props: some Encodable) throws(PDFError) -> String {
    do {
      return String(decoding: try JSONEncoder().encode(props), as: UTF8.self)
    } catch {
      throw PDFError(name: "EncodingError", code: .invalidInput, detail: "\(error)")
    }
  }
}

extension ShellSurface {
  /// The props decoded as `Props`, or `nil` when the surface has none.
  public func props<Props: Decodable>(as type: Props.Type) throws -> Props? {
    try propsJson.map { try JSONDecoder().decode(type, from: Data($0.utf8)) }
  }
}

extension ShellSurfaceOpenedEvent {
  /// The props the surface opened with, decoded as `Props`, or `nil` when it
  /// opened without any.
  ///
  /// - Throws: The `JSONDecoder` error when the props don't decode as
  ///   `Props`.
  public func props<Props: Decodable>(as type: Props.Type) throws -> Props? {
    try propsJson.map { try JSONDecoder().decode(type, from: Data($0.utf8)) }
  }
}

extension EventRelay: ShellEventListener where Event == ShellEvent {
  func onEvent(event: ShellEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The surfaces and menus of an open document.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.shell` isn't
  ///   set, ``PDFError/Code/notFound`` when the viewer has no such document,
  ///   ``PDFError/Code/notReady`` when it hasn't finished opening, or
  ///   ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func shell(for document: DocumentInfo) async throws(PDFError) -> ShellCapability {
    let handle = try await bridged { try await host.shell(documentId: document.id) }
    return ShellCapability(handle: handle, viewer: self)
  }
}
