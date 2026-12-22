//! The pages a write can change the keys of
//! (`packages/engine/services/src/features/sync/internal/pagesWrittenBy.ts`).

use serde_json::Value;

use crate::identity::{AnnotationRef, PageObjectNumber, PageRef};
use crate::sync::key::{is_sync_key, page_of_sync_key};
use crate::sync::types::SyncKey;

/// What a write can touch: the pages it names, or every page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum WrittenPages {
    Pages(Vec<PageObjectNumber>),
    Every,
}

/// The pages a write can add or remove an annotation on, reorder, or give
/// another `/NM`: the pages it names, for a kind listed here as touching
/// only those; none for an undo or a redo, whose pages were read by the
/// change it undoes, and none for a signature that completes, after which
/// the sync starts over on the signed bytes; every page for any other kind,
/// one added later included (`pagesWrittenBy`). A page's keys must be read
/// before the first such write on it, so a kind is listed only where its
/// writes are known to stay on the pages it names.
///
/// A request this cannot read names every page: reading them all is never
/// wrong, only slower.
pub(crate) fn pages_written_by(kind: &str, request: &Value) -> WrittenPages {
    #[cfg(feature = "call-count")]
    if super::probe::pages_asked_names_none(kind, request) {
        return WrittenPages::Pages(Vec::new());
    }
    let pages = |values: &[Option<PageObjectNumber>]| -> WrittenPages {
        match values.iter().copied().collect::<Option<Vec<_>>>() {
            Some(pages) => WrittenPages::Pages(pages),
            None => WrittenPages::Every,
        }
    };
    match kind {
        // An annotation's reply, popup and everything a delete takes with it
        // are on its page: a link to another page is refused.
        "annotations.create" | "annotations.reorder" => pages(&[page_of(request.get("page"))]),
        "annotations.update" | "annotations.delete" => pages(&[ref_page_of(request.get("ref"))]),
        // A fill writes the value and widget appearances. It cannot change
        // the page's annotation list, object refs or names, including on
        // undo.
        "forms.setValue" => WrittenPages::Pages(Vec::new()),
        "document.apply" => {
            let change = request.get("change");
            // An undo, or a redo, writes back only what the change it undoes
            // wrote, on pages that change's job read before it ran.
            let Some(ops) = change.and_then(|change| change.get("ops")) else {
                return WrittenPages::Pages(Vec::new());
            };
            let Some(ops) = ops.as_array() else { return WrittenPages::Every };
            let mut named = Vec::new();
            for op in ops {
                match op.get("type").and_then(Value::as_str) {
                    Some("forms.setValue") => {}
                    Some("annotations.create" | "annotations.reorder") => {
                        named.push(page_of(op.get("page")));
                    }
                    Some("annotations.update" | "annotations.delete") => {
                        named.push(ref_page_of(op.get("ref")));
                    }
                    _ => return WrittenPages::Every,
                }
            }
            pages(&named)
        }
        "sync.answer" => {
            // The tracker rejects a malformed envelope before any PDF write.
            let answer = request.get("answer");
            let records = answer.and_then(|answer| answer.get("records"));
            let none = answer.and_then(|answer| answer.get("none")).and_then(Value::as_array);
            match (records.filter(|records| records.is_array()), none) {
                (Some(records), Some(none)) => pages_of_records(Some(records), none),
                _ => WrittenPages::Pages(Vec::new()),
            }
        }
        "sync.apply" => pages_of_records(request.get("records"), &[]),
        // It writes no annotation of the document as it is: it installs the
        // signed bytes, whose keys are read anew.
        "signatures.complete" => WrittenPages::Pages(Vec::new()),
        _ => WrittenPages::Every,
    }
}

fn page_of(value: Option<&Value>) -> Option<PageObjectNumber> {
    PageRef::from_value(value?, "page").ok().map(|page| page.object_number())
}

fn ref_page_of(value: Option<&Value>) -> Option<PageObjectNumber> {
    serde_json::from_value::<AnnotationRef>(value?.clone()).ok().map(|reference| reference.page())
}

/// The pages records write on: each one's key names it, and what a record
/// links to (its reply's parent, a popup's parent) is on the same page; an
/// answer's keys without a row, `none`, are on theirs. A record whose keys
/// can't be read makes it every page (`pagesOfRecords`).
fn pages_of_records(records: Option<&Value>, none: &[Value]) -> WrittenPages {
    let Some(records) = records.and_then(Value::as_array) else { return WrittenPages::Every };
    let mut pages = Vec::new();
    let mut add = |key: Option<&Value>| -> bool {
        let Some(key) = key.filter(|key| is_sync_key(key)) else { return false };
        match SyncKey::from_value(key) {
            Some(key) => {
                pages.push(page_of_sync_key(&key).object_number());
                true
            }
            None => false,
        }
    };
    for key in none {
        if !add(Some(key)) {
            return WrittenPages::Every;
        }
    }
    for record in records {
        if !add(record.get("key")) {
            return WrittenPages::Every;
        }
        let data = record.get("data").filter(|data| data.is_object());
        let reply = data.and_then(|data| data.get("reply")).filter(|reply| truthy(reply));
        if let Some(reply) = reply
            && !add(reply.get("to"))
        {
            return WrittenPages::Every;
        }
        let parent = data.and_then(|data| data.get("parent")).filter(|parent| truthy(parent));
        if let Some(parent) = parent
            && !add(Some(parent))
        {
            return WrittenPages::Every;
        }
    }
    WrittenPages::Pages(pages)
}

fn truthy(value: &Value) -> bool {
    !matches!(value, Value::Null | Value::Bool(false))
        && value.as_str() != Some("")
        && value.as_f64() != Some(0.0)
}
