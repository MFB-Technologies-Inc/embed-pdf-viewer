//! `ResourceStatus`, which every plugin that hydrates a resource from the
//! engine reports (metadata, form, signature). Each plugin crate keeps its
//! own serde enum and converts into this one, so the foreign side sees one
//! type rather than one per plugin.

/// Load state of a resource a plugin reads from the engine. `Forbidden` is
/// a permission refusal, not an empty value.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum ResourceStatus {
    /// Nothing has asked for the resource yet.
    Idle,
    /// The resource is being read from the document.
    Loading,
    /// The resource is loaded.
    Ready,
    /// The session lacks the permission to read it.
    Forbidden,
    /// Reading it failed. The plugin's error tells you why.
    Error,
}
