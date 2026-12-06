//! Everything but strings: comments, character literals, identifiers, numbers and operators.

use super::Kind;

const OPERATORS: [&str; 17] = [
    "??=", "=>", "==", "!=", "<=", ">=", "&&", "||", "??", "?.", "::", "+=", "-=", "*=", "/=", "++", "--",
];

/// The index of the newline ending the line `index` is on, or the end.
pub(super) fn line_end(chars: &[char], index: usize) -> usize {
    chars[index..]
        .iter()
        .position(|c| *c == '\n')
        .map_or(chars.len(), |offset| index + offset)
}

/// When a comment starts at `index`: the index after it and the newlines it spans.
pub(super) fn comment(chars: &[char], index: usize) -> Option<(usize, usize)> {
    if chars[index] != '/' {
        return None;
    }
    match chars.get(index + 1) {
        Some('/') => Some((line_end(chars, index), 0)),
        Some('*') => {
            let body = index + 2;
            let close = (body..chars.len()).find(|at| chars[*at] == '*' && chars.get(at + 1) == Some(&'/'));
            let end = close.map_or(chars.len(), |close| close + 2);
            let lines = chars[index..end].iter().filter(|c| **c == '\n').count();
            Some((end, lines))
        }
        _ => None,
    }
}

/// When a string starts at `index`: its opening quote, how many `$` and whether `@` precede it.
pub(super) fn string_prefix(chars: &[char], index: usize) -> Option<(usize, usize, bool)> {
    let prefix = chars[index..].iter().take_while(|c| **c == '$' || **c == '@').count();
    let quote = index + prefix;
    if chars.get(quote) != Some(&'"') {
        return None;
    }
    let marks = &chars[index..quote];
    Some((quote, marks.iter().filter(|c| **c == '$').count(), marks.contains(&'@')))
}

/// The character literal, identifier, number or operator at `index`: its kind, text and the index after it.
pub(super) fn word(chars: &[char], index: usize) -> (Kind, String, usize) {
    let character = chars[index];
    let text = |end: usize| chars[index..end].iter().collect::<String>();
    if character == '\'' {
        let mut end = index + 1;
        while end < chars.len() && chars[end] != '\'' && chars[end] != '\n' {
            end += if chars[end] == '\\' { 2 } else { 1 };
        }
        let end = (end + 1).min(chars.len());
        return (Kind::Char, text(end), end);
    }
    let identifier = |c: &char| c.is_alphanumeric() || *c == '_';
    let verbatim = character == '@' && chars.get(index + 1).is_some_and(|c| c.is_alphabetic() || *c == '_');
    if character.is_alphabetic() || character == '_' || verbatim {
        let begin = index + usize::from(verbatim);
        let end = begin + chars[begin..].iter().take_while(|c| identifier(c)).count();
        return (Kind::Ident, chars[begin..end].iter().collect(), end);
    }
    if character.is_ascii_digit() {
        let mut end = index;
        while end < chars.len() && (identifier(&chars[end]) || (chars[end] == '.' && chars.get(end + 1).is_some_and(char::is_ascii_digit)))
        {
            end += 1;
        }
        return (Kind::Number, text(end), end);
    }
    let operator = OPERATORS.iter().find(|operator| {
        let length = operator.chars().count();
        index + length <= chars.len() && chars[index..index + length].iter().copied().eq(operator.chars())
    });
    let end = index + operator.map_or(1, |operator| operator.chars().count());
    (Kind::Punct, text(end), end)
}
