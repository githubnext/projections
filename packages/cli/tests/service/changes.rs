//! Working-tree changes: what changed, and reading a save whole.

use std::fs;

use projections_cli::scaffold;

use crate::{common::Fixture, conformance::conforms};

#[tokio::test]
async fn working_tree_changes_name_the_projection_parts_that_changed() {
    let fixture = Fixture::new(false, false, false).await;
    let repo = fixture.root.join("repo");
    let script = repo.join(if cfg!(windows) { "collector.ps1" } else { "collector.sh" });
    // Generations start at 1, so this answers at once with the current one.
    let first = fixture.request("GET", "/api/changes?since=0", fixture.auth(), b"").await;
    assert_eq!(first.status, 200);
    conforms("changes", &first.json());
    let start = first.json()["generation"].as_u64().unwrap();
    // The watcher's first state was taken when the server started, so the edit
    // is a change whenever the next poll runs. Long-poll until every expected
    // kind is reported: a slow machine may split the edit over generations.
    let mut source = fs::read_to_string(&script).unwrap();
    source.push_str("\n# edited\n");
    fs::write(&script, source).unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut since = start;
    let mut changes = std::collections::BTreeSet::new();
    while !(changes.contains("extractor:example") && changes.contains("working-tree")) {
        assert!(std::time::Instant::now() < deadline, "the edit was not reported: {changes:?}");
        let changed = fixture
            .request("GET", &format!("/api/changes?since={since}"), fixture.auth(), b"")
            .await
            .json();
        conforms("changes", &changed);
        assert_eq!(changed["complete"], true);
        let generation = changed["generation"].as_u64().unwrap();
        assert!(generation >= since);
        since = generation;
        for kind in changed["changes"].as_array().unwrap() {
            changes.insert(kind.as_str().unwrap().to_owned());
        }
        if since > start {
            // A changed generation carries the working tree's new identity.
            assert_eq!(
                changed["tree"],
                fixture.get("/api/identity?projection=example").await.json()["tree"]
            );
        }
    }
    assert!(since > start);
    assert_eq!(fixture.request("GET", "/api/changes", fixture.auth(), b"").await.status, 400);

    // A working tree without projections of its own says how to make one.
    let definitions = fixture
        .request("GET", "/api/definitions?ref=working-tree", fixture.auth(), b"")
        .await
        .json();
    conforms("definitions", &definitions);
    assert!(definitions.get("setup").is_none());
    // A definition file that doesn't load is listed with where and why, beside the ones that do.
    crate::support::write(
        repo.join(".projections/broken/projection.json"),
        r#"{"id": "broken", "extractor": 7}"#,
    )
    .unwrap();
    let definitions = fixture
        .request("GET", "/api/definitions?ref=working-tree", fixture.auth(), b"")
        .await
        .json();
    conforms("definitions", &definitions);
    assert_eq!(definitions["invalid"][0]["path"], ".projections/broken/projection.json");
    fs::remove_file(repo.join(".projections/broken/projection.json")).unwrap();
    fs::remove_file(repo.join(".projections/example/projection.json")).unwrap();
    let definitions = fixture
        .request("GET", "/api/definitions?ref=working-tree", fixture.auth(), b"")
        .await
        .json();
    conforms("definitions", &definitions);
    assert_eq!(definitions["setup"]["command"], "projections init <id>");
    assert_eq!(definitions["setup"]["prompt"], scaffold::agent_prompt(None).as_str());

    let offline = Fixture::new(false, true, false).await;
    assert_eq!(
        offline.request("GET", "/api/changes?since=0", offline.auth(), b"").await.status,
        404
    );
}

/// Long-polls `/api/changes` after `since` until a generation reports `kind`; returns that generation.
async fn reported(fixture: &Fixture, since: u64, kind: &str) -> u64 {
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(60);
    let mut since = since;
    loop {
        assert!(std::time::Instant::now() < deadline, "{kind} was not reported");
        let changed = fixture
            .request("GET", &format!("/api/changes?since={since}"), fixture.auth(), b"")
            .await
            .json();
        since = changed["generation"].as_u64().unwrap();
        if changed["changes"].as_array().unwrap().iter().any(|reported| reported == kind) {
            return since;
        }
    }
}

#[tokio::test]
async fn editing_a_projections_rules_is_a_rules_change() {
    let fixture = Fixture::new(false, false, false).await;
    let rules = fixture.root.join("repo/.projections/example/rules.yaml");
    let start = fixture.get("/api/changes?since=0").await.json()["generation"].as_u64().unwrap();
    crate::support::write(&rules, "format: projections.rules\nversion: 0\nrules: []\n").unwrap();
    let since = reported(&fixture, start, "rules:example").await;
    // Editing it in place, which leaves its directory as it was, is one too.
    crate::support::write(&rules, "format: projections.rules\nversion: 0\nrules: []\n# edited\n").unwrap();
    reported(&fixture, since, "rules:example").await;
}
