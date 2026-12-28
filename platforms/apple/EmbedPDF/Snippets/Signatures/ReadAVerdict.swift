// Turn a signature's verdict into the words a person reads.

import EmbedPDF

func describe(_ verdict: SignatureVerdict) -> [String] {
  var lines: [String] = []

  // What a save would invalidate, else the one summary to show.
  if verdict.invalidationPredicted {
    lines.append("Invalid once you save")
  } else {
    switch verdict.shownSummary {
    case .valid: lines.append("Valid")
    case .validUntrusted where verdict.trust == .unknown: lines.append("Valid, signer not checked")
    case .validUntrusted: lines.append("Valid, signer not trusted")
    case .invalid: lines.append("Invalid")
    case .indeterminate: lines.append("Can't be checked")
    }
  }

  // The certificate's name is a claim until the signature is valid, saved and unsaved.
  let isValid = verdict.summary == .valid && verdict.persistedSummary == .valid
  let name = verdict.signerName ?? "unknown"
  lines.append(isValid ? "Signed by \(name)" : "Certificate holder: \(name)")

  if let stamp = verdict.timestamp, stamp.summary == .valid, let time = stamp.stampedAt {
    lines.append("Signed no later than \(time), says \(stamp.authorityName ?? "its authority")")
  } else if let claimed = verdict.signature.signer.signedAt {
    lines.append("Signed at \(claimed), by the signer's own clock")
  }

  if verdict.revocation == .good, verdict.revocationAnswered {
    lines.append("Certificate not revoked")
  }
  return lines
}
