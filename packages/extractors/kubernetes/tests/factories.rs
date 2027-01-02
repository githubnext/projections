//! The helpers work as their inputs do: they reject what the definition's inputs reject, before they read anything.

use projections_extractor_kubernetes::{Manifest, Options, defaults, extract, options};
use serde_json::json;

/// A glob `inputs.exclude` declares with a `\` is refused, on every system, rather than leaving nothing out.
#[test]
fn an_exclude_glob_with_a_backslash_is_refused() {
    let failure = options(&json!({"inputs": {"exclude": ["deploy\\*.yaml"]}})).unwrap_err();
    assert!(
        format!("{failure:#}").contains("Use / to separate the folders of a declared path, not \\: deploy\\*.yaml"),
        "{failure:#}"
    );
}

#[test]
fn extract_rejects_the_namespace_the_input_rejects_before_it_reads_anything() {
    // Manifests that can't be read, and a composition naming a stage it lacks: either would fail otherwise.
    let unreadable = [Manifest::rendered("rendered.yaml", "kind: [".to_owned())];
    for namespace in ["", " ", "a\0b"] {
        let input = format!("{:#}", options(&json!({"inputs": {"namespace": namespace}})).unwrap_err());
        let read = extract(&unreadable, Some(namespace), defaults(&Options::default())).unwrap_err();
        assert_eq!(format!("{read:#}"), input, "{namespace:?}");
        let composed = extract(&[], Some(namespace), defaults(&Options::default()).without("nope")).unwrap_err();
        assert_eq!(format!("{composed:#}"), input, "{namespace:?}");
    }
}
