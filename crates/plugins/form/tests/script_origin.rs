//! `packages/plugin/form/test/script-origin.integration.test.ts` at
//! `b220b1d59a`: who asked for what a document's scripts do. When a script
//! changes a field, the calculations that follow count for whatever started
//! that script, so only a user submits the form, prints it, or gets a message
//! about it. The same goes for the cursor.
//!
//! The rows of an `it.each` are the rows of one test here. What only a real
//! JavaScript engine shows is in the TypeScript test alone: these scripts are
//! the words of [`order_form`].

mod order_form;

use epdf_kernel::rt;
use epdf_plugin_actions::{
    ActionDiagnosticCode, ActionOrigin, ActionPolicyPatch, ActionResultStatus, ActionsConfig,
    ActionsSettingsPatch, OpenSequence, ScriptPhase, TriggerGates,
};
use order_form::*;
use serde_json::json;

fn starts(source: &str) -> Pdf {
    Pdf { start_up: Some(source.into()), ..Default::default() }
}

fn opens(action: serde_json::Value) -> Pdf {
    Pdf { open_action: action, ..Default::default() }
}

fn clicked(source: &str) -> Pdf {
    Pdf { quantity: json!({ "activate": script(source) }), ..Default::default() }
}

fn quantity_on(event: &str, action: serde_json::Value) -> serde_json::Value {
    json!({ event: action })
}

fn plain() -> App {
    App::default()
}

/// Without opening actions, so a script engine that is slow holds nothing up.
fn plain_quiet() -> App {
    with(ActionsConfig { open_sequence: Some(OpenSequence::Off), ..Default::default() })
}

fn on_page(page: u32) -> App {
    App { page: Some(page), ..Default::default() }
}

fn with(config: ActionsConfig) -> App {
    App { config, ..Default::default() }
}

fn nothing() -> Asked {
    Asked::default()
}

// ── nobody asked for what follows ─────────────────────────────────────────────

// ts: packages/plugin/form/test/script-origin.integration.test.ts:282
#[test]
fn a_script_or_a_reset_as_the_document_opens_which_leaves_the_page_the_app_chose() {
    for (pdf, total) in [
        (opens(script(CHANGES_QUANTITY)), "6"),
        (starts(CHANGES_QUANTITY), "6"),
        (opens(reset()), "8"),
    ] {
        let shown = show(pdf, on_page(2));
        assert_eq!(shown.value("total"), total);
        assert_eq!(shown.asked(), nothing());
        assert_eq!(shown.page(), 2);
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:293
#[test]
fn a_page_that_shows() {
    let shown = show(Pdf { page: script(CHANGES_QUANTITY), ..Default::default() }, plain());
    assert_eq!(shown.value("total"), "6");
    assert_eq!(shown.asked(), nothing());
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:299
#[test]
fn a_pointer_that_passes_though_a_message_still_shows_as_from_the_script_itself() {
    let quantity = quantity_on("cursorEnter", script(CHANGES_QUANTITY));
    let shown = show(Pdf { quantity, ..Default::default() }, plain());
    shown.hover("quantity");
    assert_eq!(shown.value("total"), "6");
    assert_eq!(shown.asked(), message("asked"));
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:306
#[test]
fn the_documents_start_up_scripts_which_say_only_where_it_opens() {
    let pdf = Pdf {
        start_up: Some(ASKS.into()),
        quantity: json!({ "activate": script("set note = clicked") }),
        calculation: DOUBLES.into(),
        ..Default::default()
    };
    let shown = show(pdf, plain());
    assert_eq!(shown.asked(), nothing());
    assert_eq!(shown.page(), 1);
    // They ran: what the user does next starts them no second time.
    shown.go(0);
    shown.click("quantity");
    shown.fill("quantity", "3").unwrap();
    assert_eq!(shown.asked(), nothing());
    assert_eq!(shown.page(), 0);
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:322
#[test]
fn the_documents_start_up_scripts_which_a_value_starts_before_the_document_shows() {
    let pdf =
        Pdf { start_up: Some(ASKS.into()), calculation: DOUBLES.into(), ..Default::default() };
    let shown = show(pdf, App { early: Some("3"), ..Default::default() });
    assert_eq!(shown.value("total"), "6");
    assert_eq!(shown.asked(), nothing());
    assert_eq!(shown.page(), 0);
    // The value ran them, so there was nothing left to do as the document opened.
    let opened = shown.opened.borrow();
    assert_eq!(opened[0].status, ActionResultStatus::Inert);
    assert!(opened[0].steps.is_empty() && opened[0].diagnostics.is_empty());
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:334
#[test]
fn the_calculations_again_after_the_engine_refused_a_value() {
    let calculation = format!("{DOUBLES}; {ASKS_HERE}; go +1");
    let shown = show(Pdf { calculation, ..Default::default() }, plain());
    shown.refuse_next();
    let written = shown.fill("quantity", "3");
    assert!(written.unwrap_err().to_string().ends_with("refused"));
    assert_eq!(shown.value("total"), "2");
    // Once, for the value the user gave, and the page it went to stays.
    assert_eq!(shown.asked(), once());
    assert_eq!(shown.page(), 1);
}

// ── nobody moved the cursor ───────────────────────────────────────────────────

fn asks_on(event: &str) -> serde_json::Value {
    json!({ event: script(ASKS_HERE) })
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:352
#[test]
fn a_document_that_opens_puts_it_in_a_box() {
    let pdf = Pdf {
        open_action: script("focus quantity"),
        quantity: asks_on("focus"),
        ..Default::default()
    };
    let shown = show(pdf, plain());
    assert_eq!(shown.cursor().as_deref(), Some("quantity"));
    assert_eq!(shown.asked(), nothing());
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:361
#[test]
fn a_document_that_opens_in_a_window_the_user_comes_to_later() {
    let pdf = Pdf {
        open_action: script("focus quantity"),
        quantity: asks_on("focus"),
        ..Default::default()
    };
    let shown = show(pdf, App { elsewhere: true, ..Default::default() });
    shown.come_to_window();
    assert_eq!(shown.cursor().as_deref(), Some("quantity"));
    assert_eq!(shown.asked(), nothing());
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:372
#[test]
fn a_document_that_opens_puts_it_in_a_box_on_a_page_that_comes_in_later() {
    let pdf =
        Pdf { open_action: script("focus note"), note: asks_on("focus"), ..Default::default() };
    let shown = show(pdf, plain());
    assert_eq!(shown.page(), 2);
    shown.draw("note");
    assert_eq!(shown.cursor().as_deref(), Some("note"));
    assert_eq!(shown.asked(), nothing());
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:383
#[test]
fn a_page_that_shows_puts_it_in_a_box() {
    let pdf =
        Pdf { page: script("focus quantity"), quantity: asks_on("focus"), ..Default::default() };
    let shown = show(pdf, plain());
    assert_eq!(shown.cursor().as_deref(), Some("quantity"));
    assert_eq!(shown.asked(), nothing());
}

/// A PDF whose total asks for `source` as a pointer passes over it.
fn passes(source: &str, quantity: serde_json::Value) -> Pdf {
    Pdf { total: json!({ "cursorEnter": script(source) }), quantity, ..Default::default() }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:395
#[test]
fn a_pointer_that_passes_puts_it_in_a_box() {
    let shown = show(passes("focus quantity", asks_on("focus")), plain());
    shown.hover("total");
    assert_eq!(shown.cursor().as_deref(), Some("quantity"));
    assert_eq!(shown.asked(), message("asked"));
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:405
#[test]
fn a_pointer_that_passes_takes_it_out_of_a_box() {
    let shown = show(passes("focus total", asks_on("blur")), plain());
    shown.enter("quantity");
    shown.hover("total");
    assert_eq!(shown.cursor().as_deref(), Some("total"));
    assert_eq!(shown.asked(), message("asked"));
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:416
#[test]
fn a_pointer_that_passes_hides_the_box_it_is_in() {
    let shown = show(passes("hide quantity", asks_on("blur")), plain());
    shown.enter("quantity");
    shown.hover("total");
    // The box goes from the page, and the cursor with it.
    shown.leave();
    assert_eq!(shown.asked(), message("asked"));
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:428
#[test]
fn a_pointer_that_passes_changes_a_field_whose_calculation_hides_the_box_it_is_in() {
    let mut pdf = passes(CHANGES_QUANTITY, asks_on("blur"));
    pdf.calculation = "value = double quantity; hide quantity".into();
    let shown = show(pdf, plain());
    shown.enter("quantity");
    shown.hover("total");
    assert_eq!(shown.value("total"), "6");
    shown.leave();
    assert_eq!(shown.asked(), message("asked"));
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:442
#[test]
fn a_box_hidden_and_shown_again_is_one_the_user_leaves() {
    let mut pdf = passes("hide quantity", asks_on("blur"));
    pdf.total["cursorExit"] = script("show quantity");
    let shown = show(pdf, plain());
    shown.enter("quantity");
    shown.hover("total");
    shown.pointer("total", "cursorExit");
    shown.leave();
    assert_eq!(shown.asked(), once());
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:455
#[test]
fn a_script_that_asks_for_the_box_it_is_in_already_changes_nothing() {
    let shown = show(passes("focus quantity", asks_on("focus")), plain());
    shown.enter("quantity");
    assert_eq!(shown.asked(), once());
    shown.hover("total");
    shown.leave();
    shown.enter("quantity");
    // Its focus script ran twice, both times for the user.
    let twice = Asked { submitted: 2, printed: 2, messages: vec!["asked".into(); 2] };
    assert_eq!(shown.asked(), twice);
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:470
#[test]
fn and_the_next_move_is_the_users_again() {
    let pdf = Pdf {
        open_action: script("focus quantity"),
        quantity: asks_on("blur"),
        ..Default::default()
    };
    let shown = show(pdf, plain());
    assert_eq!(shown.cursor().as_deref(), Some("quantity"));
    shown.enter("total");
    assert_eq!(shown.asked(), once());
}

// ── the reader stays where they are ───────────────────────────────────────────

// ts: packages/plugin/form/test/script-origin.integration.test.ts:485
#[test]
fn when_the_focus_script_of_a_box_the_document_put_the_cursor_in_asks_for_a_page() {
    let rows = [
        ("asks for a page", script("go 2"), None),
        ("is an action that goes to one", goto(2), None),
        ("is an action that names one", named("LastPage"), None),
        ("puts the cursor in a box on one", script("focus note"), None),
        (
            "changes a field whose calculation asks for one",
            script(CHANGES_QUANTITY),
            Some("value = 6; go 2"),
        ),
    ];
    for (what, action, calculation) in rows {
        let mut pdf = opens(script("focus quantity"));
        pdf.quantity = json!({ "focus": action });
        pdf.calculation = calculation.unwrap_or(CALCULATES).into();
        let shown = show(pdf, App { elsewhere: true, ..Default::default() });
        shown.go(1);
        shown.come_to_window();
        rt::advance(5000.0);
        rt::run_until_stalled();
        assert_eq!(shown.page(), 1, "{what}");
        assert_eq!(shown.cursor().as_deref(), Some("quantity"), "{what}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:514
#[test]
fn but_where_they_chose_no_page_that_script_says_where_the_document_opens() {
    let mut pdf = opens(script("focus quantity"));
    pdf.quantity = json!({ "focus": script("go 2") });
    assert_eq!(show(pdf, plain()).page(), 2);
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:523
#[test]
fn when_anyone_asked_for_a_box_that_comes_in_late() {
    type Ask = fn(&Shown);
    let rows: [(&str, Pdf, Ask); 3] = [
        ("a document that opens", opens(script("focus note")), |_| {}),
        ("a button they clicked", clicked("focus note"), |shown| {
            shown.click("quantity");
        }),
        ("the app", Pdf::default(), |shown| {
            let _ = shown.form.focus(&field_ref("note"), None);
            rt::run_until_stalled();
        }),
    ];
    for (who, pdf, ask) in rows {
        let shown = show(pdf, plain());
        ask(&shown);
        assert_eq!(shown.page(), 2, "{who}");
        shown.go(0);
        shown.draw("note");
        assert_eq!(shown.page(), 0, "{who}");
        assert_eq!(shown.cursor(), None, "{who}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:538
#[test]
fn and_the_cursor_still_goes_into_a_late_box_on_the_page_they_are_on() {
    let shown = show(Pdf::default(), plain());
    let _ = shown.form.focus(&field_ref("note"), None);
    shown.go(2);
    shown.draw("note");
    assert_eq!(shown.cursor().as_deref(), Some("note"));
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:546
// ts: packages/plugin/form/test/script-origin.integration.test.ts:556
#[test]
fn when_a_document_that_opens_puts_the_cursor_in_a_box_on_a_page_the_app_chose() {
    for pdf in [opens(script("focus quantity")), starts("focus quantity")] {
        let shown = show(pdf, on_page(2));
        assert_eq!(shown.asked(), nothing());
        assert_eq!(shown.page(), 2);
        assert_eq!(shown.cursor(), None);
    }
}

// ── the page a script reads as `this.pageNum` ─────────────────────────────────

// ts: packages/plugin/form/test/script-origin.integration.test.ts:565
#[test]
fn is_the_one_that_shows() {
    for (source, from, to) in [("go +1", 1, 2), ("go -1", 2, 1)] {
        let shown = show(clicked(source), plain());
        shown.go(from);
        shown.click("quantity");
        assert_eq!(shown.page(), to, "{source}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:575
#[test]
fn is_the_one_the_document_opens_on_for_its_start_up_scripts() {
    let mut pdf = starts("set note = the shown page");
    pdf.open_destination =
        json!({ "kind": "fit", "page": { "kind": "objectNumber", "objectNumber": 3 } });
    assert_eq!(show(pdf, plain()).value("note"), "2");
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:582
#[test]
fn is_the_same_for_a_fields_own_scripts_also_when_the_form_checks_a_value() {
    let pdf = Pdf {
        quantity: json!({ "validate": script("alert on {page}; refuse") }),
        calculation: "value = the shown page".into(),
        ..Default::default()
    };
    let shown = show(pdf, plain());
    shown.go(1);
    shown.fill("note", "x").unwrap();
    assert_eq!(shown.value("total"), "1");
    let checked = shown.form.validate_values(None);
    rt::run_until_stalled();
    let checked = checked.peek().unwrap().unwrap();
    let messages: Vec<_> =
        checked["invalid"].as_array().unwrap().iter().map(|row| &row["message"]).collect();
    assert_eq!(messages, [&json!("on 1")]);
}

/// Without a page view, `this.pageNum` is the page of the field the script is
/// of, as in the TypeScript's `pageNumberFor`.
#[test]
fn without_a_stage_it_is_the_page_the_scripts_field_is_on() {
    for (field, page) in [("quantity", "0"), ("note", "2")] {
        let mut pdf = Pdf { calculation: String::new(), ..Default::default() };
        let checks = json!({ "validate": script("set total = the shown page") });
        *if field == "note" { &mut pdf.note } else { &mut pdf.quantity } = checks;
        let shown = show(pdf, App { without_stage: true, ..Default::default() });
        shown.fill(field, "7").unwrap();
        assert_eq!(shown.value("total"), page, "{field}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:595
#[test]
fn reads_the_page_a_field_is_on_in_a_button_and_in_a_calculation() {
    let mut pdf = clicked("set note = my page");
    pdf.calculation = "value = page of note".into();
    let shown = show(pdf, plain());
    shown.click("quantity");
    assert_eq!(shown.value("note"), "0");
    assert_eq!(shown.value("total"), "2");
}

// ── the annotations a script finds ────────────────────────────────────────────

fn finds(page: &str) -> String {
    format!("set note = mark on {page}")
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:614
#[test]
fn while_page_3_shows_a_button_that_asks_for_its_own_or_no_page_finds_no_mark_there() {
    for page in ["my page", "no page"] {
        let mut pdf = clicked(&finds(page));
        pdf.calculation = DOUBLES.into();
        pdf.first_mark = "other";
        let shown = show(pdf, plain());
        shown.go(2);
        shown.click("quantity");
        assert_eq!(shown.value("note"), "none", "{page}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:628
#[test]
fn while_page_3_shows_a_script_finds_the_marks_of_the_page_it_asks_for() {
    for (button, page, found) in [
        (true, "the shown page", "on page 3"),
        (true, "my page", "on page 1"),
        (false, "the shown page", "on page 3"),
        (false, "0", "on page 1"),
    ] {
        let source = finds(page);
        let mut pdf = if button {
            clicked(&source)
        } else {
            Pdf { will_save: script(&source), ..Default::default() }
        };
        pdf.calculation = DOUBLES.into();
        let shown = show(pdf, plain());
        shown.go(2);
        if button {
            shown.click("quantity");
        } else {
            shown.dispatch(json!({ "type": "document", "event": "will-save" }));
        }
        assert_eq!(shown.value("note"), found, "{button} {page}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:664
#[test]
fn as_the_document_opens_on_page_3_the_marks_of_the_page_it_asks_for() {
    for (page, found) in [("the shown page", "on page 3"), ("0", "on page 1")] {
        let mut pdf = starts(&finds(page));
        pdf.open_destination =
            json!({ "kind": "fit", "page": { "kind": "objectNumber", "objectNumber": 3 } });
        assert_eq!(show(pdf, plain()).value("note"), found, "{page}");
    }
}

// ── what a start-up script does counts once, as the document opens ────────────

const START: &str = "set note = changed; print; define";

fn prints_by_itself() -> serde_json::Value {
    json!({ "print": { "lifecycle": "allow" } })
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:679
#[test]
fn and_is_in_the_result_of_the_opening() {
    let mut pdf = starts(CHANGES_QUANTITY);
    pdf.calculation = DOUBLES.into();
    let shown = show(pdf, plain());
    assert_eq!(shown.value("total"), "6");
    let opened = shown.opened.borrow();
    assert_eq!(opened[0].status, ActionResultStatus::Executed);
    assert!(opened[0].steps.is_empty() && opened[0].diagnostics.is_empty());
}

/// Every way an app keeps the document's opening from running its scripts.
fn quiet_openings(policy: serde_json::Value) -> [ActionsConfig; 3] {
    let mut blocked = policy.clone();
    blocked["javascript"] = json!({ "lifecycle": "block" });
    [
        order_form::policy(blocked),
        ActionsConfig {
            triggers: Some(TriggerGates { document: Some(false), ..Default::default() }),
            ..order_form::policy(policy.clone())
        },
        ActionsConfig { open_sequence: Some(OpenSequence::Off), ..order_form::policy(policy) },
    ]
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:685
#[test]
fn and_stays_out_when_the_app_allows_it_after_that() {
    for config in quiet_openings(prints_by_itself()) {
        let mut pdf = starts(START);
        pdf.quantity = json!({ "activate": script("tell") });
        pdf.calculation = DOUBLES.into();
        let shown = show(pdf, with(config));
        let policy: ActionPolicyPatch =
            serde_json::from_value(json!({ "javascript": { "lifecycle": "allow" } })).unwrap();
        shown.actions.update_settings(&ActionsSettingsPatch {
            policy: Some(policy),
            triggers: Some(TriggerGates { document: Some(true), ..Default::default() }),
            open_sequence: Some(OpenSequence::Auto),
            ..Default::default()
        });
        shown.click("quantity");
        assert_eq!(shown.asked(), message("works"));
        assert_eq!(shown.value("note"), "1");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:708
#[test]
fn and_not_again_after_a_script_that_never_ends_which_starts_the_scripts_anew() {
    let mut pdf = starts(START);
    pdf.quantity = json!({ "activate": script("hang if note = mine") });
    pdf.note = json!({ "activate": script("tell") });
    pdf.calculation = DOUBLES.into();
    let shown = show(pdf, with(policy(prints_by_itself())));
    assert_eq!(shown.value("note"), "changed");
    shown.fill("note", "mine").unwrap();
    shown.click("quantity");
    shown.click("note");
    let printed_once = Asked { printed: 1, ..message("works") };
    assert_eq!(shown.asked(), printed_once);
    assert_eq!(shown.value("note"), "mine");
}

/// Each check of the values runs the start-up scripts in a script engine of
/// its own, and what they ask for goes with it.
// ts: packages/plugin/form/test/validate-values.integration.test.ts:648
#[test]
fn a_document_greets_once_whatever_is_checked_or_written() {
    let pdf = Pdf {
        start_up: Some("alert Opened".into()),
        quantity: json!({ "validate": script("refuse") }),
        calculation: DOUBLES.into(),
        ..Default::default()
    };
    let shown = show(pdf, with(everything("allow")));
    for _ in 0..3 {
        let checked = shown.form.validate_values(None);
        rt::run_until_stalled();
        assert_eq!(checked.peek().unwrap().unwrap()["valid"], false);
    }
    shown.fill("note", "x").unwrap();
    let _ = shown.fill("quantity", "3");
    assert_eq!(shown.asked(), message("Opened"));
}

// ── the user asked ────────────────────────────────────────────────────────────

// ts: packages/plugin/form/test/script-origin.integration.test.ts:730
#[test]
fn with_a_value() {
    let shown = show(Pdf::default(), plain());
    shown.fill("quantity", "3").unwrap();
    assert_eq!(shown.asked(), once());
    assert_eq!(shown.page(), 1);
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:737
#[test]
fn with_a_click_on_a_button_whose_script_puts_the_cursor_in_a_box() {
    let mut pdf = clicked("focus note");
    pdf.note = asks_on("focus");
    let shown = show(pdf, plain());
    shown.click("quantity");
    assert_eq!(shown.page(), 2);
    shown.draw("note");
    assert_eq!(shown.cursor().as_deref(), Some("note"));
    assert_eq!(shown.asked(), once());
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:749
#[test]
fn with_a_click_on_a_button_whose_script_changes_a_field() {
    let shown = show(clicked(CHANGES_QUANTITY), plain());
    shown.click("quantity");
    assert_eq!(shown.value("total"), "6");
    assert_eq!(shown.asked(), once());
}

// ── an app changes the rules ──────────────────────────────────────────────────

fn everything(decision: &str) -> ActionsConfig {
    let row = row(decision);
    policy(json!({ "alert": row, "submit-form": row, "print": row, "goto": row }))
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:768
#[test]
fn a_document_that_opens_gets_all_it_asks_for() {
    let doubles = |pdf: Pdf| Pdf { calculation: DOUBLES.into(), ..pdf };
    let rows = [
        ("a start-up script", doubles(starts(ASKS))),
        ("a script", doubles(opens(script(ASKS)))),
        ("a calculation after a script", opens(script(CHANGES_QUANTITY))),
        ("a calculation after a start-up script", starts(CHANGES_QUANTITY)),
        ("a calculation after a reset", opens(reset())),
    ];
    for (what, pdf) in rows {
        let shown = show(pdf, with(everything("allow")));
        assert_eq!(shown.asked(), once(), "{what}");
        assert_eq!(shown.page(), 1, "{what}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:780
#[test]
fn a_blocked_script_gets_nothing_it_asks_for() {
    type Act = fn(&Shown);
    let passes = Pdf { quantity: quantity_on("cursorEnter", script(ASKS)), ..Default::default() };
    let rows: [(&str, Pdf, Act); 3] = [
        ("a click's script", clicked(ASKS), |shown| {
            shown.click("quantity");
        }),
        ("the calculation after a value", Pdf::default(), |shown| {
            shown.fill("quantity", "3").unwrap();
        }),
        ("a pointer's script", passes, |shown| shown.hover("quantity")),
    ];
    for (what, pdf, act) in rows {
        let shown = show(pdf, with(everything("block")));
        act(&shown);
        assert_eq!(shown.asked(), nothing(), "{what}");
        assert_eq!(shown.page(), 0, "{what}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:795
#[test]
fn a_rule_decides_the_same_for_a_script_and_an_action() {
    for (kind, asks, action) in [
        ("print", script("print"), named("Print")),
        ("submit-form", script("submit"), submit()),
        ("goto", script("go 1"), goto(1)),
    ] {
        for (decision, times) in [("allow", 1), ("block", 0)] {
            for opening in [&asks, &action] {
                let rules = policy(json!({ kind: { "lifecycle": decision } }));
                let shown = show(opens(opening.clone()), with(rules));
                let asked = shown.asked();
                let got = asked.submitted + asked.printed + shown.page();
                assert_eq!(got, times, "{kind} {decision} {opening}");
            }
        }
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:815
#[test]
fn goto_keeps_a_scripts_cursor_out_of_a_box_that_isnt_in_view() {
    for (decision, codes) in [("block", vec![]), ("report", vec![ActionDiagnosticCode::Blocked])] {
        let rules = policy(json!({ "goto": { "user": decision } }));
        let shown = show(clicked("focus note"), with(rules));
        shown.draw("note");
        shown.click("quantity");
        assert_eq!(shown.cursor(), None, "{decision}");
        assert_eq!(shown.page(), 0, "{decision}");
        // As for a script that goes to a page, and nothing beside it.
        assert_eq!(*shown.reported.borrow(), codes, "{decision}");
    }
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:838
#[test]
fn what_they_stop_a_script_from_is_in_the_actions_result_and_reported_once() {
    let rules = policy(json!({ "alert": { "user": "report" }, "print": { "user": "report" } }));
    let shown = show(clicked("print; alert message"), with(rules));
    let clicked = shown.click("quantity");
    assert_eq!(shown.asked(), nothing());
    assert_eq!(*shown.reported.borrow(), [ActionDiagnosticCode::Blocked; 2]);
    let listed = clicked["result"]["steps"][0]["result"]["diagnostics"].as_array().unwrap();
    let mut listed: Vec<_> = listed
        .iter()
        .map(|said| {
            assert_eq!(said["code"], "blocked");
            said["message"].as_str().unwrap().split(':').next().unwrap()
        })
        .collect();
    listed.sort_unstable();
    assert_eq!(listed, ["alert", "print"]);
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:857
#[test]
fn goto_lets_a_scripts_cursor_into_a_box_that_is_in_view_which_moves_nothing() {
    let rules = policy(json!({ "goto": row("block") }));
    let shown = show(clicked("focus total"), with(rules));
    let before = shown.stage().get_camera();
    shown.click("quantity");
    assert_eq!(shown.cursor().as_deref(), Some("total"));
    assert_eq!(shown.stage().get_camera(), before);
}

// ts: packages/plugin/form/test/script-origin.integration.test.ts:868
#[test]
fn a_start_up_script_only_lends_its_functions() {
    for config in quiet_openings(json!({})) {
        let mut pdf = starts(&format!("{ASKS}; set quantity = 9; define"));
        pdf.calculation = "value = thrice quantity".into();
        let shown = show(pdf, with(config));
        assert_eq!(shown.asked(), nothing());
        shown.fill("quantity", "2").unwrap();
        assert_eq!(shown.value("total"), "6");
        assert_eq!(shown.asked(), nothing());
        assert_eq!(shown.page(), 0);
    }
}

// ── what an app's own message and print are told ──────────────────────────────

const LIFECYCLE: [Told; 2] = [
    ("alert", ActionOrigin::Lifecycle, ScriptPhase::User),
    ("print", ActionOrigin::Lifecycle, ScriptPhase::User),
];
const USER: [Told; 2] = [
    ("alert", ActionOrigin::User, ScriptPhase::User),
    ("print", ActionOrigin::User, ScriptPhase::User),
];

/// An app that shows messages and prints itself, for whoever asks.
fn told_app() -> App {
    let row = row("adapter");
    App {
        config: policy(json!({ "alert": row, "print": row })),
        adapter: true,
        ..Default::default()
    }
}

/// A calculation counts for whatever wrote the value it follows.
#[test]
fn the_app_is_told_a_calculation_after_the_documents_own_script_is_not_the_users() {
    for pdf in [
        Pdf { page: script(CHANGES_QUANTITY), ..Default::default() },
        opens(script(CHANGES_QUANTITY)),
        opens(reset()),
    ] {
        let shown = show(pdf, told_app());
        assert_eq!(sorted(&shown), LIFECYCLE);
    }
    let shown = show(Pdf::default(), told_app());
    shown.fill("quantity", "3").unwrap();
    assert_eq!(sorted(&shown), USER);
}

/// The second pair is the calculation the refused value makes run again.
#[test]
fn the_app_is_told_the_calculation_after_a_refused_value_is_not_the_users() {
    let shown = show(Pdf::default(), told_app());
    shown.refuse_next();
    let _ = shown.fill("quantity", "3");
    let told = sorted(&shown);
    assert_eq!(told, [USER[0], LIFECYCLE[0], USER[1], LIFECYCLE[1]]);
}

/// What the app was told, the messages first.
fn sorted(shown: &Shown) -> Vec<Told> {
    let mut told = shown.told();
    told.sort_by_key(|(what, ..)| *what);
    told
}

/// A format script counts as the calculation before it does. A script's own
/// write is never validated, so a refusal is always the user's.
#[test]
fn a_format_counts_for_whoever_wrote_the_value_and_a_refusal_for_the_user() {
    let formats = |page: serde_json::Value| Pdf {
        page,
        total: json!({ "format": script("alert asked") }),
        calculation: DOUBLES.into(),
        ..Default::default()
    };
    assert_eq!(show(formats(script(CHANGES_QUANTITY)), told_app()).told(), [LIFECYCLE[0]]);
    let shown = show(formats(json!(null)), told_app());
    shown.fill("quantity", "3").unwrap();
    assert_eq!(shown.told(), [USER[0]]);

    let quantity = json!({ "validate": script("alert asked; refuse") });
    let pdf = Pdf {
        page: script(CHANGES_QUANTITY),
        quantity,
        calculation: DOUBLES.into(),
        ..Default::default()
    };
    let shown = show(pdf, told_app());
    assert_eq!((shown.value("quantity"), shown.told()), ("3".to_string(), vec![]));
    let _ = shown.fill("quantity", "5");
    assert_eq!((shown.value("quantity"), shown.told()), ("3".to_string(), vec![USER[0]]));
}

// ── undo, a refusal half way, and a form that changes meanwhile ───────────────

/// A calculation that writes what it is calculated from runs once per value.
#[test]
fn a_calculation_that_changes_its_own_source_ends() {
    let pdf = Pdf {
        page: script(CHANGES_QUANTITY),
        calculation: "value = double quantity; set quantity = 5".into(),
        ..Default::default()
    };
    let shown = show(pdf, plain());
    let ran = shown.runs.borrow().iter().filter(|source| source.starts_with("value")).count();
    assert!(ran <= 3, "the calculation ran {ran} times");
    assert_eq!(shown.asked(), nothing());
}

/// A script's write the engine refuses leaves the form as it was, and the
/// calculation it makes run again asks for nothing.
#[test]
fn a_scripts_write_the_engine_refuses_leaves_nothing_behind() {
    let quantity = quantity_on("cursorEnter", script(CHANGES_QUANTITY));
    let calculation = format!("{DOUBLES}; {ASKS_HERE}; go +1");
    let shown = show(Pdf { quantity, calculation, ..Default::default() }, plain());
    shown.refuse_next();
    shown.hover("quantity");
    assert_eq!((shown.value("quantity"), shown.stored("quantity")), ("1".into(), "1".into()));
    // The calculation of the pointer's value, once.
    assert_eq!(shown.asked(), message("asked"));
    assert_eq!(shown.page(), 1);
}

/// Undoing or redoing what a script wrote runs no script, so nothing it asked
/// for comes again.
#[test]
fn undoing_and_redoing_a_scripts_write_asks_for_nothing() {
    let calculation = format!("{DOUBLES}; alert asked; submit; go 1");
    let shown = show(Pdf { calculation, ..clicked(CHANGES_QUANTITY) }, plain());
    shown.click("quantity");
    let values = || (shown.value("quantity"), shown.value("total"));
    assert_eq!(values(), ("3".into(), "6".into()));
    let changes = shown.changes();
    let [change] = &changes[..] else { panic!("{} changes", changes.len()) };
    assert!(change.history());
    let (ran, asked) = (shown.runs.borrow().len(), shown.asked());
    let undone = shown.undo(change);
    assert_eq!(values(), ("1".into(), "1".into()));
    shown.undo(&undone);
    assert_eq!(values(), ("3".into(), "6".into()));
    assert_eq!((shown.runs.borrow().len(), shown.asked()), (ran, asked));
}

/// A script's write goes through the same rights as the user's: a document
/// nobody may fill in stays as it is, and nothing is calculated.
#[test]
fn a_script_writes_nothing_where_the_user_may_not() {
    let pdf = Pdf {
        page: script(CHANGES_QUANTITY),
        quantity: json!({ "activate": script(CHANGES_QUANTITY) }),
        ..Default::default()
    };
    let shown = show(pdf, App { read_only: true, ..Default::default() });
    shown.click("quantity");
    assert_eq!((shown.stored("quantity"), shown.value("quantity")), ("1".into(), "1".into()));
    assert_eq!((shown.writes(), shown.asked()), (0, nothing()));
    assert!(shown.runs.borrow().iter().filter(|ran| *ran == CHANGES_QUANTITY).count() >= 1);
}

/// The value a user gives while a script's own is still being written counts
/// for the user, and the script's for the script.
#[test]
fn a_value_given_while_a_scripts_write_waits_keeps_its_own_origin() {
    let quantity = quantity_on("cursorEnter", script(CHANGES_QUANTITY));
    let shown = show(Pdf { quantity, ..Default::default() }, told_app());
    let annotation = widget_ref("quantity");
    let _ = shown.actions.dispatch(
        serde_json::from_value(json!({ "type": "annotation", "event": "cursorEnter",
            "page": annotation["page"], "annotation": annotation }))
        .unwrap(),
        None,
    );
    let _ = shown.form.set_value(field_ref("quantity"), json!({ "value": "4" }), None);
    let told = sorted(&shown);
    let count = |origin| told.iter().filter(|(_, by, _)| *by == origin).count();
    assert_eq!((count(ActionOrigin::User), count(ActionOrigin::Hover)), (2, 2), "{told:?}");
}

/// A reset of the document's that was sent on its own while the scripts were
/// starting, and whose value another change replaced meanwhile: the
/// calculations run again, and both times for the document.
#[test]
fn calculations_that_run_again_for_a_form_that_changed_meanwhile_keep_the_origin() {
    let app = told_app();
    let config = ActionsConfig { open_sequence: Some(OpenSequence::Off), ..app.config };
    let pdf = Pdf { will_save: reset(), ..Default::default() };
    let shown = show(pdf, App { config, slow_scripts: true, ..app });
    shown.dispatch(json!({ "type": "document", "event": "will-save" }));
    assert_eq!((shown.value("quantity"), shown.told()), ("4".into(), vec![]));
    shown.write_elsewhere("quantity", "9");
    assert_eq!((shown.stored("quantity"), shown.told()), ("9".into(), vec![]));
    shown.start_scripts();
    assert_eq!(shown.value("total"), "18");
    assert_eq!(sorted(&shown), [LIFECYCLE[0], LIFECYCLE[0], LIFECYCLE[1], LIFECYCLE[1]]);
}

/// A value that was sent on its own while the scripts were starting, and whose
/// calculated rest the engine refuses: the value stays, the total is
/// calculated again, and the app is told that the write failed.
#[test]
fn a_fill_whose_second_half_is_refused_keeps_the_first() {
    let shown = show(Pdf::default(), App { slow_scripts: true, ..plain_quiet() });
    let written = shown.form.set_value(field_ref("quantity"), json!({ "value": "3" }), None);
    shown.write_elsewhere("note", "x");
    assert_eq!((shown.stored("quantity"), shown.stored("total")), ("3".into(), "1".into()));
    shown.refuse_next();
    shown.start_scripts();
    let refused = written.peek().expect("answered").unwrap_err();
    assert!(refused.to_string().ends_with("refused"), "{refused}");
    assert_eq!((shown.value("quantity"), shown.stored("quantity")), ("3".into(), "3".into()));
    assert_eq!((shown.value("total"), shown.stored("total")), ("6".into(), "6".into()));
}

/// A document closed while its script engine loads: the value that waits for
/// its scripts is not written. The scripts may still run, as upstream, and
/// what they ask for goes nowhere.
#[test]
fn a_document_closed_while_its_scripts_start_writes_and_asks_for_nothing() {
    let shown = show(Pdf::default(), App { slow_scripts: true, ..plain_quiet() });
    let written = shown.form.set_value(field_ref("quantity"), json!({ "value": "3" }), None);
    rt::run_until_stalled();
    let closing = shown.kernel.kernel.documents().close("a");
    rt::run_until_stalled();
    rt::advance(60_000.0);
    rt::run_until_stalled();
    assert!(closing.peek().is_some(), "closed");
    shown.start_scripts();
    let refused = written.peek().expect("answered").unwrap_err();
    assert_eq!(refused.code(), Some("instance-closed"), "{refused}");
    assert_eq!((shown.writes(), shown.stored("quantity")), (0, "1".into()));
    assert_eq!(shown.asked(), nothing());
}
