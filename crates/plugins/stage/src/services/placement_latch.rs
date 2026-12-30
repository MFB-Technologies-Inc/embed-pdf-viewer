//! `services/placement-latch.ts`: what is known about the first view.
//! `started` flips when initial placement starts, while `state.placed` is the
//! render-commit latch that flips only after it finishes. Camera behaviour
//! keys on this one.
//!
//! It also knows whose page shows: a PDF names the page it opens on, and that
//! page counts only while neither the app nor the user chose one.

use std::cell::{Cell, RefCell};

use epdf_plugin_actions::{StartedBy, StartedView};

use crate::contract::ScrollBehaviorKind;
use crate::controller::StageCapability;

/// A navigation asked for before placement.
pub(crate) struct PendingNavigation {
    pub(crate) run: Box<dyn FnOnce(&StageCapability)>,
    pub(crate) by_document: bool,
}

#[derive(Default)]
pub(crate) struct PlacementLatch {
    pub(crate) started: Cell<bool>,
    /// The last navigation asked for before placement; placement applies it
    /// last.
    pub(crate) pending: RefCell<Option<PendingNavigation>>,
    /// Whether the app or the user chose where the view is: a view that was
    /// restored, a page someone went to, a scroll.
    pub(crate) chosen: Cell<bool>,
    /// Whether the navigation under way is the document's own, as it opens.
    by_document: Cell<bool>,
}

/// The navigation under way is the document's until this goes, however it
/// ends.
struct ByDocument<'a>(&'a Cell<bool>);

impl Drop for ByDocument<'_> {
    fn drop(&mut self) {
        self.0.set(false);
    }
}

impl StageCapability {
    /// `whenPlaced(latch, options, run)`: run a navigation verb now, or,
    /// before the first placement, when it happens: the last call waits and
    /// lands instantly after the initial view. Someone chose the page, unless
    /// the document goes there itself.
    pub(crate) fn when_placed<O: 'static>(
        &self,
        options: Option<O>,
        instant: impl FnOnce(Option<O>) -> O + 'static,
        run: impl FnOnce(&StageCapability, Option<O>) + 'static,
    ) {
        let latch = &self.inner.placement;
        let by_document = latch.by_document.get();
        if !by_document {
            latch.chosen.set(true);
        }
        if latch.started.get() {
            run(self, options);
            return;
        }
        let run = Box::new(move |stage: &StageCapability| run(stage, Some(instant(options))));
        *latch.pending.borrow_mut() = Some(PendingNavigation { run, by_document });
    }

    /// `mayMoveView(startedBy)`: whether what set an action or a script going
    /// may still move the view. A document that opens may until the app or
    /// the user chose a place, and one that runs while someone may be reading
    /// never.
    pub fn may_move_view(&self, started_by: &StartedBy) -> bool {
        match started_by.view {
            Some(StartedView::Opening) => !self.inner.placement.chosen.get(),
            Some(StartedView::Stays) => false,
            None => true,
        }
    }

    /// `navigateFor(latch, startedBy, navigate)`: run a navigation an action
    /// or a script asks for. False, and nothing happens, when what started it
    /// may not move the view. A document that opens says where its view
    /// starts, so its navigation gets a `behavior` and lands at once.
    pub fn navigate_for(
        &self,
        started_by: &StartedBy,
        navigate: impl FnOnce(&StageCapability, Option<ScrollBehaviorKind>),
    ) -> bool {
        if !self.may_move_view(started_by) {
            return false;
        }
        if started_by.view != Some(StartedView::Opening) {
            navigate(self, None);
            return true;
        }
        let by_document = &self.inner.placement.by_document;
        by_document.set(true);
        let _until_done = ByDocument(by_document);
        navigate(self, Some(ScrollBehaviorKind::Instant));
        true
    }
}
