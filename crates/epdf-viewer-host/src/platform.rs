//! What the viewer asks the app to do outside it: open an address, save a file, ask the user for
//! one, and show a message of a document's. The app gives them as one [`ViewerPlatform`]
//! (`ViewerHost::set_platform`), and the kernel holds them as the app's functions
//! ([`AppFunctions`]), which plugins ask for before the host's own way.
//!
//! No member runs on the kernel thread: one that waits for the user, or calls back into the
//! viewer, holds nothing up. [`Lane`] says which thread each gets.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, mpsc};
use std::thread;

use epdf_ffi::{ForeignSettle, HostError, HostFailure, KernelPost, PageRef, Point, ViewerError};
use epdf_kernel::error::{code, plugin_error};
use epdf_kernel::rt::Promise;
use epdf_kernel::{AppFunctions, Error, platform as kernel};
use serde_json::json;

use crate::commands::{file_bytes, lost_bytes};
use crate::host_table::HostTable;

/// Which members of a [`ViewerPlatform`] the app implements. The viewer does the others its own
/// way, and never calls them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, uniffi::Record)]
pub struct ViewerPlatformSupport {
    /// `openUri` opens addresses.
    #[uniffi(default = false)]
    pub open_uri: bool,
    /// `saveFile` saves files.
    #[uniffi(default = false)]
    pub save_file: bool,
    /// `pickFile` asks the user for files.
    #[uniffi(default = false)]
    pub pick_file: bool,
    /// `alert` shows messages.
    #[uniffi(default = false)]
    pub alert: bool,
}

/// What your app does for the viewer outside it: open an address, save a file, ask the user for
/// one, and show a message. Set it with `ViewerHost::set_platform`.
///
/// Every member runs on a background thread of its own, never on the viewer's thread or your
/// main one, so it may take its time and may call the viewer back. Go to your main thread for
/// anything on screen. An error a member throws is the viewer's to report; it never ends the
/// viewer.
///
/// The viewer keeps your object until you set another one or `None`, or shut the viewer down. An
/// object that holds the viewer keeps both alive until then. A member that runs by then goes on,
/// so it can still work after the viewer closed.
///
/// A handler set for one part goes first: `StandardCommandsPlatform.save_file` for the commands
/// that save, `ActionUiHandler` for a document's actions, and `AnnotationFilePicker` for its
/// document's tools.
#[uniffi::export(with_foreign)]
pub trait ViewerPlatform: Send + Sync {
    /// Which of the members below you implement. Read once, on the caller's thread, by
    /// `set_platform`; set the platform again to change it.
    fn support(&self) -> Result<ViewerPlatformSupport, HostError>;

    /// Opens `address`, a link or an action of a document the user followed. It is absolute, and
    /// its scheme is `http`, `https`, `mailto` or `tel`. Calls come one at a time, in order. An
    /// address that still waits its turn when the platform or the viewer goes away never comes.
    fn open_uri(&self, address: String, document_id: Option<String>) -> Result<(), HostError>;

    /// Saves `file`, and answers through `completion` once it is stored, now or later, from any
    /// thread. `file` is yours, and the viewer keeps no copy. An error you throw fails the save.
    ///
    /// Store it as the document only when `context.kind` is `Document`. The document counts as
    /// saved only after `completion.saved()`. Reading the document while you save is fine.
    ///
    /// Answer on every path. Saves of one document take turns, and until you answer, the next one
    /// waits, `document:download` too. Cancelling the save the app has doesn't end the wait, nor
    /// does closing the document, or setting another platform or `None`. Only an answer does, or
    /// letting go of `completion`, or shutting the viewer down. A save that waits can be cancelled
    /// itself, and closing the document cancels it. So never wait here for another save of the same
    /// document. `ViewerHost::save` still gives the bytes meanwhile, but the document stays
    /// unsaved.
    fn save_file(
        &self,
        file: ViewerFile,
        context: SaveFileContext,
        completion: Arc<SaveFileCompletion>,
    ) -> Result<(), HostError>;

    /// Asks the user for a file, and answers through `completion`, now or later, from any
    /// thread. An error you throw fails the pick, and nothing is placed.
    fn pick_file(
        &self,
        request: PickFileRequest,
        completion: Arc<PickFileCompletion>,
    ) -> Result<(), HostError>;

    /// Shows a message of a document's: what its script says, or why its form refuses a value.
    /// `title` is the document's own, when it gives one. The document doesn't wait. Calls come
    /// one at a time, in order, so a member that returns only once the user closed the message
    /// shows them one after another. One that still waits its turn when the platform or the viewer
    /// goes away never comes.
    fn alert(
        &self,
        message: String,
        title: Option<String>,
        document_id: Option<String>,
    ) -> Result<(), HostError>;
}

/// A file with its name and type.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ViewerFile {
    /// The file's name, such as `Contract.pdf`.
    pub name: String,
    /// Its type, such as `application/pdf`. Empty when nobody knows it.
    pub content_type: String,
    /// Its bytes.
    pub bytes: Vec<u8>,
}

/// What a file is that the viewer saves.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SaveFileKind {
    /// The document, with every change.
    Document,
    /// A picture of a part of a page.
    Snapshot,
    /// A file the document carries.
    Attachment,
    /// Some of the document's pages, as a PDF.
    Pages,
    /// The document as it was when it was signed.
    SignedRevision,
    /// A stamp library, as a PDF.
    StampLibrary,
    /// A saved signature, as a PDF.
    Signature,
    /// A kind this version has no case for.
    Other { name: String },
}

impl From<&kernel::SaveFileKind> for SaveFileKind {
    fn from(kind: &kernel::SaveFileKind) -> Self {
        use kernel::SaveFileKind as K;
        [
            (K::DOCUMENT, SaveFileKind::Document),
            (K::SNAPSHOT, SaveFileKind::Snapshot),
            (K::ATTACHMENT, SaveFileKind::Attachment),
            (K::PAGES, SaveFileKind::Pages),
            (K::SIGNED_REVISION, SaveFileKind::SignedRevision),
            (K::STAMP_LIBRARY, SaveFileKind::StampLibrary),
            (K::SIGNATURE, SaveFileKind::Signature),
        ]
        .into_iter()
        .find_map(|(known, out)| (known == *kind).then_some(out))
        .unwrap_or_else(|| SaveFileKind::Other { name: kind.as_str().into() })
    }
}

/// What a file is, and the document it comes from.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct SaveFileContext {
    /// The document the file comes from. Absent for one that belongs to none, such as a stamp
    /// library.
    pub document_id: Option<String>,
    /// What the file is. Only `Document` is the document itself.
    pub kind: SaveFileKind,
}

/// What a file the user picks is for.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum PickFileKind {
    /// A document to open.
    Document,
    /// A PDF whose pages go into the document.
    Pages,
    /// A file the document will carry.
    Attachment,
    /// A picture to place on a page.
    Stamp,
    /// A stamp library to add.
    StampLibrary,
    /// A picture of a signature or initials to save.
    Signature,
    /// A kind this version has no case for.
    Other { name: String },
}

impl From<&kernel::PickFileKind> for PickFileKind {
    fn from(kind: &kernel::PickFileKind) -> Self {
        use kernel::PickFileKind as K;
        [
            (K::DOCUMENT, PickFileKind::Document),
            (K::PAGES, PickFileKind::Pages),
            (K::ATTACHMENT, PickFileKind::Attachment),
            (K::STAMP, PickFileKind::Stamp),
            (K::STAMP_LIBRARY, PickFileKind::StampLibrary),
            (K::SIGNATURE, PickFileKind::Signature),
        ]
        .into_iter()
        .find_map(|(known, out)| (known == *kind).then_some(out))
        .unwrap_or_else(|| PickFileKind::Other { name: kind.as_str().into() })
    }
}

/// The tool that asks for a file, and where the user clicked with it.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PickFileTool {
    /// The tool's id, such as `stamp`.
    pub id: String,
    /// The page that was clicked. The file is placed there.
    pub page: PageRef,
    /// Where on the page, in points from its top left, y down.
    pub point: Point,
}

/// What a file is for, and which files make sense.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct PickFileRequest {
    /// The document the file goes into. Absent when it goes into none.
    pub document_id: Option<String>,
    /// What the file is for.
    pub kind: PickFileKind,
    /// Which files make sense, as MIME types and extensions (`.pdf,application/pdf`). Absent for
    /// any. A hint for the dialog: the viewer looks at the file itself.
    pub accept: Option<String>,
    /// The tool that asks. Absent when no tool does.
    pub tool: Option<PickFileTool>,
}

impl From<kernel::PickFileRequest> for PickFileRequest {
    fn from(request: kernel::PickFileRequest) -> Self {
        PickFileRequest {
            document_id: request.document_id,
            kind: (&request.kind).into(),
            accept: request.accept,
            tool: request.tool.map(|tool| PickFileTool {
                id: tool.id,
                page: tool.page.into(),
                point: Point { x: tool.point.x, y: tool.point.y },
            }),
        }
    }
}

/// How saving a document ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum SaveOutcome {
    /// The app stored the file.
    Saved,
    /// The user cancelled. The document still has its unsaved changes.
    Cancelled,
}

impl From<kernel::SaveOutcome> for SaveOutcome {
    fn from(outcome: kernel::SaveOutcome) -> Self {
        match outcome {
            kernel::SaveOutcome::Saved => SaveOutcome::Saved,
            kernel::SaveOutcome::Cancelled => SaveOutcome::Cancelled,
        }
    }
}

/// The answer to one `save_file`. The first call wins, from any thread, and later ones do
/// nothing. Dropping it unanswered fails the save with `operation-failed`.
#[derive(uniffi::Object)]
pub struct SaveFileCompletion {
    settle: ForeignSettle<()>,
}

#[uniffi::export]
impl SaveFileCompletion {
    /// The file is stored.
    pub fn saved(&self) {
        self.settle.settle(|| Ok(()));
    }

    /// The user cancelled. Nothing is reported, and the document stays unsaved.
    pub fn cancelled(&self) {
        self.settle.settle(|| Err(user_cancelled()));
    }

    /// Saving failed. The code `operation-cancelled` counts as `cancelled()`.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, CAPABILITY);
    }
}

/// The answer to one `pick_file`. The first call wins, from any thread, and later ones do
/// nothing. Dropping it unanswered fails the pick with `operation-failed`.
#[derive(uniffi::Object)]
pub struct PickFileCompletion {
    settle: ForeignSettle<Option<kernel::PickedFile>>,
}

#[uniffi::export]
impl PickFileCompletion {
    /// The file the user picked. It can come late: the viewer drops one nobody wants any more.
    pub fn picked(&self, file: ViewerFile) {
        self.settle.settle(move || {
            let id = HostTable::put(file.bytes);
            Ok(Some(kernel::PickedFile {
                name: file.name,
                content_type: file.content_type,
                // Under both names: whoever reads the file takes it out by the second, and
                // whoever drops it unread gives it back by the first.
                bytes: json!({ "$host": id, "$hostBytes": id }),
            }))
        });
    }

    /// The user picked none.
    pub fn cancelled(&self) {
        self.settle.settle(|| Ok(None));
    }

    /// Picking failed. The code `operation-cancelled` counts as `cancelled()`.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, CAPABILITY);
    }
}

/// The name the platform's errors carry.
const CAPABILITY: &str = "platform";

pub(crate) fn user_cancelled() -> Error {
    plugin_error(code::OPERATION_CANCELLED, CAPABILITY, "the user cancelled", None, None)
}

fn platform_gone() -> Error {
    plugin_error(
        code::OPERATION_CANCELLED,
        CAPABILITY,
        "the app took its viewer platform away before this call's turn",
        None,
        None,
    )
}

/// A foreign call, on its way to a thread it may block.
type Job = Box<dyn FnOnce() + Send>;

/// A call that waits its turn. It gets whether the lane is still there by then.
type Turn = Box<dyn FnOnce(bool) + Send>;

/// Runs one member's calls off the kernel thread, one after another. Its thread starts with the
/// first call. Once the lane is gone, the thread ends with the call that runs, and tells those
/// that still wait.
struct Lane {
    name: &'static str,
    turns: RefCell<Option<mpsc::Sender<Turn>>>,
    here: Arc<AtomicBool>,
}

impl Drop for Lane {
    fn drop(&mut self) {
        self.here.store(false, Ordering::SeqCst);
    }
}

impl Lane {
    fn new(name: &'static str) -> Self {
        Lane { name, turns: RefCell::default(), here: Arc::new(AtomicBool::new(true)) }
    }

    fn run(&self, turn: Turn) -> Result<(), Error> {
        let mut turns = self.turns.borrow_mut();
        let sender = match &*turns {
            Some(sender) => sender.clone(),
            None => {
                let (sender, waiting) = mpsc::channel::<Turn>();
                let here = self.here.clone();
                let take_turns = move || {
                    waiting.into_iter().for_each(|turn| turn(here.load(Ordering::SeqCst)));
                };
                spawn(self.name, Box::new(take_turns))?;
                turns.insert(sender).clone()
            }
        };
        sender.send(turn).map_err(|_| Error::new(format!("{}'s thread ended", self.name)))
    }
}

fn spawn(name: &'static str, job: Job) -> Result<(), Error> {
    thread::Builder::new()
        .name(format!("epdf-{name}"))
        .spawn(job)
        .map(drop)
        .map_err(|error| Error::new(format!("no thread for {name}: {error}")))
}

/// What a member nobody waits for comes to: settled once it returned, with what it threw. A call
/// whose platform went away before its turn isn't made, and fails.
fn unwaited(
    lane: &Lane,
    post: &KernelPost,
    call: impl FnOnce() -> Result<(), HostError> + Send + 'static,
) -> kernel::Unwaited {
    let (promise, resolver) = Promise::pending();
    let settle = ForeignSettle::new(resolver, post.clone(), "a ViewerPlatform call");
    lane.run(Box::new(move |here| {
        let returned = if here { call().map_err(Error::from) } else { Err(platform_gone()) };
        settle.settle(|| returned);
    }))?;
    Ok(Some(promise))
}

/// The members `platform` supports, as the app's functions of a kernel. On the kernel thread.
///
/// Each function holds the platform it was made for. A call that runs as the app sets another
/// ends with the one it began with. An address or a message that still waits its turn by then is
/// dropped, and reported.
pub(crate) fn app_functions(
    platform: &Arc<dyn ViewerPlatform>,
    support: ViewerPlatformSupport,
    post: &KernelPost,
) -> AppFunctions {
    let given = || (platform.clone(), post.clone());
    AppFunctions {
        open_uri: support.open_uri.then(|| {
            let ((platform, post), lane) = (given(), Lane::new("open-uri"));
            Rc::new(move |address: &str, context: &kernel::AppContext| {
                let platform = platform.clone();
                let (address, document_id) = (address.to_owned(), context.document_id.clone());
                unwaited(&lane, &post, move || platform.open_uri(address, document_id))
            }) as kernel::OpenUri
        }),
        save_file: support.save_file.then(|| {
            let (platform, post) = given();
            Rc::new(move |file, context: &kernel::SaveFileContext| {
                save_file(platform.clone(), post.clone(), file, context)
            }) as kernel::SaveFile
        }),
        pick_file: support.pick_file.then(|| {
            let (platform, post) = given();
            Rc::new(move |request| pick_file(platform.clone(), post.clone(), request))
                as kernel::PickFile
        }),
        alert: support.alert.then(|| {
            let ((platform, post), lane) = (given(), Lane::new("alert"));
            Rc::new(move |message: &str, context: &kernel::AlertContext| {
                let platform = platform.clone();
                let message = message.to_owned();
                let kernel::AlertContext { title, document_id } = context.clone();
                unwaited(&lane, &post, move || platform.alert(message, title, document_id))
            }) as kernel::Alert
        }),
        ..AppFunctions::default()
    }
}

/// The bytes leave the host's table here, so nothing of the viewer's holds them while the app
/// has the file, or after it.
fn save_file(
    platform: Arc<dyn ViewerPlatform>,
    post: KernelPost,
    file: kernel::SavedFile,
    context: &kernel::SaveFileContext,
) -> Promise<()> {
    let Some(bytes) = file_bytes(&file.bytes) else { return Promise::rejected(lost_bytes()) };
    let file = ViewerFile { name: file.name, content_type: file.content_type, bytes };
    let context =
        SaveFileContext { document_id: context.document_id.clone(), kind: (&context.kind).into() };
    let (promise, resolver) = Promise::pending();
    let answer = Arc::new(SaveFileCompletion {
        settle: ForeignSettle::new(resolver, post, "a SaveFileCompletion"),
    });
    let started = spawn(
        "save-file",
        Box::new(move || {
            if let Err(error) = platform.save_file(file, context, answer.clone()) {
                answer.settle.settle(|| Err(error.into()));
            }
        }),
    );
    if let Err(error) = started {
        return Promise::rejected(error);
    }
    promise
}

fn pick_file(
    platform: Arc<dyn ViewerPlatform>,
    post: KernelPost,
    request: kernel::PickFileRequest,
) -> Promise<Option<kernel::PickedFile>> {
    let request = PickFileRequest::from(request);
    let (promise, resolver) = Promise::pending();
    let answer = Arc::new(PickFileCompletion {
        settle: ForeignSettle::new(resolver, post, "a PickFileCompletion"),
    });
    let started = spawn(
        "pick-file",
        Box::new(move || {
            if let Err(error) = platform.pick_file(request, answer.clone()) {
                answer.settle.settle(|| Err(error.into()));
            }
        }),
    );
    if let Err(error) = started {
        return Promise::rejected(error);
    }
    promise
}

/// `platform` with what it supports, read on the caller's thread. An error the app throws here
/// is the caller's.
pub(crate) fn supported(
    platform: Arc<dyn ViewerPlatform>,
) -> Result<(Arc<dyn ViewerPlatform>, ViewerPlatformSupport), ViewerError> {
    let support = platform.support().map_err(|error| ViewerError::from(Error::from(error)))?;
    Ok((platform, support))
}
