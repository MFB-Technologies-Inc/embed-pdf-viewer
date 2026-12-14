//! Port of `packages/engine/core/test/sync/revision.test.ts`.

use serde_json::{Value, json};

use crate::sync::revision::MAX_SAFE_INTEGER;
use crate::sync::{
    SyncRevision, compare_sync_revisions, file_revision, is_later_revision, is_valid_sync_revision,
    later_revision, next_sync_revision,
};

fn rev(n: f64, session: &str) -> SyncRevision {
    SyncRevision { n, session: session.into() }
}

// ts: packages/engine/core/test/sync/revision.test.ts:13
#[test]
fn compare_orders_by_n_then_by_session_in_utf16_code_units() {
    use std::cmp::Ordering::*;
    assert_eq!(compare_sync_revisions(&rev(2.0, "a"), &rev(1.0, "z")), Greater);
    assert_eq!(compare_sync_revisions(&rev(1.0, "b"), &rev(1.0, "a")), Greater);
    // Upper case sorts before lower case, as code units do, whatever the
    // locale.
    assert_eq!(compare_sync_revisions(&rev(1.0, "B"), &rev(1.0, "a")), Less);
    assert_eq!(compare_sync_revisions(&rev(1.0, "a"), &rev(1.0, "a")), Equal);
}

// ts: packages/engine/core/test/sync/revision.test.ts:21
#[test]
fn compare_puts_the_file_before_every_record() {
    assert!(is_later_revision(&rev(1.0, "s"), Some(&file_revision())));
}

// ts: packages/engine/core/test/sync/revision.test.ts:27
#[test]
fn is_later_and_later_revision_take_anything_as_later_than_nothing() {
    assert!(is_later_revision(&rev(1.0, "s"), None));
    assert_eq!(later_revision(None, None), None);
    assert_eq!(later_revision(None, Some(&rev(1.0, "s"))), Some(&rev(1.0, "s")));
    assert_eq!(later_revision(Some(&rev(2.0, "s")), Some(&rev(1.0, "t"))), Some(&rev(2.0, "s")));
}

// ts: packages/engine/core/test/sync/revision.test.ts:39
#[test]
fn is_valid_accepts_a_positive_whole_number_javascript_holds_exactly_with_a_session() {
    assert!(is_valid_sync_revision(&json!({ "n": 1, "session": "s" })));
    assert!(is_valid_sync_revision(&json!({ "n": MAX_SAFE_INTEGER, "session": "s" })));
}

// ts: packages/engine/core/test/sync/revision.test.ts:44
#[test]
fn is_valid_refuses_any_other_number_or_no_session() {
    // JSON holds no infinity or NaN: the typed check covers those.
    for value in [
        json!({ "n": 0, "session": "s" }),
        json!({ "n": -1, "session": "s" }),
        json!({ "n": 1.5, "session": "s" }),
        json!({ "n": MAX_SAFE_INTEGER + 1.0, "session": "s" }),
        json!({ "n": "1", "session": "s" }),
        json!({ "n": 1, "session": "" }),
        json!({ "n": 1 }),
        Value::Null,
        json!("n"),
    ] {
        assert!(!is_valid_sync_revision(&value), "{value}");
    }
    for n in [f64::INFINITY, f64::NAN] {
        assert!(!rev(n, "s").is_valid(), "{n}");
    }
}

// ts: packages/engine/core/test/sync/revision.test.ts:64
#[test]
fn next_is_one_more_than_the_highest_seen_under_the_writing_session() {
    assert_eq!(next_sync_revision(0.0, "s"), rev(1.0, "s"));
    assert_eq!(next_sync_revision(41.0, "s"), rev(42.0, "s"));
}

// ts: packages/engine/core/test/sync/revision.test.ts:69
#[test]
fn next_stays_at_the_highest_number_javascript_holds_exactly() {
    assert_eq!(next_sync_revision(MAX_SAFE_INTEGER, "s").n, MAX_SAFE_INTEGER);
}
