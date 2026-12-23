//! A `RUN`'s shell text, read with `brush-parser` into the simple commands it runs: `&&`, `||`, `;`, pipes, braces
//! and subshells are followed, and compound commands that branch or loop (`if`, `for`, `case`, `while`) are not.

use crate::model::{ShellCommand, ShellPipeline};
use brush_parser::ast::{Command, CommandPrefixOrSuffixItem, CompoundCommand, CompoundList};
use brush_parser::{ParserOptions, parse_tokens, tokenize_str};

/// How deep brackets may nest in a `RUN` before it is skipped unread: the shell parser recurses on each level, so a
/// deeper one could exhaust the stack.
pub const MAX_NESTING: usize = 64;

/// The pipelines `script` runs, in order, with each word unquoted and expanded by `expand`; or why it couldn't be read,
/// which never quotes it.
pub(crate) fn pipelines(script: &str, expand: &dyn Fn(&str) -> String) -> Result<Vec<ShellPipeline>, &'static str> {
    if nesting(script) > MAX_NESTING {
        return Err("whose brackets nest deeper than the shell parser reads");
    }
    // The parser's error quotes the script, which may hold a secret: only the line is named.
    let unreadable = "which the shell parser can't read";
    let tokens = tokenize_str(script).map_err(|_| unreadable)?;
    let program = parse_tokens(&tokens, &ParserOptions::default()).map_err(|_| unreadable)?;
    let mut pipelines = vec![];
    for list in &program.complete_commands {
        read_list(list, expand, &mut pipelines);
    }
    Ok(pipelines)
}

/// The deepest `script`'s parentheses and braces nest, counted before the shell parser reads it.
fn nesting(script: &str) -> usize {
    let (mut depth, mut deepest) = (0usize, 0usize);
    for c in script.chars() {
        match c {
            '(' | '{' => {
                depth += 1;
                deepest = deepest.max(depth);
            }
            ')' | '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    deepest
}

/// Adds the pipelines of `list` to `into`.
fn read_list(list: &CompoundList, expand: &dyn Fn(&str) -> String, into: &mut Vec<ShellPipeline>) {
    for item in &list.0 {
        for (_, pipeline) in item.0.iter() {
            let mut commands = vec![];
            for command in &pipeline.seq {
                match command {
                    Command::Simple(simple) => {
                        // The prefix holds assignments (`DEBIAN_FRONTEND=noninteractive apt-get …`) and redirections,
                        // not words, so it isn't read.
                        let mut words = vec![];
                        if let Some(name) = &simple.word_or_name {
                            words.push(expand(&unquote(&name.value)));
                        }
                        for item in simple.suffix.iter().flat_map(|suffix| &suffix.0) {
                            // After the program, `name=value` (`apk add curl=8.9.1-r0`) is an argument like any other.
                            if let CommandPrefixOrSuffixItem::Word(word) | CommandPrefixOrSuffixItem::AssignmentWord(_, word) = item {
                                words.push(expand(&unquote(&word.value)));
                            }
                        }
                        if !words.is_empty() {
                            commands.push(ShellCommand { words });
                        }
                    }
                    Command::Compound(CompoundCommand::BraceGroup(group), _) => read_list(&group.list, expand, into),
                    Command::Compound(CompoundCommand::Subshell(subshell), _) => read_list(&subshell.list, expand, into),
                    // Branches and loops run their commands conditionally or repeatedly: not read.
                    Command::Compound(..) | Command::Function(_) => {}
                }
            }
            if !commands.is_empty() {
                into.push(ShellPipeline { commands });
            }
        }
    }
}

/// `raw`, a shell word as written, without its quotes and backslash escapes. A `$` stays, so the caller expands it.
pub(crate) fn unquote(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut chars = raw.chars();
    let mut double = false;
    while let Some(c) = chars.next() {
        match c {
            '\'' if !double => out.extend(chars.by_ref().take_while(|&c| c != '\'')),
            '"' => double = !double,
            '\\' => {
                if let Some(next) = chars.next() {
                    out.push(next);
                }
            }
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn words(script: &str) -> Vec<Vec<String>> {
        pipelines(script, &|word| word.to_owned())
            .unwrap()
            .into_iter()
            .flat_map(|pipeline| pipeline.commands)
            .map(|command| command.words)
            .collect()
    }

    #[test]
    fn lists_pipes_braces_and_subshells_are_followed() {
        let script = "set -eux; curl -fsSLo a.tgz \"https://example.com/a.tgz\" && echo 'abc  a.tgz' | sha256sum -c - \
                      && { tar -xzf a.tgz; } && (cd /opt && make)";
        assert_eq!(
            words(script),
            [
                vec!["set", "-eux"],
                vec!["curl", "-fsSLo", "a.tgz", "https://example.com/a.tgz"],
                vec!["echo", "abc  a.tgz"],
                vec!["sha256sum", "-c", "-"],
                vec!["tar", "-xzf", "a.tgz"],
                vec!["cd", "/opt"],
                vec!["make"],
            ]
        );
    }

    #[test]
    fn assignments_and_redirections_are_not_words() {
        assert_eq!(
            words("DEBIAN_FRONTEND=noninteractive apt-get install -y curl > /dev/null 2>&1"),
            [vec!["apt-get", "install", "-y", "curl"]]
        );
    }

    #[test]
    fn branches_and_loops_are_not_read() {
        assert_eq!(
            words("if true; then curl https://example.com; fi; echo done"),
            [vec!["echo", "done"]]
        );
    }

    #[test]
    fn a_script_nested_too_deep_is_not_parsed() {
        let deep = format!("{}true{}", "(".repeat(5000), ")".repeat(5000));
        assert_eq!(
            pipelines(&deep, &|word| word.to_owned()).unwrap_err(),
            "whose brackets nest deeper than the shell parser reads"
        );
        let shallow = format!("{}true{}", "( ".repeat(MAX_NESTING), " )".repeat(MAX_NESTING));
        assert_eq!(words(&shallow), [vec!["true"]]);
    }

    #[test]
    fn quotes_and_escapes_are_removed() {
        assert_eq!(unquote(r#""a b"'c'\d"#), "a bcd");
    }
}
