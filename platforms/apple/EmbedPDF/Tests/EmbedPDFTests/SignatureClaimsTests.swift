import CustomDump
import EmbedPDF
import Foundation
import Testing

extension BaseSuite {
  /// The facts a key's holder states, and signing with no field.
  @Suite struct SignatureClaimsTests {
    static let department = "2.25.329800735698586629295641978511506172918"

    func opened(_ fixture: String, stage: Bool = false) async throws -> (PDFViewer, DocumentInfo, SignatureCapability) {
      let viewer = try PDFViewer(
        ViewerConfig(
          interaction: true, stage: stage ? StageConfig() : nil, annotation: "", form: FormConfig(),
          signature: SignatureConfig()))
      try await viewer.start()
      let document = try await viewer.open(Fixture.data(fixture))
      let signatures = try await viewer.signatures(for: document)
      _ = try await signatures.refresh()
      return (viewer, document, signatures)
    }

    func texts(_ signatures: SignatureCapability) async throws -> [String?] {
      let verdict = try #require(try await signatures.validate().first)
      expectNoDifference(verdict.claimedAttributesProblem, nil)
      return verdict.claimedAttributes.map(\.text)
    }

    /// A reference without labels is the method that was there before the one
    /// with claims, or with `savesFiles`. Two equal candidates don't compile.
    @Test func aReferenceWithoutLabelsIsTheOlderMethod() async throws {
      let (viewer, _, signatures) = try await opened("unsigned_sigfield")
      let setSigner = viewer.setSigner
      let setCommandsPlatform = viewer.setCommandsPlatform
      let sign = signatures.sign
      let finish = signatures.finish
      let _: ((any SignatureSigner)?) -> Void = setSigner
      let _: ((any StandardCommandsPlatform)?) -> Void = setCommandsPlatform
      let _: (SignatureSignInput, (any SignatureSigner)?) async throws -> SignatureCompletion = sign
      let _: (SignatureFinishOptions, (any SignatureSigner)?) async throws -> SignatureFinishResult = finish
      try await viewer.destroy()
    }

    @Test func aClaimIsReadBackAsWhatItWasWrittenAs() throws {
      let email = try SignatureClaimedAttribute.emailAddress("ada@example.com")
      expectNoDifference(email.oid, SignatureClaimedAttribute.emailAddressOID)
      expectNoDifference(email.text, "ada@example.com")
      expectNoDifference(email.bytes, nil)
      let text = try SignatureClaimedAttribute.text("Zoë 😀", oid: Self.department)
      expectNoDifference(text.text, "Zoë 😀")
      let bytes = try SignatureClaimedAttribute.bytes(Data(repeating: 7, count: 32), oid: Self.department)
      expectNoDifference(bytes.bytes, Data(repeating: 7, count: 32))
      expectNoDifference(bytes.text, nil)
    }

    /// A string bridged from an `NSString` can hold half a surrogate pair,
    /// which UTF-8 can't say: it would be signed as U+FFFD.
    @Test func whatCannotBeStatedIsInvalidInput() throws {
      func half(_ units: [UInt16]) -> String { NSString(characters: units, length: units.count) as String }
      let refused: [() throws -> SignatureClaimedAttribute] = [
        { try .text(half([0x61, 0xD83D]), oid: Self.department) },
        { try .text(half([0xDE00, 0x61]), oid: Self.department) },
        { try .text(half([0xD83D, 0xD83D, 0xDE00]), oid: Self.department) },
        { try .emailAddress(half([0x61, 0xD83D])) },
        { try .emailAddress("") },
        { try .emailAddress("zoë@example.com") },
        { try .text("", oid: Self.department) },
        { try .text("x", oid: "not an oid") },
        { try .bytes(Data(), oid: Self.department) },
      ]
      for (index, state) in refused.enumerated() {
        #expect("\(index)") { _ = try state() } throws: { ($0 as? PDFError)?.code == .invalidInput }
      }
      let pair = try SignatureClaimedAttribute.text(half([0xD83D, 0xDE00]), oid: Self.department)
      expectNoDifference(pair.text, "😀")
    }

    @Test func theEmailASignerStatesIsInTheVerdict() async throws {
      let claims = SignatureClaims([try .emailAddress("ada@example.com")])
      let key = try KeychainSignerTests.testSigner()
      for usesViewers in [true, false] {
        let (viewer, _, signatures) = try await opened("unsigned_sigfield")
        let field = try #require(try await signatures.unsignedFields().first).field
        let input = SignatureSignInput(field: field)
        if usesViewers {
          viewer.setSigner(key, claims: claims)
          _ = try await signatures.sign(input)
        } else {
          _ = try await signatures.sign(input, with: key, claims: claims)
        }
        let stated = try await texts(signatures)
        expectNoDifference(stated, ["ada@example.com"])
        try await viewer.destroy()
      }
    }

    @Test func finishStatesThemAndASignerSetWithoutAnyStatesNone() async throws {
      let claims = SignatureClaims([try .emailAddress("ada@example.com")])
      let key = try KeychainSignerTests.testSigner()
      for states in [true, false] {
        let (viewer, _, signatures) = try await opened("unsigned_sigfield")
        let field = try #require(try await signatures.unsignedFields().first).field
        try await signatures.fill(field, with: .source(bytes: Fixture.data("signature_artwork")))
        let result: SignatureFinishResult
        if states {
          result = try await signatures.finish(with: key, claims: claims)
        } else {
          viewer.setSigner(key, claims: claims)
          viewer.setSigner(key)
          result = try await signatures.finish()
        }
        guard case .signed = result else {
          Issue.record("expected signed, got \(result)")
          return
        }
        let stated = try await texts(signatures)
        expectNoDifference(stated, states ? ["ada@example.com"] : [])
        try await viewer.destroy()
      }
    }

    @Test func aKindStatedTwiceEndsTheSigningAndLeavesNothingPending() async throws {
      let (viewer, _, signatures) = try await opened("unsigned_sigfield")
      let field = try #require(try await signatures.unsignedFields().first).field
      let email = try SignatureClaimedAttribute.emailAddress("ada@example.com")
      let key = try KeychainSignerTests.testSigner()
      await #expect {
        _ = try await signatures.sign(
          SignatureSignInput(field: field), with: key, claims: SignatureClaims([email, email]))
      } throws: {
        ($0 as? PDFError)?.code == .invalidInput
      }
      #expect(try await signatures.pending() == nil)
      try await viewer.destroy()
    }

    @Test func aDocumentWithNoFieldIsSignedInOneTheEngineMakes() async throws {
      let (viewer, _, signatures) = try await opened("report")
      #expect(try await signatures.unsignedFields().isEmpty)
      viewer.setSigner(try KeychainSignerTests.testSigner())
      let done = try await signatures.sign(SignatureSignInput())
      #expect(done.signature.signed)
      let verdicts = try await signatures.validate()
      expectNoDifference(verdicts.map(\.signature.field), [done.signature.field])
      expectNoDifference(verdicts.map(\.summary), [.validUntrusted])
      try await viewer.destroy()
    }

    @Test func aPreparedSigningWithNoFieldNamesTheOneMade() async throws {
      let (viewer, _, signatures) = try await opened("report")
      let prepared = try await signatures.prepareSignature(SignaturePrepareInput())
      let made = try #require(prepared.field)
      let pending = try await signatures.pending()
      expectNoDifference(pending?.field, made)
      try await signatures.cancelPending()
      #expect(try await signatures.unsignedFields().isEmpty)
      try await viewer.destroy()
    }

    /// Cancelling throws and leaves nothing, or comes too late and gives the
    /// signing: never an error with a signing left behind, which would refuse
    /// the write that follows here. `pending()` is read after that write,
    /// since it only learns of the cancelled signing from an event.
    ///
    /// Between the two lies a signing that started and is given up after the
    /// cancel. No delay forces it: one of these hits it by chance, on a machine
    /// whose timing fits, and a run without it passes too.
    @Test func aCancelledPrepareLeavesNothingOrReturnsTheSigning() async throws {
      for delay in [0, 1, 2, 4, 8, 16] {
        let (viewer, document, signatures) = try await opened("unsigned_sigfield")
        let field = try #require(try await signatures.unsignedFields().first).field
        let task = Task { try await signatures.prepareSignature(SignaturePrepareInput(field: field)) }
        try await Task.sleep(for: .milliseconds(delay))
        task.cancel()
        let result = await task.result
        switch result {
        case .success(let prepared):
          let pending = try await signatures.pending()
          expectNoDifference(pending?.signingId, prepared.signingId)
        case .failure(let error):
          expectNoDifference((error as? PDFError)?.code, .operationCancelled)
          let page = try #require(try await viewer.pages(of: document).first).page
          _ = try await viewer.form(for: document).create(
            FormCreateFieldInput(
              family: .text, name: "after", page: page, bounds: Rect(x: 10, y: 60, width: 80, height: 20)))
          let pending = try await signatures.pending()
          expectNoDifference(pending, nil)
        }
        try await viewer.destroy()
      }
    }

    @Test func revealBringsAFieldIntoView() async throws {
      let (viewer, document, signatures) = try await opened("unsigned_sigfield", stage: true)
      let stage = try await viewer.stage(for: document)
      try await stage.setViewportSize(Size(width: 400, height: 200))
      let field = try #require(try await signatures.unsignedFields().first).field
      try await stage.zoomTo(.level(level: 8))
      let before = try await stage.camera()
      try await signatures.reveal(field)
      try await eventually("the move") { try await stage.camera() != before }
      // One the document doesn't have moves nothing and is no error.
      try await signatures.reveal(.fqn(name: "no such field"))
      try await viewer.destroy()
      // Without the stage plugin there's nothing to move.
      let (plain, _, unstaged) = try await opened("unsigned_sigfield")
      try await unstaged.reveal(field)
      try await plain.destroy()
    }
  }
}
