//! `core/main/src/commands.ts` (`@embedpdf/core/commands`): the commands of
//! the documents capability, download and print. Both go through the kernel,
//! which has the app's `save_file` and `printer`, and the host's. The i18n
//! plugin has their labels.
//!
//! The TypeScript ships them from `@embedpdf/core`; the kernel crate has no
//! command types, so they live here (CU-C5-D1).

use std::rc::Rc;

use epdf_kernel::platform::SaveFile;
use epdf_kernel::print::PrintOptions;
use epdf_kernel::rt::Promise;
use epdf_kernel::save::SaveOptions;
use epdf_kernel::{DOCUMENTS, undefined};
use serde_json::Value;

use crate::contract::{CommandDef, Shortcut};

/// `DocumentCommandsPlatform`: what the document's commands do in a way of
/// their own.
pub trait DocumentCommandsPlatform {
    /// Give the user the bytes, as the kernel hands them, as a file of the
    /// given content type, in place of the viewer's `save_file`.
    fn save_file(&self, bytes: Value, file_name: String, content_type: String);
}

/// `createDocumentCommands(platform)`: `document:download` and
/// `document:print`. Without a `platform` the document is saved as the viewer
/// saves any file.
pub fn create_document_commands(
    platform: Option<Rc<dyn DocumentCommandsPlatform>>,
) -> Vec<CommandDef> {
    // The list's own way to save, for each save it does; none is the viewer's.
    let save_file = platform.map(|platform| -> SaveFile {
        Rc::new(move |file, _| {
            platform.save_file(file.bytes, file.name, file.content_type);
            Promise::resolved(())
        })
    });
    vec![
        CommandDef {
            id: "document:download".into(),
            label_key: Some("commands.document.download".into()),
            label: Some("Download".into()),
            icon: Some("download".into()),
            shortcut: Some(Shortcut::One("Mod+S".into())),
            categories: Some(vec!["document".into()]),
            allowed: Some(Rc::new(|context| {
                Ok(context.try_get(&DOCUMENTS).is_none_or(|documents| documents.can_download(None)))
            })),
            not_allowed_key: Some("commands.notAllowed.doc-download".into()),
            // An `async` run: what it throws rejects the promise it returns.
            run: Some(Rc::new(move |context| {
                let (context, save_file) = (context.clone(), save_file.clone());
                Ok(Some(Promise::spawn(async move {
                    let documents = context.get(&DOCUMENTS)?;
                    let signal = context.signal().cloned();
                    let options = SaveOptions { signal, save_file, ..SaveOptions::default() };
                    documents.save(context.document_id(), options).await?;
                    Ok(undefined())
                })))
            })),
            enabled: Some(Rc::new(|context| {
                Ok(context
                    .try_get(&DOCUMENTS)
                    .is_some_and(|documents| documents.can_download(None)))
            })),
            ..CommandDef::default()
        },
        CommandDef {
            id: "document:print".into(),
            label_key: Some("commands.document.print".into()),
            label: Some("Print".into()),
            icon: Some("print".into()),
            shortcut: Some(Shortcut::One("Mod+P".into())),
            categories: Some(vec!["document".into()]),
            allowed: Some(Rc::new(|context| {
                Ok(context.try_get(&DOCUMENTS).is_none_or(|documents| documents.can_print(None)))
            })),
            not_allowed_key: Some("commands.notAllowed.doc-print".into()),
            // The kernel prints the document's pages, and runs the document's own
            // print actions around the dialog when the actions plugin is there.
            run: Some(Rc::new(|context| {
                let context = context.clone();
                Ok(Some(Promise::spawn(async move {
                    let documents = context.get(&DOCUMENTS)?;
                    let options = PrintOptions {
                        signal: context.signal().cloned(),
                        ..PrintOptions::default()
                    };
                    documents.print(context.document_id(), options).await?;
                    Ok(undefined())
                })))
            })),
            enabled: Some(Rc::new(|context| {
                Ok(context.try_get(&DOCUMENTS).is_some_and(|documents| documents.can_print(None)))
            })),
            ..CommandDef::default()
        },
    ]
}
