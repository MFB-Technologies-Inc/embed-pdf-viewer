# CU-C5 decisions

Decisions made while porting #1187's engine half. None is a Rust-only divergence.

## CU-C5-D1. The signing flow is recorded on one engine, with names for what changes every run

Decision: `recordSigningFlow` (`tooling/engine-conformance/src/generate-change-vectors.ts`) runs
`runSigningFlowConformance.ts` itself against the recording engine, as `recordFormRepeat` does, and
writes `changes/signing-flow.json`: the contract its `beforeAll` builds as the first case, then a
case per test. All of it is one engine with several documents open, so each step names its
document (`d1`, `d2`, ...) and an open step carries the request the engine sent. Bytes an answer
carries are a name (`{ "$bytes": "b3" }`), and so are a file version's SHA-256 (`"<sha:2>"`) and a
signing's id (`"pred-op-2"`); `tests/signing_flow.rs` binds each to its own engine's value where it
first appears, holds later answers to it, and sends it where a request names it. An appearance is
recorded as its size, its largest alpha and the earlier raster of the same widget it equals; an
analysis is recorded without its steps' object by object `changes`.
Reason: the suite opens what an earlier step answered (the contract, a signed file, a signed
revision), and a signed file is new bytes every run (the signing time, the digest, the `/ID`). A
vector holding those bytes could not be regenerated to the same file. Pixels are left out for the
reason `crates/epdf-engine/tests/annotation_appearance.rs` gives: two builds of the rasterizer. The
analysis `changes` quote a widget's made-up `/NM`, the signing's `/M` and the `/ID`.
Cost: a Rust signed file is held to what the suite reads of it, not to its bytes; a later case
opens Rust's own output, so a fault in the contract fails every case after it. An analysis's object
changes are not compared here (`signature-protection` vectors compare them).
Reverse: drop `SIGNING_FLOW_GROUP` and transcribe the 8 tests by hand.

## CU-C5-D2. The plugins' facts helper is in `epdf-signature-core`, over the wire field

Decision: `epdf_signature_core::holds_value` has `FieldValueFacts`, `field_holds_value` and
`field_value_facts_of(field: &serde_json::Value)`, for the signature plugin's `finish()`. The
engine has its own typed copy, `epdf_engine::features::forms::holds_value`, with
`read_field_value_facts` (`readFieldValueFacts`), which `filledAnyoneFields` now uses.
Reason: upstream exports the rule from `@embedpdf/engine-core`, which both sides import. In Rust the
signature plugin depends on `epdf-kernel` and `epdf-signature-core`, never on `epdf-engine`, and
reads fields as JSON.
Cost: the eight-line rule lives in two crates. `tests/signing_flow.rs` holds the plugin copy to the
TypeScript rule on every `forms.list` the suite reads (29 reads); `tests/form_reader.rs` holds the
engine's facts read to the whole read across the forms corpus; the suite's "what holds a value"
test holds the engine's lock.
Reverse: a shared crate both depend on.

## CU-C5-D3. A read without its fact holds nothing

Decision: `field_value_facts_of` reads a missing `value`, `widgets`, `selectedValues` or `hasImage`
as empty, off, none and no picture.
Reason: a field read always carries the member its kind is judged by (`FormField` types it as
required). On JSON that lacks it, JavaScript gives a mix: a text without `value` holds one
(`undefined !== ''`), a checkbox without `widgets` throws. Neither is an input the TypeScript type
admits.
Cost: none on any read the engine answers. `a_read_without_its_fact_holds_nothing` pins the choice.
Reverse: return a `Result` for a malformed read.

## CU-C5-D4. `afterPrepare` is a new function, not a member of `TimestampOptions`

Decision: `sign_after_prepare(doc, input, key, options, after_prepare: Option<AfterPrepare>)`,
with `AfterPrepare = Rc<dyn Fn(Value) -> Promise<()>>`; `sign_with` calls it with `None`.
Reason: upstream adds `afterPrepare` to `SignInput`. The Rust `SignInput` is split into the JSON
`input`, the key and `TimestampOptions`, and `TimestampOptions` is built by struct literal in the
signature plugin (`crates/plugins/signature/src/write/sign.rs:243`, `:371`,
`write/validation_info.rs:159`), which is CU-C6's crate; a new member would break those.
Cost: one more public function in `epdf-signature-core`. CU-C6's `finish()` calls it directly.
Reverse: move `after_prepare` into an options struct when CU-C6 touches those callers.

## CU-C5-D5. The recorded-vector helpers move to `tests/common/recorded.rs`

Decision: `mask`, `expected_result`, `HOST_ONLY`, `differences`, `distinct_uuids`, `event_init`,
`unhex` and `with_payloads` move unchanged from `crates/epdf-engine/tests/change_ops.rs` to
`crates/epdf-engine/tests/common/recorded.rs`, shared by `change_ops.rs` and `signing_flow.rs`.
`recordFormRepeat`'s runner moves to `collectingRunner`, shared by `recordSigningFlow`.
Reason: the second replay of recorded worker exchanges would otherwise copy about 150 lines.
Cost: none; `form-repeat.json` and every other change vector regenerated unchanged, and
`change_ops.rs` passes 18 of 18.
Reverse: inline them back.

## CU-C5-D6. Two `Host` answer shapes the replay reads as the worker's

Decision: `signing_flow.rs` reads a `document.saveBuffer` answer's bytes from its one payload, and a
`close` that answers no result as the worker's tag-only answer.
Reason: both are the `Host`'s shape already (`bytes_response` in `crates/epdf-engine/src/host.rs`,
which `change_ops.rs` reads the same way for a save); the TypeScript-facing wire adapts them.
Cost: none. Not a new divergence: no `Host` answer changed.
Reverse: none needed.
