// Give a person a signing key of their own, made on the device and kept in its Keychain.

import EmbedPDF
import Foundation
import Security

/// `certificates` returns the key's certificate and its chain, leaf first: the ones you stored
/// earlier, or new ones the first time.
func personalSigner(
  for userID: String, certificates: @Sendable (SecKey) async throws -> [SecCertificate]
) async throws -> KeychainSigner {
  let key = try signingKey(tag: Data("signing-key.\(userID)".utf8))
  return try KeychainSigner(privateKey: key, certificates: try await certificates(key))
}

private func signingKey(tag: Data) throws -> SecKey {
  let query: [CFString: Any] = [
    kSecClass: kSecClassKey,
    kSecAttrKeyClass: kSecAttrKeyClassPrivate,
    kSecAttrApplicationTag: tag,
    kSecUseDataProtectionKeychain: true,
    kSecReturnRef: true,
  ]
  var found: CFTypeRef?
  let status = SecItemCopyMatching(query as CFDictionary, &found)
  if status == errSecSuccess { return found as! SecKey }
  // Make a key only when there is none. A locked Keychain is another error.
  guard status == errSecItemNotFound else {
    throw NSError(domain: NSOSStatusErrorDomain, code: Int(status))
  }

  let attributes: [CFString: Any] = [
    kSecAttrKeyType: kSecAttrKeyTypeECSECPrimeRandom,
    kSecAttrKeySizeInBits: 256,
    kSecUseDataProtectionKeychain: true,
    kSecPrivateKeyAttrs: [
      kSecAttrIsPermanent: true,
      kSecAttrApplicationTag: tag,
      kSecAttrAccessible: kSecAttrAccessibleWhenUnlockedThisDeviceOnly,
    ] as [CFString: Any],
  ]
  var error: Unmanaged<CFError>?
  guard let key = SecKeyCreateRandomKey(attributes as CFDictionary, &error) else {
    throw error!.takeRetainedValue()
  }
  return key
}
