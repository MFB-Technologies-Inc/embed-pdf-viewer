//! The cursor and the controls currently able to receive it.
//!
//! A control says that it took or lost the cursor, never why. This service
//! knows: it remembers what put the cursor in a box, or hid the one it was in,
//! until the control's focus or blur arrives. That can be much later: a window
//! the user isn't in says it when they come to it.
use crate::{
    controller::Core,
    model::{field_by_ref, field_key_of, shared_field_by_key, shown_on_screen, widget_row_of},
    read::fields::widget_object_of,
    services::scripting::the_user,
    value::number_key,
};
use epdf_geometry::Rect;
use epdf_kernel::{Error, Unsubscribe};
use epdf_plugin_actions::{StartedBy, StartedView};
use epdf_plugin_stage::{PageTarget, RevealOptions, STAGE};
use serde_json::{Value, json};
use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

/// `FormFocusTarget`: a box's control, lent while it's on screen.
///
/// `takes_cursor` is asked each time the cursor is about to move: a box that
/// holds nothing to focus says no (a signature field with nothing to sign
/// it, a control of an app's own with no element Tab stops at), and
/// `focus()`, `focusNext()` and Tab pass over its field. A target without it
/// takes the cursor. `focus` takes the cursor (`select` selects a text box's
/// text) and answers `false` when nothing took it after all: the cursor
/// then passes over the box, as over one that says it takes none.
#[derive(Clone)]
pub struct FocusTarget {
    pub takes_cursor: Option<Rc<dyn Fn() -> bool>>,
    pub focus: Rc<dyn Fn(bool) -> bool>,
}

impl FocusTarget {
    /// A target that always takes the cursor, `focus` its one call.
    pub fn new(focus: impl Fn(bool) + 'static) -> FocusTarget {
        FocusTarget {
            takes_cursor: None,
            focus: Rc::new(move |select| {
                focus(select);
                true
            }),
        }
    }

    /// Whether two targets are the one lent target.
    fn same(&self, other: &FocusTarget) -> bool {
        Rc::ptr_eq(&self.focus, &other.focus)
    }
}

/// `takes(target)`: every control takes the cursor that doesn't say it
/// takes none.
fn takes(target: &FocusTarget) -> bool {
    target.takes_cursor.as_ref().is_none_or(|takes| takes())
}

/// A page's object number, as JSON has it.
fn page_number_of(page: &Value) -> Option<u32> {
    page["objectNumber"].as_f64().map(|number| number as u32)
}

/// `CursorEntry`: how the cursor goes into a box.
#[derive(Clone)]
pub(crate) struct CursorEntry {
    /// Select a text box's text, so typing replaces it.
    pub select: bool,
    /// Who moves it: the focus and blur scripts it causes count for them.
    pub started_by: StartedBy,
    /// Whether a box that isn't in view may be brought into it, asked only
    /// for such a box.
    pub may_move_view: Option<Rc<dyn Fn() -> bool>>,
    /// Where the cursor goes instead, if the box comes in holding nothing to
    /// focus.
    pub onward: Option<Rc<dyn Fn()>>,
}

/// `Cause`: a box, and what put the cursor in it or hid it.
struct Cause {
    widget: f64,
    started_by: StartedBy,
}

/// `CursorMove`: what became of a move to a box.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CursorMove {
    /// The cursor is in the box, or goes in when its control arrives.
    Taken,
    /// Its control takes no cursor: the move passes over the box.
    Declined,
    /// No Stage can bring it into view, or what asked for it may not move the
    /// view.
    Unreachable,
}

/// A box asked for that isn't on screen yet.
struct Pending {
    widget: f64,
    page: Option<u32>,
    entry: CursorEntry,
    /// Ends the wait for its page.
    expire: RefCell<Option<Unsubscribe>>,
    /// Ends the turn a box that came in with nothing to focus is given,
    /// while it has one.
    settle: RefCell<Option<Unsubscribe>>,
}

#[derive(Default)]
pub(crate) struct Cursor {
    targets: RefCell<HashMap<String, FocusTarget>>,
    pending: RefCell<Option<Rc<Pending>>>,
    leaving: RefCell<Option<Unsubscribe>>,
    last: Cell<Option<f64>>,
    /// The box the cursor was last put in, until its control says it took it.
    entered: RefCell<Option<Rc<Cause>>>,
    /// The box the cursor is in, once something hid it.
    hidden: RefCell<Option<Cause>>,
}
impl Core {
    pub(crate) fn wire_cursor(&self) -> Result<(), Error> {
        let weak = self.weak();
        self.cx.on_state_change(move |next, previous| {
            if next.get("focused") == previous.get("focused") {
                return Ok(());
            }
            if let Some(core) = weak.upgrade() {
                let index = core.view();
                let focused = next.get("focused");
                let field = focused
                    .and_then(|f| f.get("field"))
                    .and_then(Value::as_str)
                    .and_then(|key| shared_field_by_key(&index, key))
                    .map(|f| (**f).clone());
                let row = focused
                    .and_then(|f| f.get("widget"))
                    .and_then(Value::as_f64)
                    .and_then(|n| widget_row_of(&index, n));
                core.events
                    .focus_changed
                    .emit(&json!({"field":field,"widget":row.and_then(|r|r.get("ref"))}));
            }
            Ok(())
        });
        let weak = self.weak();
        self.cx.cleanup_fn(move || {
            if let Some(core) = weak.upgrade() {
                core.clear_pending_focus();
                core.cursor.targets.borrow_mut().clear();
                let cancel = core.cursor.leaving.borrow_mut().take();
                if let Some(cancel) = cancel {
                    cancel.call();
                }
            }
        });
        Ok(())
    }
    /// `enter(target, widget, entry)`: put the cursor in a control; `false`
    /// when it takes none (it says so, or nothing in it took it). A control may
    /// say it has the cursor before `focus` returns.
    fn enter(&self, target: &FocusTarget, widget: f64, entry: &CursorEntry) -> bool {
        if !takes(target) {
            return false;
        }
        let cause = Rc::new(Cause { widget, started_by: entry.started_by.clone() });
        *self.cursor.entered.borrow_mut() = Some(cause.clone());
        if (target.focus)(entry.select) {
            return true;
        }
        let mut entered = self.cursor.entered.borrow_mut();
        if entered.as_ref().is_some_and(|now| Rc::ptr_eq(now, &cause)) {
            *entered = None;
        }
        false
    }

    /// `whoLeft(widget)`: who took the cursor out of a box: what put it in
    /// another, what hid the box, else the user.
    fn who_left(&self, widget: f64) -> StartedBy {
        if let Some(entered) = &*self.cursor.entered.borrow()
            && entered.widget != widget
        {
            return entered.started_by.clone();
        }
        let hidden = self.cursor.hidden.borrow();
        let Some(hidden) = hidden.as_ref().filter(|hidden| hidden.widget == widget) else {
            return the_user();
        };
        // Shown again since, or the change was refused: the user left it.
        match widget_row_of(&self.view(), widget) {
            Some(row) if shown_on_screen(row) => the_user(),
            _ => hidden.started_by.clone(),
        }
    }

    /// `cursor.hides(ops, startedBy)`: a change shows these ops: when they
    /// hide the box the cursor is in, its blur counts for `started_by`.
    pub(crate) fn cursor_hides(&self, ops: &[Value], started_by: &StartedBy) {
        let Some(focused) = self.focused_widget() else { return };
        let Some(widget) = focused["widget"].as_f64() else { return };
        let index = self.view();
        let hides_it = ops.iter().any(|op| {
            op["type"] == "forms.setDisplay"
                && field_by_ref(&index, &op["field"])
                    .is_some_and(|field| focused["field"] == field_key_of(field).as_str())
        });
        if hides_it {
            *self.cursor.hidden.borrow_mut() =
                Some(Cause { widget, started_by: started_by.clone() });
        }
    }

    pub(crate) fn clear_pending_focus(&self) {
        let pending = self.cursor.pending.borrow_mut().take();
        if let Some(pending) = pending {
            let expire = pending.expire.borrow_mut().take();
            if let Some(expire) = expire {
                expire.call();
            }
            let settle = pending.settle.borrow_mut().take();
            if let Some(settle) = settle {
                settle.call();
            }
        }
    }

    /// Whether `waiting` is the box asked for now.
    fn is_pending(&self, waiting: &Rc<Pending>) -> bool {
        self.cursor.pending.borrow().as_ref().is_some_and(|p| Rc::ptr_eq(p, waiting))
    }

    /// `stillAskedFor(waiting)`: whether nobody went elsewhere since a box was
    /// asked for: the view is still on its page.
    fn still_asked_for(&self, waiting: &Pending) -> bool {
        let Some(stage) = self.cx.try_get(&STAGE).ok().flatten() else { return true };
        stage.may_move_view(&waiting.entry.started_by)
            && stage
                .list_current_pages()
                .iter()
                .any(|page| page_number_of(&page["ref"]) == waiting.page)
    }

    /// `settleLater(waiting)`: a box asked for came in holding nothing to
    /// focus. It is given the turn to draw what does (a control of an app's
    /// own may render after its box), and if nothing in it takes the cursor
    /// then, the cursor goes on.
    fn settle_later(&self, waiting: &Rc<Pending>) {
        if waiting.settle.borrow().is_some() {
            return;
        }
        let weak = self.weak();
        let held = Rc::downgrade(waiting);
        let cancel = self.cx.clock().after(0.0, move || {
            let Some(held) = held.upgrade() else { return };
            held.settle.borrow_mut().take();
            let Some(core) = weak.upgrade() else { return };
            if !core.is_pending(&held) {
                return;
            }
            let now = core.cursor.targets.borrow().get(&number_key(held.widget)).cloned();
            // Gone again within the turn: it's still awaited.
            let Some(now) = now else { return };
            core.clear_pending_focus();
            if !core.still_asked_for(&held) {
                return;
            }
            if !core.enter(&now, held.widget, &held.entry)
                && let Some(onward) = &held.entry.onward
            {
                onward();
            }
        });
        *waiting.settle.borrow_mut() = Some(cancel);
    }

    /// `arrive(waiting, target)`: the box asked for has come in: its
    /// control takes the cursor, or gets its turn to.
    fn arrive(&self, waiting: &Rc<Pending>, target: &FocusTarget) {
        if !self.still_asked_for(waiting) {
            self.clear_pending_focus();
        } else if !self.enter(target, waiting.widget, &waiting.entry) {
            self.settle_later(waiting);
        } else if self.is_pending(waiting) {
            self.clear_pending_focus();
        }
    }
    pub(crate) fn focused_widget(&self) -> Option<Value> {
        self.cx.state().get("focused").filter(|f| !f.is_null()).cloned()
    }
    pub(crate) fn last_focused_widget(&self) -> Option<f64> {
        self.cursor.last.get()
    }
    fn set_focused_widget(&self, next: Option<Value>) {
        self.cx.update_state(|state| crate::model::set_focused_widget(state, next));
    }
    fn cancel_leaving(&self) {
        let leaving = self.cursor.leaving.borrow_mut().take();
        if let Some(leaving) = leaving {
            leaving.call();
        }
    }

    /// `cursor.note('focus', field, widget)`: a control has the cursor.
    /// Answers who put it there: what started the script that did, else the
    /// user.
    pub(crate) fn note_widget_focus(&self, field_ref: &Value, widget_ref: &Value) -> StartedBy {
        let widget = widget_object_of(widget_ref);
        let entered = self.cursor.entered.borrow_mut().take();
        let started_by = match entered {
            Some(entered) if entered.widget == widget => entered.started_by.clone(),
            _ => the_user(),
        };
        self.cursor.hidden.borrow_mut().take();
        self.cancel_leaving();
        let pending_elsewhere =
            self.cursor.pending.borrow().as_ref().is_some_and(|p| p.widget != widget);
        if pending_elsewhere {
            self.clear_pending_focus();
        }
        let index = self.view();
        let field = field_by_ref(&index, field_ref);
        self.cursor.last.set(Some(widget));
        self.set_focused_widget(field.map(|f| json!({"field":field_key_of(f),"widget":widget})));
        started_by
    }

    /// `cursor.note('blur', field, widget)`: a control lost the cursor.
    /// Answers who took it out, as [`who_left`](Self::who_left) has it.
    pub(crate) fn note_widget_blur(&self, widget_ref: &Value) -> StartedBy {
        let widget = widget_object_of(widget_ref);
        let started_by = self.who_left(widget);
        // The cursor was in it all along, so nothing more comes of putting it
        // there.
        self.cursor.entered.borrow_mut().take_if(|entered| entered.widget == widget);
        self.cursor.hidden.borrow_mut().take();
        if self.focused_widget().and_then(|f| f["widget"].as_f64()) == Some(widget) {
            self.cancel_leaving();
            let weak = self.weak();
            let cancel = self.cx.clock().after(0.0, move || {
                if let Some(core) = weak.upgrade() {
                    core.cursor.leaving.borrow_mut().take();
                    core.set_focused_widget(None);
                }
            });
            *self.cursor.leaving.borrow_mut() = Some(cancel);
        }
        started_by
    }

    /// `cursor.goTo(row, entry)`: bring a box into view and put the cursor in
    /// it, now if its control is there, else when it comes. A box on screen
    /// whose control says it takes no cursor is declined before the view
    /// moves.
    pub(crate) fn go_to(&self, row: &Value, entry: &CursorEntry) -> CursorMove {
        if entry.started_by.view == Some(StartedView::Stays) {
            return CursorMove::Unreachable;
        }
        let widget = widget_object_of(&row["ref"]);
        let target_key = number_key(widget);
        let shown = self.cursor.targets.borrow().get(&target_key).cloned();
        // On screen, and it says it holds nothing to focus: the view stays
        // where it is.
        if shown.as_ref().is_some_and(|shown| !takes(shown)) {
            return CursorMove::Declined;
        }
        let stage = self.cx.try_get(&STAGE).ok().flatten();
        let page = page_number_of(&row["page"]);
        if let (Some(stage), Some(page)) = (&stage, page) {
            let target = || PageTarget::Ref(epdf_kernel::geometry::PageRef::new(page));
            let rect = row
                .get("rect")
                .and_then(|rect| epdf_kernel::engine::decode::<Rect>(rect.clone()).ok());
            if let Some(may_move_view) = &entry.may_move_view
                && !rect.is_some_and(|rect| stage.is_in_view(target(), rect))
                && !may_move_view()
            {
                return CursorMove::Unreachable;
            }
            let options = RevealOptions { rect, ..Default::default() };
            if !stage.reveal_for(&entry.started_by, target(), Some(options)) {
                return CursorMove::Unreachable;
            }
        }
        self.clear_pending_focus();
        // Read again: a host may draw the box, and lend its control, as the
        // view moves.
        let target = self.cursor.targets.borrow().get(&target_key).cloned();
        if let Some(target) = &target
            && self.enter(target, widget, entry)
        {
            return CursorMove::Taken;
        }
        // It was on screen, said it takes the cursor, and nothing in it did.
        if let (Some(target), Some(shown)) = (&target, &shown)
            && target.same(shown)
        {
            return CursorMove::Declined;
        }
        if stage.is_none() {
            return CursorMove::Unreachable;
        }
        let waiting = Rc::new(Pending {
            widget,
            page,
            entry: entry.clone(),
            expire: RefCell::new(None),
            settle: RefCell::new(None),
        });
        let weak = self.weak();
        let held = Rc::downgrade(&waiting);
        let expire = self.cx.clock().after(2000.0, move || {
            if let (Some(core), Some(held)) = (weak.upgrade(), held.upgrade())
                && core.is_pending(&held)
            {
                core.clear_pending_focus();
            }
        });
        *waiting.expire.borrow_mut() = Some(expire);
        *self.cursor.pending.borrow_mut() = Some(waiting.clone());
        // Lent as the view moved, with nothing to focus yet: it gets its
        // turn, as one that comes later.
        if target.is_some() {
            self.settle_later(&waiting);
        }
        CursorMove::Taken
    }
    /// `attachFocusTarget(widget, target)`: lend a control while its widget
    /// is mounted; a box asked for before its page came in takes the cursor
    /// now. Replacement releases are identity-safe.
    pub fn attach_focus_target(&self, widget: &Value, target: FocusTarget) -> Unsubscribe {
        let number = widget_object_of(widget);
        let widget = number_key(number);
        self.cursor.targets.borrow_mut().insert(widget.clone(), target.clone());
        let pending = self.cursor.pending.borrow().as_ref().filter(|p| p.widget == number).cloned();
        if let Some(pending) = pending {
            self.arrive(&pending, &target);
        }
        let weak = self.weak();
        Unsubscribe::new(move || {
            if let Some(core) = weak.upgrade() {
                let current =
                    core.cursor.targets.borrow().get(&widget).is_some_and(|t| t.same(&target));
                if current {
                    core.cursor.targets.borrow_mut().remove(&widget);
                }
            }
        })
    }
}
