//! Whether build outputs read in place are the checkout's own
//! ([`Runner::current_build_outputs`]): Git leaves ignored files alone when it
//! moves HEAD to other files, so build output written before such a move was
//! produced from other files than the ones checked out now.

use std::path::Path;

use anyhow::{Result, bail};

use super::Runner;

/// How many of HEAD's newest reflog entries are read looking for its moves
/// ([`moves`]); a move older than that isn't judged.
const REFLOG_ENTRIES: &str = "1000";

/// How many seconds before a move of HEAD a tracked file may have been written
/// and still count as written by it ([`Runner::current_build_outputs`]): Git
/// rewrites the files, then records the move, and the reflog's time is in
/// whole seconds.
const MOVE_WRITE_SECONDS: u64 = 2;

/// How a reflog message of a commit starts (`commit`, `commit (amend)`,
/// `commit (merge)`, `commit (initial)`): it records the working tree rather
/// than replacing its files.
const COMMIT: &str = "commit";

/// One move of HEAD from its reflog: when, in seconds since the epoch, and
/// the reflog's message, such as `checkout: moving from feature to main`.
#[derive(Debug, PartialEq, Eq)]
struct Move<'a> {
    seconds: u64,
    message: &'a str,
}

/// HEAD's moves that may have replaced the working tree's files, newest first,
/// from its reflog (`git reflog show --date=unix --format=%gd%x09%gs`, newest
/// first): a checkout, switch, reset, merge, rebase or pull. A commit
/// ([`COMMIT`]) records the working tree rather than replacing it, so it's
/// skipped; whether a move did replace the files is decided by when they were
/// written ([`Runner::current_build_outputs`]).
fn moves(reflog: &str) -> Vec<Move<'_>> {
    reflog
        .lines()
        .filter_map(|line| {
            let (selector, message) = line.split_once('\t')?;
            if message.starts_with(COMMIT) {
                return None;
            }
            let seconds = selector.rsplit_once("@{")?.1.strip_suffix('}')?.parse().ok()?;
            Some(Move { seconds, message })
        })
        .collect()
}

/// The newest of `files` under `root` and when it was last written, in
/// seconds since the epoch; `None` for none.
fn newest_written<'a>(root: &Path, files: &'a [String]) -> Result<Option<(&'a str, u64)>> {
    let mut newest = None;
    for file in files {
        let written = std::fs::metadata(root.join(file))?
            .modified()?
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |since| since.as_secs());
        if newest.is_none_or(|(_, seconds)| written > seconds) {
            newest = Some((file.as_str(), written));
        }
    }
    Ok(newest)
}

impl Runner {
    /// When each tracked file in the checkout `root`, and each directory on
    /// the way to one (the root included), was last modified, in seconds since
    /// the epoch; none when Git can't list them. A directory is modified when
    /// an entry in it is created or removed, so a move that only deletes files
    /// (checking out a commit without a class its successor added, say) shows
    /// in its directory.
    fn tracked_written(&self, root: &Path) -> Vec<u64> {
        let Ok(tracked) = self.git(root, &["ls-files", "-z"], None, usize::MAX) else {
            return Vec::new();
        };
        let mut paths = std::collections::BTreeSet::from([String::new()]);
        for file in tracked.split(|byte| *byte == 0).filter_map(|file| std::str::from_utf8(file).ok()) {
            let mut path = file;
            while !path.is_empty() && paths.insert(path.to_owned()) {
                path = path.rsplit_once('/').map_or("", |(directory, _)| directory);
            }
        }
        paths
            .iter()
            .filter_map(|path| std::fs::symlink_metadata(root.join(path)).ok()?.modified().ok())
            .filter_map(|modified| modified.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|modified| modified.as_secs())
            .collect()
    }

    /// Fails when the build outputs `files` in the checkout `root`, extracted
    /// in place, are older than its files: when a move of HEAD ([`moves`])
    /// since the newest of them was written replaced tracked files, by writing
    /// or removing one ([`Runner::tracked_written`]) after them and at most
    /// [`MOVE_WRITE_SECONDS`] before the move was recorded. Git leaves ignored build output alone when it checks out
    /// another commit, so output a build wrote before then was produced from
    /// other files (a pull request's head's, say, read after checking out its
    /// base, or changes a hard reset discarded), and reading it as this
    /// revision's would show those instead, with no sign of it. A move that
    /// writes or removes no file, such as a new branch where HEAD is or a soft
    /// reset, leaves them current. A checkout whose HEAD has no reflog isn't judged.
    pub(super) fn current_build_outputs(&self, root: &Path, revision: &str, files: &[String]) -> Result<()> {
        let Some((newest, written)) = newest_written(root, files)? else {
            return Ok(());
        };
        let Ok(reflog) = self.git_text(
            root,
            &["reflog", "show", "--date=unix", "--format=%gd%x09%gs", "-n", REFLOG_ENTRIES, "HEAD"],
        ) else {
            return Ok(());
        };
        let since: Vec<Move<'_>> = moves(&reflog).into_iter().take_while(|moved| moved.seconds > written).collect();
        if since.is_empty() {
            return Ok(());
        }
        let rewritten: Vec<u64> = self
            .tracked_written(root)
            .into_iter()
            .filter(|seconds| *seconds > written)
            .collect();
        let replacing = since.iter().find(|moved| {
            let window = moved.seconds.saturating_sub(MOVE_WRITE_SECONDS)..=moved.seconds;
            rewritten.iter().any(|seconds| window.contains(seconds))
        });
        if let Some(moved) = replacing {
            bail!(
                "Build outputs at {revision} may be another revision's: the newest, {newest}, was written before HEAD moved to other files ({}), so they were produced from other files than the ones checked out now. Run the step that produces them again before extracting",
                moved.message
            );
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_skip_commits_which_record_the_working_tree() {
        let reflog = "HEAD@{1700000300}\tcommit (amend): Fix\nHEAD@{1700000200}\tcommit: Change\nHEAD@{1700000100}\treset: moving to HEAD\nHEAD@{1700000000}\tclone: from origin";
        assert_eq!(
            moves(reflog),
            [
                Move {
                    seconds: 1_700_000_100,
                    message: "reset: moving to HEAD"
                },
                Move {
                    seconds: 1_700_000_000,
                    message: "clone: from origin"
                },
            ]
        );
        assert_eq!(moves("HEAD@{1700000000}\tcommit (initial): First"), []);
        assert_eq!(moves(""), []);
    }
}
