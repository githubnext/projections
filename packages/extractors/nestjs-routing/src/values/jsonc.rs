//! tsconfig files' JSON, which allows comments and trailing commas.

use serde_json::Value;

/// `text` parsed as a tsconfig is: JSON with comments and trailing commas.
pub(super) fn jsonc(text: &str) -> Option<Value> {
    let text = text.strip_prefix('\u{feff}').unwrap_or(text);
    let mut plain: Vec<char> = Vec::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    let mut string = false;
    while let Some(character) = characters.next() {
        if string {
            plain.push(character);
            match character {
                '\\' => plain.extend(characters.next()),
                '"' => string = false,
                _ => {}
            }
            continue;
        }
        match (character, characters.peek()) {
            ('/', Some('/')) => while characters.next_if(|next| *next != '\n').is_some() {},
            ('/', Some('*')) => {
                characters.next();
                let mut previous = ' ';
                for next in characters.by_ref() {
                    if previous == '*' && next == '/' {
                        break;
                    }
                    previous = next;
                }
            }
            _ => {
                string = character == '"';
                plain.push(character);
            }
        }
    }
    // A comma before a closing bracket, past any whitespace, is a trailing comma.
    let mut json = String::with_capacity(plain.len());
    let mut string = false;
    let mut escaped = false;
    for (index, character) in plain.iter().enumerate() {
        if string {
            string = escaped || *character != '"';
            escaped = !escaped && *character == '\\';
        } else if *character == '"' {
            string = true;
        } else if *character == ',' {
            let next = plain[index + 1..].iter().find(|next| !next.is_whitespace());
            if matches!(next, Some('}' | ']')) {
                continue;
            }
        }
        json.push(*character);
    }
    serde_json::from_str(&json).ok()
}
