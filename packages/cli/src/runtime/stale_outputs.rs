//! Whether build outputs read in place are the checkout's own
//! ([`Runner::current_build_outputs`]): Git leaves ignored files alone when it
//! moves HEAD to other files, so build output written before such a move was
//! produced from other files than the ones checked out now.

use std::path::Path;
use std::time::{Duration, UNIX_EPOCH};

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

/// One move of HEAD from its reflog: when, in seconds since the epoch, the
/// commit it moved from (`None` for the oldest entry read, such as a clone's)
/// and the reflog's message, such as `checkout: moving from feature to main`.
#[derive(Debug, PartialEq, Eq)]
struct Move<'a> {
    seconds: u64,
    from: Option<&'a str>,
    message: &'a str,
}

/// HEAD's moves that may have replaced the working tree's files, newest first,
/// from its reflog (`git reflog show --date=unix --format=%gd%x09%H%x09%gs`:
/// `--date=unix` makes `%gd` `HEAD@{<seconds since the epoch>}` rather than an
/// index, and each entry's commit is the one the entry above it moved from): a
/// checkout, switch, reset, merge, rebase or pull. A commit
/// ([`COMMIT`]) records the working tree rather than replacing it, so it's
/// skipped; whether a move did replace the files is decided by what changed
/// as it ran ([`Runner::current_build_outputs`]).
fn moves(reflog: &str) -> Vec<Move<'_>> {
    let entries: Vec<(&str, &str, &str)> = reflog
        .lines()
        .filter_map(|line| {
            let mut fields = line.splitn(3, '\t');
            Some((fields.next()?, fields.next()?, fields.next()?))
        })
        .collect();
    entries
        .iter()
        .enumerate()
        .filter(|(_, (_, _, message))| !message.starts_with(COMMIT))
        .filter_map(|(index, (selector, _, message))| {
            let seconds = selector.rsplit_once("@{")?.1.strip_suffix('}')?.parse().ok()?;
            let from = entries.get(index + 1).map(|(_, commit, _)| *commit);
            Some(Move { seconds, from, message })
        })
        .collect()
}

/// When `path` was last modified, since the epoch, to the file system's
/// precision; `None` when it can't be read.
fn modified(path: &Path) -> Option<Duration> {
    std::fs::symlink_metadata(path)
        .ok()?
        .modified()
        .ok()?
        .duration_since(UNIX_EPOCH)
        .ok()
}

/// The newest of `files` under `root` and when it was last written, since the
/// epoch; `None` for none.
fn newest_written<'a>(root: &Path, files: &'a [String]) -> Result<Option<(&'a str, Duration)>> {
    let mut newest = None;
    for file in files {
        // A time before the epoch is no time at all: such a file is older than any move.
        let written = std::fs::metadata(root.join(file))?
            .modified()?
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO);
        if newest.is_none_or(|(_, newest)| written > newest) {
            newest = Some((file.as_str(), written));
        }
    }
    Ok(newest)
}

/// Whether `moved` may have changed a file at `changed`, since the epoch: the
/// reflog records a move in whole seconds, so one recorded at second `S`
/// happened during `[S, S + 1)`, and Git changes the files before it records
/// it, at most [`MOVE_WRITE_SECONDS`] earlier.
fn written_by(moved: &Move<'_>, changed: Duration) -> bool {
    let recorded = Duration::from_secs(moved.seconds);
    let earliest = recorded.saturating_sub(Duration::from_secs(MOVE_WRITE_SECONDS));
    (earliest..recorded + Duration::from_secs(1)).contains(&changed)
}

impl Runner {
    /// When each tracked file in the checkout `root` was last modified, since
    /// the epoch; none when Git can't list them. Directories don't count here:
    /// an ignored file created beside them changes their time too.
    fn tracked_written(&self, root: &Path) -> Vec<Duration> {
        let Ok(tracked) = self.git(root, &["ls-files", "-z"], None, usize::MAX) else {
            return Vec::new();
        };
        tracked
            .split(|byte| *byte == 0)
            .filter_map(|file| std::str::from_utf8(file).ok().filter(|file| !file.is_empty()))
            .filter_map(|file| modified(&root.join(file)))
            .collect()
    }

    /// When the files `moved` removed were removed, since the epoch: for each
    /// file the commit it moved from tracks and the working tree now lacks,
    /// the time of the nearest directory above it that still exists, which
    /// removing the file (or the directories Git removed with it) changed. A
    /// directory's time alone says nothing, since an ignored file created in it
    /// changes it too, so only one a tracked file is missing from counts. None
    /// for a move from no known commit, or one Git can't compare.
    fn removed_by(&self, root: &Path, moved: &Move<'_>) -> Vec<Duration> {
        let Some(from) = moved.from else {
            return Vec::new();
        };
        let Ok(removed) = self.git(
            root,
            &["diff", "--name-only", "-z", "--diff-filter=D", from, "--"],
            None,
            usize::MAX,
        ) else {
            return Vec::new();
        };
        removed
            .split(|byte| *byte == 0)
            .filter_map(|file| std::str::from_utf8(file).ok().filter(|file| !file.is_empty()))
            .filter_map(|file| {
                let mut directory = Path::new(file).parent()?;
                while !directory.as_os_str().is_empty() && !root.join(directory).is_dir() {
                    directory = directory.parent()?;
                }
                modified(&root.join(directory))
            })
            .collect()
    }

    /// Fails when the build outputs `files` in the checkout `root`, extracted
    /// in place, are older than its files: when a move of HEAD ([`moves`])
    /// since the newest of them was written replaced tracked files, by writing
    /// one ([`Runner::tracked_written`]) or removing one
    /// ([`Runner::removed_by`]) after them, as the move ran ([`written_by`]). Git leaves ignored build output alone when it checks out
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
            &[
                "reflog",
                "show",
                "--date=unix",
                "--format=%gd%x09%H%x09%gs",
                "-n",
                REFLOG_ENTRIES,
                "HEAD",
            ],
        ) else {
            return Ok(());
        };
        // A move recorded in the second the outputs were written may have come after them.
        let since: Vec<Move<'_>> = moves(&reflog)
            .into_iter()
            .take_while(|moved| moved.seconds >= written.as_secs())
            .collect();
        if since.is_empty() {
            return Ok(());
        }
        // Compared to the file system's precision, so a change in the same second is ordered too.
        let after = |changed: &Duration| *changed > written;
        let written_files: Vec<Duration> = self.tracked_written(root).into_iter().filter(after).collect();
        let replacing = since.iter().find(|moved| {
            let changed = |changed: &Duration| written_by(moved, *changed);
            written_files.iter().any(changed) || self.removed_by(root, moved).iter().filter(|removed| after(removed)).any(changed)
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
    fn a_move_wrote_what_changed_in_its_second_or_the_seconds_before() {
        let moved = Move {
            seconds: 100,
            from: None,
            message: "checkout: moving from feature to main",
        };
        let at = |seconds: f64| Duration::from_secs_f64(seconds);
        assert!(written_by(&moved, at(100.9)));
        assert!(written_by(&moved, at(98.0)));
        assert!(!written_by(&moved, at(97.9)));
        assert!(!written_by(&moved, at(101.0)));
    }

    #[test]
    fn moves_skip_commits_and_know_the_commit_they_left() {
        let reflog = "HEAD@{1700000300}\tc3\tcommit (amend): Fix\nHEAD@{1700000200}\tc2\tcommit: Change\nHEAD@{1700000100}\tc1\treset: moving to HEAD\nHEAD@{1700000000}\tc0\tclone: from origin";
        assert_eq!(
            moves(reflog),
            [
                Move {
                    seconds: 1_700_000_100,
                    from: Some("c0"),
                    message: "reset: moving to HEAD"
                },
                Move {
                    seconds: 1_700_000_000,
                    from: None,
                    message: "clone: from origin"
                },
            ]
        );
        assert_eq!(moves("HEAD@{1700000000}\tc0\tcommit (initial): First"), []);
        assert_eq!(moves(""), []);
    }
}
