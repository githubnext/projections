//! The repository's open pull requests, for a host's Pull request… choice:
//! listed with the GitHub CLI, and compared locally from the pull request's
//! merge base with its base branch to its head commit, which is fetched from
//! `origin` (into no local ref) when it isn't here yet. Git and `gh` run as the
//! person, with the environment `projections pr` gives them
//! ([`crate::pull_request::github_environment`]).

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use crate::{network, pull_request, runtime::Runner};

/// What the Pull request… choice's accesses are part of: a command that is remote by name.
const PULL_REQUEST_CHOICE: network::Basis = network::Basis::Command("the Pull request… choice");

/// How many open pull requests are listed.
const LIMIT: usize = 50;
/// How long fetching a pull request's head may take.
pub const FETCH_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);
/// The fields `gh pr list` reports.
const FIELDS: &str = "number,title,headRefName,baseRefName,headRefOid,isDraft,author";
/// Variables a fetch from the person's `origin` needs beyond GitHub's: an SSH agent for an SSH remote.
const FETCH_VARIABLES: [&str; 2] = ["SSH_AUTH_SOCK", "GIT_SSH_COMMAND"];

/// The pull requests `gh pr list --json` reports, each checked: its number, an immutable head commit and a base.
pub fn parse(text: &str) -> Vec<Value> {
    let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|item| {
            let number = item["number"].as_u64()?;
            let head = item["headRefOid"]
                .as_str()
                .filter(|head| super::describe::sides::full_commit(head))?;
            let base = item["baseRefName"].as_str()?;
            Some(json!({
                "number": number,
                "title": item["title"].as_str().map_or_else(|| format!("#{number}"), str::to_owned),
                "headRefName": item["headRefName"].as_str().unwrap_or_default(),
                "baseRefName": base,
                "headRefOid": head,
                "isDraft": item["isDraft"] == true,
                "author": item["author"]["login"].as_str(),
            }))
        })
        .collect()
}

fn environment(runner: &Runner) -> Result<std::collections::BTreeMap<String, String>> {
    let mut environment = pull_request::github_environment(runner, &FETCH_VARIABLES)?;
    environment.insert("GH_PROMPT_DISABLED".into(), "1".into());
    environment.insert("GIT_TERMINAL_PROMPT".into(), "0".into());
    Ok(environment)
}

/// Why pull requests can't be listed here, or none when they can.
fn unavailable(runner: &Runner, root: &Path) -> Option<String> {
    match runner.git_text(root, &["remote"]) {
        Ok(remotes) if remotes.trim().is_empty() => Some("this repository has no remote".to_owned()),
        Ok(_) => None,
        Err(_) => Some("this folder is not a Git repository".to_owned()),
    }
}

/// `GET /api/pulls`: the open pull requests, the one whose head is the current branch, or why there are none.
pub fn pulls(runner: &Runner) -> Result<Value> {
    let root = runner.repository_root()?;
    if let Some(reason) = unavailable(runner, &root) {
        return Ok(json!({"available": false, "reason": reason, "pulls": [], "branch": null}));
    }
    let environment = environment(runner)?;
    let limit = LIMIT.to_string();
    let arguments = ["pr", "list", "--state", "open", "--limit", &limit, "--json", FIELDS];
    let listed = match network::allow(runner, PULL_REQUEST_CHOICE, "listing this repository's open pull requests with gh")
        .and_then(|permit| pull_request::gh(runner, &permit, &arguments, &root, &environment))
    {
        Ok(listed) => listed,
        Err(error) => {
            let reason = if gh_missing(&error) {
                "needs the GitHub CLI (gh)".to_owned()
            } else {
                format!("{error:#}").lines().next().unwrap_or_default().to_owned()
            };
            return Ok(json!({"available": false, "reason": reason, "pulls": [], "branch": null}));
        }
    };
    let pulls = parse(&listed);
    let branch = runner
        .git_text(&root, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .ok()
        .map(|branch| branch.trim().to_owned());
    let current = branch.and_then(|branch| {
        branch_pull(&pulls, &branch, || {
            let arguments = ["pr", "list", "--state", "open", "--head", &branch, "--limit", "1", "--json", FIELDS];
            let permit = network::allow(runner, PULL_REQUEST_CHOICE, format!("asking gh for {branch}'s open pull request")).ok()?;
            let found = pull_request::gh(runner, &permit, &arguments, &root, &environment).ok()?;
            parse(&found).first()?["number"].as_u64()
        })
    });
    Ok(json!({"available": true, "pulls": pulls, "branch": current}))
}

/// `GET /api/pulls?for=branch`: the open pull request whose head is the current branch, alone, for a view that shows it
/// without being asked (VS Code's Viewing view). Not the Pull request… choice, so it needs remote use on, and asks
/// nothing without it ([`crate::network`]).
pub fn branch(runner: &Runner) -> Result<Value> {
    let root = runner.repository_root()?;
    let none = |reason: String| json!({"available": false, "reason": reason, "pulls": [], "branch": null});
    if let Some(reason) = unavailable(runner, &root) {
        return Ok(none(reason));
    }
    if let Some(refusal) = network::refusal(runner, network::Basis::Remote) {
        return Ok(none(format!("asking for the current branch's pull request: {}", refusal.reason())));
    }
    let Ok(branch) = runner.git_text(&root, &["symbolic-ref", "--quiet", "--short", "HEAD"]) else {
        return Ok(none("no branch is checked out".to_owned()));
    };
    let branch = branch.trim().to_owned();
    let environment = environment(runner)?;
    let arguments = ["pr", "list", "--state", "open", "--head", &branch, "--limit", "1", "--json", FIELDS];
    let found = network::allow(
        runner,
        network::Basis::Remote,
        format!("asking gh for {branch}'s open pull request"),
    )
    .and_then(|permit| pull_request::gh(runner, &permit, &arguments, &root, &environment));
    Ok(match found {
        Ok(listed) => {
            let pulls = parse(&listed);
            let number = pulls.first().and_then(|pull| pull["number"].as_u64());
            json!({"available": true, "pulls": pulls, "branch": number})
        }
        Err(error) => none(format!("{error:#}").lines().next().unwrap_or_default().to_owned()),
    })
}

/// The open pull request whose head is `branch`: from the list, or, when the list is full (a repository with more open
/// pull requests than it holds), from `lookup`, which asks for that branch's alone.
fn branch_pull(pulls: &[Value], branch: &str, lookup: impl FnOnce() -> Option<u64>) -> Option<u64> {
    let listed = pulls
        .iter()
        .find(|pull| pull["headRefName"] == branch)
        .and_then(|pull| pull["number"].as_u64());
    match listed {
        Some(number) => Some(number),
        None if pulls.len() >= LIMIT => lookup(),
        None => None,
    }
}

/// `POST /api/pulls/pair`: the pair a pull request compares, locally: the merge base of its base branch
/// (`origin/<base>`, else `<base>`) with its head commit → that commit, fetched from `origin` when it isn't here.
pub fn pair(runner: &Runner, request: &Value) -> Result<Value> {
    let root = runner.repository_root()?;
    let number = request["number"]
        .as_u64()
        .filter(|number| *number > 0)
        .context("number is a pull request's")?;
    let head = request["headRefOid"]
        .as_str()
        .filter(|head| super::describe::sides::full_commit(head))
        .context("headRefOid is a full commit")?;
    let base = request["baseRefName"].as_str().context("baseRefName names the base branch")?;
    ensure!(
        !base.is_empty() && !base.starts_with('-') && !base.contains("..") && !base.contains(['\0', ' ', ':']),
        "baseRefName names the base branch"
    );
    let present = |runner: &Runner| runner.git_text(&root, &["cat-file", "-e", &format!("{head}^{{commit}}")]).is_ok();
    if !present(runner) {
        let environment = environment(runner)?;
        let pull = format!("refs/pull/{number}/head");
        let permit = network::allow(
            runner,
            PULL_REQUEST_CHOICE,
            format!("fetching the head of pull request #{number} from origin"),
        )?;
        network::git_fetch(
            runner,
            &permit,
            &[],
            &["--quiet", "--no-tags", "--no-write-fetch-head", "origin", &pull],
            &root,
            &environment,
            u64::try_from(FETCH_TIMEOUT.as_millis()).unwrap_or(u64::MAX),
        )
        .with_context(|| format!("Couldn't fetch the head of pull request #{number}"))?;
        ensure!(present(runner), "Couldn't fetch the head of pull request #{number}");
    }
    for reference in [format!("refs/remotes/origin/{base}"), format!("refs/heads/{base}")] {
        if let Ok(merge_base) = runner.git_text(&root, &["merge-base", "--end-of-options", &reference, head]) {
            let merge_base = merge_base.trim();
            if !merge_base.is_empty() {
                return Ok(json!({"before": merge_base, "after": head}));
            }
        }
    }
    bail!("No {base} branch here to compare pull request #{number} with")
}

/// Whether `gh` couldn't run because it isn't installed: its start failed with the system's "not found".
fn gh_missing(error: &anyhow::Error) -> bool {
    error
        .chain()
        .filter_map(|cause| cause.downcast_ref::<crate::runtime::StartFailure>())
        .any(|failure| failure.error.kind() == std::io::ErrorKind::NotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn listed_pull_requests_need_an_immutable_head_and_a_base() {
        let head = "a".repeat(40);
        let text = json!([
            {"number": 12, "title": "Fix login", "headRefName": "fix", "baseRefName": "main", "headRefOid": head, "isDraft": true, "author": {"login": "mona"}},
            {"number": 13, "headRefOid": "main", "baseRefName": "main"},
            {"number": 14, "headRefOid": head},
        ])
        .to_string();
        let pulls = parse(&text);
        assert_eq!(pulls.len(), 1);
        assert_eq!(pulls[0]["author"], "mona");
        assert_eq!(pulls[0]["isDraft"], true);
        assert!(parse("not json").is_empty());
    }

    #[test]
    fn a_sha256_repositorys_head_is_an_immutable_commit() {
        let text = json!([{"number": 1, "headRefOid": "b".repeat(64), "baseRefName": "main"}]).to_string();
        assert_eq!(parse(&text).len(), 1);
    }

    #[test]
    fn the_branchs_pull_request_is_asked_for_alone_when_the_list_is_full() {
        let pull = |number: u64, branch: &str| json!({"number": number, "headRefName": branch});
        let asked = std::cell::Cell::new(false);
        let lookup = || {
            asked.set(true);
            Some(999)
        };
        // Listed: no need to ask.
        assert_eq!(branch_pull(&[pull(7, "mine")], "mine", lookup), Some(7));
        assert!(!asked.get());
        // Not in a list with room for more: there is none.
        assert_eq!(branch_pull(&[pull(7, "other")], "mine", lookup), None);
        assert!(!asked.get());
        // Not in a full list: it may be older than those listed, so the branch's own is asked for.
        let full: Vec<Value> = (1..=LIMIT as u64).map(|number| pull(number, "other")).collect();
        assert_eq!(branch_pull(&full, "mine", lookup), Some(999));
        assert!(asked.get());
    }
}
