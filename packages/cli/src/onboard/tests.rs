use super::{
    bookmarks::{self, BOOKMARKS, MAX_CHANGED_ITEMS, RENDERER_FILTER_IDS, RENDERER_STEPS, bookmark_id, highlights},
    *,
};
use crate::sweep;

fn candidate(id: &str, extractor: &str) -> Value {
    json!({"id": id, "adopted": null, "definition": {"id": id, "title": id, "extractor": extractor, "renderer": "graph"}})
}

fn change(after: &str, number: Option<u64>) -> sweep::Change {
    sweep::Change {
        before: format!("{after}0"),
        after: after.to_owned(),
        title: "Add posts".to_owned(),
        number,
        kind: "merge",
        date: String::new(),
        author: None,
        bot: false,
    }
}

#[test]
fn adopting_previews_writes_and_never_replaces() {
    let root = tempfile::tempdir().unwrap();
    let candidates = vec![candidate("files", "repository-map")];
    let ids = vec!["files".to_owned()];
    let highlights = vec![Highlight {
        projection: "files".to_owned(),
        change: change("abc", Some(4)),
        changes: 3,
    }];
    let preview = adopt(root.path(), &candidates, &ids, &highlights, None, true).unwrap();
    assert_eq!(preview["written"], false);
    assert_eq!(preview["files"][0]["path"], ".github/projections/files.json");
    assert_eq!(preview["files"][1]["path"], BOOKMARKS);
    assert!(!root.path().join(".github").exists());
    // A stale digest is refused.
    let stale = adopt(root.path(), &candidates, &ids, &highlights, Some("sha256:00"), false).unwrap_err();
    assert!(is_conflict(&stale), "{stale:#}");
    let written = adopt(root.path(), &candidates, &ids, &highlights, preview["digest"].as_str(), false).unwrap();
    assert_eq!(written["written"], true);
    let text = std::fs::read_to_string(root.path().join(".github/projections/files.json")).unwrap();
    assert!(text.starts_with("{\n  \"id\": \"files\",\n  \"title\""), "{text}");
    let definition: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(definition["extractor"], "repository-map");
    let text = std::fs::read_to_string(root.path().join(BOOKMARKS)).unwrap();
    assert!(text.contains("    {\n      \"id\": \"files-pr-4\",\n      \"title\""), "{text}");
    let bookmarks: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(bookmarks["bookmarks"][0]["id"], "files-pr-4");
    assert_eq!(bookmarks["bookmarks"][0]["title"], "#4 Add posts");
    // The file exists now.
    let again = adopt(root.path(), &candidates, &ids, &[], None, false).unwrap_err();
    assert!(format!("{again:#}").contains("already exists"), "{again:#}");
    let unknown = adopt(root.path(), &candidates, &["nope".to_owned()], &[], None, true).unwrap_err();
    assert!(format!("{unknown:#}").contains("it proposes files"), "{unknown:#}");
}

#[test]
fn a_candidate_that_can_t_extract_as_proposed_isn_t_adopted() {
    let root = tempfile::tempdir().unwrap();
    let mut blocked = candidate("django-schema", "django-schema");
    blocked["needs"] = json!([
        {"kind": "install", "message": "install Python 3"},
        {"kind": "configuration", "blocking": true, "message": "no manage.py names a settings module: set inputs.settings"},
    ]);
    let error = adopt(root.path(), &[blocked.clone()], &["django-schema".to_owned()], &[], None, true).unwrap_err();
    let error = format!("{error:#}");
    assert!(
        error.starts_with(
            "django-schema isn't adopted: as explore proposes it, it can't extract, because no manage.py names a settings module"
        ),
        "{error}"
    );
    assert!(
        error.ends_with("or write .github/projections/django-schema.json yourself"),
        "{error}"
    );
    // A need that doesn't block, such as an install, adopts it.
    blocked["needs"] = json!([{"kind": "install", "message": "install Python 3"}]);
    adopt(root.path(), &[blocked], &["django-schema".to_owned()], &[], None, true).unwrap();
}

#[test]
fn bookmarking_keeps_an_existing_files_layout() {
    let root = tempfile::tempdir().unwrap();
    let existing = "{\n    \"format\": \"projections.bookmarks\",\n    \"version\": 0,\n    \"bookmarks\": [\n        {\n            \"title\": \"Mine\",\n            \"id\": \"mine\",\n            \"projectionId\": \"files\",\n            \"after\": \"HEAD\"\n        }\n    ]\n}\n";
    std::fs::write(root.path().join(BOOKMARKS), existing).unwrap();
    let candidates = vec![candidate("files", "repository-map")];
    let highlights = vec![Highlight {
        projection: "files".to_owned(),
        change: change("abc", None),
        changes: 1,
    }];
    adopt(root.path(), &candidates, &["files".to_owned()], &highlights, None, false).unwrap();
    let text = std::fs::read_to_string(root.path().join(BOOKMARKS)).unwrap();
    assert!(text.starts_with(&existing[..existing.len() - "\n    ]\n}\n".len()]), "{text}");
    assert!(
            text.ends_with("        },\n        {\n            \"id\": \"files-abc\",\n            \"title\": \"Add posts\",\n            \"projectionId\": \"files\",\n            \"before\": \"abc0\",\n            \"after\": \"abc\"\n        }\n    ]\n}\n"),
            "{text}"
        );
}

#[test]
fn highlights_are_the_most_changed() {
    let changes = vec![change("a", Some(1)), change("b", Some(2)), change("c", None)];
    let cells = vec![
        json!({"projection": "p", "before": "a0", "after": "a", "status": "changed", "changes": 1}),
        json!({"projection": "p", "before": "b0", "after": "b", "status": "changed", "changes": 5}),
        json!({"projection": "p", "before": "c0", "after": "c", "status": "unchanged", "changes": 0}),
        json!({"projection": "q", "before": "c0", "after": "c", "status": "changed", "changes": 9}),
    ];
    let found = highlights("p", &changes, &cells, 3);
    assert!(found.skipped.is_empty());
    let found = found.found;
    assert_eq!(
        found.iter().map(|highlight| highlight.change.after.as_str()).collect::<Vec<_>>(),
        ["b", "a"]
    );
    assert_eq!(bookmark_id(&found[0]), "p-pr-2");
    // Equal counts keep the newest change first, even when its cell comes last, as a swept one does after reused ones.
    let changes = vec![change("d", None), change("e", None), change("f", None), change("g", None)];
    let cells: Vec<Value> = ["e", "f", "g", "d"]
        .iter()
        .map(|after| json!({"projection": "p", "before": format!("{after}0"), "after": after, "status": "changed", "changes": 2}))
        .collect();
    let found = highlights("p", &changes, &cells, 3).found;
    assert_eq!(
        found.iter().map(|highlight| highlight.change.after.as_str()).collect::<Vec<_>>(),
        ["d", "e", "f"]
    );
}

#[test]
fn a_change_that_added_or_removed_the_subject_is_highlighted_last() {
    let changes = vec![change("a", None), change("b", None), change("c", None)];
    let cells = vec![
        json!({"projection": "p", "before": "a0", "after": "a", "status": "changed", "changes": 40, "presence": "added"}),
        json!({"projection": "p", "before": "b0", "after": "b", "status": "changed", "changes": 2}),
        json!({"projection": "p", "before": "c0", "after": "c", "status": "changed", "changes": 3}),
    ];
    let found = highlights("p", &changes, &cells, 3).found;
    assert_eq!(
        found.iter().map(|highlight| highlight.change.after.as_str()).collect::<Vec<_>>(),
        ["c", "b", "a"]
    );
}

#[test]
fn a_projection_without_bookmarks_says_why_and_never_calls_a_failure_no_change() {
    let changes: Vec<_> = ["a", "b", "c", "d"].iter().map(|after| change(after, Some(7))).collect();
    let cell = |after: &str, status: &str| json!({"projection": "p", "before": format!("{after}0"), "after": after, "status": status});
    let failed = |after: &str| {
        let mut cell = cell(after, "failed");
        cell["reason"] = json!("A compatible .NET SDK was not found");
        cell
    };
    let span = "the 4 changes sampled";
    let note = |cells: &[Value]| {
        let found = highlights("p", &changes, cells, 3);
        bookmarks::unbookmarked("p", span, changes.len(), &cells.iter().collect::<Vec<_>>(), &found)
    };
    // Some failed, the rest unchanged: the failures are counted, with their reason, not called no change.
    assert_eq!(
        note(&[failed("a"), failed("b"), cell("c", "unchanged"), cell("d", "unchanged")]).as_deref(),
        Some(
            "p has no bookmarks: it failed on 2 of the 4 changes sampled (A compatible .NET SDK was not found), so its signal is partial; it showed no change on the other 2"
        )
    );
    // Every one failed.
    assert_eq!(
        note(&[failed("a"), failed("b"), failed("c"), failed("d")]).as_deref(),
        Some("p has no bookmarks: it failed on every one of the 4 changes sampled: A compatible .NET SDK was not found")
    );
    // A failure outranks a version bump on the rest.
    let mut bump = cell("c", "changed");
    bump["versionOnly"] = json!(true);
    assert!(note(&[failed("a"), bump.clone()]).unwrap().contains("it failed on 1 of"));
    // None failed: only versions moved, or nothing did.
    assert_eq!(
        note(&[cell("a", "unchanged"), bump]).as_deref(),
        Some("p only moved versions in the last 4 changes (a dependency or action bump), so nothing was bookmarked")
    );
    assert_eq!(
        note(&[cell("a", "unchanged"), cell("b", "unchanged")]).as_deref(),
        Some("p showed no change in the 4 changes sampled, so nothing was bookmarked")
    );
    // With bookmarks, nothing to say.
    let mut changed = cell("b", "changed");
    changed["changes"] = json!(3);
    assert_eq!(note(&[failed("a"), changed]), None);
}

#[test]
fn highlights_pass_over_changes_too_large_to_read() {
    let changes: Vec<_> = ["a", "b", "c", "d", "e"].iter().map(|after| change(after, None)).collect();
    let cell = |after: &str, changes: u64, steps: u64, items: u64| {
        json!({"projection": "p", "before": format!("{after}0"), "after": after, "status": "changed",
            "changes": changes, "steps": steps, "items": items})
    };
    let cells = vec![
        cell("a", 5, 2, 40),
        cell("b", MAX_CHANGED_ITEMS + 1, 2, 400),
        cell("c", 150, RENDERER_STEPS + 1, 300),
        cell("d", 120, 3, RENDERER_FILTER_IDS + 1),
        cell("e", MAX_CHANGED_ITEMS, 4, 900),
    ];
    let found = highlights("p", &changes, &cells, 2);
    // The most-changed readable changes, the oversized ones above them passed over.
    assert_eq!(
        found
            .found
            .iter()
            .map(|highlight| highlight.change.after.as_str())
            .collect::<Vec<_>>(),
        ["e", "a"]
    );
    let skipped: Vec<Value> = found.skipped.iter().map(bookmarks::Skipped::json).collect();
    assert_eq!(
        skipped
            .iter()
            .map(|skipped| (skipped["change"]["after"].as_str().unwrap(), skipped["reason"].as_str().unwrap()))
            .collect::<Vec<_>>(),
        [("b", "changes"), ("c", "steps"), ("d", "items")]
    );
    assert_eq!(skipped[0]["projection"], "p");
    assert_eq!(skipped[0]["changes"], MAX_CHANGED_ITEMS + 1);
    assert_eq!(
        skipped[0]["message"],
        format!(
            "it changed {} items, more than the {MAX_CHANGED_ITEMS} a readable picture shows",
            MAX_CHANGED_ITEMS + 1
        )
    );
    assert!(
        found.skipped[1].line().starts_with("skipped c for p: its picture has 1001 steps"),
        "{}",
        found.skipped[1].line()
    );

    // Only the changes ranked above the last bookmark are reported; one bookmark needs only the first readable change.
    let found = highlights("p", &changes, &cells[..2], 1);
    assert_eq!(found.found.len(), 1);
    assert_eq!(found.skipped.len(), 1);
    // A change with nothing readable reports what it skipped and bookmarks nothing.
    let found = highlights("p", &changes, &cells[1..2], 3);
    assert!(found.found.is_empty());
    assert_eq!(found.skipped[0].reason, "changes");
}

#[test]
fn bookmark_limits_are_the_renderer_sdks() {
    let frame = include_str!("../../../renderers/sdk/src/protocol/frame.ts");
    let limit = |name: &str| {
        let line = frame
            .lines()
            .find(|line| line.trim_start().starts_with(&format!("{name}: ")))
            .unwrap_or_else(|| panic!("rendererLimits.{name} is in frame.ts"));
        line.split(':')
            .nth(1)
            .unwrap()
            .trim()
            .trim_end_matches(',')
            .replace('_', "")
            .parse::<u64>()
            .unwrap()
    };
    assert_eq!(limit("steps"), RENDERER_STEPS);
    assert_eq!(limit("filterIds"), RENDERER_FILTER_IDS);
}

#[test]
fn skipped_changes_read_as_the_command_reports_them() {
    let changes = vec![change("a", Some(4)), change("b", None)];
    let cells = vec![
        json!({"projection": "p", "before": "a0", "after": "a", "status": "changed", "changes": MAX_CHANGED_ITEMS + 1}),
        json!({"projection": "p", "before": "b0", "after": "b", "status": "changed", "changes": 1, "steps": RENDERER_STEPS + 1}),
    ];
    let found = highlights("p", &changes, &cells, 1);
    let result = json!({"skipped": found.skipped.iter().map(bookmarks::Skipped::json).collect::<Vec<_>>()});
    let expected: String = found.skipped.iter().map(|skipped| format!("  {}\n", skipped.line())).collect();
    assert_eq!(skipped_text(&result), expected);
    assert!(expected.contains("skipped #4 for p: it changed 201 items"), "{expected}");
    assert_eq!(skipped_text(&json!({})), "");
}

#[test]
fn an_ignored_bookmarks_file_is_unignored_relative_to_the_gitignore_that_ignores_it() {
    use super::bookmarks::ignored_by;
    let root = ignored_by(".gitignore:1:.*\t.projections-bookmarks.json", ".projections-bookmarks.json").unwrap();
    assert!(
        root.starts_with(".gitignore:1 (`.*`) ignores .projections-bookmarks.json"),
        "{root}"
    );
    assert!(
        root.ends_with("Add `!.projections-bookmarks.json` to .gitignore, or commit it with `git add -f .projections-bookmarks.json`"),
        "{root}"
    );
    // A nested project's `.gitignore` takes a pattern relative to its directory; `git add -f` the repository's path.
    let path = "packages/app/.projections-bookmarks.json";
    let nested = ignored_by(&format!("packages/app/.gitignore:2:.*\t{path}"), path).unwrap();
    assert!(
        nested.ends_with(&format!(
            "Add `!.projections-bookmarks.json` to packages/app/.gitignore, or commit it with `git add -f {path}`"
        )),
        "{nested}"
    );
    // The repository's exclude file is relative to its root.
    let excluded = ignored_by(&format!(".git/info/exclude:1:.*\t{path}"), path).unwrap();
    assert!(excluded.contains(&format!("Add `!{path}` to .git/info/exclude")), "{excluded}");
    // A `!` pattern is the one that unignores it.
    assert_eq!(
        ignored_by(
            ".gitignore:3:!.projections-bookmarks.json\t.projections-bookmarks.json",
            ".projections-bookmarks.json"
        ),
        None
    );
}
