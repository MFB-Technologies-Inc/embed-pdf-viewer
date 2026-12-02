public import EmbedPDFBindings

/// The haptics provider you hand the viewer: `selection()`, `impact(weight:)`
/// and `notify(kind:)`.
///
/// The viewer calls it on its own engine thread, not the main thread. An
/// implementation that needs the main actor, as UIKit's feedback generators
/// do, hops there itself. `EmbedPDFUI`'s `HapticFeedback` is a ready-made one
/// for iOS and macOS.
public typealias PlatformFeedback = EmbedPDFBindings.PlatformFeedback
/// Installs the feedback plugin with your ``PlatformFeedback`` provider:
/// `ViewerConfig(feedback: FeedbackConfig(provider: provider))`.
///
/// Leave `ViewerConfig.feedback` unset and the plugin isn't installed, so
/// `PDFViewer.feedback()` throws ``PDFError/Code/unsupported``.
public typealias FeedbackConfig = EmbedPDFBindings.FeedbackConfig
/// How strong an impact haptic is: `.light`, `.medium` or `.heavy`.
public typealias FeedbackImpactWeight = EmbedPDFBindings.FeedbackImpactWeight
/// The outcome a notification haptic reports: `.success`, `.warning` or
/// `.error`.
public typealias FeedbackNotifyKind = EmbedPDFBindings.FeedbackNotifyKind

/// The workspace's haptics. Get it with `PDFViewer.feedback()`; the viewer
/// needs `ViewerConfig(feedback: FeedbackConfig(provider: ...))`. It keeps
/// the viewer alive, and after `destroy` every call throws
/// `instance-closed`. It has no event stream: what it does reaches the
/// `PlatformFeedback` provider.
public struct FeedbackCapability: Sendable {
  let handle: FeedbackHandle
  let viewer: PDFViewer

  /// Asks the provider for a selection-change haptic, the small tick of a
  /// picker or a long-press landing on a word.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func selection() async throws(PDFError) {
    try await bridged { try await handle.selection() }
  }

  /// Asks the provider for an impact haptic.
  ///
  /// - Parameter weight: How strong. `nil` passes no weight, and the provider
  ///   picks its own default.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func impact(_ weight: FeedbackImpactWeight? = nil) async throws(PDFError) {
    try await bridged { try await handle.impact(weight: weight) }
  }

  /// Asks the provider for a notification haptic that reports an outcome.
  ///
  /// - Parameter kind: The outcome: success, warning or error.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the viewer is destroyed.
  public func notify(_ kind: FeedbackNotifyKind) async throws(PDFError) {
    try await bridged { try await handle.notify(kind: kind) }
  }
}

extension PDFViewer {
  /// The workspace's haptics, so your own gestures can use the same
  /// provider the viewer's plugins call.
  ///
  /// - Throws: ``PDFError/Code/unsupported`` when `ViewerConfig.feedback` is
  ///   unset, or ``PDFError/Code/instanceClosed`` when the viewer is
  ///   destroyed.
  public func feedback() async throws(PDFError) -> FeedbackCapability {
    FeedbackCapability(handle: try await bridged { try await host.feedback() }, viewer: self)
  }
}
