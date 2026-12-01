//! `read/widgets.ts`: the widgets' reads: each page's widgets (from the
//! form's widget rows), the ones it shows for the form layer to paint, the
//! fill projection with the session's fill permission folded in, and the
//! widget hit test.

use std::rc::Rc;

use epdf_kernel::rt::Promise;
use serde_json::{Value, json};

use crate::model::{Box, FieldIndex, WidgetHit, page_widgets_of, widget_at};
use crate::read::fill_items::{WidgetDressSources, fill_items};
use crate::value::{get, number_key};

/// One page's `listWidgets` answer and what it was made from.
pub(crate) struct WidgetItems {
    index: Rc<FieldIndex>,
    rights: String,
    fillable: Value,
    rows: Rc<Vec<Rc<Value>>>,
    groups: Rc<Vec<Value>>,
    previewed: Option<f64>,
    looks: Value,
    purposes: Rc<Vec<Value>>,
    items: Rc<Vec<Value>>,
}

impl crate::controller::Core {
    /// `ensureLoaded(page)`: every page's widgets come with the form, one
    /// read for the document.
    pub fn ensure_loaded(&self, _page: &Value) -> Promise<()> {
        self.fields.settled()
    }

    /// The page's object number, for a ref or an index the document has.
    fn page_number_of(&self, page: &Value) -> Option<f64> {
        let info = self.get_page(page)?;
        get(&info, "ref").and_then(|r| get(r, "objectNumber")).and_then(Value::as_f64)
    }

    /// `getWidgetAt(page, point)`: the widget under a page point.
    pub fn get_widget_at(&self, page: &Value, x: f64, y: f64) -> Option<WidgetHit> {
        let number = self.page_number_of(page)?;
        let index = self.view();
        let widgets = page_widgets_of(&index, number);
        widget_at(&index, Some(&widgets), x, y)
    }

    /// `previewedWidgetOn(page)`: the widget an armed stamp's preview sits
    /// in on a page, by its object number: what the annotation plugin's
    /// ghost says it goes into (`into`). That box shows no placeholder.
    fn previewed_widget_on(&self, page_object_number: f64) -> Option<f64> {
        let annotation = self.annotation()?;
        let ghost = annotation.get_image_ghost(&json!({ "objectNumber": page_object_number }))?;
        let into = ghost.value.get("into").filter(|i| crate::value::truthy(Some(i)))?;
        Some(crate::read::fields::widget_object_of(into))
    }

    /// `listWidgets(page)`: each widget on a page, as a fill control draws
    /// it. The same list while the form, the box an armed stamp's preview
    /// sits in, the session's rights, the `fillable` setting, Tab's order,
    /// the groups, the tints, the anyone label and the purposes stay the
    /// same (`memoByKey` in the TypeScript).
    pub fn list_widgets(&self, page: &Value) -> Rc<Vec<Value>> {
        let Some(number) = self.page_number_of(page) else { return Rc::new(Vec::new()) };
        let index = self.view();
        let previewed = self.previewed_widget_on(number);
        let rights = self.rights_key();
        let settings = self.settings_now();
        let fillable = settings.get("fillable").cloned().unwrap_or(Value::Null);
        let field = |key: &str| {
            settings.get("fields").and_then(|f| f.get(key)).cloned().unwrap_or(Value::Null)
        };
        let anyone_label = self.anyone_label();
        let signing_date_hint = self.signing_date_hint();
        let looks = json!([
            field("tint"),
            field("tintColor"),
            field("anyoneTintColor"),
            anyone_label,
            signing_date_hint,
        ]);
        let rows = self.tab_rows();
        let groups = self.list_groups();
        let purposes = self.list_purposes();
        let key = number_key(number);
        if let Some(kept) = self.widget_items.borrow().get(&key)
            && Rc::ptr_eq(&kept.index, &index)
            && kept.previewed == previewed
            && kept.rights == rights
            && kept.fillable == fillable
            && Rc::ptr_eq(&kept.rows, &rows)
            && Rc::ptr_eq(&kept.groups, &groups)
            && kept.looks == looks
            && Rc::ptr_eq(&kept.purposes, &purposes)
        {
            return kept.items.clone();
        }
        let widgets = page_widgets_of(&index, number);
        let group_position_of = |widget: f64| self.group_position_of(widget);
        let group_look_of = |group: &str| self.group_look_of(Some(group));
        let tint_of = |field: &Value| self.tint_of(field.get("assignment").unwrap_or(&Value::Null));
        let purpose_label_of = |purpose: Option<&str>| self.purpose_label_of(purpose);
        let items = Rc::new(fill_items(
            &index,
            number,
            Some(&widgets),
            &|field| self.may_fill_by_hand(field),
            &|field| self.may_fill_or_sign(field),
            &WidgetDressSources {
                group_position_of: Some(&group_position_of),
                group_look_of: Some(&group_look_of),
                tint_of: Some(&tint_of),
                anyone_label: Some(anyone_label),
                purpose_label_of: Some(&purpose_label_of),
                signing_date_hint: Some(signing_date_hint),
                previewed_widget: previewed,
            },
        ));
        self.widget_items.borrow_mut().insert(
            key,
            WidgetItems {
                index,
                rights,
                fillable,
                rows,
                groups,
                previewed,
                looks,
                purposes,
                items: items.clone(),
            },
        );
        items
    }

    /// `getWidgetAnchor(widget)`: where UI attaches to one box of a field,
    /// its page and where the box stands (`{ page, bounds }`), following the
    /// box as it is moved in design mode. `None` for a box that isn't there,
    /// or that shows nowhere.
    pub fn get_widget_anchor(&self, widget: &Value) -> Option<Value> {
        let index = self.view();
        let row =
            crate::model::widget_row_of(&index, crate::read::fields::widget_object_of(widget))?;
        // Lent to the annotation plugin, a widget is where its drag has it.
        if self.lending() {
            let annotation = self.annotation()?;
            let anchor =
                annotation.get_annotation_anchor(row.get("ref").unwrap_or(&Value::Null), None);
            return (!anchor.is_null()).then_some(anchor);
        }
        if !crate::model::shown_on_screen(row) {
            return None;
        }
        Some(json!({ "page": row["page"], "bounds": row["rect"] }))
    }

    /// `isWidgetFocused(widget)`: whether the cursor is in this box.
    pub fn is_widget_focused(&self, widget: &Value) -> bool {
        self.focused_widget().and_then(|f| f["widget"].as_f64())
            == Some(crate::read::fields::widget_object_of(widget))
    }

    /// `getPageBox(page)`: the page's content box, for page-bound placement.
    pub fn get_page_box(&self, page: &Value) -> Option<Box> {
        let info = self.get_page(page)?;
        let size = get(&info, "size")?;
        let n = |k: &str| get(size, k).and_then(Value::as_f64).unwrap_or(f64::NAN);
        Some(Box { x: 0.0, y: 0.0, width: n("width"), height: n("height") })
    }

    /// `getPageBox(page)` as JSON.
    pub fn get_page_box_json(&self, page: &Value) -> Value {
        self.get_page_box(page).map_or(Value::Null, |b| json!(b.to_json()))
    }
}
