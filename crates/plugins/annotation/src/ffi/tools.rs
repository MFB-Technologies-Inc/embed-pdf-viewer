use epdf_ffi::{KernelBound, KernelPost, RegistrationHandle, ViewerError};
use serde_json::Value;
use std::sync::Arc;

use super::{invalid, object_of, open};
use crate::AnnotationCapability;

/// The authoring tools and their per-tool defaults.
#[derive(uniffi::Object)]
pub struct AnnotationToolsHandle {
    pub(crate) cap: KernelBound<AnnotationCapability>,
    pub(crate) post: KernelPost,
}

/// One authoring tool (`ResolvedTool`). Activate it through the interaction
/// handle's `activate_tool(id)`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AnnotationTool {
    /// The tool's identifier, as `activateTool` takes it.
    pub id: String,
    /// The kind of annotation it creates, such as `ink`.
    pub subtype: String,
    /// The defaults key the tool reads and writes. Usually its `id`.
    pub preset: String,
    /// The pointer cursor while the tool is active, as a CSS cursor name.
    pub cursor: String,
    /// The interaction tags the tool turns on.
    pub enables: Vec<String>,
    /// `true` when what the tool creates is turned against the page's display rotation, so it reads
    /// level as the author saw it.
    pub upright: bool,
    /// The tool as the plugin resolves it, every member.
    pub tool_json: String,
}

fn tool_out(tool: &Value) -> AnnotationTool {
    let s = |k: &str| tool.get(k).and_then(Value::as_str).unwrap_or_default().to_string();
    // `enables` is a set; its JSON is a list.
    let enables = tool
        .get("enables")
        .and_then(|e| e.as_array().or_else(|| e.get("$set").and_then(Value::as_array)))
        .map(|list| list.iter().filter_map(Value::as_str).map(str::to_string).collect())
        .unwrap_or_default();
    AnnotationTool {
        id: s("id"),
        subtype: s("subtype"),
        preset: s("preset"),
        cursor: s("cursor"),
        enables,
        upright: tool.get("upright").and_then(Value::as_bool).unwrap_or(false),
        tool_json: tool.to_string(),
    }
}

/// One editable property of a tool or a selection, as a panel shows it
/// (`AnnotationProperty`): its key, control, label and, by control, a range
/// or options. The rest of the description is in `property_json`.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AnnotationProperty {
    /// The property's key in the field bag.
    pub key: String,
    /// The control a panel shows: `color`, `number`, `choice`, `flag`, `text` or `link`.
    pub control: String,
    /// The label, in English.
    pub label: String,
    /// The translation key for the label. Absent when it has none.
    pub label_key: Option<String>,
    /// The whole property description as JSON, with its range or options.
    pub property_json: String,
}

pub(crate) fn properties_out(list: &Value) -> Vec<AnnotationProperty> {
    list.as_array()
        .map(|list| {
            list.iter()
                .map(|p| {
                    let s = |k: &str| p.get(k).and_then(Value::as_str).map(str::to_string);
                    AnnotationProperty {
                        key: s("key").unwrap_or_default(),
                        control: s("control").unwrap_or_default(),
                        label: s("label").unwrap_or_default(),
                        label_key: s("labelKey"),
                        property_json: p.to_string(),
                    }
                })
                .collect()
        })
        .unwrap_or_default()
}

#[uniffi::export]
impl AnnotationToolsHandle {
    /// `tools.list()`.
    pub async fn tools(&self) -> Result<Vec<AnnotationTool>, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.tools_list().iter().map(tool_out).collect())).await
    }

    /// `tools.get(id)`.
    pub async fn tool(&self, id: String) -> Result<Option<AnnotationTool>, ViewerError> {
        self.cap
            .call(move |c| {
                let tool = open(c)?.tools_get(&id);
                Ok((!tool.is_null()).then(|| tool_out(&tool)))
            })
            .await
    }

    /// `tools.register(definition)`: add a tool, or change the one whose `id` is taken. The
    /// definition is the tool's JSON, as an entry of the annotation settings' `tools` list. The
    /// returned handle's `unregister()` takes the registration back: a tool it added goes
    /// away, a tool it changed goes back to what it was.
    pub async fn register(
        &self,
        definition_json: String,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.cap
            .call(move |c| {
                let definition: Value = serde_json::from_str(&definition_json)
                    .map_err(|e| invalid(format!("a tool definition is not JSON: {e}")))?;
                let off = open(c)?.tools_register(definition)?;
                Ok(RegistrationHandle::new(post, move || off.call()))
            })
            .await
    }

    /// The tool's resolved `ink` member as JSON: `groupStrokesMs` (how long a finished stroke
    /// waits for the next one to join it) and `straighten` (the highlighter's straightening
    /// options, or `null` when it is off). `None` when the tool has no `ink` member or doesn't
    /// exist. `tools()` and `tool(id)` leave this member out; change it with `register`.
    pub async fn ink_settings(&self, tool_id: String) -> Result<Option<String>, ViewerError> {
        self.cap
            .call(move |c| {
                Ok(open(c)?
                    .tool(&tool_id)
                    .and_then(|t| t.ink.clone())
                    .map(|ink| Value::Object(ink).to_string()))
            })
            .await
    }

    /// `tools.getDefaults(id)`: the engine's field bag a new annotation from
    /// this tool starts with.
    pub async fn defaults(&self, tool_id: String) -> Result<String, ViewerError> {
        self.cap.call(move |c| Ok(open(c)?.tools_get_defaults(&tool_id).to_string())).await
    }

    /// `tools.updateDefaults(id, changes)`.
    pub async fn update_defaults(
        &self,
        tool_id: String,
        changes_json: String,
    ) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                let changes = object_of(&changes_json)?;
                open(c)?.tools_update_defaults(&tool_id, &changes)
            })
            .await
    }

    /// `tools.getProperties(id)`: what the tool's style panel shows.
    pub async fn properties(
        &self,
        tool_id: String,
    ) -> Result<super::AnnotationSelectionProps, ViewerError> {
        self.cap
            .call(move |c| {
                let read = open(c)?.tools_get_properties(&tool_id);
                Ok(super::AnnotationSelectionProps {
                    properties: properties_out(read.get("properties").unwrap_or(&Value::Null)),
                    values_json: read.get("values").cloned().unwrap_or(Value::Null).to_string(),
                    mixed: Vec::new(),
                })
            })
            .await
    }
}
