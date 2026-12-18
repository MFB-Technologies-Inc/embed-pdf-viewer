mod common;
use common::{NullDelegate, options};
use epdf_ffi::ViewerError;
use epdf_plugin_history::ffi::{HistoryEvent, HistoryEventListener};
use epdf_viewer_host::{ViewerConfig, ViewerHost};
use futures::executor::block_on;
use std::sync::{Arc, Mutex, mpsc};
use std::time::Duration;

struct HistoryEvents(Mutex<mpsc::Sender<HistoryEvent>>);
impl HistoryEventListener for HistoryEvents {
    fn on_event(&self, event: HistoryEvent) {
        self.0.lock().unwrap().send(event).ok();
    }
    fn on_end(&self) {}
}
fn opened(config: ViewerConfig) -> (Arc<ViewerHost>, String) {
    let host = ViewerHost::new(config, Arc::new(NullDelegate)).unwrap();
    block_on(host.start()).unwrap();
    let document =
        block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
            .unwrap();
    (host, document.id)
}
#[test]
fn missing_history_is_unsupported_and_closed_history_is_revoked() {
    let (host, document) = opened(ViewerConfig::default());
    assert!(
        matches!(block_on(host.history(document)), Err(ViewerError::Kernel { code: Some(code), .. }) if code == "unsupported")
    );
    let (host, document) = opened(ViewerConfig { history: true, ..Default::default() });
    let history = block_on(host.history(document.clone())).unwrap();
    block_on(host.close_document(document)).unwrap();
    assert!(
        matches!(block_on(history.can_undo()), Err(ViewerError::Kernel { code: Some(code), .. }) if code == "instance-closed")
    );
}

#[test]
fn history_confirms_page_undo_redo_without_crossing_documents() {
    let (host, document) =
        opened(ViewerConfig { history: true, page_edit: true, ..Default::default() });
    let other =
        block_on(host.open_document(test_support::fixture(test_support::REPORT), options()))
            .unwrap();
    let history = block_on(host.history(document.clone())).unwrap();
    let other_history = block_on(host.history(other.id)).unwrap();
    let edit = block_on(host.page_edit(document.clone())).unwrap();
    let page = block_on(host.pages(document.clone())).unwrap()[0].page;
    let (sender, receiver) = mpsc::channel();
    let _subscription = history.subscribe(Arc::new(HistoryEvents(Mutex::new(sender))));
    block_on(edit.rotate_by(
        vec![page],
        epdf_plugin_page_edit::ffi::PageEditTurn::Clockwise,
        epdf_ffi::CancelToken::new(),
    ))
    .unwrap();
    assert!(block_on(history.can_undo()).unwrap());
    assert!(!block_on(other_history.can_undo()).unwrap());
    let label = block_on(history.undo_label()).unwrap().unwrap();
    assert!(!label.key.is_empty());
    block_on(history.undo()).unwrap();
    assert!(matches!(
        receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
        HistoryEvent::Undone { redo: false, skipped: 0, .. }
    ));
    assert_eq!(block_on(host.pages(document.clone())).unwrap()[0].rotation, 0);
    block_on(history.redo()).unwrap();
    assert!(matches!(
        receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
        HistoryEvent::Undone { redo: true, .. }
    ));
    assert_eq!(block_on(host.pages(document)).unwrap()[0].rotation, 90);
}

#[test]
fn outline_lifecycle_edits_events_and_saved_identity() {
    use epdf_ffi::document::DocumentEventOriginKind;
    use epdf_plugin_outline::ffi::{
        OutlineCreateOptions, OutlineEvent, OutlineEventListener, OutlineItemInput,
        OutlineItemPatch, OutlinePatchKey, OutlinePosition,
    };
    struct Events(Mutex<mpsc::Sender<OutlineEvent>>);
    impl OutlineEventListener for Events {
        fn on_event(&self, event: OutlineEvent) {
            self.0.lock().unwrap().send(event).ok();
        }
        fn on_end(&self) {}
    }
    let (host, document) = opened(ViewerConfig { outline: true, ..Default::default() });
    let outline = block_on(host.outline(document.clone())).unwrap();
    let cancel = epdf_ffi::CancelToken::new;
    assert_eq!(block_on(outline.status()).unwrap(), epdf_ffi::ResourceStatus::Idle);
    block_on(outline.ensure_loaded(cancel())).unwrap();
    assert_eq!(block_on(outline.status()).unwrap(), epdf_ffi::ResourceStatus::Ready);
    assert!(block_on(outline.current_view_target()).unwrap().is_none());
    assert!(block_on(outline.current_item()).unwrap().is_none());
    assert!(!block_on(outline.is_incomplete()).unwrap());
    assert!(block_on(outline.can_edit()).unwrap());
    let (sender, receiver) = mpsc::channel();
    let _subscription = outline.subscribe(Arc::new(Events(Mutex::new(sender))));
    let parent = block_on(outline.create(
        OutlineItemInput { title: Some("Parent".into()), clear_target: true, ..Default::default() },
        OutlineCreateOptions { select: true },
        cancel(),
    ))
    .unwrap();
    assert_eq!(block_on(outline.selected_items()).unwrap(), vec![parent.item_ref.clone()]);
    assert!(
        matches!(receiver.recv_timeout(Duration::from_secs(2)).unwrap(), OutlineEvent::Changed { origin, kind, .. } if origin.kind == DocumentEventOriginKind::Local && kind == "created")
    );
    let child = block_on(outline.create(
        OutlineItemInput {
            title: Some("Résumé".into()),
            parent: Some(parent.item_ref.clone()),
            color: Some("#ff0000".into()),
            clear_target: true,
            ..Default::default()
        },
        OutlineCreateOptions::default(),
        cancel(),
    ))
    .unwrap();
    block_on(outline.expand(parent.item_ref.clone())).unwrap();
    assert!(block_on(outline.is_expanded(parent.item_ref.clone())).unwrap());
    assert_eq!(block_on(outline.children(Some(parent.item_ref.clone()))).unwrap().len(), 1);
    assert!(
        block_on(outline.rows())
            .unwrap()
            .iter()
            .any(|row| row.item.item_ref == child.item_ref && row.depth == 1)
    );
    block_on(outline.collapse(parent.item_ref.clone())).unwrap();
    block_on(outline.toggle(parent.item_ref.clone())).unwrap();
    block_on(outline.expand_all()).unwrap();
    block_on(outline.collapse_all()).unwrap();
    block_on(outline.reveal(child.item_ref.clone())).unwrap();
    block_on(outline.select(vec![child.item_ref.clone()])).unwrap();
    assert_eq!(
        block_on(outline.activate(child.item_ref.clone())).unwrap(),
        epdf_plugin_link::ffi::LinkActivation::None
    );
    let updated = block_on(outline.update(
        child.item_ref.clone(),
        OutlineItemPatch {
            title: Some("Renamed".into()),
            clear: vec![OutlinePatchKey::Color, OutlinePatchKey::Target],
            ..Default::default()
        },
        cancel(),
    ))
    .unwrap();
    assert!(updated.color.is_none() && updated.target.is_none());
    block_on(outline.move_items(
        vec![child.item_ref.clone()],
        None,
        OutlinePosition::Start,
        cancel(),
    ))
    .unwrap();
    assert!(block_on(outline.item(child.item_ref.clone())).unwrap().unwrap().parent.is_none());
    let bytes =
        block_on(host.save(document.clone(), epdf_viewer_host::SaveMode::Incremental, cancel()))
            .unwrap();
    let reopened = block_on(host.open_document(bytes, options())).unwrap();
    let saved = block_on(host.outline(reopened.id)).unwrap();
    block_on(saved.ensure_loaded(cancel())).unwrap();
    assert_eq!(block_on(saved.item(child.item_ref.clone())).unwrap().unwrap().title, "Renamed");
    block_on(outline.delete_items(vec![child.item_ref, parent.item_ref.clone()], cancel()))
        .unwrap();
    assert!(block_on(outline.item(parent.item_ref)).unwrap().is_none());
    block_on(outline.refresh(cancel())).unwrap();
    block_on(host.close_document(document)).unwrap();
    assert!(
        matches!(block_on(outline.list()), Err(ViewerError::Kernel { code: Some(code), .. }) if code == "instance-closed")
    );
}

#[test]
fn attachments_batch_roundtrip_unicode_names_and_saved_bytes() {
    use epdf_plugin_attachment::ffi::{AttachmentFileSource, AttachmentHome};
    let (host, document) = opened(ViewerConfig { attachment: true, ..Default::default() });
    let attachments = block_on(host.attachments(document.clone())).unwrap();
    let cancel = epdf_ffi::CancelToken::new;
    struct AttachmentEvents(Mutex<mpsc::Sender<epdf_plugin_attachment::ffi::AttachmentEvent>>);
    impl epdf_plugin_attachment::ffi::AttachmentEventListener for AttachmentEvents {
        fn on_event(&self, event: epdf_plugin_attachment::ffi::AttachmentEvent) {
            self.0.lock().unwrap().send(event).ok();
        }
        fn on_end(&self) {}
    }
    let (sender, receiver) = mpsc::channel();
    let _subscription = attachments.subscribe(Arc::new(AttachmentEvents(Mutex::new(sender))));
    assert_eq!(block_on(attachments.status()).unwrap(), epdf_ffi::ResourceStatus::Idle);
    block_on(attachments.ensure_loaded(cancel())).unwrap();
    assert!(matches!(
        receiver.recv_timeout(Duration::from_secs(2)).unwrap(),
        epdf_plugin_attachment::ffi::AttachmentEvent::Resynced { .. }
    ));
    let data = vec![0, 255, 128, 13, 10];
    let added = block_on(attachments.add(
        vec![
            AttachmentFileSource {
                data: data.clone(),
                name: Some("Résumé.bin".into()),
                mime_type: None,
                description: Some("example".into()),
            },
            AttachmentFileSource {
                data: vec![],
                name: Some("Résumé.bin".into()),
                mime_type: None,
                description: None,
            },
        ],
        cancel(),
    ))
    .unwrap();
    assert_eq!(
        added.iter().map(|file| file.name.as_str()).collect::<Vec<_>>(),
        vec!["Résumé.bin", "Résumé (2).bin"]
    );
    assert_ne!(added[0].id, added[1].id);
    let mut changed_ids = Vec::new();
    for event in receiver.try_iter() {
        if let epdf_plugin_attachment::ffi::AttachmentEvent::Changed { files, origin, .. } = event {
            assert_eq!(origin.kind, epdf_ffi::document::DocumentEventOriginKind::Local);
            changed_ids.extend(files.into_iter().map(|file| file.id));
        }
    }
    changed_ids.sort();
    let mut expected_ids = added.iter().map(|file| file.id.clone()).collect::<Vec<_>>();
    expected_ids.sort();
    assert_eq!(changed_ids, expected_ids);
    assert!(matches!(added[0].home, AttachmentHome::Document { .. }));
    assert!(block_on(attachments.can_add()).unwrap());
    assert!(block_on(attachments.can_download()).unwrap());
    assert!(block_on(attachments.can_remove(added[0].clone())).unwrap());
    assert!(!block_on(attachments.is_pending(added[0].clone())).unwrap());
    assert_eq!(block_on(attachments.file(added[0].id.clone())).unwrap(), Some(added[0].clone()));
    block_on(attachments.select(added.clone())).unwrap();
    assert_eq!(block_on(attachments.selected_files()).unwrap(), added);
    let read = block_on(attachments.download(added[0].clone(), cancel())).unwrap();
    assert_eq!(read.data, data);
    assert!(read.mime_type.is_none());
    assert_eq!(
        block_on(attachments.download(added[1].clone(), cancel())).unwrap().data,
        Vec::<u8>::new()
    );
    assert!(block_on(attachments.add(vec![], cancel())).unwrap().is_empty());
    let bytes =
        block_on(host.save(document.clone(), epdf_viewer_host::SaveMode::Incremental, cancel()))
            .unwrap();
    let reopened = block_on(host.open_document(bytes, options())).unwrap();
    let saved = block_on(host.attachments(reopened.id)).unwrap();
    block_on(saved.ensure_loaded(cancel())).unwrap();
    let persisted = block_on(saved.files())
        .unwrap()
        .into_iter()
        .find(|file| file.name == "Résumé.bin")
        .unwrap();
    assert_eq!(block_on(saved.download(persisted, cancel())).unwrap().data, data);
    block_on(attachments.remove(added[0].clone(), cancel())).unwrap();
    assert!(block_on(attachments.file(added[0].id.clone())).unwrap().is_none());
    block_on(attachments.refresh(cancel())).unwrap();
    assert_eq!(block_on(host.host_table_entries()).unwrap(), 0);
    block_on(host.close_document(document)).unwrap();
    assert!(
        matches!(block_on(attachments.files()),Err(ViewerError::Kernel{code:Some(code),..}) if code=="instance-closed")
    );
}

#[test]
fn page_files_download_remove_and_reveal_via_the_annotation_plugin() {
    use epdf_plugin_annotation::ffi::AnnotationAttachmentFile;
    use epdf_plugin_attachment::ffi::AttachmentHome;
    let (host, document) = opened(ViewerConfig {
        interaction: true,
        annotation: Some(String::new()),
        attachment: true,
        ..Default::default()
    });
    let annotations = block_on(host.annotation(document.clone())).unwrap();
    let page = block_on(host.pages(document.clone())).unwrap()[0].page;
    let data = vec![0, 255, 128];
    let reference = block_on(annotations.drafts().create_attachment(
        page,
        epdf_ffi::Point { x: 40.0, y: 40.0 },
        AnnotationAttachmentFile {
            bytes: data.clone(),
            name: "page.bin".into(),
            mime_type: None,
            description: None,
        },
        epdf_ffi::CancelToken::new(),
    ))
    .unwrap();
    let attachments = block_on(host.attachments(document)).unwrap();
    block_on(attachments.ensure_loaded(epdf_ffi::CancelToken::new())).unwrap();
    let page_file = block_on(attachments.files())
        .unwrap()
        .into_iter()
        .find(|file| matches!(file.home, AttachmentHome::Page { .. }))
        .unwrap();
    assert_eq!(
        block_on(attachments.download(page_file.clone(), epdf_ffi::CancelToken::new()))
            .unwrap()
            .data,
        data
    );
    block_on(attachments.reveal(page_file.clone())).unwrap();
    assert!(
        block_on(annotations.selected())
            .unwrap()
            .iter()
            .any(|record| record.annotation_ref == reference)
    );
    block_on(attachments.remove(page_file, epdf_ffi::CancelToken::new())).unwrap();
    assert!(block_on(annotations.get(reference)).unwrap().is_none());
}

#[test]
fn missing_and_restricted_attachments_report_truthful_availability() {
    let (host, document) = opened(ViewerConfig::default());
    assert!(
        matches!(block_on(host.attachments(document)),Err(ViewerError::Kernel{code:Some(code),..}) if code=="unsupported")
    );
    let (host, document) = opened(ViewerConfig {
        scope: Some(vec!["doc.open".into()]),
        attachment: true,
        ..Default::default()
    });
    let attachments = block_on(host.attachments(document)).unwrap();
    assert!(!block_on(attachments.can_add()).unwrap());
    assert!(!block_on(attachments.can_download()).unwrap());
    assert!(
        matches!(block_on(attachments.add(vec![],epdf_ffi::CancelToken::new())),Err(ViewerError::Kernel{code:Some(code),..}) if code=="permission-denied")
    );
}

// ── create, update and delete with history: false ───────────────────────────

/// A document with history on, its annotations, its history, the history's
/// events, and its first page.
type Annotated = (
    Arc<ViewerHost>,
    Arc<epdf_plugin_annotation::ffi::AnnotationHandle>,
    Arc<epdf_plugin_history::ffi::HistoryHandle>,
    mpsc::Receiver<HistoryEvent>,
    Arc<epdf_ffi::Subscription>,
    epdf_ffi::PageRef,
);

fn annotated() -> Annotated {
    let (host, document) = opened(ViewerConfig {
        history: true,
        interaction: true,
        annotation: Some(String::new()),
        ..Default::default()
    });
    let annotations = block_on(host.annotation(document.clone())).unwrap();
    block_on(annotations.refresh(epdf_ffi::CancelToken::new())).unwrap();
    let history = block_on(host.history(document.clone())).unwrap();
    let (sender, receiver) = mpsc::channel();
    let subscription = history.subscribe(Arc::new(HistoryEvents(Mutex::new(sender))));
    let page = block_on(host.pages(document)).unwrap()[0].page;
    (host, annotations, history, receiver, subscription, page)
}

const SQUARE: &str = r#"{"subtype":"square","box":{"x":72,"y":72,"width":100,"height":50}}"#;

fn create(
    annotations: &epdf_plugin_annotation::ffi::AnnotationHandle,
    page: epdf_ffi::PageRef,
    history: Option<bool>,
) -> epdf_ffi::AnnotationRef {
    block_on(annotations.create(
        page,
        SQUARE.into(),
        None,
        None,
        history,
        epdf_ffi::CancelToken::new(),
    ))
    .unwrap()
}

fn update(
    annotations: &epdf_plugin_annotation::ffi::AnnotationHandle,
    annotation: &epdf_ffi::AnnotationRef,
    patch: &str,
    history: Option<bool>,
) {
    block_on(annotations.update(
        annotation.clone(),
        patch.into(),
        history,
        epdf_ffi::CancelToken::new(),
    ))
    .unwrap();
}

fn delete(
    annotations: &epdf_plugin_annotation::ffi::AnnotationHandle,
    annotation: &epdf_ffi::AnnotationRef,
    history: Option<bool>,
) {
    block_on(annotations.delete(annotation.clone(), history, epdf_ffi::CancelToken::new()))
        .unwrap();
}

fn shown(
    annotations: &epdf_plugin_annotation::ffi::AnnotationHandle,
    annotation: &epdf_ffi::AnnotationRef,
) -> Option<epdf_plugin_annotation::ffi::AnnotationRecord> {
    block_on(annotations.get(annotation.clone())).unwrap()
}

/// The next `Undone` event: `(redo, skipped)`.
fn undone(events: &mpsc::Receiver<HistoryEvent>) -> (bool, u64) {
    match events.recv_timeout(Duration::from_secs(5)).expect("a history event") {
        HistoryEvent::Undone { redo, skipped, .. } => (redo, skipped),
        other => panic!("not an undo: {other:?}"),
    }
}

fn can_undo(history: &epdf_plugin_history::ffi::HistoryHandle) -> bool {
    block_on(history.can_undo()).unwrap()
}

fn can_redo(history: &epdf_plugin_history::ffi::HistoryHandle) -> bool {
    block_on(history.can_redo()).unwrap()
}

const MOVED: &str = r#"{"box":{"x":200,"y":200,"width":100,"height":50}}"#;

#[test]
fn unrecorded_create_update_and_delete_leave_nothing_to_undo() {
    let (_host, annotations, history, _events, _subscription, page) = annotated();
    let made = create(&annotations, page, Some(false));
    assert!(shown(&annotations, &made).is_some());
    update(&annotations, &made, r#"{"contents":"from the server"}"#, Some(false));
    assert_eq!(shown(&annotations, &made).unwrap().contents.as_deref(), Some("from the server"));
    delete(&annotations, &made, Some(false));
    assert!(shown(&annotations, &made).is_none());
    assert!(!can_undo(&history) && !can_redo(&history));
    // `None` records each one, as before; `Some(true)` too.
    let recorded = create(&annotations, page, None);
    update(&annotations, &recorded, MOVED, Some(true));
    delete(&annotations, &recorded, None);
    assert_eq!(block_on(history.undo_label()).unwrap().unwrap().key, "annotation.delete");
}

#[test]
fn an_undo_after_unrecorded_changes_of_other_annotations_still_undoes_its_step() {
    let (_host, annotations, history, events, _subscription, page) = annotated();
    let other = create(&annotations, page, Some(false));
    let gone = create(&annotations, page, Some(false));
    let mine = create(&annotations, page, None);
    let theirs = create(&annotations, page, Some(false));
    update(&annotations, &other, r#"{"contents":"from the server"}"#, Some(false));
    delete(&annotations, &gone, Some(false));
    assert_eq!(block_on(history.undo_label()).unwrap().unwrap().key, "annotation.create");
    block_on(history.undo()).unwrap();
    assert_eq!(undone(&events), (false, 0));
    assert!(shown(&annotations, &mine).is_none());
    assert!(shown(&annotations, &theirs).is_some());
    assert!(!can_undo(&history) && can_redo(&history));
    block_on(history.redo()).unwrap();
    assert_eq!(undone(&events), (true, 0));
    assert!(shown(&annotations, &mine).is_some());
}

/// An undo goes by value, as it does after another session's change: what
/// an unrecorded change changed since is left alone, the undo names it
/// skipped, and a step with nothing left to undo leaves the history.
#[test]
fn an_undo_leaves_alone_what_an_unrecorded_change_changed_since() {
    // The user moves it, then the server deletes it: the undo brings
    // nothing back.
    let (_host, annotations, history, events, _subscription, page) = annotated();
    let loaded = create(&annotations, page, Some(false));
    update(&annotations, &loaded, MOVED, None);
    delete(&annotations, &loaded, Some(false));
    assert!(can_undo(&history));
    block_on(history.undo()).unwrap();
    assert_eq!(undone(&events), (false, 1));
    assert!(shown(&annotations, &loaded).is_none());
    assert!(!can_undo(&history) && !can_redo(&history));

    // The user moves it, then the server moves it again: the server's box stays.
    let (_host, annotations, history, events, _subscription, page) = annotated();
    let loaded = create(&annotations, page, Some(false));
    update(&annotations, &loaded, MOVED, None);
    update(
        &annotations,
        &loaded,
        r#"{"box":{"x":300,"y":300,"width":100,"height":50}}"#,
        Some(false),
    );
    block_on(history.undo()).unwrap();
    assert_eq!(undone(&events), (false, 1));
    let rect = shown(&annotations, &loaded).unwrap().rect;
    assert_eq!((rect.x, rect.y), (300.0, 300.0));
    assert!(!can_undo(&history) && !can_redo(&history));

    // The user creates it, then the server changes it: the undo doesn't
    // delete what the server wrote.
    let (_host, annotations, history, events, _subscription, page) = annotated();
    let mine = create(&annotations, page, None);
    update(&annotations, &mine, r#"{"contents":"from the server"}"#, Some(false));
    block_on(history.undo()).unwrap();
    assert_eq!(undone(&events), (false, 1));
    assert_eq!(shown(&annotations, &mine).unwrap().contents.as_deref(), Some("from the server"));
    assert!(!can_undo(&history) && !can_redo(&history));

    // The user creates it, then the server deletes it.
    let (_host, annotations, history, events, _subscription, page) = annotated();
    let mine = create(&annotations, page, None);
    delete(&annotations, &mine, Some(false));
    block_on(history.undo()).unwrap();
    assert_eq!(undone(&events), (false, 1));
    assert!(shown(&annotations, &mine).is_none());
    assert!(!can_undo(&history) && !can_redo(&history));
}

#[test]
fn an_unrecorded_change_keeps_the_redo_stack_and_a_redo_skips_what_it_changed() {
    // An unrecorded create between an undo and its redo leaves the redo
    // there, and the redo leaves the server's annotation alone.
    let (_host, annotations, history, events, _subscription, page) = annotated();
    let mine = create(&annotations, page, None);
    block_on(history.undo()).unwrap();
    assert_eq!(undone(&events), (false, 0));
    let theirs = create(&annotations, page, Some(false));
    assert!(can_redo(&history));
    block_on(history.redo()).unwrap();
    assert_eq!(undone(&events), (true, 0));
    assert!(shown(&annotations, &mine).is_some());
    assert!(shown(&annotations, &theirs).is_some());
    assert!(can_undo(&history) && !can_redo(&history));

    // The user deletes it and undoes that, then the server deletes it: the
    // redo has nothing to delete, and the step leaves the history.
    let (_host, annotations, history, events, _subscription, page) = annotated();
    let loaded = create(&annotations, page, Some(false));
    delete(&annotations, &loaded, None);
    block_on(history.undo()).unwrap();
    assert_eq!(undone(&events), (false, 0));
    assert!(shown(&annotations, &loaded).is_some());
    delete(&annotations, &loaded, Some(false));
    assert!(can_redo(&history));
    block_on(history.redo()).unwrap();
    assert_eq!(undone(&events), (true, 1));
    assert!(shown(&annotations, &loaded).is_none());
    assert!(!can_undo(&history) && !can_redo(&history));
}

#[test]
fn the_annotation_plugin_has_the_ink_eraser() {
    let (host, document) = opened(ViewerConfig {
        annotation: Some(String::new()),
        interaction: true,
        ..Default::default()
    });
    let interaction = block_on(host.interaction(document)).unwrap();
    let tools = block_on(interaction.tools()).unwrap();
    assert!(tools.iter().any(|tool| tool.id == "ink-eraser"), "{:?}", tools.iter().map(|t| &t.id));
}
