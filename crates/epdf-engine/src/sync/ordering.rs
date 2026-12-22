//! Which incoming record can take a place in the document
//! (`core/src/sync/ordering.ts`).
//!
//! Upstream's `SyncOrder.receive` takes the author check as a callback; here
//! the planner asks [`SyncOrder::is_unanswered`] first and runs the check
//! itself, which is the same order of events without a closure borrowing
//! the planner twice.

use indexmap::IndexMap;

use super::revision::is_later_revision;
use super::state::{Rec, SyncServerState, SyncUnansweredWrite};

/// The order a document's records are decided in (`SyncOrder`): each device
/// by revision, or a server whose answers stand.
#[derive(Debug)]
pub(crate) enum SyncOrder<'s> {
    Client,
    Server(ServerOrder<'s>),
}

/// `orderFor`: a server order when the state keeps one.
pub(crate) fn order_for(server: Option<&SyncServerState>) -> SyncOrder<'_> {
    server.map_or(SyncOrder::Client, |server| SyncOrder::Server(ServerOrder::new(server)))
}

impl<'s> SyncOrder<'s> {
    /// Whether `key` has a local write the server hasn't answered: then what
    /// arrives for it is kept aside rather than shown.
    pub fn is_unanswered(&self, key: &str) -> bool {
        match self {
            Self::Client => false,
            Self::Server(order) => order.unanswered().contains_key(key),
        }
    }

    /// Keep `row` aside for `key` when it is the newest confirmed one.
    pub fn hold(&mut self, key: &str, row: Rec) {
        if let Self::Server(order) = self {
            order.hold(key, row);
        }
    }

    /// `submit`: a local write to `key`, and the record it replaced.
    pub fn submit(&mut self, key: &str, write: SyncUnansweredWrite, previous: Option<&Rec>) {
        if let Self::Server(order) = self {
            order.submit(key, write, previous);
        }
    }

    /// `kept`: whether `record` is what this plan kept aside for `key`.
    pub fn kept(&self, key: &str, record: &Rec) -> bool {
        match self {
            Self::Client => false,
            Self::Server(order) => order.kept(key, record),
        }
    }

    /// `finish`: the server state after the plan; `None` in client order.
    pub fn finish(&self) -> Option<SyncServerState> {
        match self {
            Self::Client => None,
            Self::Server(order) => Some(order.finish()),
        }
    }

    pub fn server_mut(&mut self) -> Option<&mut ServerOrder<'s>> {
        match self {
            Self::Client => None,
            Self::Server(order) => Some(order),
        }
    }
}

/// The server's newest confirmed row, independent of the order its answers
/// arrived in (`newestConfirmed`).
pub(crate) fn newest_confirmed(row: Option<Rec>, aside: Option<Rec>) -> Option<Rec> {
    let Some(row) = row else { return aside };
    match aside {
        Some(aside) if later(&aside, &row) => Some(aside),
        _ => Some(row),
    }
}

/// Whether `left`'s revision is later than `right`'s.
fn later(left: &Rec, right: &Rec) -> bool {
    match (left.rev(), right.rev()) {
        (Some(left), right) => is_later_revision(left, right),
        (None, _) => false,
    }
}

/// What a server's answer makes of a key (`ServerOrder.answer`).
#[derive(Debug)]
pub(crate) enum Answered {
    /// `undefined`: the local value stays.
    Keeps,
    /// `null`: no row; a refused creation goes.
    Removes,
    /// The row to show.
    Shows(Rec),
}

/// A server compares confirmed rows separately from provisional local
/// revisions (`ServerOrder`).
#[derive(Debug)]
pub(crate) struct ServerOrder<'s> {
    state: &'s SyncServerState,
    writes: Option<IndexMap<String, Vec<SyncUnansweredWrite>>>,
    confirmed: IndexMap<String, Option<Rec>>,
}

impl<'s> ServerOrder<'s> {
    pub fn new(state: &'s SyncServerState) -> Self {
        Self { state, writes: None, confirmed: IndexMap::new() }
    }

    fn unanswered(&self) -> &IndexMap<String, Vec<SyncUnansweredWrite>> {
        self.writes.as_ref().unwrap_or(&self.state.unanswered)
    }

    fn writes_mut(&mut self) -> &mut IndexMap<String, Vec<SyncUnansweredWrite>> {
        let state = self.state;
        self.writes.get_or_insert_with(|| state.unanswered.clone())
    }

    fn kept(&self, key: &str, record: &Rec) -> bool {
        matches!(self.confirmed.get(key), Some(Some(row)) if std::rc::Rc::ptr_eq(row, record))
    }

    fn finish(&self) -> SyncServerState {
        let unanswered = self.unanswered().clone();
        if self.confirmed.is_empty() {
            return SyncServerState { unanswered, kept_aside: self.state.kept_aside.clone() };
        }
        let mut kept_aside = self.state.kept_aside.clone();
        // The result identifies the submitted row; only the server state
        // owns a copy.
        for (key, row) in &self.confirmed {
            match row {
                Some(row) => {
                    kept_aside.insert(key.clone(), std::rc::Rc::new((**row).clone()));
                }
                None => {
                    kept_aside.shift_remove(key);
                }
            }
        }
        SyncServerState { unanswered, kept_aside }
    }

    fn kept_aside_of(&self, key: &str) -> Option<Rec> {
        match self.confirmed.get(key) {
            Some(row) => row.clone(),
            None => self.state.kept_aside.get(key).cloned(),
        }
    }

    fn submit(&mut self, key: &str, write: SyncUnansweredWrite, previous: Option<&Rec>) {
        // Only the first outstanding edit replaces a confirmed row. Later
        // writes to this key replace provisional values.
        if !self.unanswered().contains_key(key)
            && let Some(previous) = previous
            && previous.rev().is_some_and(|rev| rev.n > 0.0)
        {
            self.hold(key, previous.clone());
        }
        let writes = self.writes_mut();
        writes.entry(key.to_owned()).or_default().push(write);
    }

    fn hold(&mut self, key: &str, row: Rec) {
        let current = self.kept_aside_of(key);
        if let Some(current) = current
            && later(&current, &row)
        {
            return;
        }
        self.confirmed.insert(key.to_owned(), Some(row));
    }

    /// The answer to `submission_id` for `key`: [`Answered::Keeps`] when the key has
    /// no such write, or a later one still unanswered (the row is kept
    /// aside); otherwise the newest of the row and what was kept aside.
    pub fn answer(
        &mut self,
        key: &str,
        submission_id: &str,
        row_of: impl FnOnce() -> Option<Rec>,
    ) -> Answered {
        let Some(pending) = self.unanswered().get(key) else { return Answered::Keeps };
        if !pending.iter().any(|write| write.submission_id == submission_id) {
            return Answered::Keeps;
        }
        let remaining: Vec<SyncUnansweredWrite> =
            pending.iter().filter(|write| write.submission_id != submission_id).cloned().collect();
        self.writes_mut();
        let row = row_of();
        if !remaining.is_empty() {
            self.writes_mut().insert(key.to_owned(), remaining);
            if let Some(row) = row {
                self.hold(key, row);
            }
            return Answered::Keeps;
        }
        self.writes_mut().shift_remove(key);
        let winner = newest_confirmed(row, self.kept_aside_of(key));
        self.confirmed.insert(key.to_owned(), None);
        winner.map_or(Answered::Removes, Answered::Shows)
    }
}
