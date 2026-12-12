//! The repository's open pull requests, for a host's Pull request… choice:
//! listed with the GitHub CLI, and compared locally from the pull request's
//! merge base with its base branch to its head commit, which is fetched from
//! `origin` (into no local ref) when it isn't here yet. Git and `gh` run as the
//! person, with the environment `projections pr` gives them
//! ([`crate::pull_request::github_environment`]).

use std::path::Path;

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};

use crate::{pull_request, runtime::Runner};

/// How many open pull requests are listed.
const LIMIT: &str = "50";
/// How long fetching a pull request's head may take, in milliseconds.
const FETCH_TIMEOUT_MS: u64 = 120_000;
/// The fields `gh pr list` reports.
const FIELDS: &str = "number,title,headRefName,baseRefName,headRefOid,isDraft,author";
/// Variables a fetch from the person's `origin` needs beyond GitHub's: an SSH agent for an SSH remote.
const FETCH_VARIABLES: [&str; 2] = ["SSH_AUTH_SOCK", "GIT_SSH_COMMAND"];

fn full_commit(value: &str) -> bool {
    value.len() == 40 && value.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
}

/// The pull requests `gh pr list --json` reports, each checked: its number, an immutable head commit and a base.
pub fn parse(text: &str) -> Vec<Value> {
    let Ok(Value::Array(entries)) = serde_json::from_str::<Value>(text) else {
        return Vec::new();
    };
    entries
        .iter()
        .filter_map(|item| {
            let number = item["number"].as_u64()?;
            let head = item["headRefOid"].as_str().filter(|head| full_commit(head))?;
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
    let argv = ["gh", "pr", "list", "--state", "open", "--limit", LIMIT, "--json", FIELDS];
    let listed = match pull_request::invoke(runner, &argv, &root, &environment, None) {
        Ok(listed) => listed,
        Err(error) => {
            let message = format!("{error:#}");
            let reason = if message.contains("No such file") || message.contains("not found") {
                "needs the GitHub CLI (gh)".to_owned()
            } else {
                message.lines().next().unwrap_or_default().to_owned()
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
        pulls
            .iter()
            .find(|pull| pull["headRefName"] == branch.as_str())
            .map(|pull| pull["number"].clone())
    });
    Ok(json!({"available": true, "pulls": pulls, "branch": current}))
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
        .filter(|head| full_commit(head))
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
        let argv: Vec<String> = ["git", "fetch", "--quiet", "--no-tags", "--no-write-fetch-head", "origin", &pull]
            .iter()
            .map(|part| (*part).to_owned())
            .collect();
        runner
            .run_argv(&argv, &root, None, FETCH_TIMEOUT_MS, &environment)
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
}
