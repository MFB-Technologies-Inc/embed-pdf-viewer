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
  guard status == errSecSuccess,
    let first = (items as? [[CFString: Any]])?.first,
    let identity = first[kSecImportItemIdentity]
  else {
    // A wrong password is `errSecAuthFailed`.
    throw NSError(domain: NSOSStatusErrorDomain, code: Int(status))
  }
  // The array holds a `SecIdentity` under this key, which Core Foundation can't tell Swift.
  return try KeychainSigner(identity: identity as! SecIdentity)
}
