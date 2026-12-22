public import EmbedPDFBindings
public import Foundation
public import Security

/// A `SignatureSigner` that signs with the `SecKey` it's given, and its
/// certificate chain; a Keychain or Secure Enclave key stays there. Build one from a
/// `SecIdentity` the app imported, or from a key and certificates.
public final class KeychainSigner: SignatureSigner, @unchecked Sendable {
  let key: SecKey
  let chain: [Data]
  let keyAlgorithm: SignatureKeyAlgorithm
  let fieldSize: Int

  /// A signer from an identity the app already holds, such as one it
  /// imported from a PKCS#12 file or found with its own Keychain query.
  ///
  /// It copies the identity's private key and certificate with
  /// `SecIdentityCopyPrivateKey` and `SecIdentityCopyCertificate`. It runs
  /// no Keychain query of its own and sets no access control: any prompt
  /// at signing time comes from the access control the item already has.
  ///
  /// The chain is what `SecTrust` builds from the certificate with the
  /// basic X.509 policy, without evaluating it: the certificates it can
  /// find, leaf first. When it can't build one, the chain is the leaf
  /// alone. Nothing here checks that the chain is trusted.
  ///
  /// - Parameter identity: The signer's identity.
  /// - Throws: `KeychainSignerError.unreadableIdentity` when the key or the
  ///   certificate can't be copied, or `KeychainSignerError.unreadableKey`
  ///   when the key's type or size can't be read.
  public convenience init(identity: SecIdentity) throws {
    var key: SecKey?
    var certificate: SecCertificate?
    guard SecIdentityCopyPrivateKey(identity, &key) == errSecSuccess, let key,
      SecIdentityCopyCertificate(identity, &certificate) == errSecSuccess, let certificate
    else { throw KeychainSignerError.unreadableIdentity }
    try self.init(privateKey: key, certificates: Self.chain(from: certificate))
  }

  /// `certificates` leaf first.
  public init(privateKey: SecKey, certificates: [SecCertificate]) throws {
    guard let attributes = SecKeyCopyAttributes(privateKey) as? [CFString: Any],
      let type = attributes[kSecAttrKeyType] as? String,
      let bits = attributes[kSecAttrKeySizeInBits] as? Int
    else { throw KeychainSignerError.unreadableKey }
    key = privateKey
    chain = certificates.map { SecCertificateCopyData($0) as Data }
    keyAlgorithm = type == (kSecAttrKeyTypeECSECPrimeRandom as String) ? .ecdsa : .rsaPkcs1
    fieldSize = (bits + 7) / 8
  }

  /// The certificates given at init, as DER, leaf first. It reads nothing
  /// and never throws.
  public func certificateChain() throws -> [Data] { chain }
  /// `.ecdsa` for an elliptic-curve key, and `.rsaPkcs1` for any other
  /// key type: this signer never signs with RSA-PSS.
  public func algorithm() -> SignatureKeyAlgorithm { keyAlgorithm }
  /// Always `.sha256`: the signer hashes with SHA-256 whatever the key's
  /// size.
  public func digest() -> SignatureDigest { .sha256 }

  /// Called on the kernel thread, and returns at once: the signing, and any
  /// Face ID or passcode prompt a Keychain item's access control raises,
  /// runs on a global queue, so the viewer keeps serving other calls while
  /// the prompt is up. A cancelled prompt fails with `operation-cancelled`.
  public func sign(message: Data, completion: SignatureSignCompletion) {
    DispatchQueue.global(qos: .userInitiated).async { [self] in
      do {
        completion.finish(signature: try sign(message: message))
      } catch {
        completion.fail(error)
      }
    }
  }

  /// Sign `message` on the calling thread, which waits for any prompt the
  /// key raises. A cancelled prompt throws `operation-cancelled`.
  public func sign(message: Data) throws -> Data {
    let algorithm: SecKeyAlgorithm =
      keyAlgorithm == .ecdsa ? .ecdsaSignatureMessageX962SHA256 : .rsaSignatureMessagePKCS1v15SHA256
    var error: Unmanaged<CFError>?
    guard let signature = SecKeyCreateSignature(key, algorithm, message as CFData, &error) as Data? else {
      let cfError = error?.takeRetainedValue()
      let cancelled = (cfError.map { CFErrorGetCode($0) } ?? 0) == Int(errSecUserCanceled)
      throw ViewerError.Kernel(
        name: cancelled ? "UserCancelled" : "SigningError",
        code: cancelled ? "operation-cancelled" : "operation-failed",
        detail: cfError.map { "\($0)" } ?? "SecKeyCreateSignature failed")
    }
    guard keyAlgorithm == .ecdsa else { return signature }
    do { return try Self.rawECDSA(der: signature, fieldSize: fieldSize) } catch {
      throw ViewerError.Kernel(name: "SigningError", code: "operation-failed", detail: "\(error)")
    }
  }

  /// X9.62 `SEQUENCE { INTEGER r, INTEGER s }` to `r || s`, each left-padded
  /// to `fieldSize` bytes, which is what `epdf-signature-core` expects.
  static func rawECDSA(der: Data, fieldSize: Int) throws -> Data {
    var outer = DERReader(der, malformed: .badSignature)
    var sequence = try outer.take(0x30)
    let r = try sequence.take(0x02).bytes.drop { $0 == 0 }
    let s = try sequence.take(0x02).bytes.drop { $0 == 0 }
    guard r.count <= fieldSize, s.count <= fieldSize else { throw KeychainSignerError.badSignature }
    return Data(repeating: 0, count: fieldSize - r.count) + r + Data(repeating: 0, count: fieldSize - s.count) + s
  }

  static func chain(from leaf: SecCertificate) -> [SecCertificate] {
    var trust: SecTrust?
    guard SecTrustCreateWithCertificates(leaf, SecPolicyCreateBasicX509(), &trust) == errSecSuccess, let trust,
      let chain = SecTrustCopyCertificateChain(trust) as? [SecCertificate]
    else { return [leaf] }
    return chain
  }

  /// An RSA private key from a PKCS#8 PEM (`-----BEGIN PRIVATE KEY-----`).
  public static func privateKey(pkcs8PEM: String) throws -> SecKey {
    // SecKeyCreateWithData takes PKCS#1 for RSA: strip the PKCS#8 wrapper.
    let pkcs1 = try unwrapPKCS8(pemBody(pkcs8PEM))
    let attributes: [CFString: Any] = [kSecAttrKeyType: kSecAttrKeyTypeRSA, kSecAttrKeyClass: kSecAttrKeyClassPrivate]
    var error: Unmanaged<CFError>?
    guard let key = SecKeyCreateWithData(pkcs1 as CFData, attributes as CFDictionary, &error) else {
      throw KeychainSignerError.unreadableKey
    }
    return key
  }

  /// A certificate from a PEM (`-----BEGIN CERTIFICATE-----`).
  public static func certificate(pem: String) throws -> SecCertificate {
    guard let certificate = SecCertificateCreateWithData(nil, try pemBody(pem, else: .unreadableCertificate) as CFData)
    else {
      throw KeychainSignerError.unreadableCertificate
    }
    return certificate
  }

  /// The base64 body of a PEM; `failure` when it isn't base64.
  static func pemBody(_ pem: String, else failure: KeychainSignerError = .unreadableKey) throws -> Data {
    let body = pem.split(whereSeparator: \.isNewline).filter { !$0.hasPrefix("-----") }.joined()
    guard let data = Data(base64Encoded: body) else { throw failure }
    return data
  }

  /// `PrivateKeyInfo { version, algorithm, OCTET STRING privateKey }`.
  static func unwrapPKCS8(_ der: Data) throws -> Data {
    var outer = DERReader(der, malformed: .unreadableKey)
    var info = try outer.take(0x30)
    _ = try info.take(0x02)
    _ = try info.take(0x30)
    return Data(try info.take(0x04).bytes)
  }
}

/// Why a ``KeychainSigner`` or ``TrustAnchors`` couldn't be built from what
/// you gave it.
public enum KeychainSignerError: Error, Sendable {
  /// `unreadableIdentity`: `KeychainSigner.init(identity:)` couldn't copy
  /// the identity's private key or certificate.
  ///
  /// `unreadableKey`: the key's type or size can't be read, or
  /// `KeychainSigner.privateKey(pkcs8PEM:)` got a PEM that isn't base64,
  /// isn't PKCS#8, or holds no RSA private key Security accepts.
  ///
  /// `unreadableCertificate`: `KeychainSigner.certificate(pem:)` got a PEM
  /// that isn't base64 or isn't a DER certificate.
  ///
  /// `badSignature`: the ECDSA signature Security made wasn't the DER the
  /// signer converts to `r || s`. No public call throws it as it is:
  /// `KeychainSigner.sign(message:)` reports it as a `ViewerError` with
  /// `operation-failed`.
  case unreadableIdentity, unreadableKey, unreadableCertificate, badSignature
}

/// A DER TLV reader: definite lengths only, which is all a signature or a
/// key container uses.
struct DERReader {
  var bytes: ArraySlice<UInt8>
  /// What a malformed element throws: `badSignature` for a signature,
  /// `unreadableKey` for a key container.
  let malformed: KeychainSignerError

  init(_ data: Data, malformed: KeychainSignerError) {
    bytes = [UInt8](data)[...]
    self.malformed = malformed
  }

  init(_ slice: ArraySlice<UInt8>, malformed: KeychainSignerError) {
    bytes = slice
    self.malformed = malformed
  }

  /// The value of the next element, which must carry `tag`.
  mutating func take(_ tag: UInt8) throws(KeychainSignerError) -> DERReader {
    guard bytes.popFirst() == tag, let first = bytes.popFirst() else { throw malformed }
    var length = Int(first)
    if first & 0x80 != 0 {
      // 0x80 alone is BER's indefinite length, which DER forbids. Past four
      // length bytes (4 GiB) the shift below could overflow into a negative
      // length, and no key or signature is that long.
      let count = Int(first & 0x7f)
      guard (1...4).contains(count) else { throw malformed }
      length = 0
      for _ in 0..<count {
        guard let b = bytes.popFirst() else { throw malformed }
        length = length << 8 | Int(b)
      }
    }
    guard bytes.count >= length else { throw malformed }
    defer { bytes = bytes.dropFirst(length) }
    return DERReader(bytes.prefix(length), malformed: malformed)
  }
}

/// Trust anchors the app supplies, DER. iOS can't list the system's roots,
/// so anchors are the app's own (its organisation's CA, say).
///
/// Built with `uses` or `name` and at least one certificate, the anchors
/// vouch only for those uses, and a verdict calls them by that name:
/// `PDFViewer.setTrust(_:)` sets them as their ``port()``. Otherwise each
/// anchor vouches for every use, under the name in its certificate, and an
/// empty list, named or not, is no trust at all (`.unknown` with
/// `.noneConfigured`). For a name alone, pass `uses: nil`:
/// `TrustAnchors(der: roots, name: "Our CA", uses: nil)`.
public final class TrustAnchors: SignatureTrust, Sendable {
  /// The anchors, as DER, in the order given.
  public let certificates: [Data]
  /// What the anchors may vouch for, or `nil` for every use.
  public let uses: [SignatureTrustUse]?
  /// What a verdict calls these anchors, or `nil` for the name in each
  /// certificate.
  public let name: String?
  /// The port of anchors built with `uses` or `name` and at least one
  /// certificate, made when they were built.
  let restricted: SignatureTrustPort?

  /// Anchors from DER certificates, kept as they are: this initializer
  /// doesn't parse or check them.
  ///
  /// - Parameter der: The certificates to trust, such as your
  ///   organization's root.
  public init(der: [Data]) {
    certificates = der
    uses = nil
    name = nil
    restricted = nil
  }

  /// Anchors from DER certificates that vouch only for `uses`, called
  /// `name` in a verdict.
  ///
  /// - Parameters:
  ///   - der: The certificates to trust.
  ///   - name: What a verdict calls the source, or `nil` for the name in
  ///     each certificate.
  ///   - uses: What they may vouch for, or `nil` for every use. It has no
  ///     default, so `init(der:)` stays the unchecked one: pass `nil` to
  ///     set only a name.
  /// - Throws: ``PDFError/Code/invalidInput`` for a certificate that can't
  ///   be read, when `uses` or `name` is set. Without either, the
  ///   certificates are kept unchecked, as `init(der:)` keeps them.
  public init(der: [Data], name: String? = nil, uses: [SignatureTrustUse]?) throws(PDFError) {
    certificates = der
    self.uses = uses
    self.name = name
    // No port for an empty list: `trustedCertificates([])` is configured
    // trust with no path, where no anchors at all is none configured.
    guard uses != nil || name != nil, !der.isEmpty else {
      restricted = nil
      return
    }
    restricted = try trustedCertificates(
      der.map { SignatureTrustedCertificate(certificate: $0, uses: uses, signers: nil, name: name) })
  }

  /// Throws `unreadableCertificate` for a PEM that isn't a certificate.
  public init(pem: [String]) throws {
    certificates = try pem.map { SecCertificateCopyData(try KeychainSigner.certificate(pem: $0)) as Data }
    uses = nil
    name = nil
    restricted = nil
  }

  /// Anchors from PEM certificates that vouch only for `uses`, called
  /// `name` in a verdict, as `init(der:name:uses:)`.
  ///
  /// Throws `unreadableCertificate` for a PEM that isn't a certificate.
  public convenience init(pem: [String], name: String? = nil, uses: [SignatureTrustUse]?) throws {
    let der = try pem.map { SecCertificateCopyData(try KeychainSigner.certificate(pem: $0)) as Data }
    try self.init(der: der, name: name, uses: uses)
  }

  /// The anchors as a trust port, for `PDFViewer.setTimestampTrust(_:)` or
  /// ``combineTrust(_:)``: each certificate with `uses` and `name`.
  ///
  /// - Throws: ``PDFError/Code/invalidInput`` for a certificate that can't
  ///   be read.
  public func port() throws(PDFError) -> SignatureTrustPort {
    if let restricted { return restricted }
    return try trustedCertificates(
      certificates.map { SignatureTrustedCertificate(certificate: $0, uses: uses, signers: nil, name: name) })
  }

  /// The anchors validation trusts: ``certificates``, read on the kernel
  /// thread at each validation. It never throws.
  public func anchors() throws -> [Data] { certificates }
}
