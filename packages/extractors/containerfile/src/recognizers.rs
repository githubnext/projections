//! The built-in's recognizers: pure functions from a read [`Containerfile`] to the [`Fact`]s it states. None reads a
//! file, the network or a process; a team's recognizer for its own idiom is a function of the same shape, made a stage
//! with [`crate::recognizer`].

use crate::image::{At, Download, Fact, Package};
use crate::model::{BuildStage, Containerfile, Instruction, ShellCommand};
use regex::Regex;
use std::sync::LazyLock;

/// A version in a URL or file name: `v22.24.0`, `2.108.0`, `1.9`.
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"v?(\d+(?:\.\d+)+)").expect("a valid pattern"));

/// What a download's file name may end with, which its name leaves out.
const EXTENSIONS: [&str; 13] = [
    ".tar.gz", ".tar.xz", ".tar.bz2", ".tgz", ".txz", ".zip", ".deb", ".rpm", ".apk", ".gz", ".xz", ".tar", ".sh",
];

/// Each stage of `file` with each of its instructions.
pub fn instructions(file: &Containerfile) -> impl Iterator<Item = (&BuildStage, &Instruction)> {
    file.stages
        .iter()
        .flat_map(|stage| stage.instructions.iter().map(move |instruction| (stage, instruction)))
}

/// Each stage's `FROM`: an image, or an earlier stage of the file; `scratch` is neither.
pub fn base_images(file: &Containerfile) -> Vec<Fact> {
    let mut facts = vec![];
    for stage in &file.stages {
        let at = At::new(file, stage, stage.from.line);
        let image = &stage.from.image;
        let earlier = file.stages[..stage.index]
            .iter()
            .find(|earlier| earlier.name.as_deref() == Some(image.name.as_str()));
        if let (Some(earlier), None, None) = (earlier, &image.tag, &image.digest) {
            facts.push(Fact::BuildsOnStage { at, stage: earlier.key() });
        } else if image.name != "scratch" {
            let written = stage.from.written.clone();
            facts.push(Fact::BaseImage {
                at,
                written,
                image: image.clone(),
            });
        }
    }
    facts
}

/// Each `COPY --from` (and `ADD --from`) that names an earlier stage, by name or index.
pub fn copies(file: &Containerfile) -> Vec<Fact> {
    let mut facts = vec![];
    for (stage, instruction) in instructions(file) {
        let Some(from) = instruction.flag("from") else { continue };
        let earlier = file.stages[..stage.index]
            .iter()
            .find(|earlier| earlier.name.as_deref() == Some(from) || earlier.index.to_string() == from);
        if let Some(earlier) = earlier {
            facts.push(Fact::CopiesFrom {
                at: At::new(file, stage, instruction.line),
                stage: earlier.key(),
            });
        }
    }
    facts
}

/// The name a download is known by: its file's name without its version and extension (`node-v22.24.0-linux-x64.tar.xz`
/// is `node-linux-x64`), so a new version of it is the same download.
pub fn download_name(file_name: &str) -> String {
    let lower = file_name.to_ascii_lowercase();
    let stem = EXTENSIONS
        .iter()
        .find_map(|extension| lower.ends_with(extension).then(|| &file_name[..file_name.len() - extension.len()]))
        .unwrap_or(file_name);
    let without = VERSION.replace_all(stem, "");
    let mut name = String::new();
    for part in without.split(['-', '_', '.']).filter(|part| !part.is_empty()) {
        if !name.is_empty() {
            name.push('-');
        }
        name.push_str(part);
    }
    if name.is_empty() { stem.to_owned() } else { name }
}

/// The version a URL names, if any: the first in its path.
pub fn url_version(url: &str) -> Option<String> {
    let path = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest.split_once('/').map_or("", |(_, path)| path));
    VERSION.captures(path).map(|captures| captures[1].to_owned())
}

/// The last part of a URL's path, without its query.
fn basename(url: &str) -> &str {
    let path = url.split(['?', '#']).next().unwrap_or(url);
    path.rsplit('/').next().unwrap_or(path)
}

fn is_url(word: &str) -> bool {
    word.starts_with("https://") || word.starts_with("http://")
}

/// The URL `command` downloads with `curl` or `wget`, and the file it writes, if it is one.
fn fetch(command: &ShellCommand) -> Option<(String, String)> {
    let program = command.program()?;
    if program != "curl" && program != "wget" {
        return None;
    }
    let arguments = command.arguments();
    let url = arguments.iter().find(|word| is_url(word))?.clone();
    let mut output = None;
    for (index, word) in arguments.iter().enumerate() {
        let next = || arguments.get(index + 1).cloned();
        let short = word.starts_with('-') && !word.starts_with("--");
        output = match (program, word.as_str()) {
            ("curl", "--output") => next(),
            ("curl", _) if short && word.ends_with('o') => next(),
            ("wget", "--output-document") => next(),
            ("wget", _) if short && word.ends_with('O') => next(),
            ("wget", _) => word.strip_prefix("--output-document=").map(str::to_owned).or(output),
            _ => output,
        };
    }
    let written = output.filter(|file| file != "-").unwrap_or_else(|| basename(&url).to_owned());
    Some((url, written))
}

/// The checksum `command` checks, if it checks one (`sha256sum -c`), with what its input states: the expected checksum
/// and file, when an `echo` or `printf` before it in the pipeline states them.
fn check(command: &ShellCommand, before: Option<&ShellCommand>) -> Option<(Option<String>, Option<String>)> {
    let program = command.program()?;
    let checks = matches!(program, "sha256sum" | "sha512sum" | "shasum")
        && command
            .arguments()
            .iter()
            .any(|word| word == "-c" || word == "--check" || (word.starts_with('-') && !word.starts_with("--") && word.contains('c')));
    if !checks {
        return None;
    }
    let stated = before
        .filter(|before| matches!(before.program(), Some("echo" | "printf")))
        .and_then(|before| before.arguments().iter().find(|word| !word.starts_with('-')))
        .map(|line| {
            let mut parts = line.split_whitespace();
            let sum = parts.next().map(str::to_owned);
            let file = parts.next().map(|file| file.trim_start_matches('*').to_owned());
            (sum, file)
        });
    let algorithm = if program == "sha512sum" { "sha512" } else { "sha256" };
    Some(match stated {
        Some((sum, file)) => (
            sum.map(|sum| if sum.starts_with('$') { sum } else { format!("{algorithm}:{sum}") }),
            file,
        ),
        None => (None, None),
    })
}

/// Each file a `RUN` downloads with `curl` or `wget`, and whether a `sha256sum -c` (or `sha512sum`, `shasum`) in the same
/// `RUN` checks it: a check that names a file checks that one; one that names none checks the only download, if there
/// is only one.
pub fn curl_downloads(file: &Containerfile) -> Vec<Fact> {
    let mut facts = vec![];
    for (stage, instruction) in instructions(file).filter(|(_, instruction)| instruction.keyword == "RUN") {
        let mut downloads: Vec<(Download, String)> = vec![];
        let mut checks = vec![];
        for pipeline in &instruction.run {
            for (index, command) in pipeline.commands.iter().enumerate() {
                if let Some((url, written)) = fetch(command) {
                    let download = Download {
                        at: At::new(file, stage, instruction.line),
                        name: download_name(basename(&url)),
                        version: url_version(&url),
                        via: command.program().unwrap_or_default().to_owned(),
                        url,
                        ..Download::default()
                    };
                    downloads.push((download, basename(&written).to_owned()));
                }
                let before = index.checked_sub(1).map(|before| &pipeline.commands[before]);
                checks.extend(check(command, before));
            }
        }
        let only = downloads.len() == 1;
        for (checksum, checked_file) in checks {
            let target = match &checked_file {
                Some(name) => downloads.iter_mut().find(|(_, written)| written == basename(name)),
                None if only => downloads.first_mut(),
                None => None,
            };
            if let Some((download, _)) = target {
                download.checked = true;
                download.checksum = download.checksum.take().or(checksum);
            }
        }
        facts.extend(downloads.into_iter().map(|(download, _)| Fact::Download(download)));
    }
    facts
}

/// Each `ADD` of a URL, checked when it has `--checksum`.
pub fn add_checksums(file: &Containerfile) -> Vec<Fact> {
    let mut facts = vec![];
    for (stage, instruction) in instructions(file).filter(|(_, instruction)| instruction.keyword == "ADD") {
        let checksum = instruction.flag("checksum").map(str::to_owned);
        // The last argument is the destination.
        let sources = instruction.arguments.split_last().map_or(&[][..], |(_, sources)| sources);
        for url in sources.iter().filter(|word| is_url(word)) {
            facts.push(Fact::Download(Download {
                at: At::new(file, stage, instruction.line),
                name: download_name(basename(url)),
                url: url.clone(),
                version: url_version(url),
                checked: checksum.is_some(),
                checksum: checksum.clone(),
                via: if checksum.is_some() { "ADD --checksum" } else { "ADD" }.into(),
            }));
        }
    }
    facts
}

/// The packages `words` (a command's arguments after its subcommand) name, given the options that take a value.
fn packages(words: &[String], valued: &[&str], split: &[char]) -> Vec<(String, Option<String>)> {
    let mut packages = vec![];
    let mut skip = false;
    for word in words {
        if std::mem::take(&mut skip) {
            continue;
        }
        if word.starts_with('-') {
            skip = valued.contains(&word.as_str());
            continue;
        }
        match word.find(split) {
            Some(at) => {
                let version = word[at..].trim_start_matches('=');
                packages.push((word[..at].to_owned(), Some(version.to_owned())));
            }
            None => packages.push((word.clone(), None)),
        }
    }
    packages
}

/// The packages each `RUN` installs with a package manager's command `program` and `subcommand`.
fn installs(file: &Containerfile, manager: &str, programs: &[&str], subcommand: &str, valued: &[&str], split: &[char]) -> Vec<Fact> {
    let mut facts = vec![];
    for (stage, instruction) in instructions(file).filter(|(_, instruction)| instruction.keyword == "RUN") {
        for command in instruction.run.iter().flat_map(|pipeline| &pipeline.commands) {
            if !command.program().is_some_and(|program| programs.contains(&program)) {
                continue;
            }
            let arguments = command.arguments();
            let Some(at) = arguments.iter().position(|word| word == subcommand) else {
                continue;
            };
            for (name, version) in packages(&arguments[at + 1..], valued, split) {
                facts.push(Fact::Package(Package {
                    at: At::new(file, stage, instruction.line),
                    manager: manager.into(),
                    name,
                    version,
                }));
            }
        }
    }
    facts
}

/// The packages `apt-get install` and `apt install` install, pinned with `name=version`.
pub fn apt_packages(file: &Containerfile) -> Vec<Fact> {
    installs(
        file,
        "apt",
        &["apt-get", "apt"],
        "install",
        &["-o", "-t", "--target-release"],
        &['='],
    )
}

/// The packages `apk add` installs, pinned with `name=version` or constrained with `~`, `<` or `>`.
pub fn apk_packages(file: &Containerfile) -> Vec<Fact> {
    installs(
        file,
        "apk",
        &["apk"],
        "add",
        &["-t", "--virtual", "-X", "--repository"],
        &['=', '~', '<', '>'],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn download_names_leave_out_version_and_extension() {
        assert_eq!(download_name("node-v22.24.0-linux-x64.tar.xz"), "node-linux-x64");
        assert_eq!(download_name("gh_2.108.0_linux_amd64.deb"), "gh-linux-amd64");
        assert_eq!(download_name("install.sh"), "install");
    }

    #[test]
    fn url_versions_come_from_the_path() {
        assert_eq!(url_version("https://example.com/dist/v1.2.3/tool.tgz").as_deref(), Some("1.2.3"));
        assert_eq!(url_version("https://cdn2.example.com/tool.tgz"), None);
    }

    #[test]
    fn package_words_split_into_name_and_version() {
        let words: Vec<String> = ["-y", "--no-install-recommends", "-o", "Opt=1", "curl=8.5.0-2", "git"]
            .map(String::from)
            .into();
        assert_eq!(
            packages(&words, &["-o"], &['=']),
            [("curl".to_owned(), Some("8.5.0-2".to_owned())), ("git".to_owned(), None)]
        );
    }
}
