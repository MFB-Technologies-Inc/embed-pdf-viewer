//! `controller.ts`: the composition root. It builds the plugin's services
//! once, wires each area with the services it declares, and assembles the
//! capability. No behavior lives here: every verb and read has a home in
//! `read/`, `write/` or `sync/`, each an `impl` block on the one
//! [`SignatureCapability`], whose private state sits in [`Core`] by the
//! TypeScript file that owns it.

use std::cell::{Cell, OnceCell, RefCell};
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use epdf_kernel::clock::Cancel;
use epdf_kernel::mirror::Mirror;
use epdf_kernel::plugin::ConnectFn;
use epdf_kernel::settings::InstanceSettings;
use epdf_kernel::{Controller, Error, Unsubscribe};
use epdf_plugin_form::{FORM, FormCapability};
use serde_json::Value;

use crate::contract::{SignatureConfig, SignatureSettings, SignatureSettingsChanged};
use crate::model::SignatureState;
use crate::read::signatures::Lists;
use crate::services::events::{SignatureEvents, create_events};
use crate::services::settings::PortTable;

/// `SignatureContext`: the plugin context every area receives, typed to
/// the signature state.
pub type SignatureContext = Controller<SignatureState, Value>;

/// The plugin's services and every area's own data.
pub struct Core {
    pub(crate) cx: SignatureContext,
    /// `ctx.settings()`: the instance's view of the registration's store.
    pub(crate) settings: InstanceSettings,
    /// The registration's key and trust ports (`services/settings.rs`).
    pub(crate) table: Rc<PortTable>,
    // services/events
    pub(crate) events: SignatureEvents,
    // services/siblings: the form plugin, required.
    pub(crate) form: FormCapability,
    // sync/signatures: the mirrored facts, and the parked signings the
    // engine disowned.
    pub(crate) mirror: OnceCell<Mirror>,
    pub(crate) disowned: RefCell<HashSet<String>>,
    /// Local seals in flight, by signing id: `None` until the engine's
    /// `signatures.completed` event confirms one, then its result. A
    /// listener can close the instance before the engine's answer gets
    /// through the handle's lifetime guard; only an in-flight local seal can
    /// use its event as proof.
    pub(crate) completing: Rc<RefCell<HashMap<String, Option<Value>>>>,
    // sync/validation: the scheduled re-judgement.
    pub(crate) cancel_revalidate: RefCell<Option<Cancel>>,
    /// `inputVersion`: counts changes to the document and validation
    /// settings, including edits during the debounce interval.
    pub(crate) input_version: Cell<u64>,
    /// `running` of `sync/validation.ts`: every judgement in progress,
    /// including those requested by a caller.
    pub(crate) checks_running: Cell<u32>,
    // read/signatures: the lists, memoized per snapshot and verdicts.
    pub(crate) lists: RefCell<Option<Lists>>,
    // write/sign: two-phase signings this session prepared.
    /// Two-phase signings this session prepared: what each one must
    /// complete against, and the timestamp authority it was prepared with
    /// room for.
    pub(crate) prepared: RefCell<HashMap<String, (Value, Option<epdf_signature_core::CmsSigner>)>>,
    // services/store: how many signings and fills are running now; `busy`
    // is true while any of them is.
    pub(crate) running: Cell<usize>,
    // write/finish: whether a `finish()` of this session is between its
    // checks and its seal.
    pub(crate) finishing: Cell<bool>,
    /// The conformance adapter's printed answers.
    #[cfg(feature = "harness")]
    pub(crate) printed: crate::harness::Printed,
}

/// `SignatureCapability`, which the host lens equals. Cheap to clone;
/// clones share state.
#[derive(Clone)]
pub struct SignatureCapability(pub(crate) Rc<Core>);

/// `SignatureHostCapability`.
pub type SignatureHostCapability = SignatureCapability;

/// `createSignatureController(ctx)`: the api and its `connect`, which
/// follows the document's edits and wires the armed-mark handler when the
/// interaction hub and the stamp plugin are there. `table` is the
/// registration's port table, which the store's JSON names ports by.
pub fn create_signature_controller(
    cx: SignatureContext,
    table: Rc<PortTable>,
) -> Result<(SignatureCapability, ConnectFn), Error> {
    // `createServices(ctx)`: the siblings, then the events.
    let form = cx.get(&FORM)?;
    let events = create_events(&cx);
    let settings = cx.settings()?;
    let api = SignatureCapability(Rc::new(Core {
        cx: cx.clone(),
        settings,
        table,
        events,
        form,
        mirror: OnceCell::new(),
        disowned: RefCell::default(),
        completing: Rc::default(),
        cancel_revalidate: RefCell::new(None),
        input_version: Cell::new(0),
        checks_running: Cell::new(0),
        lists: RefCell::new(None),
        prepared: RefCell::default(),
        running: Cell::new(0),
        finishing: Cell::new(false),
        #[cfg(feature = "harness")]
        printed: crate::harness::Printed::default(),
    }));
    // Sync: the engine's facts, mirrored, and the judgement that reacts to
    // them.
    let mirror = api.create_signatures_mirror()?;
    let _ = api.0.mirror.set(mirror);

    let connecting = api.clone();
    let connect: ConnectFn = Rc::new(move || {
        // The settings listener registers first.
        connecting.connect_validation()?;
        connecting.connect_signatures()?;
        connecting.connect_siblings()?;
        Ok(())
    });
    Ok((api, connect))
}

impl SignatureCapability {
    pub(crate) fn cx(&self) -> &SignatureContext {
        &self.0.cx
    }

    /// The instance lifetime, aborted when the document closes.
    pub fn lifetime(&self) -> &epdf_kernel::signal::AbortSignal {
        self.0.cx.lifetime()
    }

    /// `ctx.state.get()`.
    pub(crate) fn state(&self) -> Rc<SignatureState> {
        self.0.cx.state()
    }

    /// `ctx.state.update(transition)`.
    pub(crate) fn update_state(
        &self,
        transition: impl FnOnce(&Rc<SignatureState>) -> Rc<SignatureState>,
    ) {
        self.0.cx.update_state(|state| transition(&state));
    }

    /// The signatures mirror.
    pub(crate) fn mirror(&self) -> &Mirror {
        self.0.mirror.get().expect("the signatures mirror is built with the controller")
    }

    /// `ctx.cancellable(signal, task)`.
    pub(crate) fn cancellable<T: Clone + 'static>(
        &self,
        signal: Option<epdf_kernel::signal::AbortSignal>,
        task: epdf_kernel::rt::Promise<T>,
    ) -> epdf_kernel::rt::Promise<T> {
        epdf_kernel::cancellable::cancellable("signature", signal, task)
    }

    // ── settings (`SettingsApi<SignatureSettings>`) ──

    /// The settings as the kernel's JSON store holds them, the ports as
    /// handles.
    pub fn settings_json(&self) -> Rc<Value> {
        self.0.settings.get()
    }

    /// `getSettings()`: the settings in effect.
    pub fn get_settings(&self) -> SignatureSettings {
        self.0.table.decode(&self.0.settings.get())
    }

    /// `settings.get()`, as the areas read it. A trust port that stands for
    /// no setting (a host's empty slot) reads as `null`, for `trust` and
    /// `timestampTrust` alike, so the gates, validation and sealing see what
    /// upstream sees with none.
    pub(crate) fn settings(&self) -> SignatureSettings {
        let mut settings = self.get_settings();
        if settings.trust.as_ref().is_some_and(|trust| !trust.is_set()) {
            settings.trust = None;
        }
        if settings.timestamp_trust.as_ref().is_some_and(|trust| !trust.is_set()) {
            settings.timestamp_trust = None;
        }
        settings
    }

    /// `updateSettings(changes)`: change the settings for every document.
    pub fn update_settings(&self, changes: &SignatureConfig) {
        self.0.settings.store.update_settings(&self.0.table.encode(changes));
        self.0.table.release_unnamed(&self.0.settings.store);
    }

    /// How many ports the registration's table holds (M37's guard).
    #[doc(hidden)]
    pub fn retained_ports(&self) -> usize {
        self.0.table.retained()
    }

    /// `resetSettings()`: back to the registered settings.
    pub fn reset_settings(&self) {
        self.0.settings.store.reset_settings();
        self.0.table.release_unnamed(&self.0.settings.store);
    }

    /// `onSettingsChanged(listener)`.
    pub fn on_settings_changed(
        &self,
        listener: impl Fn(&SignatureSettingsChanged) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        let table = self.0.table.clone();
        self.0.settings.events.on(move |event| {
            listener(&SignatureSettingsChanged {
                settings: table.decode(&event.settings),
                changed: event.changed.clone(),
            })
        })
    }

    /// The raw store event, for a caller that prints the settings JSON.
    pub fn on_settings_changed_json(
        &self,
        listener: impl Fn(&Value, &[String]) -> Result<(), Error> + 'static,
    ) -> Unsubscribe {
        self.0.settings.events.on(move |event| listener(&event.settings, &event.changed))
    }
}
