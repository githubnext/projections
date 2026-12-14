//! The section of the configuration a read's receiver is (`receiver`): `configuration.GetSection("Auth")["Authority"]`
//! reads `Auth:Authority`.

use super::literal_argument;

/// Calls that give a section of the configuration (`configuration.GetSection("Auth")`), whose reads are of keys under it.
pub(super) const SECTION_CALLS: [&str; 2] = ["GetSection", "GetRequiredSection"];
/// The separator between a configuration section and a key under it.
pub(super) const SECTION_SEPARATOR: &str = ":";
/// How many sections and local variables a read's receiver is followed back through, at most.
pub(super) const RECEIVER_DEPTH: usize = 8;

/// What a read's receiver is: the configuration itself (or what this can't tell from it), a section of it by its
/// path, or a section whose path is computed.
#[derive(Debug, PartialEq)]
pub(super) enum Receiver {
    Root,
    Section(String),
    Unresolved,
}

/// The receiver that ends at `end`: a section call (`….GetSection("Auth")`, under its own receiver's path), a local
/// variable assigned one in the file (`var auth = configuration.GetSection("Auth");`), or else the configuration
/// itself. A section call whose argument isn't a literal is `Unresolved`.
pub(super) fn receiver(text: &str, code: &str, end: usize, depth: usize) -> Receiver {
    let before = code[..end].trim_end();
    if depth == 0 {
        return Receiver::Root;
    }
    if before.ends_with(')') {
        let Some(open) = opening(before) else {
            return Receiver::Root;
        };
        let name_end = code[..open].trim_end().len();
        let Some(call) = SECTION_CALLS.iter().find(|call| code[..name_end].ends_with(**call)) else {
            return Receiver::Root;
        };
        let Some((section, _)) = literal_argument(text, code, open + 1, ')') else {
            return Receiver::Unresolved;
        };
        let call_start = name_end - call.len();
        let outer = code[..call_start].trim_end();
        let parent = outer.strip_suffix('.').map_or(Receiver::Root, |receiver_end| {
            receiver(text, code, receiver_end.trim_end().len(), depth - 1)
        });
        return match parent {
            Receiver::Root => Receiver::Section(section),
            Receiver::Section(path) => Receiver::Section(format!("{path}{SECTION_SEPARATOR}{section}")),
            Receiver::Unresolved => Receiver::Unresolved,
        };
    }
    // Past the last character that can't be in a name, whatever its width in bytes.
    let name_start = before
        .char_indices()
        .rev()
        .find(|(_, character)| !(character.is_alphanumeric() || *character == '_'))
        .map_or(0, |(index, character)| index + character.len_utf8());
    let name = &before[name_start..];
    // A member (`builder.Configuration`) or nothing named is taken as the configuration itself.
    if name.is_empty() || code[..name_start].trim_end().ends_with('.') {
        return Receiver::Root;
    }
    match assigned(code, name) {
        Assignment::None => Receiver::Root,
        Assignment::One(value_end) => receiver(text, code, value_end, depth - 1),
        // Assigned more than once in the file (two methods' `var auth = …`): which one a read uses isn't known here.
        Assignment::Many => Receiver::Unresolved,
    }
}

/// What a file assigns a local variable (`assigned`).
pub(super) enum Assignment {
    None,
    /// Where the one value assigned ends.
    One(usize),
    Many,
}

/// Where the value assigned to the local variable `name` ends (`var name = …;`), when the file assigns it once.
pub(super) fn assigned(code: &str, name: &str) -> Assignment {
    match assignments(code, name).as_slice() {
        [] => Assignment::None,
        [one] => Assignment::One(*one),
        _ => Assignment::Many,
    }
}

/// Where each value the file assigns to the local variable `name` ends (`var name = …;`).
pub(super) fn assignments(code: &str, name: &str) -> Vec<usize> {
    let mut found = Vec::new();
    for (at, _) in code.match_indices(name) {
        let preceded = code[..at]
            .chars()
            .next_back()
            .is_some_and(|character| character.is_alphanumeric() || character == '_');
        let rest = &code[at + name.len()..];
        let operator = rest.trim_start();
        if preceded || !operator.starts_with('=') || operator.starts_with("==") || operator.starts_with("=>") {
            continue;
        }
        let value = at + name.len() + (rest.len() - operator.len()) + 1;
        if let Some(close) = code[value..].find(';') {
            found.push(value + close);
        }
    }
    found
}

/// The index of the `(` that the `)` ending `before` closes.
pub(super) fn opening(before: &str) -> Option<usize> {
    let mut depth = 0usize;
    for (index, character) in before.char_indices().rev() {
        match character {
            ')' => depth += 1,
            '(' => {
                depth -= 1;
                if depth == 0 {
                    return Some(index);
                }
            }
            _ => {}
        }
    }
    None
}
