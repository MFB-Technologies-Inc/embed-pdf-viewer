//! Whether a record may be applied as the write of the person who made it
//! (`core/src/sync/rights.ts`): checked with the normal scope rules, as if
//! their session had made it, so a backend can run the same check on its
//! own rows without the PDF.

use serde::Deserialize;
use serde_json::{Map, Value};

use super::types::{SyncExisting, SyncOwner, SyncRecord};
use crate::auth::scope::parser::InvalidScope;
use crate::auth::scope::resolver::{check_capability, check_collab, check_set_group, parse_all};
use crate::auth::scope::types::{
    CollabAction, CollabEntity, CollabFilter, CollabTarget, DocCapability, IdentityClaims,
    ParsedScope, PdfPermissionFlags,
};
use crate::error::{EngineError, EngineErrorCode};
use crate::features::signature::protection::protected_capabilities;
use crate::features::signature::types::DocumentProtection;
pub use crate::host::WireAuthorityIdentity as Identity;

/// Sending pending work reads and exports it
/// (`SYNC_OUTGOING_CAPABILITIES`).
#[cfg_attr(test, allow(dead_code))]
pub(crate) const SYNC_OUTGOING_CAPABILITIES: [&str; 2] = ["doc.annotate.read", "doc.download"];
/// Receiving answers can replace annotations
/// (`SYNC_INCOMING_CAPABILITIES`).
#[cfg_attr(test, allow(dead_code))]
pub(crate) const SYNC_INCOMING_CAPABILITIES: [&str; 2] =
    ["doc.annotate.modify", "doc.annotate.import"];

/// The person a change is applied as (`SyncAuthor`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncAuthor {
    /// Needs a `userId`: who last changed an annotation is the author of the
    /// record, the same in whatever order records arrive.
    pub identity: Identity,
    pub scope: Vec<String>,
    /// For an app with no order it trusts: the start of every name this
    /// author's sessions mint. A record may then create an annotation only
    /// under a name that starts with it; any other record can only change an
    /// annotation that is there, and waits while it isn't.
    #[serde(default)]
    pub name_prefix: Option<String>,
}

/// An author, and what the document they write in allows
/// (`SyncAuthorContext`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SyncAuthorContext {
    pub author: SyncAuthor,
    pub permission_flags: PdfPermissionFlags,
    /// What the signatures in the document forbid; `None` when nothing is
    /// enforced.
    #[serde(default)]
    pub protection: Option<DocumentProtection>,
}

impl SyncAuthorContext {
    /// The context as the engine builds it (`syncAuthorContext`), for its
    /// UTF-8 JSON size: `author`, `permissionFlags`, `protection`, with the
    /// identity's absent fields and an absent name prefix left out, as
    /// `JSON.stringify` leaves out `undefined`.
    pub(crate) fn to_value(&self) -> Value {
        let identity = &self.author.identity;
        let mut named = Map::new();
        for (field, value) in [
            ("userId", &identity.user_id),
            ("displayName", &identity.display_name),
            ("email", &identity.email),
            ("title", &identity.title),
            ("organization", &identity.organization),
            ("organizationalUnit", &identity.organizational_unit),
            ("groupId", &identity.group_id),
        ] {
            if let Some(value) = value {
                named.insert(field.to_owned(), Value::String(value.clone()));
            }
        }
        let mut author = Map::new();
        author.insert("identity".to_owned(), Value::Object(named));
        author.insert(
            "scope".to_owned(),
            Value::Array(self.author.scope.iter().cloned().map(Value::String).collect()),
        );
        if let Some(prefix) = &self.author.name_prefix {
            author.insert("namePrefix".to_owned(), Value::String(prefix.clone()));
        }
        let mut context = Map::new();
        context.insert("author".to_owned(), Value::Object(author));
        context.insert(
            "permissionFlags".to_owned(),
            serde_json::to_value(self.permission_flags).unwrap_or(Value::Null),
        );
        context.insert(
            "protection".to_owned(),
            self.protection
                .as_ref()
                .and_then(|protection| serde_json::to_value(protection).ok())
                .unwrap_or(Value::Null),
        );
        Value::Object(context)
    }
}

/// What a record may become as its author's write (`SyncRightsVerdict`).
#[derive(Debug, Clone, PartialEq)]
pub enum SyncRightsVerdict {
    /// It may be applied, as `record`: stamped as the author's own write
    /// would be, and a delete with whose annotation it deleted.
    Allowed { record: SyncRecord },
    /// `permission-denied` or `protected-document`.
    Refused { reason: super::types::SyncDropReason },
    /// It would create an annotation under a name its author may not
    /// create: it waits for one to be there.
    Unconfirmed,
}

/// `assertAnnotationNamePrefix`: a prefix is nonempty text without a null
/// character.
pub(crate) fn assert_annotation_name_prefix(prefix: Option<&str>) -> Result<(), EngineError> {
    match prefix {
        Some(prefix) if prefix.is_empty() || prefix.contains('\0') => {
            Err(EngineError::with_message(
                EngineErrorCode::InvalidArg,
                "an annotation name prefix must be nonempty text without a null character",
            ))
        }
        _ => Ok(()),
    }
}

/// Refuse an incomplete author or invalid grants before checking any record
/// (`assertSyncAuthor`).
pub(crate) fn assert_sync_author(context: &SyncAuthorContext) -> Result<(), EngineError> {
    let author = &context.author;
    let named = author
        .identity
        .user_id
        .as_deref()
        .is_some_and(|id| !id.trim_matches(crate::js_number::is_js_space).is_empty());
    if !named {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a sync author needs a user id: who last changed an annotation is the author of the record",
        ));
    }
    parse_all(&author.scope).map_err(invalid_scope)?;
    assert_annotation_name_prefix(author.name_prefix.as_deref())
}

/// `InvalidScope`: an `InvalidArg` naming the scope and why.
fn invalid_scope(error: InvalidScope) -> EngineError {
    EngineError::with_message(
        EngineErrorCode::InvalidArg,
        format!("invalid scope \"{}\": {}", error.scope, error.reason),
    )
    .with_details(serde_json::json!({ "scope": error.scope, "reason": error.reason }))
}

/// Check `record` as its author's write, against `existing`: whose the
/// annotation its key names is, as the device knows it, shown, waiting or
/// deleted; `None` when the device knows of none (`checkSyncRecord`). The
/// record's own `owner` is never read. `InvalidArg` when the author has no
/// user id.
///
/// With an owner, a record is a change to that person's annotation: one
/// with data is checked and stamped as an update, so a deleted annotation
/// comes back as theirs; a delete is checked as a delete of theirs. With
/// none, a record with data creates the annotation: with a name prefix only
/// under a name that starts with it, and under any other name it waits. A
/// delete of an annotation that isn't there removes nothing but can
/// suppress a later delivery of the create; under the author's own prefix,
/// or with no prefix, it needs permission to delete their own annotation,
/// and under another prefix it waits. A delete is checked for the
/// annotation it names only.
pub fn check_sync_record(
    record: &SyncRecord,
    existing: Option<&SyncExisting>,
    context: &SyncAuthorContext,
) -> Result<SyncRightsVerdict, EngineError> {
    assert_sync_author(context)?;
    if protected_capabilities(context.protection.as_ref())
        .contains(&DocCapability::DocAnnotateModify)
    {
        return Ok(SyncRightsVerdict::Refused {
            reason: super::types::SyncDropReason::ProtectedDocument,
        });
    }
    let author = &context.author;
    let owner = existing.map(|existing| &existing.owner);
    if owner.is_none() && !may_create(record, author) {
        return Ok(SyncRightsVerdict::Unconfirmed);
    }
    // `assert_sync_author` parsed the scope already.
    let parsed = parse_all(&author.scope).map_err(invalid_scope)?;
    let grants = Grants { scope: &parsed, permission_flags: context.permission_flags };
    let rest = record.without("owner");
    let refused =
        || SyncRightsVerdict::Refused { reason: super::types::SyncDropReason::PermissionDenied };
    if record.is_delete() {
        // Even before a create arrives, a delete would prevent it from
        // showing.
        let target = owner.cloned().unwrap_or_else(|| owner_as(author));
        if !check_collab(
            CollabAction::Delete,
            &collab_target_of(target.user_id.as_ref(), target.group_id.as_ref()),
            &parsed,
            &claims_of(&author.identity),
            context.permission_flags,
        ) {
            return Ok(refused());
        }
        return Ok(SyncRightsVerdict::Allowed { record: rest.with("owner", target.to_value()) });
    }
    // Upstream reads `data.subtype` of whatever `data` is; anything but an
    // annotation or `null` throws there, and is refused here.
    let Some(data) = record.data() else {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a sync record's data is an annotation or null",
        ));
    };
    let actor = match owner {
        None => {
            let group = data.get("groupId").filter(|group| !group.is_null());
            authorize_create(&author.identity, &grants, data.get("subtype"), group)
        }
        Some(owner) => authorize_update(&author.identity, &grants, owner, data.get("groupId")),
    };
    match actor {
        Ok(actor) => Ok(SyncRightsVerdict::Allowed {
            record: stamped(&rest, data, actor.as_ref(), &author.identity, owner),
        }),
        // Any refusal of the write, `InvalidArg` included, is the author's
        // to bear: the record is dropped.
        Err(_) => Ok(refused()),
    }
}

/// Whether `record` may make its annotation: with no prefix any name, else
/// one under it.
fn may_create(record: &SyncRecord, author: &SyncAuthor) -> bool {
    let Some(prefix) = &author.name_prefix else { return true };
    matches!(record.key(), Some(super::types::SyncKey::Named { name, .. }) if name.starts_with(prefix.as_str()))
}

/// The owner of an annotation `author` would make: theirs, in their group.
fn owner_as(author: &SyncAuthor) -> SyncOwner {
    let identity = &author.identity;
    SyncOwner {
        author: identity.display_name.clone(),
        user_id: identity.user_id.clone(),
        created_by: identity.user_id.clone(),
        group_id: identity.group_id.clone(),
    }
}

/// `{ scope, permissionFlags }`, the scope parsed.
struct Grants<'a> {
    scope: &'a [ParsedScope],
    permission_flags: PdfPermissionFlags,
}

/// `AnnotationActor`: the attribution a write stamps. Its group is the
/// value the record named, which need not be text.
#[derive(Debug, Default)]
struct Actor {
    user_id: Option<String>,
    group_id: Option<Value>,
    display_name: Option<String>,
}

impl Actor {
    /// `actor.userId || actor.groupId || actor.displayName ? actor :
    /// undefined`.
    fn named(self) -> Option<Self> {
        let text = |value: &Option<String>| value.as_deref().is_some_and(|v| !v.is_empty());
        (text(&self.user_id)
            || self.group_id.as_ref().is_some_and(truthy)
            || text(&self.display_name))
        .then_some(self)
    }
}

/// JavaScript's truthiness of a JSON value.
fn truthy(value: &Value) -> bool {
    match value {
        Value::Null => false,
        Value::Bool(flag) => *flag,
        Value::Number(number) => number.as_f64().is_some_and(|n| n != 0.0 && !n.is_nan()),
        Value::String(text) => !text.is_empty(),
        Value::Array(_) | Value::Object(_) => true,
    }
}

fn claims_of(identity: &Identity) -> IdentityClaims {
    IdentityClaims {
        user_id: identity.user_id.clone(),
        group_id: identity.group_id.clone(),
        groups: Vec::new(),
        display_name: identity.display_name.clone(),
    }
}

/// `collabTargetOf`: a user id and group that are nonempty text. A group
/// that is not text matches no `group=` filter, as `===` compares it, which
/// is what no group matches too.
fn collab_target_of(user_id: Option<&String>, group_id: Option<&String>) -> CollabTarget {
    let nonempty = |value: Option<&String>| value.filter(|v| !v.is_empty()).cloned();
    CollabTarget { user_id: nonempty(user_id), group_id: nonempty(group_id) }
}

/// `checkSetGroup('annotations', group, …)`, for a group that may not be
/// text: one that is not equals no default group and no `group=` filter.
fn may_set_group(group: &Value, default_group: Option<&str>, scope: &[ParsedScope]) -> bool {
    if let Some(group) = group.as_str() {
        return check_set_group(CollabEntity::Annotations, group, default_group, scope);
    }
    scope.iter().any(|s| match s {
        ParsedScope::Wildcard => true,
        ParsedScope::Collab { action, filter: CollabFilter::All, .. } => {
            action.covers(CollabAction::SetGroup)
        }
        _ => false,
    })
}

fn permission_denied(what: &str) -> EngineError {
    EngineError::permission_denied(what, Some("target"), None)
}

/// `authorizeWidgetWrite`: form design, and no group to set.
fn authorize_widget_write(
    identity: &Identity,
    grants: &Grants<'_>,
    group: Option<&Value>,
) -> Result<Option<Actor>, EngineError> {
    if !check_capability(DocCapability::DocFormsModify, grants.scope, grants.permission_flags) {
        return Err(permission_denied("doc.forms.modify"));
    }
    if group.is_some_and(Value::is_string) {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "a widget has no group of its own: a form field's group is the field's",
        ));
    }
    Ok(Actor {
        user_id: identity.user_id.clone(),
        group_id: None,
        display_name: identity.display_name.clone(),
    }
    .named())
}

/// `authorizeAnnotationCreate`, with grants: the group the annotation goes
/// in (`None` left out, the identity's own), checked as a group assignment,
/// and the create checked against the scope's collab rules.
fn authorize_create(
    identity: &Identity,
    grants: &Grants<'_>,
    subtype: Option<&Value>,
    group_id: Option<&Value>,
) -> Result<Option<Actor>, EngineError> {
    if subtype.and_then(Value::as_str) == Some("widget") {
        return authorize_widget_write(identity, grants, group_id);
    }
    let group: Option<Value> = match group_id {
        None => identity.group_id.clone().map(Value::String),
        Some(group) => Some(group.clone()),
    };
    if let Some(group) = &group
        && !may_set_group(group, identity.group_id.as_deref(), grants.scope)
    {
        return Err(permission_denied(&format!(
            "annotations:set-group:group={}",
            group.as_str().map_or_else(|| super::codec::json_text(group), str::to_owned)
        )));
    }
    let target = collab_target_of(
        identity.user_id.as_ref(),
        group.as_ref().and_then(Value::as_str).map(str::to_owned).as_ref(),
    );
    if !check_collab(
        CollabAction::Create,
        &target,
        grants.scope,
        &claims_of(identity),
        grants.permission_flags,
    ) {
        return Err(permission_denied("annotations:create"));
    }
    Ok(Actor {
        user_id: identity.user_id.clone(),
        group_id: group,
        display_name: identity.display_name.clone(),
    }
    .named())
}

/// `authorizeAnnotationUpdate`, with grants: the update checked against the
/// annotation's owner, and a new group checked as a group assignment. A
/// group is never removed.
fn authorize_update(
    identity: &Identity,
    grants: &Grants<'_>,
    owner: &SyncOwner,
    patch_group: Option<&Value>,
) -> Result<Option<Actor>, EngineError> {
    let target = collab_target_of(owner.user_id.as_ref(), owner.group_id.as_ref());
    if !check_collab(
        CollabAction::Update,
        &target,
        grants.scope,
        &claims_of(identity),
        grants.permission_flags,
    ) {
        return Err(permission_denied("annotations:update"));
    }
    if patch_group.is_some_and(Value::is_null) && target.group_id.is_some() {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            "an annotation's group can't be removed",
        ));
    }
    let reassigning = patch_group
        .and_then(Value::as_str)
        .filter(|group| Some(*group) != target.group_id.as_deref());
    if let Some(group) = reassigning
        && !check_set_group(
            CollabEntity::Annotations,
            group,
            identity.group_id.as_deref(),
            grants.scope,
        )
    {
        return Err(permission_denied(&format!("annotations:set-group:group={group}")));
    }
    Ok(Actor {
        user_id: identity.user_id.clone(),
        group_id: reassigning.map(|group| Value::String(group.to_owned())),
        display_name: identity.display_name.clone(),
    }
    .named())
}

/// `record` with the attribution its author's own write would give it
/// (`stamped`): a create is theirs, in the group the record names; an
/// update keeps `owner`, whose the annotation is, and says the author
/// changed it. Dates come from the record.
fn stamped(
    record: &SyncRecord,
    data: &Map<String, Value>,
    actor: Option<&Actor>,
    identity: &Identity,
    owner: Option<&SyncOwner>,
) -> SyncRecord {
    let text = |value: &Option<String>| value.clone().map_or(Value::Null, Value::String);
    let actor_group = actor.and_then(|actor| actor.group_id.clone());
    let user_id = text(&identity.user_id);
    let attribution: [(&str, Value); 5] = match owner {
        Some(owner) => [
            ("author", text(&owner.author)),
            ("userId", text(&owner.user_id)),
            ("createdBy", text(&owner.created_by)),
            ("modifiedBy", user_id),
            ("groupId", actor_group.unwrap_or_else(|| text(&owner.group_id))),
        ],
        None => [
            ("author", text(&identity.display_name)),
            ("userId", user_id.clone()),
            ("createdBy", user_id.clone()),
            ("modifiedBy", user_id),
            ("groupId", actor_group.unwrap_or(Value::Null)),
        ],
    };
    let mut data = data.clone();
    for (field, value) in attribution {
        data.insert(field.to_owned(), value);
    }
    data.insert("importedBy".into(), Value::Null);
    record.with("data", Value::Object(data))
}
