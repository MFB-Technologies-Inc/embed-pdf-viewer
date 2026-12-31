// Turn a signature's verdict into the words a person reads.

import EmbedPDF

func describe(_ verdict: SignatureVerdict) -> [String] {
  guard verdict.signature.kind == .signature else { return ["Document timestamp"] }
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

  // Label the certificate separately from any name supplied in the PDF.
  let isValid = verdict.summary == .valid && verdict.persistedSummary == .valid
  if let name = verdict.signerName {
    lines.append(isValid ? "Signed by \(name)" : "Certificate holder: \(name)")
  }

  if isValid, let stamp = verdict.timestamp, stamp.summary == .valid, let time = stamp.stampedAt {
    lines.append("Signed no later than \(time), says \(stamp.authorityName ?? "its authority")")
  } else if let claimed = verdict.signature.signer.signedAt {
    lines.append("Time stated in the PDF: \(claimed)")
  }

  if verdict.revocation == .good, verdict.revocationAnswered {
    lines.append("No revocation found at the time checked")
  }
  return lines
}
