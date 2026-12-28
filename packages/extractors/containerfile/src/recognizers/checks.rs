//! Checksum checks: what a `sha256sum -c` (or `sha512sum`, `shasum`) checks, and which checksums are shown. Only a
//! hexadecimal sum or a variable left unexpanded is shown, so no other text of the file reaches the extraction.

use crate::model::ShellCommand;

/// The checksum `command` checks, if it checks one (`sha256sum -c`), with what its input states: the expected checksum
/// and file, when an `echo` or `printf` before it in the pipeline states them.
pub(super) fn check(command: &ShellCommand, before: Option<&ShellCommand>) -> Option<(Option<String>, Option<String>)> {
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
/// (`${TOOL_SHA256}`). Anything else an `echo` states isn't kept.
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
pub(super) fn add_checksum(flag: &str) -> Option<String> {
    let well_formed = match flag.split_once(':') {
        Some((algorithm, sum)) => algorithm.chars().all(|c| c.is_ascii_alphanumeric()) && is_checksum(sum),
        None => is_checksum(flag),
    };
    well_formed.then(|| flag.to_owned())
}
