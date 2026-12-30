# CU-V: what the vectors say the Rust is missing

Measured on `research/catchup-2026-12-29` at `27b990f50d`, in the arm64 container
`embed-pdf-catchup1229`. The harness is in `27bb7ba43f`, the regenerated vectors in `27b990f50d`. The
review's fixes are the commits after `9646057ca4`, and the replay was run again after them.

37 plugin and kernel vector files are red, and two engine tests. Every red case has an owner below,
and one of them needed a step the plan didn't have (CU-E2). No Rust product code changed.

A task is done when its cases here are green and its unvectorable tests exist in Rust. "Changed" marks
a test upstream edited; the Rust may already hold it, so check before writing it again. Vector paths
are under `tooling/plugin-conformance/` unless they say otherwise.

To replay: `pnpm run replay:check` in `tooling/plugin-conformance` for all files, or
`cargo test -p <crate> --test conformance` for one crate. A case of its own fails by name, with the
first path that differs.

## CU-E1: sync authors and `API_VERSION`

No vector carries what a sync drops or who it blames, and `packages/engine/core/fixtures/sync/*.json` didn't change upstream, so this task starts from Rust tests. Its one red vector is `tooling/engine-conformance/vectors/changes/kinds.json`, whose `apiVersion` is now 3.11: `every_change_kind_has_the_version_it_arrived_in` fails at `crates/epdf-engine/tests/change_ops.rs:463`.

### Upstream tests no vector carries

`packages/engine/core/test/sync/plan.test.ts`:

- `plan.test.ts:519` applies a moderator's %s in every order, though someone else sends its revision
- `plan.test.ts:536` keeps the first of two allowed changes with one revision, also when they waited
- `plan.test.ts:549` counts a waiting change once when its author sends it again with %s (3 rows: its permissions in another order, one more permission, a new display name)
- `plan.test.ts:561` checks a waiting change with the rights it came with, and a later one with its own

`packages/engine/core/test/sync/waiting.test.ts`:

- `waiting.test.ts:61` changed: refuses hidden replacements together and still shows the child of a refused move
- `waiting.test.ts:88` changed: refuses all candidate revisions together without replaying the batch (reverse %s)
- `waiting.test.ts:111` changed: settles a writer's repeated edits at capacity in two passes (%s)
- `waiting.test.ts:138` changed: preserves invalid, denied and stale outcomes for a refused key (reverse %s)
- `waiting.test.ts:169` changed: rechecks held ownership only when the owner survives the refusal
- `waiting.test.ts:189` changed: settles seven dependent refusals and commits nothing when an eighth needs another pass
- `waiting.test.ts:212` changed: does not substitute a smaller revision from the same transfer
- `waiting.test.ts:228` changed: leaves room for an independent wait when the latest revision cannot fit
- `waiting.test.ts:273` changed: lets two writers fill their own allowance and a third reply early, hide and return
- `waiting.test.ts:295` changed: uses the editor across sessions, prefixes and forged labels, preserving the original owner
- `waiting.test.ts:307` changed: charges only final waits in input order and releases space in the same call
- `waiting.test.ts:330` changed: restores a refused parent revision before deciding whether its child needs to wait
- `waiting.test.ts:341` changed: keeps updates to an existing child when the parent move is refused
- `waiting.test.ts:351` changed: keeps hidden replies across deletion and trusted replay, including when a parent arrives last
- `waiting.test.ts:372` changed: stops at another writer, follows same-writer cycles and clears the chain when it resolves
- `waiting.test.ts:388` changed: lets a popup displace an existing one and follows either link of a waiting popup
- `waiting.test.ts:437` changed: holds a candidate once, checks it against its real owner and moves its charge once
- `waiting.test.ts:453` changed: bounds retained author grants and releases a refused candidate without charging its owner
- `waiting.test.ts:469` changed: allows equal costs and reductions while a trusted load is above the limit
- `waiting.test.ts:485` changed: uses the stamped UTF-8 size and includes each distinct file once per writer
- `waiting.test.ts:509` changed: releases the last hash and allows a different file while another writer keeps the first

`packages/engine/main/test/sync-author.test.ts`:

- `sync-author.test.ts:351` changed: a later edit arriving before the create uses the captured identity and scope when released
- `sync-author.test.ts:382` a moderator's delete waits beside someone else's change with the same revision
- `sync-author.test.ts:616` changed: one batch can reject a forged edit and commit an authorized create

`packages/engine/main/test/sync-capacity.test.ts`:

- `sync-capacity.test.ts:107` attributes a refused %s to its sender in either delivery order
- `sync-capacity.test.ts:136` a trusted snapshot can resolve checks for two different senders
- `sync-capacity.test.ts:159` an invalid link identifies the checked sender and has no author on trusted input
- `sync-capacity.test.ts:174` a full allowance and a deferred refusal in the same result keep their own authors
- `sync-capacity.test.ts:215` changed: a complex checked transfer fails atomically and can be delivered in smaller batches
- `sync-capacity.test.ts:310` changed: two full writers, different drops and authenticated replay converge through delete and undo

`packages/engine/main/test/sync-acceptance.test.ts`:

- `sync-acceptance.test.ts:246` changed: each writer can retain a file even when another writer has filled their byte limit

`packages/engine/main/test/sync-record-store.test.ts`:

- `sync-record-store.test.ts:122` changed: a checked record without room to wait is reported only as a drop of the submitted input

`packages/engine/main/test/sync-opt-in.test.ts`:

- `sync-opt-in.test.ts:383` changed: is answered with the queue's own promise: the sync adds no turn to it
- `sync-opt-in.test.ts:394` changed: the sync hears an answer before the caller that asked for it
- `sync-opt-in.test.ts:410` changed: a refused call is refused once: the sync leaves no rejection of its own

## CU-E2: signing with no field (#1289)

`a_signature_with_no_field_gets_one_of_its_own` in `crates/epdf-engine/tests/signature_ltv.rs` replays `tooling/engine-conformance/vectors/signature/signing-field.json`. 14 of its 16 cases are red. The two green ones are `a-group-signer-may-not-add-a-field-to-sign` and `a-certification-that-allows-no-changes-refuses-both-kinds`.

One step is new, and the plan doesn't have it. `ChangeAuthority::require` (`crates/epdf-engine/src/features/changes/applier.rs:57`) answers `Forbidden` for a capability that a certification took away. Upstream's `authorizeCapability` (`packages/engine/core/src/auth/scope/authority.ts`) looks at the protection first and answers `ProtectedDocument`. The Rust has done this since before the catch-up; `a-certification-that-allows-signing-takes-a-seal` is the first vector to see it, at step 0. Calling `require_unprotected` first should fix it. The cost is reach: every change kind that uses `require` gets the new answer, so run all of `change_ops` and the binding tests that name `Forbidden`.

### Red cases

`vectors/signature/signing-field.json`: `a-signature-needs-no-field-the-engine-makes-one`, `the-field-made-takes-a-name-nothing-in-the-form-has`, `a-certification-that-allows-signing-takes-a-seal`, `a-document-is-certified-with-no-field-p2`, `a-document-is-certified-with-no-field-p3`, `the-field-made-is-one-object-with-its-widget`, `a-field-an-earlier-signature-locked-is-refused-all`, `a-field-an-earlier-signature-locked-is-refused-exclude`, `a-field-an-earlier-signature-locked-is-refused-include`, `a-signing-with-no-field-carries-no-appearance`, `an-empty-group-of-fields-holds-its-name-signature`, `an-empty-group-of-fields-holds-its-name-timestamp`, `the-thousandth-name-is-taken`, `the-engine-stops-looking-for-a-name-after-a-thousand`.

### Upstream tests no vector carries

`packages/engine/core/src/conformance/runSignatureConformance.ts`:

- `runSignatureConformance.ts:1377` changed: digest: a signed revision's /ID gets a new second half; an encrypted file keeps its first

`packages/core/signature/test/collect.test.ts`:

- `collect.test.ts:497` with no field a key of your own signs, and cannot timestamp

## CU-E3: cancelled opens and signings

No vector: these tests abort at each moment of a call, and a vector has no clock for that. All of them are Rust tests to write.

### Upstream tests no vector carries

`packages/engine/main/test/opening.test.ts`:

- `opening.test.ts:313` an open aborted around the worker’s answer is aborted, or hands its document over
- `opening.test.ts:341` an open refused once the file is read leaves its id free

`packages/engine/main/test/signing-aborted.test.ts`:

- `signing-aborted.test.ts:16` a prepare aborted at any moment is aborted whole, or hands its signing over

`packages/engine/main/test/signing-events.test.ts`:

- `signing-events.test.ts:16` a signing is announced in its turn, behind %i reads
- `signing-events.test.ts:56` a document closed after prepare has no more signing events to deliver

`packages/engine/main/test/worker-queue.test.ts`:

- `worker-queue.test.ts:176` cancels the signing of an aborted prepare, before a write asked after it
- `worker-queue.test.ts:199` an abort right after the answer changes nothing: the caller has the document
- `worker-queue.test.ts:209` nor does one while a promise of the document is on its way
- `worker-queue.test.ts:222` closes a document whose answer could not be taken, before an open asked after it

`packages/plugin/signature/test/signature.test.ts`:

- `signature.test.ts:916` a cancelled two-phase signing leaves the document editable

## CU-S1: claimed attributes (#1285)

The claims functions answer `not ported (CU-S1)`. In the `-parse`, `-document`, `-qualification`, `-revocation`, `-long-term` and `plugins/signature` files the only difference is two members missing from a parsed CMS: `claimedAttributes: []` and `claimedAttributesProblem: null`. Adding those turns most of this section green, so read `signature-claims` and `signature-stating` for the actual work.

### Red cases

`vectors/core/signature-claims.json.zst`, 193 of 193: `email-address`, `email-address-longest`, `email-address-refused-empty`, `email-address-refused-beyond-ascii`, `email-address-refused-with-a-zero`, `email-address-refused-too-long`, `text`, `text-refused-empty`, `bytes`, `bytes-refused-empty`, `oid-refused-0-text`, `oid-refused-0-bytes`, `oid-refused-0-claims`, `oid-refused-1-text`, `oid-refused-1-bytes`, `oid-refused-1-claims`, `oid-refused-2-text`, `oid-refused-2-bytes`, `oid-refused-2-claims`, `oid-refused-3-text`, `oid-refused-3-bytes`, `oid-refused-3-claims`, `oid-refused-4-text`, `oid-refused-4-bytes`, `oid-refused-4-claims`, `oid-refused-5-text`, `oid-refused-5-bytes`, `oid-refused-5-claims`, `oid-refused-6-text`, `oid-refused-6-bytes`, `oid-refused-6-claims`, `oid-refused-7-text`, `oid-refused-7-bytes`, `oid-refused-7-claims`, `oid-refused-8-text`, `oid-refused-8-bytes`, `oid-refused-8-claims`, `oid-refused-9-text`, `oid-refused-9-bytes`, `oid-refused-9-claims`, `oid-refused-10-text`, `oid-refused-10-bytes`, `oid-refused-10-claims`, `oid-refused-11-text`, `oid-refused-11-bytes`, `oid-refused-11-claims`, `oid-refused-12-text`, `oid-refused-12-bytes`, `oid-refused-12-claims`, `oid-0.0`, `oid-0.39`, `oid-1.39.5`, `oid-2.5.4.20`, `oid-2.999.1`, `oid-2.47`, `oid-2.48`, `oid-2.25.329800735698586629295641978511506172918`, `oid-1.3.6.1.4.1.32473.1`, `oid-longest-0`, `oid-too-long-0`, `oid-longest-1`, `oid-too-long-1`, `oid-of-a-million-digits`, `claims-email`, `claims-email-and-fingerprint`, `claims-keep-their-order`, `claims-none`, `claims-empty`, `claims-one-kind-twice`, `claims-a-kind-with-no-value`, `claims-refuse-no-bytes`, `claims-refuse-two-elements`, `claims-refuse-a-length-past-the-end`, `claims-refuse-a-length-in-the-long-form`, `claims-refuse-an-indefinite-length`, `claims-refuse-a-boolean-of-01`, `claims-refuse-an-integer-with-a-spare-byte`, `claims-refuse-a-set-out-of-order`, `claims-refuse-a-text-built-of-parts`, `claims-refuse-a-text-that-is-not-utf-8`, `claims-refuse-such-a-text-inside-a-sequence`, `claims-refuse-an-object-identifier-of-no-bytes`, `claims-refuse-a-time-that-is-not-one`, `claims-refuse-a-type-nobody-checks`, `text-of-a-printable-text`, `bytes-of-a-printable-text`, `text-of-a-bmp-text`, `bytes-of-a-bmp-text`, `text-of-a-bmp-text-with-an-emoji`, `bytes-of-a-bmp-text-with-an-emoji`, `text-of-a-utf-8-text-that-is-not-utf-8`, `bytes-of-a-utf-8-text-that-is-not-utf-8`, `text-of-an-ia5-text-beyond-ascii`, `bytes-of-an-ia5-text-beyond-ascii`, `text-of-two-texts`, `bytes-of-two-texts`, `text-of-no-value`, `bytes-of-no-value`, `text-of-a-value-cut-short`, `bytes-of-a-value-cut-short`, `text-of-a-date`, `bytes-of-a-date`, `text-of-bytes`, `bytes-of-bytes`, `read-no-attribute`, `read-one`, `read-certified-only`, `read-attribute-twice`, `read-value-twice`, `read-kind-twice`, `read-attribute-with-no-value`, `read-unreadable-a-value-that-is-no-sequence`, `read-unreadable-two-lists`, `read-unreadable-a-list-that-is-no-sequence`, `read-unreadable-a-claim-that-is-no-sequence`, `read-unreadable-a-claim-with-no-value`, `read-unreadable-a-claim-with-a-third-member`, `read-unreadable-a-claim-with-no-kind`, `read-unreadable-an-object-identifier-cut-short`, `read-unreadable-an-object-identifier-with-a-spare-byte`, `read-unreadable-an-object-identifier-larger-than-any-real-one`, `der-takes-a-sequence-of-everything`, `der-takes-a-bit-string-of-no-bits`, `der-takes-a-bit-string-with-4-unused-bits`, `der-takes-an-octet-string-of-any-bytes`, `der-takes-a-null`, `der-takes-an-object-identifier`, `der-takes-an-enumerated-value`, `der-takes-a-utf-8-text`, `der-takes-a-relative-object-identifier`, `der-takes-a-bmp-text`, `der-takes-a-value-under-a-tag-of-its-own`, `der-takes-a-numeric-text`, `der-takes-a-printable-text`, `der-takes-a-visible-text`, `der-takes-an-ia5-text-with-a-tab`, `der-takes-utc-time-261222235959Z`, `der-takes-utc-time-240229000000Z`, `der-takes-utc-time-500101000000Z`, `der-takes-generalized-time-20261222235959Z`, `der-takes-generalized-time-19000228000000Z`, `der-takes-generalized-time-20261222235959.5Z`, `der-refuses-an-octet-string-made-of-parts`, `der-refuses-an-indefinite-length`, `der-refuses-a-short-length-in-the-long-form`, `der-refuses-a-boolean-of-01`, `der-refuses-an-integer-with-a-spare-byte`, `der-refuses-a-set-out-of-order`, `der-refuses-bytes-after-the-value`, `der-refuses-a-length-past-the-end`, `der-refuses-a-bit-string-of-no-bytes`, `der-refuses-a-bit-string-with-8-unused-bits`, `der-refuses-a-bit-string-with-unused-bits-of-nothing`, `der-refuses-a-bit-string-with-an-unused-bit-that-is-set`, `der-refuses-a-null-with-content`, `der-refuses-an-integer-of-no-bytes`, `der-refuses-an-object-identifier-of-no-bytes`, `der-refuses-an-object-identifier-that-stops-early`, `der-refuses-an-object-identifier-with-a-spare-byte`, `der-refuses-a-relative-object-identifier-of-no-bytes`, `der-refuses-an-enumerated-value-of-no-bytes`, `der-refuses-an-enumerated-value-with-a-spare-byte`, `der-refuses-a-text-that-is-not-utf-8`, `der-refuses-half-of-a-surrogate-pair-in-utf-8`, `der-refuses-an-ia5-text-beyond-ascii`, `der-refuses-a-bmp-text-of-an-odd-number-of-bytes`, `der-refuses-half-of-a-surrogate-pair-in-a-bmp-text`, `der-refuses-a-bmp-text-with-an-emoji`, `der-refuses-the-end-of-contents`, `der-refuses-a-real`, `der-refuses-a-teletex-text`, `der-refuses-an-external-value-built-of-members`, `der-refuses-a-tag-with-a-spare-byte`, `der-refuses-a-numeric-text-with-a-letter`, `der-refuses-a-printable-text-with-an-at-sign`, `der-refuses-a-visible-text-with-a-tab`, `der-refuses-utc-time-empty`, `der-refuses-utc-time-A`, `der-refuses-utc-time-2612222359Z`, `der-refuses-utc-time-261222235959`, `der-refuses-utc-time-261222235959+0100`, `der-refuses-utc-time-261322000000Z`, `der-refuses-utc-time-260230000000Z`, `der-refuses-utc-time-261222240000Z`, `der-refuses-utc-time-261222236000Z`, `der-refuses-utc-time-261222235960Z`, `der-refuses-generalized-time-19000229000000Z`, `der-refuses-generalized-time-20261222235959.50Z`, `der-refuses-generalized-time-20261222235959.Z`, `der-refuses-generalized-time-261222235959Z`, `parse-claims`, `parse-no-claims`, `parse-claims-among-the-unsigned`.

`vectors/core/signature-stating.json.zst`, 10 of 11: `build-claims-email`, `build-claims-facts`, `build-claims-in-their-place`, `build-claims-empty`, `build-claims-pkcs7`, `build-claims-refused`, `sign-claims`, `sign-claims-refused-before-prepare`, `sign-claims-rfc3161`, `room-claims`.

`vectors/core/signature-parse.json.zst`, 165 of 215: `parse-rsaCades`, `parse-rsaPkcs7`, `parse-rsaPkcs7NoTime`, `parse-rsaSha384`, `parse-rsaSha512`, `parse-rsa8192`, `parse-pss8192`, `parse-psssha256`, `parse-psssha384`, `parse-psssha512`, `parse-ecP256`, `parse-ecP384`, `parse-ecP521`, `parse-ecP256Sha512`, `parse-selfSigned`, `parse-leafOnly`, `parse-leafNoAki`, `parse-leafExpired`, `parse-withRoot`, `parse-interFirst`, `parse-underNoBasic`, `parse-underNoCertSign`, `parse-underUnknown`, `parse-underNotCa`, `parse-interExpired`, `parse-pssCert`, `parse-unknownCurve`, `parse-ecNoParams`, `parse-dsaKey`, `parse-underNoBasicLeaf`, `parse-underNoCertSignLeaf`, `parse-underUnknownLeaf`, `parse-underNotCaLeaf`, `parse-wrongIssuerNameLeaf`, `parse-pssCertLeaf`, `parse-noAkiLeaf`, `parse-expiredLeaf`, `parse-ecP256Leaf`, `parse-ecSelfSigned`, `parse-rsaCadesTampered`, `parse-ecP256Tampered`, `parse-ecP256GarbageSignature`, `parse-ecP256NotSequence`, `parse-rsaShortSignature`, `parse-essMismatch`, `parse-essExplicitSha256`, `parse-essSha1`, `parse-noContentType`, `parse-generalizedTime`, `parse-signingTimeNotTime`, `parse-sha1Digest`, `parse-skiSid`, `parse-skiSidMixed`, `parse-cadesWithTime`, `parse-withTimestamp`, `parse-unknownSignatureAlgorithm`, `parse-pdfCertified`, `parse-pdfApproval`, `parse-pdfCompat`, `parse-policy-policiesMatch`, `parse-policy-explicitNoIntersection`, `parse-policy-explicitAnyPolicy`, `parse-policy-explicitShared`, `parse-policy-mappingInhibited`, `parse-policy-mappingAnyPolicy`, `parse-policy-mappingMapped`, `parse-policy-mappingUnknownIssuer`, `parse-policy-mappingNoPolicies`, `parse-policy-inhibitAny`, `parse-policy-pendingConstraints`, `parse-policy-pendingOnly`, `parse-policy-dnsPermitted`, `parse-policy-dnsRefused`, `parse-policy-dnsExcluded`, `parse-policy-emailPermitted`, `parse-policy-emailExcluded`, `parse-policy-emailInSubject`, `parse-policy-uriPermitted`, `parse-policy-uriExcluded`, `parse-policy-ipPermitted`, `parse-policy-ipExcluded`, `parse-policy-directoryPermitted`, `parse-policy-directoryExcluded`, `parse-policy-directoryRefused`, `parse-sidIssuerStringPrep`, `parse-sidIssuerNotString`, `parse-signerAfterSameIssuer`, `parse-otherCertificateFormat`, `parse-signatureOidArc0`, `parse-signatureOidArc40`, `parse-signatureOidArc80`, `parse-signingTimeLongTag`, `parse-signingTime1999`, `parse-signingTimeFraction`, `parse-signingTimeYear0050`, `parse-lengthEightBytes`, `parse-indefiniteLength`, `parse-rsaKeyAsSha256WithRsa`, `parse-rsaKeyAsOaep`, `parse-rsaKeyAsEcdh`, `parse-rsaKeyAsAesCbc`, `parse-rsaKeyAsAesGcm`, `parse-rsaKeyAsAesCfb`, `parse-rsaKeyAsAesKw`, `parse-rsaKeyAsHmac`, `parse-rsaKeyAsDh`, `parse-rsaKeyAsSha1`, `parse-rsaKeyAsPbkdf2`, `parse-ecKeyAsEcdsaSha512`, `parse-ecdsaSAsOctets`, `parse-ecdsaRPadded`, `parse-ecdsaZeroIntegers`, `parse-ecP521Sha384`, `parse-pssSaltZero`, `parse-pssSalt256`, `parse-pssSha1`, `parse-pssSha1ParamsOverSha256`, `parse-pssUnknownHash`, `parse-leafTampered`, `parse-twinCaLeaf`, `parse-leafEmptyAki`, `parse-leafAkiIssuerOnly`, `parse-leafSha1Signed`, `parse-leafSha384Signed`, `parse-leafSha512Signed`, `parse-leafUnderEc`, `parse-leafLastCarried`, `parse-leafInhibitsOwnMapping`, `parse-policy-explicitPendingMin`, `parse-policy-dnsLongerConstraint`, `parse-policy-uriRefused`, `parse-policy-uriSlashConstraint`, `parse-policy-uriHostPort`, `parse-policy-ipRefused`, `parse-policy-ipv6Permitted`, `parse-policy-directoryEmpty`, `parse-policy-directorySuffix`, `parse-policy-directoryDecoy`, `parse-policy-directoryPrefix`, `parse-policy-explicitThenInhibit`, `parse-policy-inhibitAnyNow`, `parse-policy-inhibitAnyPending`, `parse-policy-inhibitAnyMin`, `parse-policy-requireOnlyMapping`, `parse-policy-mappingPendingLate`, `parse-policy-mappingPendingInTime`, `parse-policy-mappingMinLate`, `parse-policy-mappingMinEqual`, `parse-policy-mappingMinInTime`, `parse-policy-explicitLateStart`, `parse-policy-mappingMappedExplicit`, `parse-policy-emailSubjectPermitted`, `parse-cyclicIssuers`, `parse-crossAnchorCaFirst`, `parse-crossAnchorCopyFirst`, `parse-crossAnchorExpired`, `parse-crossTsa`, `parse-crossIntOriginalFirst`, `parse-crossIntCopyFirst`, `parse-rollover`, `parse-loopWithWayOut`, `parse-loopWithout`, `parse-crossAnchorCopyExpiredCaFirst`, `parse-crossAnchorCopyExpiredFirst`, `parse-trailing-zeros`.

`vectors/core/signature-document.json.zst`, 57 of 134: `validate-valid-untrusted`, `validate-trusted`, `validate-untrusted-reason`, `validate-digest-mismatch`, `validate-partial-coverage`, `validate-crypto-invalid`, `validate-crypto-unsupported`, `validate-no-revision`, `validate-forbidden`, `validate-forbidden-no-detail`, `validate-incomplete`, `validate-incomplete-no-detail`, `validate-permitted-undone`, `validate-analyze-rejects`, `anchors-the-verdict-says-through-which-source-along-which-path-and-with-which-gaps`, `anchors-is-judged-for-certification-and-nothing-else-vouches-for-it`, `anchors-is-the-one-the-revision-it-seals-names-whatever-a-later-revision-says`, `anchors-is-never-a-later-signature-whose-revision-only-inherits-it`, `anchors-needs-a-docmdp-reference-also-when-the-catalog-of-the-revision-it-seals-names-it`, `anchors-when-the-revision-it-seals-cant-be-read-is-the-one-its-own-dictionary-says`, `anchors-an-entry-without-uses-and-a-port-of-the-older-kind-vouch-for-it`, `anchors-a-certifier-trusted-as-it-is-must-have-signed-itself`, `anchors-a-port-is-told-how-the-time-it-is-asked-at-was-set`, `anchors-every-request-of-one-check-carries-the-same-object-and-the-next-check-another`, `anchors-a-port-that-rejects-the-check-resolves-and-every-other-fact-stands`, `anchors-the-same-sources-in-any-order-give-the-same-answer-only-the-name-differs`, `anchors-an-issuer-supplied-by-the-app-still-leads-to-the-root-that-withdrew-it`, `anchors-a-withdrawal-one-path-shows-is-never-hidden-by-another`, `anchors-a-timestamped-approval-can-prove-an-earlier-signature-only-with-good-revocation-evidence`, `anchors-only-our-seal-withdrawn-before-the-trusted-timestamp-and-after-it`, `anchors-a-seal-that-signed-itself-and-isnt-a-certificate-authority-valid-and-nobody-to-ask`, `anchors-a-signer-not-made-for-signing-isnt-trusted-and-its-timestamp-is`, `anchors-a-signer-not-made-for-signing-is-still-asked-about-along-its-path-withdrawn-is-invalid`, `anchors-a-withdrawal-makes-a-signing-certificate-invalid`, `anchors-a-withdrawal-makes-a-server-certificate-invalid`, `anchors-a-withdrawal-makes-an-encryption-certificate-invalid`, `anchors-a-withdrawal-makes-a-server-with-a-missing-issuer-invalid`, `anchors-a-withdrawal-makes-a-server-with-a-stored-list-and-a-missing-issuer-invalid`, `unsaved-edits-a-failed-analysis-cannot-establish-full-coverage-of-the-file-or-working-copy`, `unsaved-edits-an-edit-the-signature-permits-valid-in-both`, `unsaved-edits-an-edit-the-signature-forbids-invalid-once-saved-valid-in-the-file`, `unsaved-edits-a-changed-signed-byte-invalid-in-both-whatever-is-unsaved`, `unsaved-edits-a-forbidden-change-saved-in-the-file-invalid-in-both-whatever-is-unsaved`, `unsaved-edits-a-forbidden-change-in-the-file-taken-back-and-not-saved-invalid-in-the-file-only`, `unsaved-edits-a-withdrawn-certificate-invalid-in-both-whatever-is-unsaved`, `unsaved-edits-an-earlier-signature-the-file-is-judged-on-its-own-later-revisions`, `unsaved-edits-the-loaded-file-costs-one-more-analysis-and-only-where-unsaved-edits-were-judged`, `document-a-store-past-its-limit-leaves-the-signer-and-both-kinds-of-timestamp-unchecked`, `document-a-later-timestamped-signature-proves-an-earlier-revision-including-its-expired-timestamp`, `document-a-covering-timestamp-cannot-prove-a-token-dated-after-it`, `document-signername-is-the-certificates-common-name-whatever-name-the-file-states`, `document-a-file-changed-after-signing-keeps-its-trusted-certificate-and-its-name-only-summary-says-it-is-not-valid`, `document-a-certificate-with-no-common-name-is-named-by-its-organization`, `document-a-certificate-with-neither-has-no-name`, `document-a-document-timestamps-signername-is-its-authoritys-name`, `document-verdict-an-approval-signature-then-changes-it-allows-and-changes-it-forbids`, `document-verdict-a-certification-and-a-document-timestamp`.

`vectors/core/signature-qualification.json.zst`, 14 of 37: `qualification-a-qualified-signature-asked-about-its-signer-in-the-same-check-as-trust`, `qualification-a-signature-with-a-timestamp-its-signer-is-asked-at-the-time-the-timestamp-proves`, `qualification-a-signer-issued-by-a-listed-authority-qualified-only-with-an-answer-that-it-was-not-withdrawn`, `qualification-qualification-needs-revocation-evidence-for-the-signature-timestamp-that-proves-the-time`, `qualification-qualification-needs-revocation-evidence-for-the-document-timestamp-that-proves-the-time`, `qualification-qualification-needs-revocation-evidence-for-the-chain-timestamp-that-proves-the-time`, `qualification-a-document-timestamp-from-an-authority-an-issuer-certified-qualified-only-with-an-answer-about-it`, `qualification-no-source-that-answers-null`, `qualification-a-signer-nobody-vouches-for-the-certificate-is-still-judged-the-signature-undecided`, `qualification-a-save-that-would-break-a-qualified-signature-not-qualified`, `qualification-an-opened-file-whose-signature-doesnt-hold-not-qualified-though-a-save-would-mend-it`, `qualification-a-source-that-answers-with-the-wrong-shape-leaves-the-verdict-whole`, `qualification-a-source-that-fails-leaves-the-verdict-whole`, `qualification-a-document-timestamp-no-signatures-answer-the-tokens-from-its-authority`.

`vectors/core/signature-revocation.json.zst`, 9 of 11: `ltv-ocsp-good`, `ltv-crl-shared-serial`, `ltv-withdrawn`, `ltv-answers-about-others`, `ltv-now-without-answers`, `ltv-asks-the-source`, `collect-partial`, `collect-partial-unanswered`, `collect-fields`.

`vectors/core/signature-long-term.json.zst`, 17 of 28: `fill-issuer-fetched`, `fill-issuer-bundle`, `fill-names-no-address`, `lt-timestamped-enabled`, `lt-timestamped-no-answer`, `lt-timestamp-untrusted`, `lt-timestamp-not-its-own`, `lt-document-timestamp`, `lt-document-timestamp-other-bytes`, `lt-document-timestamp-unreadable`, `lt-collect-timestamped`, `lt-collect-stored`, `long-term-with-its-issuer-at-hand-the-issuer-is-asked`, `long-term-a-directly-trusted-authority-can-use-an-issuer-supplied-only-by-the-app`, `long-term-a-withdrawal-its-issuer-shows-reads-revoked`, `long-term-with-no-issuer-at-hand-nobody-was-asked-unknown-never-good`, `collect-a-list-is-asked-again-with-the-fetched-issuer-and-its-anchor-then-holds`.

`vectors/plugins/signature.json.zst`, 3 of 76: `trust-change-marks-pending-and-rejudges`, `validation-revocation-opt-in`, `trusted-certificates-reach-the-plugin`.

### Upstream tests no vector carries

`packages/core/signature/test/claims.test.ts`:

- `claims.test.ts:86` come back from a signature with a timestamp, long-term data and a document timestamp
- `claims.test.ts:104` make the signature invalid when one is changed in the file
- `claims.test.ts:152` are the ones given when the signing started, whatever happens to them after
- `claims.test.ts:192` do not mix when one key signs two documents at once
- `claims.test.ts:205` can be stated by a server that builds the signature from the digest alone

`packages/core/signature/test/cms/claims.test.ts`:

- `claims.test.ts:354` an attribute with no value never fails the signature that holds it

`packages/core/signature/test/der-encoding.test.ts` also has two groups that need a real encoder: the PKI.js case of its refusals, and the check that what the package writes is DER.

## CU-K1: reopening and changed ids (#1312)

`kernel/reopen` is new. `kernel/lifecycle` moved because a tab now says the id it gets, and because the refusal reads `document already open: <id>`. Its `instanceId` numbers moved too: upstream creates the session before `claimId` can refuse it, so a refused open takes a number.

The empty cleanup at `crates/plugin-conformance/src/scenario.rs:470` stands in for the listener on `idChanged`, for the turn it takes at destroy. Replace it with the real listener; a listener beside it takes one turn too many and turns `kernel/turns` red. `reopen-after-an-awaited-close` and its `loading` variant are green already and have to stay so.

### Red cases

`vectors/kernel/reopen.json.zst`, 28 of 30: `reopen-after-a-ready-document`, `reopen-after-a-loading-document`, `reopen-after-a-failed-document`, `reopen-gets-its-tab-at-once`, `reopen-with-an-id-its-source-gives`, `reopen-with-an-id-only-the-engine-knows`, `open-all-opens-a-closing-id`, `a-second-reopen-is-refused`, `closing-the-one-that-waits`, `the-one-that-waits-leaves-its-id-to-the-next`, `destroy-waits-for-the-close-and-never-opens-it`, `closed-just-as-the-other-close-ends`, `no-password-prompt-once-closed`, `an-open-is-never-answered-with-the-next-one`, `a-late-download-leaves-the-next-one-unsaved`, `a-failed-url-shows-once-the-old-one-has-closed`, `a-failed-url-is-cancelled-at-once`, `a-retry-cancelled-before-it-began`, `a-ticket-onto-an-open-id-fails-cleanly`, `id-changed-for-a-function-and-a-source-without-an-id`, `id-changed-on-a-retry`, `id-changed-stays-quiet-for-a-source-with-an-id`, `id-changed-comes-first-on-an-open`, `id-changed-comes-first-on-a-retry`, `an-id-changed-listener-closes-a-locked-document`, `an-id-changed-listener-selects-the-document`, `one-active-event-when-a-subscriber-selects-another-tab`, `no-active-event-when-a-subscriber-selects-the-same-tab`.

`vectors/kernel/lifecycle.json.zst`, 9 of 95: `open-failure-parks-an-error-tab`, `thunk-source`, `handle-id-differs`, `input-without-id`, `rekey-keeps-another-active-tab`, `a-rekeyed-slot-carries-its-new-id`, `a-rekey-onto-a-closing-id-waits`, `a-rekeyed-ticket-lists-its-new-id-while-the-engine-opens`, `open-all-returns-ids`.

`vectors/plugins/view-manager/plugin.json.zst`, 1 of 13: `pending-rename-preserves-split-and-tab-position`.

### Upstream tests no vector carries

`packages/core/main/test/reopen-closing-id.test.ts`:

- `reopen-closing-id.test.ts:331` never answers its own retry() with the new one
- `reopen-closing-id.test.ts:344` shows no late passphrase request on the new one
- `reopen-closing-id.test.ts:385` is freed from memory while the new one is open
- `reopen-closing-id.test.ts:423` frees the closed document while the download still runs

`packages/core/main/test/event-hook.test.ts`:

- `event-hook.test.ts:70` follows the listeners, and is no once the hook is gone

`packages/core/main/test/sync-connection.test.ts`:

- `sync-connection.test.ts:966` finishes the edits before a document opened again under the id connects
- `sync-connection.test.ts:996` destroy() lets it finish its edits when another document waits for its id

## CU-K2: scopes after close (#1327, #1331)

An empty string is an id, and a scope never falls back to the active document.

### Red cases

`vectors/kernel/scope.json.zst`, 3 of 3: `documents-in-scope-keep-to-their-document`, `documents-in-scope-never-use-the-active-one`, `an-empty-id-is-an-id`.

`vectors/plugins/commands/plugin.json.zst`, 3 of 32: `derivations`, `command-ctx`, `never-the-active-document-for-one-that-is-not-open`.

`vectors/plugins/commands/lists.json.zst`, 1 case: `only-an-open-document-downloads`.

### Upstream tests no vector carries

`packages/core/main/test/in-scope.test.ts`:

- `in-scope.test.ts:95` goes once nobody holds it, whether its document is open, closed or never was

`packages/core/main/test/shared-by-key.test.ts`:

- `shared-by-key.test.ts:7` gives the same object for a key while someone holds it, and another for each key
- `shared-by-key.test.ts:16` frees an object nobody holds, and makes a new one when its key is asked for again
- `shared-by-key.test.ts:27` takes no objects as keys: one that refers to its value would keep it from being freed

`packages/core/main/test/commands.test.ts`:

- `commands.test.ts:41` has nothing to download or print without the documents

`packages/plugin/commands/test/commands.plugin.test.ts`:

- `commands.plugin.test.ts:248` gives the same objects while someone holds one, for an id that is open or not

## CU-K3: the platform capability (#1302, #1307, #1309, #1317, #1329)

This one goes first among the kernel and plugin tasks. A case whose host has a platform stops at `not ported (CU-K3): the host's platform` before it reaches its own subject, so those cases can't show their own failure yet. They are marked in the sections below. Replay again after K3 lands: what is still red is the real start of K4, P1, P2, P3 and P4.

### Red cases

`vectors/kernel/platform.json.zst`, 29 of 29 (26 waiting for K3, marked *): `open-uri-is-the-hosts`*, `open-uri-is-the-apps`*, `an-address-that-must-not-open`*, `open-uri-follows-the-setting`*, `open-uri-failures-are-reported`*, `no-platform-opens-nothing`*, `an-alert-is-the-hosts`*, `an-alert-is-the-apps`*, `alerts-never-wait`*, `an-alert-follows-the-setting`*, `alert-failures-are-reported`*, `a-host-without-an-alert`*, `no-platform-shows-nothing`, `save-file-is-the-hosts`*, `save-file-is-the-apps`*, `save-file-cancelled-or-failed`*, `nobody-saves-files`, `pick-file-is-the-hosts`*, `pick-file-is-the-apps`*, `pick-file-answers`*, `pick-file-cancelled-or-failed`*, `pick-file-follows-the-setting`*, `a-host-without-a-file-dialog`*, `no-platform-picks-nothing`, `a-url-downloads-with-the-apps-fetch`*, `a-plugin-without-declaring-it-has-the-platform`*, `a-plugin-that-requires-it-has-the-platform`*, `a-plugin-that-names-it-optional-has-the-platform`*, `the-platform-of-a-document-outlives-it`*.

### Upstream tests no vector carries

`packages/core/main/test/platform.test.ts`:

- `platform.test.ts:160` takes a function that returns anything
- `platform.test.ts:512` are one function for as long as the viewer lives, which calls the latest one given
- `platform.test.ts:530` are none when a prop is left out or null, and the same function when it comes back
- `platform.test.ts:540` call the app’s function without a `this`, as the browser’s own fetch needs
- `platform.test.ts:558` save a file with the latest saveFile given
- `platform.test.ts:571` are null in the viewer’s defaults
- `platform.test.ts:585` is one printer while it can do the same, which prints with the latest one given
- `platform.test.ts:600` is another one once it can do something else, and the old one still works
- `platform.test.ts:617` keeps a class instance’s own `this`
- `platform.test.ts:662` gets a platform in a test context that opens the addresses a browser does, nowhere

`packages/core/main/test/settings.test.ts`:

- `settings.test.ts:62` takes an object with a function of its own whole, by its type
- `settings.test.ts:188` changed: takes what is given, and fills in the page side left out

`packages/core/main/test/plan-validation.test.ts`:

- `plan-validation.test.ts:46` has $name without a plugin for it

`platform.test.ts:512` to `platform.test.ts:617` test `createAppFunctionsFollower`, which a framework calls with its props. What a JavaScript function's `this` is belongs to CU-W; the rest is this task's.

## CU-K4: save, download and a closed print dialog (#1309, #1333)

The harness has no printer, so everything #1333 changed is a Rust test.

### Red cases

`vectors/kernel/save.json.zst`, 25 of 25 (24 waiting for K3, marked *): `the-host-saves-the-document`*, `the-app-saves-the-document`*, `one-saves-own-save-file`*, `nobody-saves-the-document`, `a-save-that-may-not-run`*, `a-save-passes-the-mode-on`*, `what-a-save-runs`*, `a-save-file-reads-the-document-again`*, `a-download-during-a-save`*, `a-download-that-ends-after-the-save`*, `a-download-that-ends-after-the-document-closed`*, `a-follow-up-that-fails`*, `a-save-that-fails`*, `a-save-the-user-cancels`*, `a-saver-that-goes-while-the-file-is-made`*, `a-change-while-the-file-is-on-its-way`*, `a-change-what-follows-the-save-makes`*, `two-saves-of-one-document`*, `two-saves-across-a-reopen`*, `saves-of-two-documents`*, `stopping-a-save-that-waits`*, `stopping-a-save-whose-file-is-made`*, `a-signal-once-the-file-is-handed-over`*, `closing-stops-a-save-whose-file-is-made`*, `closing-lets-a-handed-over-save-end`*.

`vectors/plugins/actions-save.json.zst`, 5 of 5 (all waiting for K3): `a-save-runs-will-save-and-did-save`, `a-link-works-while-the-file-is-on-its-way`, `the-app-reads-the-document-again-while-it-saves`, `a-save-that-failed-runs-no-did-save`, `a-save-though-its-actions-fail`.

`vectors/plugins/commands/lists.json.zst`, 1 case (all waiting for K3): `document-download-the-viewers-way`.

### Upstream tests no vector carries

`packages/core/main/test/print.test.ts`:

- `print.test.ts:383` ends when the user closes the printer’s dialog, and prints no pictures instead
- `print.test.ts:401` prints with the app’s printer before the host’s, and the host’s once it goes
- `print.test.ts:419` replaces the app’s printer whole: one that prints no PDF keeps nothing of the last
- `print.test.ts:428` a print that is ready stays with the printer it was made for, also when made again
- `print.test.ts:444` a print stays with the printer it started with when the prop it follows changes
- `print.test.ts:463` also when the printer it follows follows another, as a viewer inside a viewer

`packages/core/main/test/testing.test.ts`:

- `testing.test.ts:93` saves inside what a plugin wrapped around the read, and runs what follows a save

`packages/core/main/test/commands.test.ts`:

- `commands.test.ts:46` saves with the list’s own saveFile when it was made with one

## CU-P1: the viewer's own UI and the policy (#1307, #1317)

`a-page-a-script-goes-to`, `a-page-the-stage-leaves-alone` and `a-start-up-script-a-click-started-goes-nowhere` in `actions-asks`, and `a-user-execute-arms-the-open-sequence` in `actions-dispatcher`, record `StartedBy` with its `view`. They stay red until CU-P2.

The kernel in these cases has no printer, and then `print` goes to the adapter whatever the origin (`packages/plugin/actions/src/scripting/surface.ts:106-137`). The policy's `print` row therefore needs a Rust test with a kernel printer.

### Red cases

`vectors/plugins/actions-asks.json.zst`, 29 of 29 (28 waiting for K3, marked *): `a-website-opens-with-the-browser`*, `a-website-opens-with-the-app`*, `a-website-without-a-platform`, `the-adapter-opens-before-the-viewers-open-uri`*, `an-adapter-without-open-uri`*, `the-newest-adapter-that-opens`*, `an-address-that-must-not-open-with-the-browser`*, `an-address-that-must-not-open-with-the-app`*, `the-adapter-gets-the-whole-address`*, `a-message-shows-in-the-browser`*, `a-message-nobody-asked-for-with-the-browser`*, `a-message-shows-in-the-app`*, `a-message-nobody-asked-for-with-the-app`*, `a-message-for-the-documents-handler`*, `a-page-a-script-goes-to`*, `a-page-the-stage-leaves-alone`*, `a-start-up-script-a-click-started-goes-nowhere`*, `a-page-for-the-documents-handler`*, `the-alert-rule-decides-for-every-origin`*, `the-goto-rule-decides-for-every-origin`*, `the-goto-rule-allow-for-the-cursor`*, `the-goto-rule-report-for-the-cursor`*, `the-goto-rule-block-for-the-cursor`*, `the-goto-rule-and-a-field-in-view`*, `the-rules-leave-the-documents-handler-alone`*, `no-adapter-turns-the-viewers-way-off`*, `no-adapter-leaves-the-apps-functions`*, `an-adapter-after-no-adapter`*, `a-submit-for-the-forms-listeners`*.

`vectors/plugins/actions-dispatcher.json.zst`, 11 of 31 (7 waiting for K3, marked *): `defers-navigation-and-external-effects`*, `a-document-failure-drops-deferred-work`*, `policy-matrix-defaults`*, `policy-overrides`*, `policy-rows-merge-and-update-live`*, `settings-changes-are-announced`, `uri-without-an-adapter`*, `hide-routes-by-plane`, `hide-form-failures`, `adapter-is-identity-safe`*, `a-user-execute-arms-the-open-sequence`.

`vectors/plugins/actions-script.json.zst`, 1 case (waiting for K3): `script-print-goes-to-the-adapter-for-every-origin`. It shows CU-P1's step 1: with no printer in the kernel, the adapter gets the print of a lifecycle script too.

`vectors/plugins/actions-submit.json.zst`, 1 of 10: `no-sink`.

### Upstream tests no vector carries

`packages/plugin/actions/test/public-contract.test.ts`:

- `public-contract.test.ts:247` changed: the policy setting merges row-wise over the defaults, and a change applies to the next action

## CU-P2: opening scripts and who started an effect (#1324, #1326, #1328)

`crates/plugins/acrojs/prelude.js` is already upstream's: `field.page`, and `getAnnots()` and `getAnnot()` with arguments in order. Its Rust half, `ScriptFieldInput.pages`, is what `core/acrojs`, `form-scripting`, `form-purposes` and `stamp-placement` miss. `form-scripting`'s `reset-recalculates` also needs CU-P3's reset context.

### Red cases

`vectors/core/acrojs.json.zst`, 1 of 118: `fields-with-their-pages`.

`vectors/plugins/actions-opening.json.zst`, 17 of 17 (3 waiting for K3, marked *): `a-trigger-a-script-caused`*, `the-pages-own-actions-auto-without-the-documents`, `the-pages-own-actions-auto-with-the-documents`, `the-pages-own-actions-headless-without-the-documents`, `the-pages-own-actions-headless-with-the-documents`, `the-opening-waits-for-a-page-that-shows`*, `the-opening-at-a-users-first-action`*, `the-page-of-a-destination-shows-before-the-start-up-script`, `the-page-of-an-action-that-only-goes-there-shows-before-the-start-up-script`, `the-start-up-script-before-an-action-that-does-more`, `a-start-up-script-that-fails-to-start`, `a-start-up-script-that-ran`, `a-start-up-script-that-broke`, `a-start-up-script-the-rules-stop-with-report`, `a-start-up-script-the-rules-stop-with-block`, `no-start-up-script-loads-no-engine`, `the-shown-page-for-this-page-num`.

`vectors/plugins/actions-lifecycle.json.zst`, 7 of 27 (1 waiting for K3, marked *): `auto-fires-on-adapter-install`, `auto-fires-ahead-of-the-first-user-dispatch`, `open-sequence-completed-event`, `auto-a-submit-handler-does-not-arm`, `cascade-budget-resets-on-user-activity`, `open-runs-before-the-first-document-event`, `an-open-uri-throw-rejects-execute`*.

`vectors/plugins/actions-script.json.zst`, 27 of the 28 red (of 34) (24 waiting for K3, marked *): `a-script-node-is-one-transaction`*, `script-effects-commit`*, `script-commit-failures`*, `boot-effects-and-a-refetched-world`*, `boot-without-effects`*, `run-errors-and-diagnostics`*, `external-effects-run-after-the-transaction`*, `script-node-budget`*, `script-event-provenance`*, `no-page-to-anchor`*, `an-unknown-page-fails-the-node`*, `environment-inputs`*, `environment-defaults`*, `environment-file-name-fallback`*, `a-fault-rebuilds-the-realm`*, `a-throwing-sandbox-fails-the-node`*, `budget-reaches-the-sandbox`*, `no-sandbox-host`*, `script-transaction-port`*, `closing-the-document-disposes-the-realm`*, `script-boot-without-a-catalog`, `detached-script-realm`*, `detached-script-realm-without-metadata`*, `scratch-script-realm`*, `scripting-disabled`*, `surface-ui-effects`, `surface-refusals`.

`vectors/plugins/stage-opening.json.zst`, 24 of 24 (18 waiting for K3, marked *): `the-page-a-pdf-opens-on`*, `a-spot-asked-for-as-it-opens`*, `a-later-click-never-reopens-the-first-page`*, `a-page-the-app-went-to-as-it-opens`*, `the-last-page-the-app-went-to-as-it-opens`*, `a-restored-view-wins`*, `zooming-chooses-no-page`*, `a-script-names-the-first-page`*, `a-script-names-a-page-after-a-choice`*, `opening-actions-off`*, `document-actions-off`*, `reset-view-before-the-first-page-shows`*, `go-to-first-page-before-the-first-page-shows`*, `a-later-action-goes-where-it-says`*, `the-document-opens-with-nextpage`*, `the-document-opens-with-prevpage`*, `the-document-opens-with-firstpage`*, `the-document-opens-with-lastpage`*, `in-view-in-the-middle`, `in-view-scrolled-past-above`, `in-view-still-below`, `in-view-cut-off-at-the-top`, `in-view-aside`, `in-view-one-page-at-a-time`.

`vectors/plugins/form-scripting.json.zst`, 37 of 46: `standalone-configured-environment`, `standalone-default-environment`, `standalone-identity-callback`, `standalone-dispose`, `a-cleared-toggle-proposes-off`, `validated-values-cross-back`, `boot-effects-land-with-the-commit`, `a-failed-boot-degrades`, `a-boot-error-output-degrades`, `rejection-keeps-boot-effects`, `activation-runs-in-the-transaction`, `activation-edits-its-own-field`, `recalculate-keeps-a-boot-reset`, `activation-refusals`, `keystroke-two-passes`, `keystroke-splices-in-utf-16`, `keystroke-empty-values`, `keystroke-fault-ladder`, `validate-fault-ladder`, `calculation-order`, `calculation-refusals`, `recalculate-anchors`, `format-fault-ladder`, `effects-canonicalise`, `a-throwing-run-fails`, `the-effects-budget`, `the-output-budget-at-the-boundary`, `the-output-budget-exceeded`, `the-time-budget`, `the-time-budget-shrinks`, `commit-through-the-shared-realm`, `scripted-writes-clear-the-spinner`, `batch-writes-count-rejections`, `reset-recalculates`, `scripted-activation`, `scripted-activation-reads-the-folded-annotation`, `script-nodes-commit-through-the-form`.

`vectors/plugins/form-purposes.json.zst`, 1 of 22: `validate-values-runs-the-rules-in-a-realm-of-its-own`.

`vectors/plugins/stamp-placement.json.zst`, 13 of 22: `materializes-a-dynamic-stamp`, `a-loose-dynamic-stamp`, `dynamic-stamp-refusals`, `a-failed-boot-script-is-a-diagnostic`, `a-failed-recalculation-fails-the-arm`, `an-error-observer-that-throws`, `observers-see-a-successful-run`, `a-flatten-that-fails-or-skips`, `a-failed-copy-close-fails-the-arm`, `a-library-without-canonical-bytes`, `teardown-destroys-a-factory-engine-once`, `dynamic-placement-writes-materialized-bytes-and-batch-facts`, `permission-refusal-recovers-on-an-authorized-document`.

### Upstream tests no vector carries

The first two need the real script sandbox.

`packages/core/acrojs/test/annots.test.ts`:

- `annots.test.ts:118` takes its arguments in order or as one object, and never looks past the page asked for

`packages/core/acrojs/test/prelude.test.ts`:

- `prelude.test.ts:131` gives a field's page as a number, or each widget's when it has more than one

`packages/plugin/stage/test/opening-page.integration.test.ts`:

- `opening-page.integration.test.ts:173` gives way to a page the app went to right after the first one showed

## CU-P3: forms (#1323, #1324)

`form-asks` writes the sandbox's answers out, so it holds the rules and not the scripts. The upstream tests below run real scripts over a real engine.

### Red cases

`vectors/plugins/form-asks.json.zst`, 32 of 32 (all waiting for K3): `the-calculation-after-a-script-of-a-document-that-opens`, `the-calculation-after-a-script-of-a-page-that-shows`, `the-calculation-after-a-script-of-a-pointer-that-passes`, `the-calculation-after-a-script-of-a-click`, `the-calculation-after-a-script-once-the-app-chose-a-page`, `the-calculation-after-a-reset-by-lifecycle`, `the-calculation-after-a-reset-by-hover`, `the-calculation-after-a-reset-by-user`, `the-calculation-after-a-value`, `the-calculations-again-after-a-refused-value`, `a-policy-that-allows-what-a-document-asks-for`, `a-policy-that-blocks-what-a-value-asks-for`, `a-document-that-opens-puts-the-cursor-in-a-box`, `a-document-that-opens-puts-the-cursor-in-a-late-box`, `a-page-that-shows-moves-no-cursor`, `a-document-that-opens-on-a-page-the-app-chose`, `a-pointer-that-passes-moves-the-cursor`, `a-script-that-asks-for-the-box-the-cursor-is-in`, `a-control-that-takes-no-cursor-leaves-nothing-behind`, `a-pointer-that-passes-hides-the-box`, `a-box-hidden-and-shown-again`, `a-calculation-hides-the-box`, `a-late-box-after-the-reader-left-asked-for-by-a-document-that-opens`, `a-late-box-after-the-reader-left-asked-for-by-a-button-they-clicked`, `a-late-box-after-the-reader-left-asked-for-by-the-app`, `a-late-box-on-the-page-they-are-on`, `the-rules-are-asked-for-a-box-out-of-view-only`, `a-script-moves-the-cursor-without-a-stage`, `submitted-from-a-button-and-from-a-script`, `submitted-until-the-last-listener-left`, `submitted-beside-a-submit-handler`, `no-submit-that-the-policy-refuses`.

`vectors/plugins/form-actions.json.zst`, 3 of 13: `reset-form-action-door`, `commit-script-form-effects`, `commit-sink-without-annotation`.

`vectors/plugins/form-fill.json.zst`, 2 of 31: `a-reset-action-without-a-batch-door`, `reset-all`.

### Upstream tests no vector carries

`packages/plugin/form/test/script-origin.integration.test.ts`:

- `script-origin.integration.test.ts:286` %s, which leaves the page the app chose (row: a start-up script of the document as it opens)
- `script-origin.integration.test.ts:306` the document's start-up scripts, which say only where it opens
- `script-origin.integration.test.ts:322` the document's start-up scripts, which a value starts before the document shows
- `script-origin.integration.test.ts:383` a page that shows puts it in a box
- `script-origin.integration.test.ts:501` when the focus script of a box the document put the cursor in %s (rows: asks for a page, is an action that goes to one, is an action that names one, changes a field whose calculation asks for one)
- `script-origin.integration.test.ts:514` but where they chose no page, that script says where the document opens
- `script-origin.integration.test.ts:556` when a start-up script puts the cursor in a box, on a page the app chose
- `script-origin.integration.test.ts:568` is the one that shows: %s on page %i goes to %i (2 rows)
- `script-origin.integration.test.ts:575` is the one the document opens on for its start-up scripts
- `script-origin.integration.test.ts:582` is the same for a field's own scripts, also when the form checks a value
- `script-origin.integration.test.ts:595` reads the page a field is on, in a button and in a calculation
- `script-origin.integration.test.ts:617` while page 3 shows: a button that asks for %s finds no mark there
- `script-origin.integration.test.ts:657` while page 3 shows: %s, those of %s (4 rows)
- `script-origin.integration.test.ts:667` as the document opens on page 3: those of %s
- `script-origin.integration.test.ts:679` and is in the result of the opening
- `script-origin.integration.test.ts:689` and stays out when the app allows %s after that (3 rows)
- `script-origin.integration.test.ts:708` and not again after a script that never ends, which starts the scripts anew
- `script-origin.integration.test.ts:737` with a click on a button whose script puts the cursor in a box
- `script-origin.integration.test.ts:774` %s of a document that opens gets all it asks for (rows: a start-up script, a script, a calculation after a start-up script, a calculation after a reset)
- `script-origin.integration.test.ts:788` %s gets nothing it asks for (rows: a click's script, a pointer's script)
- `script-origin.integration.test.ts:799` '%s' decides the same for a script and an action (3 rows)
- `script-origin.integration.test.ts:819` 'goto' set to '%s' keeps a script's cursor out of a box that isn't in view (row: report)
- `script-origin.integration.test.ts:838` what they stop a script from is in the action's result, and reported once
- `script-origin.integration.test.ts:872` with %s, a start-up script only lends its functions (3 rows)

`packages/plugin/form/test/validate-values.integration.test.ts`:

- `validate-values.integration.test.ts:648` changed: leaves them as they were: after three checks, an edit is told what it is told in a session that never checked

`packages/plugin/actions/test/detached-realm.test.ts`:

- `detached-realm.test.ts:71` changed: sends a script's setFocus to the form plugin's cursor, and says when it can't

## CU-P4: link, outline, annotation, render, reveal, commands (#1302, #1307, #1311, #1329, #1330)

A picker that fails is now reported as `[annotation] picking a file failed`; that line is what `annotation-api` and `annotation-tools` miss. All three of their red cases wait for K3: the picker asks `PLATFORM`, though they fail at the missing line and not at the harness's message.

### Red cases

`vectors/plugins/annotation-pick.json.zst`, 13 of 13 (all waiting for K3): `the-stamp-tool-asks-the-viewer`, `the-image-tool-asks-the-viewer`, `the-attachment-tool-asks-the-viewer`, `the-app-is-asked-before-the-host`, `the-picture-lands-where-the-click-was`, `the-file-lands-where-the-click-was`, `a-late-file-after-another-tool`, `a-late-file-after-another-tool-and-this-one`, `a-late-file-after-this-tool-again`, `a-pick-that-fails`, `a-documents-own-provider-goes-first`, `a-null-provider-turns-the-tools-off`, `a-provider-removes-only-itself`.

`vectors/plugins/annotation-api.json.zst`, 1 of 21 (waiting for K3): `awaited-writes-and-pending-text`.

`vectors/plugins/annotation-tools.json.zst`, 2 of 40 (all waiting for K3): `stamp-prompt-through-the-file-picker`, `file-picker-remover-clears-only-its-own`.

`vectors/plugins/link.json.zst`, 8 of 31 (all waiting for K3): `activate-without-a-stage`, `activate-without-a-listener`, `activate-reveals-through-the-stage`, `activate-dispatches-through-actions`, `hit-testing-and-lookup`, `activate-at-dispatches-with-the-page`, `the-apps-open-uri-goes-first`, `a-frameworks-opener-judges-the-address`.

`vectors/plugins/outline.json.zst`, 6 of 22 (all waiting for K3): `activation-with-no-optional-plugin`, `a-website-without-the-link-plugin`, `a-website-that-must-not-open`, `activation-with-the-stage`, `activation-through-link-and-actions`, `activation-through-link`.

`vectors/plugins/signature-reveal.json.zst`, 3 of 3: `reveal-takes-the-stage-to-the-box`, `reveal-leaves-the-stage-alone`, `reveal-without-a-stage`.

`vectors/plugins/commands/lists.json.zst`, 1 case (all waiting for K3): `snapshot-save-the-viewers-way`.

### Upstream tests no vector carries

`packages/plugin/commands/test/commands.plugin.test.ts`:

- `commands.plugin.test.ts:183` lets the document's plugins go, also while someone holds what a command showed
- `commands.plugin.test.ts:209` lets a removed command go, with the plugin its functions captured
- `commands.plugin.test.ts:270` keeps nothing once nobody holds it, and answers the same when asked again

`packages/plugin/render/test/commands.test.ts`:

- `commands.test.ts:84` saves with the list’s own saveFile when it was made with one

## CU-W: the browser bridge

No vector. The functions a framework hands over (`platform.test.ts:540` and `platform.test.ts:617`,
listed under CU-K3) need a core-wasm test for their `this`.

## Upstream tests with no Rust side

The lists above come from `scripts/cu-v/upstream-tests.cjs`, which parses every changed test file with
the TypeScript compiler, so a title below a table of rows counts. It covers `packages/core`,
`packages/plugin` and `packages/engine`. A list names the rows no vector carries where some are carried.

It also reads the changed tests outside those three, and none is a port task's: `packages/framework`,
`packages/viewer` and `cloudpdf`. The one to read is
`packages/framework/web/test/external-uri.test.ts`, whose address check has a Rust half in
`crates/plugins/actions/src/external_uri.rs`; that is CU-H's.

`browser-image-encoder.test.ts`, `encoder-worker.test.ts`, `engine-worker-delivery.test.ts`,
`worker-contents.test.ts` and `worker-files.test.ts` in `packages/engine/main/test/` test how a browser
gets its workers. The Rust has nothing to port there.

The new cases of `packages/engine/core/test/signature/analysis.test.ts` and
`packages/core/signature/test/acrobat-later-changes.test.ts` came with #1284, which the fork already
had. Their ports are in `crates/epdf-engine/src/features/signature/analysis/tests.rs` and
`crates/epdf-engine/tests/signature_later_changes.rs`, and they pass.

## Why each older vector moved

| Vector | What moved | Cause |
|---|---|---|
| `core/signature-*`, `plugins/signature` | `claimedAttributes`, `claimedAttributesProblem` | #1285 |
| `kernel/lifecycle`, `plugins/view-manager/plugin` | `idChanged` | #1312 (`onIdChanged`) |
| `kernel/lifecycle` | `duplicate document id: <id>` is now `document already open: <id>` | `0823df72a2` in #1312 |
| `kernel/lifecycle`, `open-failure-parks-an-error-tab` and `open-all-returns-ids` | `instanceId` one higher after a refused open (`a#2` to `a#3`) | #1312: the session exists before `claimId` refuses it |
| `kernel/lifecycle`, `a-rekey-onto-a-closing-id-refuses` | replaced by `a-rekey-onto-a-closing-id-waits`: the ticket takes the id and waits | `0823df72a2` in #1312 |
| `kernel/turns`, 2 cases | one more turn: our probe unsubscribes from `idChanged` | our harness, not upstream; the Rust is green |
| `plugins/actions-dispatcher` | policy `adapter` to `allow`, the `alert` row, `StartedBy` | #1307, #1317, #1324 |
| `plugins/actions-lifecycle`, `-submit` | the opening order, `view`, the submit message | #1324 |
| `plugins/actions-script`, every case with fields | `fields[].pages` | `89896f3c0d` in #1324 |
| `plugins/actions-script`, `script-effects-commit`, `script-commit-failures` | the commit sinks get the context as a second argument | `fdaac2ff80` in #1317 |
| `plugins/actions-script`, `script-commit-failures` | the action's result lists `no-commit-sink` and `executor-failed` | `9a2f93c60e` in #1324 |
| `plugins/actions-script`, `boot-effects-and-a-refetched-world`, `external-effects-run-after-the-transaction` | a start-up script a click started changes nothing, shows nothing and prints nothing | `61eba3ce46`, `9a2f93c60e` in #1324 |
| `plugins/actions-script`, `script-event-provenance` | `document.pageNumber` 0 to 1: the page that shows | `9a2f93c60e` in #1324 |
| `plugins/actions-script`, `script-print-goes-to-the-adapter-for-every-origin` | a lifecycle script's print reaches the adapter; it was `blocked` | D-1: the fork's own check is gone |
| `plugins/actions-script`, `surface-ui-effects` | adapters stack: the one before gets what the newest has no handler for | `3a499f8e95` in #1307 |
| `plugins/actions-script`, `surface-refusals` | a message with nobody to show it is no longer `no-adapter` | `b7b7344c4e` in #1317 |
| `plugins/actions-script`, `no-sandbox-host`, `script-transaction-port` | policy defaults, the `alert` row, two new members | #1317, #1324 |
| `core/acrojs`, `plugins/form-scripting`, `form-purposes`, `stamp-placement` | `fields[].pages` | `89896f3c0d` in #1324 |
| `plugins/form-scripting`, `commit-through-the-shared-realm` | 12 callbacks to 11: the start-up script's message `boot nag` is left out | `61eba3ce46`, `9a2f93c60e` in #1324 |
| `plugins/form-scripting`, `reset-recalculates` | the input carries a whole context (#1317); the lifecycle print reaches the adapter | #1317, and D-1 for the print |
| `plugins/form-actions`, `form-fill` | the input carries a whole context | #1324 |
| `plugins/annotation-api`, `annotation-tools` | files are picked through the platform | #1329 |
| `plugins/commands/plugin` | an empty string is an id | #1327, #1331 |
| `plugins/link`, `plugins/outline` | the input has a platform; the address is checked | #1302, #1307 |
| engine `changes/kinds.json` | `apiVersion` 3.9 to 3.11 | CU-E1 |
| engine `changes/signing-flow.json`, 9 cases | byte offsets by 14, 28 or 196 | the new runtime writes `/Resources`; the Rust is green |
| engine `signature/timestamp-field.json` | one case replaced | #1289 dropped the rule it tested (CU-V-D3) |

`SIGNATURE_POLICY_VERSION` is 9 on both sides
(`packages/engine/core/src/signature/protection.ts:46`,
`crates/epdf-engine/src/features/signature/protection.rs:31`). #1284 moved no engine signature vector:
`protection.json`, `validation-info.json` and `long-term.json` are unchanged.

## Checks

`scripts/cu-v/regen.sh` ran twice and wrote the same files both times.

| Check | Result |
|---|---|
| `vectors:check` | 141 vector files are current, and each is replayed |
| `signature-ltv:check`, `changes:check` | ok |
| `test:harness` | 111 of 111 |
| `audit:kernel` | 194 cases, 0 unmatched |
| plugin `typecheck` | clean |
| engine `typecheck` | the two `TS2352` of CU-C0-D4, nothing new |
| `replay:check` | red: the 37 files above, no other plugin test |
| `cargo test -p epdf-engine --no-fail-fast` | 2280 passed, 2 failed (CU-E1, CU-E2) |
| `cargo clippy --all-targets -- -D warnings`, `cargo fmt --check` on the crates touched | clean |

`coverage.json` and `rust-coverage.json` are untouched; CU-I regenerates them.

`test/actions-script-current.test.ts` isn't part of `test:harness`, and 8 of its 20 tests fail: it pins
outcomes and file hashes that #1317 and #1324 changed. `889d1d9b61` re-pinned these evidence tests after
an earlier catch-up, and no brief has that step now. We suggest CU-I, once the vectors are final. The
cost of waiting is that nobody can lean on those tests until then.
