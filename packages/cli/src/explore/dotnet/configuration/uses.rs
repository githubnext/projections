//! Typed evidence that a configuration value is an address: it is passed to `new Uri(…)`, directly or through the local
//! variable it is assigned to. A read with that evidence is read as a `Uri` (its placeholder one `new Uri` accepts);
//! a key's name is never taken for evidence.

/// The type a value passed to `new Uri(…)` is read as, as `GetValue<Uri>` reads it.
pub(super) const URI_TYPE: &str = "Uri";

/// Where a C# statement starts, at the latest.
const STATEMENT_BOUNDARIES: [char; 3] = [';', '{', '}'];

/// Whether the read starting at `at` in `code` (comments and literals blanked) is passed to `new Uri(…)`: inside the
/// call's parentheses, or assigned to a local (`var identity = …;`) that the file passes to it.
pub(super) fn passed_to_uri(code: &str, at: usize) -> bool {
    let start = code[..at].rfind(STATEMENT_BOUNDARIES).map_or(0, |boundary| boundary + 1);
    inside_uri(code, start, at) || assigned_name(&code[start..at]).is_some_and(|name| name_passed_to_uri(code, name))
}

/// Whether `at` lies inside the parentheses of a `new Uri(` that opens after `start`.
fn inside_uri(code: &str, start: usize, at: usize) -> bool {
    code[start..at].char_indices().any(|(offset, character)| {
        let open = start + offset;
        character == '(' && opens_uri(code, open) && still_open(&code[open + 1..at])
    })
}

/// Whether `between` leaves the parenthesis before it open: no more `)` than `(` at any point.
fn still_open(between: &str) -> bool {
    let mut depth = 0i32;
    for character in between.chars() {
        match character {
            '(' => depth += 1,
            ')' => depth -= 1,
            _ => {}
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

/// Whether the `(` at `open` opens `new Uri(`, the type written bare or qualified (`System.Uri`, `global::System.Uri`).
fn opens_uri(code: &str, open: usize) -> bool {
    let callee = code[..open].trim_end();
    let Some(before) = callee.strip_suffix(URI_TYPE) else {
        return false;
    };
    // `Uri` itself, not the end of another name (`MyUri`).
    if before
        .chars()
        .next_back()
        .is_some_and(|character| character.is_alphanumeric() || character == '_')
    {
        return false;
    }
    let qualified = before.trim_end_matches(|character: char| character.is_alphanumeric() || matches!(character, '_' | '.' | ':'));
    let new = qualified.trim_end();
    new.ends_with("new")
        && !new[..new.len() - 3]
            .chars()
            .next_back()
            .is_some_and(|character| character.is_alphanumeric() || character == '_')
}

/// The local a statement's start assigns (`var identity = `, `string? identity = `), when it is a declaration.
fn assigned_name(statement: &str) -> Option<&str> {
    let equals = statement.find('=')?;
    if statement[equals + 1..].starts_with('=') {
        return None;
    }
    let left = statement[..equals].trim_end();
    let name_start = left
        .char_indices()
        .rev()
        .find(|(_, character)| !(character.is_alphanumeric() || *character == '_'))
        .map_or(0, |(index, character)| index + character.len_utf8());
    let name = &left[name_start..];
    // A declaration names a type before the local; a bare assignment (`x = …`) could be to anything.
    let declared = !left[..name_start].trim().is_empty();
    (declared && !name.is_empty()).then_some(name)
}

/// Whether the file passes the local `name` to `new Uri(…)`, as the call's first argument, when it assigns `name` only
/// once: a name two scopes each declare (two methods' own `value`) can't be told apart, so it is no evidence.
fn name_passed_to_uri(code: &str, name: &str) -> bool {
    let word = |character: char| character.is_alphanumeric() || character == '_';
    let uses: Vec<usize> = code
        .match_indices(name)
        .map(|(at, _)| at)
        .filter(|&at| !code[..at].chars().next_back().is_some_and(word) && !code[at + name.len()..].chars().next().is_some_and(word))
        .collect();
    let assigned = |at: usize| {
        let after = code[at + name.len()..].trim_start();
        after.starts_with('=') && !after.starts_with("==") && !after.starts_with("=>")
    };
    if uses.iter().filter(|&&at| assigned(at)).count() != 1 {
        return false;
    }
    uses.iter().any(|&at| {
        let before = code[..at].trim_end();
        let after = code[at + name.len()..].trim_start();
        before.ends_with('(') && opens_uri(code, before.len() - 1) && (after.starts_with(')') || after.starts_with(','))
    })
}
