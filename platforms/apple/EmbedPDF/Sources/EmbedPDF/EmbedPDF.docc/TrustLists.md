# Check signatures with your server and trusted lists

A trusted list names the services that can vouch for a certificate, what they can vouch
for and any dates that limit that trust. Your server checks the lists. Your app supplies
the certificates and their limits to the viewer, which checks the PDF signature.

Use a directory if you already know which issuers to trust. Use the EU route to ask your
server which national services can vouch for each signer. For offline checks, send the app
checked certificates with their permitted uses and dates. Adobe's files need a separate
reader and additional certificate limits.

For signing and basic trust setup, see <doc:Signatures>. For the checks behind a verdict,
see <doc:SignatureVerdicts>.

## See who vouched for a signer

Pass a current ``SignatureVerdict`` to this formatter for a diagnostic view. Before identifying
a signer from `path`, require both `summary` and `persistedSummary` (the loaded file) to be
`.valid`. A changed file can still have a trusted certificate path.
Clear the old result when the document, edits or trust settings change. Show an unknown result
while a check is pending or if it fails or is cancelled. Do the same if the signature plugin
is missing or access is denied.

@Snippet(path: "EmbedPDF/Snippets/TrustLists/ShowTrustSource")

`trustedThrough` names the source at the end of `path`. Both are `nil` unless `trust` is
`.trusted`. Every source carries a name, even an unfamiliar kind decoded as `.other(name:)`.
Treat an unfamiliar `trustProblem` as `.other`. Do the same separately for each gap's `reason`.

Withhold anchors from missing, stale, incomplete or unchecked lists. Name the affected
sources in your answer's `missing`. Check `trustGaps` even when another path works.
If the search finishes without a working path for an otherwise eligible signer, a relevant
gap gives `.unknown` and a complete answer gives `.untrusted`. A certificate whose usage
forbids signing is `.untrusted` even with a gap. If you require a particular list, check
its identity, dates and gaps before accepting the result.

## Choose what your server supplies

> Important: Use an HTTPS address you control. The app trusts the reply. Anyone who can
> change it decides whose signatures the viewer trusts. The EU example sends your server
> the signer's or timestamp authority's certificate and the other certificates at hand.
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
`signers` limited to your seal, as in <doc:Signatures#Decide-whom-you-trust>. Require both
`summary` and `persistedSummary` to be `.valid` before relying on those statements. They remain
the key holder's statements. Each allowed certificate must match byte for byte.
The viewer still checks the path to the issuer and checks for withdrawal
using the evidence available. Set `validationRevocation` to ask for missing answers.

With ``trustedCertificates(_:)``, an unreadable certificate throws ``PDFError``. Its `detail`
numbers entries from zero. An unreadable anchor returned by a provider leaves a
`.notUnderstood` gap. An otherwise eligible signer with no working path reads `.unknown`.
Another working path can give `.trusted` with that gap.

A `SignatureTrustAnchor` can also carry `signers`, `policies` (OIDs the certificates must name) and
`periods`, the times it counted. `policiesOn` says which certificates have to name one of the `policies`:

| `policiesOn` | Who must name the policy |
|---|---|
| `.path`, the default | The signer's certificate and every one between it and the anchor. Those between may say "any policy" (`2.5.29.32.0`) instead |
| `.signer` | The signer's certificate alone |

The anchor's policy test skips the anchor unless it's also the signer. It doesn't follow
policy mappings. Leave `policies` as `nil` for no limit. An empty list matches nothing.
For `.path`, one policy must work all the way up.

A path that fails a limit can't establish trust. Another path may still work. If the failed
limit decides the result, `trust` is `.untrusted` and `trustProblem` is `.outsideLimits`.

On the way to a higher anchor, each certificate must meet the limits of every listing of
its public key, even under another name. The ending anchor's key is exempt from those
additional limits.

### Trusted lists

This route refreshes the EU lists for Germany, Estonia and France once a day. For each
request it returns the services that could vouch for the certificate. Omit `countries` to
fetch every national list on each refresh. Restrict the countries to reduce the download.

The server examples use `@embedpdf/core-trust-lists` 3.11.0. Keep the address checks in
[`publisherFetch()`](https://www.embedpdf.com/docs/engine/forms/trust-lists.md#checked-on-your-server).
Use a runtime with a resolver (`lookup`) and a client that connects to a checked public
address. The defaults for `maxBytes` and `timeoutMs` are 16 MiB and 30,000 milliseconds.
For a revocation route, connect only to checked public addresses and repeat the checks on
redirects. See <doc:Signatures#Set-up-a-revocation-route>.

Use this route and the Swift decoder together for EU lists only. Run one server process
with one refresh job. It creates one `trustList` source per refresh and reuses it across
requests. The function indexes checked data. It doesn't verify publisher signatures.
If you use `euTrustedLists` directly, reuse that source to keep verified copies between checks.

Give the app the POST URL with the current `version` as a query parameter. Use that URL
throughout a check. The snapshot's `version: 1` names its format.

The EU list of lists names each national list and its authorized publishers. The route
compares every list, including the list of lists, with its last accepted copy.
When both sequence numbers exist and differ, the higher one wins. Otherwise the later issue
date wins. The EU reader requires a sequence number. If both values tie but the bytes differ,
this example withholds the list until a newer one arrives. These checks can't detect a
withdrawal you haven't fetched or tell you whether your first copy is the latest.

Use a Node.js server with `node:sqlite`. Set `TRUST_DB` to the path of a private, persistent
database. Run these statements once before the first refresh.

```sql
CREATE TABLE trust (id INTEGER PRIMARY KEY, records TEXT NOT NULL);
INSERT INTO trust VALUES (1, '[]');
```

Protect the database against changes and rollback. Never reinitialize it on restart.
The route saves the checked copies before publishing a version. If the database is lost,
restore the latest committed state before serving requests. A failed refresh can leave
you unaware of a withdrawal until the next successful check. If you require a complete
refresh, withhold answers on any failure, including an older replacement.

```js
import { createHash } from 'node:crypto';
import { DatabaseSync } from 'node:sqlite';
import { trustList } from '@embedpdf/core-trust-lists';
import { readEuTrustedLists } from '@embedpdf/core-trust-lists/eu';
import { publisherFetch } from '@embedpdf/core-trust-lists/server';

const db = new DatabaseSync(process.env.TRUST_DB);
const load = db.prepare('SELECT records FROM trust WHERE id = 1');
const save = db.prepare('UPDATE trust SET records = ? WHERE id = 1');
const directory = 'eu/list-of-lists';
let source;
export let version;

function older(record, previous) {
  if (record.sequence !== null && previous.sequence !== null &&
      record.sequence !== previous.sequence) {
    return record.sequence < previous.sequence;
  }
  return Date.parse(record.issuedAt) < Date.parse(previous.issuedAt);
}

async function refresh() {
  const records = new Map(JSON.parse(load.get().records));
  const next = await readEuTrustedLists({
    fetch: publisherFetch(),
    countries: ['DE', 'EE', 'FR'],
  });
  const failed = [...next.failed];
  // Check the directory before accepting any national list it authorized.
  for (const record of next.lists) {
    const { list } = record;
    const previous = records.get(list);
    if (previous && older(record, previous)) {
      console.warn('Refused older list', list);
      if (list === directory) break;
      continue;
    }
    if (previous && !older(previous, record) &&
        (previous.blocked || previous.sha256 !== record.sha256)) {
      records.set(list, { ...previous, blocked: true });
      if (list === directory) break;
      continue;
    }
    records.set(list, record);
  }

  const pointers = records.get(directory)?.pointers ?? [];
  const lists = [];
  for (const [list, record] of records) {
    if (list !== directory) {
      const pointer = pointers.find(p => p.list === list);
      if (!pointer?.signers.some(cert =>
        createHash('sha256').update(Buffer.from(cert, 'base64')).digest('hex') ===
          record.publisher.sha256
      )) {
        records.set(list, { ...record, blocked: true });
        if (pointer) failed.unshift({ list, reason: 'not-authentic', detail: 'Publisher removed' });
        continue;
      }
    }
    if (record.blocked || record.nextUpdate === null) {
      const detail = record.blocked ? 'Need a newer list' : 'No next update';
      failed.push({ list, reason: 'not-understood', detail });
    } else {
      lists.push(record);
    }
  }
  if (failed.length) console.warn(failed);
  const nextSource = trustList({ version: 1, lists, failed });
  const nextVersion = crypto.randomUUID();
  if (save.run(JSON.stringify([...records])).changes !== 1) {
    throw new Error('Missing trust state');
  }
  source = nextSource;
  version = nextVersion;
}

async function scheduledRefresh() {
  try {
    await refresh();
  } catch (error) {
    source = undefined;
    console.error('Trusted-list refresh failed', error);
  } finally {
    setTimeout(scheduledRefresh, 24 * 3600 * 1000);
  }
}

await scheduledRefresh();

const bytes = (base64) => new Uint8Array(Buffer.from(base64, 'base64'));

export async function POST(request) {
  const { use, at, atKind, certificate, candidates } = await request.json();
  if (!source) return new Response(null, { status: 503 });
  const requested = new URL(request.url).searchParams.get('version');
  if (requested !== version) return new Response(null, { status: 409 });
  const { anchors, missing } = await source.trustAnchors({
    use, at, atKind, check: {},
    certificate: bytes(certificate),
    candidates: candidates.map(bytes),
  });
  if (!source || requested !== version) {
    return new Response(null, { status: 409 });
  }
  return Response.json({
    anchors: anchors.map((anchor) => ({
      ...anchor,
      certificate: Buffer.from(anchor.certificate).toString('base64'),
    })),
    missing,
  });
}
```

Install the provider with `viewer.setTrust(foreignTrust(ServerListTrust(route: …)))`.
It sends each request to your versioned HTTPS URL. A non-200 response, including a
version change, becomes a gap. Get the current URL and replace the provider to start
a fresh check.

@Snippet(path: "EmbedPDF/Snippets/Signatures/TrustListsFromYourServer")

If the issuer's country is listed but you have no usable copy, the provider reports a gap.
The same happens offline. An otherwise eligible signer with no working path reads
`.unknown` in either case.

Keep the package up to date because it holds the certificates that may sign the EU's
list of lists. The package's `trustListRoute` serves raw XML to a browser that reads
the list itself. The Swift provider needs the JSON answer above.

`trustedThrough` in a verdict is the `source` you gave the anchor: here `.euTrustedList`, with the country, the provider
and the service. `publisherChecked` is `false` because the device took your server's word for the list. The other
cases are `.app(name:)` for certificates of your own, `.adobeApproved`, `.adobeEu`, `.trustList` and `.other(name:)`.

For `.euTrustedList`, `serviceType` is the service URI from the list. To enforce a shorter
lifetime, check both `issuedAt` (when published) and `refreshedAt` (when last found current).
Reject missing dates if your policy requires them.

## Handle an EU list that didn't load

Inspect `failed` after every refresh. The route keeps the last checked copy if a download
fails or brings an older list. It ignores a batch based on an older list of lists.
It remembers a list without a deadline but withholds it, so an older copy can't take
its place. If the EU removes a list or its publisher, the route requires a newer
national list before using that source again.

`trustList` checks both deadlines, both publishers' validity and the national publisher's
authorization before using a national list. A retained record takes precedence over a
failure in the snapshot. Log the failure even if the copy still counts.
If no acceptable copy remains, report the gap. A refresh that throws makes the route
return 503 until a refresh succeeds.

| What the server finds | What to expect for an otherwise eligible signer with EU trust alone |
|---|---|
| No usable list of lists | Every country depends on it. Report the gap for all of them. |
| No entry for the country | No national list applies. A signer with no path reads `.untrusted`. |
| A country appears twice | A `.notUnderstood` gap for that country. The national check can also name it in `failed`. |
| A listed country was left out of `countries` and has no saved copy | A `.notLoaded` gap for that country. |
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

- From July 1, 2016 at midnight in Brussels, use a granted `CA/QC` service for signatures
  or seals with `.signatures` and `.certification`. Use a granted `TSA/QTST` service with
  `.timestamps`. A service for website certificates alone vouches for neither.
- Before that instant, only “under supervision”, “supervision in cessation” and “accredited”
  count. A `CA/QC` record from that time needs no signatures-or-seals filter. Split a period
  that crosses the change and test each part under its own rule.
- Keep earlier qualifying `periods` when a service is withdrawn. Each record lasts until
  the next one starts. A period includes `from` and ends before `until`, with `nil` for no
  end. Give each certificate only the periods that cover it. The current record covers its
  own certificates. A historical record covers its own certificates and current certificates
  whose key identifiers it names. Each anchor stands for the exact certificate you send.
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

Read the current record first, followed by history from newest to oldest. When the current
record and newest history start together, the current record wins. Two history records with
the same start or a history out of order give a `.notUnderstood` gap for the affected use.
Withhold that service's anchors. If you can't read a record's restrictions, skip that record
and report the gap for its use.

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

If you answer from the entries yourself, start with the requested certificate and its
`candidates`. In both files, look for entries with the same public key or a subject name
matching the issuer's name. Repeat for each entry you understand, even past a root.
Keep every relevant restriction. Sending the whole collection can exceed the viewer's
candidate limit.

- Of the entries you reach and understand, use only those marked `root` as anchors.
  Put each reachable, understood non-root entry in both `candidates` and `restrictions`.
- Give each `.signatures` and `.timestamps`, and `.certification` only when it's marked `certifiedDocuments`.
- Copy `certificatePolicies` into `policies`, unless it's empty, with `policiesOn: .signer` when the entry says
  `nonExplicitProcessing` and `.path` otherwise.
- Leave `periods` out, since Adobe gives no history. Join the EU's lists with ``combineTrust(_:)`` if you need it.
- Check entries with unreadable limits (`notUnderstood`) or certificates before returning
  anchors. If an entry's key matches the target, a request candidate or any understood
  entry you reach, return no Adobe anchors and a `.notUnderstood` gap. If only the issuer
  name matches, report the gap and omit that entry from anchors, candidates and restrictions.
  If you can't read the key and name at all, report the gap on every answer.

Another usable source can still establish trust.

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
the time needs good revocation evidence. Show a qualified label only when
`qualification.signature` is `qualified`. Use `qualification.kind` to distinguish a person's
signature (`signature`) from an organization's seal (`seal`). Leave the label off for a
missing, unknown or negative result.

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
