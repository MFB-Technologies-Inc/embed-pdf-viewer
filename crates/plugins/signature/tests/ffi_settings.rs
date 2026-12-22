#![cfg(feature = "uniffi")]

use core::ffi::*;
use epdf_ffi::KernelThread;
use epdf_plugin_signature as core;
use futures::executor::block_on;
use plugin_conformance::test_kernel::{TestKernel, one_document};

#[test]
fn live_settings_merge_notify_and_reset_to_registration() {
    let thread = KernelThread::spawn(|_post| {
        let mut spec = one_document();
        spec["documents"]["b"] = spec["documents"]["a"].clone();
        spec["documents"]["b"]["id"] = serde_json::json!("b");
        TestKernel::open(
            vec![
                epdf_plugin_interaction::interaction_plugin(Default::default()),
                epdf_plugin_form::form_plugin(None),
                core::signature_plugin(core::SignatureConfig {
                    mode: Some(Some(core::SignatureMode::Visual)),
                    ..Default::default()
                }),
            ],
            spec,
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| SignatureHandle::new(k.capability(&core::SIGNATURE).unwrap(), post)),
    )
    .unwrap();
    let post = thread.post();
    let other = block_on(thread.call(move |k| {
        let opened = plugin_conformance::test_kernel::settle(&k.kernel.documents().open(
            epdf_kernel::OpenSource::Input(
                serde_json::json!({"kind":"bytes","id":"b","bytes":{"$bytes":""}}),
            ),
            epdf_kernel::OpenOptions::default(),
        ))
        .unwrap();
        let id = opened["document"]["id"].as_str().unwrap().to_string();
        SignatureHandle::new(k.kernel.capability(&core::SIGNATURE, Some(&id)).unwrap(), post)
    }))
    .unwrap();
    let settings = block_on(handle.settings()).unwrap();
    assert_eq!(settings.mode, Some(SignatureMode::Visual));
    let revision = block_on(thread.call(|k| k.kernel.state_revision())).unwrap();
    let patch = || SignatureSettingsPatch { allow_certify: Some(true), ..Default::default() };
    block_on(handle.update_settings(patch())).unwrap();
    let changed = block_on(handle.settings()).unwrap();
    assert!(changed.allow_certify);
    assert_ne!(changed, settings);
    assert_eq!(block_on(other.settings()).unwrap(), changed);
    assert!(block_on(thread.call(|k| k.kernel.state_revision())).unwrap() > revision);
    block_on(handle.update_settings(Default::default())).unwrap();
    assert_eq!(block_on(handle.settings()).unwrap(), changed);
    assert_eq!(changed.mode, settings.mode);
    block_on(
        handle.update_settings(SignatureSettingsPatch { clear_mode: true, ..Default::default() }),
    )
    .unwrap();
    let cleared = block_on(other.settings()).unwrap();
    assert_eq!(cleared.mode, None);
    assert!(cleared.allow_certify);
    block_on(handle.reset_settings()).unwrap();
    assert_eq!(block_on(handle.settings()).unwrap(), settings);
    assert_eq!(block_on(other.settings()).unwrap(), settings);

    block_on(thread.call(|k| k.close())).unwrap().unwrap();
    let error = block_on(handle.settings()).unwrap_err();
    assert!(
        matches!(error, epdf_ffi::ViewerError::Kernel { code: Some(ref code), .. } if code == "instance-closed")
    );
    assert!(block_on(handle.update_settings(patch())).is_err());
    assert!(block_on(handle.reset_settings()).is_err());
}

#[test]
fn scalar_patches_and_reset_preserve_registered_signer_and_trust_ports() {
    struct Trust;
    impl epdf_signature_core::trust::TrustPort for Trust {
        fn has_qualification(&self) -> bool {
            false
        }

        fn anchors(&self) -> epdf_kernel::Promise<Vec<Vec<u8>>> {
            epdf_kernel::Promise::resolved(vec![vec![7, 8, 9]])
        }
    }
    let thread = KernelThread::spawn(|_| {
        TestKernel::open(
            vec![
                epdf_plugin_interaction::interaction_plugin(Default::default()),
                epdf_plugin_form::form_plugin(None),
                core::signature_plugin(core::SignatureConfig {
                    signing_key: Some(Some(core::SigningKey::Thunk(std::rc::Rc::new(|| {
                        epdf_kernel::Promise::rejected(epdf_kernel::Error::new("registered signer"))
                    })))),
                    trust: Some(Some(std::rc::Rc::new(Trust))),
                    ..Default::default()
                }),
            ],
            one_document(),
        )
    })
    .unwrap();
    let post = thread.post();
    let handle = block_on(
        thread.call(move |k| SignatureHandle::new(k.capability(&core::SIGNATURE).unwrap(), post)),
    )
    .unwrap();
    for reset in [false, true] {
        if reset {
            block_on(handle.reset_settings()).unwrap();
        } else {
            block_on(handle.update_settings(SignatureSettingsPatch {
                mode: Some(SignatureMode::Ask),
                allow_certify: Some(true),
                ..Default::default()
            }))
            .unwrap();
        }
        block_on(thread.call(|k| {
            let cap = k.capability(&core::SIGNATURE).unwrap();
            assert_eq!(cap.retained_ports(), 2);
            let settings = cap.get_settings();
            let core::SigningKey::Thunk(resolve) = settings.signing_key.unwrap() else {
                panic!("registered signer replaced")
            };
            assert_eq!(resolve().peek().unwrap().err().unwrap().message, "registered signer");
            assert_eq!(
                settings.trust.unwrap().anchors().peek().unwrap().unwrap(),
                vec![vec![7, 8, 9]]
            );
        }))
        .unwrap();
    }
}

#[test]
fn validation_revocation_sets_and_clears() {
    let route = || SignatureRevocationRoute {
        url: "https://app.example/revocation".into(),
        headers: vec![],
        timeout_ms: None,
        retries: Some(0),
        max_reply_bytes: None,
    };
    let host = |config: SignatureConfig| {
        let thread = KernelThread::spawn(move |post| {
            TestKernel::open(
                vec![
                    epdf_plugin_interaction::interaction_plugin(Default::default()),
                    epdf_plugin_form::form_plugin(None),
                    host_plugin(
                        config,
                        Default::default(),
                        Default::default(),
                        Default::default(),
                        post,
                    ),
                ],
                one_document(),
            )
        })
        .unwrap();
        let post = thread.post();
        let handle =
            block_on(thread.call(move |k| {
                SignatureHandle::new(k.capability(&core::SIGNATURE).unwrap(), post)
            }))
            .unwrap();
        (thread, handle)
    };

    let (_thread, handle) = host(SignatureConfig::default());
    let settings = block_on(handle.settings()).unwrap();
    assert!(!settings.has_validation_revocation);
    assert!(!settings.has_timestamp_trust);
    block_on(handle.update_settings(SignatureSettingsPatch {
        validation_revocation: Some(route()),
        ..Default::default()
    }))
    .unwrap();
    let settings = block_on(handle.settings()).unwrap();
    assert!(settings.has_validation_revocation);
    // The route for checking is not the one for sealing.
    assert!(!settings.has_revocation);
    // `clear_validation_revocation` wins over a route in the same patch.
    block_on(handle.update_settings(SignatureSettingsPatch {
        validation_revocation: Some(route()),
        clear_validation_revocation: true,
        ..Default::default()
    }))
    .unwrap();
    assert!(!block_on(handle.settings()).unwrap().has_validation_revocation);

    let (_thread, handle) =
        host(SignatureConfig { validation_revocation: Some(route()), ..Default::default() });
    assert!(block_on(handle.settings()).unwrap().has_validation_revocation);
    block_on(handle.update_settings(SignatureSettingsPatch {
        clear_validation_revocation: true,
        ..Default::default()
    }))
    .unwrap();
    assert!(!block_on(handle.settings()).unwrap().has_validation_revocation);
    block_on(handle.reset_settings()).unwrap();
    assert!(block_on(handle.settings()).unwrap().has_validation_revocation);
}
