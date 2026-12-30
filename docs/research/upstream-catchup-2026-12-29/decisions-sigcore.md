# Decisions, upstream catch-up 2026-12-29: the signature core

The entries of the `sigcore` track. The shared ones are in [`decisions.md`](decisions.md), and each
task's detail is under `reports/`.

### CU-S1-D1: `CmsSigner` has a `claimed_attributes` that must stay empty

Upstream's `sign()` refuses a CMS key that has claims, because a service returns a finished signature
and nothing can be added to it. TypeScript finds the claims on the object at run time although the
type has no such member. A Rust struct can't carry a member its type lacks, so without the field the
refusal could never happen, and a host that passes on an app's key would drop its claims in silence.
The vector `sign-claims-refused-before-prepare` checks the refusal. The cost is one more line in every
`CmsSigner` literal, and a field whose only valid value is the empty list.

### CU-S1-D2: a claim that can't be written is one asn1js refuses

Upstream reads the claims attribute with asn1js, writes it again, and refuses the claim when the bytes
differ. We ask `asn1js::from_ber` whether asn1js reads it, and don't model the second half. By then
each value has passed `der_problem`, and asn1js 4.0.0 writes every such value back unchanged. What it
still refuses are its own limits, 100 levels and 10,000 elements. We compared 180,062 generated and
mutated values with the TypeScript, the values around both limits included, and all agreed. If a later
asn1js re-encodes some DER value differently, this port won't notice until a vector has that value.

A claim that can be written must also be one this crate reads back, and that is a third reader:
`der::from_ber`, which builds the tree of the CMS. It used to fail on a type number of 2^32 or more,
so a key could sign such a claim into a CMS the crate then called `CMS is not valid BER`. Upstream
reads it. `Node::tag` now stops at `u32::MAX`, which is no type the crate looks for. Two such numbers
can't be told apart by `tag`, only by `raw`; nothing compares the tags of two elements. Of 1,778,713
generated values that are DER and that asn1js reads, `der::from_ber` now reads every one.

### CU-S1-D3: no depth of nesting overflows the stack

`der_problem` (`crates/plugins/signature-core/src/der.rs`) and `read_element`
(`crates/plugins/signature-core/src/splice.rs`) keep the open elements in a list. Upstream recurses,
which in JavaScript ends in a `RangeError` the caller can catch. In Rust it ends the process. Lengths
are also compared without an addition that could wrap on a 32-bit target. Answers are upstream's for
every input it can finish; for one nested past its stack we answer where it throws. The cost is that
both functions no longer read line for line like their originals.

### CU-S1-D4: `claimed_text` has no refusal for half a surrogate pair

Upstream refuses such a text with `the text is not valid Unicode`. A `&str` can't hold one, so the
message isn't in this crate. A host whose strings can (Kotlin, C#, JavaScript) has to refuse it before
it converts the text, or the conversion states another text than the one given. CU-H and CU-W own
those boundaries.

### CU-S1-D5: a CMS whose child reaches past its parent isn't edited

`children_of` looks for the end of an indefinite length in the whole input, as upstream does, so a
child can end after its parent. `with_child` in `crates/plugins/signature-core/src/splice.rs` refuses
that with `CMS is not valid BER`. Upstream's slice is empty there and it writes a CMS; the same slice
in Rust panics. The check is in `with_child` and not in `read_element` or `children_of`, because
`read_claims` uses both and would answer differently from upstream.
