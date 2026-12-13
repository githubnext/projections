use super::describe;
use serde_json::json;

#[test]
fn a_change_is_listed_with_its_context() {
    let view = json!({
        "compared": true,
        "rows": 4,
        "changes": {"added": 1},
        "items": [
            {"id": "tool:view/viewer", "label": "viewer", "kind": "property", "status": "added",
             "context": {"items": [{"id": "tool:view", "label": "view", "kind": "tool"}], "total": 2, "rules": ["callers", "siblings"]}},
            {"id": "tool:check", "label": "check", "kind": "tool", "status": "modified",
             "context": {"items": [{"id": "module", "label": "module", "kind": "module"}], "total": 1, "derived": true}},
            {"id": "tool:view", "label": "view", "kind": "tool", "status": "unchanged"},
            {"id": "tool:serve", "label": "serve", "kind": "tool", "status": "unchanged", "correspondence": "declared",
             "context": {"items": [{"id": "module", "label": "module", "kind": "module"}], "total": 1}},
            {"id": "tool:listen", "label": "listen", "kind": "tool", "status": "unchanged", "correspondence": "declared"},
        ],
    });
    let mut lines = Vec::new();
    describe(&mut lines, &view, &json!({}), "the working tree's");
    let text = lines.join("\n");
    assert!(
        text.contains(
            "- added property viewer [tool:view/viewer]\n  context: tool view [tool:view] and 1 more (added by rules `callers`, `siblings`)"
        ),
        "{text}"
    );
    // A rename is unchanged, but it is a change: listed with its context; the unchanged item without context isn't.
    assert!(
        text.contains("- unchanged (declared) tool serve [tool:serve]\n  context: module module [module]\n"),
        "{text}"
    );
    // A rename without context is listed too.
    assert!(
        text.contains("- unchanged (declared) tool listen [tool:listen]\nSelected"),
        "{text}"
    );
    assert!(!text.contains("[tool:view]\n"), "{text}");
    assert!(
        text.contains("  context: module module [module] (derived: the comparison was saved without context)"),
        "{text}"
    );
}

#[test]
fn a_figure_without_words_is_its_kind_as_written() {
    let view = json!({
        "figures": [
            {"noun": {"singular": "table", "plural": "tables"}, "count": 3, "added": 1},
            {"kind": "service", "count": 1},
            {"kind": "depends-on", "count": 4, "removed": 2},
        ],
    });
    let mut lines = Vec::new();
    describe(&mut lines, &view, &json!({}), "the working tree's");
    let text = lines.join("\n");
    assert!(text.contains("3 tables (+1) · service (1) · depends-on (4) (−2)"), "{text}");
}

#[test]
fn a_comparison_without_changes_says_what_the_page_says_it_tracks() {
    let view = json!({
        "compared": true,
        "rows": 3,
        "changes": {},
        "noChanges": "No workflow changes. Both revisions present the same items.",
    });
    let mut lines = Vec::new();
    describe(&mut lines, &view, &json!({}), "the working tree's");
    let text = lines.join("\n");
    assert!(
        text.contains("Changes: none of 3 items.\nNo workflow changes. Both revisions present the same items."),
        "{text}"
    );
}

/// The page report both agent adapters read (`tests/fixtures/agent-views.json`): its mode in the toolbar's order, its
/// counts, a split, the words of a comparison without changes, and the selection read as VS Code's current view reads them (`pageLines`).
#[test]
fn the_page_report_reads_as_vs_codes() {
    let fixture: serde_json::Value = serde_json::from_str(include_str!("../../../../tests/fixtures/agent-views.json")).unwrap();
    for page in [&fixture["page"], &fixture["page"]["split"], &fixture["page"]["unchanged"]] {
        let view = &page["view"];
        let mut lines = Vec::new();
        describe(&mut lines, view, &json!({"status": view["status"]}), "the working tree's");
        let expected: Vec<&str> = page["lines"].as_array().unwrap().iter().filter_map(|line| line.as_str()).collect();
        let found: Vec<&str> = lines.iter().map(String::as_str).filter(|line| expected.contains(line)).collect();
        assert_eq!(found, expected, "{lines:#?}");
    }
}
