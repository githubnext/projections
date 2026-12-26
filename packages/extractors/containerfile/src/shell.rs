//! A `RUN`'s shell text, read with `brush-parser` into the simple commands it runs: `&&`, `||`, `;`, pipes, braces
//! and subshells are followed, and compound commands that branch or loop (`if`, `for`, `case`, `while`) are not.

use crate::model::{ShellCommand, ShellPipeline};
use brush_parser::ast::{Command, CommandPrefixOrSuffixItem, CompoundCommand, CompoundList};
use brush_parser::{ParserOptions, parse_tokens, tokenize_str};

/// How deep brackets may nest in a `RUN` before it is skipped unread: the shell parser recurses on each level, so a
/// deeper one could exhaust the stack.
pub const MAX_NESTING: usize = 64;

/// How long a `RUN`'s script may be, in bytes, before it is skipped unread, so the shell parser is never given more.
pub const MAX_SCRIPT: usize = 64 * 1024;

/// The pipelines `script` runs, in order, with each word unquoted and expanded by `expand`; or why it couldn't be read,
/// which never quotes it.
pub(crate) fn pipelines(script: &str, expand: &dyn Fn(&str) -> String) -> Result<Vec<ShellPipeline>, &'static str> {
    if script.len() > MAX_SCRIPT {
        return Err("whose script is longer than the shell parser is given");
    }
    if nesting(script) > MAX_NESTING {
        return Err("whose brackets nest deeper than the shell parser reads");
    }
    // The parser's error quotes the script, which may hold a secret: only the line is named.
    let unreadable = "which the shell parser can't read";
    let tokens = tokenize_str(script).map_err(|_| unreadable)?;
    let program = parse_tokens(&tokens, &ParserOptions::default()).map_err(|_| unreadable)?;
    let mut pipelines = vec![];
    let mut subshells = 0;
    for list in &program.complete_commands {
        read_list(list, expand, &mut pipelines, (0, &mut subshells));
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

/// Adds the pipelines of `list` to `into`, as run in subshell `subshell.0` (0 for the `RUN`'s own shell); `subshell.1`
/// counts the subshells started so far.
fn read_list(list: &CompoundList, expand: &dyn Fn(&str) -> String, into: &mut Vec<ShellPipeline>, subshell: (usize, &mut usize)) {
    let (current, count) = subshell;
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
                            words.extend(fields(&name.value, expand));
                        }
                        for item in simple.suffix.iter().flat_map(|suffix| &suffix.0) {
                            // After the program, `name=value` (`apk add curl=8.9.1-r0`) is an argument like any other.
                            if let CommandPrefixOrSuffixItem::Word(word) | CommandPrefixOrSuffixItem::AssignmentWord(_, word) = item {
                                words.extend(fields(&word.value, expand));
                            }
                        }
                        if !words.is_empty() {
                            commands.push(ShellCommand { words });
                        }
                    }
                    Command::Compound(CompoundCommand::BraceGroup(group), _) => {
                        read_list(&group.list, expand, into, (current, &mut *count));
                    }
                    Command::Compound(CompoundCommand::Subshell(subshell), _) => {
                        *count += 1;
                        let number = *count;
                        read_list(&subshell.list, expand, into, (number, &mut *count));
                    }
                    // Branches and loops run their commands conditionally or repeatedly: not read.
                    Command::Compound(..) | Command::Function(_) => {}
                }
            }
            if !commands.is_empty() {
                into.push(ShellPipeline {
                    commands,
                    subshell: current,
                });
            }
        }
    }
}

/// The fields `raw`, a shell word as written, gives the command, as the shell gives them: quotes and escapes removed,
/// variables expanded by `expand` outside single quotes, and what an unquoted expansion gives split at whitespace
/// (`apk add $DEPS` installs each of `DEPS`). An unquoted expansion that gives nothing gives no field.
fn fields(raw: &str, expand: &dyn Fn(&str) -> String) -> Vec<String> {
    split_fields(raw, expand, true)
}

/// The value `raw`, an `ARG` or `ENV` value as written, gives: quotes and escapes removed and variables expanded by
/// `expand` outside single quotes, as the builder reads it, without splitting it.
pub(crate) fn value(raw: &str, expand: &dyn Fn(&str) -> String) -> String {
    split_fields(raw, expand, false).concat()
}

/// [`fields`], split at the whitespace unquoted expansions give when `split`.
fn split_fields(raw: &str, expand: &dyn Fn(&str) -> String, split: bool) -> Vec<String> {
    let mut fields = vec![];
    let mut field = String::new();
    // Whether `field` is a field even if empty: something quoted or literal is in it.
    let mut kept = false;
    let mut plain = String::new();
    let mut chars = raw.chars().peekable();
    // Expands the unquoted text so far into `field`, splitting it at whitespace.
    let flush = |plain: &mut String, field: &mut String, kept: &mut bool, fields: &mut Vec<String>| {
        if plain.is_empty() {
            return;
        }
        let expanded = expand(plain);
        plain.clear();
        let separator = |c: char| split && c.is_whitespace();
        let mut parts = expanded.split(separator).peekable();
        while let Some(part) = parts.next() {
            field.push_str(part);
            *kept |= !part.is_empty();
            if parts.peek().is_some() && *kept {
                fields.push(std::mem::take(field));
                *kept = false;
            }
        }
    };
    while let Some(c) = chars.next() {
        match c {
            '\'' => {
                flush(&mut plain, &mut field, &mut kept, &mut fields);
                field.extend(chars.by_ref().take_while(|&c| c != '\''));
                kept = true;
            }
            '"' => {
                flush(&mut plain, &mut field, &mut kept, &mut fields);
                let mut quoted = String::new();
                while let Some(c) = chars.next() {
                    match c {
                        '"' => break,
                        '\\' if matches!(chars.peek(), Some('$' | '`' | '"' | '\\')) => {
                            field.push_str(&expand(&std::mem::take(&mut quoted)));
                            field.extend(chars.next());
                        }
                        c => quoted.push(c),
                    }
                }
                field.push_str(&expand(&quoted));
                kept = true;
            }
            '\\' => {
                flush(&mut plain, &mut field, &mut kept, &mut fields);
                field.extend(chars.next());
                kept = true;
            }
            c => plain.push(c),
        }
    }
    flush(&mut plain, &mut field, &mut kept, &mut fields);
    if kept {
        fields.push(field);
    }
    fields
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
    fn unquoted_expansions_split_and_single_quotes_expand_nothing() {
        let expand = |word: &str| word.replace("$DEPS", "curl  git").replace("$NONE", "");
        let fields = |raw: &str| fields(raw, &expand);
        assert_eq!(fields("$DEPS"), ["curl", "git"]);
        assert_eq!(fields("\"$DEPS\""), ["curl  git"]);
        assert_eq!(fields("'$DEPS'"), ["$DEPS"]);
        assert_eq!(fields("a$DEPS"), ["acurl", "git"]);
        assert_eq!(fields("\\$DEPS"), ["$DEPS"]);
        assert!(fields("$NONE").is_empty());
        assert_eq!(fields("\"\""), [""]);
        assert_eq!(value("'$DEPS' $DEPS", &expand), "$DEPS curl  git");
        assert_eq!(
            words("apk add $DEPS 'x'"),
            [vec!["apk", "add", "$DEPS", "x"]],
            "words() expands nothing"
        );
    }

    #[test]
    fn quotes_and_escapes_are_removed() {
        assert_eq!(unquote(r#""a b"'c'\d"#), "a bcd");
    }
}
