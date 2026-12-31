# Check signatures with your server and trusted lists

Use your own directory or the EU and Adobe lists to decide which certificates can vouch for a
PDF signer. Your server checks the lists. Your app supplies the certificates and their limits
to the viewer, which checks the signature.

For signing and basic trust setup, see <doc:Signatures>. For the checks behind a verdict,
see <doc:SignatureVerdicts>.

## See who vouched for a signer

Pass a current ``SignatureVerdict`` to this formatter for a diagnostic view. Check `summary` before
you identify a signer from `path`. A changed file can still have a trusted certificate path.
Clear the old result when the document, edits or trust settings change. Show an unknown result
while a check is pending or if it fails or is cancelled. Do the same if the signature plugin
is missing or access is denied.

@Snippet(path: "EmbedPDF/Snippets/TrustLists/ShowTrustSource")

`trustedThrough` names the source at the end of `path`. Both are `nil` unless `trust` is
`.trusted`. Every source carries a name, even an unfamiliar kind decoded as `.other(name:)`.
Treat an unfamiliar `trustProblem` as `.other`. Do the same separately for each gap's `reason`.

Withhold anchors from missing, stale, incomplete or unchecked lists. Name the affected
sources in your answer's `missing`. Look for them in `trustGaps` even if another path works.
Without a working path, a relevant gap normally means `.unknown`. A complete answer with no
matching issuer means `.untrusted`. If your app requires a particular list, check its identity,
dates and gaps before accepting the result.

## Choose what your server supplies

> Important: Use an HTTPS address you control. The EU example sends your server the
> signer's or timestamp authority's certificate and the other certificates at hand.
> For both examples, return only data you've checked. Fail the request if you can't tell
> whether the reply is complete.

Set trust on the viewer before opening the PDF. Replacing it asks every open document in
that viewer to check again.

### Trust from your own server

``foreignTrust(_:)`` asks a ``SignatureTrustProvider`` of yours for each check, so the anchors can
come from a list your app fetches:

@Snippet(path: "EmbedPDF/Snippets/Signatures/FetchTrustAnchors")

Give `roots` a closure that returns one checked set of DER certificates. Fetch it once and
capture the result. Throw on failure or cancellation. Returning an empty array says the
directory has no anchors. This example trusts these roots for signatures and certifications.
For timestamp validation, include a source for `.timestamps` with ``combineTrust(_:)``.

Set it with `viewer.setTrust(foreignTrust(DirectoryTrust(roots: …)))`. The provider is asked for each
signature and each timestamp, and can be asked again for the same one, with the same `check` number.
Return everything you have, or filter by the request's `use`, `at` and `certificate`. Each anchor's
limits are checked again either way. Don't drop an anchor because it expired: a signature can be judged
at its timestamp.

`candidates` in the request holds the other certificates at hand, from the signature, the file and any fetched since.
With the default validation time, `atKind` says whether `at` is a trusted timestamp's time or the present. It's never the time the signer claims.
With `.timestamp` you may still answer from a national list that has run out when `at` lies before its next update.
Add an `.outOfDate` gap then. A provider that sends `certificate` to a server discloses that certificate. One that fetches the whole set
of anchors, as above, needn't send that certificate. Finding nothing isn't final either: with `validationRevocation` set, the viewer can fetch a missing issuer
and include it in a later request's `candidates`.

If you supply a time yourself, `.timestamp` describes your choice. Allow historical use only
when you have proof of the time.

The answer has two more lists. `candidates` are certificates between a signer and an anchor that the PDF may lack, and
`restrictions` are limits on certificates that end no path. If you filter, keep the entries that limit a certificate on
the way, not only those a path can end at.

Answer all requests with the same `check` from one version of your data. Return from
`trustAnchors(request:completion:)` at once and finish or fail the completion once.

Send only plausible issuer candidates, selected by key or name. This version of the Apple viewer stops the
path search above 1,000 distinct other certificates for one target. That includes candidates
from the signature, the PDF's validation data, fetches and your answer. It excludes the target
and doesn't count the anchors you supply as such. Look for `.unknown`, `trustProblem` set to
`.other` and the explanation in `trustReason`.

### Limit an issuer to your own seal

If you rely on `claimedAttributes` your organization checks, use only your seal's issuer with
`signers` limited to your seal, as in <doc:Signatures#Decide-whom-you-trust>. Require a
`.valid` signature. The facts remain the key holder's statements. Each allowed certificate must
match byte for byte. The viewer still checks the path to the issuer and checks for withdrawal
using the evidence available. Set `validationRevocation` to ask for missing answers.

With ``trustedCertificates(_:)``, an unreadable certificate throws ``PDFError``. Its `detail`
numbers entries from zero. An unreadable anchor returned by a provider instead leaves a
`.notUnderstood` gap. On its own it gives `.unknown`. Another working path can give `.trusted`
with that gap.

A `SignatureTrustAnchor` can also carry `signers`, `policies` (OIDs the certificates must name) and
`periods`, the times it counted. `policiesOn` says which certificates have to name one of the `policies`:

| `policiesOn` | Who must name the policy |
|---|---|
| `.path`, the default | The signer's certificate and every one between it and the anchor. Those between may say "any policy" (`2.5.29.32.0`) instead |
| `.signer` | The signer's certificate alone |

The policy test skips the anchor unless it's also the signer. It doesn't follow policy mappings.
An empty `policies` list matches nothing, so leave it `nil` for no
limit. A signer who falls short reads `.untrusted`, with `trustProblem` `.outsideLimits`.

On a path through an issuer to a higher anchor, the issuer's limits follow its public key even
when its name changes. For `.path`, choose one policy that works all the way up.

### Trusted lists

The server examples use `@embedpdf/core-trust-lists` 3.11.0. Keep the address checks in
[`publisherFetch()`](https://www.embedpdf.com/docs/engine/forms/trust-lists.md#checked-on-your-server).
Use a runtime with a resolver (`lookup`) and a client that connects to a checked public
address. The defaults for `maxBytes` and `timeoutMs` are 16 MiB and 30,000 milliseconds.
For a revocation route, connect only to checked public addresses and repeat the checks on
redirects. See <doc:Signatures#Set-up-a-revocation-route>.

Use the route and Swift decoder together for EU lists only. Run one refresh job. The route
creates one source per refresh and reuses it across requests. `trustList` indexes your data.
It doesn't verify the publisher's signature. If you use `euTrustedLists` directly, reuse
that source to keep verified copies between checks.

On a single server, give the app the POST URL with the current `version` as a query parameter.
Use that URL throughout a check. If a refresh intervenes, the route refuses the old URL.
Replace the provider with one using the new URL. The snapshot's `version: 1` names its format.

The EU trusted lists and Adobe's AATL are not read on the device. Read them on your server, with
`@embedpdf/core-trust-lists`. This JavaScript route reads the EU lists of three countries once a day, and answers which
of their services could vouch for one certificate:

```js
import { trustList } from '@embedpdf/core-trust-lists';
import { readEuTrustedLists } from '@embedpdf/core-trust-lists/eu';
import { publisherFetch } from '@embedpdf/core-trust-lists/server';

let snapshot = { version: 1, lists: [], failed: [] };
let source;
export let version;

async function refresh() {
  const next = await readEuTrustedLists({ fetch: publisherFetch(), countries: ['DE', 'EE', 'FR'] });
  if (next.failed.length > 0) console.warn(next.failed);
  // A list that didn't load this time keeps its last good copy, until its own next update.
  const kept = snapshot.lists.filter((old) => !next.lists.some(({ list }) => list === old.list));
  snapshot = { ...next, lists: [...next.lists, ...kept] };
  // Require a deadline for each EU list before serving it.
  const undated = snapshot.lists.filter((record) => record.nextUpdate === null);
  source = trustList({
    ...snapshot,
    lists: snapshot.lists.filter((record) => record.nextUpdate !== null),
    failed: [...snapshot.failed, ...undated.map(({ list }) => ({
      list, reason: 'not-understood', detail: 'No next update',
    }))],
  });
  version = crypto.randomUUID();
}
await refresh();
setInterval(refresh, 24 * 3600 * 1000);

const bytes = (base64) => new Uint8Array(Buffer.from(base64, 'base64'));

export async function POST(request) {
  const { use, at, atKind, certificate, candidates } = await request.json();
  if (new URL(request.url).searchParams.get('version') !== version) {
    return new Response(null, { status: 409 });
  }
  const { anchors, missing } = await source.trustAnchors({
    use, at, atKind, check: {},
    certificate: bytes(certificate),
    candidates: candidates.map(bytes),
  });
  return Response.json({
    anchors: anchors.map((anchor) => ({
      ...anchor,
      certificate: Buffer.from(anchor.certificate).toString('base64'),
    })),
    missing,
  });
}
```

The Swift provider reports a non-200 status, including a version change, as a gap.

In the app, a provider puts each question to it. Set it with
`viewer.setTrust(foreignTrust(ServerListTrust(route: …)))`:

@Snippet(path: "EmbedPDF/Snippets/Signatures/TrustListsFromYourServer")

A signer whose issuer's country is listed but left out gets a gap, so they read `.unknown`
if no other path works. Without `countries` it reads them all, about
33 MB. The same package's `trustListRoute` is no help here: it answers a list's raw XML, for a browser that reads it itself.
Keep the package up to date, because it holds the certificates that may sign the EU's list of lists. The cost of
asking is that your server sees the certificate of every signer checked, and that this source leaves a signer `.unknown`
offline if no other source vouches.

> Important: The app trusts whatever this route sends. Serve it over HTTPS from an address only you control: whoever can
> change the reply decides whose signatures read as trusted.

`trustedThrough` in a verdict is the `source` you gave the anchor: here `.euTrustedList`, with the country, the provider
and the service. `publisherChecked` is `false` because the device took your server's word for the list. The other
cases are `.app(name:)` for certificates of your own, `.adobeApproved`, `.adobeEu`, `.trustList` and `.other(name:)`.

For `.euTrustedList`, `serviceType` is the service URI from the list. To enforce a shorter
lifetime, check both `issuedAt` (when published) and `refreshedAt` (when last found current).
Reject missing dates if your policy requires them.

## Handle an EU list that didn't load

Inspect `failed` after every refresh. The route keeps an earlier checked copy when a replacement
is missing. A retained record takes precedence over a failure in the snapshot. Log the failure
even if the copy still counts. If you require a complete refresh, refuse the batch on any
failure and report a gap when you have no acceptable copy.

| What the server finds | What to expect with EU trust alone |
|---|---|
| No usable list of lists | Every country depends on it. Report the gap for all of them. |
| No entry for the country | No national list applies. A signer with no path reads `.untrusted`. |
| A country appears twice | A `.notUnderstood` gap for that country. The national check can also name it in `failed`. |
| A listed country wasn't loaded | A `.notLoaded` gap for that country. |
| The current list of lists drops a national list's signing certificate | The cached national list stops counting immediately. Expect `.notAuthentic`. |

An expired or not-yet-valid publisher certificate gives `.notAuthentic` for either list,
including a cached copy. The reader follows signed notices called pivot files to newer
publishers. If the list no longer names the notice your version starts from, upgrade the
package. Until you have a usable copy, affected signers can read `.unknown`. To add a publisher
you've verified yourself, pass its DER certificate in `publishers` to both `publisherFetch`
and `readEuTrustedLists`. This adds to the built-in certificates.

By default `trustList` stops using a list at `nextUpdate`. Only a national list allows an
exception. With `outOfDateAllowed` set to `true`, a trusted timestamp before the cutoff can
still count, with an `.outOfDate` gap. The list of lists must still be current.

## Supply EU services offline

Check the list and publisher dates yourself before answering each request. When offline copies
expire, return gaps until you can refresh them.

To check without a connection, send the app the certificates instead, and answer from those. What you send decides
what is trusted:

- Send a granted `CA/QC` service for signatures or seals with `.signatures` and `.certification`,
  and a granted `TSA/QTST` service with `.timestamps`. A service for website certificates vouches
  for neither.
- Send a withdrawn service too, with the `periods` it was granted for. Drop it, and signatures made
  while it was good stop being trusted. Each of its records lasts until the next one starts. A period includes its `from`
  and ends before its `until`, `nil` for no end. Before July 1, 2016 "under supervision", "supervision in cessation" and
  "accredited" count as granted. A history out of order, or one you can't read, is a `.notUnderstood` gap and not an anchor.
- Send every certificate the list gives a service that was reissued. An anchor stands for exactly the one you send.
- Send the list's next update and its issue date with it. Look for a newer list every day, not only when the next update
  is due, since a copy on the device can miss a recent withdrawal. The device trusts what it was
  given until you replace it. When the list supplies a next update time, `readEuTrustedLists`
  caps `nextUpdate` at six months after issue. The route above refuses a list with no deadline.
- When a list can't be read or is out of date, answer with a `SignatureTrustSourceGap` in `missing`,
  not with fewer anchors. Without another path, a missing list can leave a signer `.unknown`. On the server, look at `failed` in what
  `readEuTrustedLists` returns: a failed list is absent from `lists`. Report a missing
  national list only for a signer whose issuer is from that country, or for a timestamp whose authority is. The lists write
  Greece as `EL` and the United Kingdom as `UK`, where certificates say `GR` and `GB`. A gap on every request can turn an unrelated
  `.untrusted` into `.unknown`.

Apply the signatures-or-seals filter to `CA/QC` only from midnight in Brussels on July 1,
2016. Earlier records don't distinguish those purposes. Split a period that crosses that
instant. Read history newest first. If the current record and newest history start together,
the current record wins. Two history records with the same start give a `.notUnderstood` gap.

A `TSA/QTST` service must count both when it stamped and when its authority is checked.
After withdrawal, even its earlier timestamps lose their force unless a trusted proof covers
them before withdrawal, such as a document timestamp from an authority you still trust.
Without another trusted time the default check judges the signer now.

``trustedCertificates(_:)`` has no `periods`, so a list with withdrawn services needs a
``SignatureTrustProvider``.

## Read Adobe's two files

Adobe publishes its approved list (`adobe/approved`) and its copy of the EU lists (`adobe/eu`)
as certified PDFs with the list attached. Schedule a read of each file. Pass its bytes, list
name and a local engine from `@embedpdf/engine`. With an `engine` factory the reader creates
and destroys an engine per file. If you pass an instance, destroy it yourself. The reader
refuses a PDF over 16 MiB before opening it, even if you raise the fetch limit.

Check both results before publishing either. On a thrown error, a nonempty `failed` or a missing
record, refuse the batch. If you require both files, check for gaps from either at use time too.
Use both names in `lists` for a combined snapshot. Map `adobe-eu` to `.adobeEu`.

Adobe's files take another function, `readAdobeTrustList` from `@embedpdf/core-trust-lists/adobe`. It returns the
entries in `lists[0].identities`, and a file it refused in `failed`. Let `trustList(snapshot, { lists: ['adobe/approved'] })`
answer from it, as the route above does for the EU's, because it applies the limits of each entry. The answer can also have `candidates` and `restrictions`, and
anchors with `policies` and `policiesOn`. The route above leaves `candidates` and `restrictions` out, and the provider all four. Add them, with
their certificates as base64 again: without them, a signer Adobe limits can read `.trusted`. In the provider, also give an
anchor whose source has the `kind` `adobe-approved` the source `.adobeApproved`.

To answer from the entries yourself instead, send them like this:

- Only an entry marked `root` is an anchor. Put any other in `candidates` and `restrictions`.
- Give each `.signatures` and `.timestamps`, and `.certification` only when it's marked `certifiedDocuments`.
- Copy `certificatePolicies` into `policies`, unless it's empty, with `policiesOn: .signer` when the entry says
  `nonExplicitProcessing` and `.path` otherwise.
- Leave `periods` out, since Adobe gives no history. Join the EU's lists with ``combineTrust(_:)`` if you need it.
- Don't leave out an entry with anything in `notUnderstood`: it has a limit your server can't read, and without the entry a
  signer it rules out can read `.trusted`. When the public key in its certificate is the signer's, or that of a certificate on the
  signer's way up, answer with no anchors and a `.notUnderstood` gap, so the signer reads `.unknown`.

Report an unreadable limit even if only the issuer's name matches. Omit that entry from
the anchors and candidates. If you can't read either key or name, report the gap on every
answer. A different usable source can still vouch for the signer.

An Adobe file names no next update. By default `trustList` stops using it 30 days after Adobe
signed it (`issuedAt`). Set `maxAgeSeconds` to change this limit. The publisher certificate
must also be valid now. An expired certificate rules out even a recent file.

## Check qualified status on your server

> Important: Native verdicts carry no qualified status. A `.valid` summary and a trusted signer don't make a signature a
> qualified one in EU law. `qualification` is always `nil`, also on a `timestamp`, because
> no native trust port answers it. Where qualified status matters, check the file on a JavaScript
> server, with `validateSignatures` from `@embedpdf/core-signature` and `euTrustedLists` from
> `@embedpdf/core-trust-lists/eu`, and send the app the answer.

Send the whole PDF only with permission. Supply a revocation source for missing evidence.
A qualified result needs both `summary` and `persistedSummary` to be `valid`, and `revocation`
to be `good`. The certificate and device must qualify too. Each timestamp used to establish
the time needs good revocation evidence. Use the returned `qualification.signature`. Leave
the label off for a missing, unknown or negative result.

## Explain why two paths give different answers

The viewer shows the first anchor with a valid path in the order you supplied, even if a
later path is shorter. Listing an issued signer before its issuer still lets the issuer
establish trust. The issued signer alone can't do that.

The default `validationTime` is `.earliestTimestamp`. An otherwise valid signature can stay
`.valid` after its certificate expires if a trusted timestamp proves it was made within the
certificate's dates. With no trusted time, the check uses the present and expiry gives
`.validUntrusted`. A verified withdrawal dated after the proven time counts as good at that
time.

Every qualifying path counts for revocation and long-term validation. A proven withdrawal
on any of them takes precedence. Even a listed issuer can be revoked on a path to its root.
That can invalidate the signature and, with proof in the file at the relevant time, prevent
long-term validation. Otherwise one fully answered path suffices for `.good`. Every certificate
that needs an answer has one and none was withdrawn by the time judged. `revocationAnswered`
says whether evidence contributed on the deciding path, which can differ from `path`.

A short-lived signer or timestamp certificate with the validity-assured short-term extension,
or `noRevAvail` without an OCSP address or CRL distribution points, needs no separate answer,
even for long-term validation. An issuing certificate gets no such exemption.

`longTerm` uses the earliest trusted proof and the evidence in the file even when you request
another validation time. Its `expiresAt` is `nil` when `enabled` is false. When enabled, the
timestamp that proves the time sets the expiry to its authority certificate's end date.
A later trusted document timestamp covering the signature moves it to the end date of that
authority's certificate. The latest such document timestamp counts.

Check the document verdict too. It includes document timestamps alongside signatures.
An invalid document timestamp counts like an invalid signature.
