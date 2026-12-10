//! The commands of a `cmd /c` prepare step's script.

/// A `cmd /c` script's commands, split at its operators (`&&`, `||`, `&`, `|`) outside double quotes, each its words
/// with their quotes removed and backslashes kept. A `set NAME=value` is two words, `set` and its assignment as cmd
/// reads it: the rest of the command, trailing spaces included, or what a quoted `set "NAME=value"` encloses. None
/// when it escapes, expands or redirects (`^`, `%`, `!`, `<`, `>`, parentheses), or leaves a quote open.
pub(super) fn commands(script: &str) -> Option<Vec<Vec<String>>> {
    if script.contains(['^', '%', '!', '<', '>', '(', ')']) {
        return None;
    }
    let mut segments = vec![String::new()];
    let mut quoted = false;
    for character in script.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                segments.last_mut()?.push(character);
            }
            '&' | '|' if !quoted => segments.push(String::new()),
            character => segments.last_mut()?.push(character),
        }
    }
    if quoted {
        return None;
    }
    Some(
        segments
            .iter()
            .map(|segment| assignment(segment).unwrap_or_else(|| words(segment)))
            .filter(|command| !command.is_empty())
            .collect(),
    )
}

/// A `set NAME=value` command as cmd reads it: `set` and the assignment. None for another command, or a `set` with a
/// switch (`/a`, `/p`) or no assignment.
fn assignment(segment: &str) -> Option<Vec<String>> {
    let segment = segment.trim_start();
    let (keyword, rest) = segment.split_at_checked(3)?;
    if !keyword.eq_ignore_ascii_case("set") || !rest.starts_with(char::is_whitespace) {
        return None;
    }
    let rest = rest.trim_start();
    let assigned = match rest.strip_prefix('"') {
        Some(quoted) => &quoted[..quoted.rfind('"')?],
        None => rest,
    };
    (!assigned.starts_with('/') && assigned.contains('=')).then(|| vec![keyword.to_owned(), assigned.to_owned()])
}

/// A command's words, split at whitespace outside double quotes, with the quotes removed.
fn words(segment: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word: Option<String> = None;
    let mut quoted = false;
    for character in segment.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_with(String::new);
            }
            character if character.is_whitespace() && !quoted => words.extend(word.take()),
            character => word.get_or_insert_with(String::new).push(character),
        }
    }
    words.extend(word);
    words
}
