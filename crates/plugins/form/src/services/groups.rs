//! `services/groups.ts`: the form's groups as people see them. A field's
//! group is an id in the PDF (`groupId`); who the group is and the color its
//! fields show in are the app's, told to this document with `setGroups()`,
//! and never written into the PDF. Every group shows in a color: its own
//! when the app gives one, else one of eight by its place in the list, so no
//! two of the first eight share one. How strongly it shows is the
//! `fields.tint` setting; at `0` no field shows its group at all.

use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::error::plugin_error;
use serde_json::{Value, json};

use crate::controller::CAPABILITY;

/// `GROUP_COLORS`: the colors of the groups the app gives none. The first
/// group in the list gets the first, and the ninth the first again.
pub const GROUP_COLORS: [&str; 8] =
    ["#ea580c", "#16a34a", "#9333ea", "#2563eb", "#db2777", "#0d9488", "#ca8a04", "#65a30d"];

const MODIFY: &str = "doc.forms.modify";

/// `ANYONE_LABEL`: what a field anyone fills in reads as, in English: the
/// fallback of `form.anyone`.
const ANYONE_LABEL: &str = "Anyone";

/// The two tint settings, by their paths: what a tint that is one of them
/// says it is.
const TINT_COLOR_SETTING: &str = "form.fields.tintColor";
const ANYONE_TINT_COLOR_SETTING: &str = "form.fields.anyoneTintColor";

/// `checkedAssignment(assignment)`: `assignment` as the engine reads it, by
/// the engine's own rule, or `invalid-input` for anything else (a misspelt
/// kind, `null`). Whether a field of some kind may have it is the caller's.
pub fn checked_assignment(assignment: &Value) -> Result<Value, Error> {
    // A text field takes every assignment. `null` for none given: no assignment either.
    let given =
        if epdf_kernel::is_undefined(assignment) { Value::Null } else { assignment.clone() };
    crate::engine::checked_assignment(None, Some(&given), "text", crate::model::unassigned())
        .map_err(|error| epdf_kernel::error::to_plugin_error(CAPABILITY, &error))
}

/// `GroupLook`: a field's group as its boxes show it: who it is, and the
/// accent its fields show in (`RecordAccent`, `{ color, strength }`), `null`
/// while `fields.tint` is `0`.
#[derive(Clone, Debug, PartialEq)]
pub struct GroupLook {
    pub label: Option<String>,
    pub accent: Value,
}

/// `list()`'s memo: the list it made, and the named groups and used ids it
/// was made from.
#[derive(Default)]
pub(crate) struct GroupMemo {
    list: Option<(Value, String, Rc<Vec<Value>>)>,
}

impl crate::controller::Core {
    /// The ids of the groups the form's fields are in, in the fields' order,
    /// as one key (`used()`).
    fn used_groups(&self) -> String {
        let mut ids: Vec<&str> = Vec::new();
        let index = self.view();
        for field in index.fields() {
            if let Some(id) = field.get("groupId").and_then(Value::as_str)
                && !ids.contains(&id)
            {
                ids.push(id);
            }
        }
        serde_json::to_string(&ids).unwrap_or_default()
    }

    /// `groups.list()`, `listGroups()`: the groups the app named, in its
    /// order, then the other groups the form's fields are in. The same list
    /// while nothing changes.
    pub fn list_groups(&self) -> Rc<Vec<Value>> {
        let named = self.cx.state().get("groups").cloned().unwrap_or_else(|| json!([]));
        let used = self.used_groups();
        if let Some((seen_named, seen_used, list)) = &self.group_memo.borrow().list
            && *seen_named == named
            && *seen_used == used
        {
            return list.clone();
        }
        let named_list = named.as_array().cloned().unwrap_or_default();
        let known: Vec<&str> = named_list.iter().filter_map(|g| g["id"].as_str()).collect();
        let others: Vec<Value> = serde_json::from_str::<Vec<String>>(&used)
            .unwrap_or_default()
            .into_iter()
            .filter(|id| !known.contains(&id.as_str()))
            .map(|id| json!({ "id": id, "label": null, "color": null }))
            .collect();
        let list: Vec<Value> = named_list
            .iter()
            .chain(others.iter())
            .enumerate()
            .map(|(place, group)| {
                let color = match group.get("color") {
                    Some(Value::String(color)) => json!(color),
                    _ => json!(GROUP_COLORS[place % GROUP_COLORS.len()]),
                };
                json!({
                    "id": group["id"],
                    "label": group.get("label").cloned().unwrap_or(Value::Null),
                    "color": color,
                })
            })
            .collect();
        let list = Rc::new(list);
        self.group_memo.borrow_mut().list = Some((named, used, list.clone()));
        list
    }

    /// `groups.lookOf(groupId)`: how a group's fields show; `None` for no
    /// group, and for one the list doesn't have.
    pub(crate) fn group_look_of(&self, group_id: Option<&str>) -> Option<GroupLook> {
        let group_id = group_id?;
        let strength = self
            .settings_now()
            .get("fields")
            .and_then(|f| f.get("tint"))
            .and_then(Value::as_f64)
            .unwrap_or(f64::NAN);
        let list = self.list_groups();
        let group = list.iter().find(|g| g["id"].as_str() == Some(group_id))?;
        Some(GroupLook {
            label: group["label"].as_str().map(str::to_string),
            accent: if strength > 0.0 {
                json!({ "color": group["color"], "strength": crate::value::number(strength) })
            } else {
                Value::Null
            },
        })
    }

    /// A setting of `fields`, as JSON.
    fn field_setting(&self, key: &str) -> Value {
        self.settings_now().get("fields").and_then(|f| f.get(key)).cloned().unwrap_or(Value::Null)
    }

    /// A tint that names its setting (`baseTint`, `anyoneTint`): `null` when
    /// the color is `null` or the tint is `0`.
    fn named_tint(&self, color_key: &str, setting: &str) -> Value {
        let color = self.field_setting(color_key);
        let strength = self.field_setting("tint").as_f64().unwrap_or(f64::NAN);
        // Not above 0, NaN included, as TS `!(strength > 0)`.
        if color.is_null() || strength.partial_cmp(&0.0) != Some(std::cmp::Ordering::Greater) {
            return Value::Null;
        }
        json!({ "color": color, "strength": crate::value::number(strength), "setting": setting })
    }

    /// `groups.tintOf(field)`: the tint a field shows in, by who fills it in:
    /// its group's color, else `fields.anyoneTintColor` for a field anyone
    /// fills in, else `fields.tintColor`. `null` while the tint is `0`, and
    /// when the setting it falls to is `null`.
    pub(crate) fn tint_of(&self, assignment: &Value) -> Value {
        match assignment.get("kind").and_then(Value::as_str) {
            Some("group") => self
                .group_look_of(assignment.get("groupId").and_then(Value::as_str))
                .map_or(Value::Null, |look| look.accent),
            Some("anyone") if !self.field_setting("anyoneTintColor").is_null() => {
                self.named_tint("anyoneTintColor", ANYONE_TINT_COLOR_SETTING)
            }
            _ => self.named_tint("tintColor", TINT_COLOR_SETTING),
        }
    }

    /// The viewer's translator, when the i18n plugin is there.
    pub(crate) fn translate(&self, key: &str, fallback: &str) -> String {
        match self.cx.try_get(&epdf_plugin_i18n::I18N).ok().flatten() {
            Some(i18n) => i18n.t(
                key,
                Some(&epdf_plugin_i18n::TranslateOptions {
                    fallback: Some(fallback.into()),
                    ..Default::default()
                }),
            ),
            None => fallback.to_string(),
        }
    }

    /// `groups.anyoneLabel()`: what a field anyone fills in reads as after
    /// its name, "Anyone" in the viewer's language.
    pub(crate) fn anyone_label(&self) -> String {
        self.translate("form.anyone", ANYONE_LABEL)
    }

    /// `maySetEveryGroup()`: `fieldRights().setGroup.all`.
    fn may_set_every_group(&self) -> bool {
        self.doc().is_some_and(|doc| {
            doc.security().field_rights()["setGroup"]["all"] == Value::Bool(true)
        })
    }

    /// `groups.mayAssign(assignment)`, `canAssign()`: a group as `maySet()`
    /// says; anyone when the session may design the form and put a field in
    /// every group; nobody when it may design the form. `false` for what is
    /// no assignment.
    pub fn can_assign(&self, assignment: &Value) -> bool {
        let Ok(named) = checked_assignment(assignment) else { return false };
        self.allows(MODIFY)
            && match named["kind"].as_str() {
                Some("group") => self.may_set_group(named["groupId"].as_str().unwrap_or("")),
                Some("anyone") => self.may_set_every_group(),
                _ => true,
            }
    }

    /// `groups.assertMayAssign(assignment, operation)`.
    pub(crate) fn assert_may_assign(
        &self,
        assignment: &Value,
        operation: &str,
    ) -> Result<(), Error> {
        self.assert_allowed(MODIFY, operation)?;
        let named = checked_assignment(assignment)?;
        let refused = |permission: String| {
            plugin_error(
                "permission-denied",
                CAPABILITY,
                format!("{operation} requires {permission}"),
                None,
                None,
            )
            .with("permission", permission)
        };
        match named["kind"].as_str() {
            Some("group") => {
                let group = named["groupId"].as_str().unwrap_or("");
                if !self.may_set_group(group) {
                    return Err(refused(format!("fields:set-group:group={group}")));
                }
            }
            Some("anyone") if !self.may_set_every_group() => {
                return Err(refused("fields:set-group:all".into()));
            }
            _ => {}
        }
        Ok(())
    }

    /// `maySetGroup(groupId)`: the engine's own answer.
    fn may_set_group(&self, group_id: &str) -> bool {
        self.cx.allows_field("set-group", &json!({ "groupId": group_id }))
    }

    /// `groups.maySet(groupId)`, `canSetGroup()`: the session may design the
    /// form, and the group is its own or one a `fields:set-group`
    /// permission names.
    pub fn can_set_group(&self, group_id: &str) -> bool {
        self.allows(MODIFY) && self.may_set_group(group_id)
    }

    /// `groups.assertMaySet(groupId, operation)`.
    pub(crate) fn assert_may_set_group(
        &self,
        group_id: &str,
        operation: &str,
    ) -> Result<(), Error> {
        self.assert_allowed(MODIFY, operation)?;
        if self.may_set_group(group_id) {
            return Ok(());
        }
        let permission = format!("fields:set-group:group={group_id}");
        Err(plugin_error(
            "permission-denied",
            CAPABILITY,
            format!("{operation} requires {permission}"),
            None,
            None,
        )
        .with("permission", permission))
    }

    /// The design group's and the groups' events, derived from each
    /// committed state change (`createEvents`, `createGroups`).
    pub(crate) fn wire_groups(&self) -> Result<(), Error> {
        let weak = self.weak();
        self.cx.on_state_change(move |next, previous| {
            let Some(core) = weak.upgrade() else { return Ok(()) };
            if next.get("designAssignment") != previous.get("designAssignment") {
                let assignment = next.get("designAssignment").cloned().unwrap_or(Value::Null);
                core.events.design_group_changed.emit(&json!({
                    "groupId": crate::model::group_id_of_assignment(&assignment),
                    "assignment": assignment,
                }));
            }
            if next.get("groups") != previous.get("groups") {
                let groups = core.list_groups();
                core.events.groups_changed.emit(&json!({ "groups": *groups }));
            }
            Ok(())
        });
        Ok(())
    }
}
