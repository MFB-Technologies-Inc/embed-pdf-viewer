// Ask your own server which entries of the EU trusted lists could vouch for a signer.

import EmbedPDF
import Foundation

private final class RefuseTrustRedirects: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest
  ) async -> URLRequest? {
    nil
  }
}

final class ServerListTrust: SignatureTrustProvider {
  private let route: URL
  private let network: URLSession

  init(route: URL, network: URLSession) throws {
    guard network !== URLSession.shared, network.configuration.identifier == nil
    else { throw URLError(.unsupportedURL) }
    self.route = route
    self.network = network
  }

  // Runs on the viewer's thread: return at once, and answer later.
  func trustAnchors(request: SignatureTrustRequest, completion: SignatureTrustCompletion) {
    let route = route
    let network = network
    Task {
      do {
        guard var endpoint = URLComponents(url: route, resolvingAgainstBaseURL: true),
          let items = endpoint.queryItems, items.count == 1, items.first?.name == "version",
          let version = items.first?.value, !version.isEmpty
        else { throw URLError(.unsupportedURL) }
        endpoint.query = nil
        guard endpoint.string == "https://app.example.com/api/trust"
        else { throw URLError(.unsupportedURL) }
        var post = URLRequest(url: route)
        post.httpMethod = "POST"
        post.setValue("application/json", forHTTPHeaderField: "Content-Type")
        post.httpBody = try JSONEncoder().encode(Question(request))
        let (data, response) = try await network.data(
          for: post, delegate: RefuseTrustRedirects())
        guard (response as? HTTPURLResponse)?.statusCode == 200 else { throw URLError(.badServerResponse) }
        completion.finish(answer: try JSONDecoder().decode(Answer.self, from: data).trust)
      } catch {
        // Report a gap. Another source may still establish trust.
        completion.fail(detail: "\(error)")
      }
    }
  }
}

private struct Question: Encodable {
  let use, at, atKind: String
  let certificate: Data
  let candidates: [Data]

  init(_ request: SignatureTrustRequest) {
    use =
      switch request.use {
      case .signatures: "signatures"
      case .certification: "certification"
      case .timestamps: "timestamps"
      }
    at = request.at
    atKind = request.atKind == .timestamp ? "timestamp" : "now"
    certificate = request.certificate
    candidates = request.candidates
  }
}

private struct Answer: Decodable {
  struct Source: Decodable {
    let name: String
    let list, country, provider, service, serviceType, issuedAt, refreshedAt: String?

    var trust: SignatureTrustSource {
      guard let country, let provider, let service, let serviceType, let issuedAt, let refreshedAt else {
        return .trustList(name: name, list: list ?? name)
      }
      // The server checked the list's own signature. This device didn't, and the verdict says so.
      return .euTrustedList(
        name: name, country: country, provider: provider, service: service, serviceType: serviceType,
        publisherChecked: false, issuedAt: issuedAt, refreshedAt: refreshedAt)
    }
  }
  struct Period: Decodable { let from: String; let until: String? }
  struct Anchor: Decodable {
    let certificate: Data
    let uses: [String]
    let source: Source
    let periods: [Period]?
  }
  struct Gap: Decodable { let source: Source; let reason: String; let detail: String? }
  let anchors: [Anchor]
  let missing: [Gap]

  var trust: SignatureTrustAnswer {
    SignatureTrustAnswer(
      anchors: anchors.map { anchor in
        SignatureTrustAnchor(
          certificate: anchor.certificate,
          uses: anchor.uses.compactMap {
            ["signatures": .signatures, "certification": .certification, "timestamps": .timestamps][$0]
          },
          source: anchor.source.trust,
          periods: anchor.periods?.map { SignatureTrustPeriod(from: $0.from, until: $0.until) })
      },
      missing: missing.map { gap in
        let reasons: [String: SignatureTrustGapReason] = [
          "not-loaded": .notLoaded, "out-of-date": .outOfDate, "not-authentic": .notAuthentic,
          "not-understood": .notUnderstood,
        ]
        return SignatureTrustSourceGap(
          source: gap.source.trust, reason: reasons[gap.reason] ?? .other, detail: gap.detail)
      })
  }
}
