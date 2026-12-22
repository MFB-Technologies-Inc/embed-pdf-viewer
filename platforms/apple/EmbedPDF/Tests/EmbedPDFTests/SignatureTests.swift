import CustomDump
import EmbedPDF
import Foundation
import Security
import Testing

extension BaseSuite {
  @Suite struct SignatureTests {
    func opened(_ fixture: String, signer: Bool = true, mode: SignatureMode? = nil) async throws
      -> (PDFViewer, DocumentInfo, SignatureCapability)
    {
      let viewer = try PDFViewer(
        ViewerConfig(interaction: true, annotation: "", form: FormConfig(), signature: SignatureConfig(mode: mode)))
      try await viewer.start()
      if signer { viewer.setSigner(try KeychainSignerTests.testSigner()) }
      let document = try await viewer.open(Fixture.data(fixture))
      let signatures = try await viewer.signatures(for: document)
      _ = try await signatures.refresh()
      return (viewer, document, signatures)
    }

    func unsignedField(_ signatures: SignatureCapability) async throws -> FormFieldRef {
      let fields = try await signatures.unsignedFields()
      return try #require(fields.first).field
    }

    /// `sign`'s input with the artwork as its mark. The mark is the
    /// appearance the engine draws into the widget; the TypeScript's `sign`
    /// sends it unconditionally (`write/sign.ts`, `appearance: { pdf }`), so
    /// a signing without one is refused by the engine.
    func signInput(_ field: FormFieldRef) throws -> SignatureSignInput {
      SignatureSignInput(field: field, mark: .source(bytes: try Fixture.data("signature_artwork")))
    }

    /// `finish` (D-2): with no mark drawn the field is missing and nothing is
    /// signed; with a mark drawn the same call seals it, and `canFinish` goes
    /// from true to false.
    @Test func finishListsAMarklessFieldThenSealsIt() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      #expect(try await signatures.canFinish())
      let field = try await unsignedField(signatures)
      guard case let .incomplete(missing, invalid) = try await signatures.finish() else {
        Issue.record("expected incomplete")
        return
      }
      expectNoDifference(missing.map(\.fieldRef), [field])
      #expect(invalid.isEmpty)
      #expect(try await signatures.pending() == nil)
      #expect(try await signatures.signatures().allSatisfy { !$0.signed })
      try await signatures.fill(field, with: .source(bytes: Fixture.data("signature_artwork")))
      guard case let .signed(signed, result) = try await signatures.finish() else {
        Issue.record("expected signed")
        return
      }
      expectNoDifference(signed, field)
      #expect(result.signature.signed)
      #expect(try await !signatures.canFinish())
    }

    /// `finish` checks the form first: a required text field left empty is
    /// missing; once it holds a value the same call signs, under a signer
    /// passed with the call.
    @Test func finishListsARequiredEmptyFieldThenSignsOnceItIsFilled() async throws {
      let (viewer, document, signatures) = try await opened("unsigned_sigfield", signer: false)
      let form = try await viewer.form(for: document)
      try await form.refresh()
      let page = try #require(try await viewer.pages(of: document).first).page
      let email = try await form.create(
        FormCreateFieldInput(family: .text, name: "email", page: page, bounds: Rect(x: 40, y: 60, width: 160, height: 24)))
      _ = try await form.update(email.fieldRef, FormFieldPatch(required: true))
      let field = try await unsignedField(signatures)
      try await signatures.fill(field, with: .source(bytes: Fixture.data("signature_artwork")))
      let options = SignatureFinishOptions(field: field)
      let signer = try KeychainSignerTests.testSigner()
      guard case let .incomplete(missing, _) = try await signatures.finish(options, with: signer) else {
        Issue.record("expected incomplete")
        return
      }
      expectNoDifference(missing.map(\.name), ["email"])
      _ = try await form.setValue(.value(value: "dana@example.com"), for: email.fieldRef)
      guard case let .signed(signed, result) = try await signatures.finish(options, with: signer) else {
        Issue.record("expected signed")
        return
      }
      expectNoDifference(signed, field)
      #expect(result.signature.signed)
    }

    /// Without a key, `finish` throws before it writes anything.
    @Test func finishWithoutAKeyThrowsInvalidInput() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield", signer: false)
      let field = try await unsignedField(signatures)
      try await signatures.fill(field, with: .source(bytes: Fixture.data("signature_artwork")))
      await #expect {
        try await signatures.finish()
      } throws: {
        ($0 as? PDFError)?.code == .invalidInput
      }
      #expect(try await signatures.signatures().allSatisfy { !$0.signed })
    }

    @Test func twoApprovalsAreListed() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      let got1 = try await signatures.signatures().count
      expectNoDifference(got1, 2)
      let protection = try await signatures.protection()
      expectNoDifference(protection?.judged, .annotate)
      let snapshot = try #require(try await signatures.snapshot())
      expectNoDifference(snapshot.revisions.count, 3)
    }

    @Test func aCertificationIsNamed() async throws {
      let (_, _, signatures) = try await opened("signed_certified")
      let protection = try await signatures.protection()
      expectNoDifference(protection?.certification?.permission, 2)
    }

    @Test func aFieldSignsAndValidatesUntrusted() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      let field = try await unsignedField(signatures)
      let done = try await signatures.sign(try signInput(field))
      expectNoDifference(done.signature.signed, true)
      expectNoDifference(done.status, .completed)
      let verdict = try await signatures.validate(field)
      expectNoDifference(verdict.integrity, .valid)
      expectNoDifference(verdict.summary, .validUntrusted)
    }

    @Test func withoutAnchorsASignatureIsValidUntrusted() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      let verdicts = try await signatures.validate()
      #expect(!verdicts.isEmpty)
      #expect(verdicts.allSatisfy { $0.summary != .valid })
    }

    @Test func theTestCertificateAsAnAnchorIsTrusted() async throws {
      let (viewer, _, signatures) = try await opened("unsigned_sigfield")
      viewer.setTrust(try TrustAnchors(pem: [Fixture.text("TEST-ONLY-signer", ext: "pem")]))
      let field = try await unsignedField(signatures)
      _ = try await signatures.sign(try signInput(field))
      let verdict = try await signatures.validate(field)
      expectNoDifference(verdict.trust, .trusted)
      expectNoDifference(verdict.summary, .valid)
    }

    @Test func aCancelledSignerLeavesNothingPending() async throws {
      let (viewer, _, signatures) = try await opened("unsigned_sigfield", signer: false)
      viewer.setSigner(CancellingSigner())
      let field = try await unsignedField(signatures)
      await #expect {
        _ = try await signatures.sign(try signInput(field))
      } throws: { error in
        (error as? PDFError)?.code == .operationCancelled
      }
      let got2 = try await signatures.pending()
      expectNoDifference(got2, nil)
      let got3 = try await signatures.isBusy()
      expectNoDifference(got3, false)
    }

    @Test func aVisualFillNeedsNoSigner() async throws {
      // The host's key is a function over the viewer's signer, so the mode
      // is `.sign` unless the config asks for `.visual` (`authority.ts`
      // `getMode`).
      let (_, _, signatures) = try await opened("unsigned_sigfield", signer: false, mode: .visual)
      let got4 = try await signatures.mode()
      expectNoDifference(got4, .visual)
      // Without a signer the field still may be filled with a mark.
      let field = try await unsignedField(signatures)
      let got5 = try await signatures.canFill(field)
      expectNoDifference(got5, true)
      try await signatures.fill(field, with: .source(bytes: Fixture.data("signature_artwork")))
      try await signatures.clearField(field)
    }

    @Test func settingASignerTurnsSigningOn() async throws {
      let (viewer, _, signatures) = try await opened("unsigned_sigfield", signer: false)
      // `canSign(field)` is the session's permission (`doc.sign`), as the
      // TypeScript's `canSign` is; the signer decides the mode.
      // The host's key resolves the viewer's signer per signing: without
      // one a signing is refused `invalid-input`, with one it seals.
      let field = try await unsignedField(signatures)
      let got6 = try await signatures.mode()
      expectNoDifference(got6, .sign)
      await #expect {
        _ = try await signatures.sign(try signInput(field))
      } throws: { error in
        (error as? PDFError)?.code == .invalidInput
      }
      viewer.setSigner(try KeychainSignerTests.testSigner())
      let got7 = try await signatures.canSign(field)
      expectNoDifference(got7, true)
      let got8 = try await signatures.sign(try signInput(field))
      expectNoDifference(got8.status, .completed)
    }

    @Test func aStampMarkFillsAField() async throws {
      let viewer = try PDFViewer(
        ViewerConfig(
          interaction: true, annotation: "", form: FormConfig(), stamp: StampConfig(),
          signature: SignatureConfig()))
      try await viewer.start()
      let stamps = try await viewer.stamps()
      let library = try await stamps.importLibrary(
        Fixture.data("signature_artwork"), options: StampImportOptions(kind: .signature, libraryKind: "signatures"))
      let asset = try #require(try await stamps.assets(StampAssetFilter(libraryId: library)).first)
      let document = try await viewer.open(Fixture.data("unsigned_sigfield"))
      let signatures = try await viewer.signatures(for: document)
      _ = try await signatures.refresh()
      let field = try await unsignedField(signatures)
      try await signatures.fill(field, with: .asset(assetId: asset.id))
    }

    @Test func aFreeMarkIsAStamp() async throws {
      let (viewer, document, signatures) = try await opened("unsigned_sigfield", signer: false)
      let page = try await viewer.pages(of: document)[0].page
      let result = try await signatures.place(
        .source(bytes: Fixture.data("signature_artwork")),
        at: .free(page: page, at: Point(x: 50, y: 50), targetWidth: nil, rotation: nil))
      guard case .placed = result else {
        Issue.record("expected a placed annotation, got \(result)")
        return
      }
    }

    @Test func aTwoPhaseSigningParksThenAborts() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield", signer: false)
      let field = try await unsignedField(signatures)
      let prepared = try await signatures.prepareSignature(SignaturePrepareInput(field: field))
      expectNoDifference(prepared.digest.count, 32)
      let got9 = try await signatures.pending()?.signingId
      expectNoDifference(got9, prepared.signingId)
      try await signatures.cancelPending()
      let got10 = try await signatures.pending()
      expectNoDifference(got10, nil)
    }

    @Test func aChangeAfterTheSignatureIsAnalyzed() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      let analysis = try await signatures.analyzeChanges(since: 0, until: .persisted)
      expectNoDifference(analysis.laterRevisions, 1)
      expectNoDifference(analysis.verdict, .permitted)
      let revision = try await signatures.readRevision(try #require(try await signatures.signatures().first).field)
      expectNoDifference(revision.prefix(5), Data("%PDF-".utf8))
    }

    @Test func settingTheTargetIsObserved() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      let field = try await unsignedField(signatures)
      let stream = signatures.events
      try await signatures.setTarget(field)
      let got11 = try await signatures.target()
      expectNoDifference(got11, field)
      for await event in stream {
        if case .targetChanged(let changed) = event {
          expectNoDifference(changed, field)
          break
        }
      }
    }

    @Test func aClosedDocumentsCapabilityThrows() async throws {
      let (viewer, document, signatures) = try await opened("signed_two_approvals")
      try await viewer.close(document)
      await #expect {
        _ = try await signatures.snapshot()
      } throws: { error in
        let error = error as? PDFError
        return error?.code == .instanceClosed && error?.name == "PluginError"
      }
    }

    @Test func aPendingSignatureDoesNotBlockTheViewer() async throws {
      let (viewer, document, signatures) = try await opened("unsigned_sigfield", signer: false)
      let (held, continuation) = AsyncStream<(Data, SignatureSignCompletion)>.makeStream()
      let keychain = try KeychainSignerTests.testSigner()
      viewer.setSigner(HeldSigner(keychain, held: continuation))
      let field = try await unsignedField(signatures)
      let signing = Task { try await signatures.sign(try signInput(field)) }
      var iterator = held.makeAsyncIterator()
      let (message, completion) = try #require(await iterator.next())
      // The signer has not answered, and the viewer still serves calls.
      let pages = try await viewer.pages(of: document)
      expectNoDifference(pages.count, 1)
      let status = try await signatures.status()
      expectNoDifference(status, .ready)
      completion.finish(signature: try keychain.sign(message: message))
      let done = try await signing.value
      expectNoDifference(done.signature.signed, true)
    }

    @Test func aSignerNamedByTheCallSigns() async throws {
      let signer = try KeychainSignerTests.testSigner()
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      let field = try await unsignedField(signatures)
      let done = try await signatures.sign(try signInput(field), with: signer)
      expectNoDifference(done.status, .completed)
    }

    @Test func droppingTheStreamUnsubscribes() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      let task = Task { for await _ in signatures.events {} }
      try await Task.sleep(for: .milliseconds(20))
      task.cancel()
      _ = await task.value
      _ = try await signatures.refresh()
    }

    /// Start `body` in a task, cancel it at once, and expect either a result
    /// or `operation-cancelled`; the capability stays usable.
    func cancels<T: Sendable>(
      _ signatures: SignatureCapability, _ body: @escaping @Sendable () async throws -> T
    ) async throws {
      let task = Task { try await body() }
      task.cancel()
      do { _ = try await task.value } catch { expectNoDifference((error as? PDFError)?.code, .operationCancelled) }
      _ = try await signatures.status()
    }

    @Test func refreshCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      try await cancels(signatures) { try await signatures.refresh() }
    }

    @Test func validateCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      try await cancels(signatures) { try await signatures.validate() }
    }

    @Test func validateFieldCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      let field = try #require(try await signatures.signatures().first).field
      try await cancels(signatures) { try await signatures.validate(field) }
    }

    @Test func analyzeChangesCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      try await cancels(signatures) { try await signatures.analyzeChanges(since: 0) }
    }

    @Test func readRevisionCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      let field = try #require(try await signatures.signatures().first).field
      try await cancels(signatures) { try await signatures.readRevision(field) }
    }

    @Test func signCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      let field = try await unsignedField(signatures)
      try await cancels(signatures) { try await signatures.sign(try signInput(field)) }
    }

    @Test func finishCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      try await cancels(signatures) { try await signatures.finish() }
    }

    /// A `finish` cancelled while the signer is held, as a PIN prompt holds
    /// it, throws `operation-cancelled` and seals nothing, even when the
    /// signer answers after the cancel.
    @Test func aFinishCancelledWhileTheSignerIsHeldSealsNothing() async throws {
      let (viewer, _, signatures) = try await opened("unsigned_sigfield", signer: false)
      let (held, continuation) = AsyncStream<(Data, SignatureSignCompletion)>.makeStream()
      let keychain = try KeychainSignerTests.testSigner()
      viewer.setSigner(HeldSigner(keychain, held: continuation))
      let field = try await unsignedField(signatures)
      try await signatures.fill(field, with: .source(bytes: Fixture.data("signature_artwork")))
      let finishing = Task { try await signatures.finish() }
      var iterator = held.makeAsyncIterator()
      let (message, completion) = try #require(await iterator.next())
      finishing.cancel()
      completion.finish(signature: try keychain.sign(message: message))
      await #expect {
        _ = try await finishing.value
      } throws: {
        ($0 as? PDFError)?.code == .operationCancelled
      }
      _ = try await signatures.refresh()
      #expect(try await signatures.signatures().allSatisfy { !$0.signed })
      #expect(try await signatures.pending() == nil)
      #expect(try await signatures.canFinish())
    }

    /// A `fill` that has started and is cancelled before it writes draws
    /// nothing, and the field can be filled afterwards. A signing queued
    /// behind the fill holds the kernel thread while the fill is cancelled.
    @Test func aFillCancelledWhileTheKernelIsHeldDrawsNothing() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      let (first, second) = (KernelHoldingSigner(), KernelHoldingSigner())
      defer {
        first.release()
        second.release()
      }
      let field = try await unsignedField(signatures)
      let mark = SignatureMark.source(bytes: try Fixture.data("signature_artwork"))
      // No field has this name, so neither signing writes anything.
      let nowhere = SignatureSignInput(field: .fqn(name: "no such field"))
      let ahead = Task { try await signatures.sign(nowhere, with: first) }
      await first.held()
      // The calls reach the kernel's queue from other threads: the waits keep
      // them in this order.
      let filling = Task { try await signatures.fill(field, with: mark) }
      try await Task.sleep(for: .milliseconds(200))
      let behind = Task { try await signatures.sign(nowhere, with: second) }
      try await Task.sleep(for: .milliseconds(200))
      first.release()
      await second.held()
      filling.cancel()
      second.release()
      await #expect {
        try await filling.value
      } throws: {
        ($0 as? PDFError)?.code == .operationCancelled
      }
      await #expect(throws: PDFError.self) { try await ahead.value }
      await #expect(throws: PDFError.self) { try await behind.value }
      // `finish` lists a field with no mark as missing.
      guard case let .incomplete(missing, _) = try await signatures.finish() else {
        Issue.record("expected incomplete")
        return
      }
      expectNoDifference(missing.map(\.fieldRef), [field])
      try await signatures.fill(field, with: mark)
      guard case .signed = try await signatures.finish() else {
        Issue.record("expected signed")
        return
      }
    }

    @Test func prepareSignatureCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      let field = try await unsignedField(signatures)
      try await cancels(signatures) { try await signatures.prepareSignature(SignaturePrepareInput(field: field)) }
    }

    @Test func completeSignatureCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      try await cancels(signatures) { try? await signatures.completeSignature("none", cms: Data([0x30, 0])) }
    }

    @Test func cancelPendingCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield")
      try await cancels(signatures) { try await signatures.cancelPending() }
    }

    @Test func fillCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield", signer: false)
      let field = try await unsignedField(signatures)
      let artwork = try Fixture.data("signature_artwork")
      try await cancels(signatures) { try await signatures.fill(field, with: .source(bytes: artwork)) }
    }

    @Test func clearFieldCancelsWhenTheTaskIsCancelled() async throws {
      let (_, _, signatures) = try await opened("unsigned_sigfield", signer: false)
      let field = try await unsignedField(signatures)
      try await cancels(signatures) { try await signatures.clearField(field) }
    }

    @Test func placeCancelsWhenTheTaskIsCancelled() async throws {
      let (viewer, document, signatures) = try await opened("unsigned_sigfield", signer: false)
      let page = try await viewer.pages(of: document)[0].page
      let artwork = try Fixture.data("signature_artwork")
      try await cancels(signatures) {
        try await signatures.place(
          .source(bytes: artwork), at: .free(page: page, at: Point(x: 50, y: 50), targetWidth: nil, rotation: nil))
      }
    }

    // MARK: - D-1 (2026-12-07): the signature's room

    /// `opened(_:signer:)`, with the viewer destroyed when `body` returns or
    /// throws, so a failed `#require` or a thrown call leaks no viewer into
    /// the next test.
    func withOpened<T>(
      _ fixture: String, signer: Bool = true,
      _ body: (PDFViewer, SignatureCapability) async throws -> T
    ) async throws -> T {
      let (viewer, _, signatures) = try await opened(fixture, signer: signer)
      do {
        let result = try await body(viewer, signatures)
        try await viewer.destroy()
        return result
      } catch {
        try? await viewer.destroy()
        throw error
      }
    }

    /// A room of 32768 asked of `sign`, `prepareSignature` and `finish` is
    /// the room the file holds (#1207): the gap the signed signature's byte
    /// range leaves, and the prepared signing's `contentsSizeBytes`.
    @Test func aRoomAskedForReachesTheFile() async throws {
      try await withOpened("unsigned_sigfield") { _, signatures in
        var input = try signInput(try await unsignedField(signatures))
        input.contentsSizeBytes = 32768
        let signed = try await signatures.sign(input)
        #expect(signed.signature.signed)
        expectNoDifference(try roomOf(signed.signature), 32768)
      }
      try await withOpened("unsigned_sigfield", signer: false) { _, signatures in
        let prepared = try await signatures.prepareSignature(
          SignaturePrepareInput(field: try await unsignedField(signatures), contentsSizeBytes: 32768))
        expectNoDifference(prepared.contentsSizeBytes, 32768)
        try await signatures.cancelPending()
      }
      try await withOpened("unsigned_sigfield") { _, signatures in
        try await signatures.fill(
          try await unsignedField(signatures), with: .source(bytes: Fixture.data("signature_artwork")))
        let finished = try await signatures.finish(SignatureFinishOptions(contentsSizeBytes: 32768))
        guard case let .signed(_, result) = finished else {
          Issue.record("expected signed, got \(finished)")
          return
        }
        expectNoDifference(try roomOf(result.signature), 32768)
      }
    }

    /// A room the key's signature can't fit (128), or one past 4 MiB, is
    /// refused before the key is asked to sign, with upstream's text and
    /// `operationFailed`, by `sign`, `prepareSignature` and `finish` alike;
    /// nothing is sealed or left pending. A prepare measures no key, so its
    /// 128 is the engine's range refusal.
    @Test func aRoomOutOfRangeIsRefusedBeforeTheKeySigns() async throws {
      let range = "contentsSize must be an integer in [256, 4194304]"
      try await withOpened("unsigned_sigfield", signer: false) { viewer, signatures in
        let signer = CountingSigner(try KeychainSignerTests.testSigner())
        viewer.setSigner(signer)
        let field = try await unsignedField(signatures)
        let artwork = try Fixture.data("signature_artwork")
        for (room, text) in [
          (UInt32(128), "and 128 were asked for: pass `contentsSizeBytes: 4096`"),
          (UInt32(5 * 1024 * 1024), range),
        ] {
          var input = try signInput(field)
          input.contentsSizeBytes = room
          let calls: [(String, String, () async throws -> Void)] = [
            ("sign", text, { _ = try await signatures.sign(input) }),
            ("prepare", range, {
              _ = try await signatures.prepareSignature(SignaturePrepareInput(field: field, contentsSizeBytes: room))
            }),
            ("finish", text, {
              try await signatures.fill(field, with: .source(bytes: artwork))
              _ = try await signatures.finish(SignatureFinishOptions(contentsSizeBytes: room))
            }),
          ]
          for (call, expected, run) in calls {
            await #expect("\(call) \(room)") {
              try await run()
            } throws: { error in
              guard let error = error as? PDFError else { return false }
              return error.code == .operationFailed && error.detail.contains(expected)
            }
            #expect(try await signatures.pending() == nil, "\(call) \(room)")
            #expect(try await signatures.signatures().allSatisfy { !$0.signed }, "\(call) \(room)")
          }
        }
        expectNoDifference(signer.calls, 0)
      }
    }

    /// An authority's `maxCmsBytes` reaches the room's reckoning: one past 4
    /// MiB is refused as upstream refuses it, before the key signs and before
    /// the transport posts anything.
    @Test func anAuthoritysMaxCmsBytesOutOfRangeIsRefusedBeforeTheKeySigns() async throws {
      try await withOpened("unsigned_sigfield", signer: false) { viewer, signatures in
        let signer = CountingSigner(try KeychainSignerTests.testSigner())
        viewer.setSigner(signer)
        let transport = CountingTransport()
        viewer.setSignatureTransport(transport)
        let authority = SignatureTimestampAuthority(
          url: "https://tsa.example/stamp", retries: 0, maxCmsBytes: 5 * 1024 * 1024)
        var input = try signInput(try await unsignedField(signatures))
        input.timestampAuthority = .http(authority: authority)
        await #expect {
          _ = try await signatures.sign(input)
        } throws: { error in
          guard let error = error as? PDFError else { return false }
          return error.code == .invalidInput
            && error.detail.contains("maxCmsBytes must be a whole number of bytes from 1 to 4194304")
        }
        expectNoDifference(signer.calls, 0)
        expectNoDifference(transport.posts, 0)
        // The control: the same authority without `maxCmsBytes` is posted to.
        input.timestampAuthority = .http(
          authority: SignatureTimestampAuthority(url: "https://tsa.example/stamp", retries: 0))
        _ = try? await signatures.sign(input)
        expectNoDifference(transport.posts, 1)
      }
    }

    /// The test certificate, DER.
    static func testCertificate() throws -> Data {
      SecCertificateCopyData(try KeychainSigner.certificate(pem: Fixture.text("TEST-ONLY-signer", ext: "pem"))) as Data
    }

    /// The first `.validated` event's verdicts and document verdict, or
    /// `nil` when none comes within `limit`, so a lost event fails the test
    /// instead of hanging it.
    static func firstValidated(
      _ events: AsyncStream<SignatureEvent>, within limit: Duration = .seconds(10)
    ) async -> ([SignatureVerdict], SignatureDocumentVerdict?)? {
      await withTaskGroup(of: ([SignatureVerdict], SignatureDocumentVerdict?)?.self) { group in
        group.addTask {
          for await event in events {
            if case let .validated(verdicts, document) = event { return (verdicts, document) }
          }
          return nil
        }
        group.addTask {
          try? await Task.sleep(for: limit)
          return nil
        }
        let first = await group.next() ?? nil
        group.cancelAll()
        return first
      }
    }

    /// A field of `unsigned_sigfield` sealed with the test signer, and its
    /// capability.
    func sealed() async throws -> (PDFViewer, SignatureCapability, FormFieldRef) {
      let (viewer, _, signatures) = try await opened("unsigned_sigfield")
      let field = try await unsignedField(signatures)
      _ = try await signatures.sign(try signInput(field))
      return (viewer, signatures, field)
    }

    /// The document verdict is read from every signature's, and the
    /// `.validated` event carries the same one.
    @Test func documentVerdictReadsTheWholeDocument() async throws {
      let (_, _, signatures) = try await opened("signed_two_approvals")
      let before = try await signatures.documentVerdict()
      #expect(before == nil, "nothing validated yet")
      let events = signatures.events
      let verdicts = try await signatures.validate()
      let document = try #require(try await signatures.documentVerdict())
      #expect(verdicts.contains(document.decidedBy))
      #expect(verdicts.contains(document.coverage.last))
      expectNoDifference(document.summary, document.decidedBy.summary)
      #expect(document.summary != .valid, "no anchors are set")
      let carried = try #require(await Self.firstValidated(events), "a .validated event")
      expectNoDifference(carried.1, document)
    }

    /// A trust change marks the verdicts pending at once, then checks them
    /// again under the new trust.
    @Test func aTrustChangeMarksVerdictsPendingAndChecksAgain() async throws {
      let (viewer, signatures, field) = try await sealed()
      let untrusted = try await signatures.validate(field)
      expectNoDifference(untrusted.summary, .validUntrusted)
      let pendingBefore = try await signatures.hasPendingVerdicts()
      #expect(!pendingBefore)
      let events = signatures.events
      viewer.setTrust(try trustedCertificates([SignatureTrustedCertificate(certificate: Self.testCertificate())]))
      let pending = try await signatures.hasPendingVerdicts()
      #expect(pending, "pending at once")
      let rechecked = try #require(await Self.firstValidated(events), "a .validated event")
      expectNoDifference(rechecked.0.map(\.summary), [.valid])
      let settled = try await signatures.hasPendingVerdicts()
      #expect(!settled)
      let failed = try await signatures.hasValidationFailed()
      #expect(!failed)
    }

    /// The source that vouches is named in the verdict: an entry's own name,
    /// or what `TrustAnchors` was built with.
    @Test func trustedCertificatesNamesTheSourceThatVouches() async throws {
      let (viewer, signatures, field) = try await sealed()
      let certificate = try Self.testCertificate()
      viewer.setTrust(
        combineTrust([
          try trustedCertificates([SignatureTrustedCertificate(certificate: certificate, uses: [.timestamps], name: "Clock")]),
          try trustedCertificates([SignatureTrustedCertificate(certificate: certificate, name: "Signing root")]),
        ]))
      let verdict = try await signatures.validate(field)
      expectNoDifference(verdict.summary, .valid)
      expectNoDifference(verdict.trustedThrough, .app(name: "Signing root"))
      expectNoDifference(verdict.qualification, nil, "native verdicts carry no qualified status")

      viewer.setTrust(combineTrust([combineTrust([])]))
      let unconfigured = try await signatures.validate(field)
      expectNoDifference(unconfigured.trustProblem, .noneConfigured, "no port configured is not a missing path")

      viewer.setTrust(try TrustAnchors(der: [certificate], name: "Our CA", uses: [.signatures]))
      let named = try await signatures.validate(field)
      expectNoDifference(named.trustedThrough, .app(name: "Our CA"))
      viewer.setTrust(try TrustAnchors(der: [certificate], uses: [.timestamps]))
      let notForSigning = try await signatures.validate(field)
      #expect(notForSigning.summary != .valid)
      expectNoDifference(notForSigning.trustedThrough, nil)
      // No certificate, named or limited, is no trust at all.
      for empty in [
        try TrustAnchors(der: [], name: "Nobody", uses: nil), try TrustAnchors(der: [], uses: [.signatures]),
      ] {
        viewer.setTrust(empty)
        let none = try await signatures.validate(field)
        expectNoDifference(none.trust, .unknown)
        expectNoDifference(none.trustProblem, .noneConfigured)
      }
      let unreadable = #expect(throws: PDFError.self) {
        try trustedCertificates([SignatureTrustedCertificate(certificate: Data([1, 2, 3]))])
      }
      expectNoDifference(unreadable?.code, .invalidInput)
    }

    /// Timestamp trust is its own setting: setting it changes nothing the
    /// validation trusts, and clearing it leaves the trust as it was.
    @Test func timestampTrustIsSetApartFromTrust() async throws {
      let (viewer, signatures, field) = try await sealed()
      let port = try TrustAnchors(der: [Self.testCertificate()], uses: [.timestamps]).port()
      viewer.setTimestampTrust(port)
      let set = try await signatures.settings().hasTimestampTrust
      #expect(set)
      let verdict = try await signatures.validate(field)
      expectNoDifference(verdict.summary, .validUntrusted, "timestamp trust vouches for no signer")
      viewer.setTimestampTrust(nil)
      let cleared = try await signatures.settings().hasTimestampTrust
      #expect(!cleared)
    }

    /// `validationRevocation` set in the config reads back as set, and a
    /// patch clears it.
    @Test func validationRevocationRoundTripsThroughTheConfig() async throws {
      let route = SignatureRevocationRoute(url: "https://example.com/revocation")
      let viewer = try PDFViewer(
        ViewerConfig(
          interaction: true, form: FormConfig(), signature: SignatureConfig(validationRevocation: route)))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data("signed_two_approvals"))
      let signatures = try await viewer.signatures(for: document)
      let configured = try await signatures.settings().hasValidationRevocation
      #expect(configured)
      try await signatures.updateSettings(SignatureSettingsPatch(clearValidationRevocation: true))
      let cleared = try await signatures.settings().hasValidationRevocation
      #expect(!cleared)
      try await signatures.updateSettings(SignatureSettingsPatch(validationRevocation: route))
      let again = try await signatures.settings().hasValidationRevocation
      #expect(again)
      try await signatures.resetSettings()
      let reset = try await signatures.settings().hasValidationRevocation
      #expect(reset, "the config's value comes back")
      try await viewer.destroy()
    }
  }
}

/// The room a sealed signature's `/Contents` holds in the file, in bytes: the
/// gap its byte range leaves, without the two brackets, as hex digits.
/// (`contentsSizeBytes` on the signature is the CMS it holds, not the room.)
func roomOf(_ info: SignatureInfo) throws -> UInt64 {
  let range = try #require(info.byteRange, "a sealed signature has a byte range")
  try #require(range.count == 4)
  // The gap starts at the first part's end and holds at least its two brackets.
  try #require(range[0] <= UInt64.max - 2 && range[1] <= UInt64.max - 2 - range[0], "\(range)")
  try #require(range[2] >= range[0] + range[1] + 2, "\(range)")
  return (range[2] - range[0] - range[1] - 2) / 2
}

/// The test key, counting the times it is asked to sign.
final class CountingSigner: SignatureSigner, @unchecked Sendable {
  let signer: KeychainSigner
  private let lock = NSLock()
  private var count = 0

  init(_ signer: KeychainSigner) { self.signer = signer }

  var calls: Int { lock.withLock { count } }

  func certificateChain() throws -> [Data] { try signer.certificateChain() }
  func algorithm() -> SignatureKeyAlgorithm { signer.algorithm() }
  func digest() -> SignatureDigest { signer.digest() }
  func sign(message: Data, completion: SignatureSignCompletion) {
    lock.withLock { count += 1 }
    signer.sign(message: message, completion: completion)
  }
}

/// A transport that counts its posts and fails each one.
final class CountingTransport: SignatureTransport, @unchecked Sendable {
  private let lock = NSLock()
  private var count = 0

  /// How many requests were posted.
  var posts: Int { lock.withLock { count } }

  /// Counts the request and answers it with a failure.
  func post(request: SignatureTransportRequest, completion: SignatureTransportCompletion) {
    lock.withLock { count += 1 }
    completion.failed(message: "the test's transport posts nowhere")
  }
}

/// A signer whose prompt the user cancelled.
final class CancellingSigner: SignatureSigner, Sendable {
  func certificateChain() throws -> [Data] {
    [try BaseSuite.KeychainSignerTests.testSigner().certificateChain()].flatMap { $0 }
  }
  func algorithm() -> SignatureKeyAlgorithm { .rsaPkcs1 }
  func digest() -> SignatureDigest { .sha256 }
  func sign(message: Data, completion: SignatureSignCompletion) {
    completion.fail(PDFError(name: "UserCancelled", code: .operationCancelled, detail: "the user cancelled"))
  }
}

/// A signer that holds each signing, as a prompt waiting on the user does,
/// until the test answers it.
final class HeldSigner: SignatureSigner, Sendable {
  let signer: KeychainSigner
  let held: AsyncStream<(Data, SignatureSignCompletion)>.Continuation

  init(_ signer: KeychainSigner, held: AsyncStream<(Data, SignatureSignCompletion)>.Continuation) {
    self.signer = signer
    self.held = held
  }

  func certificateChain() throws -> [Data] { try signer.certificateChain() }
  func algorithm() -> SignatureKeyAlgorithm { signer.algorithm() }
  func digest() -> SignatureDigest { signer.digest() }
  func sign(message: Data, completion: SignatureSignCompletion) {
    held.yield((message, completion))
  }
}

/// A signer that holds the kernel thread, where a call that names it asks for
/// its chain, until `release()`.
final class KernelHoldingSigner: SignatureSigner, Sendable {
  private let holding = AsyncStream<Void>.makeStream()
  private let released = DispatchSemaphore(value: 0)

  /// Returns once the kernel thread is held.
  func held() async {
    for await _ in holding.stream { return }
  }

  func release() { released.signal() }

  func certificateChain() throws -> [Data] {
    holding.continuation.yield()
    released.wait()
    return try BaseSuite.KeychainSignerTests.testSigner().certificateChain()
  }
  func algorithm() -> SignatureKeyAlgorithm { .rsaPkcs1 }
  func digest() -> SignatureDigest { .sha256 }
  func sign(message: Data, completion: SignatureSignCompletion) {
    completion.fail(PDFError(name: "Unexpected", code: .operationFailed, detail: "asked to sign"))
  }
}
