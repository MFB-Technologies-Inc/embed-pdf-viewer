//! What the vectors of `click-then-pick.test.ts` (`annotation-pick`) leave
//! open: the bytes a host keeps behind a picked file
//! (`{"$host": n, "$hostBytes": n}`, `epdf_kernel::bytes`), which the plugin
//! hands back whichever way the pick ends, and a host that asks for no file.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_geometry::Point;
use epdf_kernel::bytes::{Bytes, set_host_bytes_resolver, set_host_releaser};
use epdf_kernel::platform::{
    HostPlatform, PickFile, PickFileKind, PickFileRequest, PickedFile, SaveFile, Unwaited,
};
use epdf_kernel::rt::Resolver;
use epdf_kernel::{
    AppFunctions, Error, Kernel, KernelOptions, OpenOptions, OpenSource, Promise, rt,
};
use epdf_plugin_annotation::{ANNOTATION, AnnotationCapability, annotation_plugin};
use epdf_plugin_interaction::{INTERACTION, InteractionConfig, interaction_plugin};
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use serde_json::{Value, json};

/// The two tools that ask for a file after the click.
const TOOLS: [&str; 2] = ["stamp", "attachment"];

fn page() -> Value {
    json!({ "kind": "objectNumber", "objectNumber": 1 })
}

fn page_row() -> Value {
    let b = json!({ "x": 0, "y": 0, "width": 600, "height": 800 });
    json!({
        "index": 0, "ref": page(), "label": null,
        "size": { "width": 600, "height": 800 }, "rotation": 0, "userUnit": 1, "tabOrder": null,
        "pdfCropBox": { "left": 0, "bottom": 0, "right": 600, "top": 800 },
        "boxes": { "media": b, "crop": b, "bleed": b, "trim": b, "art": b },
    })
}

fn png() -> Vec<u8> {
    include_bytes!("../../../../tooling/engine-conformance/fixtures/tiny.png").to_vec()
}

/// A picked file whose bytes the host keeps as `n`.
fn kept(n: u32) -> PickedFile {
    PickedFile {
        name: "tiny.png".into(),
        content_type: "image/png".into(),
        bytes: json!({ "$host": n, "$hostBytes": n }),
    }
}

/// A host that asks for no file, as a native one whose app gave it no way.
struct AsksForNone;

impl HostPlatform for AsksForNone {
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
}

type Answer = Resolver<Option<PickedFile>>;

struct Rig {
    kernel: Kernel,
    fake: Rc<FakeEngine>,
    /// What the app's `pick_file` was asked, and how to answer it.
    asked: Rc<RefCell<Vec<(PickFileRequest, Answer)>>>,
    /// What the host was handed back.
    released: Rc<RefCell<Vec<u64>>>,
}

/// A document with an app that picks files. The host keeps the PNG as 7, no picture as 8, and
/// nothing it can read as anything else.
fn rig(tool: &str, app_picks: bool) -> Rig {
    rt::reset();
    set_host_bytes_resolver(Some(Rc::new(|n| match n {
        7 => Some(png()),
        8 => Some(b"a,b".to_vec()),
        _ => None,
    })));
    let released: Rc<RefCell<Vec<u64>>> = Rc::default();
    let log = released.clone();
    set_host_releaser(Some(Rc::new(move |value| {
        log.borrow_mut().extend(value["$host"].as_u64());
    })));
    let asked: Rc<RefCell<Vec<(PickFileRequest, Answer)>>> = Rc::default();
    let log = asked.clone();
    let pick_file: PickFile = Rc::new(move |request| {
        let (promise, answer) = Promise::pending();
        log.borrow_mut().push((request, answer));
        promise
    });
    let fake = FakeEngine::new(json!({ "documents": { "a": {
        "pages": [page_row()],
        "security": { "allows": "*" },
        "objectNumbers": [10001, 10002, 10003],
        "responses": [{ "path": "annotations.list", "value": { "annotations": [] } }],
    } } }));
    let kernel = Kernel::new(
        Rc::new(AsEngine(fake.clone())),
        vec![interaction_plugin(InteractionConfig::default()), annotation_plugin(None)],
        KernelOptions {
            platform: Some(Rc::new(AsksForNone)),
            app_functions: AppFunctions {
                pick_file: app_picks.then_some(pick_file),
                ..AppFunctions::default()
            },
            ..KernelOptions::default()
        },
    )
    .unwrap();
    let _ = kernel.start();
    rt::run_until_stalled();
    let input = json!({ "kind": "bytes", "id": "a", "bytes": { "$bytes": "" } });
    let _ = kernel.documents().open(OpenSource::Input(input), OpenOptions::default());
    rt::run_until_stalled();
    let rig = Rig { kernel, fake, asked, released };
    rig.activate(tool);
    rig
}

impl Rig {
    fn activate(&self, tool: &str) {
        self.kernel.capability(&INTERACTION, Some("a")).unwrap().activate_tool(tool).unwrap();
        rt::run_until_stalled();
    }

    fn annotations(&self) -> AnnotationCapability {
        self.kernel.capability(&ANNOTATION, Some("a")).unwrap()
    }

    fn click(&self) -> bool {
        self.annotations().place_at(1.0, Point { x: 300.0, y: 400.0 }, None, None)
    }

    /// Answer the only pick there was.
    fn answer(&self, file: Result<Option<PickedFile>, Error>) {
        let (_, answer) = self.asked.borrow_mut().remove(0);
        match file {
            Ok(file) => answer.resolve(file),
            Err(error) => answer.reject(error),
        }
        rt::run_until_stalled();
    }

    /// The creates the engine was asked for.
    fn creates(&self) -> Vec<Value> {
        self.fake
            .log_since(0)
            .iter()
            .filter(|call| call["path"] == "apply")
            .flat_map(|call| call["args"][0]["ops"].as_array().cloned().unwrap_or_default())
            .filter(|op| op["type"] == "annotations.create")
            .collect()
    }
}

/// The picked bytes are the plugin's own from here on: an undo and a redo read them long after.
#[test]
fn a_placed_file_is_read_and_handed_back_to_the_host() {
    for tool in TOOLS {
        let rig = rig(tool, true);
        assert!(rig.click(), "{tool}");
        {
            let asked = rig.asked.borrow();
            assert_eq!(asked.len(), 1, "{tool}: asked during the click, once");
            let request = &asked[0].0;
            assert_eq!(request.document_id.as_deref(), Some("a"));
            let kind = if tool == "stamp" { PickFileKind::STAMP } else { PickFileKind::ATTACHMENT };
            assert_eq!(request.kind, kind);
        }
        rig.answer(Ok(Some(kept(7))));
        let creates = rig.creates();
        assert_eq!(creates.len(), 1, "{tool}");
        let sent = rig.fake.log_since(0).iter().map(Value::to_string).collect::<String>();
        let Value::String(bytes) = &Bytes(png()).to_json()["$bytes"] else { unreachable!() };
        assert!(sent.contains(bytes.as_str()), "{tool}: the bytes themselves go to the engine");
        assert!(!sent.contains("$host"), "{tool}");
        assert_eq!(*rig.released.borrow(), [7], "{tool}");
    }
}

#[test]
fn a_file_nobody_places_is_handed_back_too() {
    let another_tool: fn(&Rig) = |rig| rig.activate("ink");
    let back_again: fn(&Rig) = |rig| {
        let tool = rig.asked.borrow()[0].0.tool.as_ref().expect("a tool").id.clone();
        rig.activate("ink");
        rig.activate(&tool);
    };
    let closed: fn(&Rig) = |rig| {
        let _ = rig.kernel.documents().close("a");
        rt::run_until_stalled();
    };
    let destroyed: fn(&Rig) = |rig| {
        let _ = rig.kernel.destroy();
        rt::run_until_stalled();
    };
    for tool in TOOLS {
        for (when, meanwhile) in [
            ("another tool", another_tool),
            ("this tool again", back_again),
            ("a closed document", closed),
            ("no viewer", destroyed),
        ] {
            let rig = rig(tool, true);
            assert!(rig.click());
            meanwhile(&rig);
            rig.answer(Ok(Some(kept(7))));
            assert_eq!(rig.creates().len(), 0, "{tool}, {when}");
            assert_eq!(*rig.released.borrow(), [7], "{tool}, {when}");
        }
    }
}

#[test]
fn a_file_that_cannot_be_placed_is_handed_back() {
    // No picture for a stamp, and bytes the host itself can't read for either tool.
    for (tool, host) in [("stamp", 8), ("stamp", 9), ("attachment", 9)] {
        let rig = rig(tool, true);
        assert!(rig.click());
        rig.answer(Ok(Some(kept(host))));
        assert_eq!(rig.creates().len(), 0, "{tool} {host}");
        assert_eq!(*rig.released.borrow(), [u64::from(host)], "{tool} {host}");
        // The next click works.
        assert!(rig.click());
        rig.answer(Ok(Some(kept(7))));
        assert_eq!(rig.creates().len(), 1, "{tool} {host}");
    }
}

/// A page that went while the user picked: the click was on nothing that is left.
#[test]
fn a_file_for_a_page_that_went_is_not_placed() {
    for tool in TOOLS {
        let rig = rig(tool, true);
        assert!(rig.click());
        rig.fake
            .emit(
                "a",
                &json!({
                    "type": "pages.deleted", "pages": [page()],
                    "layout": { "pageCount": 0, "pages": [], "labels": [] },
                    "origin": { "kind": "remote", "sessionId": "s2", "subject": null,
                        "at": "1970-01-01T00:00:00.000Z", "serverSequence": null },
                    "meta": { "affectedPages": [], "cacheDelta": null, "opId": "gone",
                        "undoable": true },
                }),
            )
            .unwrap();
        rt::run_until_stalled();
        assert_eq!(*rig.kernel.documents().list_pages(Some("a")), json!([]), "{tool}");
        rig.answer(Ok(Some(kept(7))));
        assert_eq!(rig.creates().len(), 0, "{tool}");
        assert_eq!(*rig.released.borrow(), [7], "{tool}");
    }
}

#[test]
fn no_file_and_a_failed_pick_place_nothing() {
    for tool in TOOLS {
        for answer in [Ok(None), Err(Error::new("the drive is offline"))] {
            let rig = rig(tool, true);
            assert!(rig.click());
            rig.answer(answer);
            assert!(rig.creates().is_empty() && rig.released.borrow().is_empty(), "{tool}");
        }
    }
}

/// `setFilePickerProvider` still goes first, and the bytes it gives are handed back as well.
#[test]
fn a_documents_own_provider_goes_before_the_apps_and_its_bytes_are_handed_back() {
    for tool in TOOLS {
        let rig = rig(tool, true);
        let calls = Rc::new(Cell::new(0));
        let count = calls.clone();
        let remove = rig.annotations().set_file_picker_provider(Some(Rc::new(move |_| {
            count.set(count.get() + 1);
            let data = json!({ "$host": 7, "$hostBytes": 7 });
            Promise::resolved(Some(json!({ "data": data, "name": "tiny.png" })))
        })));
        assert!(rig.click());
        rt::run_until_stalled();
        assert_eq!((calls.get(), rig.asked.borrow().len()), (1, 0), "{tool}");
        assert_eq!(rig.creates().len(), 1, "{tool}");
        assert_eq!(*rig.released.borrow(), [7], "{tool}");

        remove.call();
        assert!(rig.click());
        assert_eq!((calls.get(), rig.asked.borrow().len()), (1, 1), "{tool}");
    }
}

/// Rust only: a native app that gave the viewer no way to pick a file has tools that let the
/// click through, as before the viewer had a platform.
#[test]
fn a_click_goes_on_to_what_is_under_it_where_nobody_picks_files() {
    for tool in TOOLS {
        let rig = rig(tool, false);
        assert!(!rig.click(), "{tool}");
        let _off =
            rig.annotations().set_file_picker_provider(Some(Rc::new(|_| Promise::resolved(None))));
        assert!(rig.click(), "{tool}");
        rig.annotations().clear_file_picker_provider();
        assert!(!rig.click(), "{tool}");
    }
}
