//! `commands of a document that closed` (#1331): what the plugin shows for a
//! document never keeps the document's plugins, or a removed command, in
//! memory. The TypeScript waits for the garbage collector; here a freed value
//! is gone at once, so each test asks a `Weak` right away.

use std::rc::{Rc, Weak};
use std::sync::LazyLock;

use epdf_kernel::engine::{DocumentHandle, Engine, EngineCall};
use epdf_kernel::{AnyPlugin, Kernel, KernelOptions, OpenOptions, OpenSource, Token, define, rt};
use epdf_plugin_commands::*;
use epdf_ui_core::shortcuts::KeyStroke;
use plugin_conformance::fake_engine::{AsEngine, FakeEngine};
use plugin_conformance::test_kernel::settle;
use serde_json::{Value, json};

/// A capability each document has one of, which goes with the document.
#[derive(Clone)]
struct Notes(Rc<()>);

static NOTES: LazyLock<Token<Notes>> = LazyLock::new(|| Token::new("notes"));

fn notes_plugin() -> AnyPlugin {
    define::<Value, Value>("notes")
        .document_scoped()
        .initial_state(|| Value::Null)
        .create(&NOTES, |_| Ok((Notes(Rc::new(())), None)))
        .build()
}

fn def(id: &str) -> CommandDef {
    CommandDef { id: id.into(), label: Some(id.into()), ..CommandDef::default() }
}

/// The fake engine, which calls a document opened without an id `document-0`.
struct NamesDocuments(AsEngine);

impl Engine for NamesDocuments {
    fn open(&self, mut input: Value, options: Option<Value>) -> EngineCall<Rc<dyn DocumentHandle>> {
        if input["id"].is_null() {
            input["id"] = json!("document-0");
        }
        self.0.open(input, options)
    }
    fn destroy(&self) -> EngineCall<()> {
        self.0.destroy()
    }
}

struct Rig {
    kernel: Kernel,
    commands: CommandsCapability,
}

/// The kernel with the notes, and the command `add-note`, which asks for them.
fn started(config: CommandsConfig) -> Rig {
    rt::reset();
    let documents: serde_json::Map<String, Value> = (0..12)
        .map(|n| format!("document-{n}"))
        .chain(["shown", "closed"].map(String::from))
        .map(|id| (id, json!({ "pages": [], "security": { "allows": "*" } })))
        .collect();
    let kernel = Kernel::new(
        Rc::new(NamesDocuments(AsEngine(FakeEngine::new(json!({ "documents": documents }))))),
        vec![notes_plugin(), commands_plugin(config)],
        KernelOptions::default(),
    )
    .expect("a kernel");
    settle(&kernel.start()).expect("started");
    let commands = kernel.capability(&COMMANDS, None).expect("the commands");
    Rig { kernel, commands }
}

fn add_note() -> CommandsConfig {
    let add_note = CommandDef {
        enabled: Some(Rc::new(|context| context.get(&NOTES).map(|_| true))),
        shortcut: Some(Shortcut::One("x".into())),
        ..def("add-note")
    };
    CommandsConfig { commands: Some(vec![add_note.into()]), ..CommandsConfig::default() }
}

impl Rig {
    fn open(&self, id: &str, activate: bool) {
        let opened = self.kernel.documents().open(
            OpenSource::Input(json!({ "kind": "bytes", "id": id, "bytes": { "$bytes": "" } })),
            OpenOptions { activate: Some(activate), ..OpenOptions::default() },
        );
        settle(&opened).expect("opened");
    }

    fn close(&self, id: &str) {
        settle(&self.kernel.documents().close(id)).expect("closed");
    }

    fn notes(&self, id: &str) -> Weak<()> {
        Rc::downgrade(&self.kernel.capability(&NOTES, Some(id)).expect("the notes").0)
    }

    fn execute(&self, id: &str, document: &str) -> ExecuteResult {
        let options =
            ExecuteOptions { document_id: Some(document.into()), ..ExecuteOptions::default() };
        let ran = settle(&self.commands.execute(id, options)).unwrap();
        assert_eq!(ran, ExecuteResult::Executed);
        ran
    }
}

fn press() -> KeyStroke {
    serde_json::from_value(json!({
        "key": "x", "ctrlKey": false, "metaKey": false, "altKey": false, "shiftKey": false,
    }))
    .unwrap()
}

type Read = (&'static str, fn(&Rig, &str) -> Box<dyn std::any::Any>);

// ts: packages/plugin/commands/test/commands.plugin.test.ts:183
#[test]
fn lets_the_documents_plugins_go_also_while_someone_holds_what_a_command_showed() {
    let rig = started(add_note());
    let reads: [Read; 9] = [
        ("resolve", |r, id| {
            let resolved = r.commands.resolve_command("add-note", Some(id)).unwrap().unwrap();
            assert!(resolved.enabled);
            Box::new(resolved)
        }),
        ("resolve, the active one", |r, _| {
            Box::new(r.commands.resolve_command("add-note", None).unwrap())
        }),
        ("list", |r, id| Box::new(r.commands.list_commands(Some(id)).unwrap())),
        ("ids", |r, _| Box::new(r.commands.list_command_ids().unwrap())),
        ("can execute", |r, id| Box::new(r.commands.can_execute("add-note", Some(id)).unwrap())),
        ("refusal", |r, id| Box::new(r.commands.get_refusal("add-note", Some(id)).unwrap())),
        ("stroke", |r, _| {
            let options = MatchStrokeOptions { is_mac: false, in_text_field: false };
            Box::new(r.commands.match_stroke(&press(), options).unwrap().expect("a match"))
        }),
        ("execute", |r, id| Box::new(r.execute("add-note", id))),
        ("in scope", |r, id| {
            Box::new(r.commands.in_scope(id).resolve_command("add-note", None).unwrap())
        }),
    ];
    let mut held = Vec::new();
    for (index, (what, read)) in reads.into_iter().enumerate() {
        let id = format!("document-{index}");
        rig.open(&id, true);
        held.push(read(&rig, &id));
        let notes = rig.notes(&id);
        assert!(notes.upgrade().is_some(), "{what}: the document is open");
        rig.close(&id);
        assert!(notes.upgrade().is_none(), "{what}: the closed document's notes are still held");
    }
}

/// A document that closes while another one is active, and one that is asked
/// about while it closes.
#[test]
fn lets_the_plugins_go_of_a_document_asked_about_as_it_closes() {
    let rig = started(add_note());
    rig.open("shown", true);
    rig.open("document-0", false);
    let notes = rig.notes("document-0");
    let commands = rig.commands.clone();
    // As a toolbar does: every store change reads again.
    let _reads_again = rig.kernel.store().subscribe(Rc::new(move || {
        for id in [None, Some("document-0")] {
            let _ = commands.resolve_command("add-note", id);
            let _ = commands.list_commands(id);
        }
        Ok(())
    }));
    rig.kernel.store().notify();
    rig.close("document-0");
    assert!(notes.upgrade().is_none());
    assert!(rig.commands.resolve_command("add-note", None).unwrap().unwrap().enabled);
}

/// A document's temporary id: what was read under it goes with the document.
#[test]
fn lets_the_plugins_go_of_a_document_that_got_its_own_id() {
    let rig = started(add_note());
    let documents = rig.kernel.documents();
    let seen = Rc::new(std::cell::RefCell::new(Vec::new()));
    let (log, commands) = (seen.clone(), rig.commands.clone());
    let _changed = documents.on_id_changed().on(move |event| {
        log.borrow_mut().push(event.previous_document_id.clone());
        commands.resolve_command("add-note", Some(&event.document_id))?;
        Ok(())
    });
    let commands = rig.commands.clone();
    // The ticket's tab, read while it opens.
    let core = rig.kernel.store().clone();
    let _reads = rig.kernel.store().subscribe(Rc::new(move || {
        for id in core.core().order.clone() {
            let _ = commands.resolve_command("add-note", Some(&id));
        }
        Ok(())
    }));
    let opened = documents.open(
        OpenSource::Input(json!({ "kind": "bytes", "bytes": { "$bytes": "" } })),
        OpenOptions::default(),
    );
    assert_eq!(rig.commands.retained_documents(), 1, "read under the temporary id");
    settle(&opened).expect("opened");
    assert_eq!(*seen.borrow(), ["pending:1"]);
    assert_eq!(rig.kernel.store().core().order, ["document-0"]);
    // Only what was read under the document's own id is left.
    assert_eq!(rig.commands.retained_documents(), 1);
    let notes = rig.notes("document-0");
    rig.close("document-0");
    assert!(notes.upgrade().is_none());
    assert_eq!(rig.commands.retained_documents(), 0);
}

// ts: packages/plugin/commands/test/commands.plugin.test.ts:209
#[test]
fn lets_a_removed_command_go_with_the_plugin_its_functions_captured() {
    let rig = started(add_note());
    rig.open("shown", true);
    let toolbar = [
        rig.commands.resolve_command("add-note", None).unwrap().unwrap(),
        rig.commands.resolve_command("add-note", Some("shown")).unwrap().unwrap(),
    ];
    let reads: [Read; 8] = [
        ("resolve, the active one", |r, _| {
            Box::new(r.commands.resolve_command("approve", None).unwrap().unwrap())
        }),
        ("resolve, a document that stays", |r, _| {
            Box::new(r.commands.resolve_command("approve", Some("shown")).unwrap().unwrap())
        }),
        ("resolve", |r, id| {
            Box::new(r.commands.resolve_command("approve", Some(id)).unwrap().unwrap())
        }),
        ("list", |r, _| Box::new(r.commands.list_commands(None).unwrap())),
        ("ids", |r, _| Box::new(r.commands.list_command_ids().unwrap())),
        ("shortcuts", |r, _| Box::new(r.commands.list_shortcuts().unwrap())),
        ("execute", |r, id| Box::new(r.execute("approve", id))),
        ("stroke", |r, _| {
            let options = MatchStrokeOptions { is_mac: false, in_text_field: false };
            Box::new(r.commands.match_stroke(&press(), options).unwrap())
        }),
    ];
    for (index, (what, read)) in reads.into_iter().enumerate() {
        let id = format!("document-{index}");
        rig.open(&id, false);
        let notes = rig.kernel.capability(&NOTES, Some(&id)).unwrap();
        let captured = Rc::downgrade(&notes.0);
        let approve = CommandDef {
            shortcut: Some(Shortcut::One("a".into())),
            enabled: Some(Rc::new(move |_| Ok(Rc::strong_count(&notes.0) > 0))),
            ..def("approve")
        };
        let options = RegisterCommandOptions::default();
        let remove = rig.commands.register_command(approve, options).unwrap();
        let _held = read(&rig, &id);
        remove();
        rig.close(&id);
        assert!(captured.upgrade().is_none(), "{what}: the removed command is still held");
    }
    assert_eq!(rig.commands.resolve_command("approve", None).unwrap(), None);
    let shown = rig.commands.resolve_command("add-note", Some("shown")).unwrap().unwrap();
    assert!(Rc::ptr_eq(&shown, &toolbar[1]));
    assert!(Rc::ptr_eq(
        &rig.commands.resolve_command("add-note", None).unwrap().unwrap(),
        &toolbar[0]
    ));
}

/// The same for a family that the settings no longer have.
#[test]
fn lets_a_removed_family_go() {
    let captured = Rc::new(());
    let held = Rc::downgrade(&captured);
    let family = CommandFamily {
        prefix: "note:".into(),
        names: Rc::new(|_| Ok(Rc::new(vec!["new".into()]))),
        command: Rc::new(move |name| {
            let captured = captured.clone();
            CommandDef {
                enabled: Some(Rc::new(move |_| Ok(Rc::strong_count(&captured) > 0))),
                ..def(name)
            }
        }),
    };
    let rig = started(add_note());
    rig.open("shown", true);
    let change = |item: CommandItem| {
        let commands = Some(vec![item]);
        rig.commands.update_settings(&CommandsConfig { commands, ..CommandsConfig::default() });
    };
    change(family.into());
    assert!(rig.commands.resolve_command("note:new", None).unwrap().unwrap().enabled);
    change(def("other").into());
    // The next read finds the new settings, and lets go of the old ones.
    assert_eq!(rig.commands.resolve_command("note:new", None).unwrap(), None);
    assert_eq!(rig.commands.retained_families(), 0);
    assert!(held.upgrade().is_none());
}

// ts: packages/plugin/commands/test/commands.plugin.test.ts:270
#[test]
fn keeps_nothing_once_nobody_holds_it_and_answers_the_same_when_asked_again() {
    let rig = started(add_note());
    rig.open("closed", true);
    rig.close("closed");
    for id in ["closed", "never", ""] {
        let resolve = || rig.commands.resolve_command("add-note", Some(id)).unwrap().unwrap();
        let list = || rig.commands.list_commands(Some(id)).unwrap();
        let (command, listed) = (Rc::downgrade(&resolve()), Rc::downgrade(&list()));
        assert!(command.upgrade().is_none(), "{id:?}: a command");
        assert!(listed.upgrade().is_none(), "{id:?}: the list");
        assert!(!resolve().enabled);
        assert_eq!(*list(), [resolve()]);
    }
}

/// Asking about ids that no document has doesn't add up.
#[test]
fn the_ids_nobody_holds_an_answer_for_go_too() {
    let rig = started(add_note());
    rig.open("shown", true);
    let held = rig.commands.resolve_command("add-note", Some("held")).unwrap().unwrap();
    let _shown = rig.commands.resolve_command("add-note", Some("shown")).unwrap();
    for n in 0..100 {
        rig.commands.resolve_command("add-note", Some(&format!("never-{n}"))).unwrap();
        rig.commands.list_commands(Some(&format!("never-{n}"))).unwrap();
    }
    // The open one, the held one, and the last one asked about.
    assert_eq!(rig.commands.retained_documents(), 3);
    let again = rig.commands.resolve_command("add-note", Some("held")).unwrap().unwrap();
    assert!(Rc::ptr_eq(&again, &held));
}

/// A command shows the same after its document closed when nothing about it
/// changed, to whoever still holds it.
#[test]
fn a_held_answer_stays_the_same_object_past_the_close() {
    let rig = started(CommandsConfig {
        commands: Some(vec![def("plain").into()]),
        ..CommandsConfig::default()
    });
    rig.open("closed", true);
    let resolved = rig.commands.resolve_command("plain", Some("closed")).unwrap().unwrap();
    let listed = rig.commands.list_commands(Some("closed")).unwrap();
    rig.close("closed");
    let again = rig.commands.resolve_command("plain", Some("closed")).unwrap().unwrap();
    assert!(Rc::ptr_eq(&again, &resolved));
    assert!(Rc::ptr_eq(&rig.commands.list_commands(Some("closed")).unwrap(), &listed));
}
