//! The factories work as the inputs do: a pipeline made by hand from the options the definition gives maps the revision
//! as the definition does, each stage taking its part when it's made.

use projections_extractor_repository_layout::{Options, Pipeline, defaults, extract, files, lines, options, tree};
use projections_extractor_sdk::{repository_files, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::Path;

fn run(root: &Path, definition: Value, compose: impl FnOnce(&Options) -> Pipeline) -> anyhow::Result<Value> {
    let cx = testing::context(root, definition).with_files(repository_files(root).unwrap());
    testing::extract(&cx, |cx| extract(cx, compose))
}

#[test]
fn a_pipeline_made_by_hand_maps_as_the_definition_says() {
    let root = tempfile::tempdir().unwrap();
    for path in ["src/main.rs", "src/lib/a.rs", "docs/guide.md", "README.md"] {
        let path = root.path().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, "one\ntwo\n").unwrap();
    }
    let definition =
        |inputs: Value, execution: Value| json!({"id": "map", "extractor": "repository-map", "inputs": inputs, "execution": execution});
    let empty = || definition(json!({}), json!({}));
    for given in [
        definition(json!({}), json!({})),
        definition(json!({"include": ["src/**"], "lines": true}), json!({})),
        definition(json!({"exclude": ["docs/**"], "lines": true}), json!({"maxEntities": 4})),
        definition(json!({"lines": true}), json!({"maxEntities": 3})),
    ] {
        let declared = run(root.path(), given.clone(), defaults).map_err(|error| format!("{error:#}"));
        let options = options(&given).unwrap();
        let by_hand = Pipeline::from(vec![
            files(options.include.clone(), options.exclude.clone()),
            lines(options.lines, options.limit),
            tree(options.limit),
        ]);
        let made = run(root.path(), empty(), |_| by_hand).map_err(|error| format!("{error:#}"));
        assert_eq!(made, declared, "{given}");
    }
}

#[test]
fn the_tree_draws_no_file_the_lines_stage_stopped_before() {
    let root = tempfile::tempdir().unwrap();
    for path in ["a.md", "b.md", "c.md", "d.md", "e.md"] {
        fs::write(root.path().join(path), "one\n").unwrap();
    }
    let empty = json!({"id": "map", "extractor": "repository-map", "inputs": {}});
    let composed = |scan: usize, draw: usize| {
        let by_hand = Pipeline::from(vec![files(vec![], vec![]), lines(true, scan), tree(draw)]);
        run(root.path(), empty.clone(), |_| by_hand).map_err(|error| format!("{error:#}"))
    };
    // A tree whose limit is the scan's fails where the scan stopped, as the built-in does.
    let same = composed(3, 3).unwrap_err();
    assert!(same.contains("more than 3 files and folders"), "{same}");
    // One with a higher limit would draw files without their lines.
    let higher = composed(3, 6).unwrap_err();
    assert!(
        higher.contains("repository-map/lines stopped counting lines at its entity limit (3)"),
        "{higher}"
    );
    // Without counting, the tree's limit is the only one.
    assert!(
        run(root.path(), empty.clone(), |_| Pipeline::from(vec![
            files(vec![], vec![]),
            lines(false, 3),
            tree(6)
        ]))
        .is_ok()
    );
}
