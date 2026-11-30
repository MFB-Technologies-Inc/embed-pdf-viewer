//! `commands.ts`: the annotation plugin's commands (`d6325f5ba`,
//! `2e65f29e8`, `75da9497e`): delete the selected annotations, and put an
//! armed stamp away. The tools have their commands from the interaction
//! plugin (`tool:<id>`). The i18n plugin has their labels.

use std::rc::Rc;

use epdf_plugin_commands::{CommandDef, Shortcut};

use crate::ANNOTATION;

/// `createAnnotationCommands()`: `annotation:delete` and
/// `annotation:disarm-stamp`.
pub fn create_annotation_commands() -> Vec<CommandDef> {
    vec![
        CommandDef {
            id: "annotation:delete".into(),
            label_key: Some("commands.annotation.delete".into()),
            label: Some("Delete".into()),
            icon: Some("delete".into()),
            shortcut: Some(Shortcut::Many(vec!["Delete".into(), "Backspace".into()])),
            categories: Some(vec!["annotation".into()]),
            run: Some(Rc::new(|context| {
                let annotation = context.get(&ANNOTATION)?;
                Ok(Some(annotation.selection_delete(context.signal().cloned())))
            })),
            enabled: Some(Rc::new(|context| {
                let Some(annotation) = context.try_get(&ANNOTATION) else { return Ok(false) };
                let selected = annotation.list_selected();
                // `is_editable`: the annotation plugin's `editable` setting lets people change it by hand.
                Ok(!selected.is_empty()
                    && selected.iter().all(|entry| {
                        let reference = &entry["ref"];
                        annotation.can_delete(reference) && annotation.is_editable(reference)
                    }))
            })),
            ..CommandDef::default()
        },
        CommandDef {
            // Escape puts an armed stamp away, a person's signature mark among
            // them, and the tool goes back to the one from before the arm, as
            // it does when the mark goes into a field. It takes the key only
            // while a stamp is armed, so Escape stays every other command's.
            // It has no category: a command that is turned off still takes its
            // key, and Escape belongs to whatever else is open.
            id: "annotation:disarm-stamp".into(),
            label_key: Some("commands.annotation.disarmStamp".into()),
            label: Some("Cancel stamp".into()),
            shortcut: Some(Shortcut::One("Escape".into())),
            run: Some(Rc::new(|context| {
                context.get(&ANNOTATION)?.stamps_disarm()?;
                Ok(None)
            })),
            enabled: Some(Rc::new(|context| {
                Ok(context
                    .try_get(&ANNOTATION)
                    .is_some_and(|annotation| annotation.stamps_is_armed()))
            })),
            ..CommandDef::default()
        },
    ]
}
