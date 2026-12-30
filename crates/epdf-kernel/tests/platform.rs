//! What the viewer does outside itself (`packages/core/main/test/platform.test.ts`): the app's
//! own function when it gave one, the host's way otherwise, and always with an address the host
//! has checked. The rest of that file replays as vectors (`kernel/platform`).

use epdf_kernel::{
    AnyPlugin, AppFunction, AppFunctionName, AppFunctions, AppFunctionsFollower, Error,
    HostPlatform, Kernel, KernelOptions, OpenOptions, OpenSource, PLATFORM, Promise,
    bytes::Bytes,
    define,
    engine::{DocumentHandle, DocumentSecurity, Engine, EngineCall},
    plan::plan_plugins,
    platform::{
        Alert, OpenUri, PickFile, PickFileKind, PickFileOptions, PickFileRequest, PickedFile,
        PlatformCapability, PlatformFile, PlatformFunction, SaveFile, SaveFileKind, SaveOutcome,
        SavedFile, Unwaited,
    },
    plugin::ConnectFn,
    print::{HostPrinter, PrintSheet, StageOptions, StagedPrint},
    rt,
    store::Unsubscribe,
    token::Token,
    types::PluginScope,
};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    sync::LazyLock,
};

type Log = Rc<RefCell<Vec<String>>>;

struct Security;
impl DocumentSecurity for Security {
    fn allows(&self, _: &str) -> bool {
        true
    }
    fn allows_field(&self, _: &str, _: &Value) -> bool {
        true
    }
    fn allows_annotation_create(&self) -> bool {
        true
    }
    fn allows_annotation_mutation(&self, _: &str, _: &Value) -> bool {
        true
    }
    fn allows_annotation_group_assignment(&self, _: &str) -> bool {
        true
    }
    fn effective_scope(&self) -> Vec<String> {
        vec![]
    }
    fn identity(&self) -> Value {
        Value::Null
    }
    fn current(&self) -> Value {
        json!({ "locked": false })
    }
    fn password_prompt(&self) -> Value {
        json!({ "state": "none" })
    }
    fn unlock(&self, _: Value) -> EngineCall<Value> {
        Promise::resolved(self.current())
    }
}

struct Doc(String);
impl DocumentHandle for Doc {
    fn id(&self) -> String {
        self.0.clone()
    }
    fn capabilities(&self) -> Value {
        json!({})
    }
    fn security(&self) -> Rc<dyn DocumentSecurity> {
        Rc::new(Security)
    }
    fn has(&self, _: &str) -> bool {
        false
    }
    fn call(&self, path: &str, _: Option<u32>, _: Vec<Value>) -> EngineCall<Value> {
        Promise::resolved(match path {
            "pages.list" => json!({ "pageCount": 0, "pages": [], "labels": [] }),
            _ => Value::Null,
        })
    }
    fn page_index(&self, _: u32) -> Result<u32, Error> {
        Err(Error::engine("NotFound", "page"))
    }
    fn subscribe(&self, _: Rc<dyn Fn(&Value)>) -> Unsubscribe {
        Unsubscribe::noop()
    }
}

struct TestEngine;
impl Engine for TestEngine {
    fn open(&self, input: Value, _: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        let id = input["id"].as_str().unwrap_or("doc").to_owned();
        Promise::resolved(Rc::new(Doc(id)) as Rc<dyn DocumentHandle>)
    }
    fn destroy(&self) -> EngineCall<()> {
        Promise::resolved(())
    }
}

/// A host that opens only `https:` addresses, and completes a bare `www.` one, as a browser's
/// does. What it does is in its log.
struct Host {
    log: Log,
    /// Opens no address, saves and asks for no file and shows no message.
    does_nothing: bool,
    /// What opening an address and showing a message fail with.
    failure: Option<Error>,
    /// What both answer in place of being done at once.
    running: Option<Promise<()>>,
}

impl Host {
    fn new(log: &Log) -> Self {
        Host { log: log.clone(), does_nothing: false, failure: None, running: None }
    }

    fn does(&self, what: String) -> Option<Unwaited> {
        if let Some(failure) = &self.failure {
            return Some(Err(failure.clone()));
        }
        if self.does_nothing {
            return None;
        }
        self.log.borrow_mut().push(what);
        Some(Ok(self.running.clone()))
    }
}

impl HostPlatform for Host {
    fn address_of(&self, uri: &str) -> Option<String> {
        if uri.starts_with("www.") {
            return Some(format!("https://{uri}"));
        }
        uri.starts_with("https:").then(|| uri.to_owned())
    }
    fn open_uri(&self, address: &str) -> Option<Unwaited> {
        self.does(format!("host opens {address}"))
    }
    fn save_file(&self) -> Option<SaveFile> {
        let log = self.log.clone();
        (!self.does_nothing).then(|| -> SaveFile {
            Rc::new(move |file, _| {
                log.borrow_mut().push(format!("host saves {}", file.name));
                Promise::resolved(())
            })
        })
    }
    fn pick_file(&self, request: PickFileRequest) -> Option<Promise<Option<PickedFile>>> {
        self.log.borrow_mut().push(format!("host asked for a {}", request.kind.as_str()));
        (!self.does_nothing).then(|| Promise::resolved(Some(file("contract.pdf"))))
    }
    fn alert(&self, message: &str, title: Option<&str>) -> Option<Unwaited> {
        self.does(format!("host shows {message} ({title:?})"))
    }
}

fn file(name: &str) -> PlatformFile {
    PlatformFile {
        name: name.into(),
        content_type: "application/pdf".into(),
        bytes: Bytes(b"%PDF".to_vec()).to_json(),
    }
}

struct Rig {
    kernel: Kernel,
    log: Log,
    reports: Rc<RefCell<Vec<Error>>>,
}

fn rig_with(host: impl FnOnce(&Log) -> Option<Host>, functions: AppFunctions) -> Rig {
    rt::reset();
    let log = Log::default();
    let reports: Rc<RefCell<Vec<Error>>> = Rc::default();
    let reported = reports.clone();
    let options = KernelOptions {
        report: Some(Rc::new(move |error| reported.borrow_mut().push(error.clone()))),
        platform: host(&log).map(|host| Rc::new(host) as Rc<dyn HostPlatform>),
        app_functions: functions,
        ..KernelOptions::default()
    };
    let kernel = Kernel::new(Rc::new(TestEngine), vec![], options).unwrap();
    Rig { kernel, log, reports }
}

fn boot(functions: AppFunctions) -> Rig {
    rig_with(|log| Some(Host::new(log)), functions)
}

fn run<T: Clone + 'static>(promise: Promise<T>) -> Result<T, Error> {
    rt::run_until_stalled();
    promise.peek().expect("it settles")
}

fn take(log: &Log) -> Vec<String> {
    std::mem::take(&mut *log.borrow_mut())
}

/// `(settings changes heard, its subscription)`.
fn count_changes(kernel: &Kernel) -> (Rc<Cell<usize>>, Unsubscribe) {
    let changed = Rc::new(Cell::new(0));
    let count = changed.clone();
    let off = kernel.on_settings_changed().on(move |_| {
        count.set(count.get() + 1);
        Ok(())
    });
    (changed, off)
}

fn logs_uri(log: &Log, name: impl std::fmt::Display) -> OpenUri {
    let (log, name) = (log.clone(), name.to_string());
    Rc::new(move |uri, context| {
        let document = context.document_id.as_deref().unwrap_or("none");
        log.borrow_mut().push(format!("{name} {uri} from {document}"));
        Ok(None)
    })
}

// ── functions that follow props ───────────────────────────────────────────────

// ts: packages/core/main/test/platform.test.ts:512
#[test]
fn are_one_function_for_as_long_as_the_viewer_lives_which_calls_the_latest_one_given() {
    let Rig { kernel, log, .. } = boot(AppFunctions::default());
    let follower = AppFunctionsFollower::default();
    let (changed, _off) = count_changes(&kernel);
    for count in 0..100 {
        let given = AppFunctions { open_uri: Some(logs_uri(&log, count)), ..Default::default() };
        kernel.set_app_functions(&follower.follow(given));
    }

    assert_eq!(changed.get(), 1);
    kernel.capability(&PLATFORM, None).unwrap().open_uri("https://a.test");
    assert_eq!(take(&log), ["99 https://a.test from none"]);
}

fn is_none(functions: &AppFunctions) -> bool {
    let AppFunctions { open_uri, save_file, pick_file, alert, printer, fetch } = functions;
    open_uri.is_none()
        && save_file.is_none()
        && pick_file.is_none()
        && alert.is_none()
        && printer.is_none()
        && fetch.is_none()
}

// ts: packages/core/main/test/platform.test.ts:530
#[test]
fn are_none_when_a_prop_is_left_out_or_null_and_the_same_function_when_it_comes_back() {
    let follower = AppFunctionsFollower::default();
    let follow = |open_uri: OpenUri| {
        let given = AppFunctions { open_uri: Some(open_uri), ..Default::default() };
        follower.follow(given).open_uri.expect("a function")
    };

    let given = follow(Rc::new(|_, _| Ok(None)));
    assert!(is_none(&follower.follow(AppFunctions::default())));
    assert!(Rc::ptr_eq(&follow(Rc::new(|_, _| Ok(None))), &given));
}

// ts: packages/core/main/test/platform.test.ts:558
#[test]
fn save_a_file_with_the_latest_save_file_given() {
    let Rig { kernel, log, .. } = boot(AppFunctions::default());
    let follower = AppFunctionsFollower::default();
    for count in [1, 2] {
        let log = log.clone();
        let save_file: SaveFile = Rc::new(move |file, _| {
            log.borrow_mut().push(format!("{count} {}", file.name));
            Promise::resolved(())
        });
        let given = AppFunctions { save_file: Some(save_file), ..Default::default() };
        kernel.set_app_functions(&follower.follow(given));
    }
    let platform = kernel.capability(&PLATFORM, None).unwrap();
    assert_eq!(run(platform.save_file(file("a.pdf"), SaveFileKind::PAGES)), Ok(SaveOutcome::Saved));
    assert_eq!(take(&log), ["2 a.pdf"]);
}

// ts: packages/core/main/test/platform.test.ts:571
#[test]
fn are_null_in_the_viewers_defaults() {
    let Rig { kernel, .. } = boot(AppFunctions::default());
    let settings = kernel.get_settings();
    for name in ["openUri", "saveFile", "pickFile", "alert", "printer", "fetch"] {
        assert_eq!(settings.get(name), Some(&Value::Null), "{name}");
    }
    assert!(is_none(&kernel.app_functions()));
}

/// A printer as an app writes it inline: a new object at every render.
struct Inline {
    log: Log,
    name: String,
    needs_tap: bool,
    prints_pdf: bool,
}

struct Staged;
impl StagedPrint for Staged {
    fn print(&self) -> Promise<()> {
        Promise::resolved(())
    }
    fn dispose(&self) {}
}

impl HostPrinter for Inline {
    fn needs_tap(&self) -> bool {
        self.needs_tap
    }
    fn stage(&self, _: Vec<PrintSheet>, _: StageOptions) -> Promise<Rc<dyn StagedPrint>> {
        self.log.borrow_mut().push(self.name.clone());
        Promise::resolved(Rc::new(Staged))
    }
    fn prints_pdf(&self) -> bool {
        self.prints_pdf
    }
    fn stage_pdf(&self, _: Value, _: StageOptions) -> Promise<Rc<dyn StagedPrint>> {
        self.log.borrow_mut().push("pdf".into());
        Promise::resolved(Rc::new(Staged))
    }
}

fn inline(log: &Log, name: impl std::fmt::Display) -> Inline {
    Inline { log: log.clone(), name: name.to_string(), needs_tap: false, prints_pdf: false }
}

fn contract() -> StageOptions {
    StageOptions { name: "Contract".into(), signal: None }
}

fn follow_printer(follower: &AppFunctionsFollower, printer: Inline) -> Rc<dyn HostPrinter> {
    let given = AppFunctions { printer: Some(Rc::new(printer)), ..Default::default() };
    follower.follow(given).printer.expect("a printer")
}

// ts: packages/core/main/test/platform.test.ts:585
#[test]
fn is_one_printer_while_it_can_do_the_same_which_prints_with_the_latest_one_given() {
    let Rig { kernel, log, .. } = boot(AppFunctions::default());
    let follower = AppFunctionsFollower::default();
    let (changed, _off) = count_changes(&kernel);
    for count in 0..100 {
        let printer = follow_printer(&follower, inline(&log, count));
        kernel.set_app_functions(&AppFunctions { printer: Some(printer), ..Default::default() });
    }

    assert_eq!(changed.get(), 1);
    let printer = kernel.app_functions().printer.expect("the app's printer");
    run(printer.stage(vec![], contract())).unwrap_or_else(|error| panic!("{error}"));
    assert_eq!(take(&log), ["99"]);
}

// ts: packages/core/main/test/platform.test.ts:600
#[test]
fn is_another_one_once_it_can_do_something_else_and_the_old_one_still_works() {
    let follower = AppFunctionsFollower::default();
    let log = Log::default();
    let pictures = follow_printer(&follower, inline(&log, "pictures"));
    let pdf = follow_printer(&follower, Inline { prints_pdf: true, ..inline(&log, "both") });
    let on_a_tap = follow_printer(&follower, Inline { needs_tap: true, ..inline(&log, "tap") });

    assert!(!pictures.prints_pdf());
    assert!(!std::ptr::addr_eq(Rc::as_ptr(&pdf), Rc::as_ptr(&pictures)));
    assert!(on_a_tap.needs_tap());
    assert!(!on_a_tap.prints_pdf());
    let staged = run(pdf.stage_pdf(Value::Null, contract()));
    assert!(staged.is_ok());
    let staged = run(pictures.stage(vec![], contract()));
    assert!(staged.is_ok());
    assert_eq!(take(&log), ["pdf", "pictures"]);
}

// ── settings that hold a function ─────────────────────────────────────────────

// ts: packages/core/main/test/settings.test.ts:62
#[test]
fn takes_an_object_with_a_function_of_its_own_whole_by_its_type() {
    let Rig { kernel, log, .. } = boot(AppFunctions::default());
    for name in ["openUri", "saveFile", "pickFile", "alert", "printer", "fetch"] {
        kernel.update_settings(&json!({ name: { "needsTap": true, "label": "fast" } }));
        kernel.update_settings(&json!({ name: { "label": "slow" } }));
        assert_eq!(kernel.get_settings()[name], json!({ "label": "slow" }), "{name}");
    }

    let first: Rc<dyn HostPrinter> = Rc::new(inline(&log, "first"));
    let second: Rc<dyn HostPrinter> = Rc::new(inline(&log, "second"));
    let of = |printer: &Rc<dyn HostPrinter>| {
        kernel.app_function_setting(&AppFunction::Printer(printer.clone()))
    };
    assert_eq!(of(&first), of(&first));
    assert_ne!(of(&first), of(&second));
}

/// The table behind the settings holds a function only while a setting names it, now or among
/// the registered ones.
#[test]
fn lets_go_of_a_function_once_no_setting_names_it() {
    let log = Log::default();
    let registered = logs_uri(&log, "registered");
    let rig = boot(AppFunctions { open_uri: Some(registered.clone()), ..AppFunctions::default() });
    let next = logs_uri(&log, "next");
    let function = AppFunction::OpenUri(next.clone());
    rig.kernel.set_app_function(AppFunctionName::OpenUri, Some(function));
    let platform = rig.kernel.capability(&PLATFORM, None).unwrap();
    platform.open_uri("https://a.test");
    assert_eq!(take(&log), ["next https://a.test from none"]);
    assert_eq!((Rc::strong_count(&registered), Rc::strong_count(&next)), (2, 2));

    rig.kernel.reset_settings();
    assert_eq!((Rc::strong_count(&registered), Rc::strong_count(&next)), (2, 1));
    platform.open_uri("https://a.test");
    assert_eq!(take(&log), ["registered https://a.test from none"]);

    rig.kernel.set_app_functions(&AppFunctions::default());
    platform.open_uri("https://a.test");
    assert_eq!(take(&log), Vec::<String>::new());
    assert_eq!(take(&rig.log), ["host opens https://a.test"]);
}

// ── a plugin ──────────────────────────────────────────────────────────────────

static WEBSITE: LazyLock<Token<()>> = LazyLock::new(|| Token::new("website"));

/// A document plugin that opens an address as it connects.
fn website(declare: &str) -> AnyPlugin {
    let plugin = define::<(), ()>("website").document_scoped().initial_state(|| ());
    let plugin = match declare {
        "requires" => plugin.requires(PLATFORM.any()),
        "optional" => plugin.optional(PLATFORM.any()),
        _ => plugin,
    };
    plugin
        .create(&WEBSITE, |cx| {
            let connect: ConnectFn = Rc::new(move || {
                cx.get(&PLATFORM)?.open_uri("https://a.test");
                Ok(())
            });
            Ok(((), Some(connect)))
        })
        .build()
}

// ts: packages/core/main/test/platform.test.ts:632
#[test]
fn resolves_the_platform_for_its_own_document() {
    for declare in ["nothing", "requires", "optional"] {
        rt::reset();
        let log = Log::default();
        let host = Host::new(&log);
        let options = KernelOptions {
            report: Some(Rc::new(|error| panic!("{error}"))),
            platform: Some(Rc::new(host)),
            app_functions: AppFunctions {
                open_uri: Some(logs_uri(&log, "app")),
                ..Default::default()
            },
            ..KernelOptions::default()
        };
        let kernel = Kernel::new(Rc::new(TestEngine), vec![website(declare)], options)
            .unwrap_or_else(|error| panic!("{declare}: {error}"));
        run(kernel.start()).unwrap();
        let source = OpenSource::Input(json!({ "id": "a" }));
        run(kernel.documents().open(source, OpenOptions::default())).unwrap();
        assert_eq!(take(&log), ["app https://a.test from a"], "{declare}");
    }
}

// ts: packages/core/main/test/plan-validation.test.ts:53
#[test]
fn has_the_built_in_tokens_without_a_plugin_for_them() {
    for token in [epdf_kernel::DOCUMENTS.any(), PLATFORM.any()] {
        let plugin = define::<(), ()>("a").requires(token).initial_state(|| ()).build();
        let plan = plan_plugins(&[plugin]).unwrap_or_else(|error| panic!("{error}"));
        assert_eq!(plan.scope_of(token), PluginScope::Workspace);
        assert!(plan.provider_of(token).is_none());
    }
}

// ── what a host can leave out ─────────────────────────────────────────────────

#[test]
fn asks_each_document_for_one_view_and_names_no_document_for_what_is_the_viewers() {
    let log = Log::default();
    let (saves, asks) = (log.clone(), log.clone());
    let save_file: SaveFile = Rc::new(move |_, context| {
        saves.borrow_mut().push(format!("{} {:?}", context.kind.as_str(), context.document_id));
        Promise::resolved(())
    });
    let pick_file: PickFile = Rc::new(move |request| {
        asks.borrow_mut().push(format!("{} {:?}", request.kind.as_str(), request.document_id));
        Promise::resolved(None)
    });
    let functions = AppFunctions {
        save_file: Some(save_file),
        pick_file: Some(pick_file),
        ..AppFunctions::default()
    };
    let Rig { kernel, .. } = boot(functions);
    let first = kernel.capability_any(PLATFORM.any(), Some("a")).unwrap();
    let again = kernel.capability_any(PLATFORM.any(), Some("a")).unwrap();
    assert!(Rc::ptr_eq(&first, &again));

    let platform = kernel.capability(&PLATFORM, Some("a")).unwrap();
    for kind in [SaveFileKind::ATTACHMENT, SaveFileKind::SIGNATURE, SaveFileKind::STAMP_LIBRARY] {
        run(platform.save_file(file("a.pdf"), kind)).unwrap();
    }
    for kind in [PickFileKind::STAMP, PickFileKind::SIGNATURE, PickFileKind::DOCUMENT] {
        assert_eq!(run(platform.pick_file(PickFileOptions::of(kind))), Ok(None));
    }
    assert_eq!(
        take(&log),
        [
            r#"attachment Some("a")"#,
            "signature None",
            "stamp-library None",
            r#"stamp Some("a")"#,
            "signature None",
            "document None",
        ]
    );
}

#[test]
fn a_host_that_can_do_none_of_it_opens_nothing_and_refuses_a_file() {
    let rig = rig_with(
        |log| Some(Host { does_nothing: true, ..Host::new(log) }),
        AppFunctions::default(),
    );
    let platform = rig.kernel.capability(&PLATFORM, None).unwrap();
    assert_eq!(platform.address_of("www.acme.com").as_deref(), Some("https://www.acme.com"));
    assert!(!platform.open_uri("www.acme.com"));
    assert!(!platform.alert("Hello", None), "the host shows none");
    refuses_files(&rig.kernel);
    rt::run_until_stalled();
    assert!(rig.reports.borrow().is_empty());
}

fn refuses_files(kernel: &Kernel) {
    let platform = kernel.capability(&PLATFORM, None).unwrap();
    let error = run(platform.save_file(file("a.pdf"), SaveFileKind::PAGES)).unwrap_err();
    assert_eq!(error.plugin_code(), Some("unsupported"));
    assert_eq!(
        error.message,
        "nobody saves files: pass createKernel({ platform }), such as browserPlatform() from @embedpdf/web, or a saveFile"
    );
    let error = run(platform.pick_file(PickFileOptions::of(PickFileKind::STAMP))).unwrap_err();
    assert_eq!(error.plugin_code(), Some("unsupported"));
    assert_eq!(
        error.message,
        "nobody picks files: pass createKernel({ platform }), such as browserPlatform() from @embedpdf/web, or a pickFile"
    );
}

/// Rust only: a host whose app sets things under other names says which, in place of the kernel's
/// advice for a JavaScript app.
#[test]
fn a_host_says_in_its_own_words_that_nobody_does_something() {
    struct InItsWords;
    impl HostPlatform for InItsWords {
        fn address_of(&self, _: &str) -> Option<String> {
            None
        }
        fn open_uri(&self, _: &str) -> Option<Unwaited> {
            None
        }
        fn save_file(&self) -> Option<SaveFile> {
            None
        }
        fn pick_file(&self, _: PickFileRequest) -> Option<Promise<Option<PickedFile>>> {
            None
        }
        fn alert(&self, _: &str, _: Option<&str>) -> Option<Unwaited> {
            None
        }
        fn nobody_does(&self, function: PlatformFunction) -> Option<String> {
            Some(format!("set {function:?} on the viewer"))
        }
    }
    rt::reset();
    let options = KernelOptions { platform: Some(Rc::new(InItsWords)), ..KernelOptions::default() };
    let kernel = Kernel::new(Rc::new(TestEngine), vec![], options).unwrap();
    let platform = kernel.capability(&PLATFORM, None).unwrap();
    let saving = run(platform.save_file(file("a.pdf"), SaveFileKind::PAGES)).unwrap_err();
    let picking = run(platform.pick_file(PickFileOptions::of(PickFileKind::STAMP))).unwrap_err();
    for (error, text) in
        [(saving, "set SaveFile on the viewer"), (picking, "set PickFile on the viewer")]
    {
        assert_eq!((error.plugin_code(), error.message.as_str()), (Some("unsupported"), text));
    }
}

#[test]
fn without_a_host_no_address_opens_and_the_apps_functions_do_the_rest() {
    let log = Log::default();
    let rig = rig_with(
        |_| None,
        AppFunctions { open_uri: Some(logs_uri(&log, "app")), ..AppFunctions::default() },
    );
    let platform = rig.kernel.capability(&PLATFORM, None).unwrap();
    assert_eq!(platform.address_of("https://a.test"), None);
    assert!(!platform.open_uri("https://a.test"));
    // As in the TypeScript, a message without a host is nobody's concern.
    assert!(platform.alert("Hello", None));
    refuses_files(&rig.kernel);
    assert!(take(&log).is_empty());

    let shows = log.clone();
    let alert: Alert = Rc::new(move |message, context| {
        shows.borrow_mut().push(format!("app shows {message} ({:?})", context.title));
        Ok(None)
    });
    rig.kernel.set_app_functions(&AppFunctions { alert: Some(alert), ..Default::default() });
    assert!(platform.alert("Hello", Some("Contract")));
    assert_eq!(take(&log), [r#"app shows Hello (Some("Contract"))"#]);
    assert!(platform.is_replaced(PlatformFunction::Alert));
    assert!(!platform.is_replaced(PlatformFunction::OpenUri));
}

/// What `open_uri` and `alert` fail with goes to the report, whoever fails and whenever.
#[test]
fn reports_what_the_host_or_the_app_fails_with() {
    let blocked = Error::new("blocked");
    let failure = blocked.clone();
    let rig = rig_with(
        |log| Some(Host { failure: Some(failure), ..Host::new(log) }),
        AppFunctions::default(),
    );
    let platform = rig.kernel.capability(&PLATFORM, None).unwrap();
    let expect_reports = |who: &str| {
        assert!(platform.open_uri("https://a.test"), "{who}: it was asked to open it");
        assert!(platform.alert("Hello", None), "{who}: it was asked to show it");
        rt::run_until_stalled();
        let reports = std::mem::take(&mut *rig.reports.borrow_mut());
        let messages: Vec<_> = reports.iter().map(|error| error.message.as_str()).collect();
        assert_eq!(messages, ["openUri failed", "alert failed"], "{who}");
        for error in &reports {
            assert_eq!(error.plugin_code(), Some("operation-failed"), "{who}");
            assert_eq!(error.member("capability"), Some(&json!("platform")), "{who}");
            assert_eq!(error.member("cause"), Some(&blocked.to_canonical()), "{who}");
        }
    };
    expect_reports("the host");

    let (thrown, shown) = (blocked.clone(), blocked.clone());
    rig.kernel.set_app_functions(&AppFunctions {
        open_uri: Some(Rc::new(move |_, _| Err(thrown.clone()))),
        alert: Some(Rc::new(move |_, _| Err(shown.clone()))),
        ..Default::default()
    });
    expect_reports("a function that throws");

    let (rejected, unseen) = (blocked.clone(), blocked.clone());
    rig.kernel.set_app_functions(&AppFunctions {
        open_uri: Some(Rc::new(move |_, _| Ok(Some(Promise::rejected(rejected.clone()))))),
        alert: Some(Rc::new(move |_, _| Ok(Some(Promise::rejected(unseen.clone()))))),
        ..Default::default()
    });
    expect_reports("a promise that rejects");
}

/// A host that learns later that it failed is reported then, and has done it until then.
#[test]
fn reports_an_address_the_host_fails_to_open_later() {
    fails_later("openUri failed", |platform| {
        assert!(platform.open_uri("https://a.test"));
    });
}

#[test]
fn reports_a_message_the_host_fails_to_show_later() {
    fails_later("alert failed", |platform| assert!(platform.alert("Hello", None)));
}

fn fails_later(message: &str, call: impl FnOnce(&PlatformCapability)) {
    let (running, resolver) = Promise::pending();
    let host = |log: &Log| Some(Host { running: Some(running), ..Host::new(log) });
    let rig = rig_with(host, AppFunctions::default());
    call(&rig.kernel.capability(&PLATFORM, None).unwrap());
    rt::run_until_stalled();
    assert_eq!(take(&rig.log).len(), 1);
    assert!(rig.reports.borrow().is_empty());

    let blocked = Error::new("blocked");
    resolver.reject(blocked.clone());
    rt::run_until_stalled();
    let reports = rig.reports.borrow();
    assert_eq!(reports.len(), 1, "{reports:?}");
    assert_eq!(reports[0].message, message);
    assert_eq!(reports[0].plugin_code(), Some("operation-failed"));
    assert_eq!(reports[0].member("cause"), Some(&blocked.to_canonical()));
}

// ── one function at a time ────────────────────────────────────────────────────

#[test]
fn gives_and_takes_one_function_and_keeps_the_others() {
    let Rig { kernel, log, reports } = boot(AppFunctions::default());
    let alert: Alert = Rc::new(|_, _| Ok(None));
    kernel.set_app_function(AppFunctionName::Alert, Some(AppFunction::Alert(alert)));
    let function = AppFunction::OpenUri(logs_uri(&log, "app"));
    kernel.set_app_function(AppFunctionName::OpenUri, Some(function));
    // Another write lets go of nothing that is set.
    kernel.update_settings(&json!({ "accent": "#ff0000" }));
    let platform = kernel.capability(&PLATFORM, None).unwrap();
    platform.open_uri("https://a.test");
    assert_eq!(take(&log), ["app https://a.test from none"]);

    kernel.set_app_function(AppFunctionName::OpenUri, None);
    platform.open_uri("https://a.test");
    assert_eq!(take(&log), ["host opens https://a.test"]);
    assert!(platform.is_replaced(PlatformFunction::Alert));
    assert!(reports.borrow().is_empty());
}

#[test]
fn reports_a_function_that_goes_in_another_setting() {
    let Rig { kernel, log, reports } = boot(AppFunctions::default());
    let function = AppFunction::OpenUri(logs_uri(&log, "app"));
    kernel.set_app_function(AppFunctionName::Alert, Some(function));
    assert!(is_none(&kernel.app_functions()));
    let reports = reports.borrow();
    assert_eq!(reports.len(), 1);
    assert_eq!(reports[0].plugin_code(), Some("invalid-input"));
    assert_eq!(reports[0].message, "openUri is no function for alert");
}

/// A function that takes itself out of the settings while it runs: `next` is what it leaves.
/// What it captured lives until it returns.
fn changes_itself(next: fn(&Log) -> Option<AppFunction>) -> Vec<String> {
    let Rig { kernel, log, reports } = boot(AppFunctions::default());
    let kernel = Rc::new(kernel);
    let (inside, seen) = (Rc::downgrade(&kernel), log.clone());
    let captured = Rc::new("captured".to_owned());
    let alive = Rc::downgrade(&captured);
    let open_uri: OpenUri = Rc::new(move |uri, _| {
        let kernel = inside.upgrade().expect("the kernel");
        kernel.set_app_function(AppFunctionName::OpenUri, next(&seen));
        seen.borrow_mut().push(format!("first {uri} {captured}"));
        Ok(None)
    });
    kernel.set_app_function(AppFunctionName::OpenUri, Some(AppFunction::OpenUri(open_uri)));
    let platform = kernel.capability(&PLATFORM, None).unwrap();
    assert!(platform.open_uri("https://a.test"));
    assert!(alive.upgrade().is_none(), "nothing keeps it once it returned");
    assert!(platform.open_uri("https://b.test"));
    assert!(reports.borrow().is_empty());
    take(&log)
}

#[test]
fn a_function_can_replace_itself_while_it_runs() {
    let log = changes_itself(|log| Some(AppFunction::OpenUri(logs_uri(log, "next"))));
    assert_eq!(log, ["first https://a.test captured", "next https://b.test from none"]);
}

#[test]
fn a_function_can_remove_itself_while_it_runs() {
    let log = changes_itself(|_| None);
    assert_eq!(log, ["first https://a.test captured", "host opens https://b.test"]);
}

#[test]
fn a_dialog_the_user_closes_is_cancelled_and_any_other_error_is_a_failure() {
    let error = Rc::new(RefCell::new(Error::abort(None)));
    let (saving, picking) = (error.clone(), error.clone());
    let save_file: SaveFile =
        Rc::new(move |_: SavedFile, _| Promise::rejected(saving.borrow().clone()));
    let pick_file: PickFile = Rc::new(move |_| Promise::rejected(picking.borrow().clone()));
    let Rig { kernel, .. } = boot(AppFunctions {
        save_file: Some(save_file),
        pick_file: Some(pick_file),
        ..AppFunctions::default()
    });
    let platform = kernel.capability(&PLATFORM, None).unwrap();
    let save = || run(platform.save_file(file("a.pdf"), SaveFileKind::PAGES));
    let pick = || run(platform.pick_file(PickFileOptions::of(PickFileKind::STAMP)));
    assert_eq!(save(), Ok(SaveOutcome::Cancelled));
    assert_eq!(pick(), Ok(None));

    *error.borrow_mut() = Error::new("the disk is full");
    for failure in [save().unwrap_err(), pick().unwrap_err()] {
        assert_eq!(failure.plugin_code(), Some("operation-failed"));
        assert_eq!(failure.message, "the disk is full");
    }
}

/// Rust only: a caller that has something else to do when nobody picks files learns so at once. A
/// kernel without a host refuses, as the TypeScript's does.
#[test]
fn says_at_once_when_the_host_asks_for_no_file() {
    let ask = |rig: &Rig| {
        let platform = rig.kernel.capability(&PLATFORM, None).unwrap();
        platform.ask_for_file(PickFileOptions::of(PickFileKind::STAMP))
    };
    let nobody = rig_with(
        |log| Some(Host { does_nothing: true, ..Host::new(log) }),
        AppFunctions::default(),
    );
    assert!(ask(&nobody).is_none());
    assert_eq!(take(&nobody.log), ["host asked for a stamp"]);

    let somebody = boot(AppFunctions::default());
    let picked = run(ask(&somebody).expect("a pick")).unwrap();
    assert_eq!(picked.map(|file| file.name).as_deref(), Some("contract.pdf"));

    let hostless = rig_with(|_| None, AppFunctions::default());
    let refused = run(ask(&hostless).expect("an answer")).unwrap_err();
    assert_eq!(refused.plugin_code(), Some("unsupported"));
}
