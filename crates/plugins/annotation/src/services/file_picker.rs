//! `services/file-picker.ts`: where every click-then-pick tool gets its file:
//! a stamp with a `'prompt'` source, and the file attachment tool. The
//! document's own provider ([`FilePickerProvider`]) goes first; without one
//! the viewer asks the user ([`PLATFORM`]: the app's `pick_file`, else the
//! host's way).

use std::cell::Cell;
use std::rc::Rc;

use epdf_annotation_core::object::Json;
use epdf_annotation_core::types::Point;
use epdf_kernel::bytes::{Bytes, release_host};
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::geometry::{PageRef, Point as PagePoint};
use epdf_kernel::platform::{PickFileKind, PickFileOptions, PickFileTool, PickedFile};
use epdf_kernel::rt::Promise;
use epdf_kernel::{Error, PLATFORM, Unsubscribe};
use epdf_plugin_interaction::INTERACTION;
use serde_json::{Map, Value, json};

use crate::controller::Core;
use crate::engine::to_page_ref;
use crate::host_contract::FilePickerProvider;
use crate::tools::definitions::ResolvedTool;

/// One install of a document's own provider. `None` turns the tools off.
pub(crate) type InstalledPicker = Rc<Option<FilePickerProvider>>;

/// A picked file (`AttachmentFileSource`) on its way to the page. A host may
/// keep the bytes itself (`{"$host": n}`), and gets them back when this goes:
/// the file was read, or nobody wanted it any more.
struct Picked(Value);

impl Picked {
    /// The file with its bytes read. They are the plugin's own from here on:
    /// an undo and a redo of the placement read them long after the host's
    /// went back.
    fn read(&self) -> Result<Value, Error> {
        let mut file = self.0.clone();
        let kept = |data: &&Value| data.get("$host").is_some() || data.get("$hostBytes").is_some();
        if let Some(data) = self.0.get("data").filter(kept) {
            let bytes = Bytes::from_json(data).ok_or_else(|| {
                plugin_error(
                    code::OPERATION_FAILED,
                    "annotation",
                    "the host no longer holds the picked file's bytes",
                    None,
                    None,
                )
            })?;
            file["data"] = bytes.to_json();
        }
        Ok(file)
    }
}

impl Drop for Picked {
    fn drop(&mut self) {
        if let Some(data) = self.0.get("data").filter(|data| data.get("$host").is_some()) {
            release_host(data);
        }
    }
}

/// The viewer's file as an `AttachmentFileSource`: a `File` names itself and
/// its type.
fn source_of(file: PickedFile) -> Value {
    let mut source = json!({ "data": file.bytes, "name": file.name });
    if !file.content_type.is_empty() {
        source["mimeType"] = file.content_type.into();
    }
    source
}

impl Core {
    /// `setFilePickerProvider(provider)`: this document's own way to get a
    /// file, in place of the viewer's; `None` turns the tools off. Returns
    /// the function that removes it, and only it: the same provider set twice
    /// is two installs.
    pub fn set_file_picker_provider(&self, provider: Option<FilePickerProvider>) -> Unsubscribe {
        let own: InstalledPicker = Rc::new(provider);
        let me = self.weak();
        let installed = Rc::downgrade(&own);
        *self.file_picker.borrow_mut() = Some(own);
        Unsubscribe::new(move || {
            let Some(core) = me.upgrade() else { return };
            let mut slot = core.file_picker.borrow_mut();
            if slot.as_ref().is_some_and(|slot| std::ptr::eq(Rc::as_ptr(slot), installed.as_ptr()))
            {
                slot.take();
            }
        })
    }

    /// Remove the document's own provider, whoever set it: the viewer's way
    /// is back. For a host whose setter has no remover to give.
    pub fn clear_file_picker_provider(&self) {
        self.file_picker.borrow_mut().take();
    }

    /// `ask(tool, page, point)`: the file, from the document's own provider,
    /// else from the viewer. `None` where nobody asks the user for one: the
    /// provider is `None`, or the app and its host have no way to.
    fn ask_for_file(
        &self,
        tool: &ResolvedTool,
        page: f64,
        point: Point,
    ) -> Option<Promise<Option<Value>>> {
        let accept = tool
            .source
            .as_ref()
            .filter(|s| s.get("kind").and_then(Value::as_str) == Some("prompt"))
            .and_then(|s| s.get("accept"));
        let installed = self.file_picker.borrow().clone();
        if let Some(installed) = installed {
            let provider = (*installed).clone()?;
            let mut request = Map::new();
            request.insert("toolId".into(), json!(tool.id));
            request.insert("subtype".into(), json!(tool.subtype));
            let accept = accept.cloned().unwrap_or_else(epdf_kernel::undefined);
            request.insert("accept".into(), accept);
            request.insert("page".into(), to_page_ref(page));
            request.insert("point".into(), point.json());
            return Some(provider(Value::Object(request)));
        }
        let options = PickFileOptions {
            kind: if tool.subtype == "stamp" {
                PickFileKind::STAMP
            } else {
                PickFileKind::ATTACHMENT
            },
            accept: accept.and_then(Value::as_str).map(str::to_owned),
            tool: PageRef::from_json(&to_page_ref(page)).map(|page| PickFileTool {
                id: tool.id.clone(),
                page,
                point: PagePoint { x: point.x, y: point.y },
            }),
        };
        let platform = match self.cx.get(&PLATFORM) {
            Ok(platform) => platform,
            Err(error) => return Some(Promise::rejected(error)),
        };
        Some(platform.ask_for_file(options)?.map(|file| Ok(file.map(source_of))))
    }

    /// `promptAt(tool, page, point, place)`: ask for a click-then-pick tool's
    /// file, inside the click. The file goes to the spot that was clicked,
    /// also when the user went to another document meanwhile. It's dropped
    /// when the user picks none, closes the document, or switches to another
    /// tool, even if they switch back: the click was the tool's. While nobody
    /// asks for files, decline the click (let a lower-priority handler act)
    /// rather than swallow it.
    pub(crate) fn prompt_at(
        &self,
        tool: &ResolvedTool,
        page: f64,
        point: Point,
        place: Rc<dyn Fn(Value)>,
    ) -> bool {
        let Ok(interaction) = self.cx.get(&INTERACTION) else { return false };
        // Watched before the ask, whose answer may take the user to a tool.
        let tool_left = Rc::new(Cell::new(false));
        let (left, tool_id) = (tool_left.clone(), tool.id.clone());
        let watching = interaction.on_tool_changed(move |event| {
            if event.tool_id != tool_id {
                left.set(true);
            }
            Ok(())
        });
        let Some(asking) = self.ask_for_file(tool, page, point) else {
            watching.call();
            return false;
        };
        let me = self.weak();
        epdf_kernel::rt::spawn(async move {
            let answer = asking.await;
            watching.call();
            let picked = match answer {
                Ok(Some(picked)) if !picked.is_null() => Picked(picked),
                Ok(_) => return,
                Err(error) => {
                    failed(&error);
                    return;
                }
            };
            let open = || me.upgrade().is_some_and(|core| core.cx.is_open());
            if tool_left.get() || !open() {
                return;
            }
            match picked.read() {
                Ok(file) => place(file),
                Err(error) => failed(&error),
            }
        });
        true
    }
}

/// Said also when the document closed meanwhile, as in the TypeScript.
fn failed(error: &Error) {
    crate::console::error("[annotation] picking a file failed:", error.to_canonical());
}
