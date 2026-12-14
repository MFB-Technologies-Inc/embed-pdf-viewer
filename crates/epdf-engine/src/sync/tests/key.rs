//! Port of `packages/engine/core/test/sync/key.test.ts`.

use serde_json::{Value, json};

use crate::identity::{AnnotationRef, PageObjectNumber, PageRef};
use crate::sync::{SyncKey, decode_sync_key, encode_sync_key, is_sync_key, page_of_sync_key};

fn page() -> PageRef {
    PageRef::new(PageObjectNumber::new(3).unwrap())
}

fn named() -> SyncKey {
    SyncKey::Named { page: page(), name: "a:b c".into() }
}

fn by_object() -> SyncKey {
    SyncKey::Base {
        annotation_ref: AnnotationRef::ObjectNumber { page: page().object_number(), annot: 42 },
    }
}

fn by_index() -> SyncKey {
    SyncKey::Base {
        annotation_ref: AnnotationRef::BaseIndex { page: page().object_number(), base_index: 2 },
    }
}

// ts: packages/engine/core/test/sync/key.test.ts:13
#[test]
fn encode_gives_each_kind_of_key_one_string_form_which_decodes_back_to_it() {
    assert_eq!(encode_sync_key(&named()), "named:3:a:b c");
    assert_eq!(encode_sync_key(&by_object()), "base:3:obj:42");
    assert_eq!(encode_sync_key(&by_index()), "base:3:base:2");
    for key in [named(), by_object(), by_index()] {
        assert_eq!(decode_sync_key(&encode_sync_key(&key)), Some(key));
    }
}

// ts: packages/engine/core/test/sync/key.test.ts:22
#[test]
fn encode_gives_the_same_string_whatever_order_the_json_of_a_key_has_its_fields_in() {
    let reordered: Value = serde_json::from_str(
        r#"{"name":"a:b c","page":{"objectNumber":3,"kind":"objectNumber"},"kind":"named"}"#,
    )
    .unwrap();
    let key = SyncKey::from_value(&reordered).expect("a key");
    assert_eq!(encode_sync_key(&key), encode_sync_key(&named()));
}

// ts: packages/engine/core/test/sync/key.test.ts:29
/// Upstream throws a `RangeError` when it encodes a key on page 0. Here no
/// key can hold page 0: neither the page ref nor the JSON reads.
#[test]
fn encode_refuses_a_key_on_a_page_no_file_can_hold() {
    assert!(PageObjectNumber::new(0).is_err());
    let zero = json!({ "kind": "named", "page": { "kind": "objectNumber", "objectNumber": 0 }, "name": "x" });
    assert_eq!(SyncKey::from_value(&zero), None);
}

// ts: packages/engine/core/test/sync/key.test.ts:37
#[test]
fn decode_is_none_for_text_that_is_no_key() {
    for text in [
        "",
        "named",
        "named:3",
        "named:0:x",
        "named:03:x",
        "named:-3:x",
        "named:abc:x",
        "base:3:obj:abc",
        "base:3:other:1",
        "widget:3:x",
    ] {
        assert_eq!(decode_sync_key(text), None, "{text:?}");
    }
}

// ts: packages/engine/core/test/sync/key.test.ts:56
#[test]
fn is_sync_key_accepts_keys_and_nothing_with_a_field_a_key_has_not() {
    let page = json!({ "kind": "objectNumber", "objectNumber": 3 });
    assert!(is_sync_key(&named().to_value()));
    assert!(is_sync_key(&by_object().to_value()));
    assert!(is_sync_key(&by_index().to_value()));
    let mut extra = named().to_value();
    extra["extra"] = json!(1);
    assert!(!is_sync_key(&extra));
    let mut both = by_object().to_value();
    both["ref"]["baseIndex"] = json!(1);
    assert!(!is_sync_key(&both));
    assert!(!is_sync_key(&json!({ "kind": "named", "page": page, "name": 7 })));
    assert!(!is_sync_key(&json!({
        "kind": "named", "page": { "kind": "objectNumber", "objectNumber": 1.5 }, "name": "x"
    })));
    assert!(!is_sync_key(
        &json!({ "kind": "base", "ref": { "kind": "name", "page": page, "name": "x" } })
    ));
    assert!(!is_sync_key(&json!({ "kind": "base", "ref": null })));
    assert!(!is_sync_key(&json!("named:3:x")));
    assert!(!is_sync_key(&Value::Null));
}

// ts: packages/engine/core/test/sync/key.test.ts:74
#[test]
fn page_of_sync_key_is_the_page_of_either_kind_of_key() {
    assert_eq!(page_of_sync_key(&named()), page());
    assert_eq!(page_of_sync_key(&by_index()), page());
}
