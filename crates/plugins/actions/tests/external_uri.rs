//! A PDF-supplied URI reaches the UI adapter only when its scheme is allowed.

mod support;

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::{KernelOptions, rt};
use epdf_plugin_actions::{
    ActionContext, ActionNodeStatus, ActionUiAdapter, ActionsConfig, OpenSequence,
};
use serde_json::json;
use support::Platform;

#[test]
fn only_allowed_schemes_reach_open_uri() {
    let config = ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() };
    let options =
        KernelOptions { platform: Some(Rc::new(Platform::default())), ..Default::default() };
    let (_kernel, actions) = support::opened(config, options);

    let opened = Rc::new(RefCell::new(Vec::<String>::new()));
    let log = opened.clone();
    let _adapter = actions.set_ui_adapter(Some(Rc::new(ActionUiAdapter {
        open_uri: Some(Rc::new(move |uri, _| {
            log.borrow_mut().push(uri.to_string());
            Ok(())
        })),
        ..Default::default()
    })));

    let ctx: ActionContext = serde_json::from_value(json!({
        "origin": "user", "source": { "kind": "api" }, "event": { "type": "activate" }
    }))
    .expect("context");
    let mut statuses = Vec::new();
    for uri in ["javascript:alert(1)", "file:///etc/passwd", "/account", " www.a.test/ "] {
        let tree = json!({
            "root": { "type": "uri", "subtype": "URI", "uri": uri, "isMap": false, "next": [] },
            "incomplete": false, "warnings": []
        });
        let result = actions.execute(tree, ctx.clone(), None);
        rt::run_until_stalled();
        statuses.push(result.peek().expect("settled").expect("a result").nodes[0].status);
    }

    assert_eq!(*opened.borrow(), vec!["https://www.a.test/".to_string()]);
    assert_eq!(
        statuses,
        [
            ActionNodeStatus::Blocked,
            ActionNodeStatus::Blocked,
            ActionNodeStatus::Blocked,
            ActionNodeStatus::Executed
        ]
    );
}
