//! `services/authority.ts`: authorization, the engine's own collab resolver
//! mirrored. `canCreate` asks about the caller's own identity; the mutation
//! checks ask about the target's stamped owner. The twins answer "would the
//! verb succeed?" through the same fused predicates the gestures and chrome
//! consume (permissions.md).

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use epdf_annotation_core::engine::copy::plan_annotation_copies;
use epdf_annotation_core::flags::{annot_deletable, annot_transformable};
use epdf_annotation_core::types::{ById, Id, Model, ModelAnnotation};
use serde_json::Value;

use crate::controller::Core;
use crate::engine::Relationships;
use crate::js::key_or_none;
use crate::read::view::owner_of;

/// One page's records in drawing order, and what deleting each takes with it.
#[derive(Default)]
struct PageDeletes {
    records: Vec<Rc<ModelAnnotation>>,
    relationships: Relationships,
}

/// Every page's [`PageDeletes`], by the page's object number as the
/// annotations carry it. Good for the records it was built from.
struct DeletesMemo {
    by_id: Rc<ById>,
    order: Rc<Vec<Id>>,
    pages: Rc<HashMap<Option<Value>, PageDeletes>>,
}

#[derive(Default)]
pub struct AuthorityState {
    deletes: RefCell<Option<DeletesMemo>>,
}

impl Core {
    /// `canRead()`: `doc.annotate.read`.
    pub fn can_read(&self) -> bool {
        self.allows("doc.annotate.read")
    }

    /// `canCreate()`: what `assertAllowed('annotations:create', …)` refuses on.
    pub fn can_create(&self) -> bool {
        self.allows("annotations:create")
    }

    /// A hub tool's `canUse`: [`can_create`](Self::can_create) when asked.
    /// It holds the plugin weakly; once the plugin is gone it answers `false`.
    pub(crate) fn can_create_now(&self) -> epdf_plugin_interaction::ToolCanUse {
        let me = self.weak();
        std::rc::Rc::new(move || me.upgrade().is_some_and(|core| core.can_create()))
    }

    /// Whether the session may change annotations: `doc.annotate.modify`.
    pub(crate) fn can_modify(&self) -> bool {
        self.security().is_some_and(|s| s.allows("doc.annotate.modify"))
    }

    /// A hub tool's `canUse`: [`can_modify`](Self::can_modify) when asked,
    /// held weakly as [`can_create_now`](Self::can_create_now) is.
    pub(crate) fn can_modify_now(&self) -> epdf_plugin_interaction::ToolCanUse {
        let me = self.weak();
        std::rc::Rc::new(move || me.upgrade().is_some_and(|core| core.can_modify()))
    }

    /// The `canUse` of `tool` on the hub: the eraser changes annotations,
    /// every other tool makes one.
    pub(crate) fn can_use_now(
        &self,
        tool: &crate::ResolvedTool,
    ) -> epdf_plugin_interaction::ToolCanUse {
        if tool.enables("annotation-erase") { self.can_modify_now() } else { self.can_create_now() }
    }

    /// `allowsMutation(action, ref)`: the target's stamped owner, asked of the engine's rules.
    pub(crate) fn allows_mutation(&self, action: &str, reference: &Value) -> bool {
        let model = self.model();
        let target = model
            .by_id
            .get(&key_or_none(reference))
            .map(|r| owner_of(&Value::Object((*r.annotation).clone())))
            .unwrap_or_else(|| serde_json::json!({}));
        self.security().is_some_and(|s| s.allows_annotation(action, &target))
    }

    /// `canUpdate(ref)`: its permission and its own `locked` flag.
    pub fn can_update(&self, reference: &Value) -> bool {
        let model = self.model();
        model.by_id.get(&key_or_none(reference)).is_some_and(|r| annot_transformable(&**r))
    }

    /// The records of each page and how they hang together, built once per
    /// change of the records: a list asks `can_delete` for every row.
    fn deletes_by_page(&self, model: &Model) -> Rc<HashMap<Option<Value>, PageDeletes>> {
        if let Some(memo) = &*self.authority.deletes.borrow()
            && Rc::ptr_eq(&memo.by_id, &model.by_id)
            && Rc::ptr_eq(&memo.order, &model.order)
        {
            return memo.pages.clone();
        }
        let mut pages: HashMap<Option<Value>, PageDeletes> = HashMap::new();
        for record in model.order.iter().filter_map(|id| model.by_id.get(id)) {
            let page = record.annotation.get("page").and_then(|p| p.get("objectNumber")).cloned();
            pages.entry(page).or_default().records.push(record.clone());
        }
        for page in pages.values_mut() {
            page.relationships =
                Relationships::of(page.records.iter().map(|r| &*r.annotation).enumerate());
        }
        let pages = Rc::new(pages);
        *self.authority.deletes.borrow_mut() = Some(DeletesMemo {
            by_id: model.by_id.clone(),
            order: model.order.clone(),
            pages: pages.clone(),
        });
        pages
    }

    /// `blockersOf(ref)`: what keeps `ref` from being deleted; none when the
    /// delete goes through. Deleting an annotation deletes what goes with it
    /// (`deletedWith`), and the engine checks each of them: the annotation
    /// itself as anything deleted by hand is (`annotDeletable`), what goes
    /// with it by its lock and the session's right to delete it.
    pub(crate) fn blockers_of(&self, reference: &Value) -> Vec<Value> {
        let model = self.model();
        let key = key_or_none(reference);
        if !model.by_id.contains_key(&key) {
            return vec![reference.clone()];
        }
        let pages = self.deletes_by_page(&model);
        let page = reference.get("page").and_then(|p| p.get("objectNumber")).cloned();
        let Some(page) = pages.get(&page) else { return Vec::new() };
        // PERF: this visits everything that goes with `reference`, so asking
        // for each member of one reply chain is quadratic in its length. A
        // memo of the members that block, per annotation, would fix it.
        page.relationships
            .deleted_with(reference)
            .into_iter()
            .map(|i| page.records[i].annotation.get("ref").cloned().unwrap_or(Value::Null))
            .filter(|member| {
                let member_key = key_or_none(member);
                let Some(record) = model.by_id.get(&member_key) else { return true };
                if member_key == key { !annot_deletable(&**record) } else { !goes_along(record) }
            })
            .collect()
    }

    /// `canDelete(ref)`: nothing keeps it, or what goes with it, from being deleted.
    pub fn can_delete(&self, reference: &Value) -> bool {
        self.blockers_of(reference).is_empty()
    }

    /// `canDuplicate(refs)`: whether a person may copy these annotations:
    /// the right to create, each one here and copied whole by the engine's
    /// own rule (`planAnnotationCopies`), and none locked. A copy of a locked
    /// annotation is locked too, so a person could neither move nor delete it.
    pub fn can_duplicate(&self, refs: &[Value]) -> bool {
        if refs.is_empty() || !self.can_create() {
            return false;
        }
        let model = self.model();
        let mut sources = Vec::with_capacity(refs.len());
        for reference in refs {
            let Some(record) = model.by_id.get(&key_or_none(reference)) else { return false };
            if epdf_annotation_core::json::truthy(record.annotation.get("locked")) {
                return false;
            }
            sources.push((*record.annotation).clone());
        }
        plan_annotation_copies(&sources, None, None, |_| false).dropped.is_empty()
    }
}

/// `goesAlong(record)`: deleted with the annotation it belongs to: unlocked,
/// and the session's to delete.
fn goes_along(record: &epdf_annotation_core::types::ModelAnnotation) -> bool {
    record.annotation.get("locked").and_then(Value::as_bool) != Some(true)
        && record.authority.as_ref().is_none_or(|a| a.delete)
}
