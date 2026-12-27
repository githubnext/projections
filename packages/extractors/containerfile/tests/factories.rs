//! The default composition is made of the public factories alone, in order, and its inputs are read once into
//! `Options`, rejecting what isn't valid before anything is read.

use projections_extractor_containerfile::{
    Options, STAGE_ADD_DOWNLOADS, STAGE_APK_PACKAGES, STAGE_APT_PACKAGES, STAGE_BASE_IMAGES, STAGE_COPIES, STAGE_CURL_DOWNLOADS,
    STAGE_MANIFESTS, STAGE_REGISTRIES, defaults, options,
};
use serde_json::json;

#[test]
fn the_defaults_are_the_named_stages_in_order() {
    assert_eq!(
        defaults(&Options::default()).names(),
        [
            STAGE_BASE_IMAGES,
            STAGE_COPIES,
            STAGE_REGISTRIES,
            STAGE_MANIFESTS,
            STAGE_CURL_DOWNLOADS,
            STAGE_ADD_DOWNLOADS,
            STAGE_APT_PACKAGES,
            STAGE_APK_PACKAGES
        ]
    );
}

#[test]
fn inputs_are_read_into_options() {
    let read = options(
        &json!({"inputs": {"paths": ["docker/**/Dockerfile"], "exclude": ["**/test/**"], "approvedRegistries": ["registry.example.com"]}}),
    )
    .unwrap();
    assert_eq!(
        read,
        Options {
            paths: Some(vec!["docker/**/Dockerfile".into()]),
            exclude: vec!["**/test/**".into()],
            approved_registries: vec!["registry.example.com".into()],
            manifests_path: None,
        }
    );
    assert_eq!(options(&json!({})).unwrap(), Options::default());
    let saved = options(&json!({"inputs": {"manifestsPath": "./ci/manifests/"}})).unwrap();
    assert_eq!(saved.manifests_path.as_deref(), Some("ci/manifests"));
}

#[test]
fn invalid_inputs_fail_with_what_to_set() {
    for inputs in [
        json!({"paths": []}),
        json!({"paths": "Dockerfile"}),
        json!({"approvedRegistries": [1]}),
        json!({"manifestsPath": "../outside"}),
        json!({"manifestsPath": "/etc"}),
        json!({"manifestsPath": 1}),
    ] {
        let error = options(&json!({"inputs": inputs})).unwrap_err();
        assert!(format!("{error}").contains("set it"), "{error}");
    }
}
