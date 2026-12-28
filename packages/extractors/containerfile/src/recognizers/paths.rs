//! Where a `RUN`'s commands run, so a download and the check of a file are compared by path, not by file name: the
//! stage's `WORKDIR`, and each `cd` before them. A directory nothing states (the base image's working directory, a `cd`
//! to `$HOME`, a subshell's) is a placeholder that equals only itself, so a path under it never matches a path stated
//! elsewhere.

use crate::model::{BuildStage, Instruction, ShellPipeline};

/// The directory a placeholder path starts with: never the first part of a path that is written.
const UNKNOWN: char = '?';

/// `path` resolved against `directory`, with `.` and `..` read: absolute when `path` or `directory` is.
pub(super) fn resolve(path: &str, directory: &str) -> String {
    let joined = if path.starts_with('/') {
        path.to_owned()
    } else {
        format!("{directory}/{path}")
    };
    let mut parts: Vec<&str> = vec![];
    for part in joined.split('/') {
        match part {
            "" | "." => {}
            // `..` above a placeholder is kept, so the path still names no stated directory.
            ".." if parts.last().is_some_and(|last| *last != ".." && !last.starts_with(UNKNOWN)) => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    let path = parts.join("/");
    if joined.starts_with('/') { format!("/{path}") } else { path }
}

/// The directory `instruction`, a `RUN` of `stage`, starts in: the last `WORKDIR` before it, each read against the one
/// before, else the base image's, which isn't stated.
pub(super) fn workdir(stage: &BuildStage, instruction: &Instruction) -> String {
    let mut directory = format!("{UNKNOWN}workdir");
    for earlier in stage.instructions.iter().take_while(|earlier| earlier.line < instruction.line) {
        if earlier.keyword == "WORKDIR"
            && let Some(path) = earlier.arguments.first()
        {
            directory = resolve(path, &directory);
        }
    }
    directory
}

/// The directory each pipeline of a `RUN` runs in, as its `cd`s move it.
pub(super) struct Directories {
    /// The `RUN`'s own shell's directory.
    shell: String,
    /// The subshell the last pipeline ran in, and its directory.
    subshell: Option<(usize, String)>,
    /// How many placeholders were made.
    made: usize,
}

impl Directories {
    /// A `RUN` starting in `start`.
    pub(super) fn new(start: String) -> Self {
        Directories {
            shell: start,
            subshell: None,
            made: 0,
        }
    }

    fn placeholder(&mut self) -> String {
        self.made += 1;
        format!("{UNKNOWN}{}", self.made)
    }

    /// Where `pipeline` runs, before its own `cd`. A subshell starts in a placeholder: which commands run in it is
    /// known, but not always where its parent was when it started.
    pub(super) fn enter(&mut self, pipeline: &ShellPipeline) {
        match (pipeline.subshell, &self.subshell) {
            (0, _) => self.subshell = None,
            (number, Some((current, _))) if *current == number => {}
            (number, _) => {
                let start = self.placeholder();
                self.subshell = Some((number, start));
            }
        }
    }

    /// Where the commands run now.
    pub(super) fn current(&self) -> &str {
        self.subshell.as_ref().map_or(&self.shell, |(_, directory)| directory)
    }

    /// Moves to what `cd` with `arguments` moves to: a placeholder for its home (`cd`, `cd ~`), the last directory
    /// (`cd -`) or a variable left unexpanded.
    pub(super) fn cd(&mut self, arguments: &[String]) {
        let target = arguments.iter().find(|word| !word.starts_with('-') || *word == "-");
        let moved = match target {
            Some(path) if !path.starts_with(['~', '$']) && path != "-" => resolve(path, self.current()),
            _ => self.placeholder(),
        };
        match &mut self.subshell {
            Some((_, directory)) => *directory = moved,
            None => self.shell = moved,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_resolve_against_their_directory() {
        assert_eq!(resolve("tool.tgz", "/tmp"), "/tmp/tool.tgz");
        assert_eq!(resolve("/opt/./a/../tool.tgz", "/tmp"), "/opt/tool.tgz");
        assert_eq!(resolve("../tool.tgz", "?1"), "?1/../tool.tgz");
        assert_ne!(resolve("tool.tgz", "?1"), resolve("tool.tgz", "?2"));
    }
}
