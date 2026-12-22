//! The verdict of a whole document: upstream's
//! `packages/core/signature/test/document-verdict.test.ts`, the exhaustive
//! case. Every other case of that file is a vector
//! (`core/signature-document.json`, the `document-verdict-` cases); this one
//! checks 2,954 combinations, which a vector per combination would make large.

use epdf_signature_core::{document_verdict, shown_summary_of};
use serde_json::{Value, json};

const WORST_FIRST: [&str; 4] = ["invalid", "indeterminate", "valid-untrusted", "valid"];
const LINES_WORST_FIRST: [&str; 5] =
    ["invalid", "indeterminate", "invalid-once-saved", "valid-untrusted", "valid"];

fn holds(summary: &str) -> bool {
    summary == "valid" || summary == "valid-untrusted"
}

/// The worst of `summaries`, by the test's own reading of the order.
fn worst<'a>(summaries: &[&'a str]) -> &'a str {
    let found = WORST_FIRST.iter().find(|summary| summaries.contains(summary));
    summaries[summaries.iter().position(|s| Some(s) == found).expect("a known summary")]
}

fn text<'a>(value: &'a Value, key: &str) -> &'a str {
    value[key].as_str().expect("a summary")
}

/// The line a verdict leads with: the answer to show, or the warning.
fn line_of(verdict: &Value) -> &str {
    let shown = text(verdict, "shownSummary");
    if verdict["invalidationPredicted"] == json!(true) && holds(shown) {
        "invalid-once-saved"
    } else {
        shown
    }
}

/// Upstream's `verdict()`: one signature by what a save would write and what
/// the loaded file says, its own revision being its index.
fn verdict(index: usize, summary: &'static str, persisted: &'static str) -> Value {
    json!({
        "signature": {
            "index": index,
            "fieldName": format!("sig{index}"),
            "revisionIndex": index,
            "catalogCertification": false,
        },
        "summary": summary,
        "persistedSummary": persisted,
        "invalidationPredicted": summary == "invalid" && persisted != "invalid",
        "shownSummary": shown_summary_of(summary, persisted),
        "modifications": { "verdict": "unchanged", "basis": "persisted" },
    })
}

/// Every pair one signature can have: a signer trusted in one answer is
/// trusted in the other, so `valid` and `valid-untrusted` never meet.
fn reachable() -> Vec<(&'static str, &'static str)> {
    let mut pairs = Vec::new();
    for holding in ["valid", "valid-untrusted"] {
        for summary in ["invalid", "indeterminate", holding] {
            for persisted in ["invalid", "indeterminate", holding] {
                if !pairs.contains(&(summary, persisted)) {
                    pairs.push((summary, persisted));
                }
            }
        }
    }
    pairs
}

#[test]
// ts: packages/core/signature/test/document-verdict.test.ts:155
fn every_combination_of_one_to_three_signatures_reads_what_its_worst_signature_reads() {
    let pairs = reachable();
    let mut made = 0;
    let mut combinations: Vec<Vec<Value>> = vec![vec![]];
    let mut checked = 0;
    for _ in 1..=3 {
        let mut longer = Vec::new();
        for rest in &combinations {
            for &(s, p) in &pairs {
                made += 1;
                let mut next = rest.clone();
                next.push(verdict(made, s, p));
                longer.push(next);
            }
        }
        combinations = longer;
        for verdicts in &combinations {
            let document = document_verdict(verdicts).expect("a verdict");
            let label = verdicts
                .iter()
                .map(|one| format!("{}/{}", text(one, "summary"), text(one, "persistedSummary")))
                .collect::<Vec<_>>()
                .join(" + ");
            let lines: Vec<&str> = verdicts.iter().map(line_of).collect();
            let worst_line = LINES_WORST_FIRST.iter().find(|line| lines.contains(line)).copied();
            assert_eq!(Some(line_of(&document)), worst_line, "{label}");
            assert_eq!(Some(line_of(&document["decidedBy"])), worst_line, "{label}");
            let of = |key: &str| verdicts.iter().map(|one| text(one, key)).collect::<Vec<_>>();
            assert_eq!(text(&document, "summary"), worst(&of("summary")), "{label}");
            assert_eq!(
                text(&document, "persistedSummary"),
                worst(&of("persistedSummary")),
                "{label}"
            );
            assert_eq!(text(&document, "shownSummary"), worst(&of("shownSummary")), "{label}");
            checked += 1;
        }
    }
    assert_eq!(checked, 14 + 14 * 14 + 14 * 14 * 14);
}

/// Not an upstream case: a summary member every verdict lacks is
/// `undefined` upstream, which `documentVerdict` answers as a member JSON
/// drops, while the others still read.
#[test]
fn a_summary_member_no_verdict_has_is_left_out_of_the_answer() {
    let mut one = verdict(0, "valid", "valid");
    one.as_object_mut().expect("an object").remove("persistedSummary");
    let document = document_verdict(&[one]).expect("a verdict");
    assert_eq!(document.get("persistedSummary"), None);
    assert_eq!(document["summary"], json!("valid"));
    assert_eq!(document["invalidationPredicted"], json!(false));
}
