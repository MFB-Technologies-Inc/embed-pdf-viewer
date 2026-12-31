import EmbedPDF

func trustDetails(_ verdict: SignatureVerdict) -> [String] {
  var lines = verdict.trustGaps.map { gap in
    "Couldn't check \(gap.source) (\(gap.reason))"
  }

  guard verdict.summary == .valid,
        verdict.persistedSummary == .valid,
        let source = verdict.trustedThrough
  else {
    lines.append("Signature: \(verdict.summary)")
    lines.append("Loaded file: \(verdict.persistedSummary)")
    lines.append("Certificate trust: \(verdict.trust)")
    if let problem = verdict.trustProblem {
      lines.append("Trust problem: \(problem)")
    }
    return lines
  }

  switch source {
  case let .euTrustedList(name, _, _, service, serviceType, _, issuedAt, refreshedAt):
    lines.append("\(name): \(service) (\(serviceType))")
    lines.append("Issued \(issuedAt), last checked \(refreshedAt)")
  case let .app(name), let .other(name), let .trustList(name, _),
       let .adobeApproved(name, _, _, _), let .adobeEu(name, _, _, _, _):
    lines.append(name)
  @unknown default:
    lines.append("Other source")
  }
  return lines
}
