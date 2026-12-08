//! Changes as `git log` lists them, each with its title, pull request number and author.

use super::{
    Change, bots,
    titles::{number, subject_of, title},
};
use crate::runtime::Runner;
use std::path::Path;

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
            let person = |name, email| bots::Person { name, email };
            let attribution = bots::attribute(&bots::Evidence {
                merge,
                subject,
                merged: second
                    .and_then(|second| authors.get(second))
                    .map(|(name, email)| person(name.as_str(), email.as_str())),
                author: person(parts[3], parts[4]),
                committer: person(parts[5], parts[6]),
            });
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
