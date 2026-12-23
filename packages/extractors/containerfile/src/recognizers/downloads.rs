//! Downloads: `curl` and `wget` checked with a checksum tool in the same `RUN`, and `ADD` of a URL.

use super::instructions;
use crate::image::{At, Download, Fact};
use crate::model::{Containerfile, ShellCommand};
use projections_extractor_sdk::redaction::template_url_without_credentials;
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

/// `url` as a download keeps it: without credentials (`https://${TOKEN}@host`, `https://user:password@host`), query or
/// fragment, where signed URLs and tokens go (`?token=…`, `?X-Amz-Signature=…`), so the extraction never holds one.
pub fn shown_url(url: &str) -> String {
    let url = template_url_without_credentials(url);
    url.split(['?', '#']).next().unwrap_or(&url).to_owned()
}

fn is_url(word: &str) -> bool {
    word.starts_with("https://") || word.starts_with("http://")
}

/// The short options of `curl` and of `wget` whose value is the next word (`-x http://proxy:3128`).
const CURL_SHORT: &str = "AbcCdDeEFHKmoPQrTuUwxXyYzt";
const WGET_SHORT: &str = "aABDeiIloOPQRtTUwX";

/// The long options of `curl` and `wget` whose value, when not after `=`, is the next word and isn't what they download.
const LONG: [&str; 22] = [
    "--proxy",
    "--preproxy",
    "--referer",
    "--header",
    "--proxy-header",
    "--output",
    "--output-document",
    "--user",
    "--proxy-user",
    "--data",
    "--data-raw",
    "--data-binary",
    "--form",
    "--user-agent",
    "--cacert",
    "--cookie",
    "--config",
    "--write-out",
    "--base",
    "--input-file",
    "--execute",
    "--directory-prefix",
];

/// Whether `word`, an argument of `program`, is an option whose value is the next word.
fn takes_value(program: &str, word: &str) -> bool {
    if word.starts_with("--") {
        return LONG.contains(&word);
    }
    let shorts = if program == "curl" { CURL_SHORT } else { WGET_SHORT };
    // In a cluster (`-fsSLx`), only the last option may take a value.
    word.strip_prefix('-')
        .and_then(|cluster| cluster.chars().last())
        .is_some_and(|last| shorts.contains(last))
}

/// The URL `program` downloads from `arguments`: the first that is one and isn't an option's value (a proxy, a
/// referer), or the value of `--url`.
fn first_url(program: &str, arguments: &[String]) -> Option<String> {
    let mut words = arguments.iter();
    while let Some(word) = words.next() {
        if word == "--url" {
            return words.next().filter(|value| is_url(value)).cloned();
        }
        if takes_value(program, word) {
            words.next();
        } else if is_url(word) {
            return Some(word.clone());
        }
    }
    None
}

/// The URL `command` downloads with `curl` or `wget`, and the file it writes, if it is one.
fn fetch(command: &ShellCommand) -> Option<(String, String)> {
    let program = command.program()?;
    if program != "curl" && program != "wget" {
        return None;
    }
    let arguments = command.arguments();
    let url = first_url(program, arguments)?;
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
                        url: shown_url(&url),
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
                url: shown_url(url),
                version: url_version(url),
                checked: checksum.is_some(),
                checksum: checksum.clone(),
                via: if checksum.is_some() { "ADD --checksum" } else { "ADD" }.into(),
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
    fn shown_urls_keep_no_credentials_query_or_fragment() {
        assert_eq!(
            shown_url("https://${GH_TOKEN}@example.com/v1.2/tool.tgz"),
            "https://example.com/v1.2/tool.tgz"
        );
        assert_eq!(
            shown_url("https://user:secret@example.com/tool.tgz"),
            "https://example.com/tool.tgz"
        );
        assert_eq!(
            shown_url("https://example.com/tool.tgz?token=secret&X-Amz-Signature=abc#part"),
            "https://example.com/tool.tgz"
        );
        assert_eq!(shown_url("https://example.com/tool.tgz"), "https://example.com/tool.tgz");
    }

    #[test]
    fn an_option_value_is_not_the_url() {
        let words = |text: &str| text.split(' ').map(String::from).collect::<Vec<_>>();
        let url = "https://example.com/tool.tgz";
        assert_eq!(
            first_url("curl", &words(&format!("-x http://proxy:3128 -fsSLO {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(
            first_url("curl", &words(&format!("-fsSLx http://proxy:3128 {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(
            first_url("curl", &words(&format!("--proxy http://proxy:3128 --url {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(
            first_url("wget", &words(&format!("--referer https://example.com/ -q {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(first_url("curl", &words("-x http://proxy:3128")), None);
    }

    #[test]
    fn url_versions_come_from_the_path() {
        assert_eq!(url_version("https://example.com/dist/v1.2.3/tool.tgz").as_deref(), Some("1.2.3"));
        assert_eq!(url_version("https://cdn2.example.com/tool.tgz"), None);
    }
}
