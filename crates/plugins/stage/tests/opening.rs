//! Where a document that opens may move the view: its page counts only while
//! neither the app nor the user chose one. `opening-page.integration.test.ts`
//! and `navigation/in-view.test.ts`, with what the vectors don't look at: two
//! stages on one document, a document that asks before anything shows, and a
//! user who scrolls.

use std::cell::RefCell;
use std::rc::Rc;

use epdf_geometry::{Rect, Size};
use epdf_kernel::geometry::PageRef;
use epdf_kernel::{KernelOptions, Token, rt};
use epdf_plugin_actions::{
    ACTIONS, ActionNodeStatus, ActionOrigin, ActionsCapability, ActionsConfig, StartedBy,
    StartedView, actions_plugin,
};
use epdf_plugin_stage::*;
use plugin_conformance::test_kernel::{Reply, TestKernel, TestSpec};
use serde_json::{Value, json};

const PAGES: u32 = 6;
const VIEWPORT: Size = Size { width: 800.0, height: 600.0 };
const SPOT: Rect = Rect { x: 50.0, y: 700.0, width: 200.0, height: 20.0 };

/// The ref of the page at `index`.
fn at(index: u32) -> PageRef {
    PageRef::new(index + 3)
}

/// `/OpenAction [page 3 /XYZ ...]`.
fn opens_on_page_3() -> Value {
    json!({ "nameTreeScripts": [], "openAction": null, "openDestination": {
        "kind": "xyz", "page": at(2).to_json(), "left": 0, "top": 0, "zoom": 1 } })
}

fn opens_anywhere() -> Value {
    json!({ "nameTreeScripts": [], "openAction": null, "openDestination": null })
}

struct Booted {
    kernel: TestKernel,
    stage: StageCapability,
    actions: ActionsCapability,
}

fn sidebar() -> Token<StageCapability> {
    thread_local!(static TOKEN: Token<StageCapability> = Token::new("sidebar"));
    TOKEN.with(Clone::clone)
}

/// A document of six pages with `document_actions`, on the main lens and a
/// sidebar's.
fn boot(document_actions: Value) -> Booted {
    let pages: Vec<Value> = (0..PAGES)
        .map(|index| {
            json!({ "index": index, "ref": at(index).to_json(), "label": null,
                "size": { "width": 612, "height": 792 }, "rotation": 0, "userUnit": 1 })
        })
        .collect();
    let spec = TestSpec::new(json!({ "documents": {
        "a": { "id": "a", "security": { "allows": "*" }, "pages": pages } } }))
    .respond("actions.get", move |_| Ok(Reply::value(document_actions.clone())));
    let lens = StagePluginOptions {
        id: Some("sidebar".into()),
        token: Some(sidebar()),
        ..Default::default()
    };
    let kernel = TestKernel::open_with(
        vec![
            actions_plugin(ActionsConfig::default()),
            stage_plugin(Default::default()),
            stage_plugin(lens),
        ],
        spec,
        KernelOptions::default(),
    )
    .expect("kernel");
    let stage = kernel.capability(&STAGE).expect("stage");
    let actions = kernel.capability(&ACTIONS).expect("actions");
    Booted { kernel, stage, actions }
}

impl Booted {
    fn show(&self) {
        self.stage.set_viewport_size(VIEWPORT).expect("viewport");
    }

    /// What a script of the document asks for as the document opens.
    fn opening_script_goes_to(&self, page_index: f64) {
        self.actions
            .surface_script_result(
                &serde_json::from_value(json!({
                    "uiEffects": [{ "type": "goToPage", "pageIndex": page_index }],
                    "diagnostics": [], "origin": "lifecycle", "view": "opening",
                    "phase": "user", "realm": "document",
                }))
                .expect("a script's result"),
            )
            .expect("surfaced");
    }
}

fn opening() -> StartedBy {
    StartedBy { view: Some(StartedView::Opening), ..StartedBy::origin(ActionOrigin::Lifecycle) }
}

fn stays() -> StartedBy {
    StartedBy { view: Some(StartedView::Stays), ..opening() }
}

fn instant() -> Option<GoToOptions> {
    Some(GoToOptions::behavior(ScrollBehaviorKind::Instant))
}

fn spot() -> Option<RevealOptions> {
    Some(RevealOptions { rect: Some(SPOT), ..Default::default() })
}

// ts: packages/plugin/stage/test/opening-page.integration.test.ts:131
#[test]
fn shows_a_spot_it_asks_for_as_it_opens_until_the_app_or_the_user_chose_a_place() {
    let b = boot(opens_anywhere());
    // Before the first view too: it is where the view starts.
    assert!(b.stage.reveal_for(&opening(), at(1), spot()));
    b.show();
    assert_eq!(b.stage.get_current_page_index(), 1);
    assert!(b.stage.reveal_for(&opening(), at(2), spot()));
    assert_eq!(b.stage.get_current_page_index(), 2);
    b.stage.go_to_page(4usize, instant());
    assert!(!b.stage.may_move_view(&opening()));
    assert!(!b.stage.reveal_for(&opening(), at(1), spot()));
    assert!(!b.stage.reveal_for(&stays(), at(1), spot()));
    assert_eq!(b.stage.get_current_page_index(), 4);
    // What the user started moves the view whatever was chosen.
    assert!(b.stage.reveal_for(&StartedBy::origin(ActionOrigin::User), at(1), spot()));
    assert_eq!(b.stage.get_current_page_index(), 1);
}

/// What runs by itself later never moves the view, chosen or not.
#[test]
fn a_script_that_must_leave_the_view_leaves_it_before_anyone_chose() {
    let b = boot(opens_anywhere());
    assert!(!b.stage.may_move_view(&stays()));
    assert!(!b.stage.reveal_for(&stays(), at(3), spot()));
    b.show();
    assert_eq!(b.stage.get_current_page_index(), 0);
    assert!(b.stage.may_move_view(&opening()), "a refusal chooses nothing");
}

/// The page a loading document asks for waits for the first view, and an
/// app's page wins over it whichever came first.
#[test]
fn a_page_the_app_went_to_while_it_loads_wins_whichever_came_first() {
    for document_first in [true, false] {
        let b = boot(opens_anywhere());
        if document_first {
            b.opening_script_goes_to(3.0);
        }
        b.stage.go_to_page(5usize, None);
        if !document_first {
            b.opening_script_goes_to(3.0);
        }
        b.show();
        assert_eq!(b.stage.get_current_page_index(), 5, "document first: {document_first}");
    }
}

/// A restored view wins over a page the document asked for before it showed,
/// and over one it asks for later.
#[test]
fn a_restored_view_wins_over_a_page_asked_for_before_and_after_it() {
    let b = boot(opens_anywhere());
    b.opening_script_goes_to(3.0);
    let restored = b.stage.clone();
    let _view = b.stage.provide_initial_view(0.0, move || {
        let view = restored.get_view_state().expect("a view");
        Some(StageViewState { page_index: Some(4), ..view })
    });
    b.show();
    assert_eq!(b.stage.get_current_page_index(), 4);
    b.opening_script_goes_to(3.0);
    assert_eq!(b.stage.get_current_page_index(), 4);
}

/// An app's own page before the first view still lands over a restored one.
#[test]
fn a_page_the_app_went_to_lands_over_a_restored_view() {
    let b = boot(opens_anywhere());
    b.stage.go_to_page(1usize, None);
    let restored = b.stage.clone();
    let _view = b.stage.provide_initial_view(0.0, move || {
        let view = restored.get_view_state().expect("a view");
        Some(StageViewState { page_index: Some(4), ..view })
    });
    b.show();
    assert_eq!(b.stage.get_current_page_index(), 1);
}

/// A view restored after the first one showed is chosen; one applied before
/// it is replaced, so it isn't.
#[test]
fn a_view_applied_after_the_first_one_showed_is_chosen() {
    let b = boot(opens_anywhere());
    let blank = b.stage.get_view_state().expect("a view");
    b.stage.apply_view_state(StageViewState { page_index: Some(4), ..blank });
    assert!(b.stage.may_move_view(&opening()));
    b.show();
    let view = b.stage.get_view_state().expect("a view");
    b.stage.apply_view_state(view);
    assert!(!b.stage.may_move_view(&opening()));
}

#[test]
fn a_page_the_user_scrolled_to_stays() {
    let b = boot(opens_anywhere());
    b.show();
    b.stage.pan_by(0.0, -1500.0).expect("panned");
    let there = b.stage.get_camera();
    b.opening_script_goes_to(5.0);
    assert_eq!(b.stage.get_camera(), there);
}

/// Two stages on one document: the document opens on the main one, and what
/// someone chose in the sidebar says nothing about it.
#[test]
fn a_page_chosen_in_the_sidebar_leaves_the_main_view_to_the_document() {
    let b = boot(opens_anywhere());
    let sidebar = b.kernel.capability(&sidebar()).expect("the sidebar");
    sidebar.go_to_page(4usize, None);
    sidebar.set_viewport_size(Size { width: 200.0, height: 600.0 }).expect("viewport");
    b.show();
    b.opening_script_goes_to(3.0);
    assert_eq!(b.stage.get_current_page_index(), 3);
    assert_eq!(sidebar.get_current_page_index(), 4);
    // And the other way round.
    b.stage.go_to_page(1usize, None);
    b.opening_script_goes_to(5.0);
    assert_eq!(b.stage.get_current_page_index(), 1);
    assert_eq!(sidebar.get_current_page_index(), 4);
}

// ts: packages/plugin/stage/test/navigation/in-view.test.ts:46
#[test]
fn is_no_spot_of_a_page_the_document_does_not_have() {
    let b = boot(opens_anywhere());
    let top = Rect { x: 50.0, y: 100.0, width: 200.0, height: 20.0 };
    assert!(!b.stage.is_in_view(at(0), top), "nothing shows yet");
    b.show();
    assert!(b.stage.is_in_view(at(0), top));
    assert!(!b.stage.is_in_view(PageRef::new(99), top));
}

/// How the document's opening ended, once per time it opened.
fn openings(actions: &ActionsCapability) -> Rc<RefCell<Vec<ActionNodeStatus>>> {
    let seen: Rc<RefCell<Vec<ActionNodeStatus>>> = Rc::default();
    let log = seen.clone();
    let _ = actions.on_open_sequence_completed(move |event| {
        log.borrow_mut().push(event.result.steps[0].result.nodes[0].status);
        Ok(())
    });
    seen
}

// ts: packages/plugin/stage/test/opening-page.integration.test.ts:173
#[test]
fn gives_way_to_a_page_the_app_went_to_right_after_the_first_one_showed() {
    let b = boot(opens_on_page_3());
    let opened = openings(&b.actions);
    b.show();
    b.stage.go_to_page(5usize, instant());
    rt::run_until_stalled();
    assert_eq!(*opened.borrow(), [ActionNodeStatus::Inert]);
    assert_eq!(b.stage.get_current_page_index(), 5);
}

/// The document's opening moves the main view only, and once: a sidebar that
/// shows first is no page that shows, and one that shows later opens nothing.
#[test]
fn opens_the_main_view_once_beside_a_sidebar() {
    let b = boot(opens_on_page_3());
    let opened = openings(&b.actions);
    let sidebar = b.kernel.capability(&sidebar()).expect("the sidebar");
    sidebar.set_viewport_size(Size { width: 200.0, height: 600.0 }).expect("viewport");
    rt::run_until_stalled();
    assert!(opened.borrow().is_empty());
    b.show();
    rt::run_until_stalled();
    assert_eq!(b.stage.get_current_page_index(), 2);
    assert_eq!(sidebar.get_current_page_index(), 0);
    b.stage.go_to_page(4usize, instant());
    sidebar.set_viewport_size(Size { width: 220.0, height: 500.0 }).expect("viewport");
    b.stage.set_viewport_size(Size { width: 700.0, height: 500.0 }).expect("viewport");
    rt::run_until_stalled();
    assert_eq!(*opened.borrow(), [ActionNodeStatus::Executed]);
    assert_eq!(b.stage.get_current_page_index(), 4);
}
