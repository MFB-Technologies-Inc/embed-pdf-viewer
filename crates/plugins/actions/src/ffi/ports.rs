//! The application ports as foreign traits: node executors, the UI adapter,
//! the submit handler and a save or print operation. Each is called on the
//! kernel thread. One that answers later does so through a completion
//! object, from any thread; a completion dropped unanswered fails its call.

use std::rc::Rc;
use std::sync::Arc;

use epdf_ffi::{
    ForeignSettle, HostError, HostFailure, KernelPost, RegistrationHandle, ViewerError,
};
use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use serde_json::Value;

use super::{ActionContext, ActionsHandle, PdfActionNode, open};
use crate::contract::{
    self as plugin, ActionOrigin, ActionTriggerEvent, ActionUiContext, Disposer, DocumentVerb,
    ScriptPhase,
};

/// Runs one node type. Never sees the tree or the capability.
#[uniffi::export(with_foreign)]
pub trait ActionExecutor: Send + Sync {
    /// Run `node`. Return at once and answer through `completion`.
    fn execute(
        &self,
        node: Arc<PdfActionNode>,
        context: ActionContext,
        completion: Arc<ActionExecutorCompletion>,
    );
}

/// The answer to one `ActionExecutor::execute`. The first call wins.
#[derive(uniffi::Object)]
pub struct ActionExecutorCompletion {
    settle: ForeignSettle<plugin::ActionExecutorResult>,
}

#[uniffi::export]
impl ActionExecutorCompletion {
    /// The action ran.
    pub fn executed(&self) {
        self.settle.settle(|| Ok(plugin::ActionExecutorResult::Executed));
    }

    /// Recognized, deliberately not acted on.
    pub fn inert(&self, reason: String) {
        self.settle.settle(move || Ok(plugin::ActionExecutorResult::Inert { reason }));
    }

    /// The action failed, with `error` as the reason.
    pub fn failed(&self, error: String) {
        self.settle.settle(move || Ok(plugin::ActionExecutorResult::Failed { error }));
    }
}

/// What a link-opening request carries.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ActionUriOptions {
    /// `true` when the link came from an image map.
    pub is_map: bool,
    /// Why the link is opening.
    pub origin: ActionOrigin,
}

/// What a script alert carries.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionAlertOptions {
    /// What started the script, or for a start-up script, the script it ran
    /// ahead of.
    pub origin: ActionOrigin,
    /// Which kind of script it is.
    pub phase: ScriptPhase,
    /// Acrobat's `app.alert` icon number.
    pub icon: f64,
    /// The alert's title. Absent for the default.
    pub title: Option<String>,
}

/// Which optional UI members the handler implements. What a handler leaves
/// out goes to the one installed before it, and then to the viewer. When
/// nobody takes it, a diagnostic says so.
#[derive(Clone, Copy, Debug, PartialEq, Eq, uniffi::Record)]
pub struct ActionUiSupport {
    /// `true` when the handler implements `alert`.
    #[uniffi(default = true)]
    pub alert: bool,
    /// `true` when the handler implements `gotoPage`.
    #[uniffi(default = true)]
    pub goto_page: bool,
    /// `true` when the handler implements `openUri`. Say `false` in a handler
    /// that is there for something else, such as `print`: it would take every
    /// address otherwise, and the viewer's platform would get none.
    #[uniffi(default = true)]
    pub open_uri: bool,
}

/// The app's own UI for one document's actions, over the viewer's way. A
/// throw propagates into the dispatch.
#[uniffi::export(with_foreign)]
pub trait ActionUiHandler: Send + Sync {
    /// Open a website. `uri` is complete (`www.acme.com` arrives as
    /// `https://www.acme.com`) and has an allowed scheme (http, https,
    /// mailto, tel). It is still document-supplied: treat it as untrusted.
    fn open_uri(&self, uri: String, options: ActionUriOptions) -> Result<(), HostError>;
    /// Print the document. `context` is absent for the document's own print
    /// action, which the `print` rule already let through. A script's
    /// `print()` always arrives, whatever that rule says, also one nobody
    /// asked for. The user asked only when `context.origin` and
    /// `context.phase` are both `User`: a start-up script that a click
    /// started comes with the origin `User` and the phase `Boot`.
    fn print(&self, context: Option<ActionUiContext>) -> Result<(), HostError>;
    /// Show a script's alert with `message`, also one nobody asked for. The
    /// user's own action led to it only when `options.origin` and
    /// `options.phase` are both `User`: a start-up script that a click
    /// started comes with the origin `User` and the phase `Boot`.
    fn alert(&self, message: String, options: ActionAlertOptions) -> Result<(), HostError>;
    /// `page` is what the script asked for, zero-based and unchecked.
    fn goto_page(&self, page: f64, context: ActionUiContext) -> Result<(), HostError>;
}

fn ui_adapter(
    handler: Arc<dyn ActionUiHandler>,
    support: ActionUiSupport,
) -> plugin::ActionUiAdapter {
    type OpenUri = Rc<dyn Fn(&str, &plugin::UriOptions) -> Result<(), Error>>;
    type Alert = Rc<dyn Fn(&str, &plugin::AlertOptions) -> Result<(), Error>>;
    type GotoPage = Rc<dyn Fn(f64, &ActionUiContext) -> Result<(), Error>>;
    let open_uri = support.open_uri.then(|| {
        let h = handler.clone();
        Rc::new(move |uri: &str, options: &plugin::UriOptions| {
            let options = ActionUriOptions { is_map: options.is_map, origin: options.origin };
            h.open_uri(uri.to_string(), options).map_err(Error::from)
        }) as OpenUri
    });
    let print = {
        let h = handler.clone();
        Rc::new(move |context: Option<&ActionUiContext>| {
            h.print(context.cloned()).map_err(Error::from)
        })
    };
    let alert = support.alert.then(|| {
        let h = handler.clone();
        Rc::new(move |message: &str, options: &plugin::AlertOptions| {
            let options = ActionAlertOptions {
                origin: options.origin,
                phase: options.phase,
                icon: options.icon,
                title: options.title.clone(),
            };
            h.alert(message.to_string(), options).map_err(Error::from)
        }) as Alert
    });
    let goto_page = support.goto_page.then(|| {
        let h = handler.clone();
        Rc::new(move |page: f64, context: &ActionUiContext| {
            h.goto_page(page, context.clone()).map_err(Error::from)
        }) as GotoPage
    });
    plugin::ActionUiAdapter { open_uri, print: Some(print), alert, goto_page }
}

/// A submitted value: a string, a list (multi-select), or name only.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Enum)]
pub enum FormSubmissionValue {
    /// A single value.
    Text { value: String },
    /// Several values, as a multi-select list sends them.
    List { values: Vec<String> },
    /// The field's name only, with no value.
    NameOnly,
}

/// One submitted field.
#[derive(Clone, Debug, PartialEq, Eq, uniffi::Record)]
pub struct FormSubmissionEntry {
    /// The field's fully qualified name.
    pub name: String,
    /// Its value.
    pub value: FormSubmissionValue,
}

/// The resolved dataset a submit handler receives.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct ActionSubmitRequest {
    /// Where to submit. Absent when the action names no address.
    pub url: Option<String>,
    /// The HTTP method: `post` or `get`.
    pub method: String,
    /// The format: `html`, `fdf`, `xfdf` or `pdf`.
    pub format: String,
    /// The character set to encode with. Absent for the default.
    pub char_set: Option<String>,
    /// The fields and their values.
    pub entries: Vec<FormSubmissionEntry>,
    /// Why the submit happened.
    pub origin: ActionOrigin,
    /// Which event started it.
    pub event: ActionTriggerEvent,
}

impl TryFrom<&plugin::ActionSubmitRequest> for ActionSubmitRequest {
    type Error = Error;

    fn try_from(request: &plugin::ActionSubmitRequest) -> Result<Self, Error> {
        Ok(ActionSubmitRequest {
            url: request.url.clone(),
            method: request.method.clone(),
            format: request.format.clone(),
            char_set: request.char_set.clone(),
            entries: submission_entries(&request.entries)?,
            origin: request.origin,
            event: request.event.clone(),
        })
    }
}

/// The submitted fields, typed.
pub fn submission_entries(
    entries: &[plugin::FormSubmissionEntry],
) -> Result<Vec<FormSubmissionEntry>, Error> {
    entries
        .iter()
        .map(|entry| {
            let value = match &entry.value {
                Value::String(value) => FormSubmissionValue::Text { value: value.clone() },
                Value::Null => FormSubmissionValue::NameOnly,
                Value::Array(items) => FormSubmissionValue::List {
                    values: items
                        .iter()
                        .map(|item| item.as_str().map(str::to_string))
                        .collect::<Option<Vec<_>>>()
                        .ok_or_else(|| bad_entry(&entry.name, &entry.value))?,
                },
                other => return Err(bad_entry(&entry.name, other)),
            };
            Ok(FormSubmissionEntry { name: entry.name.clone(), value })
        })
        .collect()
}

fn bad_entry(name: &str, value: &Value) -> Error {
    Error::named("InvalidState", format!("[actions] submit entry \"{name}\" has value {value}"))
        .with("code", "invalid-state")
}

/// The app's own handler for submits. Return to accept (the network call is yours,
/// and its outcome is yours to report); throw to fail the node.
#[uniffi::export(with_foreign)]
pub trait ActionSubmitHandler: Send + Sync {
    /// Take the submission. Return to accept it: the network call and its outcome are yours. Throw
    /// to fail the action.
    fn submit(&self, request: ActionSubmitRequest) -> Result<(), HostError>;
}

/// A save or print, run between the document's will- and did- trees.
#[uniffi::export(with_foreign)]
pub trait DocumentVerbOperation: Send + Sync {
    /// Run the save or print. Return at once and answer through `completion`.
    fn run(&self, completion: Arc<DocumentVerbCompletion>);
}

/// The answer to one `DocumentVerbOperation.run()` call.
#[derive(uniffi::Object)]
pub struct DocumentVerbCompletion {
    settle: ForeignSettle<()>,
}

#[uniffi::export]
impl DocumentVerbCompletion {
    /// The save or print finished.
    pub fn finish(&self) {
        self.settle.settle(|| Ok(()));
    }

    /// The save or print failed, with `detail` as the reason.
    pub fn fail(&self, detail: String) {
        self.settle.settle(move || {
            Err(Error::new(detail).with("code", epdf_kernel::error::code::OPERATION_FAILED))
        });
    }

    /// Fail with the thrown error's name and code, which the verb's
    /// rejection keeps.
    pub fn fail_with(&self, failure: HostFailure) {
        self.settle.fail(failure, "actions");
    }
}

/// One registration, as umbrella Task 0c's `RegistrationHandle`. Dropping
/// it keeps what it registered; `unregister` removes it, and only while it
/// is still the one installed. The closures that register run on the kernel
/// thread without `&self`, so this takes the post explicitly.
fn registration(remove: Disposer, post: KernelPost) -> Arc<RegistrationHandle> {
    RegistrationHandle::new(post, move || remove())
}

#[uniffi::export]
impl ActionsHandle {
    /// Last wins: a second executor for a type replaces the first (with a
    /// `duplicate-executor` diagnostic).
    pub async fn register_executor(
        &self,
        action_type: String,
        executor: Arc<dyn ActionExecutor>,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.cap
            .call(move |c| {
                let settle_post = post.clone();
                let run: plugin::ActionExecutor =
                    Rc::new(move |node: &Value, ctx: &crate::HostActionContext| {
                        let (promise, resolver) = Promise::pending();
                        let completion = Arc::new(ActionExecutorCompletion {
                            settle: ForeignSettle::new(
                                resolver,
                                settle_post.clone(),
                                "an ActionExecutor completion",
                            ),
                        });
                        executor.execute(
                            Arc::new(PdfActionNode(node.clone())),
                            (&ctx.context).into(),
                            completion,
                        );
                        Ok(promise)
                    });
                Ok(registration(open(c)?.register_executor(&action_type, run), post))
            })
            .await
    }

    /// Install the app's UI for this document. With several, the newest that
    /// implements a member runs it, and `unregister` takes out this one alone.
    /// Installing one releases an `auto` open sequence.
    ///
    /// A new handler doesn't replace the one before. That one stays until it
    /// is unregistered or the document closes, and gets what the newer one
    /// doesn't implement: after a handler with `alert: false`, alerts still
    /// go to the old one. To replace a handler, unregister it first.
    ///
    /// `None` takes out all of them, and turns the viewer's own way off for
    /// this document until the registration it returns is unregistered.
    pub async fn set_ui_adapter(
        &self,
        handler: Option<Arc<dyn ActionUiHandler>>,
        support: ActionUiSupport,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.cap
            .call(move |c| {
                let adapter = handler.map(|h| Rc::new(ui_adapter(h, support)));
                Ok(registration(open(c)?.set_ui_adapter(adapter), post))
            })
            .await
    }

    /// `None` uninstalls.
    pub async fn set_submit_handler(
        &self,
        handler: Option<Arc<dyn ActionSubmitHandler>>,
    ) -> Result<Arc<RegistrationHandle>, ViewerError> {
        let post = self.post.clone();
        self.cap
            .call(move |c| {
                let handler = handler.map(|h| -> plugin::ActionSubmitHandler {
                    Rc::new(
                        move |request: &plugin::ActionSubmitRequest,
                              _home: plugin::SubmitHandlerContext| {
                            h.submit(ActionSubmitRequest::try_from(request)?)
                                .map_err(Error::from)?;
                            Ok(None)
                        },
                    )
                });
                Ok(registration(open(c)?.set_submit_handler(handler), post))
            })
            .await
    }

    /// Runs the will- trees, then `operation`, then the did- trees, on the
    /// document's serial queue.
    pub async fn run_document_verb(
        &self,
        verb: DocumentVerb,
        operation: Arc<dyn DocumentVerbOperation>,
    ) -> Result<(), ViewerError> {
        let post = self.post.clone();
        self.cap
            .call_promise(
                move |c| {
                    Ok(open(c)?.run_document_verb(
                        verb,
                        move || {
                            let (promise, resolver) = Promise::pending();
                            operation.run(Arc::new(DocumentVerbCompletion {
                                settle: ForeignSettle::new(
                                    resolver,
                                    post,
                                    "a DocumentVerbOperation completion",
                                ),
                            }));
                            Ok(promise)
                        },
                        None,
                    ))
                },
                |()| (),
            )
            .await
    }
}
