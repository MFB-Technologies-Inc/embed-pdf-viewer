# CU-C5: signing finish, engine half

#1187's engine half is in: the field value facts as a public helper in `epdf-signature-core`, the
engine reading those facts alone when a signing locks what holds a value, and `afterPrepare` on
`sign()`. All 8 `runSigningFlowConformance.ts` tests have a Rust pass through the new
`changes/signing-flow.json` (9 cases: the contract the runner's `beforeAll` builds, then a case per
test), replayed by `crates/epdf-engine/tests/signing_flow.rs`. The engine needed no fix for any of
the 8; the vector is what was missing. The 27b signature vectors still pass. `cargo test
--workspace` goes from 3,772 passed and 11 failed to 3,782 passed and the same 11 failed (10 new
tests, all passing). One Rust-only divergence, CU-C5-D3, on out-of-type input (see fix round 1). Decisions are in [`../decisions/CU-C5.md`](../decisions/CU-C5.md).

## Commits

On `research/catchup-2026-12-01-plugins` from `2711834c2`, made in container
`embed-pdf-catchup1201`, worktree `/workspaces/wt/CU-C2` (CU-C4-D1).

| Commit | Summary |
|---|---|
| `52d8b9bcf` | `epdf_signature_core::holds_value`: `FieldValueFacts`, `field_holds_value`, `field_value_facts_of` over a read field, with `holdsValue.test.ts` ported (CU-C5-D2, CU-C5-D3) |
| `cfb4f6ec5` | Generator: `recordSigningFlow` writes `changes/signing-flow.json`; `collectingRunner` shared with `recordFormRepeat` (CU-C5-D1, CU-C5-D5) |
| `c69af69b1` | The vector records each `forms.list`'s holds-a-value, and an analysis drops the name count of the changes it leaves out |
| `8aad7d076` | `tests/signing_flow.rs` replays it; the shared replay helpers move to `tests/common/recorded.rs` (CU-C5-D5, CU-C5-D6) |
| `e431886d2` | `features/forms/holds_value.rs` with `read_field_value_facts`; `filledAnyoneFields` reads the facts alone, retiring its perf note; `form_reader.rs` holds the facts read to the whole read |
| `34ed7b251` | `AfterPrepare` and `sign_after_prepare`, with the `afterPrepare` tests of `sign.test.ts` ported (CU-C5-D4) |
| `155546862` | rustfmt and clippy on the new code |
| the commit that adds this file | Report, decisions, ledger, `scripts/cu-c5/after.sh` |

## Work order items

1. Done (`52d8b9bcf`, `e431886d2`). The helper CU-C6's `finish()` calls is in `epdf-signature-core`,
   since the signature plugin depends on no engine (CU-C5-D2):

   ```rust
   pub enum FieldValueFacts { Text { value: String }, Combobox { value: String },
       Checkbox { checked: bool }, Radio { checked: bool }, Listbox { selected: bool },
       Pushbutton { has_image: bool }, Signature, Unknown }
   pub fn field_holds_value(facts: &FieldValueFacts) -> bool;
   pub fn field_value_facts_of(field: &serde_json::Value) -> FieldValueFacts;
   ```

   all re-exported at the crate root. The engine's `filled_anyone_fields`
   (`crates/epdf-engine/src/features/signature/mutator.rs`) reads
   `read_field_value_facts` in place of a whole field read, as upstream's `fieldGroups.ts` does.
2. Done (`34ed7b251`). `sign_after_prepare(doc, input, key, options, after_prepare)` runs
   `after_prepare` with the prepare's answer before the key signs, inside the attempt that cancels on
   failure; `sign_with` calls it with `None`. `complete_prepared` needed no change.
3. Done (`cfb4f6ec5`, `c69af69b1`, `8aad7d076`). The runner calls only verbs the `Host` has, as CU-C3
   expected, and every exchange matched once the vector named what changes run to run.

## Vectors

`pnpm run changes` writes one new file, `changes/signing-flow.json` (9 cases, 148 steps, 15 opens,
24 appearances, 29 `forms.list` reads with `holdsValue`; 585,935 bytes). The other 18 change files
stayed `ok`, `form-repeat.json` among them after the runner moved to `collectingRunner`. A first
recording differed run to run in the file versions' SHA-256, and then in an analysis's object
changes; with those named or left out (CU-C5-D1) two runs gave the same file (sha256 `4a94e6bf`)
and `changes:check` passes at `155546862`. Six negative controls, each a copy of the vector with one fact changed
(a `holdsValue` entry, an appearance's `maxAlpha`, its `same`, a `SigningPending` refusal's code, a
`lockedBy`, a completed signing's version name), each fail the replay. No plugin generator changed.

## Tests

All in the container, `CARGO_TARGET_DIR=/workspaces/target`, through
[`../scripts/cu-c5/after.sh`](../scripts/cu-c5/after.sh) at `155546862`.

| Check | CU-C4 (`b444bda8e`) | Now (`155546862`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,772 passed, 11 failed, 2 ignored | 3,782 passed, 11 failed, 2 ignored |
| the 11 failures | CU-C3's plugin failures for CU-C6 | the same 11 tests by name |
| `tests/signing_flow.rs` | none | 1 of 1, the 8 runner tests |
| `signature_protection.rs`, `signature_ltv.rs`, `signature_sign.rs` | pass | pass |
| engine `:check` scripts | 36 of 36 | 36 of 36, `signature-protection:check`, `signature-ltv:check` and `changes:check` among them |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 |
| plugin `replay:check` | 48 cases | the same 48 (`replay-cases.tsv` `fa55388b`, unchanged) |
| `cargo +1.100.0 clippy -p epdf-engine -p epdf-signature-core --all-targets` | no warnings | no warnings |

The 10 new tests: 5 in `epdf-signature-core`'s `holds_value`, 3 in its `tests/after_prepare.rs`,
`signing_flow.rs`, and `the_value_facts_read_alone_are_those_of_the_whole_read` in `form_reader.rs`.
`tooling/engine-conformance` `typecheck` reports the 2 `TS2352` errors it reported before this job
(`generate-change-vectors.ts`, the `Open` record casts) and none new.

## Evidence

Logs in `/workspaces/logs/CU-C5/after/` in the container. Hashes are sha256, first 8.

| Check | Log | sha256 |
|---|---|---|
| Cargo | `cargo.log`, `cargo-by-crate.tsv` | `1a960ee1`, `a4742d85` |
| Engine `:check` | `engconf.all` | `27a10bbd` |
| Plugin checks | `plugconf.all` | `09dd3f6f` |
| `replay:check` | `plugconf.replay:check.log`, `replay-cases.tsv` | `9c0ed05f`, `fa55388b` |
| `signing-flow.json` | `tooling/engine-conformance/vectors/changes/signing-flow.json` | `4a94e6bf` |

## Known gaps

- The plugins' facts helper and the engine's are two copies of one rule (CU-C5-D2).
- `afterPrepare` is a function of its own until CU-C6 changes the `TimestampOptions` callers (CU-C5-D4).
- A signed file is held to what the suite reads of it, not its bytes; the analysis's object changes
  are compared by the `signature-protection` vectors, not here (CU-C5-D1).
- `rust-coverage:check` was not run.
- Until fix round 1 the vector kept no open answer, so the security and protection an open reports,
  which every later request's authority carries, were never compared. Fix round 1 records and
  compares them (`ec82604fc`).
- CU-C5-D3 is a Rust-only divergence on input outside the `FormField` type and needs the user.

## State for CU-C6

Branch `research/catchup-2026-12-01-plugins` in `/workspaces/wt/CU-C2`, tip the commit that adds
this file. Brought to the host as `/workspaces/bundles/CU-C5.bundle`, and after fix round 1 as
`/workspaces/bundles/CU-C5-fix1.bundle`. `finish()` decides what is
missing with `epdf_signature_core::field_value_facts_of` and `field_holds_value`, and checks the
prepared form through `sign_after_prepare`.

## Fix round 1

After review. Three findings, one Important and two Minor, and one parity bug the stronger vector
found.

`ec82604fc` records each open's answer in `signing-flow.json`: the document's security and the
protection its signatures put on it, with `securityProbedAt`, a clock reading, as `"<probed>"`.
`signing_flow.rs` compares it like any other answer. The same commit makes a name bind one to one
(a value already bound to another name is left for the comparison to report), and puts back
`recordSigningFlow`'s doc comment, which `c69af69b1` had deleted by mistake.

With the open answer compared, 11 of the 15 opens failed, every unsigned one: Rust answered
`"protection": null` and TypeScript `{enforced:null, judged:null, certification:null,
fieldLocks:[], policyVersion:6}`. `document_protection`
(`crates/epdf-engine/src/session/document.rs`) dropped a protection nothing judged, where
`WorkerHost.probeProtection` answers `null` only when the signature model cannot be built. The bug
predates this run. A diagnostic copy of the vector with those 11 set to `null` passed, so the 4
signed opens already matched, field locks and security included. On the controller's ruling it is
fixed, not listed (CU-C5-D7, `cc5711625`), with
`an_open_answers_the_protection_its_signatures_declare_none_signed_or_not` in
`tests/signature_protection.rs` pinning an unsigned and a signed open; that test failed before the
fix (`left: Null`). Inside the engine nothing else moves: `protected_capabilities` removes nothing
for a protection nothing judged, and an empty lock list refuses no field.

Who sees the open answer's protection change from `null` to an object for an unsigned file: the raw
answer of `epdf-node`'s `call`, `epdf-uniffi`'s `call` and `epdf-capi`'s open (operation 1), as a
TypeScript worker client always has. `epdf-web`'s engine adapter does not read it. The signature
plugins' `protection()` in `platforms/apple` (`Signature.swift:156`), `platforms/android`
(`Signature.kt:203`) and `platforms/dotnet` reads the `signatures.list` snapshot, not the open
answer, and is unchanged. No wrapper was changed.

CU-C5-D3 is now listed first in `decisions.md` as a divergence needing the user, and
`decisions/CU-C5.md` says what TypeScript does on that input.

Commands, in the container:

```
pnpm -s run changes            # twice, tooling/engine-conformance
sha256sum vectors/changes/signing-flow.json
  80689cf1...  (both runs)
cargo test -p epdf-engine --test signature_protection an_open   # before cc5711625
  left: Null  right: Object {"enforced": Null, ..., "policyVersion": Number(6)}   FAILED
cargo test -p epdf-engine --test signing_flow                   # three mutated copies, then the real vector
  locks     /protection/fieldLocks: [...] expected [...]             FAILED
  null      /protection: {"enforced":null,...} expected null          FAILED
  security  /security/pdfPermissionsAllAllowed: true expected false   FAILED
  real vector                                                         ok, 1 passed
bash docs/research/upstream-catchup-2026-12-01/scripts/cu-c5/after.sh /workspaces/wt/CU-C2 fix1
```

| Check | Before (`300a58613`) | Fix round 1 (`ec82604fc`) |
|---|---|---|
| `cargo test --workspace --no-fail-fast` | 3,782 passed, 11 failed, 2 ignored | 3,783 passed, 11 failed, 2 ignored, the same 11 by name |
| engine `:check` scripts | 36 of 36 | 36 of 36 (`changes:check` among them) |
| plugin `vectors:check`, `coverage:check`, `test:harness`, `typecheck` | 4 of 4 | 4 of 4 |
| plugin `replay:check` | 48 cases | the same 48 (`replay-cases.tsv` `fa55388b`) |
| `cargo +1.100.0 clippy -p epdf-engine -p epdf-signature-core --all-targets` | no warnings | no warnings |

Logs in `/workspaces/logs/CU-C5/fix1/`: `cargo.log` `ab79bfb7`, `engconf.all` `27a10bbd`,
`plugconf.all` `09dd3f6f`, `plugconf.replay:check.log` `70b814df`.
