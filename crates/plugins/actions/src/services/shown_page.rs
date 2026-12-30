//! `services/shown-page.ts`: the page that shows, as the Stage last reported
//! it: what the document's scripts read as `this.pageNum`.

use std::cell::Cell;

use epdf_kernel::geometry::PageRef;
use serde_json::Value;

use crate::ActionsCapability;
use crate::host_contract::PageStateReport;
use crate::services::get;

#[derive(Default)]
pub(crate) struct ShownPage(Cell<Option<PageRef>>);

impl ShownPage {
    pub(crate) fn note(&self, report: &PageStateReport) {
        if report.placed {
            self.0.set(report.current_page);
        }
    }
}

impl ActionsCapability {
    /// The page, or `None` when no Stage shows one of this document's.
    pub(crate) fn shown_page(&self) -> Option<u32> {
        let shown = self.0.shown_page.0.get()?.page_object_number;
        self.layout_of(shown).map(|_| shown)
    }

    /// Its place in the document, from zero, or `None` when no Stage shows
    /// one.
    pub(crate) fn shown_page_index(&self) -> Option<f64> {
        let layout = self.layout_of(self.0.shown_page.0.get()?.page_object_number)?;
        get(&layout, "index").and_then(Value::as_f64)
    }
}
