public import EmbedPDFBindings

/// The signature plugin's live settings, shared by every document: what
/// placing a mark on a field does (`mode`, `nil` for the default), whether
/// the UI may offer a certification, whether a timestamp authority and a
/// revocation route are set, and whether a document timestamp follows the
/// validation data.
///
/// The authority and the route themselves aren't read back: only whether
/// each is set.
public typealias SignatureSettings = EmbedPDFBindings.SignatureSettings
/// A partial ``SignatureSettings`` for
/// `SignatureCapability.updateSettings(_:)`. A `nil` member leaves that
/// setting as it is, and each `clear` flag removes the mode, the timestamp
/// authority or the revocation route.
public typealias SignatureSettingsPatch = EmbedPDFBindings.SignatureSettingsPatch
public import Foundation

/// Installs the signature plugin: `ViewerConfig(interaction: true, form:
/// FormConfig(), signature: SignatureConfig())`.
///
/// Every member is optional: the mode (`nil` is `.sign`, whether or not a
/// signer is set yet), whether the UI may offer a certification (`nil` is `false`), a
/// timestamp authority for each signature, `revocation` for storing evidence
/// after signing, `documentTimestamp` to request a document timestamp when
/// new evidence needs coverage or a signature lacks it, and `validationRevocation`
/// for lookups during checks. Both routes need trust anchors. Set the signer
/// and anchors with `PDFViewer.setSigner(_:)` and `PDFViewer.setTrust(_:)`.
public typealias SignatureConfig = EmbedPDFBindings.SignatureConfig
/// What placing a mark on a signature field does: seal it with the signer
/// (`.sign`), draw the mark in without sealing (`.visual`), draw it in for
/// a flow that seals with `SignatureCapability.finish(_:with:)`
/// (`.finish`), or neither (`.ask`), which sends `.signRequested` so your
/// app decides.
public typealias SignatureMode = EmbedPDFBindings.SignatureMode
/// The document's signatures, revisions and protection, as one read.
///
/// When `chainValid` is `false` the file's cross-reference chain is
/// broken, and every fact about its bytes is indeterminate.
public typealias SignatureSnapshot = EmbedPDFBindings.SignatureSnapshot
/// One saved revision: the first `end` bytes of the file, index 0 being
/// the original document. `signatureIndex` is the signature that seals
/// exactly this revision, or `nil`.
public typealias SignatureRevision = EmbedPDFBindings.SignatureRevision
/// One signature field, signed or not, as the file stores it: its place in
/// the list, its field and widget, the `/ByteRange` and its coverage, what
/// the signer claimed, and the locks and seed values it carries.
///
/// Nothing here is checked: a ``SignatureVerdict`` says whether the
/// signature holds.
public typealias SignatureInfo = EmbedPDFBindings.SignatureInfo
/// A signature field's widget: its annotation ref (`nil` when it can't be
/// addressed as an annotation), its object number, and its page (`nil`
/// when no page lists it).
public typealias SignatureWidget = EmbedPDFBindings.SignatureWidget
/// Whether a signature names a signer (`.signature`) or is a document
/// timestamp (`.timestamp`, `/DocTimeStamp`) that only proves when.
public typealias SignatureKind = EmbedPDFBindings.SignatureKind
/// How a signature's `/ByteRange` relates to the file: `.wholeRevision`
/// covers exactly one revision except the signature's own `/Contents`,
/// `.partial` is a valid range that doesn't, and `.malformed` can mean
/// an unusable range or unusable `/Contents`.
public typealias SignatureCoverage = EmbedPDFBindings.SignatureCoverage
/// What the signer wrote into the signature dictionary: name, reason,
/// location, contact and when they say they signed (`signedAt`, ISO 8601).
///
/// > Important: None of it is verified. A trusted timestamp, in
/// > `SignatureVerdict.timestamp`, is the time you can rely on.
///
/// The facts the key's holder signs are another thing: see
/// ``SignatureClaimedAttribute``.
public typealias SignatureSignerClaims = EmbedPDFBindings.SignatureSignerClaims
/// A signature field's seed value (`/SV`): the parser, filter,
/// sub-filters, digest methods and reasons the field asks a signer to use,
/// each with whether it's required.
///
/// When `unsupportedRequired` is `true`, the field requires something the
/// engine doesn't implement, and signing it is refused.
public typealias SignatureSeedValue = EmbedPDFBindings.SignatureSeedValue
/// A field lock: a FieldMDP transform or a field's `/Lock`. It freezes
/// every field (`.all`), the named ones (`.include`), or every field but
/// those (`.exclude`); a name covers the fields under it. `permission`, 1
/// to 3, tightens the document's DocMDP level too.
public typealias SignatureFieldLock = EmbedPDFBindings.SignatureFieldLock
/// Which fields a ``SignatureFieldLock`` freezes: `.all`, only those in
/// `fields` (`.include`), or every field but those (`.exclude`).
public typealias SignatureFieldLockAction = EmbedPDFBindings.SignatureFieldLockAction
/// The modification levels a signature declares. `.none` allows no changes.
/// `.lta` is the no-changes certification level (DocMDP permission 1).
/// `.fill` (permission 2) allows form filling, signing and new signature fields.
/// `.annotate` (permission 3) also allows annotations.
///
/// When enforcing `.lta`, the engine blocks writes, including signing and timestamping.
/// During validation it judges later timestamps and validation data as forbidden changes.
public typealias SignatureModificationLevel = EmbedPDFBindings.SignatureModificationLevel
/// What the document's signatures mean for what comes after.
///
/// `enforced` is what the engine refuses, set only by a certification or a
/// field lock; `nil` when no signer declared a limit. `judged` is what
/// keeps the signatures valid in other PDF apps; `nil` when nothing is
/// signed. `certification` is the certifying signature, and `fieldLocks`
/// the fields signatures locked.
public typealias DocumentProtection = EmbedPDFBindings.DocumentProtection
/// The certification signature, by its index, and its DocMDP permission:
/// 1 lets nothing change, 2 allows filling in and signing, and 3 also
/// allows comments.
public typealias DocumentCertification = EmbedPDFBindings.DocumentCertification
/// A field lock an earlier signature established: the signature's index,
/// whether it came from its FieldMDP or its field's `/Lock`, and what it
/// freezes.
public typealias DocumentFieldLock = EmbedPDFBindings.DocumentFieldLock
/// Where a ``DocumentFieldLock`` comes from: the signature's FieldMDP
/// transform (`.fieldmdp`) or the `/Lock` of the field it signed (`.lock`).
public typealias DocumentFieldLockSource = EmbedPDFBindings.DocumentFieldLockSource
/// A two-step signing waiting for its CMS: its `signingId` and field. The
/// document is read-only until `SignatureCapability.completeSignature(_:cms:)`
/// seals it or `SignatureCapability.cancelPending()` gives it up.
public typealias SignaturePending = EmbedPDFBindings.SignaturePending
/// One signature, judged: whether its bytes are intact, whether it matches
/// its certificate, whether you trust that certificate, what changed since,
/// whether a certificate was revoked, its timestamp, and whether the file
/// alone lets it be checked later.
///
/// `summary` combines the findings. Check for failed or pending validation
/// and missing evidence before using `shownSummary`. Without trust anchors,
/// a good signature is `.validUntrusted` at best.
///
/// `claimedAttributes` holds the facts the key's holder stated, each a
/// ``SignatureClaimedAttribute``. They are the signer's own words. Nothing
/// verifies them, and they don't count in `summary`.
/// `claimedAttributesProblem` says why they can't be told, and the list is empty
/// then.
public typealias SignatureVerdict = EmbedPDFBindings.SignatureVerdict
/// Whether the signed bytes still hash to what the CMS signed: `.valid`,
/// `.invalid`, or `.indeterminate` when it can't be checked.
public typealias SignatureIntegrity = EmbedPDFBindings.SignatureIntegrity
/// Whether the CMS signature matches its own certificate: `.valid`,
/// `.invalid`, or `.unsupported` for an algorithm the engine can't check.
public typealias SignatureCryptography = EmbedPDFBindings.SignatureCryptography
/// Whether the signer's certificate chain leads to one of your trust
/// anchors and was within its dates at the validation time: `.trusted`,
/// `.untrusted`, or `.unknown`. `trustReason` says why not.
public typealias SignatureTrustStatus = EmbedPDFBindings.SignatureTrustStatus
/// When a verdict judged the certificate chain: `.now`, or
/// `.timestamp(genTime:)`, a verified RFC 3161 token's time as ISO 8601.
public typealias SignatureValidationTime = EmbedPDFBindings.SignatureValidationTime
/// What `SignatureValidateRequest.validationTime` asks for: `.earliestTimestamp`
/// (the default), `.now`, or a token's time. A verdict's own time stays a
/// `SignatureValidationTime`.
public typealias SignatureRequestedTime = EmbedPDFBindings.SignatureRequestedTime
/// What changed after a signature, as its verdict holds it: the verdict,
/// a sentence of detail, which bytes were judged, how many revisions came
/// after the signed one, and whether a later change was undone.
public typealias SignatureModifications = EmbedPDFBindings.SignatureModifications
/// Whether what changed after a signature is allowed: `.unchanged`,
/// `.permitted` (such as a field filled in or another signature),
/// `.forbidden` (such as a rotated page), or `.indeterminate` when part of
/// the file can't be read.
///
/// A `.forbidden` verdict makes a ``SignatureVerdict``'s `summary`
/// `.invalid`, even when the signed bytes and the cryptography check out.
public typealias SignatureModificationsVerdict = EmbedPDFBindings.SignatureModificationsVerdict
/// Which bytes a judgment covers: the saved file (`.persisted`), or the
/// saved file with your unsaved changes (`.workingCopy`), which is what the
/// file will say once you save.
public typealias SignatureModificationsBasis = EmbedPDFBindings.SignatureModificationsBasis
/// The one answer a UI shows for a signature or a timestamp: `.valid`,
/// `.validUntrusted` (good, but not to an anchor you trust), `.invalid`
/// (only on proof), or `.indeterminate`. Never `.valid` without trust
/// anchors.
public typealias SignatureSummary = EmbedPDFBindings.SignatureSummary
/// The options of `SignatureCapability.validate(_:)`: when the
/// certificate chains are judged (`nil` is `.earliestTimestamp`) and which
/// bytes (`nil` is `.workingCopy`).
public typealias SignatureValidateRequest = EmbedPDFBindings.SignatureValidateRequest
/// What `SignatureCapability.analyzeChanges(since:until:)` found: the
/// verdict, the change that decided it (`primary`), which bytes were
/// judged, how many revisions came after the signed one, and the objects
/// rewritten since that hold the signed value again.
public typealias SignatureChangeAnalysis = EmbedPDFBindings.SignatureChangeAnalysis
/// The change that decided an analysis: the rule that allowed or forbade
/// it, its verdict, the object it's about, and a sentence of detail. Show
/// it next to a `.forbidden` verdict.
public typealias SignatureChangeFinding = EmbedPDFBindings.SignatureChangeFinding
/// What one rule made of a change: `.permitted`, `.forbidden`, or
/// `.incomplete` when the rule couldn't decide.
public typealias SignatureFindingVerdict = EmbedPDFBindings.SignatureFindingVerdict
/// What goes into a signature field: a stamp-library asset by id (it needs
/// the stamp plugin), or artwork bytes, a PDF, PNG or JPEG.
public typealias SignatureMark = EmbedPDFBindings.SignatureMark
/// What the signature dictionary says about the signer: name, reason,
/// location and contact. Every member is optional. When you
/// `sign`, `name` defaults to the certificate's common name; when you
/// `prepareSignature`, it stays empty unless you pass one. Readers see it as
/// the signer's claim.
public typealias SignatureSignerInput = EmbedPDFBindings.SignatureSignerInput
/// What `SignatureCapability.sign(_:with:)` takes: the field, the mark
/// drawn into it (`nil` keeps the box as it is), what the signature
/// dictionary says about the signer, and the options below.
///
/// `certify` is a DocMDP permission, 1 to 3: it needs
/// `doc.sign.certify` and no earlier signature in the document. The
/// `allowCertify` setting governs `canCertify()` and `place(_:at:)` only.
/// `lock` is a field lock for this signature, also written as the field's `/Lock`.
/// `timestampAuthority` overrides the setting for this call; `nil` uses
/// it.
///
/// `contentsSizeBytes` is the room the file reserves for the signature,
/// 256 bytes to 4 MiB; `nil` works it out from the key and the authority.
/// A room the key's signature can't fit, or one out of that range, is
/// refused before the key is asked to sign.
///
/// Without a `field` the engine makes one that shows nowhere. That takes
/// `doc.sign` and no `mark`. The field it made is in the result.
/// It's refused after a certification of level 1, a signature that locks with
/// `.all`, or one with an `.exclude` that doesn't name the new field.
public typealias SignatureSignInput = EmbedPDFBindings.SignatureSignInput
/// What `SignatureCapability.prepareSignature(_:)` takes: what `sign`
/// takes, plus the CMS profile (`subFilter`, `ETSI.CAdES.detached` when
/// `nil`, or `adbe.pkcs7.detached`) and the digest the external signer
/// will use. `timestampAuthority` is the one the second step stamps with;
/// the first step reserves room for its token. `contentsSizeBytes` is the
/// room the file reserves for the signature, 256 bytes to 4 MiB; `nil` is
/// 8192, or 16384 with a timestamp authority.
public typealias SignaturePrepareInput = EmbedPDFBindings.SignaturePrepareInput
/// The first step of a two-step signing: the digest to sign elsewhere and
/// its algorithm (`sha256`, `sha384` or `sha512`), the `signingId` to
/// complete it with, the byte range and room reserved for the CMS, the
/// version the second step must find, and when it expires. `field` is the field
/// made for a signing that named none, and `nil` otherwise.
public typealias SignaturePrepared = EmbedPDFBindings.SignaturePrepared
/// What a signing was built on: the SHA-256 of the saved bytes, and the
/// working copy's edit sequence number at the time (`editsVersion`).
public typealias SignatureVersionRef = EmbedPDFBindings.SignatureVersionRef
/// A saved version of the document: the SHA-256 of its bytes, and its
/// size in bytes.
public typealias SignatureBaseVersion = EmbedPDFBindings.SignatureBaseVersion
/// A finished signing: the signature as the file now holds it, the version
/// the sealed bytes became and the one they were built on, the protection
/// after it, and the validation data the `revocation` setting added right
/// after the seal.
///
/// `validationInfoError` says why adding that data failed. The signature
/// is sealed either way.
public typealias SignatureCompletion = EmbedPDFBindings.SignatureCompletion
/// Whether a signing sealed now (`.completed`), or was a repeat of one
/// already completed with the same CMS (`.alreadyCompleted`).
public typealias SignatureCompletionStatus = EmbedPDFBindings.SignatureCompletionStatus
/// What `finish(_:with:)` takes: which field to sign, and what `sign` takes
/// about the signature, `contentsSizeBytes` included. Everything can be
/// left out.
public typealias SignatureFinishOptions = EmbedPDFBindings.SignatureFinishOptions
/// What `finish(_:with:)` locks over the signer's part: `.without`, no lock of
/// its own, which leaves the default lock of `sign(_:with:)`, or
/// `.fields(lock:)`. Left out, it is the signer's part.
public typealias SignatureFinishLock = EmbedPDFBindings.SignatureFinishLock
/// What `finish(_:with:)` resolves: `.signed(field:result:)`, or
/// `.incomplete(missing:invalid:)` with nothing signed.
public typealias SignatureFinishResult = EmbedPDFBindings.SignatureFinishResult
/// Where `SignatureCapability.place(_:at:)` puts a mark: into a signature
/// field, as the mode says (`.field(field:)`), or freely on a page as a
/// stamp (`.free`), centered on `at` in page space, with an optional width
/// in PDF points and rotation.
public typealias SignaturePlaceTarget = EmbedPDFBindings.SignaturePlaceTarget
/// What `SignatureCapability.place(_:at:)` did: sealed the field
/// (`.signed`), drew the mark in without sealing (`.filled`), sent
/// `.signRequested` for your app to decide (`.requested`), or made a stamp
/// annotation from a free placement (`.placed`).
public typealias SignaturePlaceResult = EmbedPDFBindings.SignaturePlaceResult
/// A change to a document's signatures, from `SignatureCapability.events`.
///
/// `.signed`, `.filled` and `.cleared` follow a seal, a mark drawn in and
/// a mark taken out. `.validated` carries new verdicts and the whole
/// document's verdict after them, and `.protectionChanged` the document's
/// protection. `.invalidationPredicted` fires once when an unsaved edit
/// turns a signature into one a save would invalidate. `.signRequested` asks your app to decide, in `.ask` mode or
/// to offer a certification, and `.inspectionRequested` asks it to show a
/// signed field's facts.
public typealias SignatureEvent = EmbedPDFBindings.SignatureEvent
/// A signing key the app holds or reaches, and its certificate chain,
/// leaf first, as DER. ``KeychainSigner`` is the one this package ships.
///
/// `sign` gets the DER of the CMS signed attributes and hashes it itself
/// with `digest()`. An ECDSA key answers `r || s`, each padded to the
/// curve's size, not X9.62 DER.
///
/// > Important: Every member is called on the viewer's kernel thread.
/// > `certificateChain()`, `algorithm()` and `digest()` must answer at
/// > once. `sign` must return at once and answer through its completion,
/// > from any thread: a key that raises a Face ID or passcode prompt must
/// > never make the kernel thread wait for it.
public typealias SignatureSigner = EmbedPDFBindings.SignatureSigner
/// The answer to one `SignatureSigner` `sign` call: `finish(signature:)`
/// with the raw signature, or a failure.
///
/// The first answer wins. Dropping it unanswered fails the signing with
/// `operation-failed`, and the signing leaves nothing pending either way.
public typealias SignatureSignCompletion = EmbedPDFBindings.SignatureSignCompletion
/// The certificates validation trusts, as DER: ``TrustAnchors`` is the one
/// this package ships. `anchors()` is called on the kernel thread for each
/// validation and must answer at once.
///
/// An empty list, or no trust set at all, makes every verdict top out at
/// `.validUntrusted`.
public typealias SignatureTrust = EmbedPDFBindings.SignatureTrust
/// Trust for checking signatures and timestamps, with what each anchor may
/// vouch for and where it comes from. Make one with
/// ``trustedCertificates(_:)``, ``foreignTrust(_:)``, ``combineTrust(_:)``,
/// ``TrustAnchors/port()``, or `SignatureTrustPort.fromTrust(trust:)`, and
/// set it with `PDFViewer.setTrust(_:)` or `PDFViewer.setTimestampTrust(_:)`.
public typealias SignatureTrustPort = EmbedPDFBindings.SignatureTrustPort
/// One certificate of yours for ``trustedCertificates(_:)``: the
/// `certificate` (DER), what it may vouch for (`uses`, `nil` for all
/// three), which certificates may have signed under it (`signers`, `nil`
/// for any), and the `name` a verdict calls it by (`nil` for the name in
/// the certificate).
public typealias SignatureTrustedCertificate = EmbedPDFBindings.SignatureTrustedCertificate
/// What a trust anchor may vouch for: who signed (`.signatures`), who
/// certified a document (`.certification`), or what time it was
/// (`.timestamps`).
public typealias SignatureTrustUse = EmbedPDFBindings.SignatureTrustUse
/// Trust that comes from your app and may take a while, such as a list it
/// fetches from your server. ``foreignTrust(_:)`` makes a port of it.
///
/// > Important: `trustAnchors(request:completion:)` is called on the
/// > viewer's kernel thread and must return at once. Answer the completion
/// > later, from any thread. A provider that fails is a source that
/// > couldn't answer: the verdict lists it among its `trustGaps`.
public typealias SignatureTrustProvider = EmbedPDFBindings.SignatureTrustProvider
/// What a ``SignatureTrustProvider`` is asked: the `use` being judged, the
/// time it is judged `at` and how that was set (`atKind`), the `check` it
/// belongs to (one number per validation, so a provider can fetch once),
/// the signing `certificate` and the other `candidates`, all DER.
public typealias SignatureTrustRequest = EmbedPDFBindings.SignatureTrustRequest
/// Where a ``SignatureTrustProvider`` answers: `finish(answer:)`, or
/// `fail(detail:)` and `failWith(failure:)`. The first answer wins, and
/// dropping it unanswered fails the request.
public typealias SignatureTrustCompletion = EmbedPDFBindings.SignatureTrustCompletion
/// A ``SignatureTrustProvider``'s answer: the `anchors`, the sources it
/// couldn't read (`missing`), more `candidates` for building paths, and
/// `restrictions`, certificates a source lists with limits but trusts to
/// end no path.
public typealias SignatureTrustAnswer = EmbedPDFBindings.SignatureTrustAnswer
/// A certificate trusted to end a path: its `uses`, its `source`, and the
/// limits it holds (`signers`, `policies`, `policiesOn`, `periods`).
public typealias SignatureTrustAnchor = EmbedPDFBindings.SignatureTrustAnchor
/// Which certificates must name one of an anchor's policies: the whole
/// path (`.path`) or only the signer's (`.signer`).
public typealias SignaturePoliciesOn = EmbedPDFBindings.SignaturePoliciesOn
/// When an anchor counts: `from`, and `until` (`nil` for no end), ISO 8601.
public typealias SignatureTrustPeriod = EmbedPDFBindings.SignatureTrustPeriod
/// How a trust request's time was set: the present (`.now`), or a trusted
/// timestamp (`.timestamp`).
public typealias SignatureValidationTimeKind = EmbedPDFBindings.SignatureValidationTimeKind
/// Where a trust anchor comes from: your app (`.app(name:)`), an EU trusted
/// list, Adobe's lists, another trust list, or a source this version
/// doesn't know (`.other(name:)`).
public typealias SignatureTrustSource = EmbedPDFBindings.SignatureTrustSource
/// A trust source that couldn't vouch for a verdict: the `source`, why
/// (`reason`), and its own words (`detail`).
public typealias SignatureTrustSourceGap = EmbedPDFBindings.SignatureTrustSourceGap
/// Why a trust source couldn't answer: not loaded, out of date, not
/// authentic, not understood, or another reason.
public typealias SignatureTrustGapReason = EmbedPDFBindings.SignatureTrustGapReason
/// Why a verdict's trust isn't `.trusted`: no trust configured, a source
/// unavailable or out of date, no path to an anchor, outside an anchor's
/// dates or limits, an anchor not for signing or timestamping, or another
/// reason.
public typealias SignatureTrustProblem = EmbedPDFBindings.SignatureTrustProblem
/// The whole document's verdict, from every signature's: its `summary` as
/// shown and as saved, whether an unsaved edit would invalidate a
/// signature, the verdict that decided it (`decidedBy`), how far the
/// signatures cover the document (`coverage`), and the certification's
/// verdict.
public typealias SignatureDocumentVerdict = EmbedPDFBindings.SignatureDocumentVerdict
/// How far a document's signatures cover it: the `last` signature's
/// verdict, and whether it covers the whole file (`complete`).
public typealias SignatureDocumentCoverage = EmbedPDFBindings.SignatureDocumentCoverage
/// What EU law makes of a signature. Native verdicts carry none: only a
/// trust port that answers qualification sets it, and the native ports
/// don't.
public typealias SignatureQualification = EmbedPDFBindings.SignatureQualification
/// What EU law makes of a timestamp. Native verdicts carry none, as
/// ``SignatureQualification`` says.
public typealias SignatureTimestampQualification = EmbedPDFBindings.SignatureTimestampQualification
/// Whether something is qualified under EU law: `.qualified`,
/// `.notQualified`, or `.unknown`.
public typealias SignatureQualifiedStatus = EmbedPDFBindings.SignatureQualifiedStatus
/// The kind of qualified signature or seal.
public typealias SignatureQualifiedKind = EmbedPDFBindings.SignatureQualifiedKind
/// What a certificate is qualified for.
public typealias SignatureQualifiedFor = EmbedPDFBindings.SignatureQualifiedFor
/// A signing certificate's qualification.
public typealias SignatureCertificateQualification = EmbedPDFBindings.SignatureCertificateQualification
/// Why a qualification couldn't be decided.
public typealias SignatureQualificationProblem = EmbedPDFBindings.SignatureQualificationProblem
/// Something a qualification decision warns about.
public typealias SignatureQualificationWarning = EmbedPDFBindings.SignatureQualificationWarning
/// A timestamp authority's standing at one time: `at`, ISO 8601, and
/// whether it was a qualified service then.
public typealias SignatureAuthorityAt = EmbedPDFBindings.SignatureAuthorityAt
/// The kind of key a ``SignatureSigner`` holds: RSA with PKCS#1 v1.5
/// padding (`.rsaPkcs1`), RSA with PSS (`.rsaPss`), or ECDSA.
public typealias SignatureKeyAlgorithm = EmbedPDFBindings.SignatureKeyAlgorithm
/// A hash: SHA-256, SHA-384 or SHA-512. A signer's `digest()` names the one
/// it signs with; a timestamp authority's `hash` the one it stamps with.
public typealias SignatureDigest = EmbedPDFBindings.SignatureDigest
/// What the revocation answers say about a certificate at the validation
/// time: `.good`, `.revoked`, or `.unknown` when no answer covers it.
public typealias SignatureRevocationStatus = EmbedPDFBindings.SignatureRevocationStatus
/// What a signature's own RFC 3161 timestamp is worth: its cryptography,
/// trust and revocation, the authority's name and certificate, its summary,
/// and its claimed time (`stampedAt`, ISO 8601, or `nil`).
///
/// A timestamp with a valid summary proves the signature already existed by that time.
/// With the default validation time, a trusted timestamp can set when the signer's
/// certificate is checked, affecting the trust and revocation in the signature's `summary`.
public typealias SignatureTimestampVerdict = EmbedPDFBindings.SignatureTimestampVerdict
/// Whether the file alone holds everything a reader needs to check a
/// signature with no network (`enabled`), judged at a time a timestamp
/// proves, and what it still lacks (`missing`).
public typealias SignatureLongTermVerdict = EmbedPDFBindings.SignatureLongTermVerdict
/// One thing the file lacks for a long-term check: the certificate it's
/// about, by subject, and why.
public typealias SignatureLongTermGap = EmbedPDFBindings.SignatureLongTermGap
/// Why a certificate stops a long-term check: no timestamp proves the
/// time, the chain isn't trusted, the file holds no revocation answer for
/// it, or the answer says it was revoked.
public typealias SignatureLongTermGapReason = EmbedPDFBindings.SignatureLongTermGapReason
/// What `SignatureCapability.addValidationInfo(_:)` stored: how many
/// certificates, OCSP responses and CRLs, and the field of the document
/// timestamp that followed, if one did.
public typealias SignatureValidationInfoAdded = EmbedPDFBindings.SignatureValidationInfoAdded
/// How many certificates, OCSP responses and CRLs were stored in the file.
public typealias SignatureValidationInfoCounts = EmbedPDFBindings.SignatureValidationInfoCounts
/// An error a result carries rather than throws, with the name, kernel
/// code and message a thrown ``PDFError`` would have.
public typealias SignatureFailure = EmbedPDFBindings.SignatureFailure
/// A call's own timestamp authority, over the settings' one:
/// `.without` for none, `.http(authority:)` for another.
public typealias SignatureCallAuthority = EmbedPDFBindings.SignatureCallAuthority
/// A timestamp authority reached over the viewer's transport
/// (`PDFViewer.setSignatureTransport(_:)`). `maxCmsBytes` is the most bytes
/// its token takes, 1 to 4 MiB, and the room a signing reserves for it;
/// `nil` allows 10240.
public typealias SignatureTimestampAuthority = EmbedPDFBindings.SignatureTimestampAuthority
/// The app's revocation route, reached over the viewer's transport.
public typealias SignatureRevocationRoute = EmbedPDFBindings.SignatureRevocationRoute
/// The viewer's HTTP stack for timestamps and revocation answers.
/// `URLSessionSignatureTransport` is the one this package ships.
public typealias SignatureTransport = EmbedPDFBindings.SignatureTransport
/// One HTTP POST a ``SignatureTransport`` sends: the URL, the
/// `content-type` (`application/timestamp-query` or `application/json`),
/// more headers after it, the body, and two limits the transport
/// enforces.
///
/// Give up after `timeoutMs` milliseconds and answer that it timed out.
/// Stop reading a 2xx reply past `maxReplyBytes` and answer that it was too
/// large; a longer body with another status counts as that status with no
/// body.
public typealias SignatureTransportRequest = EmbedPDFBindings.SignatureTransportRequest
/// One request header, such as an API key or a session token. Headers are
/// sent in the order given.
public typealias SignatureTransportHeader = EmbedPDFBindings.SignatureTransportHeader
/// The answer to one ``SignatureTransport`` POST: the reply, a timeout, a
/// reply too large, or a failure. The first answer wins, and dropping it
/// unanswered counts as a failure.
public typealias SignatureTransportCompletion = EmbedPDFBindings.SignatureTransportCompletion
/// What a `SignatureSigner`'s synchronous members or a `SignatureTrust`
/// throws: `.Kernel(name:code:detail:)` with a kernel code.
public typealias ViewerError = EmbedPDFBindings.ViewerError

extension SignatureSignCompletion {
  /// Fail the signing with `error`, keeping its code (see
  /// `HostFailure.init(_:)`): a cancelled prompt's `operation-cancelled`
  /// is what `sign` throws.
  public func fail(_ error: any Error) {
    failWith(failure: HostFailure(error))
  }
}

/// A document's signature fields: reading, validating, signing and filling
/// them. Get one with `PDFViewer.signatures(for:)`; the viewer needs
/// `ViewerConfig(interaction: true, form: FormConfig(), signature: SignatureConfig())`.
/// Signing uses the signer from `PDFViewer.setSigner(_:)` unless a call names
/// one. It keeps the viewer alive. After its document closes, every call
/// throws `instance-closed`.
public struct SignatureCapability: Sendable {

  /// Current settings shared by every document using this plugin registration.
  public func settings() async throws(PDFError) -> SignatureSettings {
    try await bridged { try await handle.settings() }
  }

  /// Merge the supplied fields. Clear flags remove nullable values; omission preserves them.
  public func updateSettings(_ patch: SignatureSettingsPatch) async throws(PDFError) {
    try await bridged { try await handle.updateSettings(patch: patch) }
  }

  /// Restore the values supplied at registration, preserving registered host resources.
  public func resetSettings() async throws(PDFError) {
    try await bridged { try await handle.resetSettings() }
  }

  /// Whether the session has `doc.download`, which
  /// `readRevision(_:)` needs to hand out the signed bytes.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func canReadRevision() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canReadRevision() }
  }

  let handle: SignatureHandle
  let viewer: PDFViewer

  /// The last snapshot read, `nil` before the first.
  public func snapshot() async throws(PDFError) -> SignatureSnapshot? {
    try await bridged { try await handle.snapshot() }
  }

  /// Whether the signatures are read: idle, loading, ready, forbidden (the
  /// session may not read them), or in error after a read failed.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func status() async throws(PDFError) -> ResourceStatus {
    try await bridged { try await handle.status() }
  }

  /// The signed fields.
  public func signatures() async throws(PDFError) -> [SignatureInfo] {
    try await bridged { try await handle.signatures() }
  }

  /// The signature fields nobody has signed.
  public func unsignedFields() async throws(PDFError) -> [SignatureInfo] {
    try await bridged { try await handle.unsignedFields() }
  }

  /// One signature field, signed or not, from the last snapshot read.
  ///
  /// - Parameter field: The signature field.
  /// - Returns: The field's facts, or `nil` for a field that isn't a
  ///   signature field of this document, or before the first read.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func signature(_ field: FormFieldRef) async throws(PDFError) -> SignatureInfo? {
    try await bridged { try await handle.signature(field: field) }
  }

  /// The last verdicts, `nil` before the first validation.
  public func verdicts() async throws(PDFError) -> [SignatureVerdict]? {
    try await bridged { try await handle.verdicts() }
  }

  /// The whole document's verdict, made from the last verdicts: `nil`
  /// before the first validation, and for a document with nothing signed.
  /// `.validated` events carry it too.
  public func documentVerdict() async throws(PDFError) -> SignatureDocumentVerdict? {
    try await bridged { try await handle.documentVerdict() }
  }

  /// Whether verdicts are pending, for example after a trust change.
  /// A check can run with this flag clear, and a failure can leave it set.
  /// No event announces this flag. Read it again on
  /// ``PDFViewer/observeStateRevisions()``.
  public func hasPendingVerdicts() async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasPendingVerdicts() }
  }

  /// Whether validation failed without current verdicts. A failed repeat
  /// can leave current verdicts in place and this flag clear. `validate` retries.
  public func hasValidationFailed() async throws(PDFError) -> Bool {
    try await bridged { try await handle.hasValidationFailed() }
  }

  /// One signature's last verdict. It doesn't validate: call
  /// `validate(_:_:)` for a fresh one.
  ///
  /// - Parameter field: The signed field.
  /// - Returns: The verdict, or `nil` before the first validation and for
  ///   a field the last validation didn't judge.
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func verdict(_ field: FormFieldRef) async throws(PDFError) -> SignatureVerdict? {
    try await bridged { try await handle.verdict(field: field) }
  }

  /// What the document's signatures allow from here on, from the last
  /// snapshot read, or `nil` before the first read.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func protection() async throws(PDFError) -> DocumentProtection? {
    try await bridged { try await handle.protection() }
  }

  /// A parked two-phase signing: the document is read-only until it
  /// completes or is aborted.
  public func pending() async throws(PDFError) -> SignaturePending? {
    try await bridged { try await handle.pending() }
  }

  /// A signing, mark operation or validation data write is in progress.
  public func isBusy() async throws(PDFError) -> Bool {
    try await bridged { try await handle.isBusy() }
  }

  /// What placing a mark on a field does: the config's mode, else `.sign`.
  /// With no signer set, signing then throws ``PDFError/Code/invalidInput``.
  public func mode() async throws(PDFError) -> SignatureMode {
    try await bridged { try await handle.mode() }
  }

  /// The field the next picked mark goes to.
  public func target() async throws(PDFError) -> FormFieldRef? {
    try await bridged { try await handle.target() }
  }

  /// Whether signing `field` is allowed: `doc.sign`, or `fields:sign` for
  /// its group. Returns `false` for a missing field or one locked by a signature.
  public func canSign(_ field: FormFieldRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canSign(field: field) }
  }

  /// Whether you may draw a visible mark into `field`. The same signing permission and
  /// field-lock checks apply as for ``canSign(_:)``.
  public func canFill(_ field: FormFieldRef) async throws(PDFError) -> Bool {
    try await bridged { try await handle.canFill(field: field) }
  }

  /// The config allows certifying and `doc.sign.certify` is granted.
  public func canCertify() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canCertify() }
  }

  /// Re-read the snapshot. `nil` when the engine has no signatures.
  public func refresh() async throws(PDFError) -> SignatureSnapshot? {
    try await bridgedCancellable { token in try await handle.refresh(cancel: token) }
  }

  /// Judge every signature. Without trust anchors a good one tops out at
  /// `.validUntrusted`.
  public func validate(_ request: SignatureValidateRequest = SignatureValidateRequest()) async throws(PDFError)
    -> [SignatureVerdict]
  {
    try await bridgedCancellable { token in try await handle.validate(request: request, cancel: token) }
  }

  /// Checks all signatures and returns the verdict for this signed field.
  public func validate(_ field: FormFieldRef, _ request: SignatureValidateRequest = SignatureValidateRequest())
    async throws(PDFError) -> SignatureVerdict
  {
    try await bridgedCancellable { token in
      try await handle.validateField(field: field, request: request, cancel: token)
    }
  }

  /// What changed after signature `since` (its index), up to the saved
  /// bytes or the working copy. An index below zero or past `UInt32.max`
  /// throws `invalid-input`.
  public func analyzeChanges(since: Int, until: SignatureModificationsBasis = .workingCopy)
    async throws(PDFError) -> SignatureChangeAnalysis
  {
    let since: UInt32 = try since.toWire("signature index")
    return try await bridgedCancellable { token in
      try await handle.analyzeChanges(since: since, until: until, cancel: token)
    }
  }

  /// The revision the signature on `field` seals: a complete PDF of its own.
  public func readRevision(_ field: FormFieldRef) async throws(PDFError) -> Data {
    try await bridgedCancellable { token in try await handle.readRevision(field: field, cancel: token) }
  }

  /// Name the field the next picked mark goes to; `nil` clears.
  public func setTarget(_ field: FormFieldRef?) async throws(PDFError) {
    try await bridged { try await handle.setTarget(field: field) }
  }

  /// Ask the app to show a signed field's facts (`.inspectionRequested`).
  public func requestInspection(_ field: FormFieldRef) async throws(PDFError) {
    try await bridged { try await handle.requestInspection(field: field) }
  }

  /// Seal `input.field` with `signer`, or the viewer's. Fails with the
  /// signer's own error when it throws, and leaves nothing pending. Without a
  /// field, it seals the document in one it makes, which shows nowhere and is in
  /// the result.
  ///
  /// The text this writes before it seals is the form plugin's drafts. The
  /// native form layer (`FormLayerModel` in EmbedPDFModels) keeps its own:
  /// sign through `FormLayerModel.sign(_:with:)`, or await its
  /// `commitDrafts()` first, or the field's value from before the editor
  /// opened is sealed.
  public func sign(_ input: SignatureSignInput, with signer: (any SignatureSigner)? = nil) async throws(PDFError)
    -> SignatureCompletion
  {
    try await bridgedCancellable { token in try await handle.sign(input: input, signer: signer, cancel: token) }
  }

  /// ``sign(_:with:)``, with facts the key's holder states in the signature.
  ///
  /// - Parameters:
  ///   - input: What to sign, and how.
  ///   - signer: The key. The facts are its holder's, so the viewer's signer
  ///     can't stand in here: it takes its own in
  ///     ``PDFViewer/setSigner(_:claims:)``.
  ///   - claims: The facts, read once, as the signing starts. ``SignatureClaims``
  ///     holds a fixed list. The signature proves that the key signed them, and
  ///     nobody verifies that they're true.
  /// - Throws: ``PDFError/Code/invalidInput`` for a kind stated twice or a value
  ///   that isn't one, before the key is asked.
  @_disfavoredOverload  // `signatures.sign` without labels stays the method above.
  public func sign(
    _ input: SignatureSignInput, with signer: any SignatureSigner, claims: any SignatureClaimsProvider
  ) async throws(PDFError) -> SignatureCompletion {
    try await bridgedCancellable { token in
      try await handle.sign(input: input, signer: signer, cancel: token, claims: claims)
    }
  }

  /// Moves the stage to the field's box, a third down the view, smoothly. Does
  /// nothing without the stage plugin, for a field with no box, and for one the
  /// document doesn't have.
  ///
  /// - Throws: ``PDFError/Code/instanceClosed`` when the document is closed.
  public func reveal(_ field: FormFieldRef) async throws(PDFError) {
    try await bridged { try await handle.reveal(field: field) }
  }

  /// Seal your part as the last step, with one signature: pick the field
  /// (the first one in document order you may sign and haven't, unless
  /// `options.field` names one), write the day of signing and what is still
  /// typed, check the form, ask `signer` (or the viewer's) for the key,
  /// prepare, check the form the engine holds, and seal. Resolves
  /// `.incomplete(missing:invalid:)`, with nothing signed, when something is
  /// missing or invalid at either check; `missing` also holds the signature
  /// field while no mark is drawn in it.
  ///
  /// Throws before anything is written for no field to sign, a field you may
  /// not sign, another `finish` running or a pending two-step signing. A
  /// missing key throws `invalid-input` only after the form is checked, when
  /// the day of signing is already written. Cancelling the task throws
  /// `operation-cancelled`.
  ///
  /// "What is still typed" is the form plugin's drafts. The native form
  /// layer (`FormLayerModel` in EmbedPDFModels) keeps its own: finish through
  /// `FormLayerModel.finish(_:with:)`, or await its `commitDrafts()` first,
  /// or the field's value from before the editor opened is sealed.
  public func finish(
    _ options: SignatureFinishOptions = SignatureFinishOptions(), with signer: (any SignatureSigner)? = nil
  ) async throws(PDFError) -> SignatureFinishResult {
    try await bridgedCancellable { token in
      try await handle.finish(options: options, signer: signer, cancel: token)
    }
  }

  /// ``finish(_:with:)``, with facts the key's holder states in the signature,
  /// as for ``sign(_:with:claims:)``.
  @_disfavoredOverload  // `signatures.finish` without labels stays the method above.
  public func finish(
    _ options: SignatureFinishOptions = SignatureFinishOptions(), with signer: any SignatureSigner,
    claims: any SignatureClaimsProvider
  ) async throws(PDFError) -> SignatureFinishResult {
    try await bridgedCancellable { token in
      try await handle.finish(options: options, signer: signer, cancel: token, claims: claims)
    }
  }

  /// Whether `finish(_:with:)` has a field to sign: a signature field you
  /// may sign that isn't signed yet.
  public func canFinish() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canFinish() }
  }

  /// Phase one of an external signing: the digest to sign elsewhere.
  /// Cancelling the task either throws ``PDFError/Code/operationCancelled`` and
  /// leaves nothing parked, or comes too late and returns the signing. Then
  /// complete it, or give it up with `cancelPending()`. After the throw the
  /// document takes changes again at once, though ``pending()`` can still name
  /// the signing for a moment.
  public func prepareSignature(_ input: SignaturePrepareInput) async throws(PDFError) -> SignaturePrepared {
    try await bridgedCancellable { token in try await handle.prepareSignature(input: input, cancel: token) }
  }

  /// Phase two: seal the parked signing with a detached CMS. Cancelled
  /// before the seal, it leaves the signing parked, to complete or to give
  /// up with `cancelPending()`. A seal that has started lands.
  public func completeSignature(_ signingId: String, cms: Data) async throws(PDFError) -> SignatureCompletion {
    try await bridgedCancellable { token in
      try await handle.completeSignature(signingId: signingId, cms: cms, cancel: token)
    }
  }

  /// Give up the parked signing, if any. Cancelled before that happens, it
  /// leaves the signing parked, to complete or to give up later.
  public func cancelPending() async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.cancelPending(cancel: token) }
  }

  /// Draw `mark` into an unsigned field without sealing it. Cancelled before
  /// the mark is written, it draws nothing. A write that has started lands.
  public func fill(_ field: FormFieldRef, with mark: SignatureMark) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.fillField(field: field, mark: mark, cancel: token) }
  }

  /// Undo a visual fill. A clear that has started lands, cancelled or not.
  public func clearField(_ field: FormFieldRef) async throws(PDFError) {
    try await bridgedCancellable { token in try await handle.clearField(field: field, cancel: token) }
  }

  /// Into a field by `mode`, or freely on a page as a stamp. Cancelled before
  /// the mark is written, it places nothing. A write that has started lands.
  public func place(_ mark: SignatureMark, at target: SignaturePlaceTarget) async throws(PDFError)
    -> SignaturePlaceResult
  {
    try await bridgedCancellable { token in try await handle.placeMark(mark: mark, target: target, cancel: token) }
  }

  /// Collects evidence for offline checks of a signed field, or all signatures
  /// when `field` is `nil`. The `revocation` route supplies missing answers.
  /// The viewer stores the required answers in one write or none at all.
  /// With `documentTimestamp` enabled, it then requests a document timestamp
  /// if evidence was added or a selected signature lacks document timestamp
  /// coverage.
  ///
  /// Throws `permission-denied` without `doc.sign` and `invalid-input`
  /// without `revocation`, trust anchors or a required timestamp authority.
  public func addValidationInfo(_ field: FormFieldRef? = nil) async throws(PDFError)
    -> SignatureValidationInfoAdded
  {
    try await bridgedCancellable { token in try await handle.addValidationInfo(field: field, cancel: token) }
  }

  /// Whether `addValidationInfo` can run: the `revocation` setting, trust
  /// anchors and `doc.sign`.
  public func canAddValidationInfo() async throws(PDFError) -> Bool {
    try await bridged { try await handle.canAddValidationInfo() }
  }

  /// Signed, filled, cleared, validated, protection changed, invalidating,
  /// target changed, sign requested and inspection requested. Finishes when
  /// the document closes or the viewer is destroyed.
  /// Each read is a new subscription.
  public var events: AsyncStream<SignatureEvent> {
    viewer.registry.stream { handle.subscribe(listener: $0) }
  }
}

extension EventRelay: SignatureEventListener where Event == SignatureEvent {
  func onEvent(event: SignatureEvent) {
    continuation.yield(event)
  }

  func onEnd() {
    continuation.finish()
  }
}

extension PDFViewer {
  /// The signature capability for an open document.
  ///
  /// The signature plugin needs the interaction and form plugins:
  /// `ViewerConfig(interaction: true, form: FormConfig(), signature:
  /// SignatureConfig())`.
  ///
  /// - Parameter document: A document this viewer opened.
  /// - Returns: A capability bound to `document`. It keeps the viewer
  ///   alive.
  /// - Throws: ``PDFError/Code/unsupported`` when the viewer was configured
  ///   without the signature plugin, ``PDFError/Code/notFound`` for a
  ///   document the viewer doesn't hold, ``PDFError/Code/notReady`` when
  ///   it hasn't finished opening, or ``PDFError/Code/instanceClosed``
  ///   after the viewer shuts down.
  public func signatures(for document: DocumentInfo) async throws(PDFError) -> SignatureCapability {
    let handle = try await bridged { try await host.signature(documentId: document.id) }
    return SignatureCapability(handle: handle, viewer: self)
  }

  /// The signer `sign` uses when a call names none, for every document.
  /// Takes effect at the next signing. `nil` clears it.
  /// Facts that ``setSigner(_:claims:)`` set go with the signer they came with.
  public func setSigner(_ signer: (any SignatureSigner)?) {
    host.setSignatureSigner(signer: signer)
  }

  /// ``setSigner(_:)``, with facts the key's holder states in each signature it
  /// makes.
  ///
  /// - Parameters:
  ///   - signer: The key.
  ///   - claims: The facts, asked for once as each signing starts. Nobody
  ///     verifies them: see ``SignatureClaimedAttribute``.
  @_disfavoredOverload  // `viewer.setSigner` without labels stays the method above.
  public func setSigner(_ signer: any SignatureSigner, claims: any SignatureClaimsProvider) {
    host.setSignatureSigner(signer: signer, claims: claims)
  }

  /// The anchors validation trusts, each for every use, from your app.
  /// `nil` makes every verdict top out at `.validUntrusted`. Every open
  /// document marks its verdicts pending and checks its signatures again.
  ///
  /// A ``TrustAnchors`` built with `uses` or `name` and at least one
  /// certificate is set as its ``TrustAnchors/port()``, so those hold. With
  /// no anchors, named or not, a verdict reads `.unknown` with
  /// `.noneConfigured`.
  public func setTrust(_ trust: (any SignatureTrust)?) {
    if let anchors = trust as? TrustAnchors, let port = anchors.restricted {
      host.setSignatureTrustPort(port: port)
    } else {
      host.setSignatureTrust(trust: trust)
    }
  }

  /// The trust validation uses, with what each anchor may vouch for and
  /// where it comes from, in place of what `setTrust(_:)` set before. Every
  /// open document marks its verdicts pending and checks its signatures
  /// again. Clear it with `setTrust(nil)`.
  public func setTrust(_ port: SignatureTrustPort) {
    host.setSignatureTrustPort(port: port)
  }

  /// Which timestamp authorities may timestamp what this viewer seals: a
  /// timestamp from one it doesn't vouch for is refused, and so is the
  /// signing. `nil` uses the trust `setTrust(_:)` set. Set it when that
  /// trust holds more than your own certificates. It takes effect at the
  /// next seal; nothing is checked again.
  public func setTimestampTrust(_ port: SignatureTrustPort?) {
    host.setSignatureTimestampTrust(port: port)
  }

  /// The HTTP stack the signature plugin's timestamp authority and
  /// revocation route post through, for every document. Read per request;
  /// with `nil` every request fails with no reply. Usually
  /// `URLSessionSignatureTransport()`.
  public func setSignatureTransport(_ transport: (any SignatureTransport)?) {
    host.setSignatureTransport(transport: transport)
  }
}

/// A trust port of your own certificates, each with what it may vouch for
/// and for which signers (upstream's `trustedCertificates`). A verdict names
/// the entry that vouched as `.app(name:)`: its `name`, or the name in its
/// certificate.
///
/// - Throws: ``PDFError/Code/invalidInput`` for an entry whose certificate
///   can't be read.
public func trustedCertificates(_ entries: [SignatureTrustedCertificate]) throws(PDFError) -> SignatureTrustPort {
  do { return try EmbedPDFBindings.trustedCertificates(entries: entries) } catch { throw PDFError(error) }
}

/// One trust port for several (upstream's `combineTrust`). Every anchor
/// keeps its own source, uses and limits; the order decides only which
/// source a verdict names when several vouch. A port that fails is a gap,
/// and the others still answer. With none, trust is unknown.
public func combineTrust(_ ports: [SignatureTrustPort]) -> SignatureTrustPort {
  EmbedPDFBindings.combineTrust(ports: ports)
}

/// A trust port over your own ``SignatureTrustProvider``, asked for every
/// signature and every timestamp checked.
public func foreignTrust(_ provider: any SignatureTrustProvider) -> SignatureTrustPort {
  EmbedPDFBindings.foreignTrust(provider: provider)
}
