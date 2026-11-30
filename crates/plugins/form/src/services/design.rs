//! `services/design.ts`: what the form layer does now, by the active tool
//! (`FormLayerMode`), and whether the form's widgets are lent to the
//! annotation plugin (`write/lending.rs`). Design mode is the form's own
//! tools, the ones that carry `form-design` (`form-edit` and every field
//! tool, and an app's tool that carries it): while one is active, the session
//! may design and the annotation plugin is there, the annotation layer draws
//! and edits the widgets, and the form layer leaves them out. A tool that
//! fills forms (`form-fill`: the pointer and pan tools) makes the layer's
//! controls take input. Under any other tool (a stamp, a pen, zoom) the
//! controls show as they do while filling but take no input and no pointer,
//! so the tool works over them.

use crate::tools::definitions::FORM_DESIGN_TAG;

impl crate::controller::Core {
    /// `design.lending()`, `isDesigning()`: the widgets are lent to the
    /// annotation plugin: design mode.
    pub fn lending(&self) -> bool {
        let Some(interaction) = self.interaction() else { return false };
        self.annotation().is_some()
            && self.allows("doc.forms.modify")
            && interaction.active_tool_enables(FORM_DESIGN_TAG)
    }

    /// `isDesigning()`.
    pub fn is_designing(&self) -> bool {
        self.lending()
    }

    /// `design.mode()`, `getLayerMode()`: `'design'`, `'fill'` or `'show'`.
    pub fn get_layer_mode(&self) -> &'static str {
        if self.lending() {
            return "design";
        }
        match self.interaction() {
            Some(interaction) if !interaction.active_tool_enables("form-fill") => "show",
            _ => "fill",
        }
    }
}
