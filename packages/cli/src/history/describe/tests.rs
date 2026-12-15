use std::path::Path;

use serde_json::Value;

use super::{Opening, Request, Verbosity, describe};
use crate::runtime::Runner;

/// Runs Git in `directory`, as the runner does.
fn git(directory: &Path, args: &[&str]) -> String {
    let runner = Runner::new(directory.into(), false);
    String::from_utf8(runner.git(directory, args, None, 16 * 1024 * 1024).unwrap())
        .unwrap()
        .trim()
        .to_owned()
}

fn commit(directory: &Path, message: &str) {
    git(directory, &["add", "--all"]);
    git(
        directory,
        &[
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.com",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--allow-empty",
            "--message",
            message,
        ],
    );
}

/// A repository on `main` without commits.
fn repository() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    git(directory.path(), &["init", "--quiet", "--template=", "--initial-branch=main"]);
    directory
}

fn write(directory: &Path, path: &str, text: &str) {
    let path = directory.join(path);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

fn described(directory: &Path, request: &Request) -> Value {
    describe(&Runner::new(directory.into(), false), request).unwrap()
}

#[test]
fn a_repository_without_commits_opens_on_your_files_alone() {
    let directory = repository();
    write(directory.path(), "a.txt", "a\n");
    for opening in [Opening::Review, Opening::LocalEdits] {
        let view = described(
            directory.path(),
            &Request {
                opening,
                ..Request::default()
            },
        );
        assert_eq!(view["choice"]["id"], "now", "{opening:?}");
        assert_eq!(view["text"], "Current state · your files as they are now");
        assert_eq!(view["single"], true);
        assert_eq!(view["after"]["detail"], "1 untracked");
    }
    // Uncommitted changes can't be replayed without a commit, so it is never the suggestion; asked for, it says why.
    let asked = described(
        directory.path(),
        &Request {
            choice: Some("uncommitted".into()),
            ..Request::default()
        },
    );
    assert_eq!(asked["requested"]["reason"], "no commits yet");
    assert_eq!(asked["choice"]["id"], "now");
}

#[test]
fn branch_changes_name_the_merge_base_once_the_default_branch_moves_on() {
    let directory = repository();
    let root = directory.path();
    write(root, "shared.txt", "shared\n");
    commit(root, "Start");
    git(root, &["checkout", "--quiet", "-b", "feature"]);
    write(root, "feature.txt", "feature\n");
    commit(root, "Add feature");
    git(root, &["checkout", "--quiet", "main"]);
    write(root, "main.txt", "main\n");
    commit(root, "Advance main");
    git(root, &["checkout", "--quiet", "feature"]);
    let view = described(
        root,
        &Request {
            choices: true,
            ..Request::default()
        },
    );
    let base = view["base"]["mergeBase"].as_str().unwrap();
    assert_ne!(view["base"]["commit"], base, "main moved past the merge base");
    assert_eq!(view["pair"]["before"], base);
    // Not `main → …`, which would read as today's main.
    let detail = format!("merge base with main ({}) → your files · 1 commit", &base[..8]);
    assert_eq!(view["choice"]["detail"], detail);
    assert_eq!(view["text"], format!("Branch changes · {detail}"));
    assert_eq!(view["before"]["name"], "merge base with main");
    let listed = view["choices"]
        .as_array()
        .unwrap()
        .iter()
        .find(|choice| choice["id"] == "branch")
        .unwrap();
    assert_eq!(listed["detail"], detail);
    // What `current_view` tells an agent names it the same way.
    assert!(super::showing_lines(&view, None)[0].contains(&format!("(merge base with main ({}) → your files", &base[..8])));
}

#[test]
fn a_held_release_keeps_its_own_tag_after_a_newer_release() {
    let directory = repository();
    let root = directory.path();
    write(root, "a.txt", "1\n");
    commit(root, "One");
    git(root, &["tag", "v1"]);
    write(root, "a.txt", "2\n");
    commit(root, "Two");
    git(root, &["tag", "v2"]);
    let shown = described(
        root,
        &Request {
            choice: Some("release".to_owned()),
            ..Request::default()
        },
    );
    assert_eq!(shown["choice"]["name"], "Since v1");
    write(root, "a.txt", "3\n");
    commit(root, "Three");
    git(root, &["tag", "v3"]);
    let held = Request {
        choice: Some("release".to_owned()),
        before: shown["pair"]["before"].as_str().map(str::to_owned),
        after: shown["pair"]["after"].as_str().map(str::to_owned),
        hold: true,
        ..Request::default()
    };
    let view = described(root, &held);
    assert_eq!(view["pair"], shown["pair"]);
    assert_eq!(view["choice"]["name"], "Since v1");
}

#[test]
fn release_choices_prefer_bare_tags_and_fall_back_to_module_tags() {
    for (tags, expected) in [
        (
            vec![vec!["v0.5.0", "packages/sdk/v0.5.0"], vec!["v0.6.0", "packages/sdk/v0.6.0"]],
            ("v0.5.0", "v0.6.0"),
        ),
        (
            vec![vec!["packages/sdk/v0.5.0"], vec!["packages/sdk/v0.6.0"]],
            ("packages/sdk/v0.5.0", "packages/sdk/v0.6.0"),
        ),
        (vec![vec!["v2/v2.0.0"], vec!["v2/v2.1.0"]], ("v2/v2.0.0", "v2/v2.1.0")),
        (
            vec![
                vec!["v1.0.0-rc.1", "packages/sdk/v1.0.0-rc.1"],
                vec!["v1.0.0-rc.2", "packages/sdk/v1.0.0-rc.2"],
            ],
            ("v1.0.0-rc.1", "v1.0.0-rc.2"),
        ),
    ] {
        let directory = repository();
        let root = directory.path();
        for (index, commit_tags) in tags.iter().enumerate() {
            write(root, "a.txt", &format!("{index}\n"));
            commit(root, "Release");
            for tag in commit_tags {
                if tag.contains('/') {
                    git(
                        root,
                        &[
                            "-c",
                            "user.name=Test",
                            "-c",
                            "user.email=test@example.com",
                            "-c",
                            "tag.gpgsign=false",
                            "tag",
                            "-a",
                            tag,
                            "-m",
                            "Module release",
                        ],
                    );
                } else {
                    git(root, &["tag", tag]);
                }
            }
        }
        let runner = Runner::new(root.into(), false);
        let pairs = crate::history::pairs(&runner, None).unwrap();
        let suggestion = pairs["suggestions"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["source"] == "tag")
            .unwrap();
        assert_eq!(suggestion["before"], expected.0);
        assert_eq!(suggestion["after"], expected.1);
        let view = described(
            root,
            &Request {
                choice: Some("release".to_owned()),
                ..Request::default()
            },
        );
        assert_eq!(view["pair"]["before"], expected.0);
        assert_eq!(view["pair"]["after"], expected.1);
        assert_eq!(view["before"]["name"], expected.0);
        assert_eq!(view["after"]["name"], expected.1);
    }
}

#[test]
fn module_only_tags_do_not_replace_product_releases() {
    let directory = repository();
    let root = directory.path();
    write(root, "a.txt", "1\n");
    commit(root, "First product release");
    git(root, &["tag", "v1.0.0"]);
    write(root, "a.txt", "2\n");
    commit(root, "Module release");
    git(root, &["tag", "v2/v1.1.0"]);
    write(root, "a.txt", "3\n");
    commit(root, "Another module release");
    git(root, &["tag", "v2/v1.2.0"]);
    let view = described(
        root,
        &Request {
            choice: Some("release".to_owned()),
            ..Request::default()
        },
    );
    assert_eq!(view["pair"]["before"], "v1.0.0");
    assert_eq!(view["pair"]["after"], "HEAD");
}

#[test]
fn a_held_branch_pair_is_named_and_counted_from_its_own_before_after_checking_out_main() {
    let directory = repository();
    let root = directory.path();
    write(root, "a.txt", "a\n");
    commit(root, "Start");
    git(root, &["checkout", "--quiet", "-b", "feature"]);
    write(root, "feature.txt", "feature\n");
    commit(root, "Add feature");
    let shown = described(root, &Request::default());
    assert_eq!(shown["choice"]["id"], "branch");
    git(root, &["checkout", "--quiet", "main"]);
    write(root, "main.txt", "main\n");
    commit(root, "Advance main");
    let held = Request {
        choice: Some("branch".to_owned()),
        before: shown["pair"]["before"].as_str().map(str::to_owned),
        after: Some("working-tree".to_owned()),
        hold: true,
        ..Request::default()
    };
    let view = described(root, &held);
    assert_eq!(view["pair"]["before"], shown["pair"]["before"]);
    assert_eq!(view["commits"], 1);
    // Not `main → your files · no changes`: Before is an older commit of main's, one commit behind it.
    let before = view["before"]["name"].as_str().unwrap();
    assert_ne!(before, "main");
    assert_eq!(view["choice"]["detail"], format!("{before} → your files · 1 commit"));
    assert_eq!(view["choice"]["fact"], "1 commit");
    assert_eq!(view["choice"]["size"], "1 commit");
}

#[test]
fn a_held_branch_pair_with_a_committed_after_uses_that_revision() {
    let directory = repository();
    let root = directory.path();
    commit(root, "Start");
    let before = git(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "--quiet", "-b", "feature"]);
    write(root, "feature.txt", "one\n");
    commit(root, "First feature commit");
    let after = git(root, &["rev-parse", "HEAD"]);
    write(root, "feature.txt", "two\n");
    commit(root, "Second feature commit");
    write(root, "draft.txt", "not part of either commit\n");

    let view = described(
        root,
        &Request {
            choice: Some("branch".into()),
            before: Some(before),
            after: Some(after.clone()),
            hold: true,
            ..Request::default()
        },
    );
    assert_eq!(view["pair"]["after"], after);
    assert_eq!(view["commits"], 1);
    assert_eq!(view["choice"]["fact"], "1 commit");
    assert_eq!(view["choice"]["size"], "1 commit");
    let after_name = view["after"]["name"].as_str().unwrap();
    assert_eq!(view["choice"]["detail"], format!("main → {after_name} · 1 commit"));
}

#[test]
fn branch_changes_name_both_sides_and_count_the_commits() {
    let directory = repository();
    let root = directory.path();
    write(root, "a.txt", "a\n");
    commit(root, "Start");
    git(root, &["checkout", "--quiet", "-b", "feature"]);
    write(root, "a.txt", "b\n");
    commit(root, "Change a");
    write(root, "b.txt", "new\n");
    for opening in [Opening::Review, Opening::LocalEdits] {
        let view = described(
            root,
            &Request {
                opening,
                ..Request::default()
            },
        );
        assert_eq!(view["choice"]["id"], "branch", "{opening:?}");
        assert_eq!(view["text"], "Branch changes · main → your files · 1 commit + 1 uncommitted");
        assert_eq!(view["base"]["ref"], "main");
        assert_eq!(view["base"]["mergeBase"], view["base"]["commit"]);
        assert_eq!(view["pair"]["before"], view["base"]["mergeBase"]);
        assert_eq!(view["before"]["kind"], "branch");
        assert_eq!(view["before"]["name"], "main");
        assert_eq!(view["before"]["detail"].as_str().unwrap().split(" · ").next(), Some("\"Start\""));
        assert_eq!(view["after"]["name"], "Working tree");
        assert_eq!(view["commits"], 1);
        assert_eq!(view["backwards"], false);
    }
    // Detached at the branch's commit, where Branch changes doesn't apply: HEAD's merge base with main is still known.
    git(root, &["checkout", "--quiet", "--detach"]);
    let detached = described(root, &Request::default());
    assert!(detached["base"]["mergeBase"].is_null());
    assert_eq!(detached["base"]["headMergeBase"], git(root, &["merge-base", "main", "HEAD"]));
    git(root, &["checkout", "--quiet", "feature"]);
    let compact = described(
        root,
        &Request {
            verbosity: Verbosity::Compact,
            ..Request::default()
        },
    );
    assert_eq!(compact["text"], "Branch changes");
    // A pair the repository names is that choice; the other way round it runs backwards.
    let identified = described(
        root,
        &Request {
            before: Some("HEAD".into()),
            after: Some("working-tree".into()),
            ..Request::default()
        },
    );
    assert_eq!(identified["choice"]["id"], "uncommitted");
    let backwards = described(
        root,
        &Request {
            before: Some("HEAD".into()),
            after: Some("main".into()),
            ..Request::default()
        },
    );
    assert_eq!(
        (backwards["choice"]["id"].as_str(), backwards["backwards"].as_bool()),
        (Some("custom"), Some(true))
    );
}

#[test]
fn a_detached_feature_commit_is_compared_from_the_common_ancestor_after_main_moves() {
    let directory = repository();
    let root = directory.path();
    write(root, "base.txt", "base\n");
    commit(root, "Start");
    let start = git(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "--quiet", "--detach"]);
    write(root, "feature.txt", "feature\n");
    commit(root, "Add feature");
    let feature = git(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "--quiet", "main"]);
    write(root, "main.txt", "main\n");
    commit(root, "Advance main");
    let tip = git(root, &["rev-parse", "HEAD"]);
    git(root, &["checkout", "--quiet", "--detach", &feature]);
    for (opening, opens_on) in [(Opening::Review, "last-commit"), (Opening::LocalEdits, "now")] {
        let view = described(
            root,
            &Request {
                opening,
                choices: true,
                ..Request::default()
            },
        );
        // The common ancestor, never main's tip, which would show main's own file as removed.
        assert_eq!(view["base"]["headMergeBase"], start.as_str());
        assert_eq!(view["base"]["commit"], tip.as_str());
        assert!(view["base"]["mergeBase"].is_null(), "Branch changes is for a branch");
        assert_eq!(view["choice"]["id"], opens_on, "{opening:?} opens as it did");
        let branch = view["choices"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == "branch")
            .unwrap();
        assert_eq!(branch["reason"], "HEAD is detached");
    }
}

#[test]
fn hosts_choose_what_a_clean_default_branch_opens_on() {
    let directory = repository();
    let root = directory.path();
    write(root, "a.txt", "a\n");
    commit(root, "Start");
    write(root, "a.txt", "b\n");
    commit(root, "Change a");
    let review = described(
        root,
        &Request {
            choices: true,
            ..Request::default()
        },
    );
    assert_eq!(review["choice"]["id"], "last-commit");
    assert_eq!(
        (review["pair"]["before"].as_str(), review["pair"]["after"].as_str()),
        (Some("HEAD~1"), Some("HEAD"))
    );
    let local = described(
        root,
        &Request {
            opening: Opening::LocalEdits,
            ..Request::default()
        },
    );
    assert_eq!(local["choice"]["id"], "now");
    let listed: Vec<(&str, bool)> = review["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|choice| (choice["id"].as_str().unwrap(), choice["available"].as_bool().unwrap()))
        .collect();
    assert_eq!(
        listed,
        [
            ("now", true),
            ("uncommitted", true),
            ("branch", false),
            ("last-commit", true),
            ("release", false)
        ]
    );
    assert_eq!(review["choices"][2]["reason"], "you're on main");
}

#[test]
fn the_default_branch_prefers_the_local_branch_origin_head_names() {
    let directory = repository();
    let root = directory.path();
    commit(root, "Start");
    let start = git(root, &["rev-parse", "HEAD"]);
    git(root, &["branch", "-m", "trunk"]);
    git(root, &["update-ref", "refs/remotes/origin/trunk", &start]);
    let runner = Runner::new(root.into(), false);
    // No origin/HEAD, no main or master: nothing to compare with.
    assert_eq!(crate::history::default_branch(&runner, root), None);
    git(root, &["update-ref", "refs/remotes/origin/main", &start]);
    assert_eq!(crate::history::default_branch(&runner, root).as_deref(), Some("origin/main"));
    git(root, &["symbolic-ref", "refs/remotes/origin/HEAD", "refs/remotes/origin/trunk"]);
    assert_eq!(crate::history::default_branch(&runner, root).as_deref(), Some("trunk"));
    git(root, &["branch", "-m", "other"]);
    assert_eq!(crate::history::default_branch(&runner, root).as_deref(), Some("origin/trunk"));
}

#[test]
fn the_definition_applied_is_a_tagged_source_with_its_edits() {
    let directory = repository();
    let root = directory.path();
    let definition = r#"{"id": "map", "extractor": "workspace-dependencies", "renderer": "dependencies"}"#;
    write(root, ".projections/map/projection.json", definition);
    commit(root, "Add map");
    let request = |revision: Option<&str>| Request {
        projection: Some("map".into()),
        definition_revision: revision.map(str::to_owned),
        ..Request::default()
    };
    let clean = described(root, &request(None));
    assert_eq!(clean["definition"]["source"], "working-tree");
    assert!(clean["definition"]["edits"].is_null());
    write(
        root,
        ".projections/map/projection.json",
        &definition.replace("map\"", "map\", \"title\": \"Map\""),
    );
    let committed = described(root, &request(Some("HEAD")));
    assert_eq!(committed["definition"]["source"], "revision");
    assert_eq!(committed["definition"]["edits"], "edited");
    assert_eq!(committed["definition"]["applied"], false);
    assert_eq!(
        committed["definition"]["text"],
        "HEAD's: the definition's uncommitted edits are not applied"
    );
    let edited = described(root, &request(None));
    assert_eq!(edited["definition"]["applied"], true);
    assert!(edited["definition"]["editsKey"].is_string());
    let scenario = described(
        root,
        &Request {
            scenario: Some("empty".into()),
            ..request(Some("HEAD"))
        },
    );
    assert_eq!(scenario["definition"]["source"], "scenario");
}

#[test]
fn modes_are_listed_in_the_order_hosts_offer_them() {
    let directory = repository();
    commit(directory.path(), "Start");
    let view = described(directory.path(), &Request::default());
    let modes: Vec<&str> = view["modes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|mode| mode["id"].as_str().unwrap())
        .collect();
    assert_eq!(modes, ["diff", "side-by-side", "animated", "swipe"]);
}

#[test]
fn a_pairs_direction_comes_from_history_even_when_commit_dates_are_out_of_order() {
    let directory = repository();
    let root = directory.path();
    let dated = |message: &str, date: &str| {
        write(root, "file.txt", message);
        git(root, &["add", "--all"]);
        let runner = Runner::new(root.into(), false);
        runner
            .git_with(
                root,
                &[
                    "-c",
                    "user.name=T",
                    "-c",
                    "user.email=t@e",
                    "-c",
                    "commit.gpgsign=false",
                    "commit",
                    "--quiet",
                    "-m",
                    message,
                ],
                None,
                1024,
                &[("GIT_AUTHOR_DATE", date), ("GIT_COMMITTER_DATE", date)],
            )
            .unwrap();
        git(root, &["rev-parse", "HEAD"])
    };
    // The later commit is dated before the earlier one, as a rebase or an imported history can leave them.
    let first = dated("First", "2026-11-05T12:00:00Z");
    let second = dated("Second", "2026-11-01T12:00:00Z");
    let runner = Runner::new(root.into(), false);
    let backwards = |before: &str, after: &str| crate::history::direction(&runner, root, before, after);
    assert!(!backwards(&first, &second), "history says forward, though the dates say otherwise");
    assert!(backwards(&second, &first));
    assert!(!backwards(&first, &first));
    assert!(backwards("working-tree", &first), "the working tree is the newest");
    assert!(!backwards(&first, "working-tree"));
    // Diverged commits: by date.
    git(root, &["checkout", "--quiet", "-b", "side", &first]);
    let side = dated("Side", "2026-11-10T12:00:00Z");
    assert!(backwards(&side, &second), "{side} is newer than {second}");
    assert!(!backwards(&second, &side));
}
