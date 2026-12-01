//! `write/typing.ts`: the text someone is typing in a field, before it's
//! written. A text field commits on blur or Enter, when its scripts run (as
//! in Acrobat), so what is typed waits here, one draft per field. A
//! download writes the drafts first (`ctx.onSettle`), the way Acrobat
//! commits the field being edited before it saves, and so does a signing
//! before the engine prepares it (`commitDraftTexts`): what is checked and
//! signed is what the person sees.
//!
//! A draft is the text a box holds that its field doesn't. It leaves in one
//! of these ways, and in no other: the form takes it; the person types
//! something else (`draftText`) or gives the edit up (`discardDraftText`);
//! or, for a box that was left, its field takes another value.
//!
//! What the form says to a draft decides the rest. Taken: the draft is
//! gone. Refused by the form's own rules: the draft stays; a download asks
//! about it once and leaves it in its box, a signing is told of it each
//! time. The write fails: with the cursor still in the box the draft stays,
//! to be written again; a box that was left puts its field's value back, so
//! its draft is gone. Refused text of a box that was left is never written
//! again by anything but the box being left once more.
//!
//! The TypeScript keeps what it knows of a draft in `WeakSet`s and
//! `WeakMap`s keyed by the draft object; here those facts are the draft's
//! own cells, which is the same thing for an object nothing else holds.

use std::cell::{Cell, RefCell};
use std::rc::Rc;

use epdf_kernel::Error;
use epdf_kernel::rt::Promise;
use serde_json::{Value, json};

use crate::model::{FieldIndex, canonical_key, field_by_ref};

/// The text typed in one field and not written yet (`Draft`), with what the
/// TypeScript's weak tables know of it.
pub(crate) struct Draft {
    pub(crate) field: Value,
    pub(crate) text: String,
    /// `left`: its box was left; nothing writes it again but the box being
    /// left once more.
    left: Cell<bool>,
    /// `refusals`: how the form's own rules last refused it.
    refusal: RefCell<Option<Value>>,
    /// `before`: what its field held right before its last write began,
    /// with the typed text not in it: its text as the form showed it, and as
    /// the engine had confirmed it.
    before: RefCell<Option<Vec<Value>>>,
}

/// A draft's write on its way (`Writing`).
pub(crate) struct Writing {
    draft: Rc<Draft>,
    result: Promise<Value>,
}

/// `textOf(field)`: what a field shows as its text, to tell whether it took
/// another value.
fn text_of(field: &Value) -> Value {
    field.as_object().and_then(|o| o.get("value")).cloned().unwrap_or(Value::Null)
}

fn field_in(index: &FieldIndex, reference: &Value) -> Option<Value> {
    field_by_ref(index, reference).cloned()
}

impl crate::controller::Core {
    /// `keyOf(ref)`: the key a field is known by, whichever ref names it.
    pub(crate) fn key_of(&self, reference: &Value) -> String {
        canonical_key(&self.view(), reference)
    }

    /// `draftText(field, text)`.
    pub fn draft_text(&self, field: &Value, text: &str) {
        let key = self.key_of(field);
        let draft = Rc::new(Draft {
            field: field.clone(),
            text: text.to_string(),
            left: Cell::new(false),
            refusal: RefCell::new(None),
            before: RefCell::new(None),
        });
        self.drafts.borrow_mut().insert(key, draft);
    }

    /// `discardDraftText(field)`.
    pub fn discard_draft_text(&self, field: &Value) {
        let key = self.key_of(field);
        self.drafts.borrow_mut().shift_remove(&key);
    }

    /// `textsOf(ref)`: a field's text as the form shows it and as the engine
    /// confirmed it; `None` for no field.
    fn texts_of(&self, reference: &Value) -> Option<Vec<Value>> {
        let shown = field_in(&self.view(), reference)?;
        let confirmed = field_in(&self.truth(), reference)?;
        Some(vec![text_of(&shown), text_of(&confirmed)])
    }

    /// `onItsWay(key, draft)`: the draft's own write is on its way.
    fn on_its_way(&self, key: &str, draft: &Rc<Draft>) -> bool {
        self.writing.borrow().get(key).is_some_and(|w| Rc::ptr_eq(&w.draft, draft))
    }

    /// `forget(key, draft)`: take a draft out, unless text typed since
    /// replaced it or the edit was given up meanwhile.
    fn forget_draft(&self, key: &str, draft: &Rc<Draft>) {
        let mut drafts = self.drafts.borrow_mut();
        if drafts.get(key).is_some_and(|d| Rc::ptr_eq(d, draft)) {
            drafts.shift_remove(key);
        }
    }

    /// `outdated(key, draft)`: whether the refused text of a box that was
    /// left is no longer its field's business: the field took another value
    /// than it held before the text was written, which the form shows and
    /// the engine confirmed. Never while the draft's own write is on its way.
    fn outdated(&self, key: &str, draft: &Rc<Draft>) -> bool {
        if !draft.left.get() || draft.refusal.borrow().is_none() || self.on_its_way(key, draft) {
            return false;
        }
        // A field that could not be read before the write has nothing to
        // compare with.
        let Some(was) = draft.before.borrow().clone() else { return false };
        match self.texts_of(&draft.field) {
            None => true,
            Some(now) => now.iter().all(|text| !was.contains(text)),
        }
    }

    /// `live()`: the drafts there are, without the ones whose field took
    /// another value.
    fn live_drafts(&self) -> Vec<(String, Rc<Draft>)> {
        let all: Vec<(String, Rc<Draft>)> =
            self.drafts.borrow().iter().map(|(k, d)| (k.clone(), d.clone())).collect();
        for (key, draft) in &all {
            if self.outdated(key, draft) {
                self.drafts.borrow_mut().shift_remove(key);
            }
        }
        self.drafts.borrow().iter().map(|(k, d)| (k.clone(), d.clone())).collect()
    }

    /// `write(key, draft)`: write a draft once; whoever asks while its write
    /// is on its way gets that write.
    fn write_draft(&self, key: &str, draft: &Rc<Draft>) -> Promise<Value> {
        if let Some(running) = self.writing.borrow().get(key)
            && Rc::ptr_eq(&running.draft, draft)
        {
            return running.result.clone();
        }
        if let Some(held) = self.texts_of(&draft.field) {
            *draft.before.borrow_mut() = Some(held);
        }
        let result = self.commit_value(
            draft.field.clone(),
            json!({ "value": draft.text }),
            "form.setValue",
            None,
        );
        let started = Rc::new(Writing { draft: draft.clone(), result: result.clone() });
        self.writing.borrow_mut().insert(key.to_string(), started.clone());
        // `started.result.then(ended, ended)`.
        let me = self.weak();
        let key = key.to_string();
        let reaction = result.reaction();
        epdf_kernel::rt::spawn(async move {
            let _ = reaction.await;
            let Some(core) = me.upgrade() else { return };
            let mut writing = core.writing.borrow_mut();
            if writing.get(&key).is_some_and(|w| Rc::ptr_eq(w, &started)) {
                writing.remove(&key);
            }
        });
        result
    }

    /// `ask(key, draft)`: write a draft, and keep or take it by how the
    /// write ends.
    fn ask_draft(&self, key: String, draft: Rc<Draft>) -> Promise<Value> {
        let write = self.write_draft(&key, &draft);
        let me = self.rc();
        Promise::spawn(async move {
            match write.await {
                Ok(result) => {
                    if result.get("status").and_then(Value::as_str) == Some("rejected") {
                        *draft.refusal.borrow_mut() = Some(result.clone());
                    } else {
                        me.forget_draft(&key, &draft);
                    }
                    Ok(result)
                }
                Err(error) => {
                    // A box that was left puts its field's value back when
                    // the write fails: the edit is over. One the cursor may
                    // still be in shows the text, which is written again.
                    if draft.left.get() {
                        me.forget_draft(&key, &draft);
                    }
                    Err(error)
                }
            }
        })
    }

    /// `commitDraftText(field)`: write the field's draft, if it has one;
    /// `null` when there is nothing to write.
    pub fn commit_draft_text(&self, field: &Value) -> Promise<Value> {
        let key = self.key_of(field);
        let me = self.rc();
        Promise::spawn(async move {
            let Some(draft) = me.drafts.borrow().get(&key).cloned() else {
                return Ok(Value::Null);
            };
            if me.outdated(&key, &draft) {
                me.drafts.borrow_mut().shift_remove(&key);
                return Ok(Value::Null);
            }
            draft.left.set(true);
            // `return ask(...)` from an async function: adopted.
            crate::promise::adopt(me.ask_draft(key, draft)).await
        })
    }

    /// `commitDraftTexts()`: what a signing asks before the engine prepares
    /// it: every draft written, and every refusal told. The refused text of
    /// a box that was left is told as it was, and not written.
    pub fn commit_draft_texts(&self) -> Promise<Value> {
        let me = self.rc();
        Promise::spawn(async move {
            let asks: Vec<Promise<Value>> = me
                .live_drafts()
                .into_iter()
                .map(|(key, draft)| {
                    let refusal = draft.refusal.borrow().clone();
                    match refusal {
                        Some(refusal) if draft.left.get() && !me.on_its_way(&key, &draft) => {
                            let field = field_in(&me.view(), &draft.field).unwrap_or_else(|| {
                                refusal.get("field").cloned().unwrap_or(Value::Null)
                            });
                            Promise::resolved(json!({ "field": field, "status": "rejected" }))
                        }
                        _ => me.ask_draft(key, draft),
                    }
                })
                .collect();
            // `return Promise.all(...)` from an async function: adopted.
            let all = epdf_plugin_annotation::promise::all(asks);
            crate::promise::adopt(all).await.map(Value::Array)
        })
    }

    /// The download flush: a download asks the form about typed text once:
    /// text it refused stays in its box, and the file holds what the field
    /// kept. It waits for a write that is on its way.
    pub(crate) fn wire_typing(&self) -> Result<(), Error> {
        let me = self.weak();
        self.cx.on_settle(Rc::new(move |_signal| {
            let Some(core) = me.upgrade() else { return Ok(None) };
            let asks: Vec<Promise<Value>> = core
                .live_drafts()
                .into_iter()
                .filter(|(key, draft)| {
                    draft.refusal.borrow().is_none() || core.on_its_way(key, draft)
                })
                .map(|(key, draft)| core.ask_draft(key, draft))
                .collect();
            let all = epdf_plugin_annotation::promise::all(asks);
            Ok(Some(Promise::spawn(async move {
                all.await?;
                Ok(())
            })))
        }))
    }
}
