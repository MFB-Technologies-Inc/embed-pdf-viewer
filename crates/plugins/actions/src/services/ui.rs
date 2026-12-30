//! `services/ui.ts`: the UI an action may need, which is opening an address,
//! a message, moving to a page, and a print where the kernel has no printer.
//! Per handler: the app's newest adapter that has it (`set_ui_adapter`), then
//! the viewer itself. Its platform opens the address and shows the message,
//! with the function the app gave the viewer or the host's own way, and the
//! Stage goes to the page.
//!
//! `set_ui_adapter(None)` turns the viewer's own way off for this document. A
//! function the app gave the viewer still runs.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::platform::{PLATFORM, PlatformFunction};

use super::ports::Ports;
use crate::contract::{ActionUiAdapter, ActionUiContext, AlertOptions, Disposer, UriOptions};
use crate::controller::ActionsController;
use crate::host_contract::StartedBy;

/// How opening an address ended.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum UriOutcome {
    Opened,
    /// The address must not open.
    Refused,
    /// Nobody opens any: the document's UI is turned off, or the host has no
    /// way to open one, and the app gave the viewer no `open_uri`.
    Nobody,
}

/// `UiEffectOutcome`: how an effect a script asked for ended.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum UiEffectOutcome {
    Done,
    /// Why nobody saw it, though someone could have shown it.
    Withheld(String),
    /// Nobody could.
    Nobody,
}

/// An app's adapter: as it was given, or as it reads at each call.
#[derive(Clone)]
pub(crate) enum Installed {
    Fixed(Rc<ActionUiAdapter>),
    /// See [`ActionsController::follow_ui_adapter`](crate::ActionsController::follow_ui_adapter).
    Following(Rc<dyn Fn() -> ActionUiAdapter>),
}

/// What was installed with `set_ui_adapter`. An id each, so installing one
/// adapter twice makes two.
#[derive(Default)]
struct Installs {
    next: Cell<u64>,
    /// Newest first.
    own: RefCell<Vec<(u64, Installed)>>,
    /// One per `set_ui_adapter(None)` still in force: the viewer's own way is
    /// off while there is one.
    turned_off: RefCell<Vec<u64>>,
}

impl Installs {
    fn id(&self) -> u64 {
        self.next.replace(self.next.get() + 1)
    }
}

pub(crate) struct ActionUi {
    cx: ActionsController,
    ports: Rc<Ports>,
    installs: Rc<Installs>,
}

impl ActionUi {
    pub(crate) fn new(cx: ActionsController, ports: Rc<Ports>) -> Self {
        ActionUi { cx, ports, installs: Rc::default() }
    }

    pub(crate) fn install(&self, adapter: Installed) -> Disposer {
        let id = self.installs.id();
        self.installs.own.borrow_mut().insert(0, (id, adapter));
        let installs = Rc::downgrade(&self.installs);
        Rc::new(move || {
            let Some(installs) = installs.upgrade() else { return };
            // Dropped after the borrow: the app's handler may run code as it goes.
            let _gone = {
                let mut own = installs.own.borrow_mut();
                own.iter().position(|(installed, _)| *installed == id).map(|at| own.remove(at))
            };
        })
    }

    /// Take every adapter out, and the viewer's own way with them until the
    /// returned disposer runs.
    pub(crate) fn turn_off(&self) -> Disposer {
        let _gone = self.installs.own.take();
        let id = self.installs.id();
        self.installs.turned_off.borrow_mut().push(id);
        let installs = Rc::downgrade(&self.installs);
        Rc::new(move || {
            if let Some(installs) = installs.upgrade() {
                installs.turned_off.borrow_mut().retain(|off| *off != id);
            }
        })
    }

    /// `adapterWith(name)`: the handler that runs, or `None` when the app
    /// installed no adapter that has it. It is the caller's own from here on:
    /// taking its adapter out while it runs changes nothing for it.
    pub(crate) fn adapter_with<H>(
        &self,
        handler: impl Fn(&ActionUiAdapter) -> Option<H>,
    ) -> Option<H> {
        // Not under the borrow: reading one that follows runs the app's code.
        let installed = self.installs.own.borrow().clone();
        installed.iter().find_map(|(_, adapter)| match adapter {
            Installed::Fixed(adapter) => handler(adapter),
            Installed::Following(read) => handler(&read()),
        })
    }

    fn turned_off(&self) -> bool {
        !self.installs.turned_off.borrow().is_empty()
    }

    /// Open an action's address. No adapter, function or host gets one that
    /// the platform's `address_of` refuses.
    pub(crate) fn open_uri(&self, uri: &str, options: &UriOptions) -> Result<UriOutcome, Error> {
        let platform = self.cx.get(&PLATFORM)?;
        if let Some(open_uri) = self.adapter_with(|adapter| adapter.open_uri.clone()) {
            let Some(address) = platform.address_of(uri) else { return Ok(UriOutcome::Refused) };
            open_uri(&address, options)?;
            return Ok(UriOutcome::Opened);
        }
        if self.turned_off() && !platform.is_replaced(PlatformFunction::OpenUri) {
            return Ok(UriOutcome::Nobody);
        }
        Ok(if platform.open_uri(uri) {
            UriOutcome::Opened
        } else if platform.address_of(uri).is_none() {
            UriOutcome::Refused
        } else {
            UriOutcome::Nobody
        })
    }

    /// Show a script's message.
    pub(crate) fn alert(
        &self,
        message: &str,
        options: &AlertOptions,
    ) -> Result<UiEffectOutcome, Error> {
        if let Some(alert) = self.adapter_with(|adapter| adapter.alert.clone()) {
            alert(message, options)?;
            return Ok(UiEffectOutcome::Done);
        }
        let platform = self.cx.get(&PLATFORM)?;
        if self.turned_off() && !platform.is_replaced(PlatformFunction::Alert) {
            return Ok(UiEffectOutcome::Nobody);
        }
        Ok(if platform.alert(message, options.title.as_deref()) {
            UiEffectOutcome::Done
        } else {
            UiEffectOutcome::Nobody
        })
    }

    /// Go to the page a script asks for. The Stage knows whether what started
    /// the script may still move the view.
    pub(crate) fn go_to_page(
        &self,
        page_index: f64,
        ui_context: &ActionUiContext,
        started_by: &StartedBy,
    ) -> Result<UiEffectOutcome, Error> {
        if let Some(goto_page) = self.adapter_with(|adapter| adapter.goto_page.clone()) {
            goto_page(page_index, ui_context)?;
            return Ok(UiEffectOutcome::Done);
        }
        let navigator = self.ports.page_navigator.borrow().clone();
        let Some(navigator) = navigator.filter(|_| !self.turned_off()) else {
            return Ok(UiEffectOutcome::Nobody);
        };
        Ok(if navigator(page_index, started_by) {
            UiEffectOutcome::Done
        } else {
            UiEffectOutcome::Withheld("the app or the user already chose a page".into())
        })
    }
}
