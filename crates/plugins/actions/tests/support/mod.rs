//! One open document over the fake engine, on a host platform that records
//! what reaches it.
#![allow(dead_code)]

use std::cell::RefCell;
use std::rc::Rc;

use epdf_kernel::KernelOptions;
use epdf_kernel::platform::{HostPlatform, PickFileRequest, PickedFile, SaveFile, Unwaited};
use epdf_kernel::rt::Promise;
use epdf_plugin_actions::{
    ACTIONS, ActionsCapability, ActionsConfig, DEFAULT_ALLOWED_URI_SCHEMES, actions_plugin,
    sanitize_external_uri,
};
use plugin_conformance::test_kernel::{Reply, TestKernel, TestSpec, one_document};
use serde_json::json;

pub type Log = Rc<RefCell<Vec<String>>>;

/// A host that lets the default schemes open. `log` is where it opens an
/// address and shows a message; without one it can do neither, as a native
/// host whose app gave it no way.
#[derive(Default)]
pub struct Platform {
    pub log: Option<Log>,
}

impl HostPlatform for Platform {
    fn address_of(&self, uri: &str) -> Option<String> {
        sanitize_external_uri(uri, &DEFAULT_ALLOWED_URI_SCHEMES)
    }
    fn open_uri(&self, address: &str) -> Option<Unwaited> {
        self.log.as_ref()?.borrow_mut().push(format!("host opens {address}"));
        Some(Ok(None))
    }
    fn save_file(&self) -> Option<SaveFile> {
        None
    }
    fn pick_file(&self, _: PickFileRequest) -> Option<Promise<Option<PickedFile>>> {
        None
    }
    fn alert(&self, message: &str, _: Option<&str>) -> Option<Unwaited> {
        self.log.as_ref()?.borrow_mut().push(format!("host shows {message}"));
        Some(Ok(None))
    }
}

/// One open document, with `config` and `options`. Its will-print action is a
/// named verb.
pub fn opened(config: ActionsConfig, options: KernelOptions) -> (TestKernel, ActionsCapability) {
    let spec = TestSpec::from(one_document()).respond("actions.get", |_| {
        Ok(Reply::value(json!({
            "nameTreeScripts": [], "openAction": null, "openDestination": null,
            "willPrint": {
                "root": { "type": "named", "subtype": "Named", "name": "WP", "next": [] },
                "incomplete": false, "warnings": [],
            },
        })))
    });
    let kernel =
        TestKernel::open_with(vec![actions_plugin(config)], spec, options).expect("kernel");
    let actions = kernel.capability(&ACTIONS).expect("actions");
    (kernel, actions)
}
