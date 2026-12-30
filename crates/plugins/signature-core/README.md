# epdf-signature-core

`packages/core/signature` in Rust: parse, verify and build detached CMS signatures, the completion
gate, certificate chain validation, `sign()` and `validateSignatures()` over a document handle, and
the signer ports. Document timestamps (`sign` with `kind: 'timestamp'`, `cms/timestamp.ts`, the
`timestamp` gate profile and `createTestTimestampAuthority`) port too, and so do the parts upstream
`c4e744345` added: signature timestamps (`attach.rs`, `splice.rs`, `sign_with`,
`complete_signature`), the RFC 3161 protocol and `httpTimestampAuthority`, revocation answers and
long-term validation (`revocation/`, `judgement.rs`, `long_term.rs`), `addValidationInfo`
(`collect.rs`), and the host transport both HTTP clients send through (`transport.rs`, decision
D-1 of the 2026-11-18 catch-up).

The 2026-12-18 catch-up ports upstream's trust work at `401af2f8db`. Anchors carry uses, sources
and limits, and the ports answer with them (`anchors.rs`). Issuers are found through an index,
within fixed limits (`issuers.rs`). Trust is judged per anchor, use and limit, and names the
sources that could not answer (`trust.rs`). Every held path is asked about withdrawal
(`judgement.rs`, `long_term.rs`). A signature, seal or timestamp says whether it is qualified when
a source answers (`qualification.rs`). Verdicts name the signer, the source that vouched and what a
save would do (`verdict.rs`). The whole document gets one verdict (`document_verdict.rs`), and a
certificate's subject and holder name are read as upstream reads them (`signers.rs`).

The 2026-12-29 catch-up ports claimed attributes at upstream `b220b1d59a` (`claims.rs`): facts the
holder of a raw key states inside a CAdES signature, such as an email address, a text or bytes.
`RawSigner::claimed_attributes` states them, and `ParsedCms::claimed_attributes` reads them back. A
claim is the signer's word. A valid signature proves which key stated it, not that it is true, and
no verdict looks at it. Claims that can't be read are left out with a
`claimed_attributes_problem`, and the signature verifies as it would without them.
`der::der_problem` is upstream's strict reader of DER, which each stated value has to pass.

All 945 cases in the thirteen `vectors/core/signature-*.json` files replay identically
(`cargo test -p epdf-signature-core`): 215 parse cases, 97 for verify, build and the gate, 103 for
trust, 51 for anchors and trust ports, 11 for path limits, 37 for qualified status, 134 for
signing, validation and the document verdict over a document, 193 for the claims functions and the
strict DER reader, 11 for signing with claims, 37 for the signers, 17 for the
timestamp and revocation clients over a scripted transport, 11 for revocation answers, long-term
validation and collecting, and 28 for trusted timestamps, attaching, issuer fetching and answers
branch by branch.

## What ports and what the host supplies

The TypeScript is thin over two libraries, pkijs 4.0.1 and asn1js 4.0.0, and over WebCrypto. The port
takes the libraries' behaviour with it, because a pkijs refusal text or a pkijs quirk is part of
what `packages/core/signature` returns. `der.rs` is the slice of asn1js the package leans on (BER
in, DER out, a SET never sorted), `cert.rs` reads certificates as `pkijs.Certificate` does,
`crypto.rs` is `CryptoEngine.verifyWithPublicKey`, and `trust.rs` with `policy.rs` is
`CertificateChainValidationEngine`.

WebCrypto itself is the host's. `signers::WebCrypto` is the four calls the package and pkijs make:
`generateKey`, `sign`, `exportKey('jwk')` and `getRandomValues`. Everything around them ports: the
sign parameters, the self-signed certificate's DER, pkijs's JWK-to-SPKI conversion. Verification
does not go through the host; it uses the RustCrypto `rsa`, `p256`, `p384` and `p521` crates.
Trust anchors (`trust::TrustPort`) and key storage (`signers::PersonalKeyStore`) are host traits
as they are ports in TypeScript. `indexedDbKeyStore` does not port: it is a browser adapter over
the same store protocol, and a native host writes its own over the keychain it has.

The vectors drive the WebCrypto adapters with a scripted WebCrypto on both sides (`harness.rs`,
twin of `withWebCrypto` in the suite). `generateKey` hands out fixture keys, `sign` signs
RSASSA-PKCS1-v1_5 for real and answers RSA-PSS and ECDSA with fixed bytes, `getRandomValues` fills
with `0x5a`, and every call is logged with its parameters and the exact bytes signed. That pins the
certificate TBS byte for byte even where the signature over it is fixed.

## pkijs behaviour the vectors pin

These are recorded rather than fixed; the TypeScript is the oracle.

- The chain engine starts from the LAST certificate it is handed. `validatePath` (upstream
  `30b269418`) hands it the signer last and alone, so the signer is now on the path:
  `trust-expired-leaf-not-checked` is an expired signer with a valid intermediate, now untrusted.
  When the engine fails and some certificate on the way up has no issuer among those offered, the
  reason names it ("no certificate was found that issued ...") instead of the engine's message.
- A self-signed signer that is itself an anchor is a path of itself twice
  (`trust-self-signed-anchor`). A carried intermediate that is also an anchor no longer ends the
  path there: anchors are tried in the order the port lists them, so with the root listed first
  the path runs signer, intermediate, root and `trustedThrough` names the root
  (`trust-intermediate-anchor-carried`, a path of 3 where it was 2 before the catch-up). The
  case's own `covers` text, written by the generator, still says "a path of two copies".
- Verification hashes with the CMS digest algorithm and never reads the signature algorithm's own
  hash for RSA or ECDSA, so an MD5-with-RSA signature algorithm over a SHA-256 digest verifies
  (`verify-unknownSignatureAlgorithm`).
- An attribute with an empty value SET throws `TypeError: Cannot read properties of undefined
  (reading '0')` out of `parseDetachedCms`, which the gate reports as `malformed` with that text
  (`gate-malformed-type-error`).
- A critical extension pkijs does not know passes the CA check as long as its value is BER
  (`trust-ca-unknown-critical`).
- Four policy chains fail with a JavaScript `TypeError` text as the chain's reason, which
  `policy.rs` reproduces: `(reading '1')` for `trust-policy-mappingUnknownIssuer`,
  `(reading 'certificatePolicies')` for `trust-policy-mappingNoPolicies`, and `(reading '0')` for
  `trust-policy-explicitThenInhibit` and `trust-policy-requireOnlyMapping`. The new texts follow
  from `validatePath` handing the engine the signer, not from pkijs 4: the engine's code is the
  same in pkijs 3.4.0 and 4.0.1, and the Rust engine, unchanged, gives the new texts once the
  signer is on the path. `requireOnlyMapping` was trusted with a path of 3 before and is untrusted
  now, upstream as here.
- pkijs 4 and asn1js 4 write differently: an ECDSA integer in the fewest octets, a UTCTime year
  modulo 100 (no more dropped years), and a GeneralizedTime fraction without trailing zeros.
  `cms/time.ts` picks UTCTime for 1950 to 2049 and GeneralizedTime outside, so
  `self-signed-validity-past-2100` now carries a 2108 GeneralizedTime.
- `selfSignedCertificate` writes both validity times as UTCTime, which reads back as 19xx for a
  validity that reaches 2050. From 2100 on, and before 1890, asn1js's `padNumber` drops the year
  altogether (`self-signed-validity-past-2100`, `build-signing-times`).
- A GeneralizedTime year from 0000 to 0099 goes through `Date.UTC` and reads as 1900 to 1999
  (`parse-signingTimeYear0050`).
- An OBJECT IDENTIFIER whose last byte carries the continuation bit fails the whole BER parse
  (`parse-signatureOidTruncated`).
- asn1js 3.0.10's `Integer.convertFromDER` drops one leading zero whatever follows it, so an ECDSA
  `r` padded to one byte past the curve size still verifies (`verify-ecdsaRPadded`).
- WebCrypto verifies RSA-PSS with the hash the key was imported with. For a CMS signer that is the
  digest algorithm; the parameters' hash is only looked up. A SHA-1 PSS signature under a SHA-256
  digest is `invalid`, and SHA-1 parameters over a SHA-256 signature are `valid`
  (`verify-pssSha1`, `verify-pssSha1ParamsOverSha256`).
- RSA moduli up to 16,384 bits verify, and a longer one imports but never verifies, as Node's
  WebCrypto behaves (`crypto.rs:126`, `tests/adversarial.rs:108,118`). The `rsa` crate's own
  default stops at 4,096 bits, so the limit is set explicitly.

## Deliberate deviations from the TypeScript

- The HTTP clients send through `transport::HttpTransport`, one POST in and a status and bytes, a
  timeout, a reply too large, or a failure out. The limits are the routes' (64 KiB for a request,
  1 MiB for a timestamp reply, 2 MiB for a revocation answer, 10 s per attempt by default):
  upstream's browser clients set no size limit of their own and leave that to the route. A request
  over 64 KiB is refused before it is sent; neither client can build one that large.
- OCSP responses, CRLs and TimeStampResp go through pkijs's schemas with the same
  `compareSchema` walk a TSTInfo does (`timestamp.rs`), so form, the order of optional members and
  what is never looked at match pkijs; `core/signature-long-term.json` checks 43 answers branch by
  branch. Two parts are taken whole rather than walked: a certificate inside a
  `BasicOCSPResponse` (its TBS) and the `distributionPoint` of an `IssuingDistributionPoint`.
  A certificate pkijs's schema refuses there is refused here by `Certificate::read` with the
  `BasicOCSPResponse` schema text, so the answer is `unreadable` either way; no vector has one.
- `createTestCertificateAuthority` (`signers/test-authority.ts`) does not port: the vectors use it
  and its builders at generation time only, through what they made. A host test that needs an authority replays
  recorded answers (`RecordedTransport`).

- Every BER read the TypeScript makes with `asn1js.fromBER` (the CMS, a TSTInfo, a certificate,
  a subject key identifier) first asks `asn1js::from_ber` whether asn1js 3.0.10 would accept it.
  That walk follows asn1js's `localFromBER` byte for byte: its 100-level and 10,000-element
  limits, the elements it counts while speculatively decoding each primitive OCTET STRING (and
  each BIT STRING whose unused-bits octet is 0), its identifier, length and value-block refusals,
  and the readers that throw (a GeneralizedTime `fromString` cannot read, a BMPString of odd
  length, a UniversalString whose length is not a multiple of 4). `tests/asn1js_parity.rs`
  carries the TypeScript's verdicts: re-encodings of `rsaCades`, the node limit over a whole CMS
  (9,817 extra NULLs read, 9,818 do not) and a TSTInfo (9,989 NULL parameters read, 9,990 do
  not), and the depth limit. Against 47,413 fuzzed and limit-straddling inputs the walk and
  `asn1js.fromBER` gave the same answer every time. The signature, message-digest, ESS certHash
  and certificate `extnValue` read as pkijs reads them: a constructed signature or `extnValue`
  fails pkijs's schema, and a constructed message-digest or certHash reads as no bytes, which is
  `valueHexView` of a constructed OCTET STRING. `der` still builds the tree. It keeps a constructed string's content as bytes, as asn1js's
  `HexBlock` does (an indefinite one's runs to the end of its input). Where its tree and
  asn1js's still differ it is the stricter one: it refuses a constructed element whose last
  member runs past the declared length, which asn1js reads on while the buffer lasts. One throw
  is not modelled:
  `String.fromCharCode.apply` over a string of more than about 120,000 octets throws a
  RangeError at a threshold set by the host's stack.
- `timestamp::read_timestamp_info` reads a TSTInfo as `new pkijs.TSTInfo({ schema })` does. The
  schema match follows asn1js's `compareSchema`, including its rule that a trailing member no
  optional slot can place fails the whole schema, and genTime goes through a port of asn1js's
  `GeneralizedTime.fromString`. `tests/timestamp.rs` replays 66 TSTInfo inputs with the verdicts
  pkijs 3.4.0 and asn1js 3.0.10 gave for them. A GeneralizedTime without `Z` is local time to
  asn1js, so its value depends on the host's time zone; this reads it as a host on UTC does.
  Accepting or refusing it doesn't depend on the zone, and the gate never reads the time.
- Three reads still differ from pkijs, none reached by a vector. An extension's value is read
  lazily by pkijs (`Extension.parsedValue`, pkijs 3.4.0 `build/index.js:7441-7447`); here
  `Extension::parsed` and the chain engine's key identifiers (`cert.rs:117`, `trust.rs:214`) go
  through `der` without asking `asn1js::from_ber`, so an extension asn1js refuses or throws on
  can still be read. The timestamp token is the unsigned attribute's bytes as they arrived,
  where TS re-encodes them with `toBER(false)`, so a token with non-DER lengths reaches the
  timestamp check unchanged here and normalised there. And `signingTime` takes its value from
  `Node::time`, not asn1js's `toDate()`: accept and refuse match through the walk, but a
  GeneralizedTime asn1js reads oddly (no `Z`, a comma fraction) can give a different instant.
- A constructed eContent joins its primitive pieces only, as asn1js's `OctetString.getValue()`
  does: a nested constructed piece adds no bytes.
- An ECDSA hash shorter than half the curve's field (SHA-256 over P-521) is left-padded before
  `verify_prehash`, which is what WebCrypto's integer conversion does; the `ecdsa` crate would
  otherwise refuse it.

### From the 2026-12-29 catch-up

`CmsSigner` has a `claimed_attributes` that has to stay empty, and `sign()` refuses one that isn't
(CU-S1-D1). Whether a claim can be written is asked of `asn1js::from_ber` alone, without upstream's
comparison of the re-encoded bytes (CU-S1-D2). `der_problem` and `splice::read_element` keep open
elements in a list, where upstream recurses and throws a `RangeError` on a value nested deep enough
(CU-S1-D3). `add_unsigned_attribute` refuses a CMS with a child that reaches past its parent
(CU-S1-D5). All four are in
`docs/research/upstream-catchup-2026-12-29/decisions-sigcore.md`.

### From the 2026-12-18 trust catch-up

The decisions this catch-up recorded are in
`docs/research/upstream-catchup-2026-12-18/decisions.md`: CU-SA6-D1 for sources and gap reasons a
host hands over, CU-SC5-D1 and CU-SC5-D2 for the browser build, CU-SC7-D1 to CU-SC7-D3 for native
hosts.

A trust check crosses every boundary as a number. Upstream's `TrustRequest.check` is an object
a port compares by identity (`packages/core/signature/src/anchors.ts:120`). `TrustCheck`
(`anchors.rs:259`) wraps a number from a process-wide counter in an `Rc`: two checks are equal
only when one is a clone of the other, and `id()` gives the number. A native provider receives
that number as `check: u64` (`crates/plugins/signature/src/ffi/ports.rs:238`), the same for every
request of one check and never reused in the process. In the browser the number crosses to
`packages/core-wasm/src/proxy.ts`, which swaps it for one `{}` per check (CU-SC5-D1). The cost is
that a provider caching per check keys its cache on a number and is never told a check has ended.

A qualification answer's `problem` and `warnings` stay strings. `QualificationProblem` and
`QualificationWarning` list upstream's values, but the answers and the two qualification records
hold `Option<String>` and `Vec<String>` (`qualification.rs:163-165`, `:179-181`, `:219-220`,
`:243-244`). Upstream's types name the unions, yet its answer check lets any string through "for
forward compatibility" (`packages/core/signature/src/qualification.ts:329-337`), and a verdict
carries the source's text as given. An enum would need an `other` that drops that text, which is
what a trust problem and a gap reason do (CU-SA6-D1). The cost is that Rust code compares text,
with `QualificationProblem::name()` for upstream's spelling.

`holder_name_of` is public at `signers::holder_name_of` and is not re-exported from the crate
root, because upstream's `index.ts` does not export `holderNameOf` (its `signers/self-signed`
exports are `packages/core/signature/src/index.ts:105-110`). CU-SB1 had re-exported it; CU-SA8
dropped that, since nothing outside the crate called it.

`unwritten_objects_to_read` in `epdf-engine`
(`crates/epdf-engine/src/features/signature/analysis/evaluate.rs:109-143`) answers its object
numbers sorted. The catch-up's plan listed that as a deviation. It isn't one: upstream sorts too
(`packages/engine/core/src/signature/analysis/evaluate.ts:151`).

## Coverage

The generators reach 1,264 of the package's 1,314 statements and 295 of its 301 branches. What
they can't reach:

- `cms/engine.ts:13-19`: registering WebCrypto with pkijs when it has no engine. pkijs registers
  `globalThis.crypto` itself when it loads under Node, so the branch never runs there.
- `cms/engine.ts:36-40`: `toHex`, which nothing in the package calls.
- `cms/verify.ts:12`, the `?? []` for a signer without signed attributes: the parse refuses one
  first. And `verify.ts:52`, an error without a `message`: every error the verification path
  throws has one.
- `signers/personal.ts:82-119`: `indexedDbKeyStore`, which needs a browser.
- `trust.ts:64`, `68` and `70-72`: the chain engine's empty `resultMessage` fallback, a missing
  `certificatePath`, and a throwing `verify()`. The engine catches everything itself, and every
  failure it returns carries a message.

The fixture set is `tooling/plugin-conformance/fixtures/signature/fixtures.json`, generated once
by `generate.ts` beside it (the README there says why). It includes three CMS blobs from third-party
signers in `packages/engine/main/test/fixtures`, one of them with the OpenSSL-style
`rsaEncryption` signature algorithm, and 49 chains, up to four CAs deep, that exercise the chain
engine's policy and name-constraint half.

The statement and branch counts above predate the 2026-12-18 catch-up: `vectors/coverage.json`
was not regenerated for the TypeScript it added. On the Rust side, `vectors/rust-coverage.json`,
regenerated at the end of that catch-up, has the vectors reach 887 of the 941 lines llvm-cov maps
in `trust.rs`, 409 of 440 in `qualification.rs`, 297 of 327 in `anchors.rs`, 234 of 241 in
`issuers.rs` and 98 of 100 in `document_verdict.rs`. The crate's own tests reach some of the rest
(the file's `unitOnlyLines`).

## Mutation testing

### The trust files of the 2026-12-18 catch-up

`scripts/mutants.sh -p epdf-signature-core --test-package epdf-signature-core --file
crates/plugins/signature-core/src/<file>` ran over the five files the trust catch-up added or
rewrote most: `trust.rs`, `issuers.rs`, `anchors.rs`, `qualification.rs` and
`document_verdict.rs` (cargo-mutants 27.1.0, 2026-12-22). Of 855 mutants, 138 are unviable. The
first pass caught 629 of the 717 viable ones and timed out on 6, every timeout a loop that no
longer ends. Tests added for the misses catch 52 more, each confirmed by a run with
`--iterate`: four tests in `tests/document_verdict.rs`, the failure-rank case and two lower
bounds in `tests/path_limits.rs`, two tests in `tests/certificate_path.rs`, and unit tests in
`anchors.rs`, `qualification.rs` and `trust.rs`. That leaves 681 caught, 6 timeouts and 30
survivors. 29 of them are equivalent or change nothing a verdict reads; the one not shown to be,
`judge_certificate`'s `offered` filter below, would add a certificate the issuer graph may pass
through, not drop a check. The other files the catch-up changed (`judgement.rs`,
`verdict.rs`, `long_term.rs`, `collect.rs`, `revocation/`) were not in this pass.

`document_verdict.rs`

- `<` to `<=` in `worst_of`: two summaries of equal rank are the same text, or two texts it
  doesn't know, which `shown_summary_of` answers as `"invalid"` either way.

`qualification.rs`

- Deleting the `"invalid"` arm of `summary_rank`: `None` orders below every `Some`, so `invalid`
  is still the worse of any pair.

`trust.rs`

- `TrustPort::trust_anchors` and `TrustPort::qualification` returning `None` (2): their default
  bodies already do.
- `+` to `*` in the `Vec::with_capacity` of `judge_certificate`: capacity only.
- Deleting `gaps` from the struct `unconfigured` builds: the base it spreads,
  `beyond_limits(reason, Vec::new())`, has no gaps either.
- `-` to `/` in the range of `passed_limit_problem`: the one more index it walks is the anchor's,
  whose key is `end` and is skipped.
- `>` to `>=` in the length guard of `policy_holds`: every chain has at least two entries, since
  a signer that is its own anchor is a path of itself twice.
- `&&` to `||` in the filter that builds `offered` in `judge_certificate`: a copy of the signer
  or the anchor joins what the issuer graph may pass through, after the certificate it copies,
  and every path and answer the tests and vectors see is the same. No input we tried tells them
  apart, which is not proof that none does.
- The chain engine's result codes (13): `policy_code` returning `0`, `1` or `-1`, deleting each of
  its six arms, and the `-1` of its fallback, of `build_path`, of `sort` and of `verify` as `1`.
  A code is read only by `problem_of_code`, which names 8, 9, 10, 60 and 97 and otherwise reads
  the message. None of these codes is one of the five, and each comes with its own message.
- pkijs's de-duplication and shortest-path pick in `ChainEngine::sort` (8): since CU-SA2 the
  engine is handed one path the issuer graph laid out, so `build_path` returns at most one path
  and the pick has nothing to choose from. The de-duplicated list only decides which certificate
  is the leaf. The one input we know of where that changes the answer is an anchor that shares the
  signer's TBS but not its bytes (one certificate signed twice under ECDSA), and no fixture has
  one.

### Earlier full pass

These counts predate the 2026-11-18 catch-up and the Task 13.9 catch-up (document timestamps, `CompletionProfile`, the
harness's `pkcs7` fallback for an unknown gate profile) and are stale: the in-diff run over Task 14's changed lines (`4a0b9c126..172f5369d`, 2026-10-27) caught 235 of 239 viable mutants (234 caught, 1 timeout; 13 unviable); the 4 left are equivalent (`.superpowers/sdd/multiplatform-upstream-catchup/task-14.8b-report.md`).

`scripts/mutants.sh -p epdf-signature-core --test-package epdf-signature-core --file <file>`, file by
file over every module but `harness.rs`, catches 1,781 of 1,824 viable mutants (1,777 caught, 4
timeouts; 91 unviable). `verdict.rs` was run again after `validate_signatures` moved to JavaScript
truthiness for `signed`: 57 of 57 caught, 11 more than before the fix. 169 of the caught were killed by cases added for this count, each confirmed
by applying the mutant by hand. Six more sat in code since replaced and are not counted: three in
`integer_from_der`, rewritten to match asn1js (above), and three in `number_text`, which now calls
`epdf_geometry::js::number_to_string`. The same pass fixed four other divergences the new cases
exposed: the OID termination check in `der::read`, the two-digit GeneralizedTime year, the UTCTime
year `padNumber` drops, and the RSA-PSS hash. None of the 43 survivors lets a bad signature or chain
pass.

`cert.rs`

- `AlgId::encode` (3) and `Certificate::subject_key_identifier` (4): nothing in the workspace calls
  either.

`cms.rs`

- The `"cades-b"` arm of `Profile::from_name`: its only caller is the harness, whose fallback is
  `Profile::CadesB`.

`crypto.rs`

- Deleting `!` in `curve_of`: with parameters missing, both versions throw, only with different
  text, and neither text marks the signature `unsupported`.

`der.rs`

- `|` to `^` in `decode_oid`, `context` and `oid` (3): the bits OR'd in never overlap the ones
  already set.
- `-` to `+` and `/` in `decode_oid`'s truncation check (2): `read` now refuses such an OID before
  anything decodes it.
- `||` to `&&` in `integer`: every caller passes a value from 1 to 127.
- `-` to `+` and `/` in `days_from_civil`'s negative-era branch (2): parsed years are 1900 or later.
- `generalized_time` returning `vec![]`, `vec![0]` or `vec![1]` (3): nothing calls it.

`policy.rs`

- `explicit_start` starting at `1` instead of `-1`: it is only read when `explicit` is set, which
  always sets it.
- The `!inhibit_any` guard as `true`: once set, `inhibit_any` never clears, and the pending count
  it would update is never read again.
- `>` to `>=` in the three minimum updates (lines 270, 278 and 290), and `+` to `*` in line 278's
  comparison: they differ only where the value assigned equals the value held.
- `&&` to `||` in the mapping and any-policy countdowns (2): the extra decrements start from `0`
  and go negative until a constraint resets them, or run after the flag is already set.
- `<` to `<=` in the anyPolicy clearing loop: `explicit_start` is always below `slots`.
- The six mutants of the anyPolicy early exit on line 370: slots before `explicit_start` are
  already cleared for anyPolicy, so it is never found there either way, and a found anyPolicy
  implies every other policy is found, so `authConstrPolicies` is empty in both or neither.
- `==` to `!=` on line 387: `userConstrPolicies` is only tested for emptiness, and a one-element
  `authConstrPolicies` is non-empty either way.

`signers.rs`

- `||` to `&&` in `spki_from_jwk`'s RSA check, and the five mutants of the EC coordinate padding:
  WebCrypto always exports `n`, `e` and full-length coordinates, on both sides of the harness.

`trust.rs`

- The self-signed guard in `verify_signature` as `true`: its only call without an issuer is
  already behind the same test.
