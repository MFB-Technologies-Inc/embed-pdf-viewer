//! Typed outline records and the kernel-thread capability boundary.
use crate::OutlineCapability;
use epdf_ffi::document::DocumentEventOrigin;
use epdf_ffi::{
    CancelToken, KernelBound, KernelPost, PageLinkTarget, ResourceStatus, Subscription, ViewerError,
};
use epdf_kernel::signal::AbortSignal;
use epdf_kernel::{Error, Unsubscribe};
use epdf_plugin_actions::ffi::PdfActionTree;
use epdf_plugin_link::ffi::LinkActivation;
use serde_json::{Value, json};
use std::sync::Arc;

fn invalid(message: impl Into<String>) -> Error {
    Error::named("InvalidState", message.into()).with("code", "invalid-state")
}
fn text(value: &Value, field: &str) -> Result<String, Error> {
    value
        .get(field)
        .and_then(Value::as_str)
        .map(str::to_owned)
        .ok_or_else(|| invalid(format!("outline {field} is not text")))
}
fn flag(value: &Value, field: &str) -> Result<bool, Error> {
    value
        .get(field)
        .and_then(Value::as_bool)
        .ok_or_else(|| invalid(format!("outline {field} is not boolean")))
}
/// An outline item (a bookmark), by its object number in the file. It stays the item's while the
/// document is open, even as items move.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct OutlineItemRef {
    /// The item's object number in the file.
    pub object_number: u32,
}
impl OutlineItemRef {
    pub fn to_json(&self) -> Value {
        json!({"kind":"objectNumber","objectNumber":self.object_number})
    }
    pub fn from_json(value: &Value) -> Result<Self, Error> {
        if value.get("kind").and_then(Value::as_str) != Some("objectNumber") {
            return Err(invalid("outline ref has an unknown kind"));
        }
        let number = value
            .get("objectNumber")
            .and_then(Value::as_f64)
            .filter(|n| n.fract() == 0.0 && *n >= 0.0 && *n <= f64::from(u32::MAX))
            .ok_or_else(|| invalid("outline object number is not a whole UInt32"))?;
        Ok(Self { object_number: number as u32 })
    }
}
/// One item of the document's outline (its bookmarks).
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct OutlineItem {
    /// The item's identity.
    pub item_ref: OutlineItemRef,
    /// The item it sits under. Absent at the top level.
    pub parent: Option<OutlineItemRef>,
    /// The text the item shows.
    pub title: String,
    /// Where the item goes when followed. Absent when it has no target, or only an action.
    pub target: Option<PageLinkTarget>,
    /// The action the item runs when followed, which wins over `target`. Absent when it has none.
    pub action: Option<Arc<PdfActionTree>>,
    /// Whether the file says the item starts expanded.
    pub open: bool,
    /// The item's text color, a CSS hex color. When absent, it uses the default.
    pub color: Option<String>,
    /// Whether the item's text is bold.
    pub bold: bool,
    /// Whether the item's text is italic.
    pub italic: bool,
}
impl OutlineItem {
    pub fn from_json(value: &Value) -> Result<Self, Error> {
        let optional = |field: &str| value.get(field).filter(|value| !value.is_null());
        Ok(Self {
            item_ref: OutlineItemRef::from_json(&value["ref"])?,
            parent: optional("parent").map(OutlineItemRef::from_json).transpose()?,
            title: text(value, "title")?,
            target: optional("target").map(PageLinkTarget::from_json).transpose()?,
            action: optional("action")
                .map(|tree| {
                    PdfActionTree::from_json(tree.to_string())
                        .map_err(|error| invalid(error.to_string()))
                })
                .transpose()?,
            open: flag(value, "open")?,
            color: optional("color")
                .map(|color| {
                    color
                        .as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| invalid("outline color is not text"))
                })
                .transpose()?,
            bold: flag(value, "bold")?,
            italic: flag(value, "italic")?,
        })
    }
}
/// One row of the outline as a tree view draws it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct OutlineRow {
    /// The item the row shows.
    pub item: OutlineItem,
    /// How deep it sits: 0 at the top level.
    pub depth: u32,
    /// Whether the item has items under it.
    pub has_children: bool,
    /// Whether its children show.
    pub expanded: bool,
}
/// The whole outline as read from the document.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct OutlineSnapshot {
    /// Every item, depth first.
    pub items: Vec<OutlineItem>,
    /// `true` when part of the outline couldn't be read (a loop in it, or past the read limits).
    /// The rest is listed.
    pub incomplete: bool,
}
fn items(values: &[Value]) -> Result<Vec<OutlineItem>, Error> {
    values.iter().map(OutlineItem::from_json).collect()
}
fn snapshot(value: &Value) -> Result<OutlineSnapshot, Error> {
    Ok(OutlineSnapshot {
        items: items(
            value
                .get("items")
                .and_then(Value::as_array)
                .ok_or_else(|| invalid("outline snapshot has no items"))?,
        )?,
        incomplete: flag(value, "incomplete")?,
    })
}
/// Where an item goes among its siblings.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum OutlinePosition {
    /// First.
    Start,
    /// Last.
    End,
    /// Right before `item`.
    Before { item: OutlineItemRef },
    /// Right after `item`.
    After { item: OutlineItemRef },
}
impl OutlinePosition {
    pub fn to_json(&self) -> Value {
        match self {
            Self::Start => json!("start"),
            Self::End => json!("end"),
            Self::Before { item } => json!({"before":item.to_json()}),
            Self::After { item } => json!({"after":item.to_json()}),
        }
    }
}
/// A new outline item. Every field left out gets a default.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct OutlineItemInput {
    /// The text it shows. When absent, it uses the selected text, or else "Untitled" in the
    /// viewer's language.
    #[uniffi(default = None)]
    pub title: Option<String>,
    /// The item to put it under. When absent, it puts it at the top level.
    #[uniffi(default = None)]
    pub parent: Option<OutlineItemRef>,
    /// Where it goes among its siblings. When absent, it puts it last.
    #[uniffi(default = None)]
    pub position: Option<OutlinePosition>,
    /// Where it goes when followed. When absent, it uses where the main view is now, unless
    /// `clear_target` is set.
    #[uniffi(default = None)]
    pub target: Option<PageLinkTarget>,
    /// Explicitly choose no target; otherwise an omitted target uses the current view.
    #[uniffi(default = false)]
    pub clear_target: bool,
    /// Its text color, a CSS hex color. When absent, it uses the default.
    #[uniffi(default = None)]
    pub color: Option<String>,
    /// Whether its text is bold. Absent means not bold.
    #[uniffi(default = None)]
    pub bold: Option<bool>,
    /// Whether its text is italic. Absent means not italic.
    #[uniffi(default = None)]
    pub italic: Option<bool>,
}
impl OutlineItemInput {
    pub fn to_json(self) -> Value {
        let mut value = json!({});
        if let Some(title) = self.title {
            value["title"] = title.into();
        }
        if let Some(parent) = self.parent {
            value["parent"] = parent.to_json();
        }
        if let Some(position) = self.position {
            value["position"] = position.to_json();
        }
        if let Some(target) = self.target {
            value["target"] = target.to_json();
        }
        if self.clear_target {
            value["target"] = Value::Null;
        }
        if let Some(color) = self.color {
            value["color"] = color.into();
        }
        if let Some(bold) = self.bold {
            value["bold"] = bold.into();
        }
        if let Some(italic) = self.italic {
            value["italic"] = italic.into();
        }
        value
    }
}
/// A field an outline patch can remove.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum OutlinePatchKey {
    /// The item's target.
    Target,
    /// The item's text color.
    Color,
}
/// Changes to one outline item. An absent field stays as it is.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct OutlineItemPatch {
    /// The new text. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub title: Option<String>,
    /// The new target. When absent, it stays as it is; list `Target` in `clear` to remove it.
    #[uniffi(default = None)]
    pub target: Option<PageLinkTarget>,
    /// The new text color, a CSS hex color. When absent, it stays as it is; list `Color` in `clear`
    /// to remove it.
    #[uniffi(default = None)]
    pub color: Option<String>,
    /// Whether the text is bold. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub bold: Option<bool>,
    /// Whether the text is italic. When absent, it stays as it is.
    #[uniffi(default = None)]
    pub italic: Option<bool>,
    /// Whether the item starts expanded when the file opens. Only holds on an item with children.
    /// When absent, it stays as it is.
    #[uniffi(default = None)]
    pub open: Option<bool>,
    /// The fields to remove.
    #[uniffi(default = [])]
    pub clear: Vec<OutlinePatchKey>,
}
impl OutlineItemPatch {
    pub fn to_json(self) -> Value {
        let mut value = OutlineItemInput {
            title: self.title,
            target: self.target,
            color: self.color,
            bold: self.bold,
            italic: self.italic,
            ..Default::default()
        }
        .to_json();
        if let Some(open) = self.open {
            value["open"] = open.into();
        }
        for field in self.clear {
            value[match field {
                OutlinePatchKey::Target => "target",
                OutlinePatchKey::Color => "color",
            }] = Value::Null;
        }
        value
    }
}
/// How to create an outline item.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct OutlineCreateOptions {
    /// `true` selects the new item and expands the items it sits under, as making it in a panel
    /// does.
    #[uniffi(default = false)]
    pub select: bool,
}
/// Something the outline plugin reports.
#[derive(Clone, Debug, PartialEq, uniffi::Enum)]
pub enum OutlineEvent {
    /// The outline changed, by this session, the document's scripts or another session. `kind` is
    /// `created`, `updated`, `moved`, `deleted` or `restored`; `items` are the items it touched
    /// (for a delete, the item first, then the items under it); `origin` says who made the change.
    Changed { kind: String, items: Vec<OutlineItemRef>, origin: DocumentEventOrigin },
    /// The outline was read from the document, first or again.
    Resynced { outline: OutlineSnapshot },
}
/// Receives the outline plugin's events for one document. Called on the viewer's thread: return
/// quickly.
#[uniffi::export(with_foreign)]
pub trait OutlineEventListener: Send + Sync {
    /// One event happened.
    fn on_event(&self, event: OutlineEvent);
    /// The document closed, so no more events will come. Not called after you cancel the
    /// subscription yourself.
    fn on_end(&self);
}
fn open(cap: &OutlineCapability) -> Result<&OutlineCapability, Error> {
    if cap.lifetime().aborted() {
        return Err(epdf_kernel::error::plugin_error(
            "instance-closed",
            "outline",
            "the document is closed",
            None,
            None,
        ));
    }
    Ok(cap)
}
fn status(value: epdf_kernel::mirror::ResourceStatus) -> ResourceStatus {
    match value {
        epdf_kernel::mirror::ResourceStatus::Idle => ResourceStatus::Idle,
        epdf_kernel::mirror::ResourceStatus::Loading => ResourceStatus::Loading,
        epdf_kernel::mirror::ResourceStatus::Ready => ResourceStatus::Ready,
        epdf_kernel::mirror::ResourceStatus::Forbidden => ResourceStatus::Forbidden,
        epdf_kernel::mirror::ResourceStatus::Error => ResourceStatus::Error,
    }
}
fn refs(values: &[Value]) -> Result<Vec<OutlineItemRef>, Error> {
    values.iter().map(OutlineItemRef::from_json).collect()
}
fn ref_values(values: Vec<OutlineItemRef>) -> Vec<Value> {
    values.iter().map(OutlineItemRef::to_json).collect()
}
fn options() -> (crate::OperationOptions, AbortSignal) {
    let signal = AbortSignal::new();
    (crate::OperationOptions { signal: Some(signal.clone()) }, signal)
}
/// The document's outline (its bookmarks): reading it, which items are expanded and selected,
/// following items, and editing them as undoable changes. Calls fail with `instance-closed` once
/// the document is closed.
#[derive(uniffi::Object)]
pub struct OutlineHandle {
    cap: KernelBound<OutlineCapability>,
    post: KernelPost,
}
impl OutlineHandle {
    pub fn new(cap: OutlineCapability, post: KernelPost) -> Arc<Self> {
        Arc::new(Self { cap: KernelBound::new(cap, post.clone()), post })
    }
}
#[uniffi::export]
impl OutlineHandle {
    /// Every item, depth first, with this session's pending changes shown. Empty until the outline
    /// is read: call `ensure_loaded`.
    pub async fn list(&self) -> Result<Vec<OutlineItem>, ViewerError> {
        self.cap.call(|cap| items(&open(cap)?.list())).await
    }
    /// The item. Absent when the outline doesn't have it.
    pub async fn item(&self, item: OutlineItemRef) -> Result<Option<OutlineItem>, ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.get(&item.to_json()).as_ref().map(OutlineItem::from_json).transpose()
            })
            .await
    }
    /// An item's children in order, or the top-level items without one. Empty for an item the
    /// outline doesn't have.
    pub async fn children(
        &self,
        parent: Option<OutlineItemRef>,
    ) -> Result<Vec<OutlineItem>, ViewerError> {
        self.cap
            .call(move |cap| {
                items(
                    &open(cap)?.get_children(parent.as_ref().map(OutlineItemRef::to_json).as_ref()),
                )
            })
            .await
    }
    /// The rows a tree view shows: every item whose parents are all expanded, depth first.
    pub async fn rows(&self) -> Result<Vec<OutlineRow>, ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?
                    .list_rows()
                    .iter()
                    .map(|row| {
                        Ok(OutlineRow {
                            item: OutlineItem::from_json(&row.item)?,
                            depth: row.depth,
                            has_children: row.has_children,
                            expanded: row.expanded,
                        })
                    })
                    .collect()
            })
            .await
    }
    /// The item for where the main view is reading: the last item, in reading order, that goes to a
    /// place at or above the top of the view. Absent before the first such item, or without a
    /// stage.
    pub async fn current_item(&self) -> Result<Option<OutlineItemRef>, ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?.get_current_item().as_ref().map(OutlineItemRef::from_json).transpose()
            })
            .await
    }
    /// The selected items.
    pub async fn selected_items(&self) -> Result<Vec<OutlineItemRef>, ViewerError> {
        self.cap.call(|cap| refs(&open(cap)?.get_selected())).await
    }
    /// Makes these items the selection. An empty list clears it; items the outline doesn't have are
    /// left out.
    pub async fn select(&self, items: Vec<OutlineItemRef>) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.select(&ref_values(items));
                Ok(())
            })
            .await
    }
    /// Whether the outline is loaded, loading, forbidden or failed.
    pub async fn status(&self) -> Result<ResourceStatus, ViewerError> {
        self.cap.call(|cap| Ok(status(open(cap)?.get_status()))).await
    }
    /// Whether part of the outline couldn't be read. The rest is listed.
    pub async fn is_incomplete(&self) -> Result<bool, ViewerError> {
        self.cap.call(|cap| Ok(open(cap)?.is_incomplete())).await
    }
    /// Whether the item's children show.
    pub async fn is_expanded(&self, item: OutlineItemRef) -> Result<bool, ViewerError> {
        self.cap.call(move |cap| Ok(open(cap)?.is_expanded(&item.to_json()))).await
    }
    /// Whether the session may change the outline (`doc.outline.modify`).
    pub async fn can_edit(&self) -> Result<bool, ViewerError> {
        self.cap.call(|cap| Ok(open(cap)?.can_edit())).await
    }
    /// Where the main view is: the page at its top and the point at its top-left corner, the target
    /// a new item gets. Absent without a stage, or before a page is laid out.
    pub async fn current_view_target(&self) -> Result<Option<PageLinkTarget>, ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?
                    .get_current_view_target()
                    .as_ref()
                    .map(PageLinkTarget::from_json)
                    .transpose()
            })
            .await
    }
    /// Follows an item as a click does. An item with an action runs it through the actions plugin;
    /// otherwise its target goes the way a link's does. Fails with `not-found` for an item the
    /// outline doesn't have.
    pub async fn activate(&self, item: OutlineItemRef) -> Result<LinkActivation, ViewerError> {
        self.cap
            .call(move |cap| Ok(LinkActivation::from(&open(cap)?.activate(&item.to_json())?)))
            .await
    }
    /// Shows the item's children.
    pub async fn expand(&self, item: OutlineItemRef) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.expand(&item.to_json());
                Ok(())
            })
            .await
    }
    /// Hides the item's children.
    pub async fn collapse(&self, item: OutlineItemRef) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.collapse(&item.to_json());
                Ok(())
            })
            .await
    }
    /// Expands a collapsed item, collapses an expanded one.
    pub async fn toggle(&self, item: OutlineItemRef) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.toggle(&item.to_json());
                Ok(())
            })
            .await
    }
    /// Expands every item the item sits under, so its row shows.
    pub async fn reveal(&self, item: OutlineItemRef) -> Result<(), ViewerError> {
        self.cap
            .call(move |cap| {
                open(cap)?.reveal(&item.to_json());
                Ok(())
            })
            .await
    }
    /// Expands every item with children.
    pub async fn expand_all(&self) -> Result<(), ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?.expand_all();
                Ok(())
            })
            .await
    }
    /// Collapses every item.
    pub async fn collapse_all(&self) -> Result<(), ViewerError> {
        self.cap
            .call(|cap| {
                open(cap)?.collapse_all();
                Ok(())
            })
            .await
    }
    /// Reads the outline unless it's loaded or loading. Nothing reads it when a document opens.
    /// Cancelling fails this call; the shared read still lands.
    pub async fn ensure_loaded(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .ensure_loaded(options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |()| (),
            )
            .await
    }
    /// Reads the outline again. Rarely needed: the events keep it current.
    pub async fn refresh(&self, cancel: Arc<CancelToken>) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .refresh(options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |()| (),
            )
            .await
    }
    /// Adds an item, as one undo step, and answers with it. It shows at once. Fails with
    /// `permission-denied`, `invalid-input`, `not-found` for a parent or neighbor that isn't there,
    /// or `operation-cancelled`.
    pub async fn create(
        &self,
        input: OutlineItemInput,
        options: OutlineCreateOptions,
        cancel: Arc<CancelToken>,
    ) -> Result<OutlineItem, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |cap| {
                    let signal = AbortSignal::new();
                    let options = crate::OutlineCreateOptions {
                        select: options.select,
                        signal: Some(signal.clone()),
                    };
                    Ok(open(cap)?
                        .create(input.to_json(), options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |result| OutlineItem::from_json(&result["item"]).map_err(ViewerError::from),
            )
            .await?
    }
    /// Changes the fields the patch names, as one undo step, and answers with the item. It shows at
    /// once. Fails as `create` does, and with `not-found` for an item that isn't there.
    pub async fn update(
        &self,
        item: OutlineItemRef,
        patch: OutlineItemPatch,
        cancel: Arc<CancelToken>,
    ) -> Result<OutlineItem, ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .update(item.to_json(), patch.to_json(), options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |result| OutlineItem::from_json(&result["item"]).map_err(ViewerError::from),
            )
            .await?
    }
    /// Moves items, with the items under them, together and in the order given, to `position` among
    /// `parent`'s children (without one, the top level). It shows at once. Fails with
    /// `permission-denied`, `not-found`, `invalid-input` or `operation-cancelled`.
    pub async fn move_items(
        &self,
        items: Vec<OutlineItemRef>,
        parent: Option<OutlineItemRef>,
        position: OutlinePosition,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .move_items(
                            ref_values(items),
                            parent.as_ref().map(OutlineItemRef::to_json).unwrap_or(Value::Null),
                            position.to_json(),
                            options,
                        )
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |()| (),
            )
            .await
    }
    /// Deletes items, with the items under them, as one undo step. It shows at once. Fails with
    /// `permission-denied`, `not-found` or `operation-cancelled`.
    pub async fn delete_items(
        &self,
        items: Vec<OutlineItemRef>,
        cancel: Arc<CancelToken>,
    ) -> Result<(), ViewerError> {
        self.cap
            .call_promise_cancellable(
                cancel,
                move |cap| {
                    let (options, signal) = options();
                    Ok(open(cap)?
                        .delete(ref_values(items), options)
                        .with_abort(move |reason| signal.abort(Error::abort(reason))))
                },
                |()| (),
            )
            .await
    }
    /// Listens to this document's outline events until you cancel the returned subscription or the
    /// document closes.
    pub fn subscribe(&self, listener: Arc<dyn OutlineEventListener>) -> Arc<Subscription> {
        let (subscription, slot) = Subscription::pending(self.post.clone());
        self.cap.fire(move |cap| {
            let ending = listener.clone();
            slot.fill_until_end(
                cap.lifetime(),
                || {
                    let to = listener.clone();
                    let changed = cap.on_changed(move |event| {
                        to.on_event(OutlineEvent::Changed {
                            kind: event.kind.into(),
                            items: refs(&event.items)?,
                            origin: DocumentEventOrigin::from_json(&event.origin)?,
                        });
                        Ok(())
                    });
                    let resynced = cap.on_resynced(move |event| {
                        listener.on_event(OutlineEvent::Resynced {
                            outline: snapshot(&event.outline)?,
                        });
                        Ok(())
                    });
                    Unsubscribe::new(move || {
                        changed.call();
                        resynced.call();
                    })
                },
                move || ending.on_end(),
            );
        });
        subscription
    }
}
