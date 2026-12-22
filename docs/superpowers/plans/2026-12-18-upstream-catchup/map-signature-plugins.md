# Port map: signatures, 57832c36e4..401af2f8db (core/signature, core/trust-lists, plugin/signature, viewer, wrappers)

Upstream range `57832c36e4..401af2f8db`. Fork refs (`F:`)
are at the plugins tip as of this plan (`01b647558e`); upstream refs (`U:`)
are at `401af2f8db` unless marked. Read-only research: nothing was built, run or regenerated.
`packages/engine/**` is mapped elsewhere (`map-signature-engine.md`); the two engine items this map needs are
named in Part A section 6.

Upstream touched `packages/core/signature` only with version bumps in `5c27704b47..57832c36e4`, so
`crates/plugins/signature-core` starts this range at parity. The range itself is large: 9,185 added
lines in core/signature, 17,023 in the new core/trust-lists, and about 150 commits across the
signature packages (merge PR #1281 `feature/document-verdict` plus the Adobe trust-list branch).

## Decisions this map asks for

1. core/trust-lists: option C (TS-only, arrives by merge; native apps supply anchors) now, option B
   (reader and checker, host fetches, no Adobe, no relay; 16.5 to 17.5 days) later if a native app
   asks for qualified status. Part B section 2.5. The package has no Rust crate, so the 2026-11-30
   ruling does not require it. The cost: native verdicts never carry `qualification`, and a native app
   gets no EU or AATL trust without its own server.
2. core/signature `server/**` (`pinned-fetch.ts` new, `public-address.ts`, `revocation-route.ts`):
   TS-only, arrives by merge. Part B section 3.3.
3. Signers: `self-signed.ts` and `webcrypto.ts` changes port (1 day); `test-authority.ts` stays
   unported, as `F:crates/plugins/signature-core/README.md` already records. Part B section 4.
4. The merge must bring `packages/core/trust-lists` whatever decision 1 is: the fork's `cloudpdf/server`
   (TypeScript, nothing ported) now depends on `@embedpdf/core-trust-lists`. Part C section 5.

## Combined order and estimate

| Phase | Sub-tasks | Days |
|---|---|---|
| 1. core types | A-S1 (oids, anchors types, `TrustPort` members), B-1 (signers: `country`, `certificate_subject`, `holder_name_of`) | 1.75 |
| 2. core engine | A-S2 (`issuers.rs`), A-S3 (`trust.rs` rewrite, anchors fns) | 6.5 |
| 3. core verdicts | A-S4 (pool, long-term, fill), A-S5 (judgement, verdict; needs B-1 and engine `restrictions[].own`, `PayloadTooLarge`), A-S6 (qualification), A-S7 (document verdict) | 7.75 |
| 4. plugin | C-S1 to C-S4 (model, settings, validation rewrite, vectors) | 3.5 |
| 5. crossings | C-S5 (browser trust ports, also covers B-2), C-S6 (ffi records), C-S7 (viewer-host trust sources, recheck on set) | 4 |
| 6. wrappers | C-S8 Android, C-S9 .NET, C-S10 Apple (Mac host), in parallel | 2.75 work, 1.25 elapsed |
| 7. close | A-S8 (README, mutants, coverage), B-3 (native docs note), C-S11 (Rust viewer check of viewer-chrome) | 2.5 |

Total about 28.75 days of work for option C on trust-lists; with phase 6 in parallel and A-S4/A-S6
beside A-S5, elapsed is about 22 days. Option B adds 16.5 to 17.5 days after phase 3.

Vector commands, all in the dev container: `pnpm --filter @embedpdf/tooling-plugin-conformance run
vectors` (optionally `-- --only core/` or `-- --only plugins/`), then `run vectors:check` and `run
replay:check` (`F:tooling/plugin-conformance/README.md:9-20`, `F:tooling/plugin-conformance/src/cli/generate.ts:5-7`).
The generator imports upstream TS, so the upstream merge of the signature packages has to be in the
tree before any vector sub-task.

## Could not verify (combined; details in each part)

- How a JS trust port reaches the Rust signature plugin in the browser. Part C found
  `F:crates/plugins/signature/src/harness.rs:228-245` reads only `anchors` and `timestampAnchors`, so
  upstream's `trustedCertificates()` gives no anchors there and every verdict reads unknown; whether the
  proxy forwards the extra function members is unchecked.
- pkijs `RelativeDistinguishedNames.isEqual` and NFC/NFD names; ISO time formatting parity; byte parity
  of `name_and_key_of`'s re-encoded TBS (Part A section 6).
- Which existing vector cases change: only a regeneration shows it (Part A section 1 names three causes).
- Whether `der.rs` writes PrintableString (Part B section 6).
- Whether the upstream viewer/main browser tests can run against the Rust bundle (Part C section 9).
- Whether the fork's `cloudpdf/server` mounts `trustListRoute` or the signature routes.
- Day estimates come from line counts and past pace on signature-core, not a trial port.

Parts follow: A (core/signature), B (trust-lists, server, signers), C (plugin, viewer, wrappers).
Sub-task ids in the table above are prefixed with the part letter.

---


# Part A

# Port map: core/signature (trust, anchors, qualification, verdicts), 57832c36e4..401af2f8db into crates/plugins/signature-core

Scope: `packages/core/signature/src/{anchors,cms/oids,collect,document-verdict,index,issuers,judgement,long-term,qualification,revocation/fill,revocation/pool,trust,verdict}.ts` and their tests. `src/server/**` and `src/signers/**` are mapped elsewhere (Part B); where this part leans on them it says so.

Refs: `U:` is upstream at `401af2f8db` (paths under `packages/core/signature/`), `F:` is the fork tree at the plugins tip as of this plan (`01b647558e`). Paths under `F:src/` are `crates/plugins/signature-core/src/`. Read-only research: nothing was built or run.

Upstream did not touch `packages/core/signature` between `5c27704b47` and `57832c36e4` (only `chore: version packages` commits a489b723a3, d38c689499), so the fork's port is at the starting point of this range.

Commits in scope (oldest last, grouped): signer name and verdict facts (0b7ab85776, 22cf343c7a, b98fb684e6); anchors with uses and sources (75f625bc03, 44a8caaae8, ce9182af10, c18e912bd3, 129760816a, bdf38da29d, 75149ffc5d); document verdict (88b2b0fe7f, eb88b07b57); trust request carries time kind and check (78dbe0bedc / eb3b44fd49); path search limits (74360aa10d, c7c6a8d5e8); restrictions and candidates (bc2e229451, c7e97994a7, 20237d4e53, dde2f505b2, c4439c12d8); certification use (20237d4e53, d62ac28730); final revision coverage (226683a1bb); qualification (c71faf35be, 81068de965, 538ddae513, a2205f4dba, 605f057673); earlier revisions proven by timestamped signatures (f764f12d90); opt-in revocation (2bbbee8cd9, mostly plugin).

---

## 1. What changes in shape

The trust model goes from "a list of DER anchors" to "anchors that say what they may vouch for, where they come from and within which limits, plus sources that couldn't answer". Every verdict gains `trustProblem`, `trustedThrough`, `trustGaps`, `path`, `revocationAnswered`, `qualification`; a signature verdict gains `signerName`, `persistedSummary`, `invalidationPredicted`, `shownSummary`. A whole-document verdict is new. Path building keeps pkijs's `CertificateChainValidationEngine` for the final check but finds issuers with its own indexed, bounded graph (`U:src/issuers.ts`).

Three behaviour changes that move existing vectors (so `vectors:check` will be stale for `core/signature-trust.json`, `signature-document.json`, `signature-long-term.json` before any new case is added):

1. A port that throws or rejects no longer rejects the validation; it is a gap (`U:src/anchors.ts:390-399`, `failed`). Fork vector `trust-anchors-reject` ("A port whose anchors() rejects rejects the validation", `F:tooling/plugin-conformance/src/suites/signature-core.ts:719-720`) flips to `unknown` with problem `source-unavailable`.
2. A signer whose certificate is not made for signing is `untrusted` with `not-for-signing` (`U:src/trust.ts:363-382`). Any fixture leaf without digitalSignature/nonRepudiation or with an EKU outside `SIGNING_PURPOSES` changes verdict.
3. `revoked` makes a summary `invalid` whether or not the path vouched for the signer (`U:src/verdict.ts`, `summaryWith`; old code required `trust === 'trusted'`, `F:src/verdict.rs:111-112`).

Also every verdict JSON grows members, so every `signature-document.json` case that prints a verdict changes.

---

## 2. Existing Rust at F

- `F:src/trust.rs:28-42` `pub trait TrustPort { fn anchors(&self) -> Promise<Vec<Vec<u8>>>; fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> { None } fn is_set(&self) -> bool { true } }`.
- `F:src/trust.rs:46-100` `ValidationTime { Now, Timestamp { stamped_at } }` with `from_json`, `to_json` (already `appliedValidationTime`), `time()`, `name()`.
- `F:src/trust.rs:122-170` `TrustVerdict { status, reason, path, without_issuer }`.
- `F:src/trust.rs:180-210` `validate_chain`, `validate_chain_among(cms, trust, at, known)`; `:217-279` `validate_timestamp_authority(token, certificates, trust, at, gen_time)`; `:294-365` `validate_path(target, candidates, anchors: &[Vec<u8>], at)`; `:372-393` `first_without_issuer`; `:406-720` `ChainEngine` (pkijs engine port) with its own `IssuerGraph` (`:419-433`) and a `PERF` note (`:424-431`) that the graph is cubic in pool size because it scans lists instead of a map. Upstream's new `issuers.ts` is the fix that note asks for.
- `F:src/cert.rs:68-80` `Name::is_equal` (pkijs `isEqual` over `string_prep`, `:83-98`). No Unicode normalisation.
- `F:src/judgement.rs:106-119` `Judgement`, `:157` `judge(readings, trust, pool, requested)`, `:482` `judge_token`, `:560` `judgement_members` (verdict JSON).
- `F:src/verdict.rs:76-160` `validate_signatures(doc, ValidateOptions) -> Result<Value, Error>` (verdicts as JSON), `:180` `modifications_of(doc, ...)`.
- `F:src/long_term.rs:17-21` `ProvenTime { gen_time, path, authority_certificate }`, `:90` `long_term_verdict`.
- `F:src/revocation/pool.rs:42` `ValidationPool`, `:147` `read_validation_pool(doc)`, `:189` `path_revocation`.
- `F:src/collect.rs:54` `add_validation_info`, `:233` `failure_of`.
- `F:src/harness.rs:337-360` `ScriptedTrust` (anchors, timestampAnchors as `$fn` callbacks) and `trust_port`.
- Consumers of `TrustPort` outside the crate: `F:crates/plugins/signature/src/ffi/ports.rs:171-200` (`ForeignTrust`, `SlotTrust`), `F:crates/plugins/signature/src/harness.rs:237`, `F:crates/plugins/signature/src/write/validation_info.rs:37`, tests `F:crates/plugins/signature/tests/{behavior.rs:567,validation_engine.rs:30,ffi_settings.rs:82}`. All keep compiling if the new trait members have defaults.
- `F:crates/plugins/signature-core/Cargo.toml`: no `unicode-normalization`, no `indexmap`.

Tests: vectors are hand-written scenarios in `F:tooling/plugin-conformance/src/suites/signature-core.ts` (2082 lines; suites listed at `:2028-2080`), replayed by `F:crates/plugins/signature-core/tests/conformance.rs` (one `#[test]` per file). Upstream vitest names are not carried 1:1; a ported test becomes one or more `scenario(...)` cases named `<suite>-<slug>`, or a function case for synchronous functions. Tests that count calls through `vi.spyOn` (path-limits, unsaved-edits analysis counts) do not fit vectors and become Rust integration tests with counters.

---

## 3. Upstream file by file

### 3.1 `anchors.ts` (new, 411 lines) → new `F:src/anchors.rs`

Types (all `#[derive(Clone, Debug, PartialEq)]`, JSON camelCase on the wire):

```rust
pub enum TrustUse { Signatures, Certification, Timestamps }          // U:src/anchors.ts:26
pub struct FromAList { pub publisher_checked: bool, pub issued_at: String, pub refreshed_at: String } // :29
pub enum TrustSource {                                                 // :54-68
    App { name: String },
    EuTrustedList { name, country, provider, service, service_type: String, from: FromAList },
    AdobeApproved { name: String, from: FromAList },
    AdobeEu { name: String, country: Option<String>, from: FromAList },
    TrustList { name: String, list: String },
    Other { name: String },
}
impl TrustSource { pub fn name(&self) -> &str; pub fn kind(&self) -> &'static str; pub fn to_json/from_json }
pub struct TrustAnchor {                                               // :70-98
    pub certificate: Vec<u8>, pub uses: Vec<TrustUse>, pub source: TrustSource,
    pub signers: Option<Vec<Vec<u8>>>, pub policies: Option<Vec<String>>,
    pub policies_on: Option<PoliciesOn /* Path | Signer, default Path */>,
    pub periods: Option<Vec<Period { from: String, until: Option<String> }>>,
}
pub type TrustRestriction = TrustAnchor;                               // :100
pub struct TrustRequest {                                              // :103-129
    pub r#use: TrustUse, pub at: String /* ISO */, pub at_kind: AtKind /* Now | Timestamp */,
    pub check: TrustCheck, pub certificate: Vec<u8>, pub candidates: Vec<Vec<u8>>,
}
pub struct TrustAnchors { pub anchors: Vec<TrustAnchor>, pub missing: Vec<TrustSourceGap>,
    pub candidates: Option<Vec<Vec<u8>>>, pub restrictions: Option<Vec<TrustRestriction>> } // :131
pub struct TrustSourceGap { pub source: TrustSource, pub reason: GapReason, pub detail: Option<String> } // :152
pub enum GapReason { NotLoaded, OutOfDate, NotAuthentic, NotUnderstood, Other }  // kebab-case
pub enum TrustProblem { NoneConfigured, SourceUnavailable, SourceOutOfDate, NoPath, OutsideDates,
    OutsideLimits, NotForSigning, NotForTimestamping, Other }                      // :179, kebab-case
pub struct TrustedCertificate { pub certificate: Vec<u8>, pub uses: Option<Vec<TrustUse>>,
    pub signers: Option<Vec<Vec<u8>>>, pub name: Option<String> }               // :191
pub(crate) struct PortAnswer { pub answer: TrustAnchors, pub unconfigured: Option<String> } // :300
```

`TrustCheck`: upstream passes one fresh `{}` per `validateSignatures` / `addValidationInfo` call and compares by identity (`'every request of one check carries the same object, and the next check another'`, `U:test/anchors.test.ts:1548`). Rust: `#[derive(Clone, PartialEq, Eq, Hash)] pub struct TrustCheck(Rc<()>)` compared with `Rc::ptr_eq`, plus `pub fn id(&self) -> u64` (a process counter) for FFI hosts, which cannot hold an `Rc`.

Functions:

- `pub fn trusted_certificates(entries: Vec<TrustedCertificate>) -> Result<Rc<dyn TrustPort>, Error>` (`U:src/anchors.ts:216-252`). Default uses `EVERY_USE = [signatures, certification, timestamps]` (`:203`); unnamed is `'a certificate without a name'` (`:205`); name falls back to `holderNameOf` (Part B's `self-signed.ts` port; must land first or together). Error verbatim: InvalidArg `` `trustedCertificates(): entry ${index} holds no certificate that can be read: ${message}` `` with `details: { field: 'certificate', index }`. The port answers `anchors() = []`, `timestampAnchors() = []`, `trustAnchors() = { anchors, missing: [] }`.
- `pub fn combine_trust(ports: Vec<Rc<dyn TrustPort>>) -> Rc<dyn TrustPort>` (`:260-298`). All ports unconfigured: answer carries an internal unconfigured marker with the first port's text or `'no trust anchors configured'`. Otherwise concatenates anchors, missing, candidates, restrictions in port order. `qualification` present only when at least one port has it, then `agreed_qualification` over the non-null answers. In Rust the hidden `[unconfigured]` symbol becomes a `pub(crate)` field on `TrustAnchors` (`unconfigured: Option<String>`, skipped in JSON).
- `pub(crate) async fn anchors_for(trust: &Rc<dyn TrustPort>, request: &TrustRequest) -> PortAnswer` (`:314-335`): `trust_anchors` when the port has it, rejection is `failed("trustAnchors()", e)`; else `certificate_anchors_for`.
- `pub(crate) async fn qualification_for(trust, request: &QualificationRequest) -> Option<QualificationAnswer>` (`:337-358`). Texts: `` `qualification() answered for ${String(answer?.use)}` `` and `'qualification() returned a malformed or inconsistent answer'`; a rejection's message otherwise. Both through `failed_qualification`.
- `pub(crate) async fn certificate_anchors_for(trust, use) -> PortAnswer` (`:360-388`). Member names `'timestampAnchors()'`, `'anchors()'`; unconfigured texts `'no timestamp anchors configured'`, `'no trust anchors configured'`. A port with `timestamp_anchors` gives `uses: [use]`, otherwise `EVERY_USE`. Source `{ kind: 'app', name: holderNameOf(der) ?? UNNAMED }`.
- `fn failed(member, error) -> PortAnswer` (`:390-399`): gap `{ source: { kind: 'app', name: member }, reason: 'not-loaded', detail: message }`.

### 3.2 `TrustPort` (in `trust.ts:40-73`) → `F:src/trust.rs:28-42`, extended

What the trait must gain (defaults keep every existing implementor compiling):

```rust
pub trait TrustPort {
    fn anchors(&self) -> Promise<Vec<Vec<u8>>>;
    fn timestamp_anchors(&self) -> Option<Promise<Vec<Vec<u8>>>> { None }
    fn is_set(&self) -> bool { true }
    /// `trustAnchors?(request)`: anchors with uses, source and limits, the
    /// candidates and restrictions the source names, and its gaps. When
    /// present it is asked instead of `anchors()`/`timestamp_anchors()`.
    fn trust_anchors(&self, request: &TrustRequest) -> Option<Promise<TrustAnchors>> { None }
    /// `qualification?(request)`: the EU qualified-status answer.
    fn qualification(&self, request: &QualificationRequest) -> Option<Promise<QualificationAnswer>> { None }
}
```

Item by item: the time source is `TrustRequest.at` (ISO) plus `at_kind` (`now` or `timestamp`, from 78dbe0bedc "tell a trust port how its time was set and which check asks"); "which check asks" is `TrustRequest.check`; purpose is `TrustRequest.use` (`signatures`, `certification`, `timestamps`); candidates go both ways (request `candidates` = every other certificate at hand; answer `candidates` = certificates the source names for paths without trusting them); restrictions are `TrustAnchors.restrictions`; the qualified-status source is `qualification()`. `TrustRequest.certificate` is the DER of the certificate judged. A host port must be async (both members return promises), which the FFI `SignatureTrust` (`F:crates/plugins/signature/src/ffi/ports.rs:171-180`, synchronous `anchors()`) is not; that is the plugin/wrapper part's change.

Malformed answers: TS reads `answer?.anchors ?? []` etc. Rust receives typed values from Rust ports; the JSON decode for the harness and FFI must apply the same defaults, and for `qualification` the shape check `is_qualification_answer` (3.4) runs on the decoded `Value` before typing, so a malformed host answer is a gap, never an error (`'a source that answers with the wrong shape is a gap, never a rejection'`, `U:test/qualification.test.ts:405`).

### 3.3 `trust.ts` (980-line diff) → `F:src/trust.rs` (rewrite of the top half), engine kept

New and changed items:

- `TrustVerdict` (`U:src/trust.ts:115-133`) gains `problem: Option<TrustProblem>`, `trusted_through: Option<TrustSource>`, `gaps: Vec<TrustSourceGap>`. JSON from `validate_chain` always has `gaps` (`:186-199`); `withoutIssuer` only when no path held.
- `pub struct HeldPath { pub path: Vec<Vec<u8>>, pub asked: Option<Vec<Vec<u8>>>, pub source: TrustSource }` (`:135-146`).
- `pub struct ChainJudgement { status, reason: Option<String>, path: Option<Vec<Vec<u8>>>, without_issuer: Option<Vec<u8>>, problem: Option<TrustProblem>, trusted_through: Option<TrustSource>, gaps: Vec<TrustSourceGap>, paths: Vec<HeldPath> }` (`:148-174`).
- `validate_chain(cms, trust, at) -> Result<TrustVerdict, Error>` (`:176-201`) over `validate_chain_among(cms, trust, at, known: &[Certificate], checks: &SignatureChecks, trust_check: &TrustCheck, use: TrustUse) -> Result<ChainJudgement, Error>` (`:203-252`). Parse failure: for a port without `trust_anchors`, ask `certificate_anchors_for` first so unconfigured/unavailable still win, then `refused(Other, parse message, [])`.
- `validate_timestamp_authority(input: TimestampAuthorityInput) -> ChainJudgement` (`:254-302`), struct input `{ token, certificates, trust, trust_check: Option<TrustCheck>, at: Option<ValidationTime>, gen_time: f64, checks: Option<&SignatureChecks> }`. Refusals verbatim, in order: `'the token is dated after the proof that covers it'` (problem `outside-dates`, only when `at` is a timestamp and `gen_time > time(at)`); the four `timestampingPurposeProblem` texts unchanged (`:328-361`, already at `F:src/trust.rs:87-112`) with problem `not-for-timestamping`; `"the token is dated outside its authority certificate's validity"` (`outside-dates`).
- `pub fn time_of(at) -> f64` and `applied_validation_time` (`:304-318`) exist as `ValidationTime::time` / `to_json`.
- New `signing_purpose_problem(cert) -> Option<&'static str>` (`:363-382`), constants `SIGNING_PURPOSES = [documentSigning, adobeAuthenticDocuments, microsoftDocumentSigning, emailProtection, anyExtendedKeyUsage]` (`:351-357`). Texts: `"the signer's certificate has a key usage that doesn't allow signing"` (keyUsage present and its first byte `& 0xc0 == 0`, or empty/unreadable) and `"the signer's certificate has an extended key usage that doesn't include signing documents"`. Problem `not-for-signing`.
- `FAILURE_RANK` (`:384-394`): `none-configured 0, source-unavailable 0, source-out-of-date 0, no-path 1, other 2, not-for-signing 2, not-for-timestamping 2, outside-dates 3, outside-limits 4`.
- `judge_certificate(input: JudgeInput) -> Result<ChainJudgement, Error>` (`:416-613`), the core. Order: drop target from candidates (`others_than`, dedupe by DER); `> MAX_OFFERED_CERTIFICATES` gives `beyond_limits` with `` `more than ${MAX_OFFERED_CERTIFICATES} certificates are offered for its path: too many to check` `` before the port is asked; ask `anchors_for` with `{ use, at: ISO, atKind, check, certificate, candidates }`; unconfigured wins; gaps start as `missing`; add answer `candidates` (readable only) and recheck the limit; read anchors and restrictions, each unreadable one a gap with detail `` `an anchor is not a certificate that can be read: ${msg}` `` or `` `a certificate it limits paths through can't be read: ${msg}` `` (reason `not-understood`); index by public key (`by_public_key`, hex of the SPKI bit string, `:799-820`); `OfferedCertificates` over supplied anchors + passable; `reached_from(target)`; issuers sorted by `derOrder` (already ported as `F:src/cms.rs:247` `der_order`); for each anchor that is the target or reached: `attempt_path` memoised by anchor DER hex; `limit_problem` then `passed_limit_problem`; when `stamped_at` is given (timestamps) recheck at issuance against the record with the same DER; outside gives `outside-limits`. `SearchLimitReached` anywhere gives `beyond_limits(message, distinct_gaps(gaps))`. Then: a held path plus a refusal gives `refused(..., paths)`; a held path gives trusted, `trusted_through = paths[0].source`, `withoutIssuer = target` when any held path has `asked: None`. No path: worst failure by rank; orphan via `first_without_issuer` only when the worst is `no-path` or none; refusal wins (keeps `withoutIssuer` unless use is `timestamps`); gaps give `unavailable`; else untrusted with reason: the direct attempt's reason when there is an orphan and the target itself was an anchor that failed, else `` `no certificate was found that issued "${nameOf(orphan)}"` ``, else the worst reason, else `'the certificate does not lead to one you trust'`.
- `unavailable(missing)` (`:615-629`): reason `` `nothing that answered vouches for it, and ${gaps.map(gapInWords).join('; ')}` `` with `gapInWords` = `` `"${name}" could not answer (${reason}${detail ? `: ${detail}` : ''})` `` (`:897-900`); problem `source-out-of-date` only when every gap is `out-of-date`.
- `pub(crate) fn beyond_limits(reason, gaps) -> ChainJudgement` (`:631-634`, status unknown, problem `other`); `unconfigured` (`:636-649`, problem `none-configured`); `refused` (`:651-671`).
- `attempt_path` (`:673-727`). A target that is itself the anchor: for signers it must have signed itself, else `` `"${nameOf(target)}" is trusted without the certificate that issued it, so nobody could say whether it was withdrawn: trust its issuer, with this certificate as its signer` `` (`no-path`); dates: `` `the ${signer ? "signer's" : "authority's"} certificate is not valid at the time it is judged` `` (`outside-dates`); a timestamp authority gives path `[der]`, `asked` from `asked_as_it_is` (`:729-744`); a self-signed signer gives path `[der, der]`, asked `[der, der]`. This replaces the fork's anchor-equals-target shortcut in `F:src/trust.rs:252-261`.
- `limit_problem(anchor, chain, use, at)` (`:746-775`), texts verbatim with `source = "\"" + anchor.source.name + "\""`: `` `${source} is not trusted for ${use}` ``; `` `${source} vouches only for the certificates it names, and "${nameOf(signer)}" is not one of them` ``; `` `"${nameOf(signer)}" was not issued under a policy ${source} accepts` ``; `` `${source} did not count at ${at.toISOString()}` ``. `at.toISOString()` needs the JS ISO form with milliseconds (`epdf_kernel` or `der::iso_from_date`, check which exists).
- `passed_limit_problem(listed_by_key, chain, use, at)` (`:777-797`): for each certificate on the chain before the end whose key differs from the end's and is listed, `limit_problem` with the chain prefix up to it.
- `policy_holds(policies, on, chain)` (`:828-843`), `ANY_POLICY = "2.5.29.32.0"` (`:822`); `policies_of` reads `certificatePolicies` (new OID, 3.9). `within(period, at)`: `from <= at < until`, `until: None` is infinity (`:853-858`); `Date.parse` semantics on `from`/`until` (ISO only in practice).
- `problem_of_code(code, message)` (`:902-915`): `8` gives `outside-dates`; `9, 10, 60, 97` give `no-path`; a message containing `'No valid certificate paths'` gives `no-path`; else `other`. The fork's `ChainEngine::verify` returns `Result<_, String>` (`F:src/trust.rs:715`); it must return the pkijs result code too.
- `validate_path(target, anchor, next: &HashMap<id, id>, at) -> Attempt` (`:917-964`): the engine gets `certs: [...between, target]`, `trustedCerts: [anchor]`, and a `findIssuer` that answers only `next[certificate]`. The fork's engine already accepts a substituted `find_issuer` (`F:src/trust.rs:479-490`); the change is that the graph comes from `issuers.rs` and is shared across anchors, and the engine sees one anchor at a time. Error text `'the validated path does not begin with the certificate that signed'` unchanged. Missing engine message fallback `` `chain validation code ${resultCode}` ``.
- `pub async fn validate_certificate_path(certificate: &[u8], anchor: &[u8], intermediates: &[Vec<u8>], at: &str) -> Result<Option<Vec<Vec<u8>>>, Error>` (`:966-1006`), exported, used by trust-lists qualification. `None` when `!is_qualification_time(at)` or any input unreadable; DER equal gives `[certificate]`; more than 1000 intermediates throws `SearchLimitReached` with `` `more than ${MAX_OFFERED_CERTIFICATES} intermediate certificates` `` (TS throws; Rust returns `Err`).
- `name_and_key_of(cert) -> Certificate` (`:1008-1040`): a synthetic self-issued CA certificate with the listed certificate's subject and key, validity 1950-01-01 to 9999-12-31T23:59:59Z, `basicConstraints cA` critical, its SKI copied, TBS re-encoded. The fork has a TBS writer in `F:src/signers.rs` (self-signed certificate DER); reuse it. Validity times must encode as pkijs would (UTCTime for 1950, GeneralizedTime for 9999, per the README rule `F:crates/plugins/signature-core/README.md` "cms/time.ts picks UTCTime for 1950 to 2049"; here pkijs `Time({type: 1})` forces GeneralizedTime for both, so check).
- `first_without_issuer` (`:1042-1057`) now uses `OfferedCertificates::named` (index) and `same_name`; semantics match `F:src/trust.rs:372-393`.

### 3.4 `qualification.ts` (new, 488 lines) → new `F:src/qualification.rs`

Types (`U:src/qualification.ts:11-179`), serde kebab-case enums, camelCase structs:

```rust
pub enum QualifiedStatus { Qualified, NotQualified, Unknown }
pub enum QualificationProblem { NotListed, NotGranted, NotAQualifiedCertificate, DeviceNotQualified,
    SignatureInvalid, SignatureNotChecked, RevocationNotChecked, SourceUnavailable, SourceOutOfDate,
    ListInconsistent, ProviderNameDiffers, ListNotUnderstood, CertificateInconsistent, KindsConflict,
    TimesDisagree, SourcesDisagree, Other }
pub enum QualificationWarning { ServiceListedTwice, SeveralTypes, KindUnknown, Other }
pub struct QualifiedFor { at: String, for_signatures, for_seals, for_websites: QualifiedStatus }
pub struct CertificateQualification { for_signatures, for_seals, for_websites, when_judged: QualifiedFor, when_issued: QualifiedFor, services: Vec<TrustSource> }
pub struct SignatureQualification { signature: QualifiedStatus, kind: Option<SealOrSignature>, certificate: CertificateQualification, device: Option<QualifiedStatus>, problem: Option<QualificationProblem>, warnings, gaps }
pub struct AuthorityAt { at: String, authority: QualifiedStatus }
pub struct TimestampQualification { timestamp, authority: QualifiedStatus, when_judged, when_stamped: AuthorityAt, services, problem, warnings, gaps }
pub struct QualificationRequest { base: TrustRequest /* use is Signatures or Timestamps */, stamped_at: Option<String> }
pub enum QualificationAnswer { Signatures(SignerQualificationAnswer), Timestamps(AuthorityQualificationAnswer) } // tag "use"
```

Problem and warning strings stay open on the wire (`problem: string` in the shape check, `U:src/qualification.ts:334-336`), so decode unknown strings to `Other`? No: TS passes them through unchanged. Keep `problem` and `warnings` as `String` in the answer types and only type them where core produces them, or a `#[serde(other)]`-free enum with an `Unknown(String)` arm. Decision for the implementer; the vectors will show passthrough.

Functions:

- `signature_qualification_of(answer, summaries: [Summary; 2], revocation) -> SignatureQualification` (`:196-239`), `SUMMARY_RANK invalid 0, indeterminate 1, valid-untrusted 2, valid 3` (`:183-188`). Decision ladder: worst invalid gives `not-qualified`/`signature-invalid`; no qualified kind gives `unknown` with `answer.problem ?? other` when either kind is unknown, else `not-qualified` with `answer.problem ?? not-a-qualified-certificate`; device `not-qualified` gives `device-not-qualified`; device not `qualified` gives `unknown`; worst not `valid` gives `signature-not-checked`; revocation `good` gives `qualified`, else `revocation-not-checked`.
- `timestamp_qualification_of(answer, summary, revocation)` (`:241-276`), same ladder for authorities (`not-granted` default).
- `pub fn is_qualification_time(value: &Value) -> bool` (`:278-286`): regex `^(\d{4}-\d{2}-\d{2})(?:T\d{2}:\d{2}(?::\d{2}(?:\.\d+)?)?(?:Z|[+-]\d{2}:?\d{2}))?$`, `Date.parse` finite, and the date part round-trips through `toISOString().slice(0, 10)`. Needs a `Date.parse` equivalent for these forms; the fork has `crate::der::date_from_iso` (`F:src/trust.rs:88`), check it covers offsets without a colon. The crate has no `regex` dependency; hand-write the matcher.
- `is_qualification_answer(answer: &Value, use) -> bool` (`:314-328`) with `has_qualification_shape` (`:330-360`): object checks, at most one kind `qualified` per triple, and `consistent(status, first, second)` = `status == unknown || (status == first && status == second)`.
- `failed_qualification(request, detail)` (`:362-373`): gap `{ source: { kind: 'app', name: 'qualification()' }, reason: 'not-loaded', detail }`, problem `source-unavailable`.
- `unknown_qualification(request, problem, gaps, issued_at)` (`:375-419`).
- `agreed_qualification(request, answers)` (`:421-462`): drop `source-unavailable`/`source-out-of-date` answers from deciding; none left gives the single answer or `unknown` with `source-out-of-date` when every gap is out of date else `source-unavailable`; differing `decision_of` gives `sources-disagree`; else first answer with merged distinct services, warnings (first-seen order, `Set`), all gaps. `decision_of` (`:464-478`) compares `Date.parse(at)` numbers, so `2026-01-01T00:00:00Z` and `2026-01-01T01:00:00+01:00` agree (`'equivalent decisions agree across property order and time offsets'`, `U:test/qualification.test.ts:301`). `distinct_sources` dedupes by `JSON.stringify(source)`, which depends on property order; in Rust serialise with a fixed member order equal to the TS object literal order of the source, or dedupe by the decoded `Value` with `preserve_order` (the crate enables it).

### 3.5 `issuers.ts` (new, 375 lines) → new `F:src/issuers.rs` (replaces `F:src/trust.rs:419-575`)

- `pub const MAX_OFFERED_CERTIFICATES: usize = 1000;` (`U:src/issuers.ts:19`), `MAX_ISSUER_CANDIDATES = 50` (`:27`), `MAX_SIGNATURE_CHECKS = 1000` (`:34`).
- `pub struct SearchLimitReached(pub String)` (`:37`), carried as an `Err` through the graph code.
- `pub struct SignatureChecks { results: RefCell<HashMap<(String, String), bool>>, made: Cell<usize> }` with `pub fn signed_by(&self, certificate: &Certificate, issuer: &Certificate) -> Result<bool, SearchLimitReached>` (`:44-71`). Key is `derKey(cert):keyOf(issuer)` (DER hex and SPKI hex). Text: `` `more than ${MAX_SIGNATURE_CHECKS} certificate signatures would have to be checked: too many to check` ``. One instance per `ValidationPool` (`U:src/revocation/pool.ts:32`) so all signatures of one document share it. TS memoises a `Promise`; Rust verification is synchronous (`crypto.rs`), so a plain `bool`.
- `pub struct OfferedCertificates` (`:73-157`): `by_subject: HashMap<String, Vec<id>>` keyed by `name_key`, `by_key_identifier: HashMap<hex, Vec<id>>`, `anchors: HashSet<id>`. Methods `named(name)`, `reached_from(cert) -> IndexSet<id>` (breadth by issuer name), `could_have_issued(cert)` (AKI `authorityCertIssuer` present gives none; candidates by name and by AKI key id, deduped, sorted by DER order, filtered by SKI matching AKI when both present; from-file count over 50 throws `` `more than ${MAX_ISSUER_CANDIDATES} certificates could have issued "${nameOf(certificate)}": too many to check` ``), `named_as_issuer_of(cert)`.
- `pub struct IssuerGraph` with `pub fn of(target, offered, checks) -> Result<IssuerGraph, SearchLimitReached>` (`:176-204`), `pub fn path_to(target, anchor) -> HashMap<id, id>` (`:206-225`), breadth-first `steps_to(anchor)` seeded by every certificate with the anchor's TBS (`:227-243`).
- `signed_itself(cert, checks)` (`:245-257`): `same_name(issuer, subject) && checks.signed_by(cert, cert)`.
- `same_name(a, b)` (`:259-264`) and `name_key(name)` (`:290-305`): JSON of `[type, 'text', NFC(stringPrep(value))]` for the 12 string kinds (`TEXT_KINDS`, `:270-285`), else `[type, 'bytes', hex(valueBeforeDecode)]`. New dependency: `unicode-normalization` (for `.nfc()`). `F:src/cert.rs:68-80` `Name::is_equal` stays for the engine's own name checks; see "could not verify" for whether pkijs's `isEqual` treats NFC and NFD as equal.
- `name_of(cert)` (`:266-268`): `'a certificate without a common name'` fallback, already `F:src/trust.rs:395-400`.
- `key_identifier_of`, `authority_of` (`:331-354`), `same_tbs` (`:356-369`).

Arena: certificates are compared by identity in TS (`WeakMap` caches, `Set<pkijs.Certificate>`). The fork already models identity as positions in a `pool: Vec<Certificate>` (`F:src/trust.rs:404-417`). Keep that: `issuers.rs` works over `&[Certificate]` and `usize` ids.

### 3.6 `judgement.ts` (447-line diff) → `F:src/judgement.rs`

- `Judgement` (`U:src/judgement.ts:335-364`) gains `trust_problem: Option<TrustProblem>`, `trusted_through: Option<TrustSource>`, `trust_gaps: Vec<TrustSourceGap>`, `held: Vec<HeldPath>`, `revocation_answered: bool`, `timestamp_held: Vec<HeldPath>`. `Reading` gains `certification: bool`. `JudgedToken` gains `revocation_checked: bool`, `held: Vec<HeldPath>`. `ProvenTime` gains `revocation_checked: bool`, `held: Vec<AskedPath>` (`U:src/long-term.ts:64-76`).
- `judge(readings, trust, pool, requested, trust_check: &TrustCheck)` (`:71-214`). One loop newest revision first over all readings (document timestamps and signatures together). A proof covers a signature only when it is in a later revision and its `prefix` (`byteRange[1]` of a whole-file-from-0 range) is at least the signature's end `byteRange[2] + byteRange[3]`. Document timestamps push a proof when `byteRange[0] === 0`. A signature's own timestamp pushes a proof when `provesRevision` holds (f764f12d90).
- `pool.store_limit` set: `beyond_limits(store_limit)` for the signer and both timestamp kinds, revocation reason is the store limit text.
- `validate_chain_among(..., pool.checks, trust_check, if reading.certification { Certification } else { Signatures })`.
- `proves_revision(reading, judgement, time, pool)` (`:216-255`): valid integrity and cryptography; digest not sha1 and some ESS binding v2 with algorithm not sha1; a timestamp whose time is revocation-checked and not in the future; trusted and `good`; then every row of `paths_revocation(..., 'file')` good for the signer and for the clock.
- `NO_ISSUER` unchanged: `'the signer is not trusted, so there is no issuer to check an answer against'` (`:257`).
- `revocation_of(result, at)` (`:264-286`): text when nobody could be asked: `` `"${name}" is trusted as it is, and the certificate that issued it isn't at hand, so nobody was asked whether it was withdrawn` `` (`name` = common name or `'a certificate without a name'`).
- `certifies_as_sealed(snapshot, signature, analysis)` (`:440-457`, d62ac28730): last revision uses `catalogCertification && docMdp !== null`; earlier revision asks `analysis(signature).restrictions.some(a => a.source === 'docmdp' && a.own)`; failure falls through to `docMdp !== null`. Depends on the engine's `ChangeAnalysis.restrictions[].own` (engine part; check `F:crates/epdf-engine` carries `own`).
- `read(doc, snapshot, signature, pool, analysis: SealedAnalysis)` (`:397-438`) gains the analysis callback; `validateWithPool` memoises one analysis per `(index, basis)`.
- `judge_token(check, trust, covered: Option<&ProvenTime>, pool, trust_check, certificates)` (`:542-657`): authority text when untrusted stays `'the authority is not trusted, so there is no issuer to check an answer against'` (store limit text wins). `revocationChecked = revocation == good && covered.map_or(true, |c| c.revocation_checked)`. New `qualification` member via `authority_qualification` (`:659-686`), request `{ use: 'timestamps', at, atKind, check, certificate: authority, candidates: token certs + signature certs + pool certs minus authority, stampedAt: genTime ISO }`.

### 3.7 `verdict.ts` (313-line diff) → `F:src/verdict.rs`

- `TimestampFacts` JSON gains `trustProblem`, `trustedThrough`, `trustGaps`, `path`, `revocationAnswered`, `qualification` (`U:src/verdict.ts:56-101`). `SignatureVerdict` JSON gains `trustProblem`, `trustedThrough`, `trustGaps`, `path`, `signerName`, `revocationAnswered`, `persistedSummary`, `invalidationPredicted`, `shownSummary`, `qualification` (`:130-241`). Member order must follow the TS object literal (`verdicts.push({...})`, `:375-410`) because vectors compare JSON with `preserve_order`; `F:src/judgement.rs:560` `judgement_members` writes the trust members and needs the new ones in that order.
- `pub async fn validate_with_pool(doc, options, proposed: Option<ValidationPool>, check: Option<&dyn Fn(&Reading, &LongTermFindings) -> Result<(), Error>>) -> Result<Value, Error>` (`:283-414`); `validate_signatures` calls it with `None`, `None`. Revocation filling now also requires `pool.store_limit.is_none()`.
- `summary_with(changes)` closure; `persisted` analysis only when `modifications.basis == 'working-copy'`; `invalidationPredicted = summary == invalid && persisted != invalid`; `shownSummary = shown_summary_of(summary, persisted)`.
- `signerName = holderNameOf(signerCertificate)` (Part B's port of `self-signed.ts`).
- `signer_qualification(...)` (`:416-451`): only when the port has `qualification`, the reading is not a document timestamp and parsed; request `{ use: 'signatures', at: timeOf(validationTime) ISO, atKind, check, certificate: signer DER, candidates: CMS certs + pool certs minus signer, stampedAt: null }`; revocation passed as `unknown` when `reliesOn` exists and is not revocation-checked.
- `verify_timestamp_token` (`:453-473`) now calls `judge_token(check, trust, None, pool, &TrustCheck::new())`.
- `modifications_of(snapshot, signature, until, analysis_of)` (`:475-...`) drops `doc`.

### 3.8 `document-verdict.ts` (new, 154 lines) → new `F:src/document_verdict.rs`

- `pub fn shown_summary_of(summary: &str, persisted: &str) -> &'static str` (`U:src/document-verdict.ts:31-36`): `WORST_FIRST = [invalid, indeterminate, valid-untrusted, valid]` (`:13`).
- `pub fn document_verdict(verdicts: &[Value]) -> Option<Value>` (`:124-154`), works on verdict JSON (the crate's verdicts are `Value`). Output `{ summary, persistedSummary, shownSummary, invalidationPredicted, decidedBy, coverage: { last, complete }, certification }`. `LINES_WORST_FIRST = [invalid, indeterminate, invalid-once-saved, valid-untrusted, valid]` (`:87-93`). Ties go to the one signed earlier; `revisionIndex: null` is never earlier, and is "later" only than another null (`:109-118`). `complete` = last has a revision index, `modifications.verdict == 'unchanged'`, and `!modifications.laterRevisions`. `certification` = first with `signature.catalogCertification`.
- Exported from the crate root. The plugin publishes it (plugin part).

### 3.9 `cms/oids.ts` → `F:src/oids.rs`

New constants (`U:src/cms/oids.ts:29-55`), verbatim: `CERTIFICATE_POLICIES = "2.5.29.32"`, `DOCUMENT_SIGNING = "1.3.6.1.5.5.7.3.36"`, `ADOBE_AUTHENTIC_DOCUMENTS = "1.2.840.113583.1.1.5"`, `MICROSOFT_DOCUMENT_SIGNING = "1.3.6.1.4.1.311.10.3.12"`, `EMAIL_PROTECTION = "1.3.6.1.5.5.7.3.4"`, `ANY_EXTENDED_KEY_USAGE = "2.5.29.37.0"`, `NAME_SERIAL_NUMBER = "2.5.4.5"`, `COUNTRY_NAME = "2.5.4.6"`, `LOCALITY_NAME = "2.5.4.7"`, `ORGANIZATION_NAME = "2.5.4.10"`, `ORGANIZATIONAL_UNIT_NAME = "2.5.4.11"`, `EMAIL_ADDRESS = "1.2.840.113549.1.9.1"`. Check `F:src/oids.rs` for `KEY_USAGE`, `SUBJECT_KEY_IDENTIFIER`, `BASIC_CONSTRAINTS` (used by `name_and_key_of`).

### 3.10 `long-term.ts` → `F:src/long_term.rs`

- `long_term_verdict` is removed upstream; `longTermFindings` is the only entry (`U:src/long-term.ts:116`). Keep the Rust fn as a thin wrapper or remove it with its callers.
- `LongTermInput.signer` gains `held: Vec<AskedPath>` (`:89-99`); rows come from `paths_revocation` over `signer.held` and `proven.held`. A path trusted as it is with no issuer at hand adds gap `{ certificate: commonName(der), reason: 'no-answer', der }` (`:151-170`).

### 3.11 `revocation/pool.ts` → `F:src/revocation/pool.rs`

- `ValidationPool::new(store_limit: Option<String>)` and `pub store_limit: Option<String>`, `pub checks: SignatureChecks` (`U:src/revocation/pool.ts:24-34`).
- `read_validation_pool(doc, purpose: PoolPurpose /* Validate | Collect */)` (`:115-134`): for `Validate`, an engine `PayloadTooLarge` from reading the security store gives a pool whose `store_limit` is the error message (c7c6a8d5e8; engine-side: `EngineErrorCode.PayloadTooLarge` now covers "a security store's entries of one kind", `U:packages/engine/core/src/errors/EngineErrorCode.ts`).
- `pub trait AskedPath { fn path(&self) -> &[Vec<u8>]; fn asked(&self) -> Option<&[Vec<u8>]>; }` implemented by `HeldPath`, plus `pub struct PathsRevocation<'a, P> { path: Option<&'a P>, rows: Option<Vec<CertificateRevocation>>, all: Vec<CertificateRevocation> }` and `paths_revocation(pool, paths, at, from) -> PathsRevocation` (`:187-239`): pick the first path with a revoked row, else the first all-good, else the first.

### 3.12 `revocation/fill.ts` → `F:src/revocation/fill.rs`

`fill_pool` gains `trust_check` (`U:src/revocation/fill.ts:46-51`) and asks over `judgement.held`, `timestamp_held` and `proven.held` (`:193-224`) instead of single paths. Comment from c18e912bd3: a signer refused for its purpose still has held paths, so its withdrawal is fetched.

### 3.13 `collect.ts` → `F:src/collect.rs`

`read_validation_pool(doc, Collect)`; one `TrustCheck` for the call; keep `row.certificate` and `row.issuer` in the store (`U:src/collect.ts:126-131`); after collecting, build a proposed pool (fresh read plus the store's certificates and answers) and run `validate_with_pool(doc, { trust }, Some(proposed), check)` whose callback throws `failure_of` for a selected signature whose findings are not enabled, unless `partial` (`:139-153`). This replaces the post-write `validateSignatures` read, so a refusal now happens before anything is written (44a8caaae8, `'collecting refuses a withdrawn issuer before writing any certificates'`, `U:test/anchors.test.ts:1661`). `failure_of` texts are already in the fork (`F:src/collect.rs:233`); compare with `U:src/collect.ts:194-216` when porting.

### 3.14 `index.ts` → `F:src/lib.rs`

New re-exports (`U:src/index.ts:21-50, :76, :105-115`): `combine_trust`, `trusted_certificates`, the anchors types, the qualification types, `validate_certificate_path`, `document_verdict` with `DocumentCoverage`/`DocumentVerdict`. `certificateSubject`/`CertificateSubject` and `TestQcStatements` are Part B's.

---

## 4. Tests

Targets: `V:` a new scenario or function case in `F:tooling/plugin-conformance/src/suites/signature-core.ts`, replayed by `F:crates/plugins/signature-core/tests/conformance.rs`; `R:` a Rust integration test file under `F:crates/plugins/signature-core/tests/`. Proposed new vector files: `core/signature-anchors.json` (anchors, trust purpose, restrictions), `core/signature-paths.json` (the path-limit cases that are pure outcomes), `core/signature-qualification.json`; document-level cases join `core/signature-document.json`. Each new file needs a `#[test]` in `conformance.rs` and a suite entry at `F:tooling/plugin-conformance/src/suites/signature-core.ts:2028`.

The harness (`F:src/harness.rs:337-360` and the TS adapter around `signature-core.ts:713`) must grow a scripted `trustAnchors` and `qualification` member (callbacks logged with the request), and `trustedCertificates`/`combineTrust` as functions the scenario can build ports from. The request's `check` object cannot cross as identity; log it as an ordinal per call (`check: 0` for the first check, `1` for the next), which both sides can compute.

Fixtures: the vectors' certificates come from `F:tooling/plugin-conformance/fixtures/signature/fixtures.json` (generated once by `generate.ts` beside it). Upstream's new tests build certificates per test with `test/helpers/pki.ts` (now with `subject`, `usage`, `policies`, `version: 1`, `ca: null`, `U:test/helpers/pki.ts`). The ported cases need new fixtures: leaves with key usage/EKU variants, policy chains, self-signed non-CA seals, NFC/NFD issuer names, and the path-limit families (up to 1001 certificates). Regenerating the fixture file changes keys, so add a second fixture file rather than regenerate the first.

### 4.1 `test/anchors.test.ts` (new, 1983 lines) → `V: core/signature-anchors.json`

`trustedCertificates()` (`:150`): `'an entry vouches for every use, named after its certificate, unless it says otherwise'` (:151), `'an entry whose certificate cannot be read fails at once'` (:175, function case with the InvalidArg text), `'a caller that knows only the older members sees nothing'` (:186).

`only our seal` (`:208`): `:223` `'the seal reads trusted, through the name the app gave it'`, `:234` `'the issuer can be missing from the signature: it is the anchor'`, `:238` `'listing both an issued signer and its issuer allows the issuer path'`, `:250` `'another signer under the same issuer is refused'`, `:259` `'two pins, while a seal is being replaced'`, `:268` `'a certificate issued again with the same name and key is another certificate'`, `:282` `"listing the seal's own certificate says to list its issuer instead"`, `:294` `'listing an issued seal alone gives guidance even when its issuer is absent'`, `:303` `'a certificate that signed itself is its own root'`, `:315` `"a certificate that signed itself needn't be a certificate authority"`, `:337` `'a certificate that signed itself is trusted only within its own dates'`.

`paths` (`:354`): `:355`, `:367` `'source order picks the displayed path, with or without a carried issuer'`, `:386` `'an anchor on the way to another never widens its own limits'`, `:416` `'an anchor on the way holds the path to its signers, policies and periods'`, `:457` `'a listed key holds every certificate for it, whatever its name'`, `:480`, `:494` `'an anchor trusted for the other use vouches for nothing here'`, `:516` `'a policy on the whole path, and on the signer only'`, `:572` `'a time outside every period'`, `:600`, `:634`, `:649` `'the same sources in any order: one answer, and the first that vouches is named'`, `:669` `'a service trusted today cannot vouch for a token issued before its first period'`, `:713` `"a timestamp authority's own certificate as an anchor is a path of one"`, `:726` `'a list is asked with the signer, the time and every other certificate at hand'`.

`sources that cannot answer` (`:741`): `:752`, `:763`, `:776` `'a malformed certificate in a bare list leaves other anchors usable'`, `:792` `'zero trust sources means none configured, even when nested'`, `:813`, `:830` `'a port that rejects is a source that could not answer'`, `:855`, `:866`, `:895`, `:901`. Note `:752` vs `:763` distinguish a synchronous throw from a rejection; in Rust both are a rejected `Promise` from a host, so one case covers both unless the harness models a throwing callback.

`in a signed document` (`:912`): `:1030`, `a certification` (`:1068`) `:1084`, `:1122`, `:1181`, `:1237`, `:1260`, `:1287`, `:1303`; `:1317`, `:1341` `"a signer not made for signing isn't trusted, and its timestamp is"`, `:1373`, `checking a withdrawal through a revocation source` (`:1419`) through `:1501`; `:1512` `'a port is told how the time it is asked at was set'`; `:1548` (check identity, see above); `:1572`; `:1593`; `:1641`; `:1661` and `:1677` (collect, `addValidationInfo` scenario); `:1699` `'a withdrawal one path shows is never hidden by another'`; `:1722` `'a timestamped approval can prove an earlier signature only with good revocation evidence'`; `:1768`. These need a fake document (`FakeDocumentSpec` in the suite, `signature-core.ts:500`) with signatures, revisions and an `analyze` answer including `restrictions[].own`.

`certificates that turn up later` (`:1802`) `:1803`; `certificates a source names without trusting them` (`:1819`) `:1834`, `:1853`, `:1863`, `:1887` `'a restriction holds every path through its key, and ends none'`, `:1936`, `:1969`.

### 4.2 `test/trust.test.ts` (+194) → `V: core/signature-trust.json` (new cases), plus existing cases regenerated

`describe("a signer's certificate must be made for signing")`: `'key usage and extended key usage, each when present, and both'`, `'from every source, a certificate listed as it is included'`, `'a source that could not answer or be read leaves it untrusted, with its gap'`, `'without trust, or with no anchors, it is not checked'`, `"a timestamp authority's certificate keeps its own rule"`.

### 4.3 `test/path-limits.test.ts` (new, 702 lines) → `R: tests/path_limits.rs` plus `V: core/signature-paths.json`

Outcome cases go to vectors: `:346` `` `more than ${MAX_ISSUER_CANDIDATES} certificates named as one issuer: unknown, and why` ``, `:357` `` `more than ${MAX_SIGNATURE_CHECKS} checks: unknown, and why` ``, `:422`, `:437`, `:461` `'a certificate that names its issuer by issuer and serial number alone has none'`, `:476`, `:506` (outcome half), `:576` `'an issuer name in %s matches its other Unicode form'` (NFC, NFD), `:596` `'names are the same after string preparation: case and runs of spaces'`.

Counting cases go to Rust with a counting `SignatureChecks` (a `#[cfg(test)]` or `pub(crate)` counter): `:247` `'PKI.js is handed one path: the first issuer of each layer, in the order offered'`, `:272` `'sixteen million paths: the one that holds is found without listing them'`, `:331` `'certificates that share a key share their checks'`, `:371` `'who issued whom is found once, whatever anchors a path may end at'`, `:506` (the port is not asked), `:550` `'a chain of names as long as the limit is followed by an index, not by comparing every pair'`, `:647` `'each check is made once for every signature of the document'`. These need certificates built in Rust; the crate cannot issue them today (README: `createTestCertificateAuthority` does not port). Options: add the families to a new fixture file generated by the TS side, or add a small `#[cfg(test)]` issuer using the `rsa` crate (signing support is already a dependency via `pkcs1v15`). The second keeps 1001-certificate families out of the repo; cost about 0.5 day.

### 4.4 `test/qualification.test.ts` (new, 1045 lines) → `V: core/signature-qualification.json`

Synchronous conclusions are function cases (`signatureQualificationOf`, `timestampQualificationOf`, `agreedQualification`, `isQualificationAnswer`, `isQualificationTime` need to be exposed to the harness even though upstream does not export them from the package root; the suite already imports from `src/index`, so it would import these from `src/qualification` directly): `:119`, `:133`, `:152`, `:165`, `:190`, `:213`, `:227`, `:243`, `:251`, `:266`, `:275`, `:286`, `:301`, `:329`, `:349`.

Port cases (scenarios): `:382` `'a source that fails, or answers the other question, is a gap'`, `:405`, `:462` `'a source cannot qualify conflicting kinds or override either time'`, `:501` `'combineTrust() answers only when one of its sources can'`.

`validateCertificatePath()` (`:513`): `:514`, `:525`, `:534`, `:572` `"the anchor counts by its name and key: its own dates and whether it says it is an authority don't"`. Function needs a scenario (async).

`in the verdict` (`:633`): `:702`, `:722`, `:766`, `:821` (each of `signature`, `document`, `chain`), `:870`, `:912` `'no source that answers: null'`, `:921`, `:938` `'a save that would break a qualified signature: not qualified'`, `:951`, `:969`, `:984`, `:1001`. Document scenarios in `signature-document.json` or the new file.

### 4.5 `test/document-verdict.test.ts` (new, 413 lines) → `V: core/signature-document.json` and function cases

Pure: `:122` `'it never reads better than the file, and the line warns where it reads better than a save'`, `:134`, `:138` (`test.each(REACHABLE)`), `:155` `'every combination of one to three signatures reads what its worst signature reads'` (exhaustive; better as `R: tests/document_verdict.rs` looping in Rust over the same combinations, since a vector per combination is large), `:182`, `:195`, `:211`, `:225`, `:242`. Over a document: `:321`, `:327`, `:371`.

### 4.6 `test/unsaved-edits.test.ts` (new, 344 lines) → `V: core/signature-document.json` (`until: 'working-copy'` scenarios)

`:95` `'a failed analysis cannot establish full coverage of the file or working copy'`, `:120`, `:134` `'an edit the signature forbids: invalid once saved, valid in the file'`, `:168`, `:201`, `:228`, `:249`, `:286`, and `:315` `'the loaded file costs one more analysis, and only where unsaved edits were judged'` (call count: the fake document's `analyze` callback is logged in a scenario, so the count is visible in the vector).

### 4.7 Changed test files

- `test/verdict.test.ts`: `'a store past its limit leaves the signer and both kinds of timestamp unchecked'` (needs a fake `readSecurityStore` rejecting with `PayloadTooLarge`), `'a later timestamped signature proves an earlier revision, including its expired timestamp'`, `'a covering timestamp cannot prove a token dated after it'`, `describe('who signed')` with six cases (`signerName`). All `V: core/signature-document.json`.
- `test/long-term.test.ts`: `describe('its own certificate trusted as it is')` with `'with its issuer at hand, the issuer is asked'`, `'a directly trusted authority can use an issuer supplied only by the app'`, `'a withdrawal its issuer shows reads revoked'`, `'with no issuer at hand, nobody was asked: unknown, never good'`. `V: core/signature-long-term.json`.
- `test/collect.test.ts`: `'a list is asked again with the fetched issuer, and its anchor then holds'`. `V: core/signature-long-term.json` (where `addValidationInfo` cases live).
- `test/unrevocable.test.ts`: expectations gain `revocationAnswered: false` only; covered by regenerating existing vectors.
- `test/helpers/pki.ts`: builder options only; drives fixture generation, no Rust target.

---

## 5. Proposed sub-tasks

Each is one commit with its tests. Commands run in the dev container (`docker exec -w /workspaces/wt/<task> embed-pdf-catchup1218 bash -lc '<command>'`, per `F:docs/superpowers/plans/2026-12-18-upstream-catchup.md:25`). Vector writes: `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors` then `run vectors:check` (`F:tooling/plugin-conformance/README.md:10-11`). The vector generator imports upstream TS, so the upstream merge of `packages/core/signature` must be in the tree first.

| # | Sub-task | Tests | Command | Days |
|---|---|---|---|---|
| S1 | `oids.rs` constants; `anchors.rs` types with serde; `TrustPort` gains `trust_anchors` and `qualification` with defaults; `TrustCheck` | unit tests for JSON shapes; crate compiles with all existing implementors | `cargo test -p epdf-signature-core -p epdf-plugin-signature` | 0.75 |
| S2 | `issuers.rs` (`SignatureChecks`, `OfferedCertificates`, `IssuerGraph`, limits, NFC `name_key`), engine fed by `next` and returning result codes; remove the fork graph and its PERF note | `tests/path_limits.rs` (counting cases, test issuer); existing `signature-trust.json` still replays where outcomes are unchanged | `cargo test -p epdf-signature-core --test path_limits --test conformance` | 2.5 |
| S3 | `trust.rs` rewrite: `judge_certificate`, `attempt_path`, limits, restrictions, candidates, purpose refusal, `ChainJudgement`, `validate_certificate_path`, `name_and_key_of`; `anchors.rs` functions (`trusted_certificates`, `combine_trust`, `anchors_for`, `certificate_anchors_for`) | regenerated `signature-trust.json`; new `signature-anchors.json` (4.1 non-document cases, 4.2), `signature-paths.json` | `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors && cargo test -p epdf-signature-core --test conformance` | 4 |
| S4 | `pool.rs` (`store_limit`, `checks`, `paths_revocation`, purpose), `long_term.rs` (`held`, unasked gap), `fill.rs` (held paths, `trust_check`) | regenerated `signature-long-term.json` plus 4.7 long-term and collect cases | same as S3 | 1.5 |
| S5 | `judgement.rs` and `verdict.rs`: new judgement members, single newest-first loop, `proves_revision`, `certifies_as_sealed` (needs engine `restrictions[].own`), store limit, `validate_with_pool`, `persisted`/`shown` summaries, `signerName` (needs Part B's `holder_name_of`), revoked rule change; `collect.rs` proposed-pool check | regenerated `signature-document.json`; 4.1 document cases, 4.6, 4.7 verdict cases | same as S3 | 3 |
| S6 | `qualification.rs` and the verdict hooks (`signer_qualification`, `authority_qualification`), `combine_trust` qualification arm, `qualification_for` | `signature-qualification.json` (4.4) | same as S3 | 2.5 |
| S7 | `document_verdict.rs` and root exports | function cases (4.5) and `tests/document_verdict.rs` for the exhaustive combinations | `cargo test -p epdf-signature-core --test document_verdict --test conformance` | 0.75 |
| S8 | README update (what ports, pkijs behaviour, new deviations), mutation pass over the new modules, `cargo clippy -p epdf-signature-core --all-targets -- -D warnings`, `rust-coverage` refresh | mutants report | `scripts/mutants.sh -p epdf-signature-core --test-package epdf-signature-core --file src/trust.rs` (and the new files); `pnpm --filter @embedpdf/tooling-plugin-conformance run rust-coverage` | 1.5 |

Total about 16.5 days for this part. Order: S1, S2, S3, then S4 and S6 can run in parallel with S5 started after S4; S7 any time after S1. S5 waits on Part B's `holder_name_of` and on the engine part's `ChangeAnalysis.restrictions[].own` and `PayloadTooLarge` for the security store.

The cost of this plan: the vector approach means every upstream test is rewritten by hand as a scenario in `signature-core.ts`, with new fixtures. That is most of the S3 to S6 time, and it is the price of byte-for-byte parity with the TS oracle.

---

## 6. Could not verify

- Whether pkijs 4.0.1 `RelativeDistinguishedNames.isEqual` treats NFC and NFD forms as equal. Upstream's comment (`U:src/issuers.ts:292-295`) says pkijs compares prepared text "by collation", which suggests `localeCompare`; the fork's `Name::is_equal` (`F:src/cert.rs:68-80`) compares exact strings. If pkijs's engine accepts an NFD issuer name for an NFC subject, the fork engine must too, or `'an issuer name in %s matches its other Unicode form'` fails inside the engine even with the NFC index. pkijs was not installed on the host to check, and no node was run.
- Whether the fork's ISO formatter matches `Date.prototype.toISOString` (milliseconds always, `Z`), needed for `at`, the period text and `stampedAt` in requests.
- Whether `name_and_key_of`'s re-encoded TBS matches pkijs byte for byte (`Time({type: 1})` writes GeneralizedTime for 1950; the fork's self-signed writer picks by year).
- Whether the engine part already carries `ChangeAnalysis.restrictions[].own` and the security-store `PayloadTooLarge` limit; both are engine changes in this range (`U:packages/engine/core/src/signature/analysis/evaluate.ts`, `EngineErrorCode.ts`), mapped in `map-signature-engine.md`.
- The exact list of existing vector cases whose output changes. Only the regeneration in the container shows it; section 1 names the three causes.
- `test/helpers/pki.ts` and the TS fixture generator were read only at the diff level; whether `fixtures/signature/generate.ts` can produce the new certificate kinds without a rewrite was not checked.

---

# Part B

# Part B: core/trust-lists, core/signature server, core/signature signers (57832c36e4..401af2f8db)

`U:` is upstream at `401af2f8db` (`git show 401af2f8db:<path>`).
`F:` is the fork tree at `01b647558e` (the plugins tip as of this plan). Read-only research;
nothing was built or run.

Commits in the range for these paths (subset of `git log 57832c36e4..401af2f8db`): the trust-lists
package arrives in about 90 commits from `04d927c4ea feat(core-trust-lists): read and check a
trusted list's XML signature` to `8639aa7618 Test Adobe issuer and key lookups against the work
limit`; the server parts in `5aa0135a1e`/`c249285361` (export the address check), `ec8fc47f26`/`fe3437ef88`
(NAT64 local and site-local IPv6), `081fdfffcd`/`53e38b1850` (connect to the address the check
found: `pinned-fetch.ts`); the signers in `aea4fa4265`/`1c885c488f` (country in a test authority),
`0d9fa50be7` (QC statements), `2ebdbc34b5` (`issueAuthority`), `a7979171f3` (QC types without
`Object.hasOwn`), and `0b7ab85776 feat(core-signature): name whose certificate signed in each verdict`
(`certificateSubject`, `holderNameOf`).

---

## 1. What exists in the fork today

- No Rust crate for trust lists. `F:crates/plugins/` has `signature` and `signature-core` and no
  `trust-lists`; nothing in `F:Cargo.lock` is an XML parser, C14N or XMLDSig crate (grep for
  `quick-xml`, `roxmltree`, `xmlparser`, `xml-rs`, `xmlsec`, `libxml`, `xmltree`, `minidom`: no hit).
  The crypto the port needs is already locked and used by signature-core: `sha2`, `rsa`, `ecdsa`,
  `p256`, `p384`, `p521`, `base64` (`F:crates/plugins/signature-core/Cargo.toml:24-31`).
- `TrustPort` in Rust has only `anchors()`, `timestamp_anchors()` and `is_set()`
  (`F:crates/plugins/signature-core/src/trust.rs:27-41`). Upstream's port now also has
  `trustAnchors?(request)` and `qualification?(request)` (`U:packages/core/signature/src/trust.ts:40-71`).
  Every trust-list port answers through those two new members, so any Rust trust-list work sits
  on top of the signature-core port of `trust.ts`, `anchors.ts` and `qualification.ts` (the other
  map's scope).
- The native trust port is a synchronous foreign trait with one method:
  `SignatureTrust::anchors(&self) -> Result<Vec<Vec<u8>>, ViewerError>`
  (`F:crates/plugins/signature/src/ffi/ports.rs:114-120`), wrapped by `ForeignTrust`
  (`F:crates/plugins/signature/src/ffi/ports.rs:171-180`). The kernel setting stores a port as a
  `{"$signatureTrust": n}` handle (`F:crates/plugins/signature/src/services/settings.rs:1-12`, `:136-139`).
- HTTP from Rust is POST only: `HttpTransport::post(&self, request: TransportRequest) ->
  Promise<TransportOutcome>` (`F:crates/plugins/signature-core/src/transport.rs:70-71`), limits
  `MAX_REQUEST_BYTES` 64 KiB, `MAX_TIMESTAMP_REPLY_BYTES` 1 MiB, `MAX_REVOCATION_REPLY_BYTES`
  2 MiB, `DEFAULT_TIMEOUT_MS` 10 000 (`F:crates/plugins/signature-core/src/transport.rs:18-26`).
  A trust list is a GET of up to 16 MiB, so neither the trait nor its limits fit as they are.
- No server routes in Rust. `timestampRoute` and `revocationRoute` are not ported; the fork's
  native tests run upstream's TypeScript routes under Node:
  `F:platforms/android/tests/signature-routes.mjs:1-20`, `:31`, `:132-133`, and
  `F:packages/core-wasm/test/signature-transport.test.ts:25`, `:413-421`. The harness case
  `"revocationRoute"` (`F:crates/plugins/signature-core/src/harness.rs:748-760`) is the client side
  (`http_revocation_source`), not the route. `F:crates/conformance-function-server` is a stdin/stdout
  conformance probe (`F:crates/conformance-function-server/src/main.rs:1-18`), and `F:crates/epdf-node`
  is the napi engine binding for `cloudpdf/server` (`F:crates/epdf-node/src/lib.rs:1-6`). Neither
  is an HTTP server story for signature routes.
- Public address check: none in Rust. `revocation/addresses.rs` is the certificate's AIA/CRL DP
  reader (`F:crates/plugins/signature-core/src/revocation/addresses.rs:1-14`, `:46`, `:84`), not
  upstream's `server/public-address.ts`.
- Signers: `build_self_signed_certificate(.., common_name: String, ..)`
  (`F:crates/plugins/signature-core/src/signers.rs:314-326`, writes one UTF8String CN at :326),
  `timestamp_authority_certificate` (:293-305), `certificate_common_name(der) -> Result<Option<String>, Error>`
  (:383-393), `create_test_timestamp_authority(.., common_name: Option<String>)` (:446-456).
  Callers of `certificate_common_name`: `F:crates/plugins/signature/src/write/sign.rs:17`, `:189`;
  `F:crates/plugins/signature-core/src/attach.rs:88`; `F:crates/plugins/signature-core/tests/timestamp.rs:20`, `:396`.
- `createTestCertificateAuthority` does not port, by design: "the vectors use it and its builders
  at generation time only" (`F:crates/plugins/signature-core/README.md:103-105`). The vector
  generator imports it at `F:tooling/plugin-conformance/src/suites/signature-core.ts:39`, `:73`.
- `F:cloudpdf/` exists in the fork tree (`contract engine framework plugin sdk server ...`); whether
  `cloudpdf/server` uses trust lists is Part C's scope, not checked here.

---

## 2. core/trust-lists: scoping

### 2.1 What it does

A new package, `@embedpdf/core-trust-lists` 3.9.0 (`U:packages/core/trust-lists/package.json`),
7,727 source lines and 8,919 test lines, 347 tests across 19 files. Four entries
(`U:packages/core/trust-lists/package.json` `exports`): `.`, `./eu`, `./adobe`, `./server`.

1. EU trusted lists (`./eu`). `euTrustedLists({ fetch, cache?, publishers?, countries?,
   refreshSeconds?, outOfDateAllowed? }): TrustPort` (`U:packages/core/trust-lists/src/eu.ts:13-46`).
   Reads the List of Trusted Lists (LOTL) and national TSLs (ETSI TS 119 612, versions 5 and 6,
   `U:packages/core/trust-lists/src/eu/read-list.ts:39`), checks the LOTL's XMLDSig against the six
   certificates printed in OJ C/2026/1944 (`U:packages/core/trust-lists/src/eu/publishers.ts:11`,
   `:22`), walks up to `MAX_PIVOTS = 16` pivot files (`U:packages/core/trust-lists/src/eu/check.ts:17`),
   and checks each national list against the signers its LOTL pointer names.
   `readEuTrustedLists` makes a `TrustListSnapshot` on a server (`U:packages/core/trust-lists/src/eu/read.ts:24`).
   `createTestTrustList` builds signed test lists (`U:packages/core/trust-lists/src/eu/test-list.ts`, 416 lines).
2. Adobe AATL and Adobe's EU copy (`./adobe`). `adobeTrustLists({ fetch, engine, lists?, cache?,
   refreshSeconds?, maxAgeSeconds?, publishers? }): TrustPort` (`U:packages/core/trust-lists/src/adobe.ts:15-56`).
   Each file is a PDF certified by Adobe. It is opened with an engine (`AdobeTrustListEngine =
   LocalEngine | (() => LocalEngine | Promise<LocalEngine>)`, `U:packages/core/trust-lists/src/adobe/check.ts:27`),
   judged with core/signature's own `validateSignatures` against one pinned Adobe CDS certificate
   (`U:packages/core/trust-lists/src/adobe/publishers.ts`), then the `SecuritySettings.xml`
   attachment is read (`U:packages/core/trust-lists/src/adobe/check.ts:30`, `adobe/identities.ts:48`).
3. Answering a check (`port.ts`, `qualify.ts`, `eu-rules.ts`, `criteria.ts`, `qualified-facts.ts`,
   `certificates.ts`). `listPort(book, options): TrustPort` (`U:packages/core/trust-lists/src/port.ts:119`)
   implements `trustAnchors(request)` (picks one national list by the issuer's country for a
   signer, the authority's own for a timestamp, `port.ts:150-160`), and `qualification(request)`
   by the EU procedure (ETSI TS 119 615) in `qualify(...)` (`U:packages/core/trust-lists/src/qualify.ts:118`).
   Status history rules before and after `REGULATION_APPLIES_FROM = '2016-06-30T22:00:00.000Z'`
   (`U:packages/core/trust-lists/src/eu-rules.ts:24`).
4. Keeping lists (`cache.ts`, `kept-lists.ts`, `versions.ts`, `freshness.ts`, `snapshot.ts`,
   `trust-list.ts`). A list is refreshed by its `.sha256` digest first, never replaced by an older
   one, one check reads one version of each list (`versionsByCheck`,
   `U:packages/core/trust-lists/src/versions.ts:9-28`). Caches: `memoryTrustListCache`,
   `indexedDbTrustListCache(name = 'embedpdf-trust-lists')` (`U:packages/core/trust-lists/src/cache.ts:85`, `:104`).
   `trustList(snapshot | loader, options)` answers from a server-made snapshot
   (`U:packages/core/trust-lists/src/trust-list.ts:36`).
5. The relay (`./server`). `trustListRoute(options): (Request) => Promise<Response>`
   (`U:packages/core/trust-lists/src/server/route.ts:91`) fetches by name from fixed publisher
   addresses, checks each list as a page would, and serves it; `publisherFetch` for a server that
   reads lists itself (`U:packages/core/trust-lists/src/server/publisher-fetch.ts:39`).

### 2.2 Dependencies

- XML: its own parser, not a library. "A narrow XML parser for trusted lists ... It refuses a
  document type (so no entity is ever expanded), a processing instruction other than the
  declaration, a CDATA section, and a comment where the caller doesn't allow one"
  (`U:packages/core/trust-lists/src/xml/parse.ts:1-7`), 482 lines.
- Exclusive C14N 1.0 without comments plus the enveloped-signature transform, own code, 127 lines
  (`U:packages/core/trust-lists/src/xml/canonical.ts:1-16`).
- XMLDSig/XAdES check, own code, 371 lines (`U:packages/core/trust-lists/src/xml/signature.ts`),
  over pkijs for the certificate and WebCrypto for the signature. Five algorithms only
  (`U:packages/core/trust-lists/src/xml/signature.ts:42-59`), curves P-256/384/521 (:64-68).
- `xmldom`, `xml-core`, `xmldsigjs`, `xpath` are devDependencies only: the reference the tests
  compare against (`U:packages/core/trust-lists/test/helpers/reference.ts`).
- Runtime deps: `@embedpdf/core-signature`, `@embedpdf/engine-core` (Adobe opens a PDF), asn1js,
  pkijs (`U:packages/core/trust-lists/package.json` `dependencies`).
- Fetch: host-supplied `fetch(list: string) => Promise<Uint8Array>` by name; the server route does
  the HTTP GETs, with `pinnedFetch` and a DNS lookup.
- Storage: `TrustListCache { read(list), keepNewer(copy, replacing?) }`
  (`U:packages/core/trust-lists/src/cache.ts:24-34`).

So a Rust port needs no XML or XMLDSig crate if it ports the three `xml/*.ts` files as they are,
which is the fork's habit (the TS is the oracle). `quick-xml` could replace the tokenizer, but the
refusal texts and limits are part of the behaviour, so a hand port is the smaller risk.

### 2.3 How it hooks into core/signature

Every port it returns is a core/signature `TrustPort` with `trustAnchors(request: TrustRequest):
Promise<TrustAnchors>` and `qualification(request: QualificationRequest): Promise<QualificationAnswer>`
(`U:packages/core/trust-lists/src/port.ts:8-18`, `U:packages/core/signature/src/trust.ts:62`, `:70`).
It reads `request.check` (an object identity per check, for `versionsByCheck`), `request.use`
(`'signatures' | 'certification' | 'timestamps'`, `port.ts:250`), `request.certificate`, and the
time kind (`atKind: 'timestamp'` for `outOfDateAllowed`, `port.ts:55-59`). Answers carry
`TrustAnchor`, `TrustSource { kind, name, country }` (kinds include `adobe-approved`, `adobe-eu`,
`U:packages/core/trust-lists/src/freshness.ts:44`) and `TrustSourceGap` with a `reason`.
Users combine it with their own anchors through core/signature's `combineTrust(own, trust)`
(`U:packages/core/trust-lists/README.md`).

### 2.4 What a Rust port takes

New crate `crates/plugins/trust-lists` (`epdf-trust-lists`), depending on `epdf-signature-core`
(TrustPort, `Certificate`, `der`, `crypto`), `epdf-kernel` (Promise), `sha2`, `base64`, `rsa`,
`p256/384/521`. Modules one per upstream file:

| Upstream (`U:packages/core/trust-lists/src/`) | Lines | Rust (`crates/plugins/trust-lists/src/`) | Days |
|---|---|---|---|
| `xml/parse.ts`, `xml/canonical.ts`, `xml/signature.ts`, `xml/sign.ts` | 1,077 | `xml/{parse,canonical,signature,sign}.rs` | 3 |
| `bytes.ts`, `der.ts`, `certificates.ts`, `names.ts`, `freshness.ts`, `versions.ts` | 620 | same names | 1.5 |
| `eu/read-list.ts`, `eu/check.ts`, `eu/publishers.ts`, `eu/read.ts`, `eu/client.ts` | 1,029 | `eu/*.rs` | 2.5 |
| `port.ts`, `snapshot.ts`, `trust-list.ts`, `cache.ts`, `kept-lists.ts` | 1,285 | same | 3 |
| `qualify.ts`, `qualified-facts.ts`, `criteria.ts`, `eu-rules.ts` | 1,181 | same | 3.5 |
| `adobe.ts`, `adobe/*.rs` (check, client, identities, port, publishers) | 1,017 | `adobe/*.rs` | 2.5 (needs an engine handle and `validate_signatures` from Rust; natives have both, the browser does not run a Rust engine) |
| `eu/test-list.ts`, `adobe/test-list.ts` | 590 | generation-time only, as `createTestCertificateAuthority` | 0 |
| `server/*` | 802 | see 2.6 | 0 to 3 |
| Vectors: a `trust-lists` suite in `tooling/plugin-conformance/src/suites/` replaying the 347 cases with recorded lists, plus `tests/conformance.rs` | | | 3 to 4 |
| Wrapper surface (Swift/Kotlin/.NET options, list fetcher port, cache port) | | | 2 |

Full port, without the server: about 21 to 25 days, after signature-core's `trustAnchors` and
`qualification` land. With the relay: 24 to 28.

### 2.5 Options

A. Port fully: a new `epdf-trust-lists` crate, the EU and Adobe readers, qualification, caches,
and the relay. Cost 24 to 28 days plus a GET transport and a cache port on three wrappers. It
gives native apps EU qualified status and AATL trust with no server of their own. The cost beyond
the days: the pinned OJ certificates and the Adobe certificate (valid to September 12 2027,
`U:packages/core/trust-lists/src/adobe/publishers.ts`) must be re-pinned in Rust each time upstream
re-pins, and a live-list job like `U:packages/core/trust-lists/test/live/real-lists.test.ts:1-11`
would be needed to notice the day lists stop verifying.

B. Port the reader and checker only, the host fetches. Port `xml/*`, `eu/*` (reader, check,
publishers), `port.ts`, `qualify.ts` and friends, `kept-lists.ts`/`cache.ts` with a memory cache,
and `trustList(snapshot)`; leave out Adobe (needs the engine inside a trust port, a cycle the
Rust plugin does not have today) and the relay. Hosts supply `fetch(list) -> bytes` as a foreign
trait (the `DocumentFetcher` completion pattern, see map-engine.md) and may pass a snapshot JSON
made by upstream's `readEuTrustedLists` on their server. Cost 15 to 18 days. Gives EU qualified
status on native; no AATL.

C. Leave it TS-only; native apps supply anchors. No crate. In the browser, upstream's package
arrives by merge and an app passes `euTrustedLists()` as `trust`. Native apps keep
`SignatureTrust::anchors()` (after the signature-core catch-up, its richer `trustAnchors`), and an
app that wants EU lists runs `readEuTrustedLists` or `trustListRoute` on its server and hands the
anchors to the device. Cost about 1 to 2 days: docs, a wrapper sample, and making sure the
browser's Rust signature plugin accepts a TypeScript `TrustPort` with `trustAnchors` and
`qualification` (see the could-not-verify list: no place was found where a JS trust port crosses into
the Rust plugin in the browser). The cost: native verdicts never carry `qualification`, and a
native app has no AATL or EU trust without its own server.

Recommendation: C now, B as a follow-up if a native app asks for qualified status. Reasons: the
2026-11-30 ruling ports packages that have a Rust crate, and trust-lists has none; the package is
the largest in the range and changes fast (about 90 commits in one range, many of them fixes);
its value depends on signature-core's `trustAnchors`/`qualification` port landing first; and its
server half only runs on a server. The one piece C cannot skip is the browser pass-through.

### 2.6 The relay (`server/*`)

`trustListRoute` (`U:packages/core/trust-lists/src/server/route.ts:91`), `createRelay`
(`U:packages/core/trust-lists/src/server/relay.ts:100`), `fetchPublic` with `MAX_REDIRECTS = 3`
(`U:packages/core/trust-lists/src/server/fetch-public.ts:17`, `:76`), fixed addresses
(`U:packages/core/trust-lists/src/server/addresses.ts:15`, `:23-26`). It is server code for the
Fetch API and uses `pinnedFetch` from core/signature. Recommendation: TS-only under every option,
as the fork already leaves `timestampRoute` and `revocationRoute` TS-only. Porting it would also
need an HTTP server and DNS in Rust (3 days at least) for no consumer.

### 2.7 Constants and strings, verbatim (for any port, and for docs under option C)

- `DAY_SECONDS = 24 * 3600`, `ADOBE_MAX_AGE_SECONDS = 30 * DAY_SECONDS`, `RETRY_SECONDS = 60`
  (`U:packages/core/trust-lists/src/freshness.ts:9`, `:12`, `:15`).
- Route defaults: `maxBytes` 16 MiB (`DEFAULT_LIMITS.maxBytes`), `timeoutMs` 30 000, `refreshSeconds`
  3600 (`U:packages/core/trust-lists/src/server/fetch-public.ts:70-71` in `publicFetchOptionsOf`,
  `U:packages/core/trust-lists/src/server/route.ts:28`, `:141`); `MAX_FAILED_FETCHES = 256`
  (`U:packages/core/trust-lists/src/server/relay.ts:90`).
- XML limits: `maxBytes: 16 * 1024 * 1024, maxDepth: 64, maxAttributes: 64, maxElements: 250_000,
  maxTotalAttributes: 125_000` (`U:packages/core/trust-lists/src/xml/parse.ts:75-81`).
- `MAX_DEPTH = 32` for the small DER reader (`U:packages/core/trust-lists/src/der.ts:15`); its
  errors `'an element is missing'`, `'a tag runs past its parent'`, `'a length is missing'`,
  `'a length is not a DER length'`, `'an element runs past its parent'`, `'elements nest too deep'`
  (`U:packages/core/trust-lists/src/der.ts:20-59`).
- Names: `LIST_OF_LISTS = 'eu/list-of-lists'`, `ADOBE_LISTS = ['adobe/approved', 'adobe/eu']`,
  pivots `eu/pivot-<n>`, digests `<list>.sha256`, name regexes
  `/^(adobe\/(?:approved|eu))(\.sha256)?$/` and `/^eu\/(list-of-lists|[A-Z]{2}|pivot-([1-9]\d{0,8}))(\.sha256)?$/`,
  GR to EL and GB to UK (`U:packages/core/trust-lists/src/names.ts:7-65`).
- Six-month cap: `sixMonthsAfter(time)` "on the same day of the month, or the month's last day"
  (`U:packages/core/trust-lists/src/eu/read-list.ts:131-146`).
- Namespaces and types: `TSL = 'http://uri.etsi.org/02231/v2#'`,
  `NATIONAL_LIST_TYPE = 'http://uri.etsi.org/TrstSvc/TrustedList/TSLType/EUgeneric'`,
  `LIST_MIME_TYPE = 'application/vnd.etsi.tsl+xml'` (`U:packages/core/trust-lists/src/eu/read-list.ts:29-36`);
  `DS`, `XADES = 'http://uri.etsi.org/01903/v1.3.2#'`, exclusive C14N and enveloped URIs
  (`U:packages/core/trust-lists/src/xml/signature.ts:25-30`).
- Eu rules: `QUALIFIED_CERTIFICATES = .../Svctype/CA/QC`, `QUALIFIED_TIMESTAMPS = .../Svctype/TSA/QTST`,
  `GRANTED`, `FOR_SIGNATURES`, `FOR_SEALS` (`U:packages/core/trust-lists/src/eu-rules.ts:14-18`);
  QC OIDs `1.3.6.1.5.5.7.1.3`, `0.4.0.1862.1.1`, `.1.4`, `.1.6`, `.1.7`
  (`U:packages/core/trust-lists/src/qualified-facts.ts:15-19`); `QCP_PLUS = '0.4.0.1456.1.1'`,
  `QCP = '0.4.0.1456.1.2'` (`U:packages/core/trust-lists/src/qualify.ts:84-85`).
- `PINNED_JOURNAL = 'https://eur-lex.europa.eu/eli/C/2026/1944/oj'` (`U:packages/core/trust-lists/src/eu/publishers.ts:11`);
  `LIST_OF_LISTS_ADDRESS = 'https://ec.europa.eu/tools/lotl/eu-lotl.xml'`;
  Adobe `https://trustlist.adobe.com/tl12.acrobatsecuritysettings` and `.../eutl12.acrobatsecuritysettings`
  (`U:packages/core/trust-lists/src/server/addresses.ts:15`, `:23-26`).
- Errors: `ListRefused(reason: 'not-authentic' | 'not-understood', message)`, `SignerNotAllowed`:
  `'the list is signed by a certificate not allowed to sign it'`
  (`U:packages/core/trust-lists/src/xml/signature.ts:74-90`); the `refuse(...)` texts at
  `U:packages/core/trust-lists/src/xml/signature.ts:126-360`, e.g. `'the signature is not in
  exclusive canonical form'` (:126), `` `the signature has ${references.length} references, not 2` ``
  (:134), `'the list was changed after it was signed'` (:194), `'the signature value does not match'`
  (:211); `ListNotLoaded` (`U:packages/core/trust-lists/src/kept-lists.ts:16-21`); `XmlRefused`
  (`U:packages/core/trust-lists/src/xml/parse.ts:84-90`); Adobe:
  `` `the file is over ${MAX_FILE_BYTES} bytes` ``, `` `the file is not a PDF: ${...}` ``,
  `` `the file holds ${verdicts.length} signatures, not one` ``, `"the file's signature is not its certification"`
  (`U:packages/core/trust-lists/src/adobe/check.ts:53`, `:62`, `:128`, `:133`).
- Route refusal reasons and the fixed messages the caller sees (`U:packages/core/trust-lists/src/server/route.ts:60-68`):
  `bad-request` "the route answers a GET for a list by its name", `not-listed` "the route serves no
  such list", `not-allowed` "the list is at an address the route does not call", `upstream-status`
  "the publisher answered with an error", `too-large` "the list is larger than the route reads",
  `not-a-list` "what the publisher sent fails the list’s check" (curly apostrophe), `no-answer`
  "the publisher did not answer in time". Statuses 400, 404, 405, 502, 504.

### 2.8 Tests and Rust targets (only under options A or B)

| Upstream (`U:packages/core/trust-lists/test/`) | Tests | Rust target | Option |
|---|---|---|---|
| `xml/parse.test.ts` | 13 | `crates/plugins/trust-lists/tests/xml.rs` | A, B |
| `xml/canonical.test.ts` | 3 | `tests/xml.rs` (reference outputs recorded) | A, B |
| `xml/signature.test.ts` | 10 | `tests/xml_signature.rs` over recorded signed lists | A, B |
| `eu/lists.test.ts` | 34 | vectors `core/trust-lists-eu.json` | A, B |
| `eu/client.test.ts` | 20 | `tests/kept_lists.rs` with a scripted fetch and clock | A, B |
| `port.test.ts` | 34 | vectors `core/trust-lists-port.json` | A, B |
| `qualify.test.ts` | 62 | vectors `core/trust-lists-qualify.json` | A, B |
| `eu-rules.test.ts`, `certificates.test.ts` | 18, 6 | unit tests in `src/eu_rules.rs`, `src/certificates.rs` | A, B |
| `trust-list.test.ts`, `cache.test.ts`, `eu.test.ts` | 14, 10, 3 | `tests/snapshot.rs`, `tests/cache.rs` | A, B |
| `adobe/check.test.ts`, `adobe/identities.test.ts`, `adobe/port.test.ts` | 19, 8, 41 | vectors `core/trust-lists-adobe.json` | A |
| `server.test.ts`, `adobe/server.test.ts` | 38, 7 | none (route stays TS) | none |
| `bundle.test.ts`, `live/real-lists.test.ts` | 6, 1 | none | none |

Upstream describe names to keep as Rust test names, e.g. `'the parser reads what a trusted list
is written in'` (`U:packages/core/trust-lists/test/xml/parse.test.ts:12`), `'a changed copy of a
list is refused'` (`U:packages/core/trust-lists/test/xml/signature.test.ts:136`), `'a kept list'`
(`U:packages/core/trust-lists/test/eu/client.test.ts:114`), `'Tables 1 to 3: the certificate and
the qualifiers, for each kind'` (`U:packages/core/trust-lists/test/qualify.test.ts:220`), `'which
list a check loads'` (`U:packages/core/trust-lists/test/port.test.ts:73`).

---

## 3. core/signature server parts

### 3.1 Changed files

| Upstream | Change | Rust |
|---|---|---|
| `U:packages/core/signature/src/server/public-address.ts:75`, `:81` | Two more refused IPv6 ranges: `64:ff9b:1::/48` "NAT64 for local use (RFC 8215)" and `fec0::/10` "site-local, deprecated but still routed by some" | none: no Rust public-address check exists |
| `U:packages/core/signature/src/server/pinned-fetch.ts` (new, 197 lines) | `class AddressRefused extends Error` (:10-15); `pinnedFetch(lookup: HostLookup): Promise<typeof fetch \| null>` (:63); `connectingFetch(lookup, allowed)` (:68) over `node:http`/`node:https` with its own `lookup`, `agent: false`, and a peer-address recheck (:142-151). Strings: `` `${hostname} leads to ${refused}, a private or local address` ``, `` `${hostname} leads to no address` `` (:94-95), `` `only http and https addresses are asked, not ${url.protocol}` `` (:114), `` `${url.hostname} connected to ${peer}, a private or local address` `` (:147), `` `${url.host} answered with HTTP ${status}` `` (:155) | none |
| `U:packages/core/signature/src/server/revocation-route.ts` | Default call goes through `pinnedFetch` when a lookup exists (`callOf`, diff hunk at :96-103); `AddressRefused` becomes `refuse(403, 'not-allowed', error.message)` (:137); doc comment on the double-resolve gap rewritten | none |
| `U:packages/core/signature/src/server.ts` | Exports `forbiddenAddress`, `runtimeLookup`, `AddressRefused`, `pinnedFetch` | none |

Tests: `U:packages/core/signature/test/server/pinned-fetch.test.ts` (5 tests, `'a call that
connects to the address its check found'`, `'the revocation route'`),
`U:packages/core/signature/test/server/public-address.test.ts` (5 new addresses: `64:ff9b::808:808`,
`64:ff9b:1::a00:1`, `64:ff9b:1:ffff::808:808`, `fec0::1`, `feff:ffff::1`). No Rust target.

### 3.2 Effect on the fork's existing users of the routes

None found. Both TS route users pass their own `fetch`, so `pinnedFetch` is never reached:
`revocationRoute({ fetch: authorities, lookup: null, cache: false })`
(`F:platforms/android/tests/signature-routes.mjs:133`) and
`revocationRoute({ fetch: authority, lookup: null, cache: false })`
(`F:packages/core-wasm/test/signature-transport.test.ts:421`).

### 3.3 Options and recommendation

A. Port the routes and the address check to Rust (an HTTP server crate, DNS, `hyper` or similar):
4 to 6 days, and no Rust consumer exists. B. Port only `public-address.ts` as a pure function
(`fn forbidden_address(url: &str, lookup: &dyn Fn(&str) -> Vec<IpAddr>) -> Option<String>`) so a
native host transport could refuse private addresses: 1 day, but no wrapper calls it and upstream
does not run it on a client. C. Leave TS-only (arrives by merge). Recommendation: C. These run on
the app's server under a JavaScript server runtime; the fork's native transports post to that server.

---

## 4. core/signature signers

### 4.1 Changed files and Rust targets

`U:packages/core/signature/src/signers/self-signed.ts`:
- `timestampAuthorityCertificate` and `buildSelfSignedCertificate` take `country?: string` (:30-35, :48),
  written as a PrintableString `countryName` before the UTF8String CN, in issuer and subject
  (:59-63). Rust: `F:crates/plugins/signature-core/src/signers.rs:293-326`, add
  `country: Option<String>` to `timestamp_authority_certificate` and `build_self_signed_certificate`,
  emit `SET { SEQ { OID 2.5.4.6, PrintableString } }` before the CN at :326. Needs a
  `der::printable_string` if `der.rs` lacks one, and `oids::COUNTRY_NAME = "2.5.4.6"`
  (only `COMMON_NAME` at `F:crates/plugins/signature-core/src/oids.rs:31` was found).
- New `interface CertificateSubject { commonName, organization, organizationalUnit, country,
  locality, email, serialNumber: string | null }` (:112-130) and
  `certificateSubject(der): CertificateSubject` (:132-150): first attribute of each type, empty
  text is null, throws for non-certificates. OIDs from `U:packages/core/signature/src/cms/oids.ts:48-54`:
  `nameSerialNumber 2.5.4.5`, `countryName 2.5.4.6`, `localityName 2.5.4.7`,
  `organizationName 2.5.4.10`, `organizationalUnitName 2.5.4.11`, `emailAddress 1.2.840.113549.1.9.1`.
  Rust: `pub struct CertificateSubject { pub common_name: Option<String>, pub organization:
  Option<String>, pub organizational_unit: Option<String>, pub country: Option<String>,
  pub locality: Option<String>, pub email: Option<String>, pub serial_number: Option<String> }`
  and `pub fn certificate_subject(der: &[u8]) -> Result<CertificateSubject, Error>` in `signers.rs`;
  `certificate_common_name` (:383-393) becomes `certificate_subject(der).map(|s| s.common_name)`.
- New `holderNameOf(der): string | null` (:161): common name, else organization, else null.
  Rust: `pub fn holder_name_of(der: &[u8]) -> Result<Option<String>, Error>`.
  Upstream consumers: re-exported by `U:packages/plugin/signature/src/index.ts:7`, used by
  `U:packages/viewer/chrome/src/ui/signature-inspector.tsx:28`, `:101` (Part C's scope). Native
  wrappers will want `certificateSubject` on their certificate type; that belongs with the
  plugin/chrome map.

`U:packages/core/signature/src/signers/webcrypto.ts`: `createTestTimestampAuthority({ commonName?, country? })`
(diff at :125, :133). Rust: `create_test_timestamp_authority(.., common_name: Option<String>,
country: Option<String>)` (`F:crates/plugins/signature-core/src/signers.rs:446-456`), and the
harness arm that calls it (`F:crates/plugins/signature-core/src/harness.rs`, the
`createTestTimestampAuthority` case).

`U:packages/core/signature/src/signers/test-authority.ts` (+218): `TestQcStatements`
(compliance, types, qscd, legislation), `TestCertificateAddresses`, `country`, `organization`,
`qcStatements`, `policies` options, `revocationExtensionsOf`, and
`issueAuthority(options?): Promise<TestCertificateAuthority>` (:498, :675) for two-level chains.
QC type OIDs `0.4.0.1862.1.6.1/2/3`. Rust: none. It stays generation-time only, per
`F:crates/plugins/signature-core/README.md:103-105`. The vector generator
(`F:tooling/plugin-conformance/src/suites/signature-core.ts`) will use the new options to make the
qualification and path-limit vectors (Part A).

### 4.2 Tests

| Upstream | Rust target |
|---|---|
| `U:packages/core/signature/test/signers/self-signed.test.ts` `describe('certificateSubject')` 6 tests (`'reads every part of the subject by name, however its text is encoded'`, `'a part the subject does not have is null'`, `'a part without text is null, as one that is not there'`, `'a part the subject gives twice is the first one'`, `` "`serialNumber` is the subject's own, not the certificate's serial number" ``, `'throws for bytes that are not a certificate'`), `describe('certificateCommonName')` 1, `describe('holderNameOf')` 1 | New cases in `core/signature-signers.json` (generator `F:tooling/plugin-conformance/src/suites/signature-core.ts`), replayed by `F:crates/plugins/signature-core/tests/conformance.rs`; the harness gets `certificateSubject` and `holderNameOf` arms |
| timestamp authority with `country` (used by trust-list and qualification tests) | one `signature-signers` vector `self-signed-country` checking the TBS bytes |
| `U:packages/core/signature/test/signers/test-authority.test.ts` `'an authority issued under another'` / `'its signers lead to the top, and the top answers for it and can withdraw it'` | none (generation-time) |

### 4.3 Options

Port `certificateSubject`, `holderNameOf` and `country` (small, needed by the verdict's signer
name and the chrome inspector); leave `test-authority.ts` and `selfSignedCertificate`'s test-only
builders as they are. No real alternative: the other options would leave the plugin unable to
name a signer the way upstream's chrome does.

---

## 5. Proposed sub-tasks

Every command runs in the dev container (`docs/conventions/agent-workflow.md`); vector
regeneration calls node there.

1. Signers: `country`, `certificate_subject`, `holder_name_of`, `create_test_timestamp_authority`
   country; harness arms; regenerate `signature-signers.json`. One commit. 1 day.
   `cargo test -p epdf-signature-core --test conformance && cargo test -p epdf-signature-core`
   after `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors -- --only core/signature-signers`
   (script from `F:tooling/plugin-conformance/src/cli/generate.ts:5-7`).
2. Option C for trust-lists: confirm the browser's Rust signature plugin takes a TypeScript
   `TrustPort` with `trustAnchors` and `qualification` (after the signature-core catch-up adds them),
   and add one `packages/core-wasm` test that validates a document with `trustList(snapshot)` from
   `@embedpdf/core-trust-lists` as `trust`. One commit. 1 to 2 days.
   `pnpm --filter @embedpdf/core-wasm test -- signature`
3. Docs: a section in the native wrapper docs on getting EU or AATL anchors from the app's server
   (`readEuTrustedLists` or `trustListRoute`) into `SignatureTrust`. One commit. 0.5 day. No test.
4. Server parts and `pinned-fetch`: nothing to port. Record the decision (TS-only, arrives by
   merge) in the catch-up plan. 0 days.

Only if option B is chosen later (each one commit with tests):

5. `epdf-trust-lists` crate skeleton plus `xml/parse.rs`, `xml/canonical.rs`: 2 days.
   `cargo test -p epdf-trust-lists --test xml`
6. `xml/signature.rs` over signature-core's `crypto` and `Certificate`: 1.5 days.
7. `bytes`, `der`, `certificates`, `names`, `freshness`, `versions`: 1.5 days.
8. `eu/read_list`, `eu/check`, `eu/publishers`, `eu/read`: 2.5 days, vectors `trust-lists-eu.json`.
9. `snapshot`, `cache` (memory), `kept_lists`, `eu/client`, `trust_list`: 3 days.
10. `port`, `eu_rules`, `criteria`, `qualified_facts`, `qualify`: 4 days, vectors
    `trust-lists-port.json`, `trust-lists-qualify.json`.
11. viewer-host foreign traits `TrustListFetcher::fetch(list, completion)` and an
    `eu_trusted_lists(options)` constructor, Swift/Kotlin/.NET wrappers and one test each: 2 to 3 days.
Total for B: 16.5 to 17.5 days, after signature-core's `trust.ts`/`anchors.ts`/`qualification.ts` port.

---

## 6. Could not verify

- How a JavaScript `trust` port reaches the Rust signature plugin in the browser. `F:crates/epdf-web/src/adapters.rs:31`
  registers the plugin through its harness, and no `trust`/`anchors` handling was found in
  `F:packages/core-wasm/src` or `F:crates/epdf-web/src`. Sub-task 2 rests on this.
- Whether `F:crates/plugins/signature-core/src/der.rs` has a PrintableString writer, and whether
  `oids.rs` already holds the name OIDs beyond `COMMON_NAME`.
- The exact vector regeneration command for `signature-core` suites (`F:tooling/plugin-conformance/package.json`
  scripts were not read).
- Whether `cloudpdf/server` in the fork mounts `trustListRoute` or the signature routes.
- Line numbers inside `qualify.ts` beyond its constants, and every refusal text in
  `eu/read-list.ts`, `eu/check.ts` and `server/relay.ts`: listed by line in my greps, not all
  copied here. Day estimates are from line counts and the fork's past pace on signature-core, not
  from a trial port.
- Nothing was built or run.

---

# Part C

# Port map: plugin/signature, viewer/main, viewer/chrome, angular/signature, cloudpdf, 57832c36e4..401af2f8db

`U:` is upstream at `401af2f8db`. `F:` is the fork tree at
`01b647558e` (the plugins tip as of this plan). Line numbers in a `U:` ref are at `401af2f8db`
unless the ref says `@5783`. Read-only research; nothing was built or run.

Upstream PRs in this slice: #1271 (onInvalidationPredicted fires only for `invalidationPredicted`),
#1273 (trust changes and edits mark verdicts pending, retry, `timestampTrust`, re-exported trust
helpers), #1281 (document verdict), #1282 (`validationRevocation`). Qualified status (no PR number in
the changelog; commits `c71faf35be`, `c3ac2fbce2`) reaches this slice only through the verdict shape
and the chrome. The core types (`DocumentVerdict`, `TrustAnchor`, `TrustSource`, `TrustSourceGap`,
`TrustProblem`, `SignatureQualification`, `documentVerdict()`, `trustedCertificates()`,
`combineTrust()`, the new `TrustPort` members) belong to the core/signature map; this part names them
as dependencies.

## 0. Corrections to the starting assumptions

1. There is no `crates/plugins/signature/src/state.rs`. Upstream `state.ts` (the `defineState`
   projection) is TypeScript that runs unchanged in the browser over the Rust capability, because
   `packages/core-wasm/src/redirect/plugin-signature.ts:1-3` re-exports `@embedpdf/plugin-signature`
   whole and only swaps `signaturePlugin` for the Rust factory (`F:packages/core-wasm/src/plugins.ts:167`).
   So `signatureState.read` (`U:packages/plugin/signature/src/state.ts:40-49`) calls three new
   capability members over the wire, and each must exist in `call_signature`
   (`F:crates/plugins/signature/src/harness.rs:535-620`) or the chrome breaks.
2. The same re-export means `trustedCertificates()` and `combineTrust()` are upstream's TypeScript in
   the browser. Their ports cross to Rust as plain objects whose functions are `$fn` handles. Two facts
   do not survive that crossing (section 6.2): `combineTrust`'s `[unconfigured]` symbol
   (`U:packages/core/signature/src/anchors.ts:255-256, :285-290`) and the identity of
   `TrustRequest.check` (`U:packages/core/signature/src/anchors.ts:117-123`).
3. Native trust is not a plugin setting today. `host_plugin` registers `trust` once as
   `SlotTrust(slot)` (`F:crates/plugins/signature/src/ffi/mod.rs:166`), and
   `ViewerHost::set_signature_trust` only writes the slot (`F:crates/epdf-viewer-host/src/lib.rs:699-703`).
   The `trust` setting never changes value, so upstream's "a change of trust checks again"
   (`U:packages/plugin/signature/src/sync/validation.ts:186-199`) would never fire on native. Section 7.2.
4. The plugin README's "settings are `{ key, mode, trust, allowCertify }`" is stale: the store holds
   seven keys (`F:crates/plugins/signature/src/services/settings.rs:188-198`). Not in scope to fix.
5. cloudpdf is carried in the fork tree as upstream TypeScript (`F:cloudpdf/{contract,engine,framework,plugin,sdk,server,server-modules,viewer,website}`); nothing in it is ported to Rust, and the 2026-12-14 plan says it "arrives by the merge alone" (`F:docs/superpowers/plans/2026-12-14-upstream-catchup.md:117`). Section 5.

## 1. Existing Rust layout (what this slice touches)

`crates/plugins/signature` (9,017 lines in `src/`), `epdf-plugin-signature`. One `impl` block per
upstream file on `SignatureCapability` (README "Shape").

- `src/contract.rs`: `SignatureSettings` (`:106-133`: `signing_key`, `mode`, `timestamp_authority`,
  `revocation`, `document_timestamp`, `trust`, `allow_certify`), `signature_defaults()` (`:136`),
  `SignatureConfig` with `Option<Option<_>>` per key (`:143-151`), `SignatureValidatedEvent { verdicts: Value }` (`:388-390`).
- `src/model.rs`: `SignatureState { verdicts: Option<Rc<Value>>, target, busy }` (`:21-28`),
  `initial_signature_state` (`:44`), `set_verdicts(state, verdicts)` (`:73`), `newly_invalidated`
  (`:109`, still the `basis == working-copy && summary == invalid` rule).
- `src/services/settings.rs`: the `PortTable` and its four handle kinds `$signatureKey`,
  `$signatureTrust`, `$signatureAuthority`, `$signatureRevocation` (`:23-26`), `encode` (`:143-168`),
  `decode` (`:170-186`), `defaults_json` (`:188-198`).
- `src/lib.rs:109`: `whole: ["signingKey", "timestampAuthority", "revocation", "trust"]`.
- `src/services/authority.rs:64`: `timestamp_trust()` returns `settings.trust`.
- `src/sync/validation.rs` (220 lines): `judge` (`:97-128`, `revocation: None` at `:119`), `publish`
  (`:131-139`), `validate_raw` (`:145-165`), `validate_in_background` (`:173-200`), `validate_now`
  (`:203`), `revalidate_soon` (`:209`). Test seam `replace_validator` (`:44-46`).
- `src/sync/signatures.rs`: `WORKING_COPY_EDITS` (`:39-48`), `VALIDATION_DATA_ADDED` (`:50`), the
  mirror's `changed` arm that validates on load or revalidates on a snapshot change (`:280-292`),
  `connect_signatures` (`:345-358`).
- `src/read/signatures.rs:206, :219`: `list_verdicts`, `get_verdict`.
- `src/services/events.rs:52`: `onInvalidationPredicted` from `newly_invalidated`.
- `src/harness.rs`: the conformance and browser adapter. `ScriptedTrust(anchors, timestamp_anchors)`
  (`:228-245`), `config_of` (`:337-373`), `changes_of` (`:379-406`), `call_signature` (`:535-`), the
  function table (`:791-`).
- `src/ffi/`: UniFFI surface for `epdf-viewer-host`. `ports.rs:117-120` `SignatureTrust::anchors()`
  (synchronous, DER list), `ForeignTrust` (`:172-181`), `SlotTrust` (`:189-204`). `settings.rs:4-48`
  `SignatureSettings` / `SignatureSettingsPatch`. `records.rs:644-672` `SignatureVerdict`,
  `:687-` `SignatureTimestampVerdict`, `:1204-1207` `SignatureEvent::Validated { verdicts }`.
  `mod.rs:102-125` `SignatureConfig`, `:132-171` `host_plugin`, `:228` `verdicts()`.
- Tests: `tests/validation.rs` (port of `test/sync/validation.test.ts` and `read/judging.test.ts`
  through `replace_validator`; `fn` list at `:199-373`), `tests/validation_engine.rs` (real core),
  `tests/behavior.rs`, `tests/ffi.rs`, `tests/ffi_settings.rs`, `tests/conformance.rs` (vector replay).
- Vectors: `F:tooling/plugin-conformance/vectors/plugins/signature.json.zst` (39 scenarios) and
  `signature-functions.json.zst` (14), from `F:tooling/plugin-conformance/src/suites/signature-plugin.ts`
  (2,621 lines; function cases at `:2563-2591`, `set-verdicts` at `:2581`).

Host callbacks today, two patterns:

- Browser and vectors: a JS function crosses as `{"$fn": n}`; the harness wraps it in a `Callback`
  and the plugin stores the resulting port in the registration's `PortTable` as a JSON handle
  (`{"$signatureTrust": n}`), so the settings store compares by identity
  (`F:crates/plugins/signature/src/services/settings.rs:1-60`). Bytes cross as `$bytes`
  (`F:packages/core-wasm/src/proxy.ts:1278`).
- Native: UniFFI foreign traits. Async ones answer through an `Arc<Completion>` built on
  `ForeignSettle` (signer: `F:crates/plugins/signature/src/ffi/ports.rs:71-112`; transport:
  `F:crates/plugins/signature/src/ffi/transport.rs:83-154`). Trust is the exception: synchronous
  `anchors() -> Result<Vec<Vec<u8>>, ViewerError>`, read from a slot per validation.

## 2. `packages/plugin/signature`, file by file

### 2.1 `src/contract.ts` (changed) → `src/contract.rs`

Upstream (`U:packages/plugin/signature/src/contract.ts`):

- `SignatureSettings.validationRevocation?: RevocationSource | null` (`:129`), doc: "Ask for missing
  issuer certificates and revocation answers when checking signatures, including on open. Requires
  `trust`. Answers are used for that check only. Off by default."
- `SignatureSettings.timestampTrust?: TrustPort | null` (`:147`): `null` uses `trust`.
- `SIGNATURE_DEFAULTS` gains `validationRevocation: null` (`:158`) and `timestampTrust: null` (`:161`).
- `SignatureValidatedEvent.documentVerdict: DocumentVerdict | null` (`:390`).
- `SignatureCapability.getDocumentVerdict(): DocumentVerdict | null` (`:450`),
  `hasPendingVerdicts(): boolean` (`:455`), `hasValidationFailed(): boolean` (`:457`).
- Type re-exports: `DocumentCoverage`, `DocumentVerdict`, `TrustAnchor`, `TrustAnchors`,
  `TrustedCertificate`, `TrustProblem`, `TrustRequest`, `TrustSource`, `TrustSourceGap`, `TrustUse`.
- `validate()` doc: "Only a check that applies to the current working copy and validation settings
  updates the viewer and fires `onValidated`."

Rust:

```rust
// contract.rs SignatureSettings (:106)
pub validation_revocation: Option<Rc<dyn RevocationSource>>,
pub timestamp_trust: Option<Rc<dyn TrustPort>>,
// SignatureConfig (:143)
pub validation_revocation: Option<Option<Rc<dyn RevocationSource>>>,
pub timestamp_trust: Option<Option<Rc<dyn TrustPort>>>,
// SignatureValidatedEvent (:388)
pub struct SignatureValidatedEvent { pub verdicts: Value, pub document_verdict: Value /* null or object */ }
```

`services/settings.rs`: encode/decode both keys through the existing tables (`revocation_json` for
`validationRevocation`, `trust_json` for `timestampTrust`); `defaults_json` adds
`"validationRevocation": null` and `"timestampTrust": null` in upstream's member order (after
`revocation` and after `trust`, `U:contract.ts:155-163`), since `getSettings` prints the object
(`F:crates/plugins/signature/src/harness.rs:544`). `named_handles` / `release_unnamed` must count the
two new members.

### 2.2 `src/signature.plugin.ts` (changed) → `src/lib.rs:109`

`whole: ['signingKey', 'timestampAuthority', 'revocation', 'validationRevocation', 'trust', 'timestampTrust']`
(`U:packages/plugin/signature/src/signature.plugin.ts:38-45`). Same list, same order, in Rust.

### 2.3 `src/services/authority.ts` (changed) → `src/services/authority.rs:64`

`timestampTrust = () => own ?? trust ?? undefined` (`U:packages/plugin/signature/src/services/authority.ts:39-42`).

```rust
pub(crate) fn timestamp_trust(&self) -> Option<Rc<dyn TrustPort>> {
    let s = self.settings();
    s.timestamp_trust.or(s.trust)
}
```

On native, `trust` is always `Some(SlotTrust)`; `SlotTrust::is_set()` (`F:ports.rs:201`) is how an
empty slot reads as no setting. The fallback must ask `is_set()` on the timestamp slot too (7.2).

### 2.4 `src/model.ts` (changed) → `src/model.rs`

Upstream (`U:packages/plugin/signature/src/model.ts`):

- `SignatureModel` gains `documentVerdict: DocumentVerdict | null` (`:23`), `verdictsPending: boolean`,
  `validationFailed: boolean`; `initialSignatureModel` sets `null`, `false`, `false` (`:36-38`).
- `setVerdicts(state, verdicts, documentVerdict)` (`:56-67`): unchanged only when `verdicts` and
  `documentVerdict` are the same objects and neither flag is set; otherwise sets both and clears both flags.
- `markVerdictsPending(state)` (`:70-75`): unchanged when already pending and not failed; else
  `verdictsPending: true, validationFailed: false`.
- `markValidationFailed(state)` (`:77-82`): unchanged when already failed, or when there are verdicts
  and nothing is pending; else `validationFailed: true`.
- `newlyInvalidated` (`:101-111`): keeps a verdict only when `verdict.invalidationPredicted` is true,
  then the old "not already invalid before" rule.

Rust:

```rust
pub struct SignatureState {
    pub verdicts: Option<Rc<Value>>,
    pub document_verdict: Option<Rc<Value>>,
    pub verdicts_pending: bool,
    pub validation_failed: bool,
    pub target: Option<Rc<Value>>,
    pub busy: bool,
}
pub fn set_verdicts(state: &Rc<SignatureState>, verdicts: Option<Rc<Value>>, document_verdict: Option<Rc<Value>>) -> Rc<SignatureState>;
pub fn mark_verdicts_pending(state: &Rc<SignatureState>) -> Rc<SignatureState>;
pub fn mark_validation_failed(state: &Rc<SignatureState>) -> Rc<SignatureState>;
pub fn newly_invalidated(previous: Option<&Value>, next: &Value) -> Vec<Value>; // reads "invalidationPredicted" with JS truthiness
```

`SignatureState::from_json` (`F:model.rs:33`) and the printed state must carry the three members in
upstream's order (`verdicts, documentVerdict, verdictsPending, validationFailed, target, busy`,
`U:model.ts:20-31`), since vectors print state. `same()` (`F:model.rs:61`) is the `===` for both
`Rc` members.

Tests (`U:packages/plugin/signature/test/model.test.ts`):
- `newlyInvalidated names only the verdicts unsaved edits turned invalid` (`:80`), replaces the old
  `...only working-copy verdicts...`.
- `newlyInvalidated leaves out a signature that is invalid in the loaded file` (`:93`).
Target: function vectors (section 4) plus unit tests in `F:crates/plugins/signature/src/model.rs`
`#[cfg(test)]`.

### 2.5 `src/state.ts` (changed) → no Rust file; `call_signature` members

`signatureState.read` adds `documentVerdict: signature.getDocumentVerdict()`,
`verdictsPending: signature.hasPendingVerdicts()`, `validationFailed: signature.hasValidationFailed()`
(`U:packages/plugin/signature/src/state.ts:40-49`), `empty` adds `null, false, false` (`:51-62`).
The TS runs in the browser as is (0.1). Rust needs:

- `src/read/signatures.rs`: `pub fn get_document_verdict(&self) -> Option<Rc<Value>>`,
  `pub fn has_pending_verdicts(&self) -> bool`, `pub fn has_validation_failed(&self) -> bool`
  (`U:packages/plugin/signature/src/read/signatures.ts:121-123`).
- `src/harness.rs` `call_signature`: arms `"getDocumentVerdict"`, `"hasPendingVerdicts"`,
  `"hasValidationFailed"`.

### 2.6 `src/read/signatures.ts` (changed)

Covered by 2.5.

### 2.7 `src/controller.ts` (changed) → `src/controller.rs`

`connect()` calls `validation.connect()` before `signatures.connect()`
(`U:packages/plugin/signature/src/controller.ts:75-79`). Order matters: the settings listener
registers first.

### 2.8 `src/sync/signatures.ts` (changed) → `src/sync/signatures.rs`

- `WORKING_COPY_EDITS` and `VALIDATION_DATA_ADDED` are deleted (`U:@5783 :35-46`). Delete
  `F:crates/plugins/signature/src/sync/signatures.rs:39-50`.
- The mirror's `changed` now only validates on load: `if (cause === 'load' && ctx.isOpen() && hasSignedField(next.snapshot)) validateNow();`
  (`U:packages/plugin/signature/src/sync/signatures.ts:120`). The `else if previous.snapshot !== next.snapshot revalidateSoon()` arm goes
  (`F:sync/signatures.rs:280-292`).
- `connect()` (`U:sync/signatures.ts:150-158`): every document event except `signatures.prepared` and
  `signatures.cancelled` calls `revalidateSoon()` when a field is signed. Comment verbatim: "A parked
  signing leaves the document untouched. Every other change can affect the bytes a save would write
  or the evidence a reader sees. Invalidate before waiting for a field or version reload, including
  after a gap in the event stream." Rust: `F:sync/signatures.rs:345-358`.

### 2.9 `src/sync/validation.ts` (rewritten, 185-line diff) → `src/sync/validation.rs`

Upstream (`U:packages/plugin/signature/src/sync/validation.ts`):

- `interface Judgement { verdicts; documentVerdict }` (`:27-30`).
- `let inputVersion = 0;` (`:41`) "Counts changes to the document and validation settings, including
  edits during the debounce interval." `let running = 0;` "Every judgement in progress, including those
  requested by a caller."
- `judge` (`:53-88`): reads `{ trust, validationRevocation }` once; imports
  `{ documentVerdict, validateSignatures }`; passes `revocation` only when both are set, wrapped in a
  guard whose `fetch` throws `new Error('signature validation settings changed or the check ended')`
  when the signal aborted, the document closed, or either setting changed by identity (`:66-82`);
  returns `{ verdicts, documentVerdict: documentVerdict(verdicts) }`.
- `canPublish(until, judgedUnder)` (`:93-103`): false when `judgedUnder !== inputVersion`; true for a
  working-copy check; a `persisted` check publishes only when nothing is pending or failed, the document
  has no unsaved changes, and no current verdict has `modifications.basis === 'working-copy'`.
- `publish(judgement, judgedUnder)` (`:105-109`): `setVerdicts(..., verdicts, documentVerdict)`, then
  emits `{ verdicts, documentVerdict }` only if open and `judgedUnder === inputVersion`.
- `cancelled(error)` = `operation-cancelled` or `instance-closed` (`:111-112`).
- `check(options, commit)` (`:114-143`): snapshot `inputVersion`, `running++`; on success commit
  `publish` if `canPublish`; on a non-cancel error commit `markValidationFailed` if open and
  `canPublish`, then rethrow; `running--` in `finally`. Closed check keeps the message
  `'the document closed during validate()'`.
- `validate(options)` = `check(options, effect => effect())`.
- `validateInBackground` runs `check({ signal: run.signal }, run.commit)` on the `validation` lane;
  logs `'[signature] validation failed:'` for non-cancel errors.
- `invalidate()` (`:159-166`): returns false when closed; `++inputVersion`, `cancelScheduled()`,
  `background.cancel()`, `markVerdictsPending`; returns `isOpen && version === inputVersion`.
- `revalidateSoon` (`:178-185`): `if (!invalidate()) return;` then the 300 ms timer.
- `connect()` (`:186-199`): on `onSettingsChanged` whose `changedKeys` has `trust` or
  `validationRevocation`: return when nothing is judged, failed, pending or running; else
  `if (invalidate()) validateInBackground()`. `REVALIDATE_DELAY_MS = 300` unchanged.

Rust (`F:crates/plugins/signature/src/sync/validation.rs`):

```rust
struct Judgement { verdicts: Rc<Value>, document_verdict: Option<Rc<Value>> }

// on the capability's core (controller.rs), beside cancel_revalidate:
input_version: Cell<u64>,
running: Cell<u32>,

fn judge(&self, options: SignatureValidateOptions) -> Promise<Option<Judgement>>;
fn can_publish(&self, until: Option<&str>, judged_under: u64) -> bool;
fn publish(&self, judgement: &Judgement, judged_under: u64);
fn check(&self, options: SignatureValidateOptions, commit: Rc<dyn Fn(Box<dyn FnOnce()>)>) -> Promise<Rc<Value>>;
pub(crate) fn validate_raw(&self, options: SignatureValidateOptions) -> Promise<Rc<Value>>; // check with immediate commit
fn invalidate(&self) -> bool;
pub(crate) fn connect_validation(&self) -> Result<(), Error>; // settings listener

/// The guard around `validationRevocation` for one check.
struct CheckRevocation {
    source: Rc<dyn RevocationSource>,
    trust: Rc<dyn TrustPort>,
    signal: Option<AbortSignal>,
    cap: Weak<Core>,
}
impl RevocationSource for CheckRevocation { fn fetch(&self, request: RevocationRequest) -> Promise<Vec<u8>>; }
const VALIDATION_SETTINGS_CHANGED: &str = "signature validation settings changed or the check ended";
```

The guard compares settings by `Rc::ptr_eq`, as `!==` does. The error is a plain `Error` (no code),
which the core reports as a source failure. Dependencies on the core map:
`epdf_signature_core::document_verdict(&Value) -> Value` (port of
`U:packages/core/signature/src/document-verdict.ts:124`), and `ValidateOptions.revocation` meaning
"fetch missing issuers and answers for this check" (`U:packages/core/signature/src/verdict.ts`
`validateWithPool`). `SignatureValidateOptions.until` already exists.

`run.commit` takes a closure; `check` needs it as a parameter, which the kernel's `latest` lane gives
(`F:sync/validation.rs:173-200` uses `run.commit(|| ...)`).

Tests (`U:packages/plugin/signature/test/sync/validation.test.ts`, all to
`F:crates/plugins/signature/tests/validation.rs` over `replace_validator`):

| Upstream test | Line |
|---|---|
| `a complete settings object can omit timestamp trust and validation lookups` | `:99` |
| `rechecks when validation lookups change and drops a late answer after opt-out` | `:114` |
| `the whole document's verdict` / `is made from the verdicts, published with them and sent with onValidated` | `:196` |
| `... / is null for a document with nothing signed` | `:214` |
| `... / follows the newer verdicts when the older judgement ends last` | `:225` |
| `the judgements a caller asks for` / `a failed saved-file check leaves the pending working-copy check alone` | `:271` |
| `... / a saved-file check cannot settle a pending edit or clear its failure` | `:281` |
| `a manual check started before an edit cannot replace the result after it` | `:356` |
| `hides old verdicts and ignores an older check while edits are still arriving` | `:372` |
| `a late failure from before an edit cannot mark a newer result as failed` | `:403` |
| `a change of trust` / `does not schedule a second check when a pending edit triggers a change of trust` | `:436` |
| `... / marks the verdicts pending at once, and judges again` | `:452` |
| `... / a check asked for by hand that ends late resolves, and publishes nothing` | `:466` |
| `... / marks a replacement pending even when the first check failed` | `:488` |
| `... / marks a replacement pending when the first check is still running` | `:507` |
| `... / replaces a first manual check if trust changes while it runs` | `:523` |
| `... / does not emit an old verdict when a state listener changes trust as it lands` | `:537` |
| `... / with nothing judged and nothing running, judges nothing` | `:556` |
| `... / another setting judges nothing again` | `:563` |
| `... / ignores a late failure under superseded trust` | `:571` |
| `... / a failure leaves old verdicts pending until a successful retry` | `:586` |

The eleven existing tests in that file (`:142-195`, `:241-355`) keep their Rust twins
(`F:tests/validation.rs:199-373`); their fake verdicts gain `persistedSummary` and
`invalidationPredicted`, as `U:packages/plugin/signature/test/read/judging.test.ts:45-46` now does.
The `rechecks when validation lookups change...` case needs the validator seam to see
`ValidateOptions.revocation`, so `Validator` (`F:sync/validation.rs:35`) must pass it through.

### 2.10 `src/index.ts` (changed)

Re-exports `certificateSubject`, `combineTrust`, `trustedCertificates`, type `CertificateSubject`
(`U:packages/plugin/signature/src/index.ts:6-25`). No Rust counterpart in the plugin crate; the core
map owns their Rust ports. In the browser they come from TS (0.2).

### 2.11 `test/signature.test.ts` (changed, +216)

| Upstream test | Line | Target |
|---|---|---|
| `timestampTrust says which authorities may timestamp a seal, apart from trust` | `:1349` | new vector scenario `timestamp-trust-for-a-seal` (sign with a timestamp authority, `trust` vouching and `timestampTrust` not, refused) |
| `does not warn about a signature that is invalid in the loaded file` | `:2113` | `tests/behavior.rs` (fake verdicts with `invalidationPredicted: false`, `summary: invalid`; no `onInvalidationPredicted`) |
| `checks a signed file on open when the app provides a validation source` | `:2240` | `tests/validation_engine.rs` (real core; needs the core's issuer fetching) |
| `uses only the opt-in validation source for a signed file and leaves the file untouched` | `:2254` | same file; asserts `revocation` is never asked and no `addValidationInfo` write |

### 2.12 `test/read/judging.test.ts` (fixture only)

Fake verdict gains `persistedSummary` and `invalidationPredicted: false` (`:45-46`). Update the Rust
twin's helper (`F:tests/validation.rs:45-56`).

## 3. `packages/framework/angular/signature` (changed) → none

`EpdfSignature` adds `getDocumentVerdict`, `hasPendingVerdicts`, `hasValidationFailed` to its method
list and three signals (`U:packages/framework/angular/signature/src/signature.ts:33-58`). Arrives by
merge. It reaches the Rust plugin through `core-wasm`, so the three harness arms in 2.5 are what it
needs. No Angular test in range.

## 4. Plugin vectors

Generator: `F:tooling/plugin-conformance/src/suites/signature-plugin.ts`. After the merge the
generator imports upstream's TS plugin, so regenerated traces follow upstream automatically; the work
is new cases and the Rust replay.

- Function cases (`:2563-2591`): `setVerdicts` now takes three arguments; `set-verdicts` (`:2581`)
  becomes `[S0, [], null]`. Add `mark-verdicts-pending` (from `S0`, from a pending state, from a failed
  state), `mark-validation-failed` (from `S0`, with verdicts and nothing pending, with verdicts and
  pending), `set-verdicts-clears-flags`, and `newly-invalidated-*` over `invalidationPredicted`.
  Rust: `F:crates/plugins/signature/src/harness.rs:791` function table.
- Scenarios whose traces change: `validate-and-the-invalidation-edge` (`:1068`, the edge now reads
  `invalidationPredicted` from the real core), `document-events` (`:1151`, every event but
  prepared/cancelled revalidates and marks pending at once), `nothing-signed-is-never-re-judged`
  (`:1192`), `background-failures-are-reported` (`:1200`, now also `validationFailed`), every scenario
  that prints `getSettings` (two new keys), every `onValidated` payload (`documentVerdict`).
- New scenarios: `trust-change-marks-pending-and-rejudges`, `validation-revocation-opt-in`,
  `timestamp-trust-for-a-seal`, `document-verdict-on-validated`, `retry-after-a-failed-check`.

Run in the container: `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors && cargo test -p epdf-plugin-signature --test conformance`.

## 5. cloudpdf

Upstream changes 99 files under `cloudpdf/` (2,510 insertions). The signature-relevant ones:
`cloudpdf/server` gains an opt-in trust-list relay at `GET /v1/trust-lists/{list}` from
`@embedpdf/core-trust-lists/server` (`registerTrustListRoutes`, `TRUST_LISTS_ROUTE`,
`TrustListRouteOptions`), enabled by `CLOUDPDF_TRUST_LISTS=1` or `trustLists` in `buildApp()`;
`CLOUDPDF_TRUST_PROXY=1` now trusts one hop (commit `3d0a0c7154`); `cloudpdf/engine/test` adds
`signatures-cloud.test.ts` and `signatures-validation-info-cloud.test.ts` cases; the generated SDK and
`openapi.json` follow. The fork carries all of `cloudpdf/` as upstream TS and ports none of it
(no crate references it; `F:docs/superpowers/plans/2026-12-14-upstream-catchup.md:117`). So: merge only.
One consequence: `cloudpdf/server/package.json` now depends on `@embedpdf/core-trust-lists`
(`workspace:*`), so the merge must bring `packages/core/trust-lists` in for `pnpm install` and the
server's typecheck to pass, whatever is decided about porting trust-lists.

## 6. viewer/main and viewer/chrome (merge; checked in the Rust viewer)

Per the 2026-11-30 ruling D-2 (`F:docs/superpowers/plans/2026-11-30-upstream-catchup.md:86-92`), these
arrive by merge and are checked in the Rust viewer (`packages/rust-viewer-bundle`, `@embedpdf/viewer` on
`core-wasm`, driven through `examples/rust-kernel-eval`; precedent CU-C7 at
`F:docs/superpowers/plans/2026-11-30-upstream-catchup.md:154-163`).

### 6.1 What changed

- `packages/viewer/main/src/kernel/index.ts:83-114`: re-exports `combineTrust`, `trustedCertificates`,
  type `TrustedCertificate` from `@embedpdf/viewer-chrome`.
- `packages/viewer/chrome/src/features.ts`: `FEATURE_PARTS.signatures = ['signing', 'checking', 'statusBar']`
  (`:23`); `START_OFF_FEATURES` adds `'signatures.statusBar'` (`:56`); `featuresOffOf` forces it off
  unless `features['signatures.statusBar'] === true` (`:234-236`), so `signatures: true` alone never
  shows it.
- `config/chrome.ts:181-191`: layout bar `signatures` placed `with: 'main'`, item
  `{ custom: 'signature-status', command: 'signature:status', grow: true }`, `importance: 5`.
- `config/commands.ts:801-814`: command `signature:status`, `labelKey: 'panels.signatures'`,
  `icon: 'signature'`, `categories: ['signatures.statusBar']`, toggles the `signatures` panel,
  `enabled` asks `CommandsToken.canExecute(panelCommandOf('signatures'), documentId)`, `visible` when
  `listSignatures().length > 0`.
- New UI: `ui/signature-status.tsx` (153 lines, reads `documentVerdict`, `verdictsPending`,
  `validationFailed` from `useSignatureState`, retry via `validate()`), `ui/signature-headline.ts`
  (`headlineOf`, `documentHeadlineOf`, `HEADLINE_KEYS`, `HEADLINE_TONES`), `ui/signature-names.ts`
  (`nameRowsOf`, `timestampAuthorityOf`), `ui/signature-inspector.tsx` (+218: trust source, gaps,
  certificate path, `revocationAnswered`, qualified rows), `ui/signatures-panel.tsx` (+64: retry,
  pending), `ui/toolbar.tsx:497` (`'signature-status'` custom item), `viewer.tsx:141` doc.
- Locales: 15 files, 29 keys each in English (`U:packages/viewer/chrome/src/locales/en.ts:745-825`),
  for example `signaturesValidationFailed: 'Validation failed'`, `signaturesRetry: 'Try again'`,
  `verdictValidUnchecked: 'Valid, signer not checked'`, `trustGap: '{source} could not be used. The answer may change.'`,
  `qualifiedSignature: 'Qualified electronic signature'`, `qualifiedSeal: 'Qualified electronic seal'`,
  `qualifiedTimestamp: 'Qualified timestamp'`, `documentVerdictValid: 'Signed, all signatures are valid'`,
  `documentCertifiedBy: 'Certified by {name}'`. Data for the i18n plugin; nothing to port.

The chrome calls, on the Rust plugin through `core-wasm`: `getDocumentVerdict`, `hasPendingVerdicts`,
`hasValidationFailed` (via `signatureState`), `listVerdicts`, `getVerdict`, `validate`, and the
commands plugin's `canExecute` (exists, `F:crates/plugins/commands/src/harness.rs:618`). It reads
verdict members `shownSummary`, `persistedSummary`, `invalidationPredicted`, `trustedThrough.name`,
`trustGaps`, `path` (bytes), `revocationAnswered`, `signerName`, `qualification`, and on the document
verdict `decidedBy`, `coverage.complete`, `coverage.last.modifications.verdict`, `certification`. All
of them come from `epdf-signature-core`'s verdict JSON (core map). `path` must cross as `$bytes` so
`certificateSubject()` (TS) can read it.

### 6.2 Browser trust port: what breaks at the crossing

`F:crates/plugins/signature/src/harness.rs:228-245, :337-406` reads only `anchors` and
`timestampAnchors` off a trust object. Upstream's helpers return ports whose real answer is
`trustAnchors(request)` and, for list sources, `qualification(request)`
(`U:packages/core/signature/src/trust.ts:40-79`); `trustedCertificates` returns `anchors: async () => []`
(`U:anchors.ts:242-246`). With today's harness, a viewer that sets `plugins.signature.trust` to
`trustedCertificates([...])` gets no anchors at all: every verdict is `unknown`. Needed:

1. `ScriptedTrust` gains `trust_anchors: Option<Callback>` and `qualification: Option<Callback>`;
   `config_of` and `changes_of` read `trustAnchors` and `qualification` `$fn`s.
2. `TrustRequest` to JSON: `{ use, at, atKind, check, certificate: $bytes, candidates: [$bytes] }`.
   `check` must be the same JS object for every request of one check. Rust can mint one id per
   `validate_signatures` call and `core-wasm` can map ids to a fresh `{}` it keeps until the check's
   promise settles. Without that, `@embedpdf/core-trust-lists`' "answer one check from one version"
   (commit `bb5c278ef5`) degrades to per-request versions.
3. `combineTrust`'s `[unconfigured]` symbol is dropped by JSON, so a combination of unconfigured
   ports reads as configured with no anchors: problem `no-path`/`untrusted` instead of
   `none-configured`/`unknown`. Two fixes: `core-wasm` redirects `combineTrust` and
   `trustedCertificates` to factories that build the Rust ports (`{"$trust": {"kind": "certificates", ...}}`
   / `{"kind": "combine", "ports": [...]}`) so only leaf ports cross as `$fn`; or the answer carries a
   plain `unconfigured: string` member the Rust reader honours. The first is closer to how `stamp`
   and `i18n` handle their callbacks and keeps `combineTrust`'s gap rules in one place (Rust).

### 6.3 viewer/main tests

| Upstream test file | Lines | Target |
|---|---|---|
| `test/signature-trust.test.ts` (new, 657) | `:357-619`, 12 cases (`checks revocation on request without enabling signing-time storage`, `a trusted signer: the source that vouches...`, `a qualified electronic signature and timestamp say so; nothing else does`, `keeps stale results hidden after validation fails and lets the user retry`, `a change of trust checks again...`, ...) | Rust viewer check (6.4); the pending/failed/retry ones also as plugin tests 2.9 |
| `test/signature-unsaved-edits.test.ts` (new, 717) | `:382-674`, 12 cases (`a valid signature and an unsaved edit it forbids: valid, invalid once saved`, `the status bar hides the old result immediately after an edit`, `shows the bar only on request...`, `fits the complete warning and panel button in a narrow viewer`, ...) | Rust viewer check |
| `test/signature-names.test.ts` (new, 425) | `:228-404`, 11 cases | Rust viewer check |
| `test/chrome/signature-headline.test.ts`, `chrome/signature-names.test.ts` (new) | pure functions over verdict objects | run as is with the merge (TS unit tests, no kernel) |
| `test/chrome/features.test.ts`, `feature-catalog.test.ts`, `live-config.test.ts`, `helpers/viewer-host.ts` | `signatures.statusBar` start-off | run as is |

The three new browser files drive `dist` of `@embedpdf/viewer` (upstream's TS kernel) in a headless
browser. Pointing them at the Rust bundle is not something the fork has done for earlier viewer tests
as far as could be found; the precedent is the manual CU-C7 drive of `rust-kernel-eval`.

### 6.4 Rust viewer check list

In `rust-kernel-eval` after `build:all`: status bar off with `signatures: true`, on with
`'signatures.statusBar': true`; an edit hides the bar's verdict until the recheck; a failed check
shows "Validation failed" and "Try again" in the bar and the panel; `trustedCertificates([root])`
makes a signer "Trusted" with the source named; `combineTrust()` with nothing configured reads
"Not checked" (catches 6.2 item 3); the inspector's "Show certificates" lists the path. Qualified
rows need a source with `qualification`; without the trust-lists package in the browser, use a test
port (`@embedpdf/core-trust-lists` test list) or skip and list it.

Also: `packages/rust-viewer-bundle/src/index.ts` exports only `createViewer`, `initKernel`,
`buildInfo`, `kernelCounts` (map-kernel.md item 5), so a bundle consumer cannot import
`trustedCertificates`/`combineTrust` today. Add them to the bundle's exports and hand-written
`types/index.d.ts` if the bundle should configure trust.

## 7. Native (epdf-viewer-host and wrappers)

### 7.1 ffi records (`crates/plugins/signature/src/ffi/records.rs`)

Deserialized from the core's verdict JSON with serde, so every new member is `#[serde(default)]` or
`Option`.

```rust
// SignatureVerdict (:644) gains
pub signer_name: Option<String>,
pub persisted_summary: SignatureSummary,
pub invalidation_predicted: bool,
pub shown_summary: SignatureSummary,
pub trust_problem: Option<SignatureTrustProblem>,
pub trusted_through: Option<SignatureTrustSource>,
pub trust_gaps: Vec<SignatureTrustSourceGap>,
pub path: Option<Vec<Vec<u8>>>,
pub revocation_answered: bool,
pub qualification: Option<SignatureQualification>,
// SignatureTimestampVerdict (:687) gains trust_problem, trusted_through, trust_gaps, path,
// revocation_answered, qualification: Option<SignatureTimestampQualification>

#[derive(uniffi::Enum)] #[serde(rename_all = "kebab-case")]
pub enum SignatureTrustProblem { NoneConfigured, SourceUnavailable, SourceOutOfDate, NoPath, OutsideDates, OutsideLimits, NotForSigning, NotForTimestamping, Other }
#[derive(uniffi::Enum)] #[serde(tag = "kind", rename_all = "kebab-case")]
pub enum SignatureTrustSource {
    App { name: String },
    EuTrustedList { name: String, country: String, provider: String, service: String, service_type: String, publisher_checked: bool, issued_at: String, refreshed_at: String },
    AdobeApproved { name: String, publisher_checked: bool, issued_at: String, refreshed_at: String },
    AdobeEu { name: String, country: Option<String>, publisher_checked: bool, issued_at: String, refreshed_at: String },
    TrustList { name: String, list: String },
    #[serde(other)] Other { name: String }, // serde(other) needs a unit variant: read unknown kinds by hand
}
pub struct SignatureTrustSourceGap { pub source: SignatureTrustSource, pub reason: SignatureTrustGapReason, pub detail: Option<String> }
pub enum SignatureTrustGapReason { NotLoaded, OutOfDate, NotAuthentic, NotUnderstood, Other }
pub enum SignatureQualifiedStatus { Qualified, NotQualified, Unknown }
pub struct SignatureQualification { signature, kind: Option<SignatureQualifiedKind>, certificate: SignatureCertificateQualification, device: Option<SignatureQualifiedStatus>, problem: Option<SignatureQualificationProblem>, warnings: Vec<SignatureQualificationWarning>, gaps: Vec<SignatureTrustSourceGap> }
pub struct SignatureTimestampQualification { timestamp, authority, when_judged: SignatureAuthorityAt, when_stamped: SignatureAuthorityAt, services: Vec<SignatureTrustSource>, problem, warnings, gaps }
pub struct SignatureDocumentCoverage { pub last: SignatureVerdict, pub complete: bool }
pub struct SignatureDocumentVerdict { pub summary, pub persisted_summary, pub shown_summary: SignatureSummary, pub invalidation_predicted: bool, pub decided_by: SignatureVerdict, pub coverage: SignatureDocumentCoverage, pub certification: Option<SignatureVerdict> }
// SignatureEvent::Validated (:1204) gains document_verdict: Option<SignatureDocumentVerdict>
```

Enum values verbatim from `U:packages/core/signature/src/anchors.ts:54-66, :152-156, :179-188` and
`U:packages/core/signature/src/qualification.ts` (`QualificationProblem` 17 values, `QualificationWarning`
4). Unknown values read as `Other` (upstream: "Read a value you don't know as `other`").

`SignatureHandle` (`F:ffi/mod.rs`): `pub async fn document_verdict(&self) -> Result<Option<SignatureDocumentVerdict>, ViewerError>`,
`pub async fn has_pending_verdicts(&self) -> Result<bool, ViewerError>`,
`pub async fn has_validation_failed(&self) -> Result<bool, ViewerError>`. Native UIs re-read these
on `ViewerDelegate.state_changed` as they do the other state; upstream adds no event for pending or
failed, so none here.

`ffi/settings.rs`: `SignatureSettings` gains `has_validation_revocation: bool`, `has_timestamp_trust: bool`;
`SignatureSettingsPatch` gains `validation_revocation: Option<SignatureRevocationRoute>`,
`clear_validation_revocation: bool`. `SignatureConfig` (`F:ffi/mod.rs:102`) gains
`validation_revocation: Option<SignatureRevocationRoute>`. Doc text for the knob, from upstream:
"Requires `trust`. Answers are used for that check only. Off by default."

### 7.2 Native trust port (`ffi/ports.rs`, `epdf-viewer-host`)

Today: `SignatureTrust::anchors()` synchronous (`F:ports.rs:117-120`). Upstream's port is async and
richer. Proposal, following the signer's completion pattern:

```rust
#[derive(uniffi::Enum)] pub enum SignatureTrustUse { Signatures, Certification, Timestamps }
#[derive(uniffi::Record)] pub struct SignatureTrustRequest { pub use_: SignatureTrustUse, pub at: String, pub at_kind: SignatureValidationTimeKind, pub check: u64, pub certificate: Vec<u8>, pub candidates: Vec<Vec<u8>> }
#[derive(uniffi::Record)] pub struct SignatureTrustAnchor { pub certificate: Vec<u8>, pub uses: Vec<SignatureTrustUse>, pub source: SignatureTrustSource, pub signers: Option<Vec<Vec<u8>>>, pub policies: Option<Vec<String>>, pub policies_on: Option<SignaturePoliciesOn>, pub periods: Option<Vec<SignatureTrustPeriod>> }
#[derive(uniffi::Record)] pub struct SignatureTrustAnswer { pub anchors: Vec<SignatureTrustAnchor>, pub missing: Vec<SignatureTrustSourceGap>, pub candidates: Vec<Vec<u8>>, pub restrictions: Vec<SignatureTrustAnchor> }

#[uniffi::export(with_foreign)]
pub trait SignatureTrustSource: Send + Sync {
    fn trust_anchors(&self, request: SignatureTrustRequest, completion: Arc<SignatureTrustCompletion>);
}
// SignatureTrustCompletion { finish(answer), fail(detail), fail_with(HostFailure) } over ForeignSettle

#[derive(uniffi::Record)] pub struct SignatureTrustedCertificate { pub certificate: Vec<u8>, pub uses: Option<Vec<SignatureTrustUse>>, pub signers: Option<Vec<Vec<u8>>>, pub name: Option<String> }
#[uniffi::export] fn trusted_certificates(entries: Vec<SignatureTrustedCertificate>) -> Result<Arc<SignatureTrustPort>, ViewerError>; // InvalidArg "trustedCertificates(): entry {i} holds no certificate that can be read: ..."
#[uniffi::export] fn combine_trust(ports: Vec<Arc<SignatureTrustPort>>) -> Arc<SignatureTrustPort>;
#[uniffi::export] fn foreign_trust(source: Arc<dyn SignatureTrustSource>) -> Arc<SignatureTrustPort>;
```

`SignatureTrustPort` is an opaque Rust object wrapping `Rc<dyn TrustPort>` built on the kernel thread
(it holds an `Rc`, so it must be built lazily from a `Send` description, or hold the description and
build per registration). The old `SignatureTrust` keeps working as "every anchor, every use,
`source: app`", the meaning `anchors()` has upstream for a port without `trustAnchors`
(`U:anchors.ts:360` `certificateAnchorsFor`). Qualification on native: only a port with
`qualification` answers it; until trust-lists is ported or a host source exists, native verdicts carry
`qualification: None`. That is the "leave TS-only and let native apps supply anchors" outcome named in
the trust-lists scoping.

Invalidation on a trust change (0.3): `ViewerHost::set_signature_trust` must, after writing the slot,
post to the kernel thread and for the signature registration call
`update_settings(SignatureConfig { trust: Some(Some(Rc::new(SlotTrust(slot)))) , ..})` with a fresh
`Rc`, so the settings store sees a new value and fires `onSettingsChanged` with `trust`. Same for the
new `set_signature_timestamp_trust` (a second slot in `SignatureSlots`,
`F:crates/epdf-viewer-host/src/session.rs:18-25`). Test in `crates/epdf-viewer-host/tests/viewer_host.rs`:
validate, set trust, `has_pending_verdicts()` is true at once, then a `Validated` event with the new
trust.

### 7.3 Per-wrapper API

| Upstream | Swift (`platforms/apple/.../Plugins/Signature.swift`) | Kotlin (`.../com/embedpdf/Signature.kt`) | .NET (`platforms/dotnet/EmbedPDF.Viewer/Plugins/Signature*.cs`) | Browser (`epdf-web`/`core-wasm`) |
|---|---|---|---|---|
| `getDocumentVerdict()`, `documentVerdict` state | `func documentVerdict() async throws(PDFError) -> SignatureDocumentVerdict?` next to `verdicts()` (`:436`); typealias | `suspend fun documentVerdict()` next to `:669`; typealias | `GetDocumentVerdictAsync` next to `Signature.cs:62`; hand record in `Signature.Types.cs` + `Ffi.ToPublic` in `Signature.Ffi.cs` | harness arm (2.5) |
| `hasPendingVerdicts()`, `hasValidationFailed()` | two `async` funcs | two `suspend fun` | `HasPendingVerdictsAsync`, `HasValidationFailedAsync` | harness arms |
| `onValidated.documentVerdict` | `SignatureEvent.validated(verdicts:documentVerdict:)` (generated) | generated | `SignatureEvent` mapping in `Signature.Ffi.cs` | `SignatureValidatedEvent` JSON |
| verdict: `signerName`, `persistedSummary`, `shownSummary`, `invalidationPredicted`, `trustProblem`, `trustedThrough`, `trustGaps`, `path`, `revocationAnswered`, `qualification` | generated record; add typealiases for new enums and records | generated; typealiases | `SignatureVerdict` positional record (`Signature.Types.cs:386`) grows ten members; every new enum and record mapped by hand | core JSON |
| `trust` with uses/sources (`trustedCertificates`) | `TrustAnchors` (`KeychainSigner.swift:215`) gains `uses:` and `name:`; add `TrustedCertificates`, `combineTrust` | `TrustAnchors.kt:20` same | `TrustAnchors.cs:13` same; `ISignatureTrust` (`Signature.Ports.cs:60`) gains async `TrustAnchorsAsync` | 6.2 |
| `timestampTrust` | `setTimestampTrust(_:)` beside `setTrust` (`:698`) | `PdfViewer.setTimestampTrust` beside `:909` | `SetTimestampTrust` beside `Signature.cs:317` | settings key |
| `validationRevocation` | `SignatureConfig.validationRevocation`, `SignatureSettingsPatch` (generated) | generated | `SignatureSettings` record (`Signature.Types.cs:189`), `SignatureSettingsPatch` (`:192`), `ToPublic` (`Signature.Ffi.cs:67`) | settings key, `$signatureRevocation` handle |
| a trust change marks pending and rechecks | via 7.2 in viewer-host; test in `SignatureTests.swift` | `SignatureTest.kt` | `SignatureTests.cs` | plugin |
| retry after a failure | `validate()` already exists (`:505`) | exists (`:731`) | exists (`Signature.cs:117`) | exists |

.NET is the most work: it mirrors every generated record by hand (`Signature.Types.cs` 745 lines,
`Signature.Ffi.cs` 170). Swift and Kotlin mostly add typealiases and three methods.

## 8. Proposed sub-tasks

Each is one commit with its tests. Container commands unless marked Mac. Order: S1 to S4 need the
core map's verdict fields and `document_verdict` first; S5 needs the core's richer `TrustPort`.

| # | Commit | Files | Test command | Days |
|---|---|---|---|---|
| S1 | `feat(epdf-plugin-signature): document verdict and pending/failed state in the model` | `model.rs`, `read/signatures.rs`, `harness.rs` (3 arms, function table), suite function cases | `cargo test -p epdf-plugin-signature model && pnpm --filter @embedpdf/tooling-plugin-conformance run vectors && cargo test -p epdf-plugin-signature --test conformance` | 0.5 |
| S2 | `feat(epdf-plugin-signature): validationRevocation and timestampTrust settings` | `contract.rs`, `services/settings.rs`, `lib.rs:109`, `services/authority.rs`, `harness.rs` config/changes | `cargo test -p epdf-plugin-signature` | 0.5 |
| S3 | `fix(epdf-plugin-signature): invalidate at once, recheck on a trust change, publish only current checks` | `sync/validation.rs`, `sync/signatures.rs`, `controller.rs`, `tests/validation.rs` (21 new cases), `tests/behavior.rs` | `cargo test -p epdf-plugin-signature --test validation --test behavior` | 1.5 |
| S4 | `test(epdf-plugin-signature): vectors for trust changes, opt-in lookups and the document verdict` | suite scenarios, regenerated `.json.zst`, `tests/validation_engine.rs` (2 opt-in cases) | `pnpm --filter @embedpdf/tooling-plugin-conformance run vectors:check && cargo test -p epdf-plugin-signature` | 1 |
| S5 | `feat(epdf-web,core-wasm): trust ports with uses and sources cross to the Rust plugin` | `harness.rs` `ScriptedTrust`, request `check` ids, `core-wasm` redirect of `trustedCertificates`/`combineTrust`, new `packages/core-wasm/test/signature-trust.test.ts` | `pnpm --filter @embedpdf/core-wasm build:wasm && cd packages/core-wasm && npx vitest run signature-trust` and `CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER=wasm-bindgen-test-runner cargo test -p epdf-web --target wasm32-unknown-unknown --test '*'` | 1 |
| S6 | `feat(epdf-plugin-signature): ffi verdict, document verdict and qualification records` | `ffi/records.rs`, `ffi/mod.rs` (3 methods), `ffi/settings.rs`, `tests/ffi.rs`, `tests/ffi_settings.rs` | `cargo test -p epdf-plugin-signature --test ffi --test ffi_settings` | 1.5 |
| S7 | `feat(epdf-viewer-host): trust sources with uses, timestamp trust, recheck on set` | `ffi/ports.rs`, `epdf-viewer-host/src/lib.rs`, `session.rs`, `tests/viewer_host.rs` | `cargo test -p epdf-viewer-host signature` | 1.5 |
| S8 | `feat(android): document verdict, pending checks and trusted certificates` | `Signature.kt`, `TrustAnchors.kt`, `SignatureTest.kt` | `./gradlew --no-daemon :embedpdf:testDebugUnitTest --tests 'com.embedpdf.Signature*'` then `scripts/cu-c8/kotlin.sh` (`apiDump`/`apiCheck`) | 0.75 |
| S9 | `feat(dotnet): document verdict, pending checks and trusted certificates` | `Signature.Types.cs`, `Signature.Ffi.cs`, `Signature.cs`, `Signature.Ports.cs`, `TrustAnchors.cs`, `SignatureTests.cs` | `dotnet test platforms/dotnet/EmbedPDF.Viewer.Tests/EmbedPDF.Viewer.Tests.csproj -f net10.0 --filter FullyQualifiedName~Signature` and `-f net11.0` | 1.25 |
| S10 | `feat(apple): document verdict, pending checks and trusted certificates` (Mac) | `Signature.swift`, `KeychainSigner.swift` (`TrustAnchors`), `SignatureTests.swift`, `Snippets/FormsAndSignatures/ValidateSignatures.swift` | `cd platforms/apple/EmbedPDF && EMBEDPDF_PREBUILT_ENGINE=local swift test --filter Signature` | 0.75 |
| S11 | Rust viewer check (no commit unless a fix): 6.4 list in `rust-kernel-eval`, record results in the CU report | `packages/rust-viewer-bundle` exports if wanted | `pnpm --filter @mfb/embedpdf-rust-viewer build:all && pnpm --filter @mfb/embedpdf-rust-viewer typecheck`, then the browser drive | 0.5 |

Total: about 10.75 days of work; S1, S2 and S6 can run beside each other once the core types exist, and
S8 to S10 run in parallel after S7, so elapsed time is closer to 6 days. viewer-chrome, viewer/main,
angular and cloudpdf need no commit of their own: they arrive by the merge (with
`packages/core/trust-lists` present for `cloudpdf/server`'s dependency).

## 9. Could not verify

- That the fork's browser proxy passes a JS port's extra members (`trustAnchors`, `qualification`) as
  `$fn` handles when they are present but the harness doesn't read them. Only `proxy.ts:1278` was read, for
  the encoding markers, not the function walk.
- How `latest(...).run`'s `run.commit` composes with a commit closure passed through `check`; the
  Rust signature above is a sketch, not checked against `epdf-kernel`'s lane API.
- Whether `SignatureSummary` deserialization and the `#[serde(other)]` pattern for `TrustSource` work
  as written: `serde(other)` requires a unit variant, so `Other { name }` needs a hand `Deserialize`.
- Whether the upstream viewer/main browser tests can be pointed at the Rust bundle at all; no
  harness for it was found, only the manual CU-C7 drive.
- Exact upstream line numbers inside `validation.test.ts` for the shared `describe` headers (`:142`,
  `:195`, `:240`, `:421`) are from `git show` greps, not a full read.
- The qualification shapes (`SignatureQualification` and friends) were read from type declarations
  only; their JSON member order and optional members belong to the core map.
- Nothing was built, run or regenerated.
