//! The order of records (`core/src/sync/revision.ts`).

use std::cmp::Ordering;

use serde_json::Value;

use super::types::SyncRevision;

/// `Number.MAX_SAFE_INTEGER`.
pub(crate) const MAX_SAFE_INTEGER: f64 = 9_007_199_254_740_991.0;

/// The revision of the file's own state: every annotation as the file was
/// opened with it (`FILE_REVISION`).
pub fn file_revision() -> SyncRevision {
    SyncRevision { n: 0.0, session: String::new() }
}

/// Two strings in the order of their UTF-16 code units, as JavaScript's `<`
/// and a default `sort()` compare them.
pub(crate) fn utf16_cmp(left: &str, right: &str) -> Ordering {
    left.encode_utf16().cmp(right.encode_utf16())
}

/// The order of two revisions (`compareSyncRevisions`): the higher `n` is
/// later, and with equal `n` the greater `session`, compared by UTF-16 code
/// units, as every engine compares it.
pub fn compare_sync_revisions(left: &SyncRevision, right: &SyncRevision) -> Ordering {
    // `left.n !== right.n`, then `left.n < right.n ? -1 : 1`: a NaN is later.
    if left.n != right.n {
        return if left.n < right.n { Ordering::Less } else { Ordering::Greater };
    }
    if left.session == right.session {
        return Ordering::Equal;
    }
    if utf16_cmp(&left.session, &right.session) == Ordering::Less {
        Ordering::Less
    } else {
        Ordering::Greater
    }
}

/// Whether `left` is later than `right`; anything is later than nothing
/// (`isLaterRevision`).
pub fn is_later_revision(left: &SyncRevision, right: Option<&SyncRevision>) -> bool {
    right.is_none_or(|right| compare_sync_revisions(left, right) == Ordering::Greater)
}

/// Of two revisions, the later; `None` only when both are (`laterRevision`).
pub fn later_revision<'a>(
    left: Option<&'a SyncRevision>,
    right: Option<&'a SyncRevision>,
) -> Option<&'a SyncRevision> {
    let Some(left) = left else { return right };
    if is_later_revision(left, right) { Some(left) } else { right }
}

/// Whether a record may carry `rev` (`isValidSyncRevision`): a positive
/// whole number JavaScript holds exactly, and a session.
pub fn is_valid_sync_revision(rev: &Value) -> bool {
    let Some(rev) = rev.as_object() else { return false };
    let n = rev.get("n").and_then(Value::as_f64);
    let session = rev.get("session").and_then(Value::as_str);
    matches!((n, session), (Some(n), Some(session)) if is_safe_positive(n) && !session.is_empty())
}

/// `Number.isSafeInteger(n) && n > 0`.
fn is_safe_positive(n: f64) -> bool {
    n.is_finite() && n.fract() == 0.0 && n > 0.0 && n <= MAX_SAFE_INTEGER
}

impl SyncRevision {
    /// [`is_valid_sync_revision`] of the typed revision.
    pub fn is_valid(&self) -> bool {
        is_safe_positive(self.n) && !self.session.is_empty()
    }
}

/// The revision a local write stamps (`nextSyncRevision`): one more than
/// the highest `n` this device has seen for the key, under its session. Past
/// `Number.MAX_SAFE_INTEGER` there is no higher number; the write keeps that
/// `n`, and the session compare decides between equal ones.
pub fn next_sync_revision(highest_seen: f64, session: &str) -> SyncRevision {
    SyncRevision { n: (highest_seen + 1.0).min(MAX_SAFE_INTEGER), session: session.to_owned() }
}
