// Fetch documents with a fresh bearer token, sent only to your own host.

import EmbedPDF
import Foundation

private final class RefuseDownloadRedirects: NSObject, URLSessionTaskDelegate {
  func urlSession(
    _ session: URLSession, task: URLSessionTask,
    willPerformHTTPRedirection response: HTTPURLResponse,
    newRequest request: URLRequest
  ) async -> URLRequest? {
    nil
  }
}

final class BearerDocumentFetcher: DocumentFetcher {
  private let session = URLSession(configuration: .ephemeral)
  private let host: String
  private let token: @Sendable () async throws -> String

  init(host: String, token: @escaping @Sendable () async throws -> String) {
    self.host = host
    self.token = token
  }

  deinit { session.finishTasksAndInvalidate() }

  func fetch(url: String, completion: DocumentFetchCompletion) -> any DocumentFetchCancellation {
    FetchTask(
      task: Task { [session, host, token] in
        do {
          guard let url = URL(string: url),
            url.scheme?.lowercased() == "https",
            url.host()?.lowercased() == host.lowercased(),
            (url.port ?? 443) == 443,
            url.user == nil, url.password == nil
          else { throw URLError(.unsupportedURL) }

          var request = URLRequest(url: url)
          request.setValue("Bearer \(try await token())", forHTTPHeaderField: "Authorization")
          try Task.checkCancellation()
          let (data, response) = try await session.data(
            for: request, delegate: RefuseDownloadRedirects())
          // The viewer decides what each status means, so pass it on as it is.
          let status = (response as? HTTPURLResponse)?.statusCode ?? 200
          completion.finish(status: UInt16(clamping: status), bytes: data)
        } catch {
          completion.failWith(
            failure: HostFailure(name: "FetchError", detail: error.localizedDescription))
        }
      })
  }
}

private final class FetchTask: DocumentFetchCancellation {
  private let task: Task<Void, Never>
  init(task: Task<Void, Never>) { self.task = task }
  func cancel() { task.cancel() }
}

func makeViewer(token: @escaping @Sendable () async throws -> String) throws -> PDFViewer {
  try PDFViewer(
    ViewerConfig(), documentFetcher: BearerDocumentFetcher(host: "files.example.com", token: token))
}
