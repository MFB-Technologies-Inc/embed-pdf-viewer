// Make a signer from a PKCS#12 file (.p12 or .pfx) and its password.

import EmbedPDF
import Foundation
import Security

func signer(pkcs12: Data, password: String) throws -> KeychainSigner {
  var options: [CFString: Any] = [kSecImportExportPassphrase: password]
  if #available(iOS 18, macOS 15, *) {
    // iOS never stores the import. macOS puts it in the default keychain unless you say this,
    // and macOS 14 always does.
    options[kSecImportToMemoryOnly] = true
  }

  var items: CFArray?
  let status = SecPKCS12Import(pkcs12 as CFData, options as CFDictionary, &items)
  guard status == errSecSuccess else {
    // A wrong password is `errSecAuthFailed`.
    throw NSError(domain: NSOSStatusErrorDomain, code: Int(status))
  }
  guard let first = (items as? [[CFString: Any]])?.first,
    let item = first[kSecImportItemIdentity]
  else {
    // The file opened, but it holds no certificate with its private key.
    throw NSError(domain: NSOSStatusErrorDomain, code: Int(errSecItemNotFound))
  }
  // The array holds a `SecIdentity` under this key, which Core Foundation can't tell Swift.
  let identity = item as! SecIdentity

  // Sign with the file's own chain, leaf first. `KeychainSigner(identity:)` looks the chain up on
  // the device, and misses intermediate certificates that are only in the file.
  var key: SecKey?
  guard let chain = first[kSecImportItemCertChain] as? [SecCertificate], !chain.isEmpty,
    SecIdentityCopyPrivateKey(identity, &key) == errSecSuccess, let key
  else { return try KeychainSigner(identity: identity) }
  return try KeychainSigner(privateKey: key, certificates: chain)
}
