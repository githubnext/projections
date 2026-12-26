//! Downloads: `curl` and `wget` checked with a checksum tool in the same `RUN`, and `ADD` of a URL.

use super::instructions;
use super::paths::{Directories, resolve, workdir};
use super::urls::{file_name, first_url, host, is_url, shown_url};
use crate::image::{At, Download, Fact};
use crate::model::{Containerfile, ShellCommand};
use regex::Regex;
use std::sync::LazyLock;

/// A version in a URL or file name: `v22.24.0`, `2.108.0`, `1.9`.
static VERSION: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"v?(\d+(?:\.\d+)+)").expect("a valid pattern"));

/// What a download's file name may end with, which its name leaves out.
const EXTENSIONS: [&str; 13] = [
    ".tar.gz", ".tar.xz", ".tar.bz2", ".tgz", ".txz", ".zip", ".deb", ".rpm", ".apk", ".gz", ".xz", ".tar", ".sh",
];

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

/// The name of a download from `url` (as [`shown_url`] keeps it) that writes `written`: the [`download_name`] of the
/// URL's file, else of the file written (`-o tool`), else of the URL's host. Never what comes before the host's `@`.
fn named(url: &str, written: Option<&str>) -> String {
    let file = file_name(url).or_else(|| written.and_then(|path| path.rsplit('/').next()).filter(|name| !name.is_empty()));
    let name = download_name(file.unwrap_or_else(|| host(url)));
    if name.is_empty() { "download".to_owned() } else { name }
}

/// The version a URL names, if any: the first in its path.
pub fn url_version(url: &str) -> Option<String> {
    let path = url
        .split_once("://")
        .map_or(url, |(_, rest)| rest.split_once('/').map_or("", |(_, path)| path));
    VERSION.captures(path).map(|captures| captures[1].to_owned())
}

/// The URL `command` downloads with `curl` or `wget`, as [`shown_url`] keeps it, and the file it writes, as written:
/// none when it writes to its output (`curl` without `-o` or `-O`, `-o -`).
fn fetch(command: &ShellCommand) -> Option<(String, Option<String>)> {
    let program = command.program()?;
    if program != "curl" && program != "wget" {
        return None;
    }
    let arguments = command.arguments();
    let url = shown_url(&first_url(program, arguments)?);
    let mut output = None;
    // `wget` writes the URL's file unless told otherwise; `curl` does with `-O`.
    let mut remote = program == "wget";
    for (index, word) in arguments.iter().enumerate() {
        let next = || arguments.get(index + 1).cloned();
        let short = word.starts_with('-') && !word.starts_with("--");
        remote |= program == "curl" && (word == "--remote-name" || (short && word.contains('O')));
        output = match (program, word.as_str()) {
            ("curl", "--output") => next(),
            ("curl", _) if short && word.ends_with('o') => next(),
            ("wget", "--output-document") => next(),
            ("wget", _) if short && word.ends_with('O') => next(),
            ("wget", _) => word.strip_prefix("--output-document=").map(str::to_owned).or(output),
            _ => output,
        };
    }
    let written = match output {
        Some(file) => (file != "-").then_some(file),
        None => remote.then(|| file_name(&url).map(str::to_owned)).flatten(),
    };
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
            sum.filter(|sum| is_checksum(sum))
                .map(|sum| if sum.starts_with('$') { sum } else { format!("{algorithm}:{sum}") }),
            file,
        ),
        None => (None, None),
    })
}

/// Whether `sum`, what a check states, is a checksum to show: hexadecimal digits, or a variable left unexpanded
/// (`${TOOL_SHA256}`). Anything else an `echo` states isn't kept, so no other text of the file reaches the extraction.
fn is_checksum(sum: &str) -> bool {
    let hex = |text: &str| text.len() >= 32 && text.chars().all(|c| c.is_ascii_hexdigit());
    let variable = |text: &str| {
        let name = text
            .strip_prefix("${")
            .and_then(|rest| rest.strip_suffix('}'))
            .or_else(|| text.strip_prefix('$'));
        name.is_some_and(|name| !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_'))
    };
    hex(sum) || variable(sum)
}

/// `flag`, an `ADD --checksum` value, when it is one to show: `<algorithm>:<hexadecimal digits>` or a variable.
fn add_checksum(flag: &str) -> Option<String> {
    let well_formed = match flag.split_once(':') {
        Some((algorithm, sum)) => algorithm.chars().all(|c| c.is_ascii_alphanumeric()) && is_checksum(sum),
        None => is_checksum(flag),
    };
    well_formed.then(|| flag.to_owned())
}

/// Each file a `RUN` downloads with `curl` or `wget`, and whether a `sha256sum -c` (or `sha512sum`, `shasum`) in the same
/// `RUN` checks it: a check that names a file checks the download written at that path, resolved against the `WORKDIR`
/// and the `cd`s before each (see [`paths`](super::paths)); one that names none checks the only download, if there is
/// only one. When the paths can't be told equal, it isn't checked.
pub fn curl_downloads(file: &Containerfile) -> Vec<Fact> {
    let mut facts = vec![];
    for (stage, instruction) in instructions(file).filter(|(_, instruction)| instruction.keyword == "RUN") {
        // Each download, with the path it writes; each check, with the path of the file it names.
        let mut downloads: Vec<(Download, Option<String>)> = vec![];
        let mut checks = vec![];
        let mut directories = Directories::new(workdir(stage, instruction));
        for pipeline in &instruction.run {
            directories.enter(pipeline);
            for (index, command) in pipeline.commands.iter().enumerate() {
                if command.program() == Some("cd") {
                    directories.cd(command.arguments());
                }
                if let Some((url, written)) = fetch(command) {
                    let download = Download {
                        at: At::new(file, stage, instruction.line),
                        name: named(&url, written.as_deref()),
                        version: url_version(&url),
                        via: command.program().unwrap_or_default().to_owned(),
                        url,
                        ..Download::default()
                    };
                    let path = written.map(|written| resolve(&written, directories.current()));
                    downloads.push((download, path));
                }
                let before = index.checked_sub(1).map(|before| &pipeline.commands[before]);
                if let Some((checksum, named_file)) = check(command, before) {
                    let path = named_file.map(|named_file| resolve(&named_file, directories.current()));
                    checks.push((checksum, path));
                }
            }
        }
        let only = downloads.len() == 1;
        for (checksum, checked_path) in checks {
            let target = match &checked_path {
                Some(path) => downloads.iter_mut().find(|(_, written)| written.as_ref() == Some(path)),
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
        let checks = instruction.flag("checksum").is_some();
        let checksum = instruction.flag("checksum").and_then(add_checksum);
        // The last argument is the destination.
        let sources = instruction.arguments.split_last().map_or(&[][..], |(_, sources)| sources);
        let destination = instruction.arguments.last().map(String::as_str);
        for url in sources.iter().filter(|word| is_url(word)).map(|url| shown_url(url)) {
            // A destination that ends with `/` is a directory, which names nothing.
            let written = destination.filter(|path| !path.ends_with('/'));
            facts.push(Fact::Download(Download {
                at: At::new(file, stage, instruction.line),
                name: named(&url, written),
                version: url_version(&url),
                url,
                checked: checks,
                checksum: checksum.clone(),
                via: if checks { "ADD --checksum" } else { "ADD" }.into(),
            }));
        }
    }
    facts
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
}
