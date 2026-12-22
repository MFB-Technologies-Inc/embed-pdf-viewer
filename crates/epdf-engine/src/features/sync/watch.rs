//! What a session's annotation writes tell whoever watches them, as they
//! run (`packages/engine/services/src/features/annotations/internal/identity/annotationWriteWatch.ts`).
//!
//! Upstream's watcher is the sync tracker's callbacks. Here the watch is a
//! recorder the session holds beside its tracker: the write path tells it
//! what only the write knows, or only before it lands, and the tracker
//! reads it when the write's records are worked out. The one question a
//! write asks before it puts an annotation back
//! ([`AnnotationWriteWatch::shown_as_another`]) goes to the tracker itself,
//! as do the two captures server order makes before an edit or a delete
//! ([`AnnotationWriteWatch::changing`],
//! [`AnnotationWriteWatch::removing_originals`]).

use std::cell::RefCell;
use std::collections::HashSet;
use std::rc::{Rc, Weak};

use serde_json::{Map, Value};

use super::tracker::SyncTracker;
use crate::error::EngineError;
use crate::identity::{AnnotationRef, PageObjectNumber};

/// An annotation a delete removed, as it was when it was last in the
/// document: its data in page space, and the ids of the bytes beside it
/// (`SyncGone`).
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct SyncGone {
    pub annotation: Map<String, Value>,
    pub resources: Map<String, Value>,
}

#[derive(Debug, Default)]
pub(crate) struct WatchState {
    /// Removed annotations are kept only while the tracker collects records:
    /// not while exchange is paused.
    pub collect_removed: bool,
    /// By new popup, the note whose open flag it changed.
    pub changed_notes: Vec<(AnnotationRef, AnnotationRef)>,
    /// The names the engine minted during the write that runs.
    pub minted: HashSet<(u32, String)>,
    /// What deletes removed since the tracker last looked, by ref key.
    pub gone: Vec<(String, SyncGone)>,
    /// The bytes beside them, by resource id.
    pub bytes: Vec<(String, Vec<u8>)>,
}

/// The watch a session's writes report to (`AnnotationWriteWatcher`).
#[derive(Debug, Clone, Default)]
pub struct AnnotationWriteWatch {
    pub(crate) state: Rc<RefCell<WatchState>>,
    pub(crate) tracker: Weak<RefCell<SyncTracker>>,
}

impl AnnotationWriteWatch {
    /// Creating `popup` changed `note`'s shared open flag (`popupChangedNote`).
    pub(crate) fn popup_changed_note(&self, popup: AnnotationRef, note: AnnotationRef) {
        self.state.borrow_mut().changed_notes.push((popup, note));
    }

    /// The engine minted `nm` for an annotation it is making on `page`
    /// (`minted`).
    pub(crate) fn minted(&self, page: PageObjectNumber, nm: &str) {
        self.state.borrow_mut().minted.insert((page.get(), nm.to_owned()));
    }

    /// A delete is about to remove `members`, each as it reads now, in the
    /// file's coordinates; their handles still open, so the bytes beside
    /// them can be read (`removing`).
    pub(crate) fn removing(
        &self,
        owned: &crate::access::OwnedDocument,
        members: &[Value],
    ) -> Result<(), EngineError> {
        if !self.state.borrow().collect_removed {
            return Ok(());
        }
        let mut collector = crate::features::annotation::transfer::ResourceCollector::unlimited();
        let mut gone = Vec::new();
        let mut boxes = super::session_view::BoxCache::default();
        for member in members {
            let subtype = member.get("subtype").and_then(Value::as_str).unwrap_or_default();
            if subtype == "widget" || subtype == "unsupported" {
                continue;
            }
            let Some(reference) = crate::features::transfer::export_selection::ref_of(member)
            else {
                continue;
            };
            let resources = match collector.of(owned, member)? {
                Value::Object(found) => found,
                _ => Map::new(),
            };
            let annotation =
                crate::page_space::annotations::page_annotation_of(member.clone(), &mut |page| {
                    boxes.of(owned, page)
                })?;
            let Value::Object(annotation) = annotation else { continue };
            gone.push((reference.key(), SyncGone { annotation, resources }));
        }
        let mut state = self.state.borrow_mut();
        state.gone.extend(gone);
        state.bytes.extend(collector.into_bytes());
        Ok(())
    }

    /// An edit is about to replace the annotation `reference` names, which a
    /// server refusal could need back (`changing`): server order keeps the
    /// file's own dictionary at its first edit. Only for a write outside
    /// the tracker's own job; the tracker's writes call it directly.
    pub(crate) fn changing(
        &self,
        session: &crate::session::document::DocumentSession,
        reference: &AnnotationRef,
        cancel: &crate::cancel::CancelToken,
    ) -> Result<(), EngineError> {
        let Some(tracker) = self.tracker.upgrade() else { return Ok(()) };
        let tracker = tracker.borrow();
        tracker.before_change(session, reference, cancel, None)
    }

    /// A delete is about to remove `members`, in the file's coordinates:
    /// server order keeps each as it is, for a refusal to put back
    /// (`removing`'s originals). Only for a write outside the tracker's own
    /// job, as [`Self::changing`].
    pub(crate) fn removing_originals(
        &self,
        session: &crate::session::document::DocumentSession,
        members: &[Value],
        cancel: &crate::cancel::CancelToken,
    ) -> Result<(), EngineError> {
        let Some(tracker) = self.tracker.upgrade() else { return Ok(()) };
        let tracker = tracker.borrow();
        tracker.note_removing(session, members, cancel)
    }

    /// Whether the annotation `reference` named is in the document again as
    /// another object: sync made it again while it was gone, so putting
    /// `reference` back would show it twice (`shownAsAnother`).
    pub(crate) fn shown_as_another(
        &self,
        session: &crate::session::document::DocumentSession,
        reference: &AnnotationRef,
    ) -> Result<bool, EngineError> {
        let Some(tracker) = self.tracker.upgrade() else { return Ok(false) };
        let tracker = tracker.borrow();
        tracker.shown_as_another(session, reference)
    }
}
