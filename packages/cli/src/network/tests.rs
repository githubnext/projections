use std::{collections::BTreeMap, process::Command};

use super::*;

fn argv(parts: &[&str]) -> Vec<String> {
    parts.iter().map(|part| (*part).to_owned()).collect()
}

#[test]
fn offline_refuses_every_access_and_remote_ones_need_remote_on() {
    for basis in [Basis::Command("pr"), Basis::Remote, Basis::PartialClone] {
        assert_eq!(
            check(
                Policy {
                    remote: true,
                    offline: true
                },
                basis
            ),
            Some(Refusal::Offline),
            "{basis:?}"
        );
    }
    assert_eq!(check(Policy::default(), Basis::Remote), Some(Refusal::NotRemote));
    // A command that is remote by name, and a partial clone's own fetch, need no switch.
    assert_eq!(check(Policy::default(), Basis::Command("pr")), None);
    assert_eq!(check(Policy::default(), Basis::PartialClone), None);
    assert_eq!(
        check(
            Policy {
                remote: true,
                offline: false
            },
            Basis::Remote
        ),
        None
    );
    let refused = Refused {
        what: "doing something".into(),
        refusal: Refusal::Offline,
    };
    assert_eq!(
        refused.to_string(),
        "Not doing something: it needs the network, which --offline turns off"
    );
    assert!(Refusal::NotRemote.reason().contains("--remote"));
}

#[test]
fn the_offline_variable_is_on_unless_it_says_otherwise() {
    for on in ["1", "true", "yes", "on", "anything"] {
        assert!(truthy(on), "{on}");
    }
    for off in ["", "0", "false", "No", " off "] {
        assert!(!truthy(off), "{off:?}");
    }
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

#[test]
fn the_current_branchs_pull_request_needs_remote_use() {
    let directory = repository();
    let runner = Runner::new(directory.path().to_owned(), false);
    let found = crate::history::pulls::branch(&runner).unwrap();
    assert_eq!(found["available"], false);
    assert!(found["reason"].as_str().unwrap().contains("--remote"), "{found}");
    let offline = runner.with_network(Policy {
        remote: true,
        offline: true,
    });
    let found = crate::history::pulls::branch(&offline).unwrap();
    assert!(found["reason"].as_str().unwrap().contains("--offline"), "{found}");
}

#[test]
fn remote_use_is_chosen_or_follows_gh_for_a_host() {
    // gh isn't signed in to the origin's host (github.invalid), so auto is off.
    let directory = repository();
    let runner = Runner::new(directory.path().to_owned(), false);
    assert!(!gh_signed_in(&runner));
    assert!(!runner.configured_network(Remote::Auto, true).remote);
    assert!(runner.configured_network(Remote::On, false).remote);
    assert!(!runner.configured_network(Remote::Off, true).remote);
}
