//! What a new checkbox or radio widget of a field is born with
//! (`core/src/forms/widgets.ts`, #1190: `addedToggleStates`,
//! `addedWidgetChecked`).

use super::snapshot::{FormFieldDto, FormFieldKind, ToggleFieldWidget};

/// A field's checkbox or radio widgets, and whether a list in it (`/Opt`)
/// names their values; no widgets for any other kind.
fn toggles_of(field: &FormFieldDto) -> (&[ToggleFieldWidget], bool) {
    match &field.kind {
        FormFieldKind::Checkbox { widgets, has_values_list, .. }
        | FormFieldKind::Radio { widgets, has_values_list, .. } => (widgets, *has_values_list),
        _ => (&[], false),
    }
}

/// The on-state names of new checkbox or radio widgets of `field`, one for
/// each of their export values `values`, in order (`addedToggleStates`). A
/// widget keeps the name `given` holds for it (a repeated widget keeps its
/// source's); else it takes the name the field's widgets of its value have,
/// so that widgets of one value go on together; else a name of its own. Most
/// fields name each widget's on-state by its value. A field whose values a
/// list in it names (`hasValuesList`, as Acrobat writes values that repeat
/// or aren't plain names) keys its widgets by number instead (`0`, `1`): a
/// new value there takes the lowest number no widget has.
pub fn added_toggle_states(
    field: &FormFieldDto,
    values: &[String],
    given: &[Option<String>],
) -> Vec<String> {
    let (widgets, listed) = toggles_of(field);
    let mut state_of_value: Vec<(String, String)> = Vec::new();
    for widget in widgets {
        if !widget.on_state.is_empty()
            && !state_of_value.iter().any(|(value, _)| *value == widget.export_value)
        {
            state_of_value.push((widget.export_value.clone(), widget.on_state.clone()));
        }
    }
    let mut taken: Vec<String> = widgets.iter().map(|widget| widget.on_state.clone()).collect();
    values
        .iter()
        .enumerate()
        .map(|(at, value)| {
            let known =
                state_of_value.iter().find(|(known, _)| known == value).map(|(_, s)| s.clone());
            let state = given.get(at).cloned().flatten().or(known).unwrap_or_else(|| {
                if listed {
                    let mut number = 0u64;
                    while taken.contains(&number.to_string()) {
                        number += 1;
                    }
                    number.to_string()
                } else {
                    value.clone()
                }
            });
            taken.push(state.clone());
            if !state_of_value.iter().any(|(known, _)| known == value) {
                state_of_value.push((value.clone(), state.clone()));
            }
            state
        })
        .collect()
}

/// Whether a widget added to `field` with the export value `export_value`
/// shows checked: the field shows one value in every place
/// (`addedWidgetChecked`). A checkbox's widgets of one value are on
/// together, and so are a radio group's that moves in unison
/// (`radiosInUnison`, or `unison` for a write that turns it on); any other
/// new widget starts off.
pub fn added_widget_checked(field: &FormFieldDto, export_value: &str, unison: bool) -> bool {
    match &field.kind {
        FormFieldKind::Checkbox { widgets, .. } => {
            widgets.iter().any(|widget| widget.checked && widget.export_value == export_value)
        }
        FormFieldKind::Radio { widgets, radios_in_unison, .. } if *radios_in_unison || unison => {
            widgets.iter().any(|widget| widget.checked && widget.export_value == export_value)
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    //! `core/test/forms/addedToggleStates.test.ts`.

    use super::*;

    /// A radio group whose buttons have these values and on-state names, its
    /// values in a list or not.
    fn group(has_values_list: bool, buttons: &[(&str, &str)]) -> FormFieldDto {
        let widgets: Vec<serde_json::Value> = buttons
            .iter()
            .enumerate()
            .map(|(at, (value, state))| {
                serde_json::json!({ "ref": { "kind": "objectNumber",
                    "page": { "kind": "objectNumber", "objectNumber": 3 },
                    "objectNumber": 10 + at }, "objectNumber": 10 + at,
                    "page": { "kind": "objectNumber", "objectNumber": 3 },
                    "exportValue": value, "onState": state, "checked": false })
            })
            .collect();
        serde_json::from_value(serde_json::json!({
            "ref": { "kind": "objectNumber", "objectNumber": 5 }, "name": "group",
            "kind": "radio", "valueEntry": { "kind": "none" },
            "defaultValueEntry": { "kind": "none" }, "value": "Off", "radiosInUnison": false,
            "noToggleToOff": false, "hasValuesList": has_values_list, "widgets": widgets,
            "origin": "acroform", "readOnly": false, "required": false, "noExport": false,
            "alternateName": null, "mappingName": null, "groupId": null,
            "assignment": { "kind": "unassigned" }, "lockedBy": null, "purpose": null,
            "placeholder": null, "createdBy": null, "createdAt": null, "filledBy": null,
            "filledByName": null, "filledAt": null, "importedBy": null
        }))
        .expect("a radio group")
    }

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| (*value).to_owned()).collect()
    }

    #[test]
    fn names_a_new_widget_by_its_value_where_the_field_names_its_widgets_so() {
        let named = group(false, &[("yes", "yes"), ("no", "no")]);
        assert_eq!(
            added_toggle_states(&named, &strings(&["no", "maybe", "maybe"]), &[]),
            strings(&["no", "maybe", "maybe"])
        );
    }

    #[test]
    fn keys_a_widget_by_number_where_a_list_in_the_field_names_the_values() {
        let listed = group(true, &[("pick-a", "0"), ("pick-b", "1"), ("pick-a", "0")]);
        // A value the group has takes its on-state; a new one the lowest free number, once.
        assert_eq!(
            added_toggle_states(&listed, &strings(&["pick-b", "pick-c", "pick-d", "pick-c"]), &[]),
            strings(&["1", "2", "3", "2"])
        );
        // A number taken by a name other than its place is skipped.
        assert_eq!(
            added_toggle_states(
                &group(true, &[("a", "0"), ("b", "2")]),
                &strings(&["c", "d"]),
                &[]
            ),
            strings(&["1", "3"])
        );
    }

    #[test]
    fn goes_by_the_fact_also_when_the_list_repeats_the_on_state_names() {
        // `/Opt [(0) (1)]` over on-states 0 and 1: the values read the same as the names.
        let buttons = [("0", "0"), ("1", "1")];
        assert_eq!(
            added_toggle_states(&group(true, &buttons), &strings(&["pick-c"]), &[]),
            strings(&["2"])
        );
        assert_eq!(
            added_toggle_states(&group(false, &buttons), &strings(&["pick-c"]), &[]),
            strings(&["pick-c"])
        );
    }

    #[test]
    fn keeps_the_name_given_for_a_widget_as_a_repeat_keeps_its_source() {
        let listed = group(true, &[("same", "0"), ("same", "1")]);
        assert_eq!(
            added_toggle_states(&listed, &strings(&["same", "same"]), &[Some("1".into()), None]),
            strings(&["1", "0"])
        );
        // A value first seen with a given name takes that name for the next.
        assert_eq!(
            added_toggle_states(&listed, &strings(&["new", "new"]), &[Some("7".into()), None]),
            strings(&["7", "7"])
        );
    }

    #[test]
    fn a_radio_widget_starts_checked_only_where_the_group_moves_in_unison() {
        let mut field = group(false, &[("a", "a"), ("b", "b")]);
        if let FormFieldKind::Radio { widgets, .. } = &mut field.kind {
            widgets[0].checked = true;
        }
        assert!(!added_widget_checked(&field, "a", false));
        assert!(added_widget_checked(&field, "a", true));
        assert!(!added_widget_checked(&field, "b", true));
    }
}
