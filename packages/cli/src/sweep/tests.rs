use super::{Cache, Change, since, spread, titles::number};
use serde_json::json;
use std::sync::Arc;

#[test]
fn the_cache_drops_its_oldest_extractions_first() {
    let cache = Cache::default();
    for key in ["a", "b", "c"] {
        cache.insert_bounded(key.to_owned(), Arc::new(json!(key)), 2);
    }
    assert!(cache.get("a").is_none());
    assert_eq!(cache.get("c").as_deref(), Some(&json!("c")));
    // Replacing a key keeps one entry for it.
    cache.insert_bounded("b".to_owned(), Arc::new(json!("B")), 2);
    assert_eq!(cache.get("b").as_deref(), Some(&json!("B")));
    assert_eq!(cache.get("c").as_deref(), Some(&json!("c")));
}

#[test]
fn pull_request_numbers_come_from_messages() {
    assert_eq!(number("Merge pull request #42 from acme/feature", true), Some(42));
    assert_eq!(number("Add exports (#17)", false), Some(17));
    assert_eq!(number("Run reports earlier", false), None);
    // Only the merged pull request counts, never one or an issue the title mentions.
    assert_eq!(number("Fix the proxy (regression from #8284) (#8400)", false), Some(8400));
    assert_eq!(number("issue #2584: keep owners sorted", false), None);
    assert_eq!(number("Revert \"Add exports (#17)\"", false), None);
    assert_eq!(number("Revert \"Add exports (#17)\" (#19)", false), Some(19));
    assert_eq!(number("Close #12 and #13", false), None);
    assert_eq!(number("Merge pull request #42", true), Some(42));
    assert_eq!(number("Merge pull request #x from acme/feature", true), None);
    // A squash merge of a pull request titled like a merge commit is the squash's pull request.
    assert_eq!(number("Merge pull request #42 from acme/feature (#99)", false), Some(99));
    // A merge of GitHub's pull ref, by exactly that shape; other branch names are no pull request.
    assert_eq!(number("Merge remote-tracking branch 'upstream/pull/7156'", true), Some(7156));
    assert_eq!(number("Merge remote-tracking branch 'origin/pull/12' into main", true), Some(12));
    assert_eq!(number("Merge remote-tracking branch 'origin/pull/12-fix'", true), None);
    assert_eq!(number("Merge remote-tracking branch 'origin/feature/pull/12'", true), None);
    assert_eq!(number("Merge remote-tracking branch 'pull/12'", true), None);
    assert_eq!(number("Merge remote-tracking branch 'origin/pull/12' and more", true), None);
    assert_eq!(number("Merge remote-tracking branch 'upstream/pull/7156'", false), None);
}

#[test]
fn merged_pull_requests_are_titled_by_their_own_title() {
    let none = || None;
    assert_eq!(
        super::titles::title("Merge pull request #4 from a/b", "Add posts\n\nMore", true, none),
        "Add posts"
    );
    assert_eq!(
        super::titles::title("Merge pull request #4 from a/b", "", true, none),
        "Merge pull request #4 from a/b"
    );
    assert_eq!(super::titles::title("Add posts (#4)", "Body", false, none), "Add posts (#4)");
    // A merge that says only what it merged is titled by the commit it merged in.
    let merged = || Some("Fix the layer switcher\n".to_owned());
    assert_eq!(
        super::titles::title("Merge remote-tracking branch 'upstream/pull/7156'", "", true, merged),
        "Fix the layer switcher"
    );
    assert_eq!(
        super::titles::title("Merge pull request #4 from a/b", "Add posts", true, merged),
        "Add posts"
    );
    // A merge titled in words keeps its title.
    assert_eq!(
        super::titles::title("Merge authentication and billing fixes", "", true, merged),
        "Merge authentication and billing fixes"
    );
}

#[test]
fn squash_history_with_a_few_old_merges_sweeps_its_commits() {
    let change = |kind: &'static str| super::Change {
        before: "a".into(),
        after: "b".into(),
        title: String::new(),
        number: None,
        kind,
        date: String::new(),
        author: None,
        bot: false,
    };
    let squashed: Vec<_> = (0..20).map(|_| change("commit")).collect();
    assert!(!super::merges_dominate(&squashed));
    let mut mixed = squashed.clone();
    mixed[3] = change("merge");
    assert!(!super::merges_dominate(&mixed), "one merge among recent squashes");
    let merged: Vec<_> = (0..20)
        .map(|index| change(if index % 4 == 0 { "commit" } else { "merge" }))
        .collect();
    assert!(super::merges_dominate(&merged), "a branch that takes changes by merging");
}

#[test]
fn failed_cells_keep_the_end_of_the_extractors_stderr() {
    assert_eq!(super::run::tail("short", 10), "short");
    let long = format!("{}é{}", "a".repeat(10), "z".repeat(5));
    // The cut lands inside `é`, so it moves to the next character.
    assert_eq!(super::run::tail(&long, 6), "…zzzzz");
    let change = super::Change {
        before: "a0".into(),
        after: "a1".into(),
        title: String::new(),
        number: Some(7),
        kind: "commit",
        date: String::new(),
        author: None,
        bot: false,
    };
    let rows = vec![json!({"projection": "api", "status": "ready"})];
    let cells = vec![json!({"projection": "api", "before": "a0", "after": "a1", "status": "failed",
        "error": "Extractor api exited with exit status: 1", "stderr": "one\ntwo\nthree\nfour\nfive\nsix\nTypeError: x is undefined"})];
    let text = super::text(&[change], &rows, &cells);
    // The reason ends the summary line, the lines before it under it.
    assert!(text.contains("failed on 1: TypeError: x is undefined\n"), "{text}");
    assert!(text.contains("      six\n") && !text.contains("      TypeError"), "{text}");
    assert!(!text.contains("      two\n"), "only the last lines: {text}");
}

#[test]
fn sweeps_rank_projections_by_signal_and_say_which_are_noise() {
    let changes: Vec<super::Change> = (0..5)
        .map(|index| super::Change {
            before: format!("b{index}"),
            after: format!("a{index}"),
            title: String::new(),
            number: Some(index + 1),
            kind: "commit",
            date: String::new(),
            author: None,
            bot: false,
        })
        .collect();
    let rows: Vec<_> = ["map", "ci", "schema", "flags"]
        .iter()
        .map(|id| match *id {
            "flags" => json!({"projection": id, "status": "trust", "error": "It runs repository code"}),
            _ => json!({"projection": id, "status": "ready"}),
        })
        .collect();
    let mut cells = Vec::new();
    for (index, change) in changes.iter().enumerate() {
        for (id, changed) in [("map", true), ("ci", false), ("schema", index == 2)] {
            cells.push(json!({"projection": id, "before": change.before, "after": change.after,
                "status": if changed { "changed" } else { "unchanged" }, "changes": usize::from(changed), "steps": usize::from(changed)}));
        }
    }
    let text = super::text(&changes, &rows, &cells);
    let order: Vec<usize> = ["  schema:", "  map:", "  ci:", "  flags:"]
        .iter()
        .map(|line| text.find(line).unwrap_or_else(|| panic!("{line} in {text}")))
        .collect();
    assert!(
        order.windows(2).all(|pair| pair[0] < pair[1]),
        "rare, noisy, quiet, skipped: {text}"
    );
    assert!(text.contains("    likely noise: it changed on 5 of 5 changes"), "{text}");
    assert!(text.contains("    never changed on these 5 changes"), "{text}");
    assert!(
        text.contains("Worth a look: schema.\nLikely noise (changed on nearly every change): map.\nNever changed here: ci.\n"),
        "{text}"
    );
    // Without anything in between, the sweep says so.
    let rows = vec![
        json!({"projection": "map", "status": "ready"}),
        json!({"projection": "ci", "status": "ready"}),
    ];
    let cells: Vec<_> = cells.into_iter().filter(|cell| cell["projection"] != "schema").collect();
    assert!(super::text(&changes, &rows, &cells).contains("None of these singles out particular changes"));
}

#[test]
fn a_few_changes_are_too_few_to_judge() {
    let cells: Vec<_> = (0..3)
        .map(|_| json!({"projection": "map", "status": "changed"}))
        .chain([json!({"projection": "map", "status": "failed"})])
        .collect();
    let tally = super::signal::tally("map", &cells);
    assert_eq!((tally.changed, tally.judged, tally.failed), (3, 3, 1));
    assert_eq!(tally.signal, super::signal::Signal::Unknown);
    let cells: Vec<_> = (0..5)
        .map(|index| json!({"projection": "map", "status": if index < 4 { "changed" } else { "unchanged" }}))
        .collect();
    assert_eq!(super::signal::tally("map", &cells).signal, super::signal::Signal::Noisy, "4 of 5");
}

#[test]
fn a_failure_is_said_in_the_extractor_s_own_words() {
    let cell = json!({"status": "failed", "error": "Extractor x exited with exit status: 1",
        "stderr": "warming up\nDuplicate workspace package name \"superego\"\n\n"});
    assert_eq!(super::failure_reason(&cell), "Duplicate workspace package name \"superego\"");
    assert_eq!(super::failure_reason(&json!({"error": "Timed out"})), "Timed out");
    // What went wrong, not where: a .NET helper's exception ends with its stack trace.
    let stderr = [
        "System.InvalidOperationException: Source generation failed:",
        "error CS8785: Generator 'ValueObjectGenerator' failed to generate source.",
        "   at Projections.Dotnet.PublicApi.Compile(Arguments arguments)",
        "--- End of stack trace from previous location ---",
        "   at Projections.Dotnet.Program.Main(String[] args)",
    ]
    .join("\n");
    let cell = json!({"status": "failed", "stderr": stderr});
    assert_eq!(
        super::failure_reason(&cell),
        "error CS8785: Generator 'ValueObjectGenerator' failed to generate source."
    );
    // A trace longer than the stderr a cell keeps: its tail starts inside a frame, so the runner's error says why.
    let frames: String = (0..60)
        .map(|step| format!("   at Projections.Dotnet.Generator.Step{step:03}(String[] args)\n"))
        .collect();
    let stderr = super::run::tail(&format!("error CS8785: the generator failed.\n{frames}"), 2048);
    assert!(stderr.starts_with('…') && !stderr.contains("CS8785"), "{stderr}");
    let cell = json!({"status": "failed", "error": "Extractor dotnet-public-api exited with exit status: 1", "stderr": stderr});
    assert_eq!(
        super::failure_reason(&cell),
        "Extractor dotnet-public-api exited with exit status: 1"
    );
}

#[test]
fn a_sweep_counts_its_failed_extractions() {
    let cell = |status: &str| json!({"projection": "api", "status": status, "error": "Extractor api exited with exit status: 1"});
    assert_eq!(super::failures(&[cell("changed"), cell("unchanged")]), None);
    assert_eq!(
        super::failures(&[cell("changed"), cell("failed")]).as_deref(),
        Some("1 of 2 extractions failed. The first, api: Extractor api exited with exit status: 1")
    );
    assert!(!super::every_cell_failed(&[cell("changed"), cell("failed")]));
    assert!(super::every_cell_failed(&[cell("failed"), cell("failed")]));
    assert!(!super::every_cell_failed(&[]), "a sweep that ran nothing didn't fail");
}

/// A comparison of `changes`: `(collection, id, status)`.
fn compared(changes: &[(&str, &str, &str)]) -> serde_json::Value {
    json!({"comparison": {"changes": changes.iter().map(|(collection, id, status)| {
        let mut change = json!({"collection": collection, "id": id, "status": status});
        if *status != "added" {
            change["before"] = json!([id]);
        }
        if *status != "removed" {
            change["after"] = json!([id]);
        }
        change
    }).collect::<Vec<_>>()}})
}

/// The version attributes `projections explore` writes into the built-in GitHub Actions and dependency projections.
const ACTIONS: &[&str] = &["ref", "uses", "image"];
const DEPENDENCIES: &[&str] = &["version", "resolved", "revision"];

#[test]
fn an_action_bump_only_moves_versions() {
    use super::versions::version_only;
    let document = |reference: &str, image: &str| {
        json!({"extraction": {"entities": [
            {"id": "job:build", "kind": "job", "label": "build",
             "data": {"steps": {"actions": [{"action": "actions/checkout", "ref": reference}]},
                      "container": {"image": image}},
             "evidence": [{"kind": "file", "source": ".github/workflows/ci.yml"}]},
        ], "relationships": []}})
    };
    let job = compared(&[("entities", "job:build", "modified")]);
    let actions = |before: &serde_json::Value, after: &serde_json::Value| version_only(ACTIONS, &job, before, after);
    let before = document("v4", "node:20.1.0");
    assert!(actions(&before, &document("v5", "node:20.2.0")));
    assert!(actions(
        &before,
        &document("11bd71901bbe5b1630ceea73d27597364c9af683", "node:20.1.0")
    ));
    let digest = |hash: &str| format!("node@sha256:{}", hash.repeat(64));
    assert!(actions(&document("v4", &digest("a")), &document("v4", &digest("b"))));
    // Another ref, or anything outside the version attributes, is a real change.
    assert!(!actions(&before, &document("main", "node:20.1.0")));
    let mut renamed = document("v5", "node:20.1.0");
    renamed["extraction"]["entities"][0]["label"] = json!("compile");
    assert!(!actions(&before, &renamed));
    let added = compared(&[("entities", "job:test", "added")]);
    assert!(!version_only(ACTIONS, &added, &before, &before));
    assert!(!version_only(ACTIONS, &compared(&[]), &before, &before));
}

/// A Node workspace's dependency graph, as workspace-dependencies extracts it: the workspace `web` (at
/// `version`) declares `a`, which pulls in `b` at `transitive`, and `b` pulls in each of `extra`.
fn graph(version: &str, transitive: &str, extra: &[&str]) -> serde_json::Value {
    let mut entities = vec![
        json!({"id": "workspace:web", "kind": "package", "label": "web",
               "data": {"workspaceMember": true, "path": ".", "version": version}}),
        json!({"id": "package:a", "kind": "external-package", "label": "a", "data": {"version": "1.0.0"}}),
        json!({"id": "package:b", "kind": "external-package", "label": "b", "data": {"version": transitive}}),
    ];
    let mut relationships = vec![
        json!({"id": "dependency:[\"web\",\"dependencies\",\"a\"]", "kind": "dependencies", "from": "workspace:web",
               "to": "package:a", "label": "^1.0.0", "data": {"type": "dependencies", "version": "^1.0.0", "resolved": "1.0.0"}}),
        json!({"id": "dependency:[\"package:a\",\"dependencies\",\"b\"]", "kind": "dependencies", "from": "package:a",
               "to": "package:b", "label": format!("^{transitive}"), "data": {"type": "dependencies", "version": format!("^{transitive}")},
               "evidence": [{"kind": "file", "source": "package-lock.json"}]}),
    ];
    for name in extra {
        entities.push(json!({"id": format!("package:{name}"), "kind": "external-package", "label": name, "data": {"version": "0.1.0"}}));
        relationships.push(json!({"id": format!("dependency:[\"package:b\",\"dependencies\",\"{name}\"]"), "kind": "dependencies",
            "from": "package:b", "to": format!("package:{name}"), "label": "^0.1.0", "data": {"type": "dependencies", "version": "^0.1.0"}}));
    }
    json!({"extraction": {"entities": entities, "relationships": relationships}})
}

#[test]
fn lockfile_only_transitive_churn_only_moves_versions() {
    use super::versions::version_only;
    let dependencies = |changes: &[(&str, &str, &str)], before: &serde_json::Value, after: &serde_json::Value| {
        version_only(DEPENDENCIES, &compared(changes), before, after)
    };
    let b_edge = "dependency:[\"package:a\",\"dependencies\",\"b\"]";
    let c_edge = "dependency:[\"package:b\",\"dependencies\",\"c\"]";
    let before = graph("1.0.0", "2.0.0", &[]);
    // A Renovate bump that only rewrote the lockfile: a transitive package moved, pulling in another.
    let churned = graph("1.0.0", "2.1.0", &["c"]);
    let churn = [
        ("entities", "package:b", "modified"),
        ("entities", "package:c", "added"),
        ("relationships", b_edge, "modified"),
        ("relationships", c_edge, "added"),
    ];
    assert!(dependencies(&churn, &before, &churned));
    // And the reverse: the transitive package dropped.
    let reverse = [
        ("entities", "package:b", "modified"),
        ("entities", "package:c", "removed"),
        ("relationships", b_edge, "modified"),
        ("relationships", c_edge, "removed"),
    ];
    assert!(dependencies(&reverse, &churned, &before));
    // A workspace's own version moving is a bump too.
    assert!(dependencies(
        &[("entities", "workspace:web", "modified")],
        &before,
        &graph("1.1.0", "2.0.0", &[])
    ));

    // A direct dependency added, or a workspace added or changed otherwise, is a real change.
    let mut declared = graph("1.0.0", "2.0.0", &[]);
    declared["extraction"]["relationships"].as_array_mut().unwrap().push(json!({
        "id": "dependency:[\"web\",\"dependencies\",\"d\"]", "kind": "dependencies", "from": "workspace:web", "to": "package:d",
        "label": "^1.0.0", "data": {"type": "dependencies", "version": "^1.0.0"}}));
    declared["extraction"]["entities"]
        .as_array_mut()
        .unwrap()
        .push(json!({"id": "package:d", "kind": "external-package", "label": "d", "data": {"version": "1.0.0"}}));
    let direct = [
        ("entities", "package:d", "added"),
        ("relationships", "dependency:[\"web\",\"dependencies\",\"d\"]", "added"),
    ];
    assert!(!dependencies(&direct, &before, &declared));
    assert!(!dependencies(&[("entities", "workspace:web", "removed")], &before, &before));
    let mut moved = before.clone();
    moved["extraction"]["entities"][0]["data"]["path"] = json!("apps/web");
    assert!(!dependencies(&[("entities", "workspace:web", "modified")], &before, &moved));
    // So is a package that changed in anything but its version, even a transitive one.
    let mut sourced = before.clone();
    sourced["extraction"]["entities"][2]["data"]["source"] = json!("git+https://example.invalid/b.git");
    assert!(!dependencies(&[("entities", "package:b", "modified")], &before, &sourced));
    // Only dependency graphs, with roots, add and drop transitive packages as churn.
    let mut rootless = churned.clone();
    rootless["extraction"]["entities"][0]["data"]["workspaceMember"] = json!(false);
    assert!(!dependencies(&churn, &before, &rootless));
}

#[test]
fn only_projections_that_name_their_version_attributes_are_version_only() {
    use super::versions::{attributes, version_only};
    let declared = json!({"renderer": "dependencies", "presentation": {"versionAttributes": ["version", "resolved"]}});
    assert_eq!(attributes(&declared), ["version", "resolved"]);
    // A custom projection whose items carry versions (each release's, say) shows them: without the field, even a change
    // to nothing but a version is a change, whatever its renderer.
    for definition in [
        json!({"renderer": "graph"}),
        json!({"renderer": "dependencies"}),
        json!({"renderer": "graph", "presentation": {}}),
    ] {
        assert!(attributes(&definition).is_empty(), "{definition}");
    }
    let bumped = graph("1.0.0", "2.1.0", &[]);
    let bump = compared(&[("entities", "package:b", "modified")]);
    assert!(!version_only(&[], &bump, &graph("1.0.0", "2.0.0", &[]), &bumped));
    assert!(version_only(&["version"], &bump, &graph("1.0.0", "2.0.0", &[]), &bumped));
}

#[test]
fn a_projection_that_changed_only_versions_is_quiet() {
    let cell = |status: &str, versions: bool| json!({"projection": "ci", "status": status, "versionOnly": versions});
    let cells: Vec<_> = (0..5)
        .map(|index| cell(if index < 2 { "changed" } else { "unchanged" }, index < 2))
        .collect();
    let tally = super::signal::tally("ci", &cells);
    assert_eq!((tally.changed, tally.versions, tally.judged), (0, 2, 5));
    assert_eq!(tally.signal, super::signal::Signal::Quiet);
    assert!(
        super::signal::note(&tally)
            .unwrap()
            .contains("only versions changed on these 5 changes (a dependency or action bump on 2 of them)")
    );
    let rows = [json!({"projection": "ci", "status": "ready"})];
    let ranked = super::signal::ranked(&rows, &cells.iter().collect::<Vec<_>>());
    let advice = super::signal::advice(&ranked);
    assert!(
        advice.contains("Only versions changed (dependency or action bumps): ci."),
        "{advice}"
    );
    assert!(!advice.contains("Worth a look"), "{advice}");
}

#[test]
fn bots_are_told_by_name_or_email() {
    use super::bots::is_bot;
    assert!(is_bot("renovate[bot]", "29139614+renovate[bot]@users.noreply.github.com"));
    assert!(is_bot("dependabot[bot]", "49699333+dependabot[bot]@users.noreply.github.com"));
    assert!(is_bot(
        "github-actions[bot]",
        "41898282+github-actions[bot]@users.noreply.github.com"
    ));
    assert!(is_bot("Renovate Bot", "bot@renovateapp.com"));
    assert!(is_bot("semantic-release-bot", "semantic-release-bot@martynus.net"));
    assert!(is_bot("Release", "release-please@example.com"));
    // GitHub committing a squash merge, and people, aren't.
    assert!(!is_bot("GitHub", "noreply@github.com"));
    assert!(!is_bot("Claire", "claire@example.com"));
    assert!(!is_bot("Robert", "bot.robert@example.com"));
}

#[test]
fn bot_changes_count_a_quarter_in_a_ranking() {
    use super::signal::{Signal, tally};
    // `human` and `bot` changes, the first `human_changed` and `bot_changed` of each changed.
    let cells = |human: usize, human_changed: usize, bot: usize, bot_changed: usize| -> Vec<serde_json::Value> {
        let cell =
            |changed: bool, bot: bool| json!({"projection": "deps", "status": if changed { "changed" } else { "unchanged" }, "bot": bot});
        (0..human)
            .map(|index| cell(index < human_changed, false))
            .chain((0..bot).map(|index| cell(index < bot_changed, true)))
            .collect()
    };
    // Changing on every one of 7 bot bumps and 1 of 13 other changes: 8 of 20 would be steady; it's rare on the
    // changes people made.
    let busy = tally("deps", &cells(13, 1, 7, 7));
    assert_eq!((busy.changed, busy.bots, busy.judged, busy.bots_judged), (8, 7, 20, 7));
    assert_eq!(busy.signal, Signal::Rare);
    // Changing on every change people made, and no bot bump: 13 of 20 would be steady; it's noisy.
    assert_eq!(tally("deps", &cells(13, 13, 7, 0)).signal, Signal::Noisy);
    // Changing only on bot changes is quiet, once enough other changes were judged, and says so.
    let botted = tally("deps", &cells(13, 0, 7, 7));
    assert_eq!(botted.signal, Signal::Quiet);
    assert!(
        super::signal::note(&botted)
            .unwrap()
            .contains("changed only on bot updates (7 of them), never on the 13 other changes"),
        "{:?}",
        super::signal::note(&botted)
    );
    let rows = [json!({"projection": "deps", "status": "ready"})];
    let swept = cells(13, 0, 7, 7);
    let advice = super::signal::advice(&super::signal::ranked(&rows, &swept.iter().collect::<Vec<_>>()));
    assert!(advice.contains("Changed only on bot updates: deps."), "{advice}");
    assert!(!advice.contains("Worth a look"), "{advice}");
    // A sweep of mostly bot changes still judges by them, at their weight.
    assert_eq!(tally("deps", &cells(2, 0, 18, 3)).signal, Signal::Rare);
    // Within a signal, more weighted changes rank first: changes people made outweigh bot changes.
    let rows = [
        json!({"projection": "bots", "status": "ready"}),
        json!({"projection": "people", "status": "ready"}),
    ];
    let mut swept: Vec<serde_json::Value> = cells(16, 1, 4, 3);
    swept.extend(cells(16, 2, 4, 0).into_iter().map(|mut cell| {
        cell["projection"] = json!("people");
        cell
    }));
    for cell in swept.iter_mut().take(20) {
        cell["projection"] = json!("bots");
    }
    let ranked = super::signal::ranked(&rows, &swept.iter().collect::<Vec<_>>());
    let order: Vec<_> = ranked.iter().map(|(row, _)| row["projection"].as_str().unwrap()).collect();
    assert_eq!(order, ["people", "bots"]);
}

#[test]
fn a_sweep_says_how_many_changes_bots_made() {
    assert_eq!(super::bots::note(0, 20), None);
    assert_eq!(
        super::bots::note(7, 20).unwrap(),
        "7 of 20 changes were bot updates (Renovate, Dependabot, release bots), which count a quarter as much as other changes when ranking"
    );
    assert!(super::bots::note(1, 20).unwrap().starts_with("1 of 20 changes was a bot update "));
}

#[test]
fn since_takes_a_date_or_a_duration_back_from_now() {
    assert_eq!(since("2026-11-01").unwrap(), "2026-11-01");
    assert_eq!(since("2026-11-01T12:00:00Z").unwrap(), "2026-11-01T12:00:00Z");
    assert_eq!(since("30d").unwrap(), "30.days.ago");
    assert_eq!(since("2 weeks").unwrap(), "2.weeks.ago");
    assert_eq!(since("3m").unwrap(), "3.months.ago");
    assert_eq!(since("6H").unwrap(), "6.hours.ago");
    let error = since("last tuesday").unwrap_err().to_string();
    assert!(error.contains("a date (2026-11-01) or a duration"), "{error}");
}

#[test]
fn a_window_is_swept_at_evenly_spaced_changes_newest_and_oldest_included() {
    let changes = |count: usize| -> Vec<Change> {
        (0..count)
            .map(|index| Change {
                before: format!("{}", index + 1),
                after: format!("{index}"),
                title: String::new(),
                number: None,
                kind: "merge",
                date: String::new(),
                author: None,
                bot: false,
            })
            .collect()
    };
    let picked = |count, last| {
        spread(changes(count), last)
            .into_iter()
            .map(|change| change.after)
            .collect::<Vec<_>>()
    };
    assert_eq!(picked(1000, 5), ["0", "250", "500", "749", "999"]);
    assert_eq!(picked(3, 20), ["0", "1", "2"]);
    assert_eq!(picked(10, 1), ["0"]);
    assert_eq!(picked(101, 100).len(), 100);
}

#[cfg(unix)]
#[test]
fn recording_a_sweep_keeps_the_cache_private() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let base = home.path().join("projections");
    super::record_at(&base.join("sweeps").join("repository.json"), 20, None).unwrap();
    for directory in [&base, &base.join("sweeps")] {
        let mode = std::fs::metadata(directory).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o700, "{}", directory.display());
    }
    // The helpers that unpack later accept the base the record created.
    crate::cache::private_directory(&base).unwrap();
}

#[cfg(unix)]
#[test]
fn a_record_an_older_version_left_writable_by_the_group_says_how_to_fix_it() {
    use std::os::unix::fs::PermissionsExt;
    let home = tempfile::tempdir().unwrap();
    let sweeps = home.path().join("projections").join("sweeps");
    let record = sweeps.join("repository.json");
    super::record_at(&record, 20, None).unwrap();
    // As a sweep under umask 002 left it before records were private.
    std::fs::set_permissions(&sweeps, std::fs::Permissions::from_mode(0o775)).unwrap();
    let error = format!("{:#}", super::record_at(&record, 50, None).unwrap_err());
    assert!(error.contains("Cannot record this sweep's range for `adopt`"), "{error}");
    assert!(error.contains(&format!("chmod go-w {}", sweeps.display())), "{error}");
    std::fs::set_permissions(&sweeps, std::fs::Permissions::from_mode(0o755)).unwrap();
    super::record_at(&record, 50, None).unwrap();
    assert_eq!(std::fs::read_to_string(&record).unwrap(), r#"{"last":50,"since":null}"#);
}

#[test]
fn a_history_without_pull_request_numbers_says_it_looks_rebase_merged() {
    let change = |number: Option<u64>, kind: &'static str| super::Change {
        before: "a".repeat(40),
        after: "b".repeat(40),
        title: "Fix the parser".into(),
        number,
        kind,
        date: "2026-12-01T00:00:00Z".into(),
        author: None,
        bot: false,
    };
    let rebased = vec![change(None, "commit"); 3];
    let note = super::history_note(&rebased).unwrap();
    assert!(
        note.starts_with("None of these 3 commits ends with the pull request that merged it (`(#N)`), so this branch looks rebase-merged"),
        "{note}"
    );
    // Squash merges and merge commits name theirs; one change is too few to tell.
    assert_eq!(super::history_note(&[change(Some(12), "commit"), change(None, "commit")]), None);
    assert_eq!(super::history_note(&[change(None, "merge"), change(None, "merge")]), None);
    assert_eq!(super::history_note(&[change(None, "commit")]), None);
}

#[test]
fn a_merge_is_named_by_what_it_merged_not_its_first_parents_latest_commit() {
    let repository = tempfile::tempdir().unwrap();
    let root = repository.path();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
            .args(args)
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_COUNT", "0")
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["commit", "-q", "--allow-empty", "-m", "Start"]);
    git(&["checkout", "-q", "-b", "pull/7156"]);
    git(&["commit", "-q", "--allow-empty", "-m", "Fix the layer switcher"]);
    git(&["checkout", "-q", "main"]);
    // Another change lands on main after the pull request's commit: the newest commit that isn't a merge.
    git(&["commit", "-q", "--allow-empty", "-m", "Localisation updates (#7150)"]);
    git(&[
        "merge",
        "-q",
        "--no-ff",
        "pull/7156",
        "-m",
        "Merge remote-tracking branch 'upstream/pull/7156'",
    ]);
    let runner = crate::runtime::Runner::new(root.to_path_buf(), false);
    assert_eq!(super::merge_title(&runner, root, "HEAD").as_deref(), Some("Fix the layer switcher"));
    assert_eq!(super::merge_title(&runner, root, "HEAD~1"), None);
    let changes = super::changes(&runner, root, 1, None).unwrap();
    assert_eq!(changes[0].number, Some(7156));
    assert_eq!(changes[0].title, "Fix the layer switcher");
}
