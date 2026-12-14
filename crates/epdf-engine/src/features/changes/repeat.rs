//! A field on more pages, and the exact undo of widgets an op added
//! (`services/src/features/changes/internal/formChanges.ts`, #1190:
//! `repeatField`, `splitAhead`, `addedWidgetsStep`, `addedWidgetsBack`,
//! `repeatFieldsBack`, `repeatedBoxes`, `linkItem`; and
//! `features/forms/FormRepeater.ts`).
//!
//! A repeat's reverse is one step either way, so an undo costs what the
//! repeat cost. As fields the fields it made are deleted together. As boxes
//! the new widgets leave their pages and the field's dictionary goes back as
//! it was: only that dictionary is captured, so the record stays small
//! however many pages there are. `forms.addWidget` takes the same step.

use pdfium::Document;
use serde_json::{Value, json};

use super::applier::{ChangeContext, Done, left_alone, values_equal};
use super::fields::{
    CreatedCopies, create_planned_copies, field_names_of, order_step, widget_guards,
};
use super::forms::{
    ReadField, WIDGET_KEYS, mutator, read_field, read_field_by_number, rows,
    try_read_field_by_number, unreadable,
};
use super::item::ChangeItem;
use super::objects::{
    PendingCapture, capture_after, capture_before, revert_objects, unchanged_since,
};
use super::op::{FormRepeatAs, FormRepeatPages};
use super::record::{
    AddedWidgetsOp, AddedWidgetsStep, CapturedObject, CapturedWidget, PageCapture,
    RepeatedFieldCapture, RepeatedFieldsStep, ReverseStep, SplitWidget, StepDirection,
};
use super::undo_comparison::IGNORED_METADATA_STRINGS;
use crate::auth::scope::DocCapability;
use crate::error::{EngineError, EngineErrorCode};
use crate::features::forms::field::{self as f, WidgetPlace, WidgetPlacement};
use crate::features::forms::snapshot::{FormFieldDto, FormFieldKind, FormFieldRef, FormWidgetRef};
use crate::features::forms::write::{MetaWidget, form_mutation_meta, load_model};
use crate::features::transfer::plan_form_repeat::{
    FormRepeatInput, FormRepeatLimits, FormRepeatPage, FormRepeatPlan, plan_form_repeat,
};
use crate::identity::{PageObjectNumber, PageRef};

fn failed(message: impl Into<String>) -> EngineError {
    EngineError::with_message(EngineErrorCode::Unknown, message)
}

fn to_value<T: serde::Serialize>(value: &T) -> Result<Value, EngineError> {
    serde_json::to_value(value).map_err(unreadable)
}

/// `forms.repeat`: a field on more pages (`repeatField`).
pub fn repeat_field(
    ctx: &mut ChangeContext<'_>,
    reference: &FormFieldRef,
    pages: &FormRepeatPages,
    as_: Option<FormRepeatAs>,
    object_numbers: Option<&[u32]>,
) -> Result<Done, EngineError> {
    ctx.cancel.check()?;
    ctx.authority.require(DocCapability::DocFormsModify)?;
    let may_script =
        ctx.authority.grants.as_ref().is_none_or(|g| g.allows(DocCapability::DocFormsScript));
    let plan = plan(ctx, reference, pages, as_, object_numbers, may_script)?;
    let dropped = plan.dropped.clone();
    if plan.pages.is_empty() {
        let meta = form_mutation_meta(&ctx.session.write_stamp()?, Vec::new(), Vec::new(), None);
        return Ok(Done {
            item: ChangeItem::FormsRepeat {
                as_: plan.as_,
                fields: Vec::new(),
                widgets: Vec::new(),
                dropped,
                calculation_order: None,
                meta,
                undone: None,
            },
            reverse: Vec::new(),
        });
    }
    if plan.as_ == FormRepeatAs::Fields {
        // A new field is the caller's own create: it keeps the field's
        // assignment when the caller may give it.
        let CreatedCopies { read, order_before, order_after } = create_planned_copies(
            ctx,
            &plan.creates,
            &plan.calculation_order,
            object_numbers,
            false,
            |_| "repeat: the field".to_owned(),
        )?;
        let meta = form_mutation_meta(
            &ctx.session.write_stamp()?,
            read.iter().map(|field| field.base.field_ref.clone()).collect(),
            read.iter().flat_map(MetaWidget::of_field).collect(),
            None,
        );
        let widgets = rows(ctx, &meta)?;
        let guards = read
            .iter()
            .map(|field| widget_guards(ctx, &field.widgets().copied().collect::<Vec<_>>()))
            .collect::<Result<_, _>>()?;
        let left = read.iter().map(to_value).collect::<Result<Vec<_>, _>>()?;
        let calculation_order = (order_before != order_after).then(|| {
            order_after.iter().map(|n| FormFieldRef::ObjectNumber { field: *n }).collect()
        });
        return Ok(Done {
            item: ChangeItem::FormsRepeat {
                as_: FormRepeatAs::Fields,
                fields: left.clone(),
                widgets,
                dropped,
                calculation_order,
                meta,
                undone: None,
            },
            reverse: vec![ReverseStep::FieldsRepeat(RepeatedFieldsStep {
                direction: StepDirection::Remove,
                left,
                guards,
                captures: Vec::new(),
            })],
        });
    }

    let before = read_field(ctx, reference)?;
    let (merged, merged_entry) = split_ahead(ctx, &before)?;
    let pending =
        capture_before(ctx.session.document()?.document(), &[(before.object_number, WIDGET_KEYS)]);
    let (added, split) = add_boxes(ctx, &plan, object_numbers)?;
    let step = added_widgets_step(
        ctx,
        AddedWidgetsOp::Repeat,
        before.object_number,
        pending,
        added.iter().copied().map(MetaWidget::Plain).collect(),
        merged.zip(merged_entry).zip(split.into_iter().next()),
    )?;
    let mut changed = moved_of(&step);
    changed.extend(step.added.iter().cloned());
    Ok(Done {
        item: repeated_boxes(ctx, before.object_number, changed, dropped, false)?,
        reverse: vec![ReverseStep::WidgetsAdded(step)],
    })
}

/// What the repeat makes, in page space; nothing is written
/// (`FormRepeater.plan`). The form is read once, its fields and the repeated
/// field's own widget rows, and measured from the top-left of each page.
fn plan(
    ctx: &ChangeContext<'_>,
    reference: &FormFieldRef,
    pages: &FormRepeatPages,
    as_: Option<FormRepeatAs>,
    object_numbers: Option<&[u32]>,
    may_script: bool,
) -> Result<FormRepeatPlan, EngineError> {
    let owned = ctx.session.document()?;
    let document = owned.document();
    // A page the document doesn't have refuses the repeat here, before the
    // form is read.
    let page_of = |page: PageRef| -> Result<FormRepeatPage, EngineError> {
        let index = owned.page_index(page.object_number())?;
        let visible = crate::features::pages::visible_box_of(owned, page.object_number())?;
        Ok(FormRepeatPage {
            reference: page,
            width: visible.right - visible.left,
            height: visible.top - visible.bottom,
            rotation: f64::from(crate::features::pages::rotation_at(document, index).degrees()),
        })
    };
    let refs: Vec<PageRef> = match pages {
        FormRepeatPages::All(_) => (0..document.page_count())
            .filter_map(|index| {
                PageObjectNumber::new(document.page_object_number_by_index(index)).ok()
            })
            .map(PageRef::new)
            .collect(),
        FormRepeatPages::Pages(pages) => pages.clone(),
    };
    let targets = refs.iter().map(|page| page_of(*page)).collect::<Result<Vec<_>, _>>()?;
    let form = read_form(ctx, reference)?;
    let mut lookup = |page: PageRef| page_of(page).ok();
    let plan = plan_form_repeat(FormRepeatInput {
        form: &form,
        field: reference,
        pages: &targets,
        page_of: &mut lookup,
        as_,
        may_script,
        limits: Some(FormRepeatLimits { pages: ctx.limits.pages, items: ctx.limits.items }),
    })?;
    if let Some(numbers) = object_numbers
        && numbers.len() != plan.needs
    {
        return Err(EngineError::with_message(
            EngineErrorCode::InvalidArg,
            format!("repeat: objectNumbers names {} objects of {}", numbers.len(), plan.needs),
        )
        .with_details(json!({ "field": "objectNumbers" })));
    }
    Ok(plan)
}

/// The form as the plan reads it, in page space (`FormRepeater.read`):
/// every field, for the names that are taken, and of the widget rows only
/// the repeated field's own. A form's other rows are never read, so a
/// repeat costs the same in a large form.
fn read_form(ctx: &ChangeContext<'_>, reference: &FormFieldRef) -> Result<Value, EngineError> {
    use crate::features::forms::snapshot::{FormSnapshot, read_form_fields};
    let owned = ctx.session.document()?;
    let document = owned.document();
    let model = load_model(document)?;
    let locks = ctx.session.field_locks();
    let fields = read_form_fields(&model, locks.as_deref(), ctx.cancel)?;
    let field = fields.fields.iter().find(|candidate| {
        serde_json::to_value(candidate).is_ok_and(|candidate| {
            crate::features::transfer::form_export::field_matches(&candidate, reference)
        })
    });
    let widgets = match field {
        Some(field) => {
            let widgets: Vec<FormWidgetRef> = field.widgets().copied().collect();
            crate::features::forms::widgets::read_widget_rows_in(owned, &widgets, Some(&model))?
        }
        None => Vec::new(),
    };
    drop(model);
    let snapshot = FormSnapshot {
        form_kind: fields.form_kind,
        needs_appearances: fields.needs_appearances,
        fields: fields.fields,
        widgets,
        calculation_order: fields.calculation_order,
    };
    let mut box_of = crate::features::pages::visible_box_reader(document);
    to_value(&crate::page_space::forms::page_form_snapshot_of(snapshot, &mut box_of)?)
}

/// A plan's new widgets, added to its field (`FormRepeater.addBoxes`): the
/// widgets added, page by page, and for a merged field the widget it was,
/// at its new number.
fn add_boxes(
    ctx: &mut ChangeContext<'_>,
    plan: &FormRepeatPlan,
    object_numbers: Option<&[u32]>,
) -> Result<(Vec<FormWidgetRef>, Vec<MetaWidget>), EngineError> {
    let count = plan.widgets.len();
    let split_number =
        if plan.splits { object_numbers.and_then(|n| n.get(count)).copied() } else { None };
    let field_ref: FormFieldRef =
        serde_json::from_value(plan.field["ref"].clone()).map_err(unreadable)?;
    let mut places = Vec::with_capacity(count);
    {
        let mut box_of =
            crate::features::pages::visible_box_reader(ctx.session.document()?.document());
        for widget in &plan.widgets {
            let placement = crate::page_space::forms::pdf_widget_placement_of(
                widget.placement.clone(),
                &mut box_of,
            )?;
            let placement: WidgetPlacement = serde_json::from_value(Value::Object(placement))
                .map_err(|e| {
                    EngineError::with_message(
                        EngineErrorCode::InvalidArg,
                        format!("repeat: the placement is not the shape a widget takes: {e}"),
                    )
                })?;
            places.push(WidgetPlace {
                placement,
                flags: Some(widget.flags),
                on_state: widget.on_state.clone(),
            });
        }
    }
    let planned =
        f::plan_add_widgets(ctx.session.document()?, &mutator(ctx)?, &field_ref, &places)?;
    let numbers = object_numbers.map(|numbers| &numbers[..count]);
    for number in numbers.into_iter().flatten() {
        ctx.session.claim_object_number(*number)?;
    }
    // The split number is used only when the field is merged.
    let split_number = split_number.filter(|_| planned.splits());
    if let Some(number) = split_number {
        ctx.session.claim_object_number(number)?;
    }
    ctx.cancel.check()?;
    let (field, added) = {
        let writer = super::fields::field_writer(ctx)?;
        f::add_widgets(&writer, &planned, numbers, split_number, plan.unison, ctx.cancel)?
    };
    // What the field has now that is neither: a merged field's widget half,
    // at its new number.
    let known: Vec<u32> = plan.field["widgets"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|widget| widget["objectNumber"].as_u64())
        .map(|n| n as u32)
        .chain(added.iter().map(|widget| widget.annot_object_number))
        .collect();
    let split = MetaWidget::of_field(&field)
        .into_iter()
        .filter(|widget| !known.contains(&widget.widget().annot_object_number))
        .collect();
    Ok((added, split))
}

/// A field stored as one object with its widget, before an add splits it:
/// its widget, and its entry on its page as it is (put back by the add's
/// undo) (`splitAhead`). `None`s for any other field.
pub(super) fn split_ahead(
    ctx: &ChangeContext<'_>,
    before: &ReadField,
) -> Result<(Option<MetaWidget>, Option<Vec<u8>>), EngineError> {
    let Some(merged) = MetaWidget::of_field(&before.field).into_iter().find(|widget| {
        widget.widget().annot_object_number == before.object_number
            && widget.widget().page_object_number > 0
    }) else {
        return Ok((None, None));
    };
    let owned = ctx.session.document()?;
    let Ok(page) = PageObjectNumber::new(merged.widget().page_object_number) else {
        return Ok((None, None));
    };
    let page_index = owned.page_index(page)?;
    let document = owned.document();
    let Some(index) = document
        .raw_annotation_index_by_object_number(page_index, merged.widget().annot_object_number)
    else {
        return Ok((None, None));
    };
    let entry = document
        .export_annotations_raw(page_index, &[index])
        .ok_or_else(|| failed("the field's entry on its page could not be captured"))?;
    Ok((Some(merged), Some(entry)))
}

/// The step that takes away the widgets an op just added to the field at
/// `field_object_number` (`addedWidgetsStep`): the field's dictionary
/// (`pending`, captured before the op), and each widget it made as the op
/// left it. `split` is the merged field's widget, its entry, and the widget
/// the split made, when the op split it.
pub(super) fn added_widgets_step(
    ctx: &ChangeContext<'_>,
    reports: AddedWidgetsOp,
    field_object_number: u32,
    pending: Vec<PendingCapture>,
    added: Vec<MetaWidget>,
    split: Option<((MetaWidget, Vec<u8>), MetaWidget)>,
) -> Result<AddedWidgetsStep, EngineError> {
    let document = ctx.session.document()?.document();
    let mut step = AddedWidgetsStep {
        reports,
        direction: StepDirection::Remove,
        field_object_number,
        added,
        split: split.map(|((merged, merged_entry), widget)| SplitWidget {
            merged,
            merged_entry,
            widget,
            widget_entry: None,
        }),
        objects: capture_after(document, pending)?,
        guards: Vec::new(),
        kids: Vec::new(),
        states: Vec::new(),
        values: Vec::new(),
        widgets: Vec::new(),
        captures: Vec::new(),
    };
    // Each widget's on-state and value, which joining the field again takes
    // (empty for a kind without them).
    let field = read_field_by_number(ctx, field_object_number)?.field;
    let toggles = widget_toggles_of(&field);
    let made = made_of(&step);
    step.guards = widget_guards(ctx, &made.iter().map(|w| *w.widget()).collect::<Vec<_>>())?;
    step.kids = field.widgets().map(|widget| widget.annot_object_number).collect();
    for widget in &made {
        let toggle =
            toggles.iter().find(|(number, ..)| *number == widget.widget().annot_object_number);
        step.states.push(toggle.map(|(_, state, _)| state.clone()).unwrap_or_default());
        step.values.push(toggle.map(|(_, _, value)| value.clone()).unwrap_or_default());
    }
    Ok(step)
}

/// A field's checkbox or radio widgets: object number, on-state, value.
fn widget_toggles_of(field: &FormFieldDto) -> Vec<(u32, String, String)> {
    match &field.kind {
        FormFieldKind::Checkbox { widgets, .. } | FormFieldKind::Radio { widgets, .. } => widgets
            .iter()
            .map(|w| (w.widget.annot_object_number, w.on_state.clone(), w.export_value.clone()))
            .collect(),
        _ => Vec::new(),
    }
}

/// The widgets a split moved: the field's own widget as it was, and the one
/// it became (`movedOf`).
fn moved_of(step: &AddedWidgetsStep) -> Vec<MetaWidget> {
    step.split
        .as_ref()
        .map_or_else(Vec::new, |split| vec![split.merged.clone(), split.widget.clone()])
}

/// Every widget an add made, in the order the field lists them: a split's
/// first, then the added ones (`madeOf`).
fn made_of(step: &AddedWidgetsStep) -> Vec<MetaWidget> {
    step.split.iter().map(|split| split.widget.clone()).chain(step.added.iter().cloned()).collect()
}

/// The object numbers of a field's widgets, in its order; `None` for a field
/// the form doesn't have (`widgetNumbersOf`).
fn widget_numbers_of(ctx: &ChangeContext<'_>, field_object_number: u32) -> Option<Vec<u32>> {
    try_read_field_by_number(ctx, field_object_number)
        .map(|read| read.field.widgets().map(|widget| widget.annot_object_number).collect())
}

/// The canonical bytes of the dictionary at `object_number`, without the
/// last editor, which fail when there is none (`canonicalDict`).
fn canonical_dict(document: &Document, object_number: u32) -> Result<Vec<u8>, EngineError> {
    document
        .export_dict_canonical(object_number, "", "", IGNORED_METADATA_STRINGS)
        .ok_or_else(|| failed(format!("object {object_number} has no dictionary")))
}

/// The widgets an add made, taken away again (its undo) or brought back
/// (its redo), when the field and each widget the add made still read as
/// the step before left them (`addedWidgetsBack`).
///
/// Undo: each widget leaves the field, through the field's own list of
/// widgets wherever the file keeps it (`EPDFForm_DetachWidget`), and then
/// its page, through the page's list, captured as it goes. A field the add
/// split goes back onto its page where its split widget is now. Then the
/// field's dictionary goes back as it was.
///
/// Redo: each widget goes back onto its page at its place, the field's
/// dictionary goes back as the undo found it without these widgets, and
/// each widget joins the field again in its order (`EPDFForm_AttachWidget`)
/// and is put back exactly as it was, look and all. A split field leaves its
/// page again, its split widget taking its place there.
///
/// A page that is gone took its widgets with it.
pub fn added_widgets_back(
    ctx: &mut ChangeContext<'_>,
    step: &AddedWidgetsStep,
) -> Result<Done, EngineError> {
    ctx.authority.require(DocCapability::DocFormsModify)?;
    let removes = step.direction == StepDirection::Remove;
    let undone = match step.reports {
        AddedWidgetsOp::AddWidget => "forms.removeWidget",
        AddedWidgetsOp::Repeat => "forms.repeat",
    };
    let reported = match step.reports {
        AddedWidgetsOp::AddWidget => "forms.addWidget",
        AddedWidgetsOp::Repeat => "forms.repeat",
    };
    let leaves = if removes { undone } else { reported };
    {
        let document = ctx.session.document()?.document();
        let same_kids =
            widget_numbers_of(ctx, step.field_object_number).is_some_and(|now| now == step.kids);
        if !unchanged_since(document, &step.objects)
            || !unchanged_since(document, &step.guards)
            || !same_kids
        {
            return left_alone(ctx, leaves);
        }
    }
    let owned = ctx.session.document()?;
    let document = owned.document();
    let page_index_of = |page: u32| -> Option<u32> {
        PageObjectNumber::new(page).ok().and_then(|page| owned.page_index(page).ok())
    };
    let index_on = |page_index: u32, object_number: u32| -> Option<u32> {
        document.raw_annotation_index_by_object_number(page_index, object_number)
    };
    let remove_at = |page_index: u32, index: u32, what: &str| -> Result<(), EngineError> {
        if document.remove_annotation_raw(page_index, index) {
            Ok(())
        } else {
            Err(failed(format!("{what} could not leave its page")))
        }
    };
    // Moves the entry of `object_number` on a page to `to`: where the one it
    // stands in for was.
    let move_to = |page_index: u32,
                   object_number: u32,
                   to: Option<u32>|
     -> Result<(), EngineError> {
        let (Some(at), Some(to)) = (index_on(page_index, object_number), to) else { return Ok(()) };
        if at == to {
            return Ok(());
        }
        if document.move_annotations_raw(page_index, &[at], to) {
            Ok(())
        } else {
            Err(failed("an annotation could not move"))
        }
    };
    let import_annots = |page_index: u32, capture: &[u8]| -> Result<(), EngineError> {
        if document.import_annotations_raw(page_index, capture) {
            Ok(())
        } else {
            Err(failed("EPDFPage_ImportAnnotsRaw refused a capture"))
        }
    };
    let field = step.field_object_number;
    let split = step.split.as_ref();
    let made = made_of(step);
    let split_page =
        split.and_then(|split| page_index_of(split.merged.widget().page_object_number));
    let mut captures: Vec<PageCapture> = Vec::new();
    let mut widgets: Vec<CapturedWidget> = Vec::new();
    let mut widget_entry: Option<Vec<u8>> = None;
    let objects: Vec<CapturedObject> = if removes {
        // Each widget as it is, to put back exactly on a redo; then it leaves
        // the field's list.
        let deep = WIDGET_KEYS.join(" ");
        for widget in &made {
            let number = widget.widget().annot_object_number;
            let capture = document
                .export_dict_raw(number, &deep)
                .ok_or_else(|| failed(format!("widget {number} could not be captured")))?;
            widgets.push(CapturedWidget { object_number: number, capture });
        }
        for widget in &made {
            if !document.detach_widget(field, widget.widget().annot_object_number) {
                return Err(failed("a widget could not leave its field"));
            }
        }
        let mut by_page: Vec<(u32, Vec<&MetaWidget>)> = Vec::new();
        for widget in &step.added {
            let page = widget.widget().page_object_number;
            if page == 0 {
                continue;
            }
            match by_page.iter_mut().find(|(p, _)| *p == page) {
                Some((_, list)) => list.push(widget),
                None => by_page.push((page, vec![widget])),
            }
        }
        for (page_object_number, on_page) in &by_page {
            let Some(page_index) = page_index_of(*page_object_number) else { continue };
            let page = PageObjectNumber::new(*page_object_number).map_err(|_| failed("no page"))?;
            // An annotation born inline is named by its place: it gets a
            // number before entries move.
            crate::features::annotation::write::delete::promote_inline_annotations(
                document, page_index, page,
            )?;
            let mut indexes: Vec<u32> = on_page
                .iter()
                .filter_map(|widget| index_on(page_index, widget.widget().annot_object_number))
                .collect();
            indexes.sort_unstable();
            if indexes.is_empty() {
                continue;
            }
            let capture = document
                .export_annotations_raw(page_index, &indexes)
                .ok_or_else(|| failed("a page's widgets could not be captured"))?;
            captures.push(PageCapture { page: PageRef::new(page), capture });
            // The last first, so the places of the ones still to go hold.
            for index in indexes.iter().rev() {
                remove_at(page_index, *index, "a widget")?;
            }
        }
        // The split widget leaves its page, and the field takes its place
        // there: where it is now.
        if let (Some(split), Some(split_page)) = (split, split_page) {
            let index = index_on(split_page, split.widget.widget().annot_object_number);
            if let Some(index) = index {
                widget_entry = Some(
                    document
                        .export_annotations_raw(split_page, &[index])
                        .ok_or_else(|| failed("the split widget could not be captured"))?,
                );
                remove_at(split_page, index, "the split widget")?;
            }
            import_annots(split_page, &split.merged_entry)?;
            move_to(split_page, split.merged.widget().annot_object_number, index)?;
        }
        // The field's dictionary as it was; the redo starts from it as it is
        // now, without these widgets.
        revert_objects(document, &step.objects)?
    } else {
        // Every page is checked before the first widget goes back.
        let mut targets = Vec::with_capacity(step.captures.len());
        for capture in &step.captures {
            let Some(page_index) = page_index_of(capture.page.object_number().get()) else {
                return left_alone(ctx, leaves);
            };
            targets.push((page_index, &capture.capture));
        }
        if split.is_some()
            && (split_page.is_none() || split.and_then(|s| s.widget_entry.as_ref()).is_none())
        {
            return left_alone(ctx, leaves);
        }
        // The field leaves its widget's place on the page, and the split
        // widget takes it again.
        if let (Some(split), Some(split_page)) = (split, split_page)
            && let Some(entry) = &split.widget_entry
        {
            let merged = split.merged.widget().annot_object_number;
            let index = index_on(split_page, merged);
            if let Some(index) = index {
                // The field is no object the add made: its entry leaves the
                // page, and it stays.
                remove_at(split_page, index, "the field")?;
                if document
                    .export_dict_canonical(merged, "", "", IGNORED_METADATA_STRINGS)
                    .is_none()
                {
                    return Err(failed(format!("object {merged} went with its entry on the page")));
                }
            }
            import_annots(split_page, entry)?;
            move_to(split_page, split.widget.widget().annot_object_number, index)?;
        }
        for (page_index, capture) in &targets {
            import_annots(*page_index, capture)?;
        }
        let reverted = revert_objects(document, &step.objects)?;
        // Each widget joins the field's own list again, in its order, its
        // value back in a list of values the field has (`/Opt`), then reads
        // as it did.
        for (at, widget) in made.iter().enumerate() {
            let value = step.values.get(at).filter(|value| !value.is_empty());
            let state = step.states.get(at).map_or("", String::as_str);
            let joined = document
                .attach_widget(
                    field,
                    widget.widget().annot_object_number,
                    state,
                    value.map(String::as_str),
                    0,
                )
                .map_err(|_| failed("a widget's on-state is not a name a PDF can hold"))?;
            if !joined {
                return Err(failed("a widget could not join its field again"));
            }
        }
        for widget in &step.widgets {
            if !document.import_dict_raw(&widget.capture) {
                return Err(failed("EPDFDoc_ImportDictRaw refused a capture"));
            }
        }
        reverted
            .into_iter()
            .map(|object| {
                Ok(CapturedObject {
                    after: canonical_dict(document, object.object_number)?,
                    ..object
                })
            })
            .collect::<Result<_, EngineError>>()?
    };
    let mut changed = moved_of(step);
    changed.extend(step.added.iter().cloned());
    let item = match step.reports {
        AddedWidgetsOp::Repeat => repeated_boxes(ctx, field, changed, Vec::new(), removes)?,
        AddedWidgetsOp::AddWidget => link_item(ctx, removes, field, changed)?,
    };
    let guards = if removes {
        Vec::new()
    } else {
        widget_guards(ctx, &made.iter().map(|w| *w.widget()).collect::<Vec<_>>())?
    };
    let kids = widget_numbers_of(ctx, field).unwrap_or_default();
    Ok(Done {
        item,
        reverse: vec![ReverseStep::WidgetsAdded(AddedWidgetsStep {
            reports: step.reports,
            direction: if removes { StepDirection::Restore } else { StepDirection::Remove },
            field_object_number: field,
            added: step.added.clone(),
            split: split.map(|split| SplitWidget {
                merged: split.merged.clone(),
                merged_entry: split.merged_entry.clone(),
                widget: split.widget.clone(),
                widget_entry: if removes { widget_entry.clone() } else { None },
            }),
            objects,
            guards,
            kids,
            states: step.states.clone(),
            values: step.values.clone(),
            widgets: if removes { widgets } else { Vec::new() },
            captures: if removes { captures } else { Vec::new() },
        })],
    })
}

/// A `forms.addWidget` item, or a `forms.removeWidget` one for an add
/// undone (`removed`): the field, and the rows of `widgets` a page shows
/// (`linkItem`).
fn link_item(
    ctx: &ChangeContext<'_>,
    removed: bool,
    field_object_number: u32,
    widgets: Vec<MetaWidget>,
) -> Result<ChangeItem, EngineError> {
    let field = read_field_by_number(ctx, field_object_number)?.field;
    let meta = form_mutation_meta(
        &ctx.session.write_stamp()?,
        vec![field.base.field_ref.clone()],
        widgets,
        None,
    );
    let rows = rows(ctx, &meta)?;
    let field = to_value(&field)?;
    Ok(if removed {
        ChangeItem::FormsRemoveWidget { field, widgets: rows, meta }
    } else {
        ChangeItem::FormsAddWidget { field, widgets: rows, meta }
    })
}

/// What a repeat as boxes answers, and its undo (`undone`) and redo
/// (`repeatedBoxes`): the field as it is now, and of `widgets` (the ones the
/// repeat added or moved) the rows of those a page shows. After an undo that
/// is none of the added ones: the meta names them all, and one without a row
/// is gone.
fn repeated_boxes(
    ctx: &ChangeContext<'_>,
    field_object_number: u32,
    widgets: Vec<MetaWidget>,
    dropped: Vec<Value>,
    undone: bool,
) -> Result<ChangeItem, EngineError> {
    let field = read_field_by_number(ctx, field_object_number)?.field;
    let meta = form_mutation_meta(
        &ctx.session.write_stamp()?,
        vec![field.base.field_ref.clone()],
        widgets,
        None,
    );
    let rows = rows(ctx, &meta)?;
    Ok(ChangeItem::FormsRepeat {
        as_: FormRepeatAs::Boxes,
        fields: vec![to_value(&field)?],
        widgets: rows,
        dropped,
        calculation_order: None,
        meta,
        undone: undone.then_some(true),
    })
}

/// A repeat's fields taken away again (its undo) or brought back (its
/// redo), with the form read once for all of them (`repeatFieldsBack`). A
/// remove deletes each field that still reads as the step before left it,
/// capturing it as it goes; a restore brings back each whose name is free
/// and whose pages are there. The undo's item names the fields that went in
/// `fields`, each as it was.
pub fn repeat_fields_back(
    ctx: &mut ChangeContext<'_>,
    step: &RepeatedFieldsStep,
) -> Result<Done, EngineError> {
    ctx.authority.require(DocCapability::DocFormsModify)?;
    if step.direction == StepDirection::Remove {
        // A field, or a widget of it, someone changed since stays.
        let mut going: Vec<ReadField> = Vec::new();
        for (at, left) in step.left.iter().enumerate() {
            let Some(number) = left["ref"]["objectNumber"].as_u64() else { continue };
            let Some(now) = try_read_field_by_number(ctx, number as u32) else { continue };
            let guards = step.guards.get(at).map_or(&[][..], Vec::as_slice);
            if values_equal(Some(&to_value(&now.field)?), Some(left))
                && unchanged_since(ctx.session.document()?.document(), guards)
            {
                going.push(now);
            }
        }
        if going.is_empty() {
            return left_alone(ctx, "forms.repeat");
        }
        // Each field as its delete removes it, captured before the first one
        // goes.
        let mut captures = Vec::with_capacity(going.len());
        {
            let document = ctx.session.document()?.document();
            for read in &going {
                let capture = document
                    .export_field_raw(read.object_number)
                    .ok_or_else(|| failed("a field could not be captured"))?;
                captures.push(RepeatedFieldCapture {
                    object_number: read.object_number,
                    name: read.field.base.name.clone(),
                    pages: read
                        .field
                        .widgets()
                        .filter_map(|widget| PageObjectNumber::new(widget.page_object_number).ok())
                        .map(PageRef::new)
                        .collect(),
                    capture,
                });
            }
        }
        let refs: Vec<FormFieldRef> = going
            .iter()
            .map(|read| FormFieldRef::ObjectNumber { field: read.object_number })
            .collect();
        let deleted = f::delete_fields(ctx.session.document()?, &mutator(ctx)?, &refs, ctx.cancel)?;
        let fields: Vec<Value> =
            going.iter().map(|read| to_value(&read.field)).collect::<Result<_, _>>()?;
        let meta = form_mutation_meta(
            &ctx.session.write_stamp()?,
            going.iter().map(|read| read.field.base.field_ref.clone()).collect(),
            deleted.removed_widgets.iter().copied().map(MetaWidget::Plain).collect(),
            Some(Vec::new()),
        );
        let calculation_order = deleted.calculation_order.as_ref().map(|order| {
            order.after.iter().map(|n| FormFieldRef::ObjectNumber { field: *n }).collect()
        });
        // The redo brings the fields back first, then into the calculation
        // order.
        let mut reverse = vec![ReverseStep::FieldsRepeat(RepeatedFieldsStep {
            direction: StepDirection::Restore,
            left: Vec::new(),
            guards: Vec::new(),
            captures,
        })];
        if let Some(order) = deleted.calculation_order {
            reverse.push(order_step(order));
        }
        return Ok(Done {
            item: ChangeItem::FormsRepeat {
                as_: FormRepeatAs::Fields,
                fields,
                widgets: Vec::new(),
                dropped: Vec::new(),
                calculation_order,
                meta,
                undone: Some(true),
            },
            reverse,
        });
    }

    // A name another field has, or one it sits under or above, is taken.
    let mut taken = field_names_of(ctx)?;
    let mut back = Vec::new();
    {
        let owned = ctx.session.document()?;
        for capture in &step.captures {
            if crate::features::transfer::plan_form::field_name_taken(&taken, &capture.name) {
                continue;
            }
            if capture.pages.iter().any(|page| owned.page_index(page.object_number()).is_err()) {
                continue;
            }
            taken.insert(capture.name.clone());
            back.push(capture);
        }
    }
    if back.is_empty() {
        return left_alone(ctx, "forms.repeat");
    }
    {
        let document = ctx.session.document()?.document();
        for capture in &back {
            if !document.import_field_raw(&capture.capture) {
                return Err(failed("EPDFForm_ImportFieldRaw refused a capture"));
            }
        }
    }
    let read: Vec<FormFieldDto> = back
        .iter()
        .map(|capture| read_field_by_number(ctx, capture.object_number).map(|read| read.field))
        .collect::<Result<_, _>>()?;
    let meta = form_mutation_meta(
        &ctx.session.write_stamp()?,
        read.iter().map(|field| field.base.field_ref.clone()).collect(),
        read.iter().flat_map(MetaWidget::of_field).collect(),
        None,
    );
    let widgets = rows(ctx, &meta)?;
    let guards = read
        .iter()
        .map(|field| widget_guards(ctx, &field.widgets().copied().collect::<Vec<_>>()))
        .collect::<Result<_, _>>()?;
    let fields = read.iter().map(to_value).collect::<Result<Vec<_>, _>>()?;
    Ok(Done {
        item: ChangeItem::FormsRepeat {
            as_: FormRepeatAs::Fields,
            fields: fields.clone(),
            widgets,
            dropped: Vec::new(),
            calculation_order: None,
            meta,
            undone: None,
        },
        reverse: vec![ReverseStep::FieldsRepeat(RepeatedFieldsStep {
            direction: StepDirection::Remove,
            left: fields,
            guards,
            captures: Vec::new(),
        })],
    })
}
