//! What an app gives its viewer in place of the viewer's own way (`app-functions.ts`): how it
//! opens a link, saves a file, asks the user for one, shows a document's messages, prints, and
//! downloads a document. They are settings of the viewer, read at each call, so a change reaches
//! the next one.

use std::cell::RefCell;
use std::rc::Rc;

use serde_json::{Value, json};

use crate::Promise;
use crate::fetch::{FetchFn, HostFetch};
use crate::platform::{Alert, OpenUri, PickFile, SaveFile};
use crate::print::{HostPrinter, PrintSheet, StageOptions, StagedPrint};
use crate::setting_handles::SettingHandles;
use crate::settings::Settings;

/// `AppFunctions`: the app's functions; none is the viewer's own way.
///
/// The kernel holds them as long as it lives, so one that needs the kernel holds it weakly.
#[derive(Clone, Default)]
pub struct AppFunctions {
    /// How the viewer opens a link to a website, an email address or a phone number.
    pub open_uri: Option<OpenUri>,
    /// How the viewer saves a file: the document, or something out of it, such as an attachment.
    pub save_file: Option<SaveFile>,
    /// How the viewer asks the user for a file: a document to open, or something to put into one.
    pub pick_file: Option<PickFile>,
    /// How the viewer shows a message of a document's: what its scripts say, and why its form
    /// refuses a value.
    pub alert: Option<Alert>,
    /// Where prints go. A print that is ready stays with the printer it was made for.
    pub printer: Option<Rc<dyn HostPrinter>>,
    /// How a document at a URL downloads.
    pub fetch: Option<Rc<dyn HostFetch>>,
}

/// One of the app's functions, for a change of that setting alone.
#[derive(Clone)]
pub enum AppFunction {
    OpenUri(OpenUri),
    SaveFile(SaveFile),
    PickFile(PickFile),
    Alert(Alert),
    Printer(Rc<dyn HostPrinter>),
    Fetch(Rc<dyn HostFetch>),
}

/// Which of the app's functions a setting holds.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppFunctionName {
    OpenUri,
    SaveFile,
    PickFile,
    Alert,
    Printer,
    Fetch,
}

impl AppFunctionName {
    /// Every one, in the order the settings have them.
    pub(crate) const ALL: [AppFunctionName; 6] = [
        AppFunctionName::OpenUri,
        AppFunctionName::SaveFile,
        AppFunctionName::PickFile,
        AppFunctionName::Alert,
        AppFunctionName::Printer,
        AppFunctionName::Fetch,
    ];

    /// The setting's key.
    pub fn as_str(self) -> &'static str {
        match self {
            AppFunctionName::OpenUri => "openUri",
            AppFunctionName::SaveFile => "saveFile",
            AppFunctionName::PickFile => "pickFile",
            AppFunctionName::Alert => "alert",
            AppFunctionName::Printer => "printer",
            AppFunctionName::Fetch => "fetch",
        }
    }
}

impl AppFunction {
    /// The setting it goes in.
    pub fn name(&self) -> AppFunctionName {
        match self {
            AppFunction::OpenUri(_) => AppFunctionName::OpenUri,
            AppFunction::SaveFile(_) => AppFunctionName::SaveFile,
            AppFunction::PickFile(_) => AppFunctionName::PickFile,
            AppFunction::Alert(_) => AppFunctionName::Alert,
            AppFunction::Printer(_) => AppFunctionName::Printer,
            AppFunction::Fetch(_) => AppFunctionName::Fetch,
        }
    }

    fn is(&self, other: &AppFunction) -> bool {
        match (self, other) {
            (AppFunction::OpenUri(left), AppFunction::OpenUri(right)) => is_same(left, right),
            (AppFunction::SaveFile(left), AppFunction::SaveFile(right)) => is_same(left, right),
            (AppFunction::PickFile(left), AppFunction::PickFile(right)) => is_same(left, right),
            (AppFunction::Alert(left), AppFunction::Alert(right)) => is_same(left, right),
            (AppFunction::Printer(left), AppFunction::Printer(right)) => is_same(left, right),
            (AppFunction::Fetch(left), AppFunction::Fetch(right)) => is_same(left, right),
            _ => false,
        }
    }
}

/// `Rc::ptr_eq` by the address alone: two pointers to one object can carry different vtables.
fn is_same<T: ?Sized>(left: &Rc<T>, right: &Rc<T>) -> bool {
    std::ptr::addr_eq(Rc::as_ptr(left), Rc::as_ptr(right))
}

/// The app's functions as the viewer's settings keep them. Cloning shares it.
#[derive(Clone)]
pub(crate) struct ViewerFunctions {
    settings: Settings,
    handles: Rc<FunctionHandles>,
}

pub(crate) struct FunctionHandles(SettingHandles<AppFunction>);

/// The member that names a function in the kernel's JSON settings.
const FUNCTION_HANDLE: &str = "$appFunction";

impl Default for FunctionHandles {
    fn default() -> Self {
        FunctionHandles(SettingHandles::new(FUNCTION_HANDLE))
    }
}

impl FunctionHandles {
    /// `function` as the settings hold it.
    pub fn to_json(&self, function: &AppFunction) -> Value {
        json!({ FUNCTION_HANDLE: self.0.handle_of(function, |held| held.is(function)) })
    }

    /// Every function setting as `functions` gives it, null for one it leaves out.
    pub fn all_to_json(&self, functions: &AppFunctions) -> serde_json::Map<String, Value> {
        let AppFunctions { open_uri, save_file, pick_file, alert, printer, fetch } =
            functions.clone();
        let given = [
            open_uri.map(AppFunction::OpenUri),
            save_file.map(AppFunction::SaveFile),
            pick_file.map(AppFunction::PickFile),
            alert.map(AppFunction::Alert),
            printer.map(AppFunction::Printer),
            fetch.map(AppFunction::Fetch),
        ];
        let settings = given.map(|function| function.map_or(Value::Null, |f| self.to_json(&f)));
        AppFunctionName::ALL.iter().map(|name| name.as_str().to_owned()).zip(settings).collect()
    }

    /// Run a settings write, then drop the functions no setting names.
    pub fn write(&self, settings: &Settings, write: impl FnOnce()) {
        self.0.write(settings, write);
    }
}

macro_rules! reads {
    ($($name:ident, $setting:literal, $variant:ident, $function:ty;)+) => {
        $(pub fn $name(&self) -> Option<$function> {
            match self.at($setting)? {
                AppFunction::$variant(function) => Some(function),
                _ => None,
            }
        })+
    };
}

impl ViewerFunctions {
    pub fn new(settings: Settings, handles: Rc<FunctionHandles>) -> Self {
        ViewerFunctions { settings, handles }
    }

    /// The function a setting names now: none for null, and for a value a host stored that names
    /// no function given here.
    fn at(&self, setting: &str) -> Option<AppFunction> {
        self.handles.0.get(self.settings.get().get(setting)?)
    }

    reads! {
        open_uri, "openUri", OpenUri, OpenUri;
        save_file, "saveFile", SaveFile, SaveFile;
        pick_file, "pickFile", PickFile, PickFile;
        alert, "alert", Alert, Alert;
        printer, "printer", Printer, Rc<dyn HostPrinter>;
        fetch, "fetch", Fetch, Rc<dyn HostFetch>;
    }

    /// All of them.
    pub fn all(&self) -> AppFunctions {
        AppFunctions {
            open_uri: self.open_uri(),
            save_file: self.save_file(),
            pick_file: self.pick_file(),
            alert: self.alert(),
            printer: self.printer(),
            fetch: self.fetch(),
        }
    }
}

// ── functions that follow props ───────────────────────────────────────────────

/// The last function given, kept after its prop went: a call that began with it still ends.
type Latest<F> = Rc<RefCell<Option<F>>>;

/// The function given last. Nothing calls one before it was given.
fn latest<F: Clone>(slot: &Latest<F>) -> F {
    slot.borrow().clone().expect("a followed function was given")
}

/// One function that calls the latest one given.
struct Followed<F> {
    latest: Latest<F>,
    function: F,
}

impl<F: Clone> Followed<F> {
    fn new(follow: impl FnOnce(Latest<F>) -> F) -> Self {
        let latest = Latest::default();
        Followed { function: follow(latest.clone()), latest }
    }

    fn follow(&self, given: Option<F>) -> Option<F> {
        let last = self.latest.replace(Some(given?));
        // Not under the borrow: what a function captured goes with it.
        drop(last);
        Some(self.function.clone())
    }
}

/// `createAppFunctionsFollower()`: for a viewer whose functions are props it follows. A function
/// written inline is a new one at every render, so this answers with one function per prop for as
/// long as the viewer lives, which calls the latest one given: a render changes no setting, and
/// wakes no reader. A prop left out is none.
pub struct AppFunctionsFollower {
    open_uri: Followed<OpenUri>,
    save_file: Followed<SaveFile>,
    pick_file: Followed<PickFile>,
    alert: Followed<Alert>,
    fetch: Followed<Rc<dyn HostFetch>>,
    printer: RefCell<Option<Rc<FollowedPrinter>>>,
}

impl Default for AppFunctionsFollower {
    fn default() -> Self {
        AppFunctionsFollower {
            open_uri: Followed::new(|slot: Latest<OpenUri>| {
                Rc::new(move |uri, context| latest(&slot)(uri, context))
            }),
            save_file: Followed::new(|slot: Latest<SaveFile>| {
                Rc::new(move |file, context| latest(&slot)(file, context))
            }),
            pick_file: Followed::new(|slot: Latest<PickFile>| {
                Rc::new(move |request| latest(&slot)(request))
            }),
            alert: Followed::new(|slot: Latest<Alert>| {
                Rc::new(move |message, context| latest(&slot)(message, context))
            }),
            fetch: Followed::new(|slot: Latest<Rc<dyn HostFetch>>| {
                Rc::new(FetchFn(Rc::new(move |url, signal| latest(&slot).fetch(url, signal))))
            }),
            printer: RefCell::default(),
        }
    }
}

impl AppFunctionsFollower {
    /// The viewer's functions for the ones `given` now.
    pub fn follow(&self, given: AppFunctions) -> AppFunctions {
        AppFunctions {
            open_uri: self.open_uri.follow(given.open_uri),
            save_file: self.save_file.follow(given.save_file),
            pick_file: self.pick_file.follow(given.pick_file),
            alert: self.alert.follow(given.alert),
            printer: given.printer.map(|printer| self.follow_printer(printer)),
            fetch: self.fetch.follow(given.fetch),
        }
    }

    /// The same for a printer: one that prints with the latest one given. What a printer can do is
    /// part of how a print comes out (`prints_pdf`) and is asked for (`needs_tap`), so one that can
    /// do something else is a new one, and wakes who reads it.
    fn follow_printer(&self, given: Rc<dyn HostPrinter>) -> Rc<dyn HostPrinter> {
        let followed = self.printer.borrow().clone().filter(|followed| {
            followed.needs_tap == given.needs_tap() && followed.prints_pdf == given.prints_pdf()
        });
        if let Some(followed) = followed {
            let last = followed.latest.replace(given);
            drop(last);
            return followed;
        }
        let followed = Rc::new(FollowedPrinter {
            needs_tap: given.needs_tap(),
            prints_pdf: given.prints_pdf(),
            latest: RefCell::new(given),
        });
        let last = self.printer.replace(Some(followed.clone()));
        drop(last);
        followed
    }
}

/// A printer that hands each print to the latest one it follows.
struct FollowedPrinter {
    needs_tap: bool,
    prints_pdf: bool,
    latest: RefCell<Rc<dyn HostPrinter>>,
}

impl FollowedPrinter {
    fn latest(&self) -> Rc<dyn HostPrinter> {
        self.latest.borrow().clone()
    }
}

impl HostPrinter for FollowedPrinter {
    fn needs_tap(&self) -> bool {
        self.needs_tap
    }

    fn stage(
        &self,
        sheets: Vec<PrintSheet>,
        options: StageOptions,
    ) -> Promise<Rc<dyn StagedPrint>> {
        self.latest().stage(sheets, options)
    }

    fn prints_pdf(&self) -> bool {
        self.prints_pdf
    }

    fn stage_pdf(&self, pdf: Value, options: StageOptions) -> Promise<Rc<dyn StagedPrint>> {
        self.latest().stage_pdf(pdf, options)
    }

    fn followed(&self) -> Option<Rc<dyn HostPrinter>> {
        Some(self.latest())
    }
}

/// `printerNow(printer)`: the app's own printer behind `printer` now, through every one that
/// follows another (a viewer inside a viewer). A print takes it when it starts, and keeps it to
/// its end.
pub(crate) fn printer_now(mut printer: Rc<dyn HostPrinter>) -> Rc<dyn HostPrinter> {
    while let Some(followed) = printer.followed() {
        printer = followed;
    }
    printer
}
