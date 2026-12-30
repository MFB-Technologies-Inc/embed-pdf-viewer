//! What the viewer does outside itself (`platform.ts`): opening an address, saving a file, asking
//! the user for one, and showing a message of the document's. Two sides give a way to do each.
//! The host's ([`KernelOptions::platform`](crate::KernelOptions)) also says which addresses may
//! open at all. The app's own is a setting of the viewer
//! ([`AppFunctions`](crate::app_functions::AppFunctions)), and wins over the host's.
//!
//! Plugins and commands ask [`PLATFORM`], which every kernel has, and never choose between the
//! two themselves.

use std::borrow::Cow;
use std::rc::Rc;
use std::sync::LazyLock;

use serde_json::Value;

use crate::Promise;
use crate::app_functions::ViewerFunctions;
use crate::error::{Error, code, plugin_error, to_plugin_error};
use crate::geometry::{PageRef, Point};
use crate::kernel::adopt;
use crate::store::Report;
use crate::token::Token;

/// `PlatformToken`: the platform, in every kernel. Resolved for a document, it names that
/// document to the app's functions, except for a file that belongs to none, such as a stamp
/// library.
pub static PLATFORM: LazyLock<Token<PlatformCapability>> = LazyLock::new(|| Token::new("platform"));

// ── what the app's functions are told ─────────────────────────────────────────

/// `AppContext`: which document something the viewer asks the app to do comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AppContext {
    /// The document's id, or none when it comes from none.
    pub document_id: Option<String>,
}

/// A set of names with constants for the known ones. A plugin may name its own.
macro_rules! open_kind {
    ($(#[$doc:meta])* $name:ident { $($(#[$kind_doc:meta])* $constant:ident = $text:literal,)+ }) => {
        $(#[$doc])*
        #[derive(Clone, Debug, PartialEq, Eq, Hash)]
        pub struct $name(Cow<'static, str>);

        impl $name {
            $($(#[$kind_doc])* pub const $constant: Self = Self(Cow::Borrowed($text));)+

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        impl From<String> for $name {
            fn from(name: String) -> Self {
                Self(Cow::Owned(name))
            }
        }

        impl From<&str> for $name {
            fn from(name: &str) -> Self {
                Self::from(name.to_owned())
            }
        }
    };
}

open_kind! {
    /// `SaveFileKind`: what a file the viewer saves is. Only [`DOCUMENT`](Self::DOCUMENT) is the
    /// document itself.
    SaveFileKind {
        /// The document, with every change.
        DOCUMENT = "document",
        /// A picture of a part of a page.
        SNAPSHOT = "snapshot",
        /// A file the document carries.
        ATTACHMENT = "attachment",
        /// Some of the document's pages, as a PDF.
        PAGES = "pages",
        /// The document as it was when it was signed.
        SIGNED_REVISION = "signed-revision",
        /// A stamp library, as a PDF.
        STAMP_LIBRARY = "stamp-library",
        /// A saved signature, as a PDF.
        SIGNATURE = "signature",
    }
}

open_kind! {
    /// `PickFileKind`: what a file the user picks is for.
    PickFileKind {
        /// A document to open.
        DOCUMENT = "document",
        /// A PDF whose pages go into the document.
        PAGES = "pages",
        /// A file the document will carry.
        ATTACHMENT = "attachment",
        /// A picture to place on a page.
        STAMP = "stamp",
        /// A stamp library to add.
        STAMP_LIBRARY = "stamp-library",
        /// A picture of a signature or initials to save.
        SIGNATURE = "signature",
    }
}

/// `File`: a file with its name and type.
#[derive(Clone, Debug, PartialEq)]
pub struct PlatformFile {
    pub name: String,
    /// `type`, such as `application/pdf`; empty when nobody knows it.
    pub content_type: String,
    /// The bytes as the kernel holds them: inline (`{"$bytes": ...}`, read with
    /// [`Bytes::from_json`](crate::bytes::Bytes::from_json)) or a value of the host's own
    /// (`{"$host": n}`). Whoever takes the file hands the host's value back once done with it
    /// ([`release_host`](crate::bytes::release_host)).
    pub bytes: Value,
}

/// A file the viewer made, on its way out.
pub type SavedFile = PlatformFile;
/// A file the user picked.
pub type PickedFile = PlatformFile;

/// `SaveFileContext`: what a file is, and the document it comes from. An attachment and a
/// snapshot come from a document too: store a file as the document only when `kind` is
/// [`SaveFileKind::DOCUMENT`].
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SaveFileContext {
    pub document_id: Option<String>,
    pub kind: SaveFileKind,
}

/// `PickFileTool`: the tool that asks for a file, and where the user clicked with it.
#[derive(Clone, Debug, PartialEq)]
pub struct PickFileTool {
    /// The tool's id, such as `stamp`.
    pub id: String,
    /// The page that was clicked: the file is placed there.
    pub page: PageRef,
    /// Where on the page, in its own space: points from the top left, y down.
    pub point: Point,
}

/// `PickFileRequest`: what a file is for, and which files make sense.
#[derive(Clone, Debug, PartialEq)]
pub struct PickFileRequest {
    /// The document the file goes into, or none when it goes into none: a document to open, a
    /// stamp library, a signature.
    pub document_id: Option<String>,
    pub kind: PickFileKind,
    /// Which files make sense, as an `<input accept>` says it (`.pdf,application/pdf`), or none
    /// for any. A hint for the dialog: the viewer looks at the file itself.
    pub accept: Option<String>,
    /// The tool that asks, or none when no tool does.
    pub tool: Option<PickFileTool>,
}

/// What [`PlatformCapability::pick_file`] is asked with.
#[derive(Clone, Debug, PartialEq)]
pub struct PickFileOptions {
    pub kind: PickFileKind,
    pub accept: Option<String>,
    pub tool: Option<PickFileTool>,
}

impl PickFileOptions {
    /// Any file for `kind`, with no tool that asks.
    pub fn of(kind: PickFileKind) -> Self {
        PickFileOptions { kind, accept: None, tool: None }
    }
}

/// `AlertContext`: what a message is called, and the document it comes from.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AlertContext {
    pub document_id: Option<String>,
    /// The title the document gives its message, or none when it gives none.
    pub title: Option<String>,
}

/// What a function nobody waits for came to: an error it threw, or a promise whose rejection the
/// kernel's `report` gets.
pub type Unwaited = Result<Option<Promise<()>>, Error>;

/// `OpenUri`: opens an address from a document, one that
/// [`address_of`](HostPlatform::address_of) gave.
pub type OpenUri = Rc<dyn Fn(&str, &AppContext) -> Unwaited>;

/// `SaveFile`: saves a file the viewer made. Rejects with an `AbortError` when the user cancelled;
/// any other error is a save that failed. The file is its own from the call on, so it hands a
/// host's bytes back whichever way it ends.
///
/// A save of the document waits for it, and so does the next save of the same document. So it may
/// read the document again, but never waits for a `save()` of it.
pub type SaveFile = Rc<dyn Fn(SavedFile, &SaveFileContext) -> Promise<()>>;

/// `PickFile`: asks the user for a file the viewer needs, and answers it, or none when the user
/// picks none. Rejecting with an `AbortError` counts as picking none too.
///
/// The answer can come after the document closed or the user moved on. Whoever asked still has the
/// file then, and hands a host's bytes back as [`PlatformFile::bytes`] says.
pub type PickFile = Rc<dyn Fn(PickFileRequest) -> Promise<Option<PickedFile>>>;

/// `Alert`: shows a message of the document's. The document doesn't wait for it, so a second
/// message can come while the first one still shows.
pub type Alert = Rc<dyn Fn(&str, &AlertContext) -> Unwaited>;

// ── the host's side ───────────────────────────────────────────────────────────

/// `HostPlatform`: the host's way out of the viewer. A native host may have no way at all to do
/// one of these, and then answers `None` where a TypeScript host leaves the member out.
pub trait HostPlatform {
    /// The absolute address to open for `uri` as a document writes it (`www.acme.com` is
    /// `https://www.acme.com`), or none for one that must not open, such as a `javascript:` or a
    /// `file:` address. An app's own `open_uri` gets this address too.
    fn address_of(&self, uri: &str) -> Option<String>;
    /// Open an address that [`address_of`](Self::address_of) gave, or none when this host opens
    /// none. A host that finds out later whether it worked answers `Some(Ok(Some(promise)))`. The
    /// kernel's `report` gets the error, now or later.
    fn open_uri(&self, address: &str) -> Option<Unwaited>;
    /// How this host gives the user a file, or none when it saves none. It is a function and not a
    /// call, so a save is refused before its file is made.
    fn save_file(&self) -> Option<SaveFile>;
    /// Ask the user for a file, and answer it, or none when they pick none. No promise when this
    /// host asks for none.
    fn pick_file(&self, request: PickFileRequest) -> Option<Promise<Option<PickedFile>>>;
    /// Show the user a message of the document's, or none when this host shows none. Its error is
    /// reported as [`open_uri`](Self::open_uri)'s is.
    fn alert(&self, message: &str, title: Option<&str>) -> Option<Unwaited>;
    /// What to tell a developer where nobody does `function`, in place of the kernel's own text,
    /// which names what a JavaScript app passes. Rust only.
    fn nobody_does(&self, _function: PlatformFunction) -> Option<String> {
        None
    }
}

// ── the capability ────────────────────────────────────────────────────────────

/// `SaveFileResult`: how saving a file ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SaveOutcome {
    Saved,
    Cancelled,
}

impl SaveOutcome {
    /// `status`.
    pub fn as_str(self) -> &'static str {
        match self {
            SaveOutcome::Saved => "saved",
            SaveOutcome::Cancelled => "cancelled",
        }
    }
}

/// What [`PlatformCapability::is_replaced`] asks about.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlatformFunction {
    OpenUri,
    SaveFile,
    PickFile,
    Alert,
}

/// `PlatformCapability`: what the viewer does outside itself, for plugins, commands and an app's
/// components, as one document sees it or the viewer. Cloning shares it.
#[derive(Clone)]
pub struct PlatformCapability {
    shared: Rc<Shared>,
    document_id: Option<Rc<str>>,
}

struct Shared {
    host: Option<Rc<dyn HostPlatform>>,
    /// The app's functions, read at each call.
    functions: ViewerFunctions,
    report: Report,
}

/// Give `file` to who saves it and wait until that's done. The saver is called before this
/// returns, so a dialog it opens still has the user's click.
pub(crate) fn hand_over(
    save: &SaveFile,
    file: SavedFile,
    context: &SaveFileContext,
) -> Promise<SaveOutcome> {
    let saving = save(file, context);
    Promise::spawn(async move {
        match saving.await {
            Ok(()) => Ok(SaveOutcome::Saved),
            Err(error) => or_cancelled(&error, SaveOutcome::Cancelled),
        }
    })
}

/// `answer` for an error that says the user cancelled; any other is the failure.
fn or_cancelled<T>(error: &Error, answer: T) -> Result<T, Error> {
    let failure = to_plugin_error(CAPABILITY, error);
    if failure.plugin_code() == Some(code::OPERATION_CANCELLED) { Ok(answer) } else { Err(failure) }
}

const NOBODY_SAVES: &str = "nobody saves files: pass createKernel({ platform }), such as browserPlatform() from @embedpdf/web, or a saveFile";
const NOBODY_PICKS: &str = "nobody picks files: pass createKernel({ platform }), such as browserPlatform() from @embedpdf/web, or a pickFile";

/// The name the platform's errors carry.
const CAPABILITY: &str = "platform";

/// What belongs to the viewer and not to a document, whichever document it is asked from.
fn is_of_no_document(kind: &str) -> bool {
    kind == SaveFileKind::STAMP_LIBRARY.as_str() || kind == SaveFileKind::SIGNATURE.as_str()
}

impl PlatformCapability {
    /// The viewer's own platform, which names no document. Without a `host` no address may open.
    pub(crate) fn new(
        host: Option<Rc<dyn HostPlatform>>,
        functions: ViewerFunctions,
        report: Report,
    ) -> Self {
        PlatformCapability {
            shared: Rc::new(Shared { host, functions, report }),
            document_id: None,
        }
    }

    /// The platform as `document_id` sees it, open or not.
    pub(crate) fn for_document(&self, document_id: &str) -> Self {
        PlatformCapability { shared: self.shared.clone(), document_id: Some(document_id.into()) }
    }

    /// The document a file of `kind` comes from or goes into.
    fn document_of(&self, kind: &str) -> Option<String> {
        if is_of_no_document(kind) { None } else { self.document() }
    }

    fn document(&self) -> Option<String> {
        self.document_id.as_deref().map(str::to_owned)
    }

    /// The absolute address that opens for `uri`, or none for one that must not open.
    pub fn address_of(&self, uri: &str) -> Option<String> {
        self.shared.host.as_ref()?.address_of(uri)
    }

    /// Open `uri` with the app's `open_uri` when it gave one, and the host's way otherwise. Call
    /// it while the user's click is handled. Answers `false`, and opens nothing, for an address
    /// that must not open, and where neither the app nor the host opens any.
    pub fn open_uri(&self, uri: &str) -> bool {
        let Some(address) = self.address_of(uri) else { return false };
        if let Some(open_uri) = self.shared.functions.open_uri() {
            let context = AppContext { document_id: self.document() };
            self.report_unwaited("openUri", open_uri(&address, &context));
            return true;
        }
        let Some(opened) = self.shared.host.as_ref().and_then(|host| host.open_uri(&address))
        else {
            return false;
        };
        self.report_unwaited("openUri", opened);
        true
    }

    /// `saverOf`: who saves a file now, the app's function, else the host. Refuses `unsupported`
    /// with neither.
    pub(crate) fn saver(&self) -> Result<SaveFile, Error> {
        let Shared { host, functions, .. } = &*self.shared;
        functions
            .save_file()
            .or_else(|| host.as_ref()?.save_file())
            .ok_or_else(|| self.nobody_does(PlatformFunction::SaveFile, NOBODY_SAVES))
    }

    /// The refusal of what neither the app nor the host does, in the host's words or `ours`.
    fn nobody_does(&self, function: PlatformFunction, ours: &str) -> Error {
        let host = self.shared.host.as_ref();
        let text = host.and_then(|host| host.nobody_does(function));
        plugin_error(
            code::UNSUPPORTED,
            CAPABILITY,
            text.unwrap_or_else(|| ours.to_owned()),
            None,
            None,
        )
    }

    /// Save `file` with the app's `save_file` when it gave one, and the host's way otherwise.
    /// `kind` tells the app what the file is. Resolves [`SaveOutcome::Cancelled`] when the user
    /// closed the app's dialog; rejects when saving failed, and `unsupported` when nobody saves
    /// files.
    pub fn save_file(&self, file: SavedFile, kind: SaveFileKind) -> Promise<SaveOutcome> {
        let save = match self.saver() {
            Ok(save) => save,
            Err(error) => {
                crate::bytes::release_host(&file.bytes);
                return Promise::rejected(error);
            }
        };
        let context = SaveFileContext { document_id: self.document_of(kind.as_str()), kind };
        adopt(hand_over(&save, file, &context))
    }

    /// Ask the user for a file with the app's `pick_file` when it gave one, and the host's way
    /// otherwise. Call it while the user's click is handled, before anything is awaited. Resolves
    /// none when the user picked none; rejects when picking failed, and `unsupported` when nobody
    /// picks files.
    pub fn pick_file(&self, options: PickFileOptions) -> Promise<Option<PickedFile>> {
        self.ask_for_file(options).unwrap_or_else(|| {
            Promise::rejected(self.nobody_does(PlatformFunction::PickFile, NOBODY_PICKS))
        })
    }

    /// [`pick_file`](Self::pick_file) for a caller that has something else to do when nobody picks
    /// files: none, at once, where the app gave no `pick_file` and its host has no way to ask. Rust
    /// only: a TypeScript host without one refuses like a kernel without a host, which this one
    /// still does.
    pub fn ask_for_file(&self, options: PickFileOptions) -> Option<Promise<Option<PickedFile>>> {
        let PickFileOptions { kind, accept, tool } = options;
        // A document to open doesn't go into the one that shows, from which the user opens it.
        let document_id =
            if kind == PickFileKind::DOCUMENT { None } else { self.document_of(kind.as_str()) };
        let request = PickFileRequest { document_id, kind, accept, tool };
        let picking = match (self.shared.functions.pick_file(), &self.shared.host) {
            (Some(pick_file), _) => pick_file(request),
            (None, Some(host)) => host.pick_file(request)?,
            (None, None) => {
                let error = self.nobody_does(PlatformFunction::PickFile, NOBODY_PICKS);
                return Some(Promise::rejected(error));
            }
        };
        Some(Promise::spawn(async move {
            match picking.await {
                Ok(picked) => Ok(picked),
                Err(error) => or_cancelled(&error, None),
            }
        }))
    }

    /// Show a message of the document's with the app's `alert` when it gave one, and the host's
    /// way otherwise. Nothing waits for it. Answers `false`, and shows nothing, where the host has
    /// no way to show one, so that the caller can say so. The TypeScript answers nothing. A kernel
    /// without a host is as quiet as there.
    pub fn alert(&self, message: &str, title: Option<&str>) -> bool {
        if let Some(alert) = self.shared.functions.alert() {
            let title = title.map(str::to_owned);
            let context = AlertContext { document_id: self.document(), title };
            self.report_unwaited("alert", alert(message, &context));
            return true;
        }
        let Some(host) = &self.shared.host else { return true };
        let Some(shown) = host.alert(message, title) else { return false };
        self.report_unwaited("alert", shown);
        true
    }

    /// Whether the app gave the viewer a function of its own in place of the host's way.
    pub fn is_replaced(&self, name: PlatformFunction) -> bool {
        let functions = &self.shared.functions;
        match name {
            PlatformFunction::OpenUri => functions.open_uri().is_some(),
            PlatformFunction::SaveFile => functions.save_file().is_some(),
            PlatformFunction::PickFile => functions.pick_file().is_some(),
            PlatformFunction::Alert => functions.alert().is_some(),
        }
    }

    /// Report what nobody waits for when it fails, now or later.
    fn report_unwaited(&self, name: &'static str, called: Unwaited) {
        match called {
            Ok(None) => {}
            Ok(Some(running)) => {
                let platform = self.clone();
                crate::rt::spawn(async move {
                    if let Err(error) = running.reaction().await {
                        platform.failed(name, &error);
                    }
                });
            }
            Err(error) => self.failed(name, &error),
        }
    }

    fn failed(&self, name: &str, cause: &Error) {
        (self.shared.report)(&plugin_error(
            code::OPERATION_FAILED,
            CAPABILITY,
            format!("{name} failed"),
            Some(cause.to_canonical()),
            None,
        ));
    }
}
