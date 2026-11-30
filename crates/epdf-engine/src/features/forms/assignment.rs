//! Who fills a form field in, its assignment (`core/src/forms/assignment.ts`,
//! #1166, #1171): one group's signers, every signer, or no one in
//! particular. The PDF keeps it in the field's `/EMBD_Metadata`, as
//! `/GroupID` and `/ForAnyone`; `groupId` is the shorthand that came before
//! it.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::dto::Patch;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::forms::snapshot::FormFieldFamily;

/// Who fills a form field in (`FieldAssignment`):
///   - `group`: the signers of one group (`groupId`), the buyer's fields;
///   - `anyone`: every user who may fill in some field, each signer and the
///     sender. A signing that names no lock locks such a field once it
///     holds a value. A signature field is never one: one signer signs it;
///   - `unassigned`: no one in particular, which leaves the field to the
///     users who may fill in every field, such as the sender.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "camelCase", rename_all_fields = "camelCase")]
pub enum FieldAssignment {
    Group {
        group_id: String,
    },
    Anyone,
    #[default]
    Unassigned,
}

/// The longest group id, in UTF-16 code units, as `.length` counts them.
const GROUP_ID_MAX_LENGTH: usize = 256;

impl FieldAssignment {
    /// `assignmentOfGroup`: the assignment a group id names, as `groupId`
    /// reads and writes it: that group, or `unassigned` for none.
    pub fn of_group(group_id: Option<&str>) -> Self {
        match group_id {
            Some(group_id) => Self::Group { group_id: group_id.to_owned() },
            None => Self::Unassigned,
        }
    }

    /// `groupIdOfAssignment`: the group id it reads as (`FormField.groupId`):
    /// its group's, else `None`.
    pub fn group_id(&self) -> Option<&str> {
        match self {
            Self::Group { group_id } => Some(group_id),
            _ => None,
        }
    }

    pub fn is_anyone(&self) -> bool {
        matches!(self, Self::Anyone)
    }
}

fn invalid(member: &str, message: &str) -> EngineError {
    EngineError::with_message(EngineErrorCode::InvalidArg, message)
        .with_details(serde_json::json!({ "field": member }))
}

/// `draftAssignment`: the assignment a new field gets: what the draft names
/// (`assignment`, or the `groupId` that came before it), else `unassigned`.
/// Refused with `InvalidArg` as [`assignment_after`] says.
pub fn draft_assignment(
    family: FormFieldFamily,
    group_id: &Patch<Value>,
    assignment: &Patch<Value>,
) -> Result<FieldAssignment, EngineError> {
    checked_for_family(named_assignment(group_id, assignment)?.unwrap_or_default(), family)
}

/// `assignmentAfter`: the assignment an update leaves: what the patch names,
/// else the field's own (`was`). Either member works from any assignment:
/// `assignment` says it whole, and `groupId` is the shorthand, a group id
/// for that group and `null` for `unassigned`. Refused with `InvalidArg`
/// (`details.field` naming the member): both members in one write, an
/// assignment that isn't one of the three (a group's id is 1 to 256
/// characters), and `anyone` on a signature field.
pub fn assignment_after(
    group_id: &Patch<Value>,
    assignment: &Patch<Value>,
    family: FormFieldFamily,
    was: &FieldAssignment,
) -> Result<FieldAssignment, EngineError> {
    match named_assignment(group_id, assignment)? {
        None => Ok(was.clone()),
        Some(named) => checked_for_family(named, family),
    }
}

/// [`draft_assignment`] and [`assignment_after`] on a wire object's members.
pub fn members_of(write: &Map<String, Value>) -> (Patch<Value>, Patch<Value>) {
    let member = |key: &str| match write.get(key) {
        None => Patch::Keep,
        Some(Value::Null) => Patch::Clear,
        Some(value) => Patch::Set(value.clone()),
    };
    (member("groupId"), member("assignment"))
}

/// `withAssignment`: a field as something older than `assignment` wrote it,
/// made whole: its group, else `unassigned`. An older server answers with
/// such a field, and a bundle kept from an earlier version holds them. A
/// field that has one comes back as it is.
pub fn with_assignment(field: &mut Map<String, Value>) {
    if field.contains_key("assignment") {
        return;
    }
    let group_id = field.get("groupId").and_then(Value::as_str);
    let assignment = FieldAssignment::of_group(group_id);
    field.insert(
        "assignment".into(),
        serde_json::to_value(assignment).expect("an assignment serializes"),
    );
}

/// The assignment a write names, checked, or `None` when it names none.
fn named_assignment(
    group_id: &Patch<Value>,
    assignment: &Patch<Value>,
) -> Result<Option<FieldAssignment>, EngineError> {
    if !assignment.is_keep() && !group_id.is_keep() {
        return Err(invalid(
            "assignment",
            "name a field's assignment or its groupId, not both: { kind: \"group\", groupId } \
             says both",
        ));
    }
    match assignment {
        Patch::Keep => {}
        Patch::Clear => return Err(shape_refusal()),
        Patch::Set(value) => return checked_shape(value).map(Some),
    }
    match group_id {
        Patch::Keep => Ok(None),
        Patch::Clear => Ok(Some(FieldAssignment::Unassigned)),
        Patch::Set(group_id) => {
            let group_id = checked_group_id(group_id, "groupId")?;
            Ok(Some(FieldAssignment::Group { group_id }))
        }
    }
}

fn shape_refusal() -> EngineError {
    invalid(
        "assignment",
        "a field's assignment is { kind: 'group', groupId }, { kind: 'anyone' } or { kind: \
         'unassigned' }",
    )
}

fn checked_shape(assignment: &Value) -> Result<FieldAssignment, EngineError> {
    match assignment.get("kind").and_then(Value::as_str) {
        Some("anyone") => Ok(FieldAssignment::Anyone),
        Some("unassigned") => Ok(FieldAssignment::Unassigned),
        Some("group") => {
            let group_id = assignment.get("groupId").unwrap_or(&Value::Null);
            Ok(FieldAssignment::Group { group_id: checked_group_id(group_id, "assignment")? })
        }
        _ => Err(shape_refusal()),
    }
}

fn checked_group_id(group_id: &Value, member: &str) -> Result<String, EngineError> {
    match group_id {
        Value::String(group_id)
            if (1..=GROUP_ID_MAX_LENGTH).contains(&group_id.encode_utf16().count()) =>
        {
            Ok(group_id.clone())
        }
        _ => {
            let or_null = if member == "groupId" { ", or null for no group" } else { "" };
            Err(invalid(
                member,
                &format!("a field's groupId is 1 to {GROUP_ID_MAX_LENGTH} characters{or_null}"),
            ))
        }
    }
}

fn checked_for_family(
    assignment: FieldAssignment,
    family: FormFieldFamily,
) -> Result<FieldAssignment, EngineError> {
    if assignment.is_anyone() && family == FormFieldFamily::Signature {
        return Err(invalid(
            "assignment",
            "a signature field is signed by one signer, so it is never for anyone",
        ));
    }
    Ok(assignment)
}

#[cfg(test)]
mod tests {
    //! `assignment.test.ts`.
    use super::*;
    use FormFieldFamily::{Signature, Text};
    use serde_json::json;

    fn set(value: Value) -> Patch<Value> {
        Patch::Set(value)
    }

    fn group(id: &str) -> FieldAssignment {
        FieldAssignment::Group { group_id: id.into() }
    }

    #[test]
    fn reads_and_writes_as_the_wire_spells_it() {
        assert_eq!(
            serde_json::to_value(group("dana")).unwrap(),
            json!({ "kind": "group", "groupId": "dana" })
        );
        assert_eq!(
            serde_json::to_value(FieldAssignment::Anyone).unwrap(),
            json!({ "kind": "anyone" })
        );
        assert_eq!(
            serde_json::from_value::<FieldAssignment>(json!({ "kind": "unassigned" })).unwrap(),
            FieldAssignment::Unassigned
        );
        assert_eq!(FieldAssignment::of_group(None), FieldAssignment::Unassigned);
        assert_eq!(group("dana").group_id(), Some("dana"));
        assert_eq!(FieldAssignment::Anyone.group_id(), None);
    }

    #[test]
    fn a_draft_names_either_member_or_neither() {
        let none = Patch::Keep;
        assert_eq!(draft_assignment(Text, &none, &none).unwrap(), FieldAssignment::Unassigned);
        assert_eq!(draft_assignment(Text, &set(json!("dana")), &none).unwrap(), group("dana"));
        assert_eq!(
            draft_assignment(Text, &Patch::Clear, &none).unwrap(),
            FieldAssignment::Unassigned
        );
        assert_eq!(
            draft_assignment(Text, &none, &set(json!({ "kind": "anyone" }))).unwrap(),
            FieldAssignment::Anyone
        );
        assert_eq!(
            draft_assignment(Signature, &none, &set(json!({ "kind": "group", "groupId": "ada" })))
                .unwrap(),
            group("ada")
        );
    }

    #[test]
    fn an_update_works_from_any_assignment_and_keeps_the_field_s_own() {
        let none = Patch::Keep;
        let anyone = FieldAssignment::Anyone;
        assert_eq!(assignment_after(&none, &none, Text, &anyone).unwrap(), anyone);
        assert_eq!(
            assignment_after(&set(json!("ada")), &none, Text, &anyone).unwrap(),
            group("ada")
        );
        assert_eq!(
            assignment_after(&Patch::Clear, &none, Text, &group("dana")).unwrap(),
            FieldAssignment::Unassigned
        );
        assert_eq!(
            assignment_after(&none, &set(json!({ "kind": "anyone" })), Text, &group("dana"))
                .unwrap(),
            anyone
        );
    }

    #[test]
    fn refuses_both_members_a_misspelt_one_an_empty_group_and_anyone_on_a_signature_field() {
        let none = Patch::Keep;
        for (group_id, assignment, family, member) in [
            (set(json!("dana")), set(json!({ "kind": "anyone" })), Text, "assignment"),
            (Patch::Clear, set(json!({ "kind": "unassigned" })), Text, "assignment"),
            (none.clone(), set(json!({ "kind": "everyone" })), Text, "assignment"),
            (none.clone(), set(json!("anyone")), Text, "assignment"),
            (none.clone(), Patch::Clear, Text, "assignment"),
            (none.clone(), set(json!({ "kind": "group", "groupId": "" })), Text, "assignment"),
            (none.clone(), set(json!({ "kind": "group" })), Text, "assignment"),
            (set(json!("")), none.clone(), Text, "groupId"),
            (set(json!("g".repeat(257))), none.clone(), Text, "groupId"),
            (set(json!(7)), none.clone(), Text, "groupId"),
            (none.clone(), set(json!({ "kind": "anyone" })), Signature, "assignment"),
        ] {
            let error = draft_assignment(family, &group_id, &assignment).unwrap_err();
            assert_eq!(error.code, EngineErrorCode::InvalidArg);
            assert_eq!(
                error.details,
                Some(json!({ "field": member })),
                "{group_id:?} {assignment:?}"
            );
        }
        // The longest group id is 256 code units.
        assert!(draft_assignment(Text, &set(json!("g".repeat(256))), &none).is_ok());
    }

    #[test]
    fn gives_an_older_field_its_group_s_assignment_and_leaves_a_whole_one_as_it_is() {
        for (older, assignment) in [
            (
                json!({ "name": "a", "groupId": "dana" }),
                json!({ "kind": "group", "groupId": "dana" }),
            ),
            (json!({ "name": "a", "groupId": null }), json!({ "kind": "unassigned" })),
            (json!({ "name": "a" }), json!({ "kind": "unassigned" })),
        ] {
            let mut field = older.as_object().unwrap().clone();
            with_assignment(&mut field);
            assert_eq!(field["assignment"], assignment);
        }
        let mut whole = json!({ "groupId": null, "assignment": { "kind": "anyone" } })
            .as_object()
            .unwrap()
            .clone();
        with_assignment(&mut whole);
        assert_eq!(whole["assignment"], json!({ "kind": "anyone" }));
    }
}
