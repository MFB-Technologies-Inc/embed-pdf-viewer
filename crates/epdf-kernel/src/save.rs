//! Saving a document (`documents.save()`): what a caller gives one, what runs after one that
//! worked, and what the kernel keeps of one while the app has the file. The save itself is the
//! kernel's (`save_document` in `kernel.rs`).

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use serde_json::Value;

use crate::bytes::release_host;
use crate::cancellable::race;
use crate::error::Error;
use crate::platform::SaveFile;
use crate::rt::{self, Promise};
use crate::signal::AbortSignal;
use crate::store::Report;

/// `SaveOptions`: how one save goes.
#[derive(Clone, Default)]
pub struct SaveOptions {
    /// `mode`: how the engine writes the file (`"incremental"` or `"rewrite"`), or its default.
    pub mode: Option<Value>,
    /// Stops the save until the file is handed over, and changes nothing after that.
    pub signal: Option<AbortSignal>,
    /// Who saves the file this once, in place of the viewer's `save_file`: for a dialog the user
    /// answered before the file was made, or a place only this save knows.
    pub save_file: Option<SaveFile>,
}

/// `SaveFollowUp`: something of the document's own that runs once a save of it worked. It is done
/// with `None`, and otherwise once its promise settles.
pub type SaveFollowUp = Rc<dyn Fn() -> Result<Option<Promise<()>>, Error>>;

/// `runSaveFollowUps`: run what follows a save, one after another, as the download wraps end: the
/// first one last. The file is stored, so one that fails is only reported, and the others still
/// run. None runs once the document closed (`lifetime`).
pub(crate) async fn run_save_follow_ups(
    follow_ups: Vec<SaveFollowUp>,
    lifetime: AbortSignal,
    report: Report,
) {
    for follow_up in follow_ups.into_iter().rev() {
        if lifetime.aborted() {
            return;
        }
        let ran = match follow_up() {
            Ok(running) => {
                let running = running.unwrap_or_else(|| Promise::resolved(()));
                race("documents", None, running, Some(lifetime.clone())).await
            }
            Err(error) => Err(error),
        };
        if let Err(error) = ran
            && !lifetime.aborted()
        {
            report(&error);
        }
    }
}

/// `HandOver`: a save whose file is with who saves it.
pub(crate) struct HandOver {
    /// The newest change in a file read for it: the one handed over, or one read since. None is a
    /// file nobody read from the engine.
    pub(crate) changes_read: Cell<Option<u64>>,
    /// Whether it ended, with the file saved.
    pub(crate) worked: Cell<bool>,
}

/// `pdfNameOf`: a saved document's file name, the document's name ending in `.pdf`.
pub(crate) fn pdf_name_of(name: Option<&str>) -> String {
    match name {
        None | Some("") => "document.pdf".into(),
        Some(name) if has_pdf_extension(name) => name.into(),
        Some(name) => format!("{name}.pdf"),
    }
}

/// `/\.pdf$/i`.
fn has_pdf_extension(name: &str) -> bool {
    name.len()
        .checked_sub(4)
        .is_some_and(|at| name.is_char_boundary(at) && name[at..].eq_ignore_ascii_case(".pdf"))
}

/// The files the engine makes for one download or save. JavaScript forgets a file nobody takes.
/// Here a host may hold its bytes until somebody gives them back.
#[derive(Clone, Default)]
pub(crate) struct MadeFiles(Rc<RefCell<Made>>);

#[derive(Default)]
struct Made {
    files: Vec<Promise<Value>>,
    unwanted: bool,
}

impl MadeFiles {
    /// Remember a file the engine makes.
    pub(crate) fn making(&self, file: Promise<Value>) -> Promise<Value> {
        let mut made = self.0.borrow_mut();
        if made.unwanted {
            give_back(file.clone());
        } else {
            made.files.push(file.clone());
        }
        file
    }

    /// Nobody gets a file any more: give back what is made, and what still arrives.
    pub(crate) fn give_back(&self) {
        let files = {
            let mut made = self.0.borrow_mut();
            made.unwanted = true;
            std::mem::take(&mut made.files)
        };
        files.into_iter().for_each(give_back);
    }
}

fn give_back(file: Promise<Value>) {
    rt::spawn(async move {
        if let Ok(bytes) = file.reaction().await {
            release_host(&bytes);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::pdf_name_of;

    #[test]
    fn a_saved_file_is_named_after_the_document_and_ends_in_pdf() {
        assert_eq!(pdf_name_of(Some("contract.pdf")), "contract.pdf");
        assert_eq!(pdf_name_of(Some("contract.PDF")), "contract.PDF");
        assert_eq!(pdf_name_of(Some("contract")), "contract.pdf");
        assert_eq!(pdf_name_of(Some("")), "document.pdf");
        assert_eq!(pdf_name_of(None), "document.pdf");
    }
}
