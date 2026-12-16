//! The conformance adapter: how `crates/plugin-conformance` builds this
//! plugin from a vector and calls its capability by name. `custom` is the
//! nested capability, reached by dotted calls (`custom.update`).

use std::any::Any;
use std::rc::Rc;

use epdf_kernel::{AnyPlugin, AnyToken, Error, Promise, Unsubscribe};
use plugin_conformance::{Answer, Callback, Harness, HarnessPlugin, Outcome, with_call_signal};
use serde::Serialize;
use serde_json::{Value, json};

use crate::{
    CustomMetadataCapability, METADATA, MetadataCapability, OperationOptions, metadata_plugin,
};

pub struct Metadata;

/// The TypeScript object literals' member order (`controller.ts`).
const MEMBERS: &[&str] = &[
    "getSnapshot",
    "getStatus",
    "ensureLoaded",
    "canUpdate",
    "update",
    "refresh",
    "onUpdated",
    "onResynced",
    "custom",
];
const CUSTOM_MEMBERS: &[&str] =
    &["getSnapshot", "getStatus", "update", "refresh", "onUpdated", "onResynced"];

/// A call with the signal of the options it was given.
fn signalled<T: Clone + 'static>(
    options: Option<&Value>,
    run: impl FnOnce(OperationOptions) -> Promise<T>,
) -> Promise<T> {
    with_call_signal(options, |signal| run(OperationOptions { signal: Some(signal) }))
}

fn snapshot(value: Option<Rc<Value>>) -> Outcome {
    Outcome::Returned(value.map_or(Value::Null, |value| (*value).clone()))
}

/// A scripted listener: the event as its JSON, a scripted throw reported.
fn listener<T: Serialize>(callback: Callback) -> impl Fn(&T) -> Result<(), Error> {
    move |event| match callback.call(vec![serde_json::to_value(event).unwrap_or(Value::Null)]) {
        Answer::Throws(error) => Err(error),
        _ => Ok(()),
    }
}

/// The unsubscribe a listener verb returns, as a callable ref.
fn unsubscribe(off: Unsubscribe, h: &Harness) -> Outcome {
    Outcome::Returned(h.register_fn(Rc::new(move |_| {
        off.call();
        Outcome::undefined()
    })))
}

fn first(args: &[Value]) -> Value {
    args.first().cloned().unwrap_or_else(epdf_kernel::undefined)
}

fn not_a_function(name: &str) -> Outcome {
    Outcome::Threw(Error::new(format!("[scenario] \"{name}\" is not a function")))
}

impl HarnessPlugin for Metadata {
    fn factories(&self) -> Vec<&'static str> {
        vec!["metadata"]
    }

    fn build(&self, _factory: &str, _config: &Value, _h: &Harness) -> Result<AnyPlugin, Error> {
        Ok(metadata_plugin())
    }

    fn tokens(&self) -> Vec<AnyToken> {
        vec![METADATA.any().clone()]
    }

    fn call(
        &self,
        capability: &Rc<dyn Any>,
        method: &str,
        args: Vec<Value>,
        h: &Harness,
    ) -> Option<Outcome> {
        if let Some(custom) = capability.downcast_ref::<CustomMetadataCapability>() {
            return Some(match method {
                "getSnapshot" => snapshot(custom.get_snapshot()),
                "getStatus" => Outcome::Returned(json!(custom.get_status().as_str())),
                "update" => {
                    Outcome::Promise(signalled(args.get(1), |o| custom.update(first(&args), o)))
                }
                "refresh" => Outcome::promise_unit(signalled(args.first(), |o| custom.refresh(o))),
                "onUpdated" => {
                    let callback = h.callback(args.first().unwrap_or(&Value::Null));
                    unsubscribe(custom.on_updated(listener(callback)), h)
                }
                "onResynced" => {
                    let callback = h.callback(args.first().unwrap_or(&Value::Null));
                    unsubscribe(custom.on_resynced(listener(callback)), h)
                }
                other => not_a_function(other),
            });
        }
        let cap = capability.downcast_ref::<MetadataCapability>()?;
        Some(match method {
            "getSnapshot" => snapshot(cap.get_snapshot()),
            "getStatus" => Outcome::Returned(json!(cap.get_status().as_str())),
            "ensureLoaded" => {
                Outcome::promise_unit(signalled(args.first(), |o| cap.ensure_loaded(o)))
            }
            "canUpdate" => Outcome::Returned(Value::Bool(cap.can_update())),
            "update" => Outcome::Promise(signalled(args.get(1), |o| cap.update(first(&args), o))),
            "refresh" => Outcome::promise_unit(signalled(args.first(), |o| cap.refresh(o))),
            "onUpdated" => {
                let callback = h.callback(args.first().unwrap_or(&Value::Null));
                unsubscribe(cap.on_updated(listener(callback)), h)
            }
            "onResynced" => {
                let callback = h.callback(args.first().unwrap_or(&Value::Null));
                unsubscribe(cap.on_resynced(listener(callback)), h)
            }
            other => not_a_function(other),
        })
    }

    fn resolve_member(
        &self,
        capability: &Rc<dyn Any>,
        member: &str,
        _h: &Harness,
    ) -> Option<Result<Rc<dyn Any>, Error>> {
        let cap = capability.downcast_ref::<MetadataCapability>()?;
        (member == "custom").then(|| Ok(Rc::new(cap.custom()) as Rc<dyn Any>))
    }

    fn members(&self, capability: &Rc<dyn Any>) -> Option<Vec<&'static str>> {
        if capability.downcast_ref::<CustomMetadataCapability>().is_some() {
            return Some(CUSTOM_MEMBERS.to_vec());
        }
        capability.downcast_ref::<MetadataCapability>()?;
        Some(MEMBERS.to_vec())
    }
}
