//! Port of `packages/engine/core/test/sync/rights.test.ts`.

use serde_json::{Map, Value, json};

use crate::auth::scope::permission_flags::permission_flags_of;
use crate::error::EngineErrorCode;
use crate::sync::rights::Identity;
use crate::sync::{
    SyncAuthor, SyncAuthorContext, SyncDropReason, SyncExisting, SyncOwner, SyncRecord,
    SyncRightsVerdict, check_sync_record, sync_owner_of,
};

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 3 })
}

fn named(name: &str) -> Value {
    json!({ "kind": "named", "page": page(), "name": name })
}

/// A square's data with `fields` spread over it.
fn data(fields: Value) -> Map<String, Value> {
    let mut data =
        json!({ "subtype": "square", "page": page(), "nm": null, "reply": null, "contents": "" })
            .as_object()
            .unwrap()
            .clone();
    for (field, value) in fields.as_object().unwrap() {
        data.insert(field.clone(), value.clone());
    }
    data
}

/// A record under `key`: `fields` over a square, or a delete for `None`.
fn record(key: Value, fields: Option<Value>) -> SyncRecord {
    SyncRecord::from_value(json!({
        "type": "annotation",
        "key": key,
        "rev": { "n": 1, "session": "s" },
        "data": fields.map_or(Value::Null, |fields| Value::Object(data(fields))),
        "resources": {},
    }))
}

fn square(key: Value) -> SyncRecord {
    record(key, Some(json!({})))
}

const SELF_ONLY: [&str; 3] =
    ["doc.annotate.modify", "annotations:update:self", "annotations:delete:self"];

fn context(user_id: &str, scope: &[&str], name_prefix: Option<&str>) -> SyncAuthorContext {
    SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity {
                user_id: Some(user_id.into()),
                display_name: Some(user_id.to_uppercase()),
                group_id: Some("g1".into()),
                ..Identity::default()
            },
            scope: scope.iter().map(|scope| scope.to_string()).collect(),
            name_prefix: name_prefix.map(str::to_owned),
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    }
}

fn bens() -> Map<String, Value> {
    data(
        json!({ "userId": "ben", "author": "BEN", "createdBy": "ben", "modifiedBy": "ben", "groupId": "g1" }),
    )
}

fn bens_owner() -> SyncOwner {
    SyncOwner {
        author: Some("BEN".into()),
        user_id: Some("ben".into()),
        created_by: Some("ben".into()),
        group_id: Some("g1".into()),
    }
}

/// The annotation is there, shown or waiting.
fn there(annotation: &Map<String, Value>) -> SyncExisting {
    SyncExisting { owner: sync_owner_of(annotation) }
}

/// Only the owner its deleted key kept is known.
fn gone(owner: SyncOwner) -> SyncExisting {
    SyncExisting { owner }
}

fn check(
    record: &SyncRecord,
    existing: Option<&SyncExisting>,
    context: &SyncAuthorContext,
) -> SyncRightsVerdict {
    check_sync_record(record, existing, context).expect("a verdict")
}

fn allowed(verdict: SyncRightsVerdict) -> SyncRecord {
    match verdict {
        SyncRightsVerdict::Allowed { record } => record,
        other => panic!("not allowed: {other:?}"),
    }
}

fn refused(reason: SyncDropReason) -> SyncRightsVerdict {
    SyncRightsVerdict::Refused { reason }
}

/// `toMatchObject`: every field of `expected` is in `actual`, equal.
#[track_caller]
fn assert_has(actual: Option<&Map<String, Value>>, expected: Value) {
    let actual = actual.expect("data");
    for (field, value) in expected.as_object().unwrap() {
        assert_eq!(actual.get(field), Some(value), "{field} in {actual:?}");
    }
}

// ts: packages/engine/core/test/sync/rights.test.ts:58
#[test]
fn stamps_a_create_as_the_authors_own_whatever_the_record_says() {
    let verdict = check(
        &record(named("ben-1"), Some(json!({ "userId": "forged", "author": "forged" }))),
        None,
        &context("ben", &SELF_ONLY, Some("ben-")),
    );
    let stamped = allowed(verdict);
    assert_has(
        stamped.data(),
        json!({ "userId": "ben", "author": "BEN", "createdBy": "ben", "modifiedBy": "ben", "groupId": "g1", "importedBy": null }),
    );
}

// ts: packages/engine/core/test/sync/rights.test.ts:76
#[test]
fn holds_a_create_under_a_name_outside_the_authors_prefix_or_under_a_base_key_until_the_annotation_is_there()
 {
    let ben = context("ben", &SELF_ONLY, Some("ben-"));
    assert_eq!(check(&square(named("mal-1")), None, &ben), SyncRightsVerdict::Unconfirmed);
    let base = json!({ "kind": "base", "ref": { "kind": "objectNumber", "page": page(), "objectNumber": 9 } });
    assert_eq!(check(&square(base), None, &ben), SyncRightsVerdict::Unconfirmed);
    allowed(check(&square(named("mal-1")), None, &context("ben", &SELF_ONLY, None)));
}

// ts: packages/engine/core/test/sync/rights.test.ts:91
#[test]
fn keeps_whose_an_annotation_is_on_an_update_and_says_who_changed_it() {
    let verdict = check(
        &record(named("ben-1"), Some(json!({ "contents": "moderated" }))),
        Some(&there(&bens())),
        &context("admin", &["*"], Some("adm-")),
    );
    assert_has(
        allowed(verdict).data(),
        json!({ "userId": "ben", "author": "BEN", "createdBy": "ben", "modifiedBy": "admin", "contents": "moderated" }),
    );
}

// ts: packages/engine/core/test/sync/rights.test.ts:108
#[test]
fn refuses_a_self_authors_change_or_delete_of_someone_elses_annotation() {
    let mallory = context("mallory", &SELF_ONLY, Some("mal-"));
    let bens = there(&bens());
    assert_eq!(
        check(&square(named("ben-1")), Some(&bens), &mallory),
        refused(SyncDropReason::PermissionDenied)
    );
    assert_eq!(
        check(&record(named("ben-1"), None), Some(&bens), &mallory),
        refused(SyncDropReason::PermissionDenied)
    );
    allowed(check(
        &record(named("ben-1"), None),
        Some(&bens),
        &context("ben", &SELF_ONLY, Some("ben-")),
    ));
}

// ts: packages/engine/core/test/sync/rights.test.ts:124
#[test]
fn applies_a_delete_of_nothing_under_the_authors_prefix_and_holds_one_under_another_name() {
    allowed(check(&record(named("ben-1"), None), None, &context("ben", &SELF_ONLY, Some("ben-"))));
    assert_eq!(
        check(&record(named("ben-1"), None), None, &context("mallory", &SELF_ONLY, Some("mal-"))),
        SyncRightsVerdict::Unconfirmed
    );
}

// ts: packages/engine/core/test/sync/rights.test.ts:134
#[test]
fn requires_delete_rights_even_for_a_key_whose_create_has_not_arrived() {
    let deletion = record(named("ben-1"), None);
    assert_eq!(
        check(&deletion, None, &context("ben", &["annotations:create:self"], Some("ben-"))),
        refused(SyncDropReason::PermissionDenied)
    );
}

// ts: packages/engine/core/test/sync/rights.test.ts:141
#[test]
fn refuses_a_create_in_a_group_the_author_may_not_set() {
    assert_eq!(
        check(
            &record(named("ben-1"), Some(json!({ "groupId": "legal" }))),
            None,
            &context("ben", &SELF_ONLY, Some("ben-")),
        ),
        refused(SyncDropReason::PermissionDenied)
    );
}

// ts: packages/engine/core/test/sync/rights.test.ts:154
#[test]
fn refuses_everything_in_a_document_whose_signatures_forbid_annotating() {
    let protection = serde_json::from_value(json!({
        "enforced": "fill", "judged": "fill", "certification": null, "fieldLocks": [], "policyVersion": 1
    }))
    .unwrap();
    let mut admin = context("admin", &["*"], None);
    admin.protection = Some(protection);
    assert_eq!(
        check(&square(named("ben-1")), None, &admin),
        refused(SyncDropReason::ProtectedDocument)
    );
}

// ts: packages/engine/core/test/sync/rights.test.ts:174
#[test]
fn checks_a_record_for_a_deleted_key_against_the_owner_it_kept_an_update_never_a_create_never_held()
{
    let owner = gone(bens_owner());
    let mallory = context("mallory", &SELF_ONLY, Some("mal-"));
    assert_eq!(
        check(&square(named("ben-1")), Some(&owner), &mallory),
        refused(SyncDropReason::PermissionDenied)
    );
    assert_eq!(
        check(&record(named("ben-1"), None), Some(&owner), &mallory),
        refused(SyncDropReason::PermissionDenied)
    );
    let back = check(
        &record(named("ben-1"), Some(json!({ "contents": "back" }))),
        Some(&owner),
        &context("admin", &["*"], Some("adm-")),
    );
    assert_has(
        allowed(back).data(),
        json!({ "userId": "ben", "author": "BEN", "createdBy": "ben", "modifiedBy": "admin", "groupId": "g1" }),
    );
}

// ts: packages/engine/core/test/sync/rights.test.ts:200
#[test]
fn gives_an_allowed_delete_the_owner_of_what_is_there_never_the_records_own() {
    let forged = record(named("ben-1"), None)
        .with("owner", json!({ "author": "X", "userId": "x", "createdBy": "x", "groupId": null }));
    let ben = context("ben", &SELF_ONLY, Some("ben-"));
    let shown = allowed(check(&forged, Some(&there(&bens())), &ben));
    assert_eq!(shown.owner(), Some(sync_owner_of(&bens())));
    // A key never seen, under the author's own name: the author's own.
    let unseen = allowed(check(&forged, None, &ben));
    assert_eq!(unseen.owner(), Some(bens_owner()));
}

// ts: packages/engine/core/test/sync/rights.test.ts:218
#[test]
fn refuses_an_author_with_no_user_id_with_invalid_arg_whatever_the_record() {
    let kiosk = SyncAuthorContext {
        author: SyncAuthor {
            identity: Identity { display_name: Some("Kiosk".into()), ..Identity::default() },
            scope: vec!["*".into()],
            name_prefix: Some("kiosk-".into()),
        },
        permission_flags: permission_flags_of(None),
        protection: None,
    };
    let cases = [
        (square(named("kiosk-1")), None),
        (
            record(named("ben-1"), Some(json!({ "contents": "from the kiosk" }))),
            Some(there(&bens())),
        ),
        (record(named("ben-1"), None), Some(gone(bens_owner()))),
    ];
    for (item, existing) in cases {
        let error = check_sync_record(&item, existing.as_ref(), &kiosk).expect_err("refused");
        assert_eq!(error.code, EngineErrorCode::InvalidArg);
    }
}

// ts: packages/engine/core/test/sync/rights.test.ts:235
#[test]
fn says_the_author_changed_an_annotation_whatever_the_record_or_the_annotation_there_says() {
    let mut ritas = bens();
    ritas.insert("modifiedBy".into(), json!("rita"));
    let verdict = check(
        &record(named("ben-1"), Some(json!({ "contents": "moderated", "modifiedBy": "forged" }))),
        Some(&there(&data(Value::Object(ritas)))),
        &context("admin", &["*"], Some("adm-")),
    );
    assert_eq!(allowed(verdict).data().unwrap()["modifiedBy"], json!("admin"));
}
