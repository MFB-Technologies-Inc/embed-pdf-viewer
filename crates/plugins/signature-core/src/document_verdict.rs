//! `document-verdict.ts`: the verdict of a whole document, the line a PDF
//! app leads with, such as Acrobat's bar above the page. It is made from the
//! signatures' verdicts and adds no fact of its own: each answer is the worst
//! of the same answer of every signature and document timestamp, and the
//! coverage and the certification are verdicts the list already holds.
//!
//! The crate's verdicts are JSON, so [`document_verdict`] reads and answers
//! JSON in the member order upstream's object literal gives.

use serde_json::{Map, Value, json};

use crate::verdict::truthy;

/// `WORST_FIRST`: the summaries from the worst to the best.
const WORST_FIRST: [&str; 4] = ["invalid", "indeterminate", "valid-untrusted", "valid"];

/// `LINES_WORST_FIRST`: the lines a verdict reads, from the worst: one that
/// holds and a save would invalidate is worse than any that holds.
const LINES_WORST_FIRST: [&str; 5] =
    ["invalid", "indeterminate", "invalid-once-saved", "valid-untrusted", "valid"];

/// `rank`: where `summary` stands in `order`; `-1` for one it doesn't hold,
/// as `indexOf` answers, which ranks it worst of all.
fn rank(order: &[&str], summary: &str) -> i64 {
    order.iter().position(|each| *each == summary).map_or(-1, |at| at as i64)
}

/// `worstOf`: the worst of `summaries`, the first of equals. `None` for none.
fn worst_of<'a>(summaries: impl IntoIterator<Item = &'a str>) -> Option<&'a str> {
    summaries.into_iter().reduce(|worst, each| {
        if rank(&WORST_FIRST, each) < rank(&WORST_FIRST, worst) { each } else { worst }
    })
}

/// `holds`: the answer a signature still holds in the loaded file: valid,
/// its signer trusted or not.
fn holds(summary: &str) -> bool {
    summary == "valid" || summary == "valid-untrusted"
}

/// `shownSummaryOf`: the answer to show for a verdict's two summaries: the
/// worse of the two, so it never reads better than the loaded file, but for
/// a signature that holds in the loaded file and that a save would
/// invalidate, which keeps the loaded file's answer. Its
/// `invalidationPredicted` then says the rest. The same rule makes the
/// document's answer from its signatures', so the worst of these is what
/// the worst signature shows.
///
/// A summary is one of the four. Upstream would answer any other string as
/// the worst; with no such string to return, this answers `"invalid"` for it.
pub fn shown_summary_of(summary: &str, persisted: &str) -> &'static str {
    let invalidation_predicted = summary == "invalid" && persisted != "invalid";
    let shown = if invalidation_predicted && holds(persisted) {
        persisted
    } else {
        worst_of([summary, persisted]).unwrap_or(summary)
    };
    WORST_FIRST.iter().find(|each| **each == shown).copied().unwrap_or("invalid")
}

/// A verdict's summary member as a line reads it: an absent or non-string
/// member ranks as `indexOf` ranks it, -1, and so does `""`.
fn text<'a>(verdict: &'a Value, key: &str) -> &'a str {
    verdict.get(key).and_then(Value::as_str).unwrap_or("")
}

/// `worstOf(verdicts.map((verdict) => verdict[key]))` over the members as
/// they are: `None` is JavaScript's `undefined` for an absent member, which
/// `indexOf` ranks -1, the worst, and which the answer then drops. `verdicts`
/// is never empty here.
fn worst_member<'a>(verdicts: &'a [Value], key: &str) -> Option<&'a Value> {
    let rank_of = |member: Option<&Value>| {
        member.and_then(Value::as_str).map_or(-1, |s| rank(&WORST_FIRST, s))
    };
    verdicts
        .iter()
        .map(|verdict| verdict.get(key))
        .reduce(|worst, each| if rank_of(each) < rank_of(worst) { each } else { worst })
        .flatten()
}

/// `lineRank`: where a verdict's line ranks in [`LINES_WORST_FIRST`].
fn line_rank(verdict: &Value) -> i64 {
    let shown = text(verdict, "shownSummary");
    let line = if truthy(&verdict["invalidationPredicted"]) && holds(shown) {
        "invalid-once-saved"
    } else {
        shown
    };
    rank(&LINES_WORST_FIRST, line)
}

/// `placeOf`: the revision a verdict's signature seals, `None` when it seals
/// no whole revision (`null`). A member that is absent or not a number is
/// JavaScript's `undefined` or a non-number: a place no comparison holds for,
/// here NaN.
fn place_of(verdict: &Value) -> Option<f64> {
    match verdict["signature"].get("revisionIndex") {
        Some(Value::Null) => None,
        Some(Value::Number(n)) => Some(n.as_f64().unwrap_or(f64::NAN)),
        _ => Some(f64::NAN),
    }
}

/// `signedEarlier`: one that seals no whole revision is never earlier.
fn signed_earlier(left: &Value, right: &Value) -> bool {
    match (place_of(left), place_of(right)) {
        (None, _) => false,
        (Some(_), None) => true,
        (Some(a), Some(b)) => a < b,
    }
}

/// `signedLater`: one that seals no whole revision is later only than
/// another that seals none.
fn signed_later(left: &Value, right: &Value) -> bool {
    match (place_of(left), place_of(right)) {
        (None, b) => b.is_none(),
        (Some(_), None) => true,
        (Some(a), Some(b)) => a > b,
    }
}

/// `documentVerdict`: the verdict of a whole document, from the verdicts
/// `validateSignatures()` gave for it. A document timestamp counts like a
/// signature. `None` for a document with no signature and no document
/// timestamp.
///
/// The answer is `{ summary, persistedSummary, shownSummary,
/// invalidationPredicted, decidedBy, coverage: { last, complete },
/// certification }`: each summary the worst of the same summary of every
/// verdict; `decidedBy` the worst by the line it shows, where one a save
/// would invalidate reads worse than any that holds, the one signed first
/// among equals; `coverage.last` the one signed last, `complete` only when
/// nothing follows it; `certification` the first with
/// `signature.catalogCertification`, or `null`.
pub fn document_verdict(verdicts: &[Value]) -> Option<Value> {
    let first = verdicts.first()?;
    let mut decided_by = first;
    let mut last = first;
    for verdict in &verdicts[1..] {
        let shown = line_rank(verdict);
        let decided = line_rank(decided_by);
        if shown < decided || (shown == decided && signed_earlier(verdict, decided_by)) {
            decided_by = verdict;
        }
        if signed_later(verdict, last) {
            last = verdict;
        }
    }
    let summary = worst_member(verdicts, "summary");
    let persisted_summary = worst_member(verdicts, "persistedSummary");
    let shown_summary = worst_member(verdicts, "shownSummary");
    let is_invalid = |member: Option<&Value>| member.and_then(Value::as_str) == Some("invalid");
    let modifications = &last["modifications"];
    let complete = last["signature"].get("revisionIndex") != Some(&Value::Null)
        && modifications["verdict"] == "unchanged"
        && !truthy(&modifications["laterRevisions"]);
    let certification = verdicts
        .iter()
        .find(|verdict| truthy(&verdict["signature"]["catalogCertification"]))
        .cloned()
        .unwrap_or(Value::Null);
    let mut coverage = Map::new();
    coverage.insert("last".into(), last.clone());
    coverage.insert("complete".into(), json!(complete));
    let mut out = Map::new();
    // A summary that is `undefined` upstream is a member JSON drops.
    for (key, member) in [
        ("summary", summary),
        ("persistedSummary", persisted_summary),
        ("shownSummary", shown_summary),
    ] {
        if let Some(member) = member {
            out.insert(key.into(), member.clone());
        }
    }
    out.insert(
        "invalidationPredicted".into(),
        json!(is_invalid(summary) && !is_invalid(persisted_summary)),
    );
    out.insert("decidedBy".into(), decided_by.clone());
    out.insert("coverage".into(), Value::Object(coverage));
    out.insert("certification".into(), certification);
    Some(Value::Object(out))
}
