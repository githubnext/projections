//! Package installs: `apt-get install` / `apt install` and `apk add`, pinned to a version or not.

use super::instructions;
use crate::image::{At, Fact, Package};
use crate::model::Containerfile;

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
        // A package file named by URL is shown as its URL, without credentials or query.
        if word.contains("://") {
            packages.push((super::urls::shown_url(word), None));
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
        &[
            "-o",
            "--option",
            "-t",
            "--target-release",
            "--default-release",
            "-c",
            "--config-file",
        ],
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
        &[
            "-t",
            "--virtual",
            "-X",
            "--repository",
            "-p",
            "--root",
            "--keys-dir",
            "--repositories-file",
            "--cache-dir",
            "--arch",
        ],
        &['=', '~', '<', '>'],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn option_values_are_not_packages() {
        let file = crate::parse(
            "Dockerfile",
            "FROM debian:12\nRUN apt-get install -y --default-release bookworm-backports -c apt.conf curl\nRUN apk add --root sysroot --arch x86_64 jq\n",
        )
        .unwrap();
        let names = |facts: Vec<Fact>| -> Vec<String> {
            facts
                .into_iter()
                .filter_map(|fact| match fact {
                    Fact::Package(package) => Some(package.name),
                    _ => None,
                })
                .collect()
        };
        assert_eq!(names(apt_packages(&file)), ["curl"]);
        assert_eq!(names(apk_packages(&file)), ["jq"]);
    }
}
