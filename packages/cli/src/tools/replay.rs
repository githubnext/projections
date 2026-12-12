//! One view replayed through both agent adapters (`tests/fixtures/agent-views.json`): the viewer's tools read the
//! viewer's defaults, and VS Code's language-model tools send their tab's view to the same pass (`tools/defaults`).
//! Both resolve the same arguments and definition, and their notes differ only in what they call the view.
//! `packages/integrations/vscode/test/agent-views.test.mjs` checks the tab's side of the same fixture.

use serde_json::Value;

use super::{Absent, with_host_defaults, with_view_defaults};
use crate::view::surface::parse_defaults;

const FIXTURE: &str = include_str!("../../tests/fixtures/agent-views.json");

/// VS Code's words when no projection tab is open.
const NO_TAB: Absent<'static> = Absent {
    missing: "no projection tab is open",
    suggested: "no projection tab is open",
};

#[test]
fn both_agent_adapters_resolve_the_same_arguments_from_one_view() {
    let fixture: Value = serde_json::from_str(FIXTURE).unwrap();
    for case in fixture["cases"].as_array().unwrap() {
        let tool = case["tool"].as_str().unwrap();
        let view = &fixture["views"][case["view"].as_str().unwrap()];
        let tab = parse_defaults(&view["view"]).unwrap();
        let viewer = parse_defaults(&view["viewer"]).unwrap();
        let (from_tab, tab_note) = with_host_defaults(tool, case["arguments"].clone(), Some(&tab), NO_TAB).unwrap();
        let (from_viewer, viewer_note) = with_view_defaults(tool, case["arguments"].clone(), Some(&viewer)).unwrap();
        assert_eq!(from_tab, case["input"], "the tab's {case}");
        assert_eq!(from_viewer, case["input"], "the viewer's {case}");
        let surface = tab.named().to_owned();
        let capital = format!("T{}", &surface[1..]);
        let as_viewer = tab_note.map(|note| note.replace(&capital, "The viewer").replace(&surface, "the viewer"));
        assert_eq!(as_viewer, viewer_note, "{case}");
    }
}

#[test]
fn with_no_view_each_host_says_so_in_its_own_words() {
    let (input, note) = with_host_defaults("compare", serde_json::json!({"projection": "deps"}), None, NO_TAB).unwrap();
    assert_eq!(input, serde_json::json!({"projection": "deps"}));
    assert_eq!(
        note.as_deref(),
        Some("Revisions: the ones Projections suggests (no projection tab is open).")
    );
    let refused = with_host_defaults("compare", serde_json::json!({}), None, NO_TAB).unwrap_err();
    assert!(refused.starts_with("Name a projection: no projection tab is open"), "{refused}");
}
