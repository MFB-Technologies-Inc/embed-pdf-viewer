//! What lives on the kernel thread for one `ViewerHost`: the kernel over a
//! `NativeEngine`, the engine's worker, and the store subscription that
//! tells the delegate the state moved.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Weak};

use epdf_ffi::{KernelPost, ViewerError};
use epdf_kernel::{AppFunctions, Error, Kernel, KernelOptions, Unsubscribe};

use crate::api::{ViewerConfig, ViewerDelegate};
use crate::engine_worker::EngineWorker;
use crate::host_table::HostTable;
use crate::native_engine::NativeEngine;

/// The signer, trust, timestamp trust and HTTP transport a host sets,
/// shared with the signature plugin's ports (16 signature, D-1).
pub type SignatureSlots = epdf_plugin_signature::ffi::HostSlots;

pub struct Session {
    pub kernel: Kernel,
    worker: EngineWorker,
    /// The stamp plugin's asset engine thread, once its factory has run.
    asset_worker: Rc<RefCell<Option<EngineWorker>>>,
    on_change: Unsubscribe,
    /// Forgets a connection's document once its close finishes.
    on_closed: Option<Unsubscribe>,
    /// The documents the viewer's `SyncConnector` connected, while it holds them.
    pub(crate) connecting: crate::sync_connector::Connecting,
    /// The signature registration's trust, when the plugin is installed.
    signature_trust: Option<epdf_plugin_signature::ffi::HostTrust>,
    /// What the app's `ViewerPlatform` does, as the kernel's settings have it.
    app_functions: AppFunctions,
}

impl Session {
    /// On the kernel thread. Every store change stores the new revision in
    /// `revision`, then tells the delegate.
    pub fn build(
        config: ViewerConfig,
        delegate: Arc<dyn ViewerDelegate>,
        revision: Arc<AtomicU64>,
        post: KernelPost,
        signature_slots: SignatureSlots,
        commands_platform: crate::commands::StandardCommandsSlot,
        fetcher: Option<Arc<dyn crate::DocumentFetcher>>,
    ) -> Result<Session, Error> {
        let worker = EngineWorker::spawn();
        HostTable::install_bytes_resolver();
        let identity = config.identity.as_ref().map(crate::sync::identity_in);
        let engine = Rc::new(
            NativeEngine::new(worker.clone(), post.clone(), config.scope.clone())
                .identified(identity),
        );
        // The viewer's own `sync` and `annotationNamePrefix`, registered over the kernel's
        // defaults as `createKernel({ settings })` does. The kernel copies them into the engine
        // options of each document that has none of its own.
        let connecting = crate::sync_connector::Connecting::default();
        let sync = config.sync.map(|sync| {
            let host = crate::sync_connector::ConnectorHost {
                post: post.clone(),
                connecting: connecting.clone(),
                delegate: delegate.clone(),
            };
            crate::sync_connector::viewer_sync(sync, host)
        });
        let registered = config
            .annotation_name_prefix
            .map(|prefix| serde_json::json!({ "annotationNamePrefix": prefix }));
        let reporter = delegate.clone();
        let platform =
            crate::commands::NativePlatform::new(commands_platform.clone(), post.clone());
        let options = KernelOptions {
            platform: Some(Rc::new(platform)),
            fetch: fetcher.map(|foreign| {
                Rc::new(crate::fetch::NativeFetch { foreign, post: post.clone() })
                    as Rc<dyn epdf_kernel::fetch::HostFetch>
            }),
            report: Some(Rc::new(move |error: &Error| {
                reporter.report(ViewerError::from(error.clone()));
            })),
            // A closed document's capabilities go once no foreign handle
            // holds them. Otherwise the session and its capabilities keep
            // each other alive past the close, and the render plugin's
            // raster store keeps its pixels in the `HostTable` for good.
            release_closed_sessions: true,
            ..KernelOptions::default()
        };
        let mut plugins = Vec::new();
        if config.metadata {
            plugins.push(epdf_plugin_metadata::metadata_plugin());
        }
        if let Some(search) = config.search {
            plugins.push(epdf_plugin_search::search_plugin(search.into()));
        }
        if let Some(render) = config.render {
            // A raster's pixels sit in the `HostTable` behind its `$host` id
            // for as long as the raster store holds the image; this lets go
            // when the store's last handle does. The frame scheduler stays
            // the default 16 ms timer on the kernel thread.
            let host = epdf_plugin_render::RenderHost {
                release_image: Some(Rc::new(|image: &serde_json::Value| {
                    if let Some(id) = image.get("$host").and_then(serde_json::Value::as_u64) {
                        HostTable::release(id);
                    }
                })),
                ..epdf_plugin_render::RenderHost::default()
            };
            plugins.push(epdf_plugin_render::render_plugin_with_host(render.into(), host));
        }
        if config.interaction {
            plugins.push(epdf_plugin_interaction::interaction_plugin(Default::default()));
        }
        if let Some(feedback) = config.feedback {
            plugins.push(epdf_plugin_interaction::feedback_plugin(feedback.to_options()));
        }
        if let Some(stage) = config.stage {
            // A config that does not convert ends the build, and the worker
            // goes with it, as a failed `Kernel::new` does below.
            let config = match stage.into_config() {
                Ok(config) => config,
                Err(error) => {
                    worker.join();
                    return Err(error);
                }
            };
            plugins.push(epdf_plugin_stage::stage_plugin(epdf_plugin_stage::StagePluginOptions {
                config,
                ..Default::default()
            }));
        }
        if config.selection {
            plugins.push(epdf_plugin_selection::selection_plugin(Default::default()));
        }
        if config.link {
            plugins.push(epdf_plugin_link::link_plugin());
        }
        if config.history {
            plugins.push(epdf_plugin_history::history_plugin(Default::default()));
        }
        if let Some(annotation) = config.annotation {
            // The settings JSON registered over `annotation_defaults()`.
            let registered = match settings_json("annotation", &annotation) {
                Ok(registered) => registered,
                Err(error) => {
                    worker.join();
                    return Err(error);
                }
            };
            // A native reader gets the ink eraser too, which the ported tool table lacks.
            plugins.push(epdf_plugin_annotation::annotation_plugin_with(
                registered,
                epdf_plugin_annotation::AnnotationPluginOptions { ink_eraser: true },
            ));
        }
        if let Some(form) = config.form {
            plugins.push(epdf_plugin_form::form_plugin(form.into()));
        }
        if let Some(redaction) = config.redaction {
            plugins.push(epdf_plugin_redaction::redaction_plugin(redaction.into()));
        }
        if let Some(measurement) = config.measurement {
            match measurement.try_into() {
                Ok(measurement) => {
                    plugins.push(epdf_plugin_measurement::measurement_plugin(measurement))
                }
                Err(error) => {
                    worker.join();
                    return Err(error);
                }
            }
        }
        let asset_worker: Rc<RefCell<Option<EngineWorker>>> = Rc::default();
        if let Some(stamp) = config.stamp {
            // The asset engine starts on the plugin's first open, on its own
            // engine thread, and is joined with the session.
            let (slot, assets_post) = (asset_worker.clone(), post.clone());
            let factory: epdf_plugin_stamp::AssetEngineFactory = Rc::new(move || {
                let (engine, worker) = NativeEngine::assets(assets_post.clone());
                if let Some(old) = slot.borrow_mut().replace(worker) {
                    old.join();
                }
                Ok(epdf_plugin_stamp::MadeAssetEngine::Ready(epdf_plugin_stamp::LocalEngine::new(
                    Rc::new(engine),
                )))
            });
            let asset_engine = epdf_plugin_stamp::StampAssetEngine::Factory(factory);
            plugins.push(epdf_plugin_stamp::stamp_plugin(stamp.into_core(Some(asset_engine))));
        }
        if config.page_edit {
            plugins.push(epdf_plugin_page_edit::page_edit_plugin());
        }
        if config.view_manager {
            plugins.push(epdf_plugin_view_manager::view_manager_plugin());
        }
        if config.shell {
            plugins.push(epdf_plugin_shell::shell_plugin());
        }
        if let Some(i18n) = config.i18n {
            match i18n.into_plugin_config(post.clone()) {
                Ok(i18n) => plugins.push(epdf_plugin_i18n::i18n_plugin(i18n)),
                Err(error) => {
                    worker.join();
                    return Err(error);
                }
            }
        }
        if config.commands {
            let commands = config.standard_commands.as_deref().map(|lists| {
                crate::commands::standard_commands(lists, commands_platform, post.clone())
            });
            plugins.push(epdf_plugin_commands::commands_plugin(
                epdf_plugin_commands::CommandsConfig { commands, ..Default::default() },
            ));
        }
        if let Some(actions) = config.actions {
            // A throwing listener is reported through the kernel's report,
            // which reaches the delegate.
            plugins.push(epdf_plugin_actions::actions_plugin(actions.into_plugin_config()));
        }
        if config.outline {
            plugins.push(epdf_plugin_outline::outline_plugin());
        }
        if config.attachment {
            plugins.push(epdf_plugin_attachment::attachment_plugin());
        }
        let mut signature_trust = None;
        if let Some(signature) = config.signature {
            let (plugin, trust) = epdf_plugin_signature::ffi::host_registration(
                signature,
                signature_slots,
                post.clone(),
            );
            plugins.push(plugin);
            signature_trust = Some(trust);
        }
        let clock = Rc::new(FrameClock);
        let kernel =
            match Kernel::new_with_viewer_sync(engine, plugins, options, clock, registered, sync) {
                Ok(kernel) => kernel,
                Err(error) => {
                    worker.join();
                    return Err(error);
                }
            };
        // Weak: the store holds this listener, so a strong store here would
        // keep the store alive past the session.
        let store = Rc::downgrade(&kernel.store());
        let on_change = kernel.subscribe(Rc::new(move || {
            if let Some(store) = store.upgrade() {
                let now = store.revision();
                revision.store(now, Ordering::SeqCst);
                delegate.state_changed(now);
            }
            Ok(())
        }));
        // Once a close finishes, its id is gone, even if `end` has not answered.
        let on_closed = kernel.documents().events().map(|events| {
            let connecting = connecting.clone();
            events.closed.on(move |event: &serde_json::Value| {
                if let Some(id) = event.get("documentId").and_then(serde_json::Value::as_str) {
                    connecting.closed(id);
                }
                Ok(())
            })
        });
        Ok(Session {
            kernel,
            worker,
            asset_worker,
            on_change,
            on_closed,
            connecting,
            signature_trust,
            app_functions: AppFunctions::default(),
        })
    }

    /// The app's functions from here on, in place of the ones before.
    pub(crate) fn set_app_functions(&mut self, functions: AppFunctions) {
        self.kernel.set_app_functions(&functions);
        self.app_functions = functions;
    }

    /// Reset the viewer's settings, all but the app's functions: the kernel keeps those among its
    /// settings, and here they are the app's platform.
    pub(crate) fn reset_settings(&self) {
        self.kernel.reset_settings();
        self.kernel.set_app_functions(&self.app_functions);
    }

    /// The host's trust slot changed: the signature plugin checks again.
    pub fn signature_trust_changed(&self) -> Result<(), Error> {
        match &self.signature_trust {
            Some(trust) => trust.trust_changed(&self.kernel),
            None => Ok(()),
        }
    }

    /// The host's timestamp trust slot changed.
    pub fn signature_timestamp_trust_changed(&self) -> Result<(), Error> {
        match &self.signature_trust {
            Some(trust) => trust.timestamp_trust_changed(&self.kernel),
            None => Ok(()),
        }
    }

    /// The viewer's engine worker: a test's way to hold a call in line or
    /// as it starts.
    #[cfg(test)]
    pub(crate) fn worker(&self) -> &EngineWorker {
        &self.worker
    }

    /// Dropped once the engine's client thread has closed PDFium.
    pub fn engine_alive(&self) -> Weak<()> {
        self.worker.alive()
    }

    /// The asset engine's, once the stamp plugin has started it.
    pub fn asset_engine_alive(&self) -> Option<Weak<()>> {
        self.asset_worker.borrow().as_ref().map(EngineWorker::alive)
    }
}

/// The host's time on the kernel thread, with frames: the stage's motion
/// and the render plugin's frame batching run on 16 ms timers, as a
/// browser's `browserClock()` gives them animation frames.
struct FrameClock;

impl epdf_kernel::clock::HostClock for FrameClock {
    fn now(&self) -> f64 {
        epdf_kernel::rt::now()
    }
    fn after(&self, ms: f64, run: Box<dyn FnOnce()>) -> Unsubscribe {
        let timer = epdf_kernel::rt::set_timeout(ms, run);
        Unsubscribe::new(move || epdf_kernel::rt::clear_timer(timer))
    }
    fn has_frames(&self) -> bool {
        true
    }
    fn next_frame(&self, run: Box<dyn FnOnce(f64)>) -> Unsubscribe {
        self.after(16.0, Box::new(move || run(epdf_kernel::rt::now())))
    }
}

/// A plugin's settings as JSON text (`""` for the defaults), or
/// `invalid-input`.
fn settings_json(plugin: &str, text: &str) -> Result<Option<serde_json::Value>, Error> {
    if text.trim().is_empty() {
        return Ok(None);
    }
    serde_json::from_str::<serde_json::Value>(text).map(Some).map_err(|e| {
        epdf_kernel::error::plugin_error(
            "invalid-input",
            plugin,
            format!("[epdf-viewer-host] {plugin} settings are not JSON: {e}"),
            None,
            None,
        )
    })
}

impl Drop for Session {
    fn drop(&mut self) {
        self.on_change.call();
        if let Some(on_closed) = &self.on_closed {
            on_closed.call();
        }
        // On the kernel thread, as it stops: the client thread's last
        // replies post here and fail without blocking, so this join cannot
        // wait on itself. PDFium is closed when it returns.
        self.worker.join();
        let assets = self.asset_worker.borrow_mut().take();
        if let Some(worker) = assets {
            worker.join();
        }
    }
}
