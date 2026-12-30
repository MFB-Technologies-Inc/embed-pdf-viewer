public import EmbedPDFBindings
public import Foundation

/// A fact the holder of a key states inside a signature: an email address, a
/// department, the fingerprint of a record. Its `oid` names the kind, a dotted
/// object identifier, and its `values` hold the encoded values.
///
/// Make one with `emailAddress(_:)`, `text(_:oid:)` or `bytes(_:oid:)`,
/// and read one back with `text` or `bytes`.
///
/// > Important: These are the signer's own words, and nobody verified them. The
/// > signature proves only that the key signed them. Say so wherever you show
/// > one, and don't decide anything on it that the certificate doesn't back.
public typealias SignatureClaimedAttribute = EmbedPDFBindings.SignatureClaimedAttribute
/// Why the facts stated in a signature can't be told: one is there twice
/// (`.repeated`), or can't be read (`.unreadable`).
public typealias SignatureClaimedAttributesProblem = EmbedPDFBindings.SignatureClaimedAttributesProblem
/// Gives the facts a ``SignatureSigner``'s holder states, passed beside it.
/// ``SignatureClaims`` is one with a fixed list.
///
/// `claimedAttributes()` is called once per signing, on the viewer's kernel
/// thread, as the signing starts. Return at once, and never wait there for a
/// call to the viewer, which would never end. What you answer later isn't in
/// that signature. A ``ViewerError`` it throws ends the signing before the key
/// is asked.
public typealias SignatureClaimsProvider = EmbedPDFBindings.SignatureClaimsProvider

/// A ``SignatureClaimsProvider`` that always states the same facts.
public final class SignatureClaims: SignatureClaimsProvider, Sendable {
  private let attributes: [SignatureClaimedAttribute]

  /// - Parameter attributes: The facts to state, each kind once.
  public init(_ attributes: [SignatureClaimedAttribute]) {
    self.attributes = attributes
  }

  /// The facts this was made with.
  public func claimedAttributes() -> [SignatureClaimedAttribute] { attributes }
}

extension SignatureClaimedAttribute {
  /// The kind of fact `emailAddress(_:)` states.
  public static var emailAddressOID: String { claimedEmailAddressOid() }

  /// States an email address, in the type other software knows it by. That type
  /// holds ASCII only: state any other address with `text(_:oid:)`.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for one it can't hold.
  public static func emailAddress(_ address: String) throws(PDFError) -> SignatureClaimedAttribute {
    do { return try claimedEmailAddress(email: whole(address)) } catch { throw PDFError(error) }
  }

  /// States a text.
  ///
  /// - Parameters:
  ///   - text: The text.
  ///   - oid: The kind of fact, a dotted object identifier of your own.
  /// - Throws: ``PDFError/Code/invalidInput`` for an empty text, one with half
  ///   a surrogate pair in it, which can come from an `NSString`, or an `oid`
  ///   that isn't one.
  public static func text(_ text: String, oid: String) throws(PDFError) -> SignatureClaimedAttribute {
    do { return try claimedText(oid: oid, text: whole(text)) } catch { throw PDFError(error) }
  }

  /// States bytes, such as the fingerprint of a record.
  ///
  /// - Parameters:
  ///   - bytes: The bytes.
  ///   - oid: The kind of fact, a dotted object identifier of your own.
  /// - Throws: ``PDFError/Code/invalidInput`` for no bytes, or an `oid` that
  ///   isn't one.
  public static func bytes(_ bytes: Data, oid: String) throws(PDFError) -> SignatureClaimedAttribute {
    do { return try claimedBytes(oid: oid, bytes: bytes) } catch { throw PDFError(error) }
  }

  /// The text it states, an email address included, or `nil` when it doesn't
  /// state exactly one. Nobody verified it.
  public var text: String? { claimedTextOf(attribute: self) }

  /// The bytes it states, or `nil` when it doesn't state exactly one value of
  /// bytes. Nobody verified them.
  public var bytes: Data? { claimedBytesOf(attribute: self) }

  /// `text`, unless it holds half a surrogate pair. A string bridged from an
  /// `NSString` can, and its UTF-8 has U+FFFD there: the signature would state
  /// a text the app never gave.
  private static func whole(_ text: String) throws(PDFError) -> String {
    // Every view of a `String` shows U+FFFD for it, and only the `NSString`
    // still has the half.
    guard text.unicodeScalars.contains("\u{FFFD}") else { return text }
    let bridged = text as NSString
    var index = 0
    while index < bridged.length {
      let unit = bridged.character(at: index)
      index += 1
      guard UTF16.isSurrogate(unit) else { continue }
      guard UTF16.isLeadSurrogate(unit), index < bridged.length,
        UTF16.isTrailSurrogate(bridged.character(at: index))
      else { throw PDFError(.invalidInput, detail: "the text holds half a surrogate pair") }
      index += 1
    }
    return text
  }
}
