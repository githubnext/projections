//! The commands of a prepare step, a shell script's too.

use super::basename;

/// A step's commands: its own, or a `sh -c` script's, split at `&&`, `||`, `;`, `&`, `|` and unquoted newlines; None for
/// a script this can't read.
pub(in crate::explore) fn commands(run: &[String]) -> Option<Vec<Vec<String>>> {
    let shell = |program: &str| matches!(basename(program), "sh" | "bash" | "zsh");
    let [program, flag, script, ..] = run else {
        return (!run.is_empty()).then(|| vec![run.to_vec()]);
    };
    if !(shell(program) && flag.starts_with('-') && !flag.starts_with("--") && flag.contains('c')) {
        return Some(vec![run.to_vec()]);
    }
    let mut commands = vec![Vec::new()];
    for (word, operator) in shell_words(script)? {
        if operator {
            commands.push(Vec::new());
        } else if let Some(command) = commands.last_mut() {
            command.push(word);
        }
    }
    commands.retain(|command| !command.is_empty());
    Some(commands)
}

/// A shell script's words, unquoted, each flagged when it is an operator (`&&`, `||`, `;`, `&`, `|`); None when it
/// expands, substitutes or redirects (`$`, a backtick, `<`, `>`, parentheses), or leaves a quote open.
fn shell_words(script: &str) -> Option<Vec<(String, bool)>> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut characters = script.chars().peekable();
    while let Some(character) = characters.next() {
        match character {
            '\'' => {
                let text = word.get_or_insert_with(String::new);
                loop {
                    match characters.next()? {
                        '\'' => break,
                        other => text.push(other),
                    }
                }
            }
            '"' => {
                let text = word.get_or_insert_with(String::new);
                loop {
                    match characters.next()? {
                        '"' => break,
                        '$' | '`' => return None,
                        '\\' => text.push(characters.next()?),
                        other => text.push(other),
                    }
                }
            }
            // A backslash before a newline continues the line.
            '\\' => match characters.next()? {
                '\n' => {}
                escaped => word.get_or_insert_with(String::new).push(escaped),
            },
            '$' | '`' | '<' | '>' | '(' | ')' => return None,
            '&' | '|' | ';' => {
                if let Some(done) = word.take() {
                    words.push((done, false));
                }
                if matches!(character, '&' | '|') && characters.peek() == Some(&character) {
                    characters.next();
                }
                words.push((character.to_string(), true));
            }
            // An unquoted newline ends a command, as `;` does.
            '\n' => {
                if let Some(done) = word.take() {
                    words.push((done, false));
                }
                words.push((";".to_owned(), true));
            }
            character if character.is_whitespace() => {
                if let Some(done) = word.take() {
                    words.push((done, false));
                }
            }
            other => word.get_or_insert_with(String::new).push(other),
        }
    }
    words.extend(word.map(|done| (done, false)));
    Some(words)
}
