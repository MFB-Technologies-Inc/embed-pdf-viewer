//! Two viewers on one page are two live kernels on one thread. Neither may
//! leave its harness in the thread's console sink, whichever goes first.

use std::collections::HashMap;
use std::rc::Rc;

use epdf_plugin_annotation::harness::Annotation;
use plugin_conformance::{Answer, Harness, HarnessPlugin};
use serde_json::{Value, json};

#[test]
fn a_viewer_that_went_away_is_let_go_of() {
    let viewer = || {
        let alive = Rc::new(());
        let held = alive.clone();
        let h = Harness::live(
            Vec::new(),
            HashMap::new(),
            Rc::new(move |_, _| {
                let _ = &held;
                Answer::Returns(Value::Null)
            }),
        );
        let plugin = Annotation.build("annotation-live", &json!({}), &h).unwrap();
        (Rc::downgrade(&alive), h, plugin)
    };
    let (first, first_harness, first_plugin) = viewer();
    let (second, second_harness, second_plugin) = viewer();
    drop((first_harness, first_plugin));
    drop((second_harness, second_plugin));
    assert_eq!((first.strong_count(), second.strong_count()), (0, 0));
}
