//! `write/groups.ts`: the form's groups, as the app sets them: who this
//! document's groups are (`setGroups()`), and who new fields are placed for
//! (the design assignment: a group, anyone or nobody). Both are session
//! state a toolbar sets and reads; neither is written into the PDF. A field
//! placed with a tool gets the design assignment (`tools/handlers.rs`);
//! nobody's, where it starts, is a field in no group. `setDesignGroup()` is
//! the released shorthand: a group's id, or `null` for nobody.

use epdf_kernel::Error;
use serde_json::{Value, json};

/// `namedGroupsOf(groups)`: the app's list as the state holds it, each id
/// once (the first entry of an id is the group). Each entry is a
/// `FormGroupInput`: `{ id, label?, color? }`.
fn named_groups_of(groups: &[Value]) -> Vec<Value> {
    let mut named: Vec<Value> = Vec::new();
    for group in groups {
        let id = group.get("id").cloned().unwrap_or(Value::Null);
        if named.iter().any(|g| g["id"] == id) {
            continue;
        }
        let or_null = |key: &str| match group.get(key) {
            Some(value) if !value.is_null() && !epdf_kernel::is_undefined(value) => value.clone(),
            _ => Value::Null,
        };
        named.push(json!({ "id": id, "label": or_null("label"), "color": or_null("color") }));
    }
    named
}

impl crate::controller::Core {
    /// `setGroups(groups)`: say who this document's groups are, the whole
    /// list; an empty one clears it. Fires `onGroupsChanged`; the same list
    /// again changes nothing.
    pub fn set_groups(&self, groups: &[Value]) {
        let named = named_groups_of(groups);
        self.cx.update_state(|state| crate::model::set_groups(state, named));
    }

    /// `getDesignGroup()`: the group fields placed with a tool go in, or
    /// `None`, where it starts: also while they are for anyone.
    pub fn get_design_group(&self) -> Option<String> {
        crate::model::group_id_of_assignment(&self.get_design_assignment())
            .as_str()
            .map(str::to_string)
    }

    /// `getDesignAssignment()`: who fields placed with a tool are for: a
    /// group, anyone, or nobody (`{ kind: 'unassigned' }`), where it starts.
    pub fn get_design_assignment(&self) -> Value {
        self.cx.state().get("designAssignment").cloned().unwrap_or_else(crate::model::unassigned)
    }

    /// `setDesignGroup(groupId)`: fields placed with a tool go into this
    /// group; `None` names none. The same as `setDesignAssignment()` with the
    /// group, or nobody for `None`. Fires `onDesignGroupChanged`. Throws
    /// `permission-denied` for a group the session may not put a field in.
    pub fn set_design_group(&self, group_id: Option<&str>) -> Result<(), Error> {
        let named = crate::services::groups::checked_assignment(
            &crate::model::assignment_of_group(group_id),
        )?;
        // Nobody's takes no right of its own: whoever may design the form names it.
        if let Some(group) = group_id {
            self.assert_may_set_group(group, "form.setDesignGroup")?;
        }
        self.cx.update_state(|state| crate::model::set_design_assignment(state, named));
        Ok(())
    }

    /// `setDesignAssignment(assignment)`: a field placed with a tool gets this
    /// assignment. Fires `onDesignGroupChanged`. Throws `permission-denied`
    /// for an assignment the user may not give (`canAssign`), and
    /// `invalid-input` for what is no assignment.
    pub fn set_design_assignment(&self, assignment: &Value) -> Result<(), Error> {
        // What is no assignment (a misspelt kind) is refused before it is
        // stored: a field placed for it would be nobody's, with nothing said.
        let named = crate::services::groups::checked_assignment(assignment)?;
        if named["kind"] != "unassigned" {
            self.assert_may_assign(&named, "form.setDesignAssignment")?;
        }
        self.cx.update_state(|state| crate::model::set_design_assignment(state, named));
        Ok(())
    }
}
