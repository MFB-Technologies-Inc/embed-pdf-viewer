# Read and show signature verdicts

Check who signed a PDF, which bytes they signed and whether saving your edits would break
a signature.

A ``SignatureVerdict`` describes one signed field. A document timestamp gets a verdict too.
For signing, see <doc:Signatures>. To choose which certificates your viewer trusts, see
<doc:TrustLists>.

## Check one approval

> Important: A `.valid` summary can leave revocation unknown. If withdrawal matters, require
> both `.good` and `revocationAnswered` before accepting the result. Check the saved PDF
> again after reopening it. For a high-stakes decision, use an independent validator too.

Suppose you expect the field named `approval` to carry a particular certificate. Pass the
certificate's DER bytes from your own records and the open document with its viewer.
Enable `interaction()`, `form(FormConfig())` and `signature(SignatureConfig())` on
``ViewerConfigBuilder``. Set the viewer's trust before opening the file. A scope needs
`doc.forms.read`.

By default the viewer uses revocation answers in the PDF. If it needs to ask the issuer,
see <doc:SignatureVerdicts#Revocation> before opening the file. A lookup can disclose
which certificate you're checking.

This example checks one approval in a freshly opened PDF. Keep the document and settings
fixed during the call. It judges the signer as of now and requires a revocation answer.
An expired certificate or one that needs no answer can therefore give “Approval unknown”.
This example requires the approval to seal the latest revision. Even a permitted edit rules
it out. A document timestamp added afterward also gives “Approval unknown”, although the
approval itself can still be valid.
The example doesn't establish when the approval was signed or check the other fields' results.

@Snippet(path: "EmbedPDF/Snippets/SignatureVerdicts/CheckApproval")

Clear the old label before starting. On cancellation discard the result. If the plugin is
missing, access is denied or the call otherwise throws, show “Approval unknown” with the
error. Before accepting the document, check every expected field and certificate.
A deleted field won't turn up in a list of unsigned fields.

``SignatureCapability/validate(_:_:)`` checks all signatures and selects one verdict.
An unknown or unsigned field gives `not-found`. For a panel, get all the rows in one call
with ``SignatureCapability/validate(_:)-(SignatureValidateRequest)``.

## Find the signed revision

Read `snapshot.signatures` from ``SignatureCapability/refresh()`` after checking for a
non-`nil` result and `.ready` status. It includes unsigned fields. The signed bytes
come from the file as opened or the base the viewer last sealed.
An unsaved edit can affect the verdict without becoming part of an earlier signature.
An incremental save can append a revision. A rewrite drops the history. The viewer refuses it
when it detects a protected signature.

Read `snapshot.revisions` oldest first. The first `index` is zero. Each `end` is
the file length in bytes at that revision and `signatureIndex` identifies the signature
that seals it, if any. A signature's `revisionIndex` identifies that revision only for
`.wholeRevision` coverage. The signature covers every byte up to `end` except the space
for its own `/Contents`. With `.malformed` coverage the byte ranges or signature data
are unusable.

The document verdict's `coverage.last` is the verdict for the signature or timestamp
that seals the latest signed revision. Unsigned revisions can follow it. If none seals
a whole revision, it's the last verdict in the list. Only describe the entire file as
covered when `coverage.complete` is true. Even a permitted edit can leave bytes outside
the last signature.

## Display the results

The default check includes unsaved edits. `summary` describes the working copy and
`persistedSummary` the loaded bytes. A `SignatureValidateRequest(until: .persisted)`
checks only the loaded bytes. With edits outstanding it answers only its caller.
The working copy's verdicts and save warnings stay in place.

`integrity` is `.valid` when the signed bytes cover a whole revision and the digest
matches, `.invalid` when they fail the check and `.indeterminate` when the viewer can't
establish either result. Even intact bytes can have forbidden changes after them.

### Read a verdict

> Important: Use the formatter below only for current rows that meet your evidence
> requirements. If withdrawal matters, require `.good` and `revocationAnswered` for
> the signer and any timestamp authority you rely on.
> For `.validUntrusted`, show “Signer unknown” or “Signer not trusted” separately
> from the integrity result. Skip the formatter for those rows.
> Check the timestamp authority's revocation result before showing its time.
> If a required check is missing or out of date, show “Unknown” and withhold valid
> labels, including the document headline. Keep explicit failures visible.

`summary` is one of four:

| `summary` | What it means |
|---|---|
| `.valid` | The bytes are intact, you trust the signer, and nothing changed that the signature forbids. |
| `.validUntrusted` | The signature is good, and its signer isn't one you trust, or couldn't be checked. |
| `.invalid` | There's proof: changed bytes, a signature that doesn't match, a forbidden change, or a withdrawn certificate. |
| `.indeterminate` | Something couldn't be established. |

A self-signed certificate alone doesn't establish who signed. You can still check the
signed bytes with `integrity` and look for later changes in `modifications`.

For `.validUntrusted`, look at `trust`. `.untrusted` means the signer didn't meet your terms.
`.unknown` means nobody could say, so don't show it as a refusal. The other members answer one
question each:

| Member | What it answers |
|---|---|
| `integrity` | Are the signed bytes unchanged? |
| `cryptography` | Does the signature match its own certificate? `.unsupported` when this version can't tell. |
| `trust`, `trustProblem`, `trustReason` | Does the certificate lead to one you trust, and if not, why? |
| `trustedThrough`, `path` | Which of your sources vouches for it, through which certificates (DER, signer first)? |
| `trustGaps` | Which sources couldn't answer? |
| `modifications` | What changed since, and is it allowed? |
| `revocation`, `revocationAnswered` | Was a certificate withdrawn, and did an answer contribute? |
| `timestamp` | When did an authority see it? |
| `longTerm` | Can the file prove it alone? |
| `persistedSummary`, `invalidationPredicted`, `shownSummary` | What will a save do to it? |

Use this formatter only after the panel checks below. Pass it the verdicts whose `signature.kind` is
`.signature`: a document timestamp has a verdict too, and its authority isn't a signer. In a list, call one of kind
`.timestamp` "Timestamp authority: name" with the verdict's `signerName` when `summary` and `persistedSummary` are both
`.valid`, and "Certificate holder: name" otherwise. Its time is `timestamp.stampedAt`.

@Snippet(path: "EmbedPDF/Snippets/Signatures/ReadAVerdict")

### Show them in a panel

Subscribe to `viewer.observeStateRevisions()` before the first read. Refresh signatures
once. Read the snapshot, status, validation flags, working-copy verdicts and document
verdict together initially and on each revision. If a revision arrives during the reads,
discard that display and read again. Cancel observation and clear the panel when either
the viewer or the document changes.

Match rows by `signature.field` and show document timestamps separately. With the stage
plugin, offer “Go to signature” for a widget with a page and a nonempty box. Pass the
field reference to `reveal(_:)`. For a retry, call `validate()` and show any error.

Tie the panel to the viewer and the open document together. Two viewers can both have a
document called `doc-1`. Ignore late replies from a previous session. Refresh the
snapshot again after field or page changes, undo or redo. Hide stale rows until a fresh
read and check agree.

A signed document gets an automatic check on load. An edit marks its verdicts pending
immediately, before the next check runs. Changing trust or `validationRevocation` also
invalidates existing verdicts. Track calls to `validate()` that you start.
`isBusy()` doesn't tell you whether validation is running. An automatic check
can be underway before you see a result. Use the first matching row below.

| What you read | What to show |
|---|---|
| A read failed, `status()` is `.error` or `.forbidden`, or `hasValidationFailed()` is true | “Check failed” or “Access denied”. Hide old results. |
| `status()` is `.loading`, `hasPendingVerdicts()` is true, a `validate()` call your app started is still running and the document verdict is `nil`, or the document or trust settings changed during the read | “Checking”. Read again. |
| No snapshot or status other than `.ready` | “Unknown”. Retry the read. |
| `chainValid` is false | “Unknown”. The revision chain is broken or rebuilt. Each signature's `summary` is `.indeterminate`. |
| A complete, current snapshot has no signed fields, no verdict rows and no document verdict | “No signatures”. |
| Signed fields, no verdict rows and no `documentVerdict()` | “No result yet”. The pending flag starts out false. The document verdict is `nil` before the first check and stays `nil` if it fails. |
| Verdict rows without a document verdict, a document verdict without rows, or missing, duplicate or unexpected rows | “Unknown”. Refresh and check again. |
| `invalidationPredicted` is true | Warn before saving, even if `shownSummary` is `.valid`. |

Check each row for predicted invalidation too. One already invalid signature can leave
the document's prediction false when saving would break another.

Before showing a valid row, check that it meets your evidence requirements. If withdrawal
matters, require `.good` and `revocationAnswered` for the signer and any timestamp authority
you rely on. A signature's own `timestamp` has separate revocation results inside the row.

For a missing or outdated check, show “Unknown” and keep explicit failures visible.
Withhold a valid headline until every row meets your requirements.
See <doc:SignatureVerdicts#Read-a-verdict>.

Otherwise use the document's `shownSummary` and `decidedBy` to explain which signature decided it.

A successful manual check can return after an edit or a change of trust has overtaken it.
Only a current check can update `verdicts()` and emit `.validated`. Publishing clears
`hasPendingVerdicts()` and `hasValidationFailed()`. A failed repeat can leave current
verdicts in place and both flags false, so handle the thrown error too.

## Identify the signer

Import `EmbedPDF`, `Foundation` and `Security` for the examples below. Here `verdict`
is one current signature verdict. Keep certificate names and email addresses out of logs. If a
certificate can't be decoded or an email lookup fails, show that detail as unknown.

### Who signed, and when

Before showing “Signed by” or a trusted time, check the evidence for the signer and
any timestamp authority you rely on. See <doc:SignatureVerdicts#Read-a-verdict>.

`signerName` comes from the certificate. A certificate anybody made for themselves can carry any
name too, so write "Signed by" only when `summary` and `persistedSummary` are both `.valid`. Trust
alone isn't enough: a file changed after signing still holds its trusted certificate. It's the certificate's common
name, or else its organization, and `nil` when it has neither or can't be read.

`signature.signer.name` is what the file claims. When it differs, or `signerName` is `nil`, show it on a line of its
own, as "Name stated in the PDF". Differing is ordinary: a signing service signs with its own certificate, so "Signed by
Acme Ltd" above "Name stated in the PDF: Ada Lovelace" is right, and the verdict vouches only for the first. Before the
first check, show no name or mark the file's the same way.

The first entry of `path` is the signer's certificate. Security reads its name and email addresses:

```swift
if let der = verdict.path?.first, let certificate = SecCertificateCreateWithData(nil, der as CFData) {
  let certificateName = SecCertificateCopySubjectSummary(certificate) as String?
  var emails: CFArray?
  let status = SecCertificateCopyEmailAddresses(certificate, &emails)
  let emailAddresses = status == errSecSuccess ? emails : nil
  print("Has certificate name:", certificateName != nil)
  if let emailAddresses {
    print("Email count:", CFArrayGetCount(emailAddresses))
  } else {
    print("Email addresses unknown.")
  }
}
```

To list the certificates from the signer to the one you trust, go through the whole `path`. A self-signed signer you
trust is in it twice:

```swift
var shown: Set<Data> = []
var certificateNames: [String?] = []
for der in verdict.path ?? [] where shown.insert(der).inserted {
  guard let certificate = SecCertificateCreateWithData(nil, der as CFData) else {
    certificateNames.append(nil)
    continue
  }
  certificateNames.append(SecCertificateCopySubjectSummary(certificate) as String?)
}
print("Certificates:", certificateNames.count)
```

On iOS, use a DER certificate parser to read the organization and country.
`SecCertificateCopyValues` is available on macOS only. The signature verdict's `path`
is `nil` unless the signer is trusted, so it doesn't give you an untrusted signer's certificate.

`signature.signer.signedAt` is the time claimed in the PDF. `timestamp.stampedAt` is an authority's, and
counts when `timestamp.summary` is `.valid`. It places an upper bound on when the signature value existed.
A failed signature timestamp doesn't by itself invalidate the signature. It can change
which time the viewer uses to judge the signer. `timestamp` has its own `trust`,
`trustProblem`, `trustedThrough`, `path`, `revocation`, `authorityName` and `authorityCertificate`, which say why one
doesn't count.

By default the viewer uses the earliest trusted time covering the signature, so a certificate that expired
since can still read `.valid`. That can be the signature's own timestamp, a later document timestamp, or the one in a later
signature when the file holds enough evidence about it. Without such a timestamp it's judged now. A timestamp can't prove its
own age: its authority is judged at the time a later timestamp proves, or else now, so an old one whose authority's
certificate expired needs a later one over it. `validationTime` says which time it
was. Pass `SignatureValidateRequest(validationTime: .now)` to judge the signer as of today, or `.timestamp(genTime:)` with an
ISO 8601 time to judge it as of then. Check a revocation answer's validity at the time being judged. A stored
answer past its next update may no longer suffice for a check as of today.

### Read the field and certificate separately

In `signature.signer`, `name`, `reason`, `location`, `contactInfo` and `signedAt` are all
optional claims. `signature.widget` is `nil` when the field has no widget. Its `page` and
`annotation` can each be `nil`. When you have the annotation reference, pass it to
`FormCapability.widget(_:)`. If it returns a widget, check its `bounds`. A widget can
have zero width or height.

For either the first certificate in `path` or a timestamp's `authorityCertificate`, ask
your DER parser for these optional attributes of the subject.

| Object identifier | What it names |
|---|---|
| `2.5.4.11` | Organizational unit, such as a department |
| `2.5.4.7` | Locality, such as a city or town |
| `2.5.4.5` | Serial number in the holder's name, such as a company registration number |

The last one can distinguish two holders with the same name. The issuer assigns a
separate serial number to the certificate itself.

### Read what the key holder claimed

Label `claimedAttributes` as statements by the key holder. A signature can prove the
key signed a statement without proving it's true. Even for an unfamiliar kind, you get
its `oid` and the DER elements in `values`. Use `text` for a single text value or `bytes`
for a single byte string. Each returns `nil` unless there's exactly one value of that type.

If the list is empty, check `claimedAttributesProblem`. With `.repeated`, a kind or
the list itself appears more than once. With `.unreadable`, the viewer couldn't decode
the list. In either case show “Claims unavailable”.

## Check the time and the evidence

A signature without its own timestamp has `nil` for `timestamp`. A missing result alone
can't tell you whether the viewer could read the signature. When the verdict includes a
timestamp, check its own `summary` before showing its time.

| Timestamp member | What to read |
|---|---|
| `summary` | `.valid` for a verified token from a trusted authority, `.validUntrusted` for a verified token without established trust, `.invalid` for an invalid token or revocation, or `.indeterminate` when the viewer can't decide. |
| `stampedAt` | The token's ISO 8601 time, or `nil` if the viewer couldn't read it. |
| `authorityName`, `authorityCertificate` | The certificate's common name and its DER bytes. The name can be absent and the bytes are `nil` if the viewer couldn't find the certificate. |
| `cryptography` | Whether the token verifies and covers the signature value, or the signed bytes for a document timestamp. |
| `trust`, `trustProblem`, `trustReason` | Whether you trust this authority to issue timestamps. Branch on `trustProblem`. Keep the optional explanation out of logs. |
| `trustGaps` | Sources that couldn't answer, even if another one vouched for the authority. |
| `revocation`, `revocationAnswered` | Whether a certificate on the authority's path was withdrawn and whether any answer contributed. |
| `validationTime` | When the viewer judged the authority's certificate. |

### Revocation

`revocation` is `.good`, `.revoked` or `.unknown`, at the time the signature is judged. `.revoked`
makes an otherwise valid signature `.invalid`. If other checks are inconclusive,
the summary can still be `.indeterminate`. Inspect `revocation` separately.
`.unknown` alone doesn't prevent `.valid`. It means that a certificate has no answer that counts, or that the
signer doesn't lead to one you trust, so there's no issuer to check an answer against.
Answers can come from the signature itself or from validation data stored in the PDF,
including data added with `addValidationInfo`. When a signer leads to several certificates
you trust, a withdrawal on any of those paths counts.
`revocationReason` can name the certificate. Keep it out of logs. Record the `revocation` result
and `revocationAnswered` instead.

If withdrawal matters, require both `.good` and `revocationAnswered` before accepting
the signature. Show "not revoked" only when both conditions hold. A self-signed
certificate you trust reads `.good` with nobody asked, because nobody issued it.

Some services issue a certificate for one signature, valid for minutes, that nobody can withdraw. Such a certificate
says so itself, with "validity assured, short term", or with `noRevAvail` and no
address to ask. Nobody is asked about it, so it can read
`.good` while `revocationAnswered` is `false`.

By default the answers come from the file. Set `validationRevocation` to ask for the ones it lacks.
A lookup can disclose which certificate you're checking, even on open.

`revocationAnswered` means at least one answer contributed. It doesn't count
certificates. Apply your revocation requirements separately to the timestamp authority
before relying on its time.

For online checks configure trust, a signature transport and a `validationRevocation`
route. Allow only public HTTP or HTTPS destinations on your server. Connect to the checked
address and repeat the checks for redirects. See <doc:Signatures#Set-up-a-revocation-route>.

### Keep a signature checkable for years

An issuer can withdraw a certificate before it expires and may stop answering after
expiry. For long-term validation (LTV), collect the answers while they're available.
With `doc.sign`, trust and `revocation` configured, signing requests evidence for the
new signature alone. Check `validationInfo` and `validationInfoError` even when signing
succeeds. Two `nil` values can mean the viewer skipped this step.

Use ``SignatureCapability/addValidationInfo(_:)`` for earlier signatures. Asking for all
of them can fail if a previous signer's issuer no longer answers. A trusted document
timestamp over the stored answers proves they were in the file by that time. The answers
alone don't tell you when they were added. For collection and recovery, see
<doc:Signatures#Keep-a-signature-checkable-for-years>.

To show “LTV enabled”, check `longTerm.enabled` in a fresh verdict. Check signature
validity separately using <doc:SignatureVerdicts#Read-a-verdict>. The times below are
optional ISO 8601 strings.

The verdict's `longTerm` says where a signature stands:

| Member | What it is |
|---|---|
| `enabled` | The file holds the required evidence under your trust settings. |
| `provenAt` | The earliest trusted time that covers the signature. |
| `expiresAt` | When the last covering timestamp's certificate expires, and the proof of when gets weaker. |
| `documentTimestampedAt` | The latest trusted document timestamp over it, if any. |
| `missing` | What stands in the way: a `reason` and, when available, a certificate name. |

| `reason` | What it means | What to do |
|---|---|---|
| `.noTimestamp` | No timestamp you trust covers the signature | Set a `timestampAuthority` when you sign, and trust its root |
| `.untrusted` | A certificate doesn't lead to one you trust | Check the issuer against your trust policy |
| `.noAnswer` | The file has no answer about a certificate | Read the error's `detail`: the issuer may not have answered, or have said that it's withdrawn |
| `.revoked` | A certificate was revoked by the proven time | Check the revocation time. A later withdrawal alone doesn't establish this |

An answer can stay missing if the certificate lists no address, the issuer doesn't
recognize it or a fetched revocation list exceeds 1 MiB. Swift exposes no setting for
that limit. Keep `detail` out of logs. `missing` describes gaps in the file, which
can differ from the reason a request failed.

Check `enabled` and `documentTimestampedAt` separately. Each document timestamp has its
own `longTerm`. Passing `expiresAt` doesn't erase evidence or by itself invalidate the
signature. If trusted time evidence lapses, the default check can fall back to today.
An expired signing certificate can then leave the signature `.validUntrusted`.

### Why a signer isn't trusted

Trust alone doesn't establish validity. Before showing a valid signature, see
<doc:SignatureVerdicts#Read-a-verdict>.

| `trustProblem` | `trust` | What happened |
|---|---|---|
| `.noneConfigured` | `.unknown` | You set no trust. |
| `.sourceUnavailable` | `.unknown` | Nothing vouches, and a source that might have couldn't answer. |
| `.sourceOutOfDate` | `.unknown` | The same, and every such source is out of date. |
| `.noPath` | `.untrusted` | The certificate doesn't lead to one you trust. |
| `.outsideDates` | `.untrusted` | A certificate was outside its dates or a timestamp was dated after the proof covering it. |
| `.outsideLimits` | `.untrusted` | The `uses`, `signers`, `policies` or `periods` of an anchor or another listed certificate leave it out. |
| `.notForSigning` | `.untrusted` | The certificate is made for something else, such as a web server. |
| `.notForTimestamping` | `.untrusted` | The authority's certificate isn't made for timestamps alone. |
| `.other` | either | Anything else. `trustReason` can explain it. Keep the explanation out of logs. |

``TrustAnchors`` with no certificates, or `combineTrust` with no ports, counts as no trust set.
`trustedCertificates([])` says no to everyone. A provider that answers with no anchors and
nothing `missing` has said no, so an otherwise eligible signer with no other path reads `.untrusted` with `.noPath`.

A trust provider can report a failure without stopping validation.
The verdict lists the gap in `trustGaps`, with a `reason` and an optional
`detail`, and another source can still vouch. Show it as "couldn't ask", since the answer may change once the source works
again:

```swift
for gap in verdict.trustGaps {
  print("Couldn't ask a trust source:", gap.reason)
}
```

| `reason` | What it means |
|---|---|
| `.notLoaded` | It couldn't be fetched, or was left out. |
| `.outOfDate` | It's past its date. |
| `.notAuthentic` | The source couldn't establish that an authorized publisher signed the list with a certificate valid for use. |
| `.notUnderstood` | The source couldn't interpret the data or its restrictions. Examples include duplicate country entries, a missing deadline in the EU server example and an unreadable anchor from your provider. |
| `.other` | Anything else. |

To report a whole list as `missing`, name it with `.trustList(name:list:)`, for Germany's with the `list` `eu/DE`.
`trustGaps` hands that back.

## See what changed since a signature

Neither `.unchanged` nor `.permitted` establishes signature validity.
See <doc:SignatureVerdicts#Read-a-verdict>.

Here `data` holds the saved PDF you want to compare. If a revision read throws, the
example stops there.

@Snippet(path: "EmbedPDF/Snippets/Signatures/ReviewSignedChanges")

Pass the signature's index to ``SignatureCapability/analyzeChanges(since:until:)``.
It throws if the signature has no `revisionIndex` to start from. With a starting index
but a broken or rebuilt cross-reference chain (`chainValid` is false), the comparison
returns `.indeterminate` because the viewer can't tell the revisions apart.

By default the comparison includes unsaved edits. Pass `until: .persisted` to stop at the
loaded file. You get the verdict and the main finding, if any, without a list of changes.
You can't compare two arbitrary revisions or try a different certification level.

| `verdict` | What it means |
|---|---|
| `.unchanged` | The comparison found no effective change. Later revisions can still exist. |
| `.permitted` | The signature allows the changes. |
| `.forbidden` | A change breaks the signature, such as a rotated page. See `primary` for the reason. |
| `.indeterminate` | The viewer lacks evidence to decide. |

For an approval, the viewer compares the document as it stands with the signed revision.
Where filling is allowed, an edit you undo exactly can drop out of that comparison.
The viewer must be able to establish that the rewritten object has the same value and
unchanged stream data. A certification or a signed field's PDF lock with permission `1`
forbids even an identical rewrite.

A certification also checks the revisions in between. Saving a forbidden change and
undoing it in a later revision leaves the certification invalid.

| Change | How the viewer judges it |
|---|---|
| Fill in an unlocked field | Where filling is allowed, the answer can come from someone other than the signer. Your app still controls who can write it. See <doc:Permissions>. |
| Add a field for a new signature or document timestamp | A signature that allows filling can stay valid when you add and sign a new field. A lock covering its name forbids the addition. Check the earlier verdicts again after signing. |
| Replace a signed field's appearance | The signature sealed that drawing too. Replacing it in another app breaks the signature. For an unsigned box, see <doc:Signatures#Draw-a-signature-without-a-certificate>. |

``SignatureCapability/readRevision(_:)`` returns the file as that signature sealed it, a complete PDF
you can open next to the current one. It needs `doc.download`. It takes a signed field, so a revision
that no signature seals can't be read. Neither can a signature's raw CMS or the digest it covers.

Use this as a standalone diagnostic with `EmbedPDF` and `Foundation` imported.
Without download permission it skips the signed PDF. Treat partial output after an
error or cancellation as incomplete.

### Warn before an edit

After a successful refresh, read ``SignatureCapability/protection()``. A missing result
leaves protection unknown.

| Member | What it tells you |
|---|---|
| `enforced` | The strictest document limit from certification and the PDF locks of signed fields, or `nil` without a declared limit. A lock's `permission` counts even on a later signature. |
| `judged` | The level used to assess changes. It's `nil` only when nothing is signed. Without a declared limit a signed document uses `.annotate`. |

After an approval, the viewer can let you rotate a page, add a text field, change a
bookmark or attach a file. Saving those edits can break the signature. Check for a
warning as soon as you mark a redaction, even before you apply it. For the save warning and undo, see
<doc:Signatures#Warn-before-an-edit-breaks-a-signature>.
