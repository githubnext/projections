//! Changes as `git log` lists them, each with its title, pull request number and author.

use super::{
    Change, bots,
    titles::{number, subject_of, title},
};
use crate::runtime::Runner;
use anyhow::Result;
use std::{collections::HashMap, path::Path};

/// Changes from `git log -z --format=LOG_FORMAT`: each commit compared with its first parent. A merge's title comes
/// from its message, else from its merged branch's subject.
pub(super) const LOG_FORMAT: &str = "--format=%H%x09%P%x09%cI%x09%an%x09%ae%x09%cn%x09%ce%x09%s%x09%b";

pub(super) fn parse_log(runner: &Runner, root: &Path, text: &str) -> Vec<Change> {
    let records: Vec<Vec<&str>> = text
        .split('\0')
        .map(|record| record.trim_start_matches('\n').splitn(9, '\t').collect())
        .filter(|parts: &Vec<&str>| parts.len() >= 8)
        .collect();
    // A merge's pull request author is its merged branch's head author: every merge's, in one call.
    let merged: Vec<&str> = records.iter().filter_map(|parts| parts[1].split(' ').nth(1)).collect();
    let authors = bots::authors(runner, root, &merged);
    records
        .into_iter()
        .filter_map(|parts| {
            let (commit, parents, date, subject) = (parts[0], parts[1], parts[2], parts[7]);
            let body = parts.get(8).copied().unwrap_or_default();
            let mut parents = parents.split(' ').filter(|parent| !parent.is_empty());
            let parent = parents.next()?;
            let second = parents.next();
            let merge = second.is_some();
            let attribution = attribute(second, subject, (parts[3], parts[4]), (parts[5], parts[6]), &authors);
            Some(Change {
                before: parent.to_owned(),
                after: commit.to_owned(),
                title: title(subject, body, merge, || second.and_then(|second| subject_of(runner, root, second))),
                number: number(subject, merge),
                kind: if merge { "merge" } else { "commit" },
                date: date.to_owned(),
                author: Some(attribution.author),
                bot: attribution.bot,
            })
        })
        .collect()
}

/// Who made a commit and whether a bot did ([`bots::attribute`]), from its second parent when it is a merge, its
/// subject, its author's and committer's names and emails, and the authors of merged heads ([`bots::authors`]).
fn attribute(
    second: Option<&str>,
    subject: &str,
    author: (&str, &str),
    committer: (&str, &str),
    authors: &HashMap<String, (String, String)>,
) -> bots::Attribution {
    bots::attribute(&bots::Evidence {
        merge: second.is_some(),
        subject,
        merged: second
            .and_then(|second| authors.get(second))
            .map(|(name, email)| person((name, email))),
        author: person(author),
        committer: person(committer),
    })
}

fn person<'a>((name, email): (&'a str, &'a str)) -> bots::Person<'a> {
    bots::Person { name, email }
}

/// What [`bots`] reads of each commit: what [`attribute`] needs, without the message body [`LOG_FORMAT`] reads.
const ATTRIBUTION_FORMAT: &str = "--format=%H%x09%P%x09%an%x09%ae%x09%cn%x09%ce%x09%s";

/// Whether a bot made each of `commits`, in their order, as [`parse_log`] tells; not where Git can't say. The commits
/// go on standard input, so a sweep's whole pool fits.
pub(super) fn bots(runner: &Runner, root: &Path, commits: &[String]) -> Result<Vec<bool>> {
    if commits.is_empty() {
        return Ok(Vec::new());
    }
    let input: String = commits.iter().map(|commit| format!("{commit}\n")).collect();
    let listed = runner.git(
        root,
        &["log", "-z", "--stdin", "--no-walk=unsorted", ATTRIBUTION_FORMAT],
        Some(input.as_bytes()),
        64 * 1024 * 1024,
    )?;
    let text = String::from_utf8_lossy(&listed);
    let records: Vec<Vec<&str>> = text
        .split('\0')
        .map(|record| record.trim_start_matches('\n').splitn(7, '\t').collect())
        .filter(|parts: &Vec<&str>| parts.len() == 7)
        .collect();
    let second = |parts: &[&str]| -> Option<String> { parts[1].split(' ').filter(|parent| !parent.is_empty()).nth(1).map(str::to_owned) };
    let merged: Vec<String> = records.iter().filter_map(|parts| second(parts)).collect();
    let merged: Vec<&str> = merged.iter().map(String::as_str).collect();
    let authors = bots::authors(runner, root, &merged);
    let by_commit: HashMap<&str, bool> = records
        .iter()
        .map(|parts| {
            let attribution = attribute(
                second(parts).as_deref(),
                parts[6].trim_end(),
                (parts[2], parts[3]),
                (parts[4], parts[5]),
                &authors,
            );
            (parts[0], attribution.bot)
        })
        .collect();
    Ok(commits
        .iter()
        .map(|commit| by_commit.get(commit.as_str()).copied().unwrap_or(false))
        .collect())
}
