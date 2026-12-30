//! The standard commands (#1091, #1089): the seven lists their owners ship,
//! joined in the order upstream's framework `standardCommands` joins them
//! (CU-C5-D2: the join lives here, above the owners). The host's part of
//! the lists, the clipboard and a file for the user, is a
//! [`StandardCommandsPlatform`] the app sets on the viewer
//! (`ViewerHost::set_commands_platform`), read when a command runs.

use std::rc::Rc;
use std::sync::{Arc, Mutex};

use epdf_ffi::{ForeignSettle, HostError, HostFailure, KernelPost};
use epdf_kernel::bytes::Bytes;
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::platform::{
    HostPlatform, PickFileRequest, PickedFile, PlatformFunction, SaveFile, SaveOutcome, SavedFile,
    Unwaited,
};
use epdf_kernel::rt::Promise;
use epdf_kernel::{Error, PLATFORM, undefined};
use epdf_plugin_actions::{DEFAULT_ALLOWED_URI_SCHEMES, sanitize_external_uri};
use epdf_plugin_commands::{CommandCtx, CommandItem, create_document_commands_with};
use epdf_plugin_render::PageImage;
use epdf_plugin_render::commands::{RenderCommandsPlatform, SaveSnapshot, create_render_commands};
use epdf_plugin_selection::SelectionCapability;
use epdf_plugin_selection::commands::{SelectionCommandsPlatform, create_selection_commands};
use serde_json::Value;

use crate::host_table::HostTable;
use crate::platform::user_cancelled;

/// One owner's list.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum StandardCommandList {
    /// Zoom, the page moves and view rotation.
    Stage,
    /// `tool:pointer`, `tool:pan`, `tool:zoom`, and `tool:<id>` for every
    /// other tool.
    Interaction,
    /// `selection:copy`.
    Selection,
    /// `annotation:delete`.
    Annotation,
    /// `history:undo` and `history:redo`.
    History,
    /// The snapshot tool, and copy, save and clear for the snapshot.
    Render,
    /// `document:download` and `document:print`.
    Document,
}

impl StandardCommandList {
    /// Upstream's join order.
    pub const ALL: [StandardCommandList; 7] = [
        StandardCommandList::Stage,
        StandardCommandList::Interaction,
        StandardCommandList::Selection,
        StandardCommandList::Annotation,
        StandardCommandList::History,
        StandardCommandList::Render,
        StandardCommandList::Document,
    ];
}

/// What the standard commands need from the app: the clipboard and a file
/// for the user. Called on the kernel thread: return at once, and don't wait
/// there for a call to the viewer, which never ends. `copy_text` and
/// `copy_image` answer through `completion`, from any thread. An error a
/// member throws is what its command fails with.
#[uniffi::export(with_foreign)]
pub trait StandardCommandsPlatform: Send + Sync {
    /// `document:download` and `snapshot:save`: give the user `bytes` as a
    /// file. Returning counts as saved. An error you throw fails the save,
    /// and the document keeps its unsaved changes. A save that takes long, or
    /// that the user may cancel, needs a `ViewerPlatform`.
    fn save_file(
        &self,
        bytes: Vec<u8>,
        file_name: String,
        content_type: String,
    ) -> Result<(), HostError>;
    /// `selection:copy`: put the selected text on the clipboard.
    fn copy_text(
        &self,
        text: String,
        completion: Arc<StandardCommandCompletion>,
    ) -> Result<(), HostError>;
    /// `snapshot:copy`: put the snapshot, a PNG, on the clipboard.
    fn copy_image(
        &self,
        png: Vec<u8>,
        completion: Arc<StandardCommandCompletion>,
    ) -> Result<(), HostError>;
}

/// The answer to one copy. The first call wins; dropping it unanswered
/// fails the command with `operation-failed`.
#[derive(uniffi::Object)]
pub struct StandardCommandCompletion {
    settle: ForeignSettle<Value>,
}

#[uniffi::export]
impl StandardCommandCompletion {
    /// Reports that the copy succeeded.
    pub fn finish(&self) {
        self.settle.settle(|| Ok(undefined()));
    }

    /// Fails the command with `detail` as its message.
    pub fn fail(&self, detail: String) {
        self.settle.settle(move || Err(Error::new(detail)));
    }

    /// Fail with the thrown error's name and code.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "commands");
    }
}

/// The commands platform a host has set.
#[derive(Clone)]
pub struct SetCommandsPlatform {
    pub platform: Arc<dyn StandardCommandsPlatform>,
    /// Whether its `save_file` gets files. One that is there for the clipboard alone gets none.
    pub saves_files: bool,
}

pub type StandardCommandsSlot = Arc<Mutex<Option<SetCommandsPlatform>>>;

/// The owners' platform traits, and the kernel's, over the host's slot.
#[derive(Clone)]
pub(crate) struct NativePlatform {
    slot: StandardCommandsSlot,
    post: KernelPost,
}

impl NativePlatform {
    pub(crate) fn new(slot: StandardCommandsSlot, post: KernelPost) -> Self {
        NativePlatform { slot, post }
    }

    fn platform(&self) -> Result<Arc<dyn StandardCommandsPlatform>, Error> {
        self.slot.lock().unwrap().clone().map(|set| set.platform).ok_or_else(|| {
            plugin_error(
                code::INVALID_INPUT,
                "commands",
                "no commands platform: set one on the viewer first",
                None,
                None,
            )
        })
    }

    /// The commands platform now, when it is one that saves files.
    fn saver(&self) -> Option<Arc<dyn StandardCommandsPlatform>> {
        let set = self.slot.lock().unwrap().clone()?;
        set.saves_files.then_some(set.platform)
    }

    /// The commands platform's way to save, for `document:download`. The platform is asked for
    /// again once the file is made, as the viewer's own way is. When it is gone by then, the file
    /// is the viewer's to save.
    fn commands_save_file(&self, context: &CommandCtx) -> Result<Option<SaveFile>, Error> {
        if self.saver().is_none() {
            return Ok(None);
        }
        let (this, viewer) = (self.clone(), context.get(&PLATFORM)?);
        Ok(Some(Rc::new(move |file: SavedFile, context| match HostPlatform::save_file(&this) {
            Some(save_file) => save_file(file, context),
            None => {
                let saving = viewer.save_file(file, context.kind.clone());
                Promise::spawn(async move {
                    match saving.await? {
                        SaveOutcome::Saved => Ok(()),
                        SaveOutcome::Cancelled => Err(user_cancelled()),
                    }
                })
            }
        })))
    }

    /// A copy through the platform, answered by its completion.
    fn copy(
        &self,
        send: impl FnOnce(
            &dyn StandardCommandsPlatform,
            Arc<StandardCommandCompletion>,
        ) -> Result<(), HostError>,
    ) -> Promise<Value> {
        let platform = match self.platform() {
            Ok(platform) => platform,
            Err(error) => return Promise::rejected(error),
        };
        let (promise, resolver) = Promise::pending();
        let completion = Arc::new(StandardCommandCompletion {
            settle: ForeignSettle::new(
                resolver,
                self.post.clone(),
                "a StandardCommandsPlatform completion",
            ),
        });
        if let Err(error) = send(&*platform, completion.clone()) {
            completion.settle.settle(|| Err(error.into()));
        }
        promise
    }
}

/// The bytes as the kernel hands them: the download's `$hostBytes`, taken
/// out of the table, or `$bytes`. None when the table doesn't hold them.
pub(crate) fn file_bytes(bytes: &Value) -> Option<Vec<u8>> {
    match bytes.get("$hostBytes").and_then(Value::as_u64) {
        Some(id) => HostTable::take(id),
        None => Bytes::from_json(bytes).map(|b| b.0),
    }
}

/// The refusal of a save whose bytes the host no longer has.
pub(crate) fn lost_bytes() -> Error {
    plugin_error(
        code::OPERATION_FAILED,
        "platform",
        "the host no longer holds the file's bytes",
        None,
        None,
    )
}

const NOBODY_SAVES: &str = "nobody saves files: set a viewer platform with saveFile, or a commands platform, on the viewer";
const NOBODY_PICKS: &str = "nobody picks files: set a viewer platform with pickFile on the viewer";

/// What this host does itself, without a [`ViewerPlatform`](crate::ViewerPlatform) of the app's:
/// it saves files through the commands platform, and says which addresses may open. It opens and
/// shows nothing and picks no file.
impl HostPlatform for NativePlatform {
    fn address_of(&self, uri: &str) -> Option<String> {
        sanitize_external_uri(uri, &DEFAULT_ALLOWED_URI_SCHEMES)
    }
    fn open_uri(&self, _: &str) -> Option<Unwaited> {
        None
    }
    /// The commands platform now, or none while the app set none, and the save is refused. Its
    /// `save_file` returns at once, and a file it returned from counts as saved.
    fn save_file(&self) -> Option<SaveFile> {
        let platform = self.saver()?;
        Some(Rc::new(move |SavedFile { name, content_type, bytes }, _| {
            let Some(bytes) = file_bytes(&bytes) else {
                return Promise::rejected(lost_bytes());
            };
            match platform.save_file(bytes, name, content_type) {
                Ok(()) => Promise::resolved(()),
                Err(error) => Promise::rejected(error.into()),
            }
        }))
    }
    fn pick_file(&self, _: PickFileRequest) -> Option<Promise<Option<PickedFile>>> {
        None
    }
    fn alert(&self, _: &str, _: Option<&str>) -> Option<Unwaited> {
        None
    }
    fn nobody_does(&self, function: PlatformFunction) -> Option<String> {
        match function {
            PlatformFunction::SaveFile => Some(NOBODY_SAVES.into()),
            PlatformFunction::PickFile => Some(NOBODY_PICKS.into()),
            PlatformFunction::OpenUri | PlatformFunction::Alert => None,
        }
    }
}

impl SelectionCommandsPlatform for NativePlatform {
    fn copy_selection(&self, selection: &SelectionCapability) -> Promise<Value> {
        let read = selection.read_text(Default::default());
        let this = self.clone();
        Promise::spawn(async move {
            let text = read.await?;
            this.copy(|platform, completion| platform.copy_text(text, completion)).await
        })
    }
}

impl RenderCommandsPlatform for NativePlatform {
    fn copy_image(&self, image: Promise<PageImage>) -> Promise<Value> {
        let this = self.clone();
        Promise::spawn(async move {
            let png = encode_png(&image.await?)?;
            this.copy(|platform, completion| platform.copy_image(png, completion)).await
        })
    }

    fn image_bytes(&self, image: PageImage) -> Promise<Value> {
        match encode_png(&image) {
            Ok(png) => Promise::resolved(Bytes(png).to_json()),
            Err(error) => Promise::rejected(error),
        }
    }

    fn save_file(&self) -> Option<SaveSnapshot> {
        let platform = self.saver()?;
        Some(Rc::new(move |bytes, name, content_type| {
            let bytes = file_bytes(&bytes).ok_or_else(lost_bytes)?;
            platform.save_file(bytes, name, content_type).map_err(Error::from)
        }))
    }
}

/// A rendered picture's pixels, out of the `HostTable`, as a PNG.
pub fn encode_png(image: &PageImage) -> Result<Vec<u8>, Error> {
    let json = image.json();
    let whole = |key: &str| {
        json.get(key).and_then(Value::as_u64).and_then(|n| u32::try_from(n).ok()).ok_or_else(|| {
            Error::new(format!("[epdf-viewer-host] a picture's {key} is not a u32: {json}"))
        })
    };
    if json.get("color").and_then(Value::as_str) != Some("rgba8")
        || json.get("premultipliedAlpha").and_then(Value::as_bool) != Some(false)
    {
        return Err(Error::new(format!(
            "[epdf-viewer-host] a picture this host cannot encode: {json}"
        )));
    }
    let (width, height, stride) = (whole("width")?, whole("height")?, whole("stride")?);
    let pixels =
        json.get("$host").and_then(Value::as_u64).and_then(HostTable::get).ok_or_else(|| {
            Error::new(format!("[epdf-viewer-host] the host holds no pixels for {json}"))
        })?;
    let row = width as usize * 4;
    let mut packed = Vec::with_capacity(row * height as usize);
    for y in 0..height as usize {
        let start = y * stride as usize;
        let line = pixels.get(start..start + row).ok_or_else(|| {
            Error::new(format!("[epdf-viewer-host] row {y} is past the end of the picture"))
        })?;
        packed.extend_from_slice(line);
    }
    let mut png = Vec::new();
    {
        let mut encoder = png::Encoder::new(&mut png, width, height);
        encoder.set_color(png::ColorType::Rgba);
        encoder.set_depth(png::BitDepth::Eight);
        let mut writer = encoder.write_header().map_err(|e| Error::new(e.to_string()))?;
        writer.write_image_data(&packed).map_err(|e| Error::new(e.to_string()))?;
    }
    Ok(png)
}

/// The lists named, joined in upstream's order whatever order they are
/// named in. On the kernel thread.
pub fn standard_commands(
    lists: &[StandardCommandList],
    slot: StandardCommandsSlot,
    post: KernelPost,
) -> Vec<CommandItem> {
    let platform = Rc::new(NativePlatform::new(slot, post));
    let mut out: Vec<CommandItem> = Vec::new();
    for list in StandardCommandList::ALL.into_iter().filter(|l| lists.contains(l)) {
        match list {
            StandardCommandList::Stage => out.extend(
                epdf_plugin_stage::commands::create_stage_commands().into_iter().map(Into::into),
            ),
            StandardCommandList::Interaction => {
                out.extend(epdf_plugin_interaction::commands::create_interaction_commands())
            }
            StandardCommandList::Selection => {
                out.extend(create_selection_commands(platform.clone()).into_iter().map(Into::into))
            }
            // The annotation plugin's list as it was at 3.2: its Escape for an
            // armed stamp came later (`standard.ts`).
            StandardCommandList::Annotation => out.extend(
                epdf_plugin_annotation::commands::create_annotation_commands()
                    .into_iter()
                    .filter(|command| command.id == "annotation:delete")
                    .map(Into::into),
            ),
            StandardCommandList::History => out.extend(
                epdf_plugin_history::commands::create_history_commands()
                    .into_iter()
                    .map(Into::into),
            ),
            StandardCommandList::Render => {
                out.extend(create_render_commands(platform.clone()).into_iter().map(Into::into))
            }
            StandardCommandList::Document => {
                let platform = platform.clone();
                let own = move |context: &CommandCtx| platform.commands_save_file(context);
                out.extend(create_document_commands_with(own).into_iter().map(Into::into))
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use epdf_ffi::KernelThread;
    use epdf_kernel::platform::{SaveFileContext, SaveFileKind};
    use epdf_kernel::rt;
    use serde_json::json;

    use super::*;

    #[derive(Default)]
    struct App(Mutex<Vec<Vec<u8>>>);
    impl StandardCommandsPlatform for App {
        fn save_file(&self, bytes: Vec<u8>, _: String, _: String) -> Result<(), HostError> {
            self.0.lock().unwrap().push(bytes);
            Ok(())
        }
        fn copy_text(&self, _: String, _: Arc<StandardCommandCompletion>) -> Result<(), HostError> {
            Ok(())
        }
        fn copy_image(
            &self,
            _: Vec<u8>,
            _: Arc<StandardCommandCompletion>,
        ) -> Result<(), HostError> {
            Ok(())
        }
    }

    /// A file whose bytes the host no longer holds is a save that failed, not one that worked.
    #[test]
    fn a_file_without_its_bytes_is_not_saved() {
        rt::reset();
        let thread = KernelThread::spawn(|_| Ok(())).unwrap();
        let app = Arc::new(App::default());
        let set = SetCommandsPlatform { platform: app.clone(), saves_files: true };
        let slot: StandardCommandsSlot = Arc::new(Mutex::new(Some(set)));
        let save_file = HostPlatform::save_file(&NativePlatform::new(slot, thread.post()))
            .expect("a platform is set");
        let context =
            SaveFileContext { document_id: Some("a".into()), kind: SaveFileKind::DOCUMENT };
        let save = |id| {
            let file = SavedFile {
                name: "a.pdf".into(),
                content_type: "application/pdf".into(),
                bytes: json!({ "$hostBytes": id }),
            };
            let saving = save_file(file, &context);
            rt::run_until_stalled();
            saving.peek().expect("it settles")
        };

        let held = HostTable::put(vec![1, 2]);
        assert_eq!(save(held), Ok(()));
        let error = save(held).unwrap_err();
        assert_eq!(error.code(), Some(code::OPERATION_FAILED));
        assert_eq!(*app.0.lock().unwrap(), [vec![1, 2]]);
    }
}
