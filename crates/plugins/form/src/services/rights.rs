//! `services/fill-rights.ts`: who may fill in, and sign, which field: the
//! engine's own answer per field (`ctx.allowsField`), so a control gated on
//! it never disagrees with the write. A field's group decides: a
//! `fields:fill` (`fields:sign`) permission for its group, or
//! `doc.forms.fill` (`doc.sign`) for every field. A field anyone fills in
//! takes any of them. A field a signed signature locked (`lockedBy`) takes
//! none: the engine finds the lock by the field's name, so every check here
//! takes the whole field.

use std::rc::Rc;

use epdf_kernel::Error;
use serde_json::Value;

impl crate::controller::Core {
    /// Whether settings and the sessions fill/sign permission allow input by hand.
    pub(crate) fn may_fill_by_hand(&self, field: &Value) -> bool {
        let settings = self.settings_now();
        let family = &field["kind"];
        let fillable = match settings.get("fillable") {
            Some(Value::Bool(all)) => *all,
            Some(Value::Array(families)) => families.contains(family),
            _ => false,
        };
        fillable && self.may_fill_or_sign(field)
    }

    /// `rights.mayFillOrSign(field)`: whether the session may fill this
    /// field in, or sign it for a signature field: its permissions alone.
    pub(crate) fn may_fill_or_sign(&self, field: &Value) -> bool {
        if field["kind"] == "signature" { self.may_sign(field) } else { self.may_fill(field) }
    }
    pub(crate) fn takes_input(&self, field: &Value) -> bool {
        field.get("readOnly").and_then(Value::as_bool) != Some(true) && self.may_fill_by_hand(field)
    }

    /// `rights.mayFill(field)`.
    pub fn may_fill(&self, field: &Value) -> bool {
        self.cx.allows_field("fill", field)
    }

    /// `rights.maySign(field)`.
    pub fn may_sign(&self, field: &Value) -> bool {
        self.cx.allows_field("sign", field)
    }

    /// `rights.key()`: what the session's permissions let it fill in and
    /// sign, by who the form's fields are for, as a key that changes when
    /// they do: for memos. By assignment alone, with no field's name: the
    /// permissions' answer, whatever is locked.
    pub(crate) fn rights_key(&self) -> String {
        self.assignments()
            .iter()
            .map(|field| {
                format!(
                    "{}{}",
                    u8::from(self.cx.allows_field("fill", field)),
                    u8::from(self.cx.allows_field("sign", field))
                )
            })
            .collect()
    }

    /// Who the form's fields are for, each once (`{ groupId, assignment }`):
    /// their groups, anyone and nobody, memoized on the view, as the
    /// TypeScript's `memo(() => [fields.view()], ...)` is.
    fn assignments(&self) -> Rc<Vec<Value>> {
        let index = self.view();
        if let Some((seen, assignments)) = &*self.rights_groups.borrow()
            && Rc::ptr_eq(seen, &index)
        {
            return assignments.clone();
        }
        let mut seen: indexmap::IndexMap<String, Value> = indexmap::IndexMap::new();
        for field in index.fields() {
            let assignment = field.get("assignment").cloned().unwrap_or(Value::Null);
            let group = field.get("groupId").cloned().unwrap_or(Value::Null);
            seen.insert(
                crate::value::json_stringify(&assignment),
                serde_json::json!({ "groupId": group, "assignment": assignment }),
            );
        }
        let assignments = Rc::new(seen.into_values().collect::<Vec<_>>());
        *self.rights_groups.borrow_mut() = Some((index, assignments.clone()));
        assignments
    }

    /// `rights.assertMayFill(field, operation)`.
    pub(crate) fn assert_may_fill(&self, field: &Value, operation: &str) -> Result<(), Error> {
        self.cx.assert_allowed_field("fill", field, operation)
    }
}
