package com.embedpdf

import kotlinx.coroutines.flow.Flow
import uniffi.epdf_ffi.CancelToken
import uniffi.epdf_plugin_signature.SignatureEventListener
import uniffi.epdf_plugin_signature.SignatureHandle

/**
 * The signature plugin's live settings, shared by every document: what placing a mark on a field
 * does (`mode`, `null` for the default), whether the UI may offer a certification, whether a
 * timestamp authority and a revocation route are set, and whether a document timestamp follows the
 * validation data.
 *
 * The authority and the routes themselves aren't read back: only whether each is set.
 */
public typealias SignatureSettings = uniffi.epdf_plugin_signature.SignatureSettings
/**
 * A partial [SignatureSettings] for [SignatureCapability.updateSettings]. A `null` member leaves
 * that setting as it is, and each `clear` flag removes the mode, the timestamp authority, the
 * revocation route used after signing, or the one used when checking.
 */
public typealias SignatureSettingsPatch = uniffi.epdf_plugin_signature.SignatureSettingsPatch
/**
 * Installs the signature plugin: `ViewerConfig(interaction = true, form = FormConfig(), signature =
 * SignatureConfig())`.
 *
 * Every member is optional: the mode (`null` is `SIGN`, whether or not a signer is set yet),
 * whether the UI may offer a certification (`null` is `false`), a timestamp authority for every
 * signature, a revocation route whose answers are stored right after every seal (it needs trust
 * anchors), whether a document timestamp follows them, and a route asked for missing answers whenever
 * signatures are checked, also on opening (`validationRevocation`; `null` asks nothing). The signer and the trust anchors aren't
 * here: set them with [PdfViewer.setSigner] and [PdfViewer.setTrust]. Signing with no signer set,
 * and none passed to the call, throws [PdfException.Code.INVALID_INPUT].
 */
public typealias SignatureConfig = uniffi.epdf_plugin_signature.SignatureConfig
/**
 * What placing a mark on a signature field does: seal it with the signer (`SIGN`), draw the mark in
 * without sealing (`VISUAL`), draw it in for a flow that seals with [SignatureCapability.finish]
 * (`FINISH`), or neither (`ASK`), which sends [SignatureEventSignRequested] so your app decides.
 */
public typealias SignatureMode = uniffi.epdf_plugin_signature.SignatureMode
/**
 * The document's signatures, revisions and protection, as one read.
 *
 * When `chainValid` is `false` the file's cross-reference chain is broken, and every fact about its
 * bytes is indeterminate.
 */
public typealias SignatureSnapshot = uniffi.epdf_plugin_signature.SignatureSnapshot
/**
 * One saved revision: the first `end` bytes of the file, index 0 being the original document.
 * `signatureIndex` is the signature that seals exactly this revision, or `null`.
 */
public typealias SignatureRevision = uniffi.epdf_plugin_signature.SignatureRevision
/**
 * One signature field, signed or not, as the file stores it: its place in the list, its field and
 * widget, the `/ByteRange` and its coverage, what the signer claimed, and the locks and seed values
 * it carries.
 *
 * Nothing here is checked: a [SignatureVerdict] says whether the signature holds.
 */
public typealias SignatureInfo = uniffi.epdf_plugin_signature.SignatureInfo
/**
 * A signature field's widget: its annotation ref (`null` when it can't be addressed as an
 * annotation), its object number, and its page (`null` when no page lists it).
 */
public typealias SignatureWidget = uniffi.epdf_plugin_signature.SignatureWidget
/**
 * Whether a signature names a signer (`SIGNATURE`) or is a document timestamp (`TIMESTAMP`,
 * `/DocTimeStamp`) that only proves when.
 */
public typealias SignatureKind = uniffi.epdf_plugin_signature.SignatureKind
/**
 * How a signature's `/ByteRange` relates to the file. `WHOLE_REVISION` covers exactly one revision
 * except the signature's own `/Contents`. `PARTIAL` is a well-formed range that seals no whole
 * revision. `MALFORMED` means the range or the signature's `/Contents` is unusable.
 */
public typealias SignatureCoverage = uniffi.epdf_plugin_signature.SignatureCoverage
/**
 * What the signer wrote into the signature dictionary: name, reason, location, contact and when
 * they say they signed (`signedAt`, ISO 8601).
 *
 * None of it is verified. A trusted timestamp, in [SignatureVerdict]'s `timestamp`, is the time you
 * can rely on.
 */
public typealias SignatureSignerClaims = uniffi.epdf_plugin_signature.SignatureSignerClaims
/**
 * A signature field's seed value (`/SV`): the parser, filter, sub-filters, digest methods and
 * reasons the field asks a signer to use, each with whether it's required.
 *
 * When `unsupportedRequired` is `true`, the field requires something the engine doesn't implement,
 * and signing it is refused.
 */
public typealias SignatureSeedValue = uniffi.epdf_plugin_signature.SignatureSeedValue
/**
 * A field lock: a FieldMDP transform or a field's `/Lock`. It freezes every field (`ALL`), the
 * named ones (`INCLUDE`), or every field but those (`EXCLUDE`); a name covers the fields under it.
 * `permission`, 1 to 3, tightens the document's DocMDP level too, but only for the first signature or
 * from a `/Lock` the field already has: on a later signature it has no effect. In a document that's already
 * signed, a lock over another signature field makes the earlier signatures invalid.
 */
public typealias SignatureFieldLock = uniffi.epdf_plugin_signature.SignatureFieldLock
/**
 * Which fields a [SignatureFieldLock] freezes: `ALL`, only those in `fields` (`INCLUDE`), or every
 * field but those (`EXCLUDE`).
 */
public typealias SignatureFieldLockAction = uniffi.epdf_plugin_signature.SignatureFieldLockAction
/**
 * The modification levels a signature declares. `NONE` allows no changes. `LTA` is the
 * no-changes certification level (DocMDP permission 1). `FILL` (permission 2) allows form
 * filling, signing and new signature fields. `ANNOTATE` (permission 3) also allows annotations.
 *
 * > When the engine enforces `LTA`, it blocks every document write. When validating the
 * > certification, it judges later additions of document timestamps or validation data as
 * > `FORBIDDEN` changes, including additions made by another viewer.
 */
public typealias SignatureModificationLevel = uniffi.epdf_plugin_signature.SignatureModificationLevel
/**
 * What the document's signatures mean for what comes after.
 *
 * `enforced` is the [SignatureModificationLevel] the engine applies. A certification or field
 * lock can set it. It is `null` when no signer declared a limit. `judged` is the level readers
 * use to judge later changes. It is `null` when nothing is signed. `certification` is the
 * certifying signature, and `fieldLocks` records the fields signatures locked.
 */
public typealias DocumentProtection = uniffi.epdf_plugin_signature.DocumentProtection
/**
 * The certification signature, by its index, and its DocMDP permission: 1 lets nothing change, 2
 * allows filling in and signing, and 3 also allows comments.
 */
public typealias DocumentCertification = uniffi.epdf_plugin_signature.DocumentCertification
/**
 * A field lock an earlier signature established: the signature's index, whether it came from its
 * FieldMDP or its field's `/Lock`, and what it freezes.
 */
public typealias DocumentFieldLock = uniffi.epdf_plugin_signature.DocumentFieldLock
/**
 * Where a [DocumentFieldLock] comes from: the signature's FieldMDP transform (`FIELDMDP`) or the
 * `/Lock` of the field it signed (`LOCK`).
 */
public typealias DocumentFieldLockSource = uniffi.epdf_plugin_signature.DocumentFieldLockSource
/**
 * A two-step signing waiting for its CMS: its `signingId` and field. The document is read-only
 * until [SignatureCapability.completeSignature] seals it or [SignatureCapability.cancelPending]
 * gives it up.
 */
public typealias SignaturePending = uniffi.epdf_plugin_signature.SignaturePending
/**
 * One signature, judged: whether its bytes are intact, whether it matches its certificate, whether
 * you trust that certificate, what changed since, whether a certificate was revoked, its timestamp,
 * and whether the file alone lets it be checked later.
 *
 * `claimedAttributes` is what the signer states about themselves, such as an email address
 * ([claimedEmailAddress]). It's their own word, and nothing verifies it: say so wherever you show it.
 * `claimedAttributesProblem` says why it can't be read, and doesn't make the signature invalid.
 *
 * `summary` puts them together, unsaved edits included, and `persistedSummary` does so for the file
 * as opened. `shownSummary` is the one answer to show. A summary is `INVALID` only on proof and
 * `INDETERMINATE` when something can't be established. Without trust anchors, a good signature is
 * `VALID_UNTRUSTED` at best.
 */
public typealias SignatureVerdict = uniffi.epdf_plugin_signature.SignatureVerdict
/**
 * Whether the signed bytes still hash to what the CMS signed: `VALID`, `INVALID`, or
 * `INDETERMINATE` when it can't be checked.
 */
public typealias SignatureIntegrity = uniffi.epdf_plugin_signature.SignatureIntegrity
/**
 * Whether the CMS signature matches its own certificate: `VALID`, `INVALID`, or `UNSUPPORTED` for
 * an algorithm the engine can't check.
 */
public typealias SignatureCryptography = uniffi.epdf_plugin_signature.SignatureCryptography
/**
 * Whether the signer's certificate chain leads to one of your trust anchors and was within its
 * dates at the validation time: `TRUSTED`, `UNTRUSTED`, or `UNKNOWN`. `trustReason` says why not.
 */
public typealias SignatureTrustStatus = uniffi.epdf_plugin_signature.SignatureTrustStatus
/**
 * When a verdict judged the certificate chain: [SignatureValidationTimeNow], or
 * [SignatureValidationTimeTimestamp], a verified RFC 3161 token's time as ISO 8601.
 */
public typealias SignatureValidationTime = uniffi.epdf_plugin_signature.SignatureValidationTime
/**
 * A [SignatureValidationTime]: the chain was judged at the time of validation.
 */
public typealias SignatureValidationTimeNow = uniffi.epdf_plugin_signature.SignatureValidationTime.Now
/**
 * A [SignatureValidationTime]: the chain was judged at a verified RFC 3161 token's time, `genTime`,
 * ISO 8601.
 */
public typealias SignatureValidationTimeTimestamp = uniffi.epdf_plugin_signature.SignatureValidationTime.Timestamp
/**
 * What [uniffi.epdf_plugin_signature.SignatureValidateRequest.validationTime] asks for:
 * [SignatureRequestedTimeEarliestTimestamp] (the default),
 * [SignatureRequestedTimeNow], or a token's time. A verdict's own time stays
 * a [SignatureValidationTime].
 */
public typealias SignatureRequestedTime = uniffi.epdf_plugin_signature.SignatureRequestedTime
/**
 * A [SignatureRequestedTime]: each signature at the earliest trusted timestamp over what it signed,
 * and now when there is none. The default.
 */
public typealias SignatureRequestedTimeEarliestTimestamp = uniffi.epdf_plugin_signature.SignatureRequestedTime.EarliestTimestamp
/**
 * A [SignatureRequestedTime]: every certificate as of now.
 */
public typealias SignatureRequestedTimeNow = uniffi.epdf_plugin_signature.SignatureRequestedTime.Now
/**
 * A [SignatureRequestedTime]: an RFC 3161 token's time, `genTime`, as ISO 8601.
 */
public typealias SignatureRequestedTimeTimestamp = uniffi.epdf_plugin_signature.SignatureRequestedTime.Timestamp
/**
 * What changed after a signature, as its verdict holds it: the verdict, a sentence of detail, which
 * bytes were judged, how many revisions came after the signed one, and whether a later change was
 * undone.
 */
public typealias SignatureModifications = uniffi.epdf_plugin_signature.SignatureModifications
/**
 * Whether what changed after a signature is allowed: `UNCHANGED`, `PERMITTED` (such as a field
 * filled in or another signature), `FORBIDDEN` (such as a rotated page), or `INDETERMINATE` when
 * part of the file can't be read.
 *
 * A `FORBIDDEN` verdict makes a [SignatureVerdict]'s `summary` `INVALID`, even when the signed
 * bytes and the cryptography check out.
 */
public typealias SignatureModificationsVerdict = uniffi.epdf_plugin_signature.SignatureModificationsVerdict
/**
 * Which bytes a judgment covers: the saved file (`PERSISTED`), or the saved file with your unsaved
 * changes (`WORKING_COPY`), which is what the file will say once you save.
 */
public typealias SignatureModificationsBasis = uniffi.epdf_plugin_signature.SignatureModificationsBasis
/**
 * The one answer a UI shows for a signature or a timestamp: `VALID`, `VALID_UNTRUSTED` (good, but
 * not to an anchor you trust), `INVALID` (only on proof), or `INDETERMINATE`. Never `VALID` without
 * trust anchors.
 */
public typealias SignatureSummary = uniffi.epdf_plugin_signature.SignatureSummary
/**
 * The options of [SignatureCapability.validate]: when the certificate chains are judged (`null` is
 * [SignatureRequestedTimeEarliestTimestamp]) and which bytes (`null` is `WORKING_COPY`).
 */
public typealias SignatureValidateRequest = uniffi.epdf_plugin_signature.SignatureValidateRequest
/**
 * What [SignatureCapability.analyzeChanges] found: the verdict, the change that decided it
 * (`primary`), which bytes were judged, how many revisions came after the signed one, and the
 * objects rewritten since that hold the signed value again.
 */
public typealias SignatureChangeAnalysis = uniffi.epdf_plugin_signature.SignatureChangeAnalysis
/**
 * The change that decided an analysis: the rule that allowed or forbade it, its verdict, the object
 * it's about, and a sentence of detail. Show it next to a `FORBIDDEN` verdict.
 */
public typealias SignatureChangeFinding = uniffi.epdf_plugin_signature.SignatureChangeFinding
/**
 * What one rule made of a change: `PERMITTED`, `FORBIDDEN`, or `INCOMPLETE` when the rule couldn't
 * decide.
 */
public typealias SignatureFindingVerdict = uniffi.epdf_plugin_signature.SignatureFindingVerdict
/**
 * What goes into a signature field: a stamp-library asset by id ([SignatureMarkAsset], which needs
 * the stamp plugin), or artwork bytes, a PDF, PNG or JPEG ([SignatureMarkSource]).
 */
public typealias SignatureMark = uniffi.epdf_plugin_signature.SignatureMark
/**
 * A [SignatureMark]: a stamp-library asset, by `assetId`. It needs the stamp plugin.
 */
public typealias SignatureMarkAsset = uniffi.epdf_plugin_signature.SignatureMark.Asset
/**
 * A [SignatureMark]: artwork bytes, a PDF, PNG or JPEG.
 */
public typealias SignatureMarkSource = uniffi.epdf_plugin_signature.SignatureMark.Source
/**
 * What the signature dictionary says about the signer: name, reason, location and contact. Every
 * member is optional. In `sign` and `finish`, `name` defaults to the certificate's common name.
 * `prepareSignature` doesn't know the certificate, so without a `name` it writes none. Readers see it
 * as the signer's claim.
 */
public typealias SignatureSignerInput = uniffi.epdf_plugin_signature.SignatureSignerInput
/**
 * What [SignatureCapability.sign] takes: the field, the mark drawn into it (`null` leaves
 * the field looking as it does), what the signature dictionary says about the signer, and the options below.
 *
 * `certify` is a DocMDP permission, 1 to 3: it needs `doc.sign.certify` and no earlier signature
 * in the document. The `allowCertify` setting doesn't stop it: that decides what
 * [SignatureCapability.canCertify] answers, and whether [SignatureCapability.place] asks your app
 * before it makes the first signature. `lock` is a field lock for this signature, also written as the
 * field's `/Lock` while nothing in the document is signed yet. `timestampAuthority` overrides the setting for this call; `null` uses it.
 *
 * `contentsSizeBytes` is the room the file reserves for the signature, 256 bytes to 4 MiB; `null`
 * works it out from the key and the authority. A room the key's signature can't fit, or one out of
 * that range, is refused before the key is asked to sign.
 *
 * Without a `field`, the signature is the document's own: it gets a field that shows nowhere, needs
 * `doc.sign`, and takes no `mark`. The [SignatureCompletion]'s `signature.field` names the field.
 */
public typealias SignatureSignInput = uniffi.epdf_plugin_signature.SignatureSignInput
/**
 * What [SignatureCapability.prepareSignature] takes: what `sign` takes, plus the CMS profile
 * (`subFilter`, `ETSI.CAdES.detached` when `null`, or `adbe.pkcs7.detached`) and the digest the
 * external signer will use. `timestampAuthority` is the one the second step stamps with; the first
 * step reserves room for its token. `contentsSizeBytes` is the room the file reserves for the
 * signature, 256 bytes to 4 MiB; `null` is 8192, or 16384 with a timestamp authority.
 *
 * `field` can be left out as in [SignatureSignInput]. [SignaturePrepared]'s `field` names the one made.
 */
public typealias SignaturePrepareInput = uniffi.epdf_plugin_signature.SignaturePrepareInput
/**
 * The first step of a two-step signing: the digest to sign elsewhere and its algorithm (`sha256`,
 * `sha384` or `sha512`), the `signingId` to complete it with, the byte range and room reserved for
 * the CMS, and the version the second step must find. `field` is the field made for a signing without
 * one, `null` when you named one. `expiresAt` is always `null`: a prepared
 * signing lasts until it's completed or cancelled, or the document closes.
 */
public typealias SignaturePrepared = uniffi.epdf_plugin_signature.SignaturePrepared
/**
 * What a signing was built on: the SHA-256 of the saved bytes, and the working copy's edit sequence
 * number at the time (`editsVersion`).
 */
public typealias SignatureVersionRef = uniffi.epdf_plugin_signature.SignatureVersionRef
/**
 * A saved version of the document: the SHA-256 of its bytes, and its size in bytes.
 */
public typealias SignatureBaseVersion = uniffi.epdf_plugin_signature.SignatureBaseVersion
/**
 * A finished signing: the signature as the file now holds it, the version the sealed bytes became
 * and the one they were built on, the protection after it, and the validation data the `revocation`
 * setting added right after the seal.
 *
 * `validationInfoError` says why adding that data failed. The signature is sealed either way.
 */
public typealias SignatureCompletion = uniffi.epdf_plugin_signature.SignatureCompletion
/**
 * Whether a signing sealed now (`COMPLETED`), or was a repeat of one already completed with the
 * same CMS (`ALREADY_COMPLETED`).
 */
public typealias SignatureCompletionStatus = uniffi.epdf_plugin_signature.SignatureCompletionStatus
/**
 * What [SignatureCapability.finish] takes: which field to sign, and what
 * [SignatureCapability.sign] takes about the signature, `contentsSizeBytes`
 * included. Everything can be left out.
 */
public typealias SignatureFinishOptions = uniffi.epdf_plugin_signature.SignatureFinishOptions
/**
 * What [SignatureCapability.finish] locks over the signer's part:
 * [SignatureFinishLockWithout], the lock `sign` uses by default, or
 * [SignatureFinishLockFields]. Left out, it is the signer's part.
 */
public typealias SignatureFinishLock = uniffi.epdf_plugin_signature.SignatureFinishLock
/**
 * A [SignatureFinishLock]: no lock of `finish`'s own. The one [SignatureCapability.sign] uses by
 * default still applies.
 */
public typealias SignatureFinishLockWithout = uniffi.epdf_plugin_signature.SignatureFinishLock.Without
/**
 * A [SignatureFinishLock]: the field lock in `lock`.
 */
public typealias SignatureFinishLockFields = uniffi.epdf_plugin_signature.SignatureFinishLock.Fields
/**
 * What [SignatureCapability.finish] resolves: [SignatureFinishResultSigned],
 * or [SignatureFinishResultIncomplete] with nothing signed.
 */
public typealias SignatureFinishResult = uniffi.epdf_plugin_signature.SignatureFinishResult
/**
 * A [SignatureFinishResult]: the field that was sealed, and the finished signing.
 */
public typealias SignatureFinishResultSigned = uniffi.epdf_plugin_signature.SignatureFinishResult.Signed
/**
 * A [SignatureFinishResult]: nothing was signed. `missing` holds the fields still to fill, and the
 * signature field while no mark is drawn in it; `invalid` holds the values that fail validation.
 */
public typealias SignatureFinishResultIncomplete = uniffi.epdf_plugin_signature.SignatureFinishResult.Incomplete
/**
 * Where [SignatureCapability.place] puts a mark: into a signature field, as the mode says
 * ([SignaturePlaceTargetField]), or freely on a page as a stamp ([SignaturePlaceTargetFree]).
 */
public typealias SignaturePlaceTarget = uniffi.epdf_plugin_signature.SignaturePlaceTarget
/**
 * A [SignaturePlaceTarget]: into a signature field, as [SignatureCapability.mode] says.
 */
public typealias SignaturePlaceTargetField = uniffi.epdf_plugin_signature.SignaturePlaceTarget.Field
/**
 * A [SignaturePlaceTarget]: freely on a page as a stamp, centered on `at` in page space (top-left
 * origin, y down), with an optional width in PDF points and rotation.
 */
public typealias SignaturePlaceTargetFree = uniffi.epdf_plugin_signature.SignaturePlaceTarget.Free
/**
 * What [SignatureCapability.place] did: sealed the field ([SignaturePlaceResultSigned]), drew the
 * mark in without sealing ([SignaturePlaceResultFilled]), sent [SignatureEventSignRequested] for
 * your app to decide ([SignaturePlaceResultRequested]), or made a stamp annotation from a free
 * placement ([SignaturePlaceResultPlaced]).
 */
public typealias SignaturePlaceResult = uniffi.epdf_plugin_signature.SignaturePlaceResult
/**
 * A [SignaturePlaceResult]: the field was sealed, with the finished signing.
 */
public typealias SignaturePlaceResultSigned = uniffi.epdf_plugin_signature.SignaturePlaceResult.Signed
/**
 * A [SignaturePlaceResult]: the mark was drawn into the field without sealing it.
 */
public typealias SignaturePlaceResultFilled = uniffi.epdf_plugin_signature.SignaturePlaceResult.Filled
/**
 * A [SignaturePlaceResult]: [SignatureEventSignRequested] fired, and your app decides.
 */
public typealias SignaturePlaceResultRequested = uniffi.epdf_plugin_signature.SignaturePlaceResult.Requested
/**
 * A [SignaturePlaceResult]: a free placement became the stamp annotation in `annotation`.
 */
public typealias SignaturePlaceResultPlaced = uniffi.epdf_plugin_signature.SignaturePlaceResult.Placed
/**
 * A change to a document's signatures, from [SignatureCapability.observeEvents].
 *
 * [SignatureEventSigned], [SignatureEventFilled] and [SignatureEventCleared] follow a seal, a mark
 * drawn in and a mark taken out. [SignatureEventValidated] carries new verdicts, and
 * [SignatureEventProtectionChanged] the document's protection.
 * [SignatureEventInvalidationPredicted] fires once when an unsaved edit turns a signature into one
 * a save would invalidate. [SignatureEventSignRequested] asks your app to decide, in `ASK` mode or
 * to offer a certification, and [SignatureEventInspectionRequested] asks it to show a signed
 * field's facts.
 */
public typealias SignatureEvent = uniffi.epdf_plugin_signature.SignatureEvent
/**
 * A [SignatureEvent]: a field was sealed, with the finished signing.
 */
public typealias SignatureEventSigned = uniffi.epdf_plugin_signature.SignatureEvent.Signed
/**
 * A [SignatureEvent]: a mark was drawn into a field without sealing it.
 */
public typealias SignatureEventFilled = uniffi.epdf_plugin_signature.SignatureEvent.Filled
/**
 * A [SignatureEvent]: a field's visual mark was taken out.
 */
public typealias SignatureEventCleared = uniffi.epdf_plugin_signature.SignatureEvent.Cleared
/**
 * A [SignatureEvent]: the signatures were checked, with one verdict per signature and the
 * document's verdict (`null` when nothing is signed).
 */
public typealias SignatureEventValidated = uniffi.epdf_plugin_signature.SignatureEvent.Validated
/**
 * A [SignatureEvent]: what the signatures allow changed, with the protection now.
 */
public typealias SignatureEventProtectionChanged = uniffi.epdf_plugin_signature.SignatureEvent.ProtectionChanged
/**
 * A [SignatureEvent]: an unsaved edit just turned a signature into one a save would invalidate,
 * with the field and why. It fires once per such edge.
 */
public typealias SignatureEventInvalidationPredicted = uniffi.epdf_plugin_signature.SignatureEvent.InvalidationPredicted
/**
 * A [SignatureEvent]: a field became the target for the next mark, or the target was cleared
 * (`null`).
 */
public typealias SignatureEventTargetChanged = uniffi.epdf_plugin_signature.SignatureEvent.TargetChanged
/**
 * A [SignatureEvent]: in `ASK` mode, or with a certification to offer, a mark was dropped on a
 * field and your app decides. It carries the field and the mark.
 */
public typealias SignatureEventSignRequested = uniffi.epdf_plugin_signature.SignatureEvent.SignRequested
/**
 * A [SignatureEvent]: your app called [SignatureCapability.requestInspection], and shows the signed
 * field's facts.
 */
public typealias SignatureEventInspectionRequested = uniffi.epdf_plugin_signature.SignatureEvent.InspectionRequested
/**
 * The kind of key a [SignatureSigner] holds: RSA with PKCS#1 v1.5 padding (`RSA_PKCS1`), RSA with
 * PSS (`RSA_PSS`), or `ECDSA`.
 */
public typealias SignatureKeyAlgorithm = uniffi.epdf_plugin_signature.SignatureKeyAlgorithm
/**
 * A hash: SHA-256, SHA-384 or SHA-512. A signer's `digest()` names the one it signs with; a
 * timestamp authority's `hash` the one it stamps with.
 */
public typealias SignatureDigest = uniffi.epdf_plugin_signature.SignatureDigest
/**
 * What the revocation answers say about a certificate at the validation time: `GOOD`, `REVOKED`, or
 * `UNKNOWN` when no answer covers it.
 */
public typealias SignatureRevocationStatus = uniffi.epdf_plugin_signature.SignatureRevocationStatus
/**
 * The verdict on a signature's own RFC 3161 timestamp. It includes its cryptography, trust and
 * revocation, the authority's name and certificate, and the timestamp's `summary`.
 *
 * `stampedAt` is the claimed time in ISO 8601 and can be `null`. A timestamp with a `VALID`
 * summary proves the signature already existed by that time. The timestamp has its own verdict.
 * With the default validation time, a trusted timestamp can set when the signer's certificate
 * is checked, affecting the trust and revocation that go into the signature's `summary`.
 */
public typealias SignatureTimestampVerdict = uniffi.epdf_plugin_signature.SignatureTimestampVerdict
/**
 * Whether the file alone holds everything a reader needs to check a signature with no network
 * (`enabled`), judged at a time a timestamp proves, and what it still lacks (`missing`).
 */
public typealias SignatureLongTermVerdict = uniffi.epdf_plugin_signature.SignatureLongTermVerdict
/**
 * One thing the file lacks for a long-term check: the certificate it's about, by subject, and why.
 */
public typealias SignatureLongTermGap = uniffi.epdf_plugin_signature.SignatureLongTermGap
/**
 * Why a certificate stops a long-term check: no timestamp proves the time, the chain isn't trusted,
 * the file holds no revocation answer for it, or the answer says it was revoked.
 */
public typealias SignatureLongTermGapReason = uniffi.epdf_plugin_signature.SignatureLongTermGapReason
/**
 * What [SignatureCapability.addValidationInfo] stored: how many certificates, OCSP responses and
 * CRLs, and the field of the document timestamp that followed, if one did.
 */
public typealias SignatureValidationInfoAdded = uniffi.epdf_plugin_signature.SignatureValidationInfoAdded
/**
 * How many certificates, OCSP responses and CRLs were stored in the file.
 */
public typealias SignatureValidationInfoCounts = uniffi.epdf_plugin_signature.SignatureValidationInfoCounts
/**
 * An error a result carries rather than throws, with the name, kernel code and message a thrown
 * [PdfException] would have.
 */
public typealias SignatureFailure = uniffi.epdf_plugin_signature.SignatureFailure
/**
 * A call's own timestamp authority, over the settings' one:
 * [SignatureCallAuthorityWithout] for none, [SignatureCallAuthorityHttp] for
 * another.
 */
public typealias SignatureCallAuthority = uniffi.epdf_plugin_signature.SignatureCallAuthority
/**
 * A [SignatureCallAuthority]: no timestamp for this call, whatever the settings say.
 */
public typealias SignatureCallAuthorityWithout = uniffi.epdf_plugin_signature.SignatureCallAuthority.Without
/**
 * A [SignatureCallAuthority]: this call's own authority, in place of the settings' one.
 */
public typealias SignatureCallAuthorityHttp = uniffi.epdf_plugin_signature.SignatureCallAuthority.Http
/**
 * A timestamp authority reached over the viewer's transport ([PdfViewer.setSignatureTransport]).
 * `maxCmsBytes` is the most bytes its token takes, 1 to 4 MiB, and the room a signing reserves for
 * it; `null` allows 10240.
 */
public typealias SignatureTimestampAuthority = uniffi.epdf_plugin_signature.SignatureTimestampAuthority
/** The app's revocation route, reached over the viewer's transport. */
public typealias SignatureRevocationRoute = uniffi.epdf_plugin_signature.SignatureRevocationRoute
/**
 * One HTTP POST a [SignatureTransport] sends. It contains the URL, the `content-type`
 * (`application/timestamp-query` or `application/json`), additional headers, the body and two
 * limits the transport enforces.
 *
 * Give up after `timeoutMs` milliseconds and answer that it timed out. Stop reading a 2xx reply
 * past `maxReplyBytes` and answer that it was too large; a longer body with another status counts
 * as that status with no body.
 */
public typealias SignatureTransportRequest = uniffi.epdf_plugin_signature.SignatureTransportRequest
/**
 * One request header, such as an API key or a session token. [HttpSignatureTransport] applies
 * `content-type` first, then applies the request's headers in the order given. A later header of
 * the same name replaces the earlier value.
 */
public typealias SignatureTransportHeader = uniffi.epdf_plugin_signature.SignatureTransportHeader

/**
 * Seals a signature: its certificate chain, its key's algorithm and digest,
 * and `sign(message, completion)`, which answers through
 * [SignatureSignCompletion] from any thread. Every member is called on the
 * viewer's kernel thread; `sign` returns at once and signs elsewhere, so a
 * prompt waiting on the user doesn't hold the viewer. `certificateChain`
 * reports a failure by throwing [ViewerExceptionKernel], and `sign` through its
 * completion. An exception that leaves `sign`, `algorithm` or `digest` stops the
 * viewer. [AndroidKeyStoreSigner] is the
 * one this package ships.
 */
public typealias SignatureSigner = uniffi.epdf_plugin_signature.SignatureSigner
/**
 * The answer to one [SignatureSigner] `sign` call: `finish(signature)` with the raw signature (PKCS
 * #1 v1.5 or PSS bytes, or ECDSA `r || s`), or a failure; the `fail(error)` extension keeps an
 * error's code.
 *
 * The first answer wins. Dropping it unanswered fails the signing with `operation-failed`, and the
 * signing leaves nothing pending either way.
 */
public typealias SignatureSignCompletion = uniffi.epdf_plugin_signature.SignatureSignCompletion

/**
 * The anchors validation trusts, DER. Called on the kernel thread.
 * [TrustAnchors] is the one this package ships. Each anchor vouches for every use; for
 * anchors with uses and names, set a [SignatureTrustPort] instead.
 */
public typealias SignatureTrust = uniffi.epdf_plugin_signature.SignatureTrust

/**
 * Where validation's anchors come from, as one value: [trustedCertificates], [combineTrust],
 * [foreignTrust], [TrustAnchors.port], or `SignatureTrustPort.fromTrust` over a
 * [SignatureTrust]. Set it with [PdfViewer.setTrust] or [PdfViewer.setTimestampTrust]. A port
 * holds no native resource worth closing early; the viewer keeps what it was given.
 */
public typealias SignatureTrustPort = uniffi.epdf_plugin_signature.SignatureTrustPort
/** One of your own certificates for [trustedCertificates], with what it may vouch for, for which signers, and the name a verdict shows. */
public typealias SignatureTrustedCertificate = uniffi.epdf_plugin_signature.SignatureTrustedCertificate
/** What an anchor may vouch for: `SIGNATURES`, `CERTIFICATION` or `TIMESTAMPS`. */
public typealias SignatureTrustUse = uniffi.epdf_plugin_signature.SignatureTrustUse
/** What a [SignatureTrustProvider] is asked: the certificate, the use, and the time it is judged at. */
public typealias SignatureTrustRequest = uniffi.epdf_plugin_signature.SignatureTrustRequest
/** Whether a [SignatureTrustRequest]'s time is now, a timestamp's, or a time the caller asked for. */
public typealias SignatureValidationTimeKind = uniffi.epdf_plugin_signature.SignatureValidationTimeKind
/** A [SignatureTrustProvider]'s answer: the anchors, and what it couldn't say. */
public typealias SignatureTrustAnswer = uniffi.epdf_plugin_signature.SignatureTrustAnswer
/** One anchor a [SignatureTrustProvider] names: its certificate, uses, source, and the limits on what it vouches for. */
public typealias SignatureTrustAnchor = uniffi.epdf_plugin_signature.SignatureTrustAnchor
/** A time an anchor vouched, for a [SignatureTrustAnchor]. */
public typealias SignatureTrustPeriod = uniffi.epdf_plugin_signature.SignatureTrustPeriod
/** Whether an anchor's policies apply to the signer's certificate or to the whole path. */
public typealias SignaturePoliciesOn = uniffi.epdf_plugin_signature.SignaturePoliciesOn
/**
 * Where an anchor comes from, as a verdict's `trustedThrough` names it. Every kind has a `name`
 * that can be shown without knowing the kind; a kind this version doesn't know reads as
 * [SignatureTrustSourceOther].
 */
public typealias SignatureTrustSource = uniffi.epdf_plugin_signature.SignatureTrustSource
/** A [SignatureTrustSource]: the app's own anchors, such as [trustedCertificates] and [TrustAnchors]. */
public typealias SignatureTrustSourceApp = uniffi.epdf_plugin_signature.SignatureTrustSource.App
/** A [SignatureTrustSource]: an EU member state's trusted list. */
public typealias SignatureTrustSourceEuTrustedList = uniffi.epdf_plugin_signature.SignatureTrustSource.EuTrustedList
/** A [SignatureTrustSource]: the Adobe Approved Trust List. */
public typealias SignatureTrustSourceAdobeApproved = uniffi.epdf_plugin_signature.SignatureTrustSource.AdobeApproved
/** A [SignatureTrustSource]: the EU trusted lists as Adobe publishes them. */
public typealias SignatureTrustSourceAdobeEu = uniffi.epdf_plugin_signature.SignatureTrustSource.AdobeEu
/** A [SignatureTrustSource]: another trust list. */
public typealias SignatureTrustSourceTrustList = uniffi.epdf_plugin_signature.SignatureTrustSource.TrustList
/** A [SignatureTrustSource]: any other source, or a kind this version doesn't know. */
public typealias SignatureTrustSourceOther = uniffi.epdf_plugin_signature.SignatureTrustSource.Other
/** A source that couldn't answer for a verdict, and why. */
public typealias SignatureTrustSourceGap = uniffi.epdf_plugin_signature.SignatureTrustSourceGap
/** Why a source couldn't answer. A reason this version doesn't know reads as `OTHER`. */
public typealias SignatureTrustGapReason = uniffi.epdf_plugin_signature.SignatureTrustGapReason
/** Why a certificate isn't trusted, as a value to branch on. A value this version doesn't know reads as `OTHER`. */
public typealias SignatureTrustProblem = uniffi.epdf_plugin_signature.SignatureTrustProblem
/**
 * What EU law makes of a signature, from the EU's trusted lists. Native verdicts carry none:
 * the native viewer doesn't run the EU qualification procedure, so a verdict's `qualification`
 * is `null`.
 */
public typealias SignatureQualification = uniffi.epdf_plugin_signature.SignatureQualification
/** What EU law makes of a timestamp. Native verdicts carry none, as [SignatureQualification]. */
public typealias SignatureTimestampQualification = uniffi.epdf_plugin_signature.SignatureTimestampQualification
/** What the lists make of the certificate that signed. */
public typealias SignatureCertificateQualification = uniffi.epdf_plugin_signature.SignatureCertificateQualification
/** What the lists said about a certificate at one time. */
public typealias SignatureQualifiedFor = uniffi.epdf_plugin_signature.SignatureQualifiedFor
/** An authority's answer at one time. */
public typealias SignatureAuthorityAt = uniffi.epdf_plugin_signature.SignatureAuthorityAt
/** Each answer of the qualification procedure. */
public typealias SignatureQualifiedStatus = uniffi.epdf_plugin_signature.SignatureQualifiedStatus
/** What a signature is, or would be, under EU law. */
public typealias SignatureQualifiedKind = uniffi.epdf_plugin_signature.SignatureQualifiedKind
/** Why a signature or timestamp isn't qualified. A value this version doesn't know reads as `OTHER`. */
public typealias SignatureQualificationProblem = uniffi.epdf_plugin_signature.SignatureQualificationProblem
/** What doesn't fit and changes no answer. A value this version doesn't know reads as `OTHER`. */
public typealias SignatureQualificationWarning = uniffi.epdf_plugin_signature.SignatureQualificationWarning
/**
 * The verdict of the whole document: the summary to show, the signature that decided it, how
 * far the signatures cover the file, and its certification.
 */
public typealias SignatureDocumentVerdict = uniffi.epdf_plugin_signature.SignatureDocumentVerdict
/** How far the signatures cover the file: the last signature, and whether it covers every byte. */
public typealias SignatureDocumentCoverage = uniffi.epdf_plugin_signature.SignatureDocumentCoverage

/**
 * The viewer's HTTP stack for timestamps and revocation answers. `post` is
 * called on the kernel thread, returns at once and answers through its
 * [SignatureTransportCompletion] from any thread. [HttpSignatureTransport] is
 * the one this package ships.
 */
public typealias SignatureTransport = uniffi.epdf_plugin_signature.SignatureTransport
/**
 * The answer to one [SignatureTransport] `post`: `replied(status, body)`, `timedOut()`,
 * `tooLarge()` or `failed(message)`. The first answer wins, and dropping it unanswered counts as a
 * failure.
 */
public typealias SignatureTransportCompletion = uniffi.epdf_plugin_signature.SignatureTransportCompletion

/**
 * What a [SignatureSigner]'s `certificateChain` or a [SignatureTrust]
 * throws: [ViewerExceptionKernel] with a kernel code.
 */
public typealias ViewerException = uniffi.epdf_ffi.ViewerException
/**
 * A [ViewerException] from a failed call: the error's name, its code when it has one (such as
 * `operation-failed`), and a detail for people. The other case, `Closed`, means the kernel thread is
 * gone.
 */
public typealias ViewerExceptionKernel = uniffi.epdf_ffi.ViewerException.Kernel

/**
 * Fails the signing with [error], keeping its code (see [HostFailure]): a
 * cancelled prompt's `operation-cancelled` is what
 * [SignatureCapability.sign] throws.
 */
public fun SignatureSignCompletion.fail(error: Throwable) {
    failWith(HostFailure(error))
}

/**
 * A document's signature fields: reading, validating, signing and filling
 * them. Get one with [PdfViewer.signatures]; the viewer needs
 * `ViewerConfig(interaction = true, form = FormConfig(), signature = SignatureConfig())`.
 * Signing uses the signer from [PdfViewer.setSigner] unless a call names one.
 * It keeps the viewer alive. Operations that need the document fail with
 * `instance-closed` after it closes. [observeEvents] completes.
 *
 * [place] with a [SignaturePlaceTargetFree] target needs the stamp plugin for
 * a [SignatureMarkAsset] mark and the annotation plugin for a
 * [SignatureMarkSource] mark; without it the call throws `unsupported`.
 *
 * A [sign], [prepareSignature], [completeSignature], [cancelPending],
 * [fill], [place] or [addValidationInfo] cancelled before it writes to the
 * document writes nothing, and a [completeSignature] or [cancelPending] then
 * leaves the signing [pending]. Once the write has started it lands, which
 * for a [clearField] is as soon as it starts, and the caller sees its
 * cancellation rather than the result (see the
 * [Cancellation guide](https://mfb-technologies-inc.github.io/embed-pdf-viewer/android/guides/concepts.html#cancellation)). Read [pending] and [signatures] again after a cancelled one.
 * @sample com.embedpdf.samples.signAField
 */
public class SignatureCapability internal constructor(
    private val handle: SignatureHandle,
    internal val viewer: PdfViewer,
) {
    /** Current settings shared by every document using this plugin registration. */
    public suspend fun settings(): SignatureSettings = viewer.call { handle.settings() }

    /** Merges the supplied fields. Clear flags remove nullable values; omission preserves them. */
    public suspend fun updateSettings(patch: SignatureSettingsPatch) {
        viewer.call { handle.updateSettings(patch) }
    }

    /** Restores the values supplied at registration, preserving registered host resources. */
    public suspend fun resetSettings() {
        viewer.call { handle.resetSettings() }
    }

    /**
     * Whether the session has `doc.download`, which [readRevision] needs to hand out the signed
     * bytes.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun canReadRevision(): Boolean = viewer.call { handle.canReadRevision() }

    /** The last snapshot read, `null` before the first. */
    public suspend fun snapshot(): SignatureSnapshot? = viewer.call { handle.snapshot() }

    /**
     * Whether the signatures are read: idle, loading, ready, forbidden (the session may not read
     * them), or in error after a read failed.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun status(): ResourceStatus = viewer.call { handle.status() }

    /** The signed fields. */
    public suspend fun signatures(): List<SignatureInfo> = viewer.call { handle.signatures() }

    /** The signature fields nobody has signed. */
    public suspend fun unsignedFields(): List<SignatureInfo> = viewer.call { handle.unsignedFields() }

    /**
     * One signature field, signed or not, from the last snapshot read.
     *
     * @param field the signature field.
     * @return the field's facts, or `null` for a field that isn't a signature field of this
     *   document, or before the first read.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun signature(field: FormFieldRef): SignatureInfo? = viewer.call { handle.signature(field) }

    /** The last verdicts, `null` before the first validation. */
    public suspend fun verdicts(): List<SignatureVerdict>? = viewer.call { handle.verdicts() }

    /**
     * The verdict of the whole document from the last validation: what to show for the file,
     * the signature that decided it, and how far the signatures cover it. `null` before the
     * first validation and for a document with nothing signed. [SignatureEventValidated]
     * carries the same value as each check ends.
     */
    public suspend fun documentVerdict(): SignatureDocumentVerdict? = viewer.call { handle.documentVerdict() }

    /**
     * Whether a document or trust change still needs current verdicts: the ones held may be out
     * of date. True at once after [PdfViewer.setTrust], until the check that follows publishes a
     * [SignatureEventValidated]. Read it again when the viewer's state changes.
     */
    public suspend fun hasPendingVerdicts(): Boolean = viewer.call { handle.hasPendingVerdicts() }

    /** Whether a check failed before any verdicts for the current document and trust could be published. */
    public suspend fun hasValidationFailed(): Boolean = viewer.call { handle.hasValidationFailed() }

    /**
     * One signature's last verdict. It doesn't validate: call [validate] for a fresh one.
     *
     * @param field the signed field.
     * @return the verdict, or `null` before the first validation and for a field the last
     *   validation didn't judge.
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun verdict(field: FormFieldRef): SignatureVerdict? = viewer.call { handle.verdict(field) }

    /**
     * What the document's signatures allow from here on, from the last snapshot read, or `null`
     * before the first read.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun protection(): DocumentProtection? = viewer.call { handle.protection() }

    /** A parked two-phase signing: the document is read-only until it completes or is aborted. */
    public suspend fun pending(): SignaturePending? = viewer.call { handle.pending() }

    /** A sign or fill is in flight. */
    public suspend fun isBusy(): Boolean = viewer.call { handle.isBusy() }

    /**
     * What placing a mark on a field does. The settings can specify a mode.
     * By default the viewer uses [uniffi.epdf_plugin_signature.SignatureMode.SIGN],
     * even with an empty signer slot. In that mode, signing without a signer
     * fails with `invalid-input`.
     */
    public suspend fun mode(): SignatureMode = viewer.call { handle.mode() }

    /** The field the next picked mark goes to. */
    public suspend fun target(): FormFieldRef? = viewer.call { handle.target() }

    /**
     * Whether you may sign [field] with `doc.sign` or `fields:sign` for its group.
     * Returns `false` for a missing field or one locked by a signature.
     */
    public suspend fun canSign(field: FormFieldRef): Boolean = viewer.call { handle.canSign(field) }

    /**
     * Whether you may fill [field] with a visible mark. This uses the same
     * signing permission and field-lock checks as [canSign].
     */
    public suspend fun canFill(field: FormFieldRef): Boolean = viewer.call { handle.canFill(field) }

    /** The config allows certifying and `doc.sign.certify` is granted. */
    public suspend fun canCertify(): Boolean = viewer.call { handle.canCertify() }

    /** Re-reads the snapshot. `null` when the engine has no signatures. Cancelling the calling coroutine cancels the read. */
    public suspend fun refresh(): SignatureSnapshot? = viewer.callCancellable { token -> handle.refresh(token) }

    /**
     * Judges every signature. Without trust anchors a good one tops out at
     * [uniffi.epdf_plugin_signature.SignatureSummary.VALID_UNTRUSTED]. Cancelling the calling coroutine
     * cancels the validation.
     */
    public suspend fun validate(request: SignatureValidateRequest = SignatureValidateRequest()): List<SignatureVerdict> =
        viewer.callCancellable { token -> handle.validate(request, token) }

    /** Judges one signature. Cancelling the calling coroutine cancels the validation. */
    public suspend fun validate(field: FormFieldRef, request: SignatureValidateRequest = SignatureValidateRequest()): SignatureVerdict =
        viewer.callCancellable { token -> handle.validateField(field, request, token) }

    /**
     * What changed after signature [since] (its index), up to the saved bytes
     * or the working copy. An index below zero throws `invalid-input`.
     */
    public suspend fun analyzeChanges(
        since: Int,
        until: SignatureModificationsBasis = SignatureModificationsBasis.WORKING_COPY,
    ): SignatureChangeAnalysis {
        val wire = since.toWireUInt("signature index")
        return viewer.callCancellable { token -> handle.analyzeChanges(wire, until, token) }
    }

    /** The revision the signature on [field] seals: a complete PDF of its own. */
    public suspend fun readRevision(field: FormFieldRef): ByteArray = viewer.callCancellable { token -> handle.readRevision(field, token) }

    /** Names the field the next picked mark goes to; `null` clears. */
    public suspend fun setTarget(field: FormFieldRef?) {
        viewer.call { handle.setTarget(field) }
    }

    /**
     * Scrolls the stage smoothly to the box of [field], a third down the view.
     *
     * Does nothing without the stage plugin, for a field that shows nowhere, and for a field the
     * document doesn't have.
     *
     * @throws PdfException with [PdfException.Code.INSTANCE_CLOSED] after the document closes or
     *   the viewer is destroyed.
     */
    public suspend fun reveal(field: FormFieldRef) {
        viewer.call { handle.reveal(field) }
    }

    /** Asks the app to show a signed field's facts ([SignatureEventInspectionRequested]). */
    public suspend fun requestInspection(field: FormFieldRef) {
        viewer.call { handle.requestInspection(field) }
    }

    /**
     * Seals `input.field` with [signer], or the viewer's. Fails with the
     * signer's own error when it fails, and leaves nothing pending.
     *
     * The text this writes before it seals is the form plugin's drafts. The
     * native form layer (`FormLayerModel` in the models module) keeps its
     * own: sign through `FormLayerModel.sign`, or call its `commitDrafts()`
     * first, or the field's value from before the editor opened is sealed.
     *
     * [claims] states facts about [signer] in the signature, such as an email address. They're the
     * signer's own words, and nothing verifies them. Claims go with the signer they are about: with
     * [claims] and no [signer] this throws `invalid-input`, and the viewer's signer states the ones
     * given to [setSigner].
     */
    public suspend fun sign(
        input: SignatureSignInput,
        signer: SignatureSigner? = null,
        claims: SignatureClaimsProvider? = null,
    ): SignatureCompletion = viewer.callCancellable { token -> handle.sign(input, signer, token, claims?.let(::GuardedClaims)) }

    /**
     * Seals your part as the last step, with one signature: picks the field
     * (the first one in document order you may sign and haven't, unless
     * `options.field` names one), writes the day of signing and what is still
     * typed, checks the form, asks [signer] (or the viewer's) for the key,
     * prepares, checks the form the engine holds, and seals. Resolves
     * [SignatureFinishResultIncomplete], with nothing signed, when something
     * is missing or invalid at either check; `missing` also holds the
     * signature field while no mark is drawn in it.
     *
     * Throws before anything is written for no field to sign, a field you
     * may not sign, another `finish` running, or a pending two-step signing.
     * With no signer it throws `invalid-input` only once the form is
     * complete, after the day of signing and the typed text are written.
     * Cancelling the caller throws its `CancellationException`. While
     * the call waits for the signer, the cancel reaches the kernel on the
     * cancelling thread. A signer that answers after the cancel seals nothing.
     *
     * "What is still typed" is the form plugin's drafts. The native form
     * layer (`FormLayerModel` in the models module) keeps its own: finish
     * through `FormLayerModel.finish`, or call its `commitDrafts()` first, or
     * the field's value from before the editor opened is sealed.
     *
     * [claims] is as for [sign].
     */
    public suspend fun finish(
        options: SignatureFinishOptions = SignatureFinishOptions(),
        signer: SignatureSigner? = null,
        claims: SignatureClaimsProvider? = null,
    ): SignatureFinishResult =
        viewer.callCancellable { token -> handle.finish(options, signer, token, claims?.let(::GuardedClaims)) }

    /** Whether [finish] has a field to sign: a signature field you may sign that isn't signed yet. */
    public suspend fun canFinish(): Boolean = viewer.call { handle.canFinish() }

    /**
     * Phase one of an external signing: the digest to sign elsewhere, with the
     * signing [pending] until [completeSignature] or [cancelPending].
     *
     * Cancelling the caller gives the signing up and leaves nothing pending. One
     * narrow window stays, as for [PdfViewer.open] with a URL: a cancel that
     * comes after the answer passed that check, but before the caller resumed,
     * leaves the signing [pending], to give up with [cancelPending].
     */
    public suspend fun prepareSignature(input: SignaturePrepareInput): SignaturePrepared =
        viewer.callCancellable(onDiscard = { prepared -> giveUp(prepared) }) { token -> handle.prepareSignature(input, token) }

    /** Gives up [prepared], whose caller was cancelled, unless another signing took its place. */
    private suspend fun giveUp(prepared: SignaturePrepared) {
        if (handle.pending()?.signingId != prepared.signingId) return
        CancelToken().use { handle.cancelPending(it) }
    }

    /**
     * Phase two: seals the parked signing with a detached CMS. Cancelled
     * before the seal, it leaves the signing parked, to complete or to give
     * up with [cancelPending].
     */
    public suspend fun completeSignature(signingId: String, cms: ByteArray): SignatureCompletion =
        viewer.callCancellable { token -> handle.completeSignature(signingId, cms, token) }

    /**
     * Gives up the parked signing, if any. Cancelled before that happens, it
     * leaves the signing parked, to complete or to give up later.
     */
    public suspend fun cancelPending() {
        viewer.callCancellable { token -> handle.cancelPending(token) }
    }

    /**
     * Draws [mark] into an unsigned field without sealing it. Cancelled
     * before the mark is written, it draws nothing. A write that has started
     * lands.
     */
    public suspend fun fill(field: FormFieldRef, mark: SignatureMark) {
        viewer.callCancellable { token -> handle.fillField(field, mark, token) }
    }

    /** Undoes a visual fill. A clear that has started lands, cancelled or not. */
    public suspend fun clearField(field: FormFieldRef) {
        viewer.callCancellable { token -> handle.clearField(field, token) }
    }

    /**
     * Into a field by [mode], or freely on a page as a stamp. Cancelled
     * before the mark is written, it places nothing. A write that has started
     * lands.
     */
    public suspend fun place(mark: SignatureMark, target: SignaturePlaceTarget): SignaturePlaceResult =
        viewer.callCancellable { token -> handle.placeMark(mark, target, token) }

    /**
     * Keeps a signed field checkable with no network: asks the `revocation`
     * setting's route whether its certificates were good at its timestamp,
     * and stores the answers in the file; `null` for every signature. With
     * `documentTimestamp` set, a document timestamp follows. All or nothing
     * for the answers. Throws `permission-denied` without `doc.sign`, and
     * `invalid-input` without the `revocation` setting or trust anchors, or
     * when `documentTimestamp` is set without a `timestampAuthority`.
     */
    public suspend fun addValidationInfo(field: FormFieldRef? = null): SignatureValidationInfoAdded =
        viewer.callCancellable { token -> handle.addValidationInfo(field, token) }

    /** Whether [addValidationInfo] can run: the `revocation` setting, trust anchors and `doc.sign`. */
    public suspend fun canAddValidationInfo(): Boolean = viewer.call { handle.canAddValidationInfo() }

    /**
     * Signed, filled, cleared, validated, protection changed, invalidating,
     * target changed, sign requested and inspection requested. Completes when
     * the document closes (at once if it already has) or the viewer is
     * destroyed. Each collection is a new subscription.
     */
    public fun observeEvents(): Flow<SignatureEvent> = viewer.registry.stream { channel ->
        handle.subscribe(
            object : SignatureEventListener {
                override fun onEvent(event: SignatureEvent) {
                    channel.trySend(event)
                }

                override fun onEnd() {
                    channel.close()
                }
            },
        )
    }
}

/**
 * The signature capability for [document]. Throws `unsupported` when the
 * viewer was built without the signature plugin, whatever the document's
 * state.
 */
public suspend fun PdfViewer.signatures(document: DocumentInfo): SignatureCapability =
    SignatureCapability(call { host.signature(document.id) }, this)

/**
 * The signer [SignatureCapability.sign] uses when a call names none, for
 * every document. Takes effect at the next signing. `null` clears it.
 * Ignored after the viewer shut down.
 *
 * [claims] states facts about this signer in every signature it makes, such as an email address.
 * They're the signer's own words, and nothing verifies them. Setting a signer without [claims] clears
 * the ones before. Claims without a signer have nobody to state them: with a `null` [signer], [claims] is
 * ignored and both are cleared.
 * @sample com.embedpdf.samples.useTheKeystore
 */
@JvmOverloads
public fun PdfViewer.setSigner(signer: SignatureSigner?, claims: SignatureClaimsProvider? = null) {
    if (isReleased) return
    host.setSignatureSigner(signer, claims?.let(::GuardedClaims))
}

/**
 * The anchors validation trusts. `null` makes every verdict top out at
 * [uniffi.epdf_plugin_signature.SignatureSummary.VALID_UNTRUSTED]. A [TrustAnchors] with `uses`
 * or `name` and at least one certificate is set as its [TrustAnchors.port], so those hold, and
 * throws as `port()` does; any other trust vouches for every use, and one with no anchors reads
 * `UNKNOWN` with `NONE_CONFIGURED`. Ignored after the viewer shut down.
 * @sample com.embedpdf.samples.validateSignatures
 */
public fun PdfViewer.setTrust(trust: SignatureTrust?) {
    if (isReleased) return
    if (trust is TrustAnchors && trust.certificates.isNotEmpty() && (trust.uses != null || trust.name != null)) {
        host.setSignatureTrustPort(trust.port())
        return
    }
    host.setSignatureTrust(trust)
}

/**
 * The anchors validation trusts, as a port: each anchor vouches only for its uses, and a verdict
 * names the source that vouched ([SignatureVerdict]'s `trustedThrough`). Replaces anchors set
 * with the other overload, whose plain path vouches for every use and with no anchors reads
 * `UNKNOWN` with `NONE_CONFIGURED`. Every held verdict goes pending at once
 * ([SignatureCapability.hasPendingVerdicts]) and is checked again. Ignored after the viewer shut
 * down.
 */
public fun PdfViewer.setTrust(port: SignatureTrustPort) {
    if (isReleased) return
    host.setSignatureTrustPort(port)
}

/**
 * The authorities that may timestamp what the viewer seals, apart from the trust that judges
 * signatures. Setting it checks nothing again: it applies from the next signing. `null` hands
 * the authorities back to the trust ([setTrust]). Ignored after the viewer shut down.
 */
public fun PdfViewer.setTimestampTrust(port: SignatureTrustPort?) {
    if (isReleased) return
    host.setSignatureTimestampTrust(port)
}

/**
 * The HTTP stack the signature plugin's timestamp authority and revocation
 * route post through, for every document. Read per request; with `null`
 * every request fails with no reply. Usually [HttpSignatureTransport].
 * Ignored after the viewer shut down.
 */
public fun PdfViewer.setSignatureTransport(transport: SignatureTransport?) {
    if (isReleased) return
    host.setSignatureTransport(transport)
}
