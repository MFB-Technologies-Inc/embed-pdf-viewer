# CU-C4 decisions

Decisions made while porting #1209, #1208 and #1212 into `epdf-signature-core` and `epdf-engine`.
None adds a Rust-only divergence. One removes one: the issuer-cycle guard (CU-C4-D2).

## CU-C4-D1. #1209's cases are vectors, the timestamp authority's a Rust test

Decision: six of the seven "cross-signed and reissued certificates" tests of
`packages/core/signature/test/trust.test.ts` are `trust-*` cases in `core/signature-trust.json`, over
chains `fixtures/signature/generate.ts` now builds the way `helpers/pki.ts` builds them (no key
identifiers, issuers found by name). The seventh, a timestamp authority trusted through a
cross-signed copy, is `crates/plugins/signature-core/tests/cross_signed.rs` over the new `crossTsa`
fixture.
Reason: a vector puts the TypeScript's own verdict, reason and path in the file the Rust replays.
The generator has no call that judges a timestamp authority alone (`validateTimestampAuthority` is
reached only through `validateSignatures`), so that one case asserts what upstream's test asserts.
Cost: the fixture file gains four RSA keys, 26 certificates and 9 CMS blobs (an extending run: every
stored value is written back as it was). The timestamp case has no TypeScript oracle beyond
upstream's own test.
Reverse: drop the `cross*`, `rollover*` and `loop*` fixtures and the seven cases.

## CU-C4-D2. The issuer-cycle guard and its deviation go

Decision: `ChainEngine::build_path` no longer refuses an issuer it was reached from, the
"Certificate issuers form a cycle" message is gone, `tests/chain_cycle.rs` is removed and the
deviation entry in `crates/plugins/signature-core/README.md` with it. The `cyclicIssuers` fixture
now has a vector, `trust-cyclic-issuers`.
Reason: upstream's `issuersTowardAnchors` (#1209) answers each certificate with only the issuers one
step closer to an anchor, so the recursion that never returned in pkijs ends, and the Rust search
is the same one. The TypeScript's verdict on `cyclicIssuers` is "Incorrect name chaining"
(`/workspaces/scripts/cu-c4/cycle-probe.mts`), which the Rust now gives too.
Cost: none; the guard is unreachable with the new search.
Reverse: revert `09d65351a`.

## CU-C4-D3. #1208's cases are vectors over a document whose prepare refuses

Decision: the ten `room.test.ts` tests are twelve `room-*` cases in `core/signature-document.json`.
Each calls `sign()` on a scripted document whose `signatures.prepare` refuses, so the engine trace
shows the `contentsSizeBytes` asked for, or the refusal that came before any prepare, and no key is
asked to sign. The boundary rooms (measured size, and one byte less) come from upstream's
`detachedCmsSize` at generation time. `tests/room.rs` adds what a vector can't show: the measured
size is the size the CMS has once the key really signs (RSA 2048, one to three certificates, both
profiles), and `remote_signer` and `http_timestamp_authority` carry `max_cms_bytes` only when given.
Reason: the TypeScript is the oracle for every room, refusal and message.
Cost: two parts of the TypeScript tests are not ported. The second half of "a raw key whose
signature and token need more than 16 KB signs in one go" (the key signs into a 16384 room and the
gate refuses the result) needs a live engine and a timestamp authority; the gate's `too-large`
refusal is already `gate-too-large`. A raw key whose signature passes 4 MiB (`room.ts:71-76`) is
not reached: it needs a 4 MiB certificate chain, and CU-C6 owns the coverage cases for
`room.ts`'s uncovered lines.
Reverse: drop the `room*` fixtures and the twelve cases.

## CU-C4-D4. A file with no `/ID` gets the same value in both halves, as in TypeScript (R11)

Decision: no change. Signing `unsigned_sigfield.pdf`, which has no `/ID`, writes one random value
into both halves of the new `/ID`, in Rust and in the TypeScript engine alike.
Reason: `/workspaces/scripts/cu-c4/id-probe.mts` signs the file twice, with a signature and with a
document timestamp, through the TypeScript engine on the wasm32 runtime (PDFium `d70edea37`, the
release the Rust engine links for linux-arm64). Every signed file's `/ID` has equal halves and a
new value each time; the encrypted fixture keeps its first half `9b744068…` and gets a new second
(`/workspaces/logs/CU-C4/id-probe-ts.log`). Both engines take the value from the runtime's save.
Upstream's test asks only about the second half.
Cost: none.
Reverse: none needed.

## CU-C4-D5. #1212's tests pass at once, and are shown to bite

Decision: `crates/epdf-engine/tests/signature_digest.rs` ports the three `runCandidateDigestTests`
tests with the reopen of the stamped encrypted file that CU-C3's probe left out. They passed on the
first run, since the behaviour comes from the runtime (CU-C3). As the failing run, a copy with
every `assert_ne!` turned into `assert_eq!` failed all three
(`/workspaces/logs/CU-C4/digest-mutation.log`).
Cost: no RED in the TDD sense for this area.
Reverse: none needed.

## CU-C4-D6. The signature plugin's call sites pass `max_cms_bytes: None`

Decision: `CmsSigner` and `HttpTimestampAuthorityOptions` gained `max_cms_bytes`, so the literals in
`crates/plugins/signature/src/{harness.rs,transport.rs,ffi/transport.rs}` and
`crates/plugins/signature/tests/behavior.rs` pass `None`. `remote_signer` takes the value as a
second argument.
Reason: the brief keeps the plugin's readers of `maxCmsBytes` and `contentsSizeBytes` for CU-C6 and
the UniFFI record for CU-C7; these are the call-site updates the API change forces.
Cost: until CU-C6, a `maxCmsBytes` given to the signature plugin is ignored.
Reverse: none needed; CU-C6 replaces the `None`s with readers.
