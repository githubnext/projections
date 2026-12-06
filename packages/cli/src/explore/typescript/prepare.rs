//! The prepare steps a project's environment declares, and which packages of the repository they build.

use std::path::Path;

use crate::environment::Step;

/// The prepare steps the project's environment file declares, as the working tree has it; none when it has none, or
/// can't be read.
pub(super) fn steps(project: &Path) -> Vec<Step> {
    let Some(root) = project
        .ancestors()
        .nth(crate::project::prefix().split('/').filter(|part| !part.is_empty()).count())
    else {
        return Vec::new();
    };
    crate::project::directories()
        .iter()
        .map(|directory| format!("{directory}/{}", crate::environment::FILE))
        .find_map(|path| {
            let text = std::fs::read_to_string(root.join(&path)).ok()?;
            crate::environment::parse(&path, &text).ok()
        })
        .map(|environment| environment.prepare)
        .unwrap_or_default()
}

/// Whether a prepare step builds the package `name` in `directory` (project-relative), which it then does in every
/// revision's workspace. Each of its commands (those of a `sh -c` script too, after any `cd`) is read by its program:
/// a TypeScript compile that emits (`tsc`, `tsc -b`, not `tsc --noEmit`), or a package manager or task runner running a
/// build task (`build`, `build:types`, `compile`). Without a selection it builds what is in its directory, which must be
/// the package's or one above it. A selection (`--filter`, `--workspace`, `--scope`, `--projects`) must name the
/// package or its directory, or be a pattern matching either, and must not exclude it. One this can't resolve, by
/// dependency (`pkg...`) or by change (`[main]`, `nx affected`), doesn't count. A step's own script may build less than
/// this says, which only its failure would show.
pub(super) fn builds(step: &Step, name: &str, directory: &str) -> bool {
    let package = match crate::project::prefix() {
        "" => directory.to_owned(),
        prefix if directory.is_empty() => prefix.to_owned(),
        prefix => format!("{prefix}/{directory}"),
    };
    let mut from = join("", &step.directory);
    for command in commands(&step.run) {
        if command[0] == "cd" {
            from = join(&from, command.get(1).map_or("", String::as_str));
            continue;
        }
        let built = match program(&command) {
            Builds::No => false,
            Builds::Here => from.is_empty() || package == from || package.starts_with(&format!("{from}/")),
            Builds::Selected(selectors, bare) => selected(&selectors, bare, name, &package, &from),
        };
        if built {
            return true;
        }
    }
    false
}

/// What one command builds.
#[derive(Debug, PartialEq)]
enum Builds {
    No,
    /// What is in the directory it runs in.
    Here,
    /// The packages its selectors choose; `true` where a package's unscoped name (`core` for `@acme/core`) names it.
    Selected(Vec<String>, bool),
}

/// A step's commands: its own, or a `sh -c` script's split at `&&`, `||`, `;` and `|`, unquoted.
fn commands(run: &[String]) -> Vec<Vec<String>> {
    let shell = |program: &str| matches!(basename(program), "sh" | "bash" | "zsh");
    let words: Vec<String> = match run {
        [program, flag, script, ..] if shell(program) && flag.starts_with('-') && flag.contains('c') => {
            script.split_whitespace().map(str::to_owned).collect()
        }
        _ => run.to_vec(),
    };
    let mut commands = vec![Vec::new()];
    for word in words {
        if ["&&", "||", ";", "|"].contains(&word.as_str()) {
            commands.push(Vec::new());
            continue;
        }
        let (word, ends) = word.strip_suffix(';').map_or((word.as_str(), false), |word| (word, true));
        let word = word.trim_matches(['\'', '"']);
        if !word.is_empty()
            && let Some(command) = commands.last_mut()
        {
            command.push(word.to_owned());
        }
        if ends {
            commands.push(Vec::new());
        }
    }
    commands.retain(|command| !command.is_empty());
    commands
}

/// What a command builds, by its program, past any `NAME=value` assignments.
fn program(command: &[String]) -> Builds {
    let start = command
        .iter()
        .position(|word| !(word.contains('=') && word.starts_with(|first: char| first.is_ascii_alphabetic() || first == '_')))
        .unwrap_or(command.len());
    let Some((program, args)) = command[start..].split_first() else {
        return Builds::No;
    };
    let program = basename(program);
    let program = program
        .strip_suffix(".cmd")
        .or_else(|| program.strip_suffix(".exe"))
        .unwrap_or(program);
    let tasks = |tasks: &[&str], selectors: Vec<String>, bare: bool| {
        if !tasks.iter().any(|task| building(task)) {
            Builds::No
        } else if selectors.is_empty() {
            Builds::Here
        } else {
            Builds::Selected(selectors, bare)
        }
    };
    match program {
        "npx" | "bunx" => program_after(args, 0),
        "tsc" => {
            let checking = [
                "--noEmit",
                "--help",
                "-h",
                "--version",
                "-v",
                "--showConfig",
                "--init",
                "--listFilesOnly",
            ];
            if args.iter().any(|arg| checking.contains(&arg.split('=').next().unwrap_or(arg))) {
                Builds::No
            } else {
                Builds::Here
            }
        }
        "node" => match args.iter().find(|arg| !arg.starts_with('-')) {
            Some(script) if building(basename(script).split('.').next().unwrap_or(script)) => Builds::Here,
            _ => Builds::No,
        },
        "npm" | "pnpm" | "yarn" | "bun" => {
            let (selecting, excluding, valued): (&[&str], &[&str], &[&str]) = match program {
                "npm" => (&["--workspace", "-w"], &[], &["--prefix", "-C", "--loglevel"]),
                "pnpm" => (
                    &["--filter", "-F", "--filter-prod"],
                    &[],
                    &[
                        "--dir",
                        "-C",
                        "--reporter",
                        "--workspace-concurrency",
                        "--test-pattern",
                        "--changed-files-ignore-pattern",
                    ],
                ),
                "yarn" => (&["--include", "--from"], &["--exclude"], &["--cwd", "--jobs", "-j"]),
                _ => (&["--filter", "-F"], &[], &["--cwd"]),
            };
            let parsed = Parsed::of(args, &[selecting, excluding, valued].concat());
            let selectors = parsed.selectors(selecting, excluding);
            let positional: Vec<&str> = parsed.positional.iter().map(|(_, word)| word.as_str()).collect();
            match positional.as_slice() {
                [exec, ..] if ["exec", "dlx", "x"].contains(exec) => {
                    let after = parsed.positional[0].0 + 1;
                    match program_after(args, after) {
                        Builds::Here if !selectors.is_empty() => Builds::Selected(selectors, false),
                        built => built,
                    }
                }
                ["workspace", package, rest @ ..] if program == "yarn" => {
                    let task = if rest.first().is_some_and(|word| *word == "run") {
                        rest.get(1)
                    } else {
                        rest.first()
                    };
                    tasks(&task.into_iter().copied().collect::<Vec<_>>(), vec![(*package).to_owned()], false)
                }
                ["workspaces", "foreach", rest @ ..] if program == "yarn" => {
                    let task = if rest.first().is_some_and(|word| *word == "run") {
                        rest.get(1)
                    } else {
                        rest.first()
                    };
                    tasks(&task.into_iter().copied().collect::<Vec<_>>(), selectors, false)
                }
                [run, task, ..] if ["run", "run-script", "rr", "urn"].contains(run) => tasks(&[task], selectors, false),
                [task, ..] if program != "npm" => tasks(&[task], selectors, false),
                _ => Builds::No,
            }
        }
        "turbo" => {
            let parsed = Parsed::of(
                args,
                &[
                    "--filter",
                    "-F",
                    "--concurrency",
                    "--cache-dir",
                    "--graph",
                    "--output-logs",
                    "--log-order",
                    "--env-mode",
                    "--cache",
                ],
            );
            let positional: Vec<&str> = parsed
                .positional
                .iter()
                .map(|(_, word)| word.as_str())
                .filter(|word| *word != "run")
                .collect();
            tasks(&positional, parsed.selectors(&["--filter", "-F"], &[]), false)
        }
        "nx" => {
            let parsed = Parsed::of(
                args,
                &[
                    "--projects",
                    "-p",
                    "--targets",
                    "--target",
                    "-t",
                    "--exclude",
                    "--configuration",
                    "-c",
                    "--parallel",
                ],
            );
            let positional: Vec<&str> = parsed.positional.iter().map(|(_, word)| word.as_str()).collect();
            match positional.as_slice() {
                ["run-many", ..] => {
                    let targets = parsed.values(&["--targets", "--target", "-t"]);
                    tasks(
                        &targets.iter().map(String::as_str).collect::<Vec<_>>(),
                        parsed.selectors(&["--projects", "-p"], &["--exclude"]),
                        true,
                    )
                }
                ["affected", ..] => tasks(
                    &parsed
                        .values(&["--targets", "--target", "-t"])
                        .iter()
                        .map(String::as_str)
                        .collect::<Vec<_>>(),
                    vec!["[affected]".to_owned()],
                    true,
                ),
                ["run", target, ..] => {
                    let mut parts = target.split(':');
                    let project = parts.next().unwrap_or_default().to_owned();
                    let task = parts.next().unwrap_or_default();
                    tasks(&[task], vec![project], true)
                }
                [task, project, ..] => tasks(&[task], vec![(*project).to_owned()], true),
                [task] => tasks(&[task], vec!["[default]".to_owned()], true),
                [] => Builds::No,
            }
        }
        "lerna" => {
            let parsed = Parsed::of(args, &["--scope", "--ignore", "--since", "--concurrency"]);
            let mut selectors = parsed.selectors(&["--scope"], &["--ignore"]);
            if parsed.flags.iter().any(|flag| flag == "--since") || !parsed.values(&["--since"]).is_empty() {
                selectors.push("[since]".to_owned());
            }
            match parsed
                .positional
                .iter()
                .map(|(_, word)| word.as_str())
                .collect::<Vec<_>>()
                .as_slice()
            {
                ["run", task, ..] => tasks(&[task], selectors, false),
                _ => Builds::No,
            }
        }
        _ => Builds::No,
    }
}

/// What the program `args` names from `start` builds, past its runner's own flags (`npx --yes tsc`, `pnpm exec -- tsc`).
fn program_after(args: &[String], start: usize) -> Builds {
    let rest = args.get(start..).unwrap_or_default();
    let skip = rest.iter().position(|arg| !arg.starts_with('-')).unwrap_or(rest.len());
    program(&rest[skip..])
}

/// A command's arguments: its positional words with where they are, its flags, and the values of those that take one.
struct Parsed {
    positional: Vec<(usize, String)>,
    flags: Vec<String>,
    valued: Vec<(String, String)>,
}

impl Parsed {
    /// `args`, where the flags in `valued` take the next word (or their `=value`) as their value.
    fn of(args: &[String], valued: &[&str]) -> Self {
        let mut parsed = Self {
            positional: Vec::new(),
            flags: Vec::new(),
            valued: Vec::new(),
        };
        let mut index = 0;
        while let Some(arg) = args.get(index) {
            index += 1;
            if arg == "--" {
                break;
            }
            if !arg.starts_with('-') {
                parsed.positional.push((index - 1, arg.clone()));
                continue;
            }
            let (flag, inline) = arg
                .split_once('=')
                .map_or((arg.as_str(), None), |(flag, value)| (flag, Some(value.to_owned())));
            if !valued.contains(&flag) {
                parsed.flags.push(flag.to_owned());
                continue;
            }
            let value = inline.or_else(|| {
                let value = args.get(index).cloned();
                index += 1;
                value
            });
            if let Some(value) = value {
                parsed.valued.push((flag.to_owned(), value));
            }
        }
        parsed
    }

    /// The values the flags `of` give, split at commas.
    fn values(&self, of: &[&str]) -> Vec<String> {
        self.valued
            .iter()
            .filter(|(flag, _)| of.contains(&flag.as_str()))
            .flat_map(|(_, value)| value.split(',').map(|part| part.trim_matches(['\'', '"']).to_owned()))
            .filter(|value| !value.is_empty())
            .collect()
    }

    /// The selectors the flags `selecting` give, and `!`-prefixed those `excluding` give.
    fn selectors(&self, selecting: &[&str], excluding: &[&str]) -> Vec<String> {
        let mut selectors = self.values(selecting);
        selectors.extend(self.values(excluding).into_iter().map(|value| format!("!{value}")));
        selectors
    }
}

/// Whether a task (a script, a target) is a build: `build`, `compile`, `tsc`, or one of them with a qualifier
/// (`build:types`, `compile-ts`).
fn building(task: &str) -> bool {
    task.split([':', '-', '_']).any(|part| ["build", "compile", "tsc"].contains(&part))
}

/// Whether `selectors` choose the package `name` at `package` (repository-relative), for a command run in `from`: one
/// of them does (any does when all of them exclude), and none excludes it or might.
fn selected(selectors: &[String], bare: bool, name: &str, package: &str, from: &str) -> bool {
    let (excluding, choosing): (Vec<&String>, Vec<&String>) = selectors.iter().partition(|selector| selector.starts_with('!'));
    if excluding
        .iter()
        .any(|selector| chooses(&selector[1..], bare, name, package, from) != Some(false))
    {
        return false;
    }
    choosing.is_empty()
        || choosing
            .iter()
            .any(|selector| chooses(selector, bare, name, package, from) == Some(true))
}

/// Whether a selector chooses the package, or `None` where that depends on what explore doesn't resolve: the packages'
/// dependencies (`pkg...`, `...pkg`, other than `pkg` itself) or Git (`[main]`).
fn chooses(selector: &str, bare: bool, name: &str, package: &str, from: &str) -> Option<bool> {
    if selector.contains('[') {
        return None;
    }
    let base = selector.trim_start_matches("...").trim_end_matches("...");
    let graph = base.len() != selector.len();
    let (base, itself) = match base.strip_prefix('^').or_else(|| base.strip_suffix('^')) {
        Some(base) => (base, false),
        None => (base, true),
    };
    let matching = |pattern: &str, subject: &str| super::super::glob(pattern).is_ok_and(|glob| glob.is_match(subject));
    let directory = base.strip_prefix('{').and_then(|base| base.strip_suffix('}'));
    let hit = match directory {
        Some(directory) => matching(&join(from, directory), package),
        None if base.starts_with('.') => matching(&join(from, base), package),
        None => {
            matching(base, name)
                || (bare && name.rsplit_once('/').is_some_and(|(_, unscoped)| matching(base, unscoped)))
                || (base.contains('/') && !base.starts_with('@') && matching(&join(from, base), package))
        }
    };
    match (hit, graph) {
        (true, _) if itself => Some(true),
        (_, true) => None,
        _ => Some(false),
    }
}

/// `path` from the repository-relative directory `from`, without `.`, `..` or trailing slashes.
fn join(from: &str, path: &str) -> String {
    let mut parts: Vec<&str> = if path.starts_with('/') {
        Vec::new()
    } else {
        from.split('/').filter(|part| !part.is_empty()).collect()
    };
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts.join("/")
}

/// A path's last part.
fn basename(path: &str) -> &str {
    path.rsplit(['/', '\\']).next().unwrap_or(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn step(run: &[&str], directory: &str) -> Step {
        Step {
            id: "prepare".to_owned(),
            run: run.iter().map(|word| (*word).to_owned()).collect(),
            key: vec!["package-lock.json".to_owned()],
            directory: directory.to_owned(),
            environment: Vec::new(),
            timeout_ms: 0,
        }
    }

    #[test]
    fn a_step_builds_a_package_by_its_program_and_selection() {
        let core = |run: &[&str], directory: &str| builds(&step(run, directory), "@acme/core", "packages/core");
        // Builds, from the package's directory or above it, or for a selection that names it.
        for (run, directory) in [
            (&["npm", "run", "build"][..], ""),
            (&["npx", "tsc", "-b"], "packages/core"),
            (&["pnpm", "--filter", "@acme/core", "build"], ""),
            (&["pnpm", "-r", "--filter=./packages/*", "build"], ""),
            (&["pnpm", "-w", "build"], ""),
            (&["pnpm", "--filter", "{packages/core}", "run", "build:types"], ""),
            (&["pnpm", "--filter", "@acme/core...", "build"], ""),
            (&["pnpm", "--filter", "!@acme/ui", "build"], ""),
            (&["npm", "run", "build", "-w", "packages/core"], ""),
            (&["npm", "run", "build", "--workspace=@acme/core"], "packages/ui"),
            (&["yarn", "workspace", "@acme/core", "build"], ""),
            (&["yarn", "workspaces", "foreach", "-A", "run", "build"], ""),
            (&["turbo", "run", "build", "--filter", "@acme/*"], ""),
            (&["nx", "run-many", "-t", "build", "-p", "core,ui"], ""),
            (&["nx", "run", "core:build"], ""),
            (&["lerna", "run", "build", "--scope", "@acme/core"], ""),
            (&["sh", "-c", "npm ci && cd packages/core && tsc"], ""),
            (&["node", "scripts/build.mjs"], ""),
        ] {
            assert!(core(run, directory), "{run:?} in {directory:?}");
        }
        // Doesn't: something other than a build, a build that only checks, a build of something else or elsewhere,
        // or a selection explore can't resolve.
        for (run, directory) in [
            (&["npm", "ci"][..], ""),
            (&["echo", "build complete"], ""),
            (&["sh", "-c", "echo 'build complete'"], ""),
            (&["npx", "tsc", "--noEmit"], ""),
            (&["npm", "run", "test", "--workspace", "@acme/build-tools"], ""),
            (&["pnpm", "--filter", "@acme/ui*", "build"], ""),
            (&["pnpm", "--filter", "@acme/ui", "build"], ""),
            (&["pnpm", "--filter", "@acme/app...", "build"], ""),
            (&["pnpm", "--filter", "@acme/core^...", "build"], ""),
            (&["pnpm", "--filter", "[origin/main]", "build"], ""),
            (&["pnpm", "--filter", "!@acme/core", "build"], ""),
            (&["npm", "run", "build"], "packages/ui"),
            (&["nx", "affected", "-t", "build"], ""),
            (&["lerna", "run", "build", "--since", "main"], ""),
        ] {
            assert!(!core(run, directory), "{run:?} in {directory:?}");
        }
    }
}
