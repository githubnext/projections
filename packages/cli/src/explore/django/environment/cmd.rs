//! The commands of a `cmd /c` prepare step's script.

/// A `cmd /c` script's commands, split at its operators (`&&`, `||`, `&`, `|`) outside double quotes, each its words
/// with their quotes removed and backslashes kept. None when it escapes, expands or redirects (`^`, `%`, `!`, `<`, `>`,
/// parentheses), or leaves a quote open.
pub(super) fn commands(script: &str) -> Option<Vec<Vec<String>>> {
    let mut commands = vec![Vec::new()];
    let mut word: Option<String> = None;
    let mut quoted = false;
    for character in script.chars() {
        match character {
            '"' => {
                quoted = !quoted;
                word.get_or_insert_with(String::new);
            }
            '^' | '%' | '!' | '<' | '>' | '(' | ')' => return None,
            '&' | '|' if !quoted => {
                if let Some(done) = word.take() {
                    commands.last_mut()?.push(done);
                }
                commands.push(Vec::new());
            }
            character if character.is_whitespace() && !quoted => {
                if let Some(done) = word.take() {
                    commands.last_mut()?.push(done);
                }
            }
            character => word.get_or_insert_with(String::new).push(character),
        }
    }
    if quoted {
        return None;
    }
    if let Some(done) = word {
        commands.last_mut()?.push(done);
    }
    commands.retain(|command| !command.is_empty());
    Some(commands)
}
