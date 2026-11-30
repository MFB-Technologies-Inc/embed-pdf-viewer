//! Confirmed document values with pending changes replayed only in the view.
use crate::{
    Error, Promise,
    changes::{DocumentChanges, PendingChange},
    engine::DocumentHandle,
    event_hook::EventHookSource,
    page_predict::encode_page_key,
    rt,
    signal::AbortSignal,
    store::{Report, SliceLease, Store, Unsubscribe},
};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashSet,
    rc::Rc,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceStatus {
    Idle,
    Loading,
    Ready,
    Forbidden,
    Error,
}
impl ResourceStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Idle => "idle",
            Self::Loading => "loading",
            Self::Ready => "ready",
            Self::Forbidden => "forbidden",
            Self::Error => "error",
        }
    }
}
pub fn status_of_failure(e: &Error) -> ResourceStatus {
    if e.is_plugin_error(Some("permission-denied")) {
        ResourceStatus::Forbidden
    } else {
        ResourceStatus::Error
    }
}
pub fn is_resync(e: &Value) -> bool {
    matches!(e["type"].as_str(), Some("stream.desynced" | "document.versioned"))
}
pub fn change_id_of(e: &Value) -> Option<&str> {
    e.pointer("/origin/transaction/id").and_then(Value::as_str)
}
pub fn last_event_of(e: &Value) -> Option<&str> {
    let tx = e.pointer("/origin/transaction")?;
    let count = tx["count"].as_u64()?;
    (count > 0 && tx["index"].as_u64() == Some(count - 1)).then(|| tx["id"].as_str()).flatten()
}
#[derive(Clone)]
pub struct Loaded {
    pub value: Value,
    /// The load's watermark as the engine sent it (`loaded.cursor`): a
    /// queued event whose `origin.serverSequence` is `<=` it is already in the
    /// value. Any JSON value; compared as JavaScript does.
    pub cursor: Option<Value>,
}
#[derive(Clone)]
pub enum Fold<T = Value> {
    Value(Rc<T>),
    Reload,
    Pages(Vec<Value>),
}
#[derive(Clone)]
pub struct MirrorChange {
    pub cause: &'static str,
    pub event: Option<Value>,
    pub pages: Value,
    pub previous: Rc<Value>,
    pub next: Rc<Value>,
}
pub type Predict<T = Value> = Rc<dyn Fn(Rc<T>, &Value) -> Result<Rc<T>, Error>>;
pub type Load = Rc<dyn Fn(Option<Rc<dyn DocumentHandle>>, AbortSignal) -> Promise<Loaded>>;
pub type Merge = Rc<dyn Fn(Rc<Value>) -> Rc<Value>>;
pub struct MirrorSpec {
    pub name: String,
    pub initial: Value,
    pub readable: Option<Rc<dyn Fn() -> bool>>,
    pub on_demand: bool,
    pub load: Load,
    pub fold: Rc<dyn Fn(Rc<Value>, &Value) -> Result<Fold, Error>>,
    pub predict: Option<Predict>,
    pub load_pages: Option<
        Rc<dyn Fn(Option<Rc<dyn DocumentHandle>>, Vec<Value>, AbortSignal) -> Promise<Merge>>,
    >,
    pub changed: Option<Rc<dyn Fn(MirrorChange) -> Result<(), Error>>>,
    /// The JSON a store dump shows for a value, when the value itself is a
    /// stand-in for a typed one (form's shared `FieldIndex`). Called only
    /// when the store cell is serialised, never on a write.
    pub to_json: Option<Rc<dyn Fn(&Value) -> Value>>,
    /// The same value's JSON as text, byte for byte `to_json`'s, for a host
    /// that reads the store as text (`Store::state_text`, `slice_text`).
    /// Lets the stand-in write it without building the JSON value, and
    /// keep it while the value it shows stays the same. Called only when
    /// the cell's text is asked for.
    pub to_text: Option<Rc<dyn Fn(&Value) -> Rc<str>>>,
}
/// A mirror's store cell: `{ value, status }`, kept by pointer and
/// serialised only when the store is dumped (see [`cell_json`]).
pub struct MirrorCell {
    value: Rc<Value>,
    status: ResourceStatus,
    to_json: Option<Rc<dyn Fn(&Value) -> Value>>,
    to_text: Option<Rc<dyn Fn(&Value) -> Rc<str>>>,
}
/// The text of a cell leased through [`MirrorEnvironment::cell`]: a
/// [`MirrorCell`] whose spec names a `to_text`, written around it; `None`
/// (the store falls back to [`cell_json`]) for any other.
pub fn cell_text(state: &dyn std::any::Any) -> Option<String> {
    let cell = state.downcast_ref::<MirrorCell>()?;
    let to_text = cell.to_text.as_ref()?;
    let value = to_text(&cell.value);
    let status = Value::from(cell.status.as_str()).to_string();
    Some(format!("{{\"value\":{value},\"status\":{status}}}"))
}
/// The JSON of a cell leased through [`MirrorEnvironment::cell`]: a
/// [`MirrorCell`], or a plain value (a page mirror's count of writes).
pub fn cell_json(state: &dyn std::any::Any) -> Value {
    if let Some(cell) = state.downcast_ref::<MirrorCell>() {
        let value = match &cell.to_json {
            Some(to_json) => to_json(&cell.value),
            None => (*cell.value).clone(),
        };
        json!({"value":value,"status":cell.status.as_str()})
    } else {
        state.downcast_ref::<Value>().cloned().unwrap_or(Value::Null)
    }
}
impl MirrorSpec {
    pub fn new(
        name: &str,
        initial: Value,
        load: Load,
        fold: Rc<dyn Fn(Rc<Value>, &Value) -> Result<Fold, Error>>,
    ) -> Self {
        Self {
            name: name.into(),
            initial,
            load,
            fold,
            readable: None,
            on_demand: false,
            predict: None,
            load_pages: None,
            changed: None,
            to_json: None,
            to_text: None,
        }
    }
}
#[derive(Clone)]
pub struct MirrorEnvironment {
    pub doc: Option<Rc<dyn DocumentHandle>>,
    pub lifetime: AbortSignal,
    pub changes: DocumentChanges,
    /// The document's pages as the user sees them: a page mirror reads a
    /// page once the engine has it.
    pub pages: crate::page_view::PageView,
    pub events: EventHookSource<Value>,
    pub cell: Rc<dyn Fn(&str, Value) -> SliceLease>,
    pub notify: Rc<dyn Fn()>,
    pub report: Report,
}
impl MirrorEnvironment {
    /// A standalone environment for embeddings without a kernel store.
    pub fn detached(
        events: EventHookSource<Value>,
        lifetime: AbortSignal,
        changes: DocumentChanges,
    ) -> Self {
        let store = Store::new(Rc::new(|_| {}));
        Self {
            doc: None,
            lifetime,
            pages: crate::page_view::PageView::new(changes.clone(), Rc::new(|_| {})),
            changes,
            events,
            cell: Rc::new(move |name, initial| {
                store.lease_with_text(
                    name,
                    Rc::new(|_, _| None),
                    Rc::new(initial),
                    Rc::new(cell_json),
                    Some(Rc::new(cell_text)),
                    None,
                )
            }),
            notify: Rc::new(|| {}),
            report: Rc::new(|_| {}),
        }
    }
}
#[derive(Clone)]
pub struct Mirror(Rc<Inner>);
/// `wanted`: what is read next.
enum Wanted {
    /// Nothing was asked for.
    Nothing,
    /// A full load.
    All,
    /// `PagesWanted`: the pages to read next, each once (by page key, in the
    /// order first asked for), and the changes kept until that read lands.
    Pages { pages: indexmap::IndexMap<String, Value>, kept_for: Vec<String> },
}
/// A change of this session the mirror still shows, and the full loads
/// started before it was kept (`after`).
type KeptChange = (PendingChange, u64);
struct Inner {
    spec: MirrorSpec,
    env: MirrorEnvironment,
    cell: SliceLease,
    value: RefCell<Rc<Value>>,
    status: Cell<ResourceStatus>,
    started: Cell<bool>,
    /// The reads, one at a time, until nothing more was asked for.
    running: RefCell<Option<Promise<()>>>,
    /// What is read next: everything, or some pages.
    wanted: RefCell<Wanted>,
    /// Whether the read that runs is a full load.
    loading_all: Cell<bool>,
    /// Those who wait for the full loads asked for: settled with the outcome
    /// of the last one.
    full_load: RefCell<Option<(Promise<()>, rt::Resolver<()>)>>,
    /// `Some` while a full load runs: the events to replay after it lands.
    queued: RefCell<Option<Vec<Value>>>,
    /// `Some` while a page reload runs: the events folded since it started,
    /// to fold over what it reads.
    folded_since: RefCell<Option<Vec<Value>>>,
    /// How many full loads have started.
    loads: Cell<u64>,
    /// Changes of this session the engine answered and the value doesn't
    /// hold yet: a fold asked to read again, and that read hasn't landed.
    waiting: RefCell<indexmap::IndexMap<String, KeptChange>>,
    /// The value as it is drawn while a change waits: with what the change
    /// shows in the place of its event, and every event confirmed since
    /// folded over that. `None` when no change waits.
    drawn: RefCell<Option<Rc<Value>>>,
    /// Changes of this session whose events wait for the full load that
    /// runs: shown over what is drawn until it lands.
    kept: RefCell<indexmap::IndexMap<String, KeptChange>>,
    folded: RefCell<HashSet<String>>,
    version: Cell<u64>,
    memo: RefCell<Option<(Rc<Value>, u64, u64, Rc<Value>)>>,
    subscription: RefCell<Option<Unsubscribe>>,
}
impl Mirror {
    pub fn new(spec: MirrorSpec, env: MirrorEnvironment) -> Self {
        let shown = match &spec.to_json {
            Some(to_json) => to_json(&spec.initial),
            None => spec.initial.clone(),
        };
        let cell =
            (env.cell)(&format!("mirror/{}", spec.name), json!({"value":shown,"status":"idle"}));
        let initial = Rc::new(spec.initial.clone());
        let this = Self(Rc::new(Inner {
            spec,
            env: env.clone(),
            cell: cell.clone(),
            value: RefCell::new(initial),
            status: Cell::new(ResourceStatus::Idle),
            started: Cell::new(false),
            running: RefCell::new(None),
            wanted: RefCell::new(Wanted::Nothing),
            loading_all: Cell::new(false),
            full_load: RefCell::new(None),
            queued: RefCell::new(None),
            folded_since: RefCell::new(None),
            loads: Cell::new(0),
            waiting: RefCell::default(),
            drawn: RefCell::new(None),
            kept: RefCell::default(),
            folded: RefCell::new(HashSet::new()),
            version: Cell::new(0),
            memo: RefCell::new(None),
            subscription: RefCell::new(None),
        }));
        let weak = Rc::downgrade(&this.0);
        let off = env.events.on(move |e| {
            if let Some(inner) = weak.upgrade() {
                Mirror(inner).event(e);
            }
            Ok(())
        });
        *this.0.subscription.borrow_mut() = Some(off.clone());
        env.lifetime.on_abort(Rc::new(move |_| {
            cell.revoke();
            off.call();
        }));
        this
    }
    pub fn get(&self) -> Rc<Value> {
        self.0.value.borrow().clone()
    }
    pub fn get_status(&self) -> ResourceStatus {
        self.0.status.get()
    }
    fn live(&self) -> bool {
        self.0.cell.live() && !self.0.env.lifetime.aborted()
    }
    fn bump(&self) {
        self.0.version.set(self.0.version.get() + 1);
    }
    fn write(&self, value: Rc<Value>, status: ResourceStatus) -> bool {
        if !self.live() {
            return false;
        }
        *self.0.value.borrow_mut() = value.clone();
        self.0.status.set(status);
        let (to_json, to_text) = (self.0.spec.to_json.clone(), self.0.spec.to_text.clone());
        self.0.cell.write(Rc::new(MirrorCell { value, status, to_json, to_text }))
    }
    fn announce(&self, change: MirrorChange) {
        if let Some(f) = &self.0.spec.changed
            && let Err(e) = f(change)
        {
            (self.0.env.report)(&e);
        }
    }
    pub fn view(&self) -> Rc<Value> {
        let value = self.get();
        let Some(predict) = &self.0.spec.predict else { return value };
        let from = self.0.drawn.borrow().clone().unwrap_or(value);
        let version = self.0.env.changes.version();
        let kept_version = self.0.version.get();
        if let Some((old, v, k, view)) = &*self.0.memo.borrow()
            && Rc::ptr_eq(old, &from)
            && *v == version
            && *k == kept_version
        {
            return view.clone();
        }
        let kept: Vec<PendingChange> =
            self.0.kept.borrow().values().map(|(c, _)| c.clone()).collect();
        // `held`: what the view doesn't replay: the value holds it, or it is
        // drawn in its place.
        let shown = {
            let (folded, waiting) = (self.0.folded.borrow(), self.0.waiting.borrow());
            showing_held(&self.0.env.changes, &kept, |id| {
                folded.contains(id) || waiting.contains_key(id)
            })
        };
        let view = replay(from.clone(), shown, predict, &self.0.env.report);
        *self.0.memo.borrow_mut() = Some((from, version, kept_version, view.clone()));
        view
    }
    /// `changeOf(event)`: the change of this session an event belongs to,
    /// also once it was answered and left the queue.
    fn change_of(&self, event: &Value) -> Option<PendingChange> {
        self.0.spec.predict.as_ref()?;
        let id = change_id_of(event)?;
        self.0
            .env
            .changes
            .find(id)
            .or_else(|| self.0.waiting.borrow().get(id).map(|(c, _)| c.clone()))
            .or_else(|| self.0.kept.borrow().get(id).map(|(c, _)| c.clone()))
    }
    /// `keepUntilLoaded(event)`: show the change of an event that waits for
    /// the running load, until that load lands.
    fn keep_until_loaded(&self, event: &Value) {
        let Some(change) = self.change_of(event) else { return };
        // One that waits for a read is drawn in its place already.
        if self.0.waiting.borrow().contains_key(change.op_id()) {
            return;
        }
        let after = self.0.loads.get().saturating_sub(1);
        self.0.kept.borrow_mut().insert(change.op_id().into(), (change, after));
        self.bump();
    }
    /// `releaseLoadedBy(load)`.
    fn release_loaded_by(&self, load: u64) {
        let released = {
            let mut kept = self.0.kept.borrow_mut();
            let before = kept.len();
            kept.retain(|_, (_, after)| *after >= load);
            kept.len() != before
        };
        if released {
            self.bump();
            (self.0.env.notify)();
        }
    }
    /// `drawOver(from, change)`: `from` with what a waiting change shows.
    fn draw_over(&self, from: Rc<Value>, change: &PendingChange) -> Rc<Value> {
        let predict = self.0.spec.predict.as_ref().expect("a mirror that predicts");
        replay(from, vec![change.clone()], predict, &self.0.env.report)
    }
    /// `foldDrawn(from, event)`: an event folded over what is drawn. One that
    /// can't be folded there leaves it as it is.
    fn fold_drawn(&self, from: Rc<Value>, event: &Value) -> Rc<Value> {
        match (self.0.spec.fold)(from.clone(), event) {
            Ok(Fold::Value(next)) => next,
            _ => from,
        }
    }
    /// `commit(next, change)`: write a folded value. False when it is the
    /// value already, or the instance closed.
    fn commit(&self, next: Rc<Value>, event: &Value) -> bool {
        let previous = self.get();
        if Rc::ptr_eq(&previous, &next) {
            return false;
        }
        if !self.write(next.clone(), self.get_status()) {
            return false;
        }
        self.announce(MirrorChange {
            cause: "event",
            event: Some(event.clone()),
            pages: Value::Null,
            previous,
            next,
        });
        true
    }
    /// `reloadInBackground()`: `void refresh().catch(() => {})`.
    fn reload_in_background(&self) {
        self.refresh().ignore();
    }
    /// `reloadPagesInBackground(pages, waitingFor)`: read these pages now, or
    /// with whatever else is asked for while a read runs.
    fn reload_pages_in_background(&self, pages: &[Value], waiting_for: Option<String>) {
        {
            let mut wanted = self.0.wanted.borrow_mut();
            // A full load that comes next reads them too.
            if !matches!(*wanted, Wanted::All) {
                if matches!(*wanted, Wanted::Nothing) {
                    *wanted =
                        Wanted::Pages { pages: indexmap::IndexMap::new(), kept_for: Vec::new() };
                }
                if let Wanted::Pages { pages: wanted_pages, kept_for } = &mut *wanted {
                    for page in pages {
                        // `encodePageKey(page)`; a ref that has no key keeps
                        // its JSON as one.
                        let key = encode_page_key(page).unwrap_or_else(|_| page.to_string());
                        wanted_pages.insert(key, page.clone());
                    }
                    if let Some(id) = waiting_for {
                        kept_for.push(id);
                    }
                }
            }
        }
        self.read();
    }
    /// `readFor(asked, event)`: an event that can't be folded: read what it
    /// asks for. Its change, when it is one of ours, waits for that read: the
    /// caller draws it in the event's place.
    fn read_for(&self, asked: Fold, event: &Value) -> Option<PendingChange> {
        let change = self.change_of(event);
        if let Some(change) = &change {
            let id = change.op_id().to_string();
            self.0.waiting.borrow_mut().insert(id.clone(), (change.clone(), self.0.loads.get()));
            self.0.kept.borrow_mut().shift_remove(&id);
            self.bump();
        }
        match (asked, &self.0.spec.load_pages) {
            (Fold::Pages(pages), Some(_)) => self
                .reload_pages_in_background(&pages, change.as_ref().map(|c| c.op_id().to_string())),
            _ => self.reload_in_background(),
        }
        change
    }
    /// `reloadPages(request)`.
    async fn reload_pages(&self, pages: indexmap::IndexMap<String, Value>, kept_for: Vec<String>) {
        let pages: Vec<Value> = pages.into_values().collect();
        // What the read is merged into: the value from before the events that
        // arrive while it runs, and what was drawn then, when a change waits
        // for another read than this one.
        let base = self.get();
        let others = self.0.waiting.borrow().keys().any(|id| !kept_for.contains(id));
        let drawn_base = if others { self.0.drawn.borrow().clone() } else { None };
        *self.0.folded_since.borrow_mut() = Some(Vec::new());
        let load = self.0.spec.load_pages.clone().expect("a mirror that reads pages");
        let result = load(self.0.env.doc.clone(), pages.clone(), self.0.env.lifetime.clone()).await;
        let since = self.0.folded_since.borrow_mut().take().unwrap_or_default();
        let (mut next, mut next_drawn) = match result {
            Ok(merge) => {
                if !self.live() {
                    return;
                }
                (merge(base), drawn_base.map(|d| merge(d)))
            }
            Err(error) => {
                if error.is_plugin_error(Some("instance-closed")) || !self.live() {
                    return;
                }
                (self.0.env.report)(&error);
                // What a page read couldn't read, a full load does.
                self.want_all();
                return;
            }
        };
        // The engine may have made the read before the events that arrived
        // meanwhile. Folded over what it read, in the order they arrived,
        // each holds in the value once, as it did when it was folded at
        // arrival. One that can't be folded there is read for next, and drawn.
        let mut waiting_on: HashSet<String> = HashSet::new();
        for event in &since {
            match (self.0.spec.fold)(next.clone(), event) {
                Err(error) => {
                    (self.0.env.report)(&error);
                    self.want_all();
                }
                Ok(Fold::Value(value)) => {
                    next = value;
                    if let Some(drawn) = next_drawn {
                        next_drawn = Some(self.fold_drawn(drawn, event));
                    }
                }
                Ok(reload) => {
                    let Some(change) = self.read_for(reload, event) else { continue };
                    waiting_on.insert(change.op_id().into());
                    let from = next_drawn.unwrap_or_else(|| next.clone());
                    next_drawn = Some(self.draw_over(from, &change));
                }
            }
        }
        // What the read brought holds the changes it was for, but one that
        // waits for the next read too.
        {
            let mut waiting = self.0.waiting.borrow_mut();
            for id in &kept_for {
                if !waiting_on.contains(id) {
                    waiting.shift_remove(id);
                }
            }
        }
        let previous = self.get();
        *self.0.drawn.borrow_mut() =
            if self.0.waiting.borrow().is_empty() { None } else { next_drawn };
        self.bump();
        self.write(next.clone(), self.get_status());
        self.announce(MirrorChange {
            cause: "load",
            event: None,
            pages: json!(pages),
            previous,
            next,
        });
        (self.0.env.notify)();
    }
    fn event(&self, event: &Value) {
        if !self.live() {
            return;
        }
        if is_resync(event) {
            if self.0.started.get() {
                self.reload_in_background();
            }
            return;
        }
        if self.0.queued.borrow().is_some() {
            // Folded once the running load lands: shown until then.
            self.0.queued.borrow_mut().as_mut().unwrap().push(event.clone());
            self.keep_until_loaded(event);
        } else {
            // Noted before it is folded: whoever is told of it may send the
            // next event at once, and that one arrived after it. An event
            // that starts a page reload finds none running.
            if let Some(since) = self.0.folded_since.borrow_mut().as_mut() {
                since.push(event.clone());
            }
            self.apply(event);
        }
    }
    /// `applyEvent(event)`.
    fn apply(&self, event: &Value) {
        let previous = self.get();
        let folded = (self.0.spec.fold)(previous, event);
        match folded {
            Err(error) => {
                (self.0.env.report)(&error);
                if !self.0.spec.on_demand || self.0.started.get() {
                    self.reload_in_background();
                }
            }
            Ok(Fold::Value(next)) => {
                if self.0.spec.predict.is_some()
                    && let Some(id) = last_event_of(event)
                    && self.0.env.changes.find(id).is_some()
                {
                    let mut folded = self.0.folded.borrow_mut();
                    folded.retain(|id| self.0.env.changes.find(id).is_some());
                    if folded.insert(id.into()) {
                        self.bump();
                    }
                }
                // What is drawn takes the event too, before anything is told
                // the value changed.
                let mut redrawn = false;
                let drawn = self.0.drawn.borrow().clone();
                if let Some(drawn) = drawn {
                    let next = self.fold_drawn(drawn.clone(), event);
                    redrawn = !Rc::ptr_eq(&next, &drawn);
                    *self.0.drawn.borrow_mut() = Some(next);
                    self.bump();
                }
                let written = self.commit(next, event);
                if redrawn && !written {
                    (self.0.env.notify)();
                }
            }
            Ok(reload) => {
                // An on-demand mirror nobody has asked for reads everything
                // fresh when someone does.
                if self.0.spec.on_demand && !self.0.started.get() {
                    return;
                }
                let Some(change) = self.read_for(reload, event) else { return };
                let from = self.0.drawn.borrow().clone().unwrap_or_else(|| self.get());
                let drawn = self.draw_over(from, &change);
                *self.0.drawn.borrow_mut() = Some(drawn);
                self.bump();
                (self.0.env.notify)();
            }
        }
    }
    /// `replayQueued(skips)`: fold the events that waited for a full load, in
    /// the order they arrived. One that arrives meanwhile (whoever is told of
    /// a change may send it at once) waits behind them.
    fn replay_queued(&self, skips: impl Fn(&Value) -> bool) {
        let mut index = 0;
        loop {
            let event = self.0.queued.borrow().as_ref().and_then(|q| q.get(index).cloned());
            let Some(event) = event else { break };
            if !skips(&event) {
                self.apply(&event);
            }
            index += 1;
        }
        *self.0.queued.borrow_mut() = None;
    }
    async fn load_once(&self) -> Result<(), Error> {
        if self.0.spec.readable.as_ref().is_some_and(|f| !f()) {
            self.write(self.get(), ResourceStatus::Forbidden);
            return Ok(());
        }
        if self.get_status() != ResourceStatus::Ready {
            self.write(self.get(), ResourceStatus::Loading);
        }
        let load = self.0.loads.get() + 1;
        self.0.loads.set(load);
        *self.0.queued.borrow_mut() = Some(vec![]);
        let result = (self.0.spec.load)(self.0.env.doc.clone(), self.0.env.lifetime.clone()).await;
        match result {
            Err(error) => {
                if !self.live() || error.is_plugin_error(Some("instance-closed")) {
                    *self.0.queued.borrow_mut() = None;
                    return Ok(());
                }
                self.write(self.get(), status_of_failure(&error));
                self.replay_queued(|_| false);
                // The value holds the changes whose events waited: they are
                // no longer shown over it.
                self.release_loaded_by(load + 1);
                Err(error)
            }
            Ok(loaded) => {
                if !self.live() {
                    *self.0.queued.borrow_mut() = None;
                    return Ok(());
                }
                let previous = self.get();
                // The load holds every change that waited for a read. What
                // waits from here on, the replay finds.
                self.0.waiting.borrow_mut().clear();
                *self.0.drawn.borrow_mut() = None;
                self.bump();
                let next = Rc::new(loaded.value);
                self.write(next.clone(), ResourceStatus::Ready);
                self.announce(MirrorChange {
                    cause: "load",
                    event: None,
                    pages: json!("all"),
                    previous,
                    next,
                });
                // `mirror.ts`: `cursor = loaded.cursor ?? null`; an event
                // with an `origin` skips when `serverSequence <= cursor`.
                let cursor =
                    loaded.cursor.as_ref().filter(|c| !c.is_null() && !crate::is_undefined(c));
                self.replay_queued(|e| match (cursor, e.get("origin")) {
                    (Some(cursor), Some(origin)) => {
                        let server = origin.get("serverSequence");
                        !matches!(server, Some(Value::Null)) && js_less_or_equal(server, cursor)
                    }
                    _ => false,
                });
                self.release_loaded_by(load);
                Ok(())
            }
        }
    }
    /// `loadAll()`: a full load, then its outcome for those who wait, unless
    /// another was asked for meanwhile.
    async fn load_all(&self) {
        self.0.loading_all.set(true);
        let result = rt::returned(self.load_once()).await;
        self.0.loading_all.set(false);
        if matches!(*self.0.wanted.borrow(), Wanted::All) && self.live() {
            return;
        }
        let waiting = self.0.full_load.borrow_mut().take();
        if let Some((_, resolver)) = waiting {
            resolver.settle(result);
        }
    }
    /// `readWanted()`: one read after another, until nothing more was asked
    /// for.
    async fn read_wanted(&self) {
        loop {
            let next = std::mem::replace(&mut *self.0.wanted.borrow_mut(), Wanted::Nothing);
            match next {
                Wanted::Nothing => break,
                Wanted::All => rt::returned(self.load_all()).await,
                Wanted::Pages { pages, kept_for } => {
                    rt::returned(self.reload_pages(pages, kept_for)).await
                }
            }
            if !self.live() {
                *self.0.wanted.borrow_mut() = Wanted::Nothing;
            }
        }
        // In the same step as the last look at `wanted`: what is asked for
        // after it starts anew.
        self.0.running.borrow_mut().take();
        // A full load the closing instance dropped: those who wait for it
        // wait no longer.
        let waiting = self.0.full_load.borrow_mut().take();
        if let Some((_, resolver)) = waiting {
            resolver.resolve(());
        }
    }
    /// `read()`: read what was asked for, or leave it to the reads that run:
    /// one read at a time, so a read never lands after one that started later.
    fn read(&self) {
        if self.0.running.borrow().is_some() {
            return;
        }
        let (promise, ended) = Promise::pending();
        // Named before its first step runs: whatever that step makes ask
        // again joins it.
        *self.0.running.borrow_mut() = Some(promise);
        let this = self.clone();
        rt::spawn(async move {
            this.read_wanted().await;
            // `readWanted().then(ended, ended)`: the reaction takes a turn
            // after the async function's promise settles.
            rt::tick().await;
            ended.resolve(());
        });
    }
    /// `wantAll()`: a full load comes next, whatever pages were asked for.
    fn want_all(&self) {
        self.0.started.set(true);
        *self.0.wanted.borrow_mut() = Wanted::All;
    }
    /// `whenLoaded()`: settles with the full load that runs or comes next:
    /// page reloads after it are not waited for.
    fn when_loaded(&self) -> Promise<()> {
        let mut slot = self.0.full_load.borrow_mut();
        if slot.is_none() {
            *slot = Some(Promise::pending());
        }
        slot.as_ref().unwrap().0.clone()
    }
    pub fn refresh(&self) -> Promise<()> {
        self.want_all();
        let loaded = self.when_loaded();
        self.read();
        loaded
    }
    pub fn ensure_loaded(&self) -> Promise<()> {
        // A full load that runs, or comes next, is shared.
        if self.0.loading_all.get() || matches!(*self.0.wanted.borrow(), Wanted::All) {
            return self.when_loaded();
        }
        if self.get_status() == ResourceStatus::Ready {
            return Promise::resolved(());
        }
        self.refresh()
    }
    pub fn start(&self) {
        if !self.0.started.get() && !self.0.spec.on_demand {
            self.reload_in_background();
        }
    }
    /// `settled()`: `while (running) await running`.
    pub fn settled(&self) -> Promise<()> {
        let this = self.clone();
        Promise::spawn(async move {
            loop {
                let running = this.0.running.borrow().clone();
                let Some(running) = running else { break };
                let _ = running.await;
            }
            Ok(())
        })
    }
}
pub(crate) fn showing(
    changes: &DocumentChanges,
    kept: &[PendingChange],
    folded: &HashSet<String>,
) -> Vec<PendingChange> {
    showing_held(changes, kept, |id| folded.contains(id))
}
/// `showingWith(changes, kept, held)`: the queue's changes but the ones
/// `held` names, and the kept ones, each once, in staging order.
pub(crate) fn showing_held(
    changes: &DocumentChanges,
    kept: &[PendingChange],
    held: impl Fn(&str) -> bool,
) -> Vec<PendingChange> {
    let mut shown: Vec<_> = changes.shown().into_iter().filter(|e| !held(e.op_id())).collect();
    for e in kept {
        if let Some(i) = shown.iter().position(|c| c.op_id() == e.op_id()) {
            shown[i] = e.clone();
        } else {
            shown.push(e.clone());
        }
    }
    shown.sort_by_key(PendingChange::seq);
    shown
}
pub(crate) fn replay<T>(
    value: Rc<T>,
    changes: Vec<PendingChange>,
    predict: &Predict<T>,
    report: &Report,
) -> Rc<T> {
    let mut next = value.clone();
    for c in changes {
        for op in c.shows() {
            match predict(next, &op) {
                Ok(v) => next = v,
                Err(e) => {
                    report(&e);
                    return value;
                }
            }
        }
    }
    next
}

// ── JavaScript's `<=` ───────────────────────────────────────────────────────

/// JavaScript's `a <= b` on JSON values (`undefined` for `None` and the
/// `$undefined` marker): two strings compare by UTF-16 code units, anything
/// else compares as numbers after `ToPrimitive` and `ToNumber`, and a NaN on
/// either side is never `<=`.
pub fn js_less_or_equal(a: Option<&Value>, b: &Value) -> bool {
    let a = a.filter(|v| !crate::is_undefined(v));
    let b = Some(b).filter(|v| !crate::is_undefined(v));
    let (Some(a), Some(b)) = (a.map(to_primitive), b.map(to_primitive)) else {
        return false;
    };
    if let (Value::String(a), Value::String(b)) = (&a, &b) {
        return a.encode_utf16().cmp(b.encode_utf16()) != std::cmp::Ordering::Greater;
    }
    let (a, b) = (to_number(&a), to_number(&b));
    a <= b
}

/// `ToPrimitive` with the default hint: an array joins its elements with
/// commas, any other object is `"[object Object]"`.
fn to_primitive(value: &Value) -> Value {
    match value {
        Value::Array(_) | Value::Object(_) => Value::String(to_js_string(value)),
        other => other.clone(),
    }
}

fn to_js_string(value: &Value) -> String {
    match value {
        Value::Null => "null".into(),
        Value::Bool(b) => b.to_string(),
        Value::Number(n) => crate::js::number_to_string(n.as_f64().unwrap_or(f64::NAN)),
        Value::String(s) => s.clone(),
        Value::Array(items) => items
            .iter()
            .map(|item| match item {
                Value::Null => String::new(),
                item if crate::is_undefined(item) => String::new(),
                item => to_js_string(item),
            })
            .collect::<Vec<_>>()
            .join(","),
        Value::Object(_) => "[object Object]".into(),
    }
}

/// `ToNumber` on a primitive.
fn to_number(value: &Value) -> f64 {
    match value {
        Value::Null => 0.0,
        Value::Bool(b) => f64::from(u8::from(*b)),
        Value::Number(n) => n.as_f64().unwrap_or(f64::NAN),
        Value::String(s) => string_to_number(s),
        _ => f64::NAN,
    }
}

/// JavaScript's WhiteSpace and LineTerminator code points, which
/// `StringToNumber` trims. Not `char::is_whitespace`: U+0085 is white space to
/// Rust and not to JavaScript.
pub fn is_js_white_space(c: char) -> bool {
    matches!(
        c,
        '\u{9}'..='\u{d}'
            | ' '
            | '\u{a0}'
            | '\u{1680}'
            | '\u{2000}'..='\u{200a}'
            | '\u{2028}'
            | '\u{2029}'
            | '\u{202f}'
            | '\u{205f}'
            | '\u{3000}'
            | '\u{feff}'
    )
}

/// `StringToNumber`: surrounding white space ignored, empty is 0, a signed
/// decimal literal or `Infinity`, or an unsigned `0x`/`0o`/`0b` integer;
/// anything else is NaN.
pub fn string_to_number(s: &str) -> f64 {
    let t = s.trim_matches(is_js_white_space);
    if t.is_empty() {
        return 0.0;
    }
    for (prefix, radix) in [("0x", 16), ("0X", 16), ("0o", 8), ("0O", 8), ("0b", 2), ("0B", 2)] {
        if let Some(digits) = t.strip_prefix(prefix) {
            if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
                return f64::NAN;
            }
            return digits
                .chars()
                .fold(0.0, |n, c| n * f64::from(radix) + f64::from(c.to_digit(radix).unwrap()));
        }
    }
    let unsigned = t.strip_prefix(['+', '-']).unwrap_or(t);
    if unsigned == "Infinity" {
        return if t.starts_with('-') { f64::NEG_INFINITY } else { f64::INFINITY };
    }
    let decimal = !unsigned.is_empty()
        && unsigned.chars().all(|c| c.is_ascii_digit() || matches!(c, '.' | 'e' | 'E' | '+' | '-'))
        && unsigned.chars().next().is_some_and(|c| c.is_ascii_digit() || c == '.');
    if !decimal {
        return f64::NAN;
    }
    t.parse::<f64>().unwrap_or(f64::NAN)
}

#[cfg(test)]
mod tests {
    use super::js_less_or_equal;
    use serde_json::{Value, json};

    fn le(a: Value, b: Value) -> bool {
        js_less_or_equal(Some(&a), &b)
    }

    #[test]
    fn numbers_compare_numerically() {
        assert!(le(json!(2), json!(3)));
        assert!(le(json!(3), json!(3)));
        assert!(!le(json!(4), json!(3)));
        assert!(le(json!(-1.5), json!(0)));
    }

    #[test]
    fn strings_compare_by_utf16_code_units() {
        assert!(le(json!("2"), json!("2")));
        assert!(le(json!("abc"), json!("abd")));
        assert!(!le(json!("abd"), json!("abc")));
        // Not numerically: "10" sorts before "9".
        assert!(le(json!("10"), json!("9")));
        assert!(!le(json!("9"), json!("10")));
        // By code point U+FF61 is below U+1F600; by UTF-16 unit it is above
        // the emoji's high surrogate U+D83D, as JavaScript compares.
        assert!(le(json!("\u{1F600}"), json!("\u{FF61}")));
        assert!(!le(json!("\u{FF61}"), json!("\u{1F600}")));
    }

    #[test]
    fn mixed_types_compare_as_numbers() {
        assert!(!le(json!("10"), json!(9)));
        assert!(le(json!("9"), json!(10)));
        assert!(le(json!(" 7 "), json!(7)));
        assert!(le(json!(null), json!(0)));
        assert!(le(json!(true), json!(1)));
        assert!(le(json!(""), json!(0)));
        assert!(le(json!("0x10"), json!(16)));
        assert!(le(json!([5]), json!(5)));
    }

    #[test]
    fn string_to_number_reads_as_javascript_number_does() {
        use super::string_to_number;
        for (text, expected) in [
            ("1.5", 1.5),
            ("Infinity", f64::INFINITY),
            ("-Infinity", f64::NEG_INFINITY),
            ("+Infinity", f64::INFINITY),
            (" 12 ", 12.0),
            ("", 0.0),
            ("0x1f", 31.0),
            ("1e3", 1000.0),
            (".5", 0.5),
        ] {
            assert_eq!(string_to_number(text), expected, "{text:?}");
        }
        let zero = string_to_number("-0");
        assert!(zero == 0.0 && zero.is_sign_negative());
        for text in ["NaN", "inf", "infinity", "1_0", "0x", "-0x1", "abc", "\u{85}1"] {
            assert!(string_to_number(text).is_nan(), "{text:?}");
        }
    }

    #[test]
    fn only_javascript_white_space_is_trimmed() {
        assert!(le(json!("\u{3000}7\u{feff}\n"), json!(7)));
        // U+0085 (NEXT LINE) is white space to Rust, not to JavaScript.
        assert!(!le(json!("\u{85}7"), json!(7)));
        assert!(!le(json!("7\u{85}"), json!(7)));
    }

    #[test]
    fn nan_and_undefined_are_never_le() {
        assert!(!le(json!("abc"), json!(5)));
        assert!(!le(json!(5), json!("abc")));
        assert!(!le(json!({}), json!(5)));
        assert!(!le(json!("inf"), json!(5)));
        assert!(!js_less_or_equal(None, &json!(5)));
        assert!(!le(json!({ "$undefined": true }), json!(5)));
        assert!(!le(json!(5), json!({ "$undefined": true })));
    }
}
