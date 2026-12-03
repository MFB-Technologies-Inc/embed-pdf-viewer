use std::sync::Arc;

use epdf_ffi::{
    AnnotationRef, CancelToken, KernelBound, PageRef, PdfLinkTarget, Point, Rect, ViewerError,
};
use serde_json::Value;

use super::handle::duplicate_answer;
use super::tools::{AnnotationProperty, properties_out};
use super::{
    AnnotationBatchResult, AnnotationDuplicateResult, batch_out, object_of, offset_json, open,
    page_json, refs_json, refs_out,
};
use crate::AnnotationCapability;
use crate::write::selection::SelectionPatch;

/// The selected annotations: what to select, and what to do to all of them.
#[derive(uniffi::Object)]
pub struct AnnotationSelectionHandle {
    pub(crate) cap: KernelBound<AnnotationCapability>,
}

/// What a property panel shows for the selection
/// (`selection.getProperties()`): the properties it can edit, their shared
/// values as the engine's field bag, and which keys differ across it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct AnnotationSelectionProps {
    /// The properties the panel can edit.
    pub properties: Vec<AnnotationProperty>,
    /// The values the selection shares, as a JSON object keyed by property.
    pub values_json: String,
    /// The property keys whose values differ across the selection.
    pub mixed: Vec<String>,
}

/// A text style to toggle.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum AnnotationTextFormat {
    /// Bold.
    Bold,
    /// Italic.
    Italic,
    /// Underline.
    Underline,
}

impl AnnotationTextFormat {
    fn as_str(self) -> &'static str {
        match self {
            AnnotationTextFormat::Bold => "bold",
            AnnotationTextFormat::Italic => "italic",
            AnnotationTextFormat::Underline => "underline",
        }
    }
}

#[uniffi::export]
impl AnnotationSelectionHandle {
    /// `selection.set(refs)`, or `selection.add(refs)` with `add`.
    pub async fn select(
        &self,
        refs: Vec<AnnotationRef>,
        add: Option<bool>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                let refs = refs_json(&refs)?;
                let c = open(c)?;
                if add == Some(true) {
                    c.selection_add(&refs);
                } else {
                    c.selection_set(&refs);
                }
                Ok(())
            })
            .await
    }

    /// Select everything that can be selected, on `page`, or without one, in the whole document.
    pub async fn select_all(&self, page: Option<PageRef>) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                open(c)?.selection_select_all(page.map(page_json).as_ref());
                Ok(())
            })
            .await
    }

    /// Select everything `rect` touches on `page`, with the rest of each one's group, as dragging
    /// on empty space does. `rect` is in page space. Fails with `not-found` for a page that isn't
    /// in the document.
    pub async fn select_in_rect(&self, page: PageRef, rect: Rect) -> Result<(), ViewerError> {
        self.cap
            .call(move |c| {
                let rect = epdf_geometry::Rect {
                    x: rect.x,
                    y: rect.y,
                    width: rect.width,
                    height: rect.height,
                };
                open(c)?.selection_select_in_rect(&page_json(page), rect)
            })
            .await
    }

    /// Clear the selection.
    pub async fn clear(&self) -> Result<(), ViewerError> {
        self.cap
            .call(|c| {
                open(c)?.selection_clear();
                Ok(())
            })
            .await
    }

    /// The selected annotations' refs.
    pub async fn refs(&self) -> Result<Vec<AnnotationRef>, ViewerError> {
        self.cap
            .call(|c| {
                let selected = open(c)?.list_selected();
                let refs: Value = selected.iter().filter_map(|a| a.get("ref").cloned()).collect();
                refs_out(&refs)
            })
            .await
    }

    /// What a style panel shows for the selection.
    pub async fn props(&self) -> Result<AnnotationSelectionProps, ViewerError> {
        self.cap
            .call(|c| {
                let read = open(c)?.selection_properties();
                Ok(AnnotationSelectionProps {
                    properties: properties_out(read.get("properties").unwrap_or(&Value::Null)),
                    values_json: read.get("values").cloned().unwrap_or(Value::Null).to_string(),
                    mixed: read
                        .get("mixed")
                        .and_then(Value::as_array)
                        .map(|m| m.iter().filter_map(Value::as_str).map(str::to_string).collect())
                        .unwrap_or_default(),
                })
            })
            .await
    }

    /// `selection.update(patch)`: the engine's field bag, per member the
    /// fields its kind has.
    pub async fn update(
        &self,
        patch_json: String,
        cancel: Arc<CancelToken>,
    ) -> Result<AnnotationBatchResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let patch = SelectionPatch::Fields(object_of(&patch_json)?);
                    Ok(open(c)?.selection_update(patch, None))
                },
                |b: Value| batch_out(&b).map_err(ViewerError::from),
            )
            .await?
    }

    /// Delete every selected annotation.
    pub async fn delete(
        &self,
        cancel: Arc<CancelToken>,
    ) -> Result<AnnotationBatchResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |c| Ok(open(c)?.selection_delete(None)),
                |b: Value| batch_out(&b).map_err(ViewerError::from),
            )
            .await?
    }

    /// Set or clear the selection's link targets in one core edit, respecting each kind's authority.
    /// Cancellation ends the wait while an admitted edit still reconciles through the kernel.
    pub async fn update_link(
        &self,
        target: Option<PdfLinkTarget>,
        cancel: Arc<CancelToken>,
    ) -> Result<AnnotationBatchResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    epdf_ffi::signalled_cancellable("annotation", |signal| {
                        Ok(open(c)?.selection_update_link(
                            target.as_ref().map(PdfLinkTarget::to_json).unwrap_or(Value::Null),
                            Some(signal),
                        ))
                    })
                },
                |b: Value| batch_out(&b).map_err(ViewerError::from),
            )
            .await?
    }

    /// `selection.rotateBy(degrees)`.
    pub async fn rotate_by(
        &self,
        degrees: f64,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.selection_rotate_by(degrees, None)),
                |()| (),
            )
            .await
    }

    /// Turn the selection upright again, kept on its page.
    pub async fn reset_rotation(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |c| Ok(open(c)?.selection_reset_rotation(None)),
                |()| (),
            )
            .await
    }

    /// `text.toggleFormat(format)`.
    pub async fn toggle_text_format(
        &self,
        format: AnnotationTextFormat,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| Ok(open(c)?.toggle_format(format.as_str(), None)),
                |()| (),
            )
            .await
    }

    /// Make the selected annotations one group.
    pub async fn group(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(cancel, |c| Ok(open(c)?.selection_group(None)), |()| ())
            .await
    }

    /// Split the selected groups up again.
    pub async fn ungroup(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(cancel, |c| Ok(open(c)?.selection_ungroup(None)), |()| ())
            .await
    }

    /// Whether the selection can be grouped: two or more annotations on one page, each one
    /// changeable.
    pub async fn can_group(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.selection_can_group())).await
    }

    /// Whether the selection holds a group that can be split.
    pub async fn can_ungroup(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.selection_can_ungroup())).await
    }

    /// `selection.duplicate({ offset })`: copy the selection beside it, `offset`
    /// away or 10 points right and down (left or up where that keeps it on the
    /// page), and select the copies, as one step to undo. Nothing selected
    /// resolves with no copies.
    pub async fn duplicate(
        &self,
        offset: Option<Point>,
        cancel: Arc<CancelToken>,
    ) -> Result<AnnotationDuplicateResult, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |c| {
                    let offset = offset.map(offset_json).transpose()?;
                    duplicate_answer(open(c)?.clone(), move |c, signal| {
                        c.selection_duplicate(offset, Some(signal))
                    })
                },
                |result| result,
            )
            .await
    }

    /// `selection.canDuplicate()`: something is selected, the session may
    /// create annotations, and nothing selected is locked.
    pub async fn can_duplicate(&self) -> Result<bool, ViewerError> {
        self.cap.call(|c| Ok(open(c)?.selection_can_duplicate())).await
    }
}
