use std::{collections::BTreeMap, process::Command};

use super::*;

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

#[test]
fn offline_refuses_every_access_and_remote_ones_need_remote_on() {
    let what = "doing something";
    for basis in [Basis::Command("pr"), Basis::Remote, Basis::PartialClone] {
        let refused = check(
            Policy {
                remote: true,
                offline: true,
            },
            basis,
            what,
        )
        .unwrap_err();
        assert_eq!(refused.reason, OFFLINE, "{basis:?}");
        assert!(refused.to_string().contains("--offline"), "{refused}");
    }
    let refused = check(Policy::default(), Basis::Remote, what).unwrap_err();
    assert_eq!(refused.reason, NOT_REMOTE);
    assert!(refused.to_string().starts_with("Not doing something: "), "{refused}");
    // A command that is remote by name, and a partial clone's own fetch, need no switch.
    assert!(check(Policy::default(), Basis::Command("pr"), what).is_ok());
    assert!(check(Policy::default(), Basis::PartialClone, what).is_ok());
    assert!(
        check(
            Policy {
                remote: true,
                offline: false
            },
            Basis::Remote,
            what
        )
        .is_ok()
    );
}

#[test]
fn gh_and_git_commands_that_reach_a_remote_need_a_permit() {
    for gated in [
        argv(&["gh", "api", "user"]),
        argv(&["/usr/local/bin/gh", "pr", "list"]),
        argv(&["GH.EXE", "run", "download"]),
        argv(&["git", "fetch", "origin"]),
        argv(&["git", "--no-pager", "-c", "fetch.fsckObjects=true", "fetch", "origin"]),
        argv(&["git", "--git-dir", "/tmp/fetch", "clone", "x"]),
        argv(&["git", "-C", "status", "ls-remote", "origin"]),
        argv(&["/usr/bin/git", "pull"]),
        argv(&["git", "push", "origin"]),
        argv(&["git", "--config-env", "http.proxy=HTTP_PROXY", "ls-remote", "origin"]),
        argv(&["git", "--attr-source", "HEAD", "fetch"]),
        argv(&["git", "--config-env=http.proxy=HTTP_PROXY", "fetch"]),
    ] {
        assert!(refused(&gated, None).is_some(), "{gated:?}");
    }
    for local in [
        argv(&["git", "log", "fetch"]),
        argv(&["git", "-c", "fetch.negotiationAlgorithm=noop", "rev-parse", "HEAD"]),
        argv(&["git", "--git-dir", "fetch", "cat-file", "-e", "HEAD"]),
        argv(&["npm", "ci"]),
        argv(&["ghost", "api"]),
    ] {
        assert!(refused(&local, None).is_none(), "{local:?}");
    }
    // Another gh, which `PROJECTIONS_GH` names, is the GitHub CLI too.
    assert!(refused(&argv(&["/tmp/fake-github", "api"]), Some("/tmp/fake-github")).is_some());
}

/// A fresh repository with an `origin` remote, which nothing may reach.
fn repository() -> tempfile::TempDir {
    let directory = tempfile::tempdir().unwrap();
    for args in [
        &["init", "--quiet"][..],
        &["remote", "add", "origin", "https://github.invalid/o/r.git"],
    ] {
        assert!(
            Command::new("git")
                .args(args)
                .current_dir(directory.path())
                .status()
                .unwrap()
                .success()
        );
    }
    directory
}

#[test]
fn the_process_runner_refuses_gh_and_git_fetch_without_a_permit() {
    let directory = repository();
    let runner = Runner::new(directory.path().to_owned(), false);
    let environment = runner.environment(&[]).unwrap();
    for gated in [argv(&["gh", "api", "user"]), argv(&["git", "fetch", "origin"])] {
        let error = runner.run_argv(&gated, directory.path(), None, 1_000, &environment).unwrap_err();
        assert!(format!("{error:#}").contains("network gate"), "{gated:?}: {error:#}");
    }
    let error = runner.git(directory.path(), &["fetch", "origin"], None, 1024).unwrap_err();
    assert!(format!("{error:#}").contains("network gate"), "{error:#}");
    // Git that stays local still runs.
    assert!(runner.git_text(directory.path(), &["remote"]).unwrap().contains("origin"));
}

#[test]
fn offline_the_pull_request_choice_and_ci_downloads_never_start() {
    let directory = repository();
    let offline = Policy {
        remote: true,
        offline: true,
    };
    let runner = Runner::new(directory.path().to_owned(), false).with_network(offline);
    let listed = crate::history::pulls::pulls(&runner).unwrap();
    assert_eq!(listed["available"], false);
    assert!(listed["reason"].as_str().unwrap().contains("--offline"), "{listed}");
    let request = serde_json::json!({"number": 1, "headRefOid": "a".repeat(40), "baseRefName": "main"});
    let error = crate::history::pulls::pair(&runner, &request).unwrap_err();
    assert!(format!("{error:#}").contains("--offline"), "{error:#}");
    let error = crate::ci_artifacts::github::GitHub::new(&runner, &[], "looking up CI's extraction of a")
        .err()
        .unwrap();
    assert!(format!("{error:#}").contains("--offline"), "{error:#}");
}

#[test]
fn gh_is_the_one_the_environment_names() {
    let mut environment = BTreeMap::new();
    assert_eq!(gh_program(&environment), GH);
    environment.insert(GH_OVERRIDE.to_owned(), "/tmp/gh-stand-in".to_owned());
    assert_eq!(gh_program(&environment), "/tmp/gh-stand-in");
}
