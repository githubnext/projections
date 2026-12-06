//! String literals: regular, verbatim, raw and interpolated, read to their constant value when they have one.

/// Reads the string whose opening quote is at `quote`: its constant value
/// (`None` when interpolation holes make it computed), the index after it and
/// the newlines it spans.
pub(super) fn string(chars: &[char], quote: usize, interpolated: usize, verbatim: bool) -> (Option<String>, usize, usize) {
    let mut quotes = 0;
    while chars.get(quote + quotes) == Some(&'"') {
        quotes += 1;
    }
    let mut lines = 0;
    let mut value = String::new();
    let mut holes = false;
    if quotes >= 3 && !verbatim {
        // A raw string: it ends at the same run of quotes; `{` runs as long as the `$` prefix open holes.
        let mut index = quote + quotes;
        while index < chars.len() {
            if chars[index] == '"' && (0..quotes).all(|offset| chars.get(index + offset) == Some(&'"')) {
                let text = raw_text(&value);
                return ((!holes).then_some(text), index + quotes, lines);
            }
            if interpolated > 0 && chars[index] == '{' && (0..interpolated).all(|offset| chars.get(index + offset) == Some(&'{')) {
                holes = true;
            }
            if chars[index] == '\n' {
                lines += 1;
            }
            value.push(chars[index]);
            index += 1;
        }
        return (None, chars.len(), lines);
    }
    if quotes == 2 && !verbatim {
        // `""`: the empty string.
        return (Some(String::new()), quote + 2, 0);
    }
    let mut index = quote + 1;
    let mut depth = 0usize;
    while index < chars.len() {
        let character = chars[index];
        if character == '\n' {
            lines += 1;
            if !verbatim && depth == 0 {
                // An unterminated regular string ends at its line.
                return (None, index, lines - 1);
            }
        }
        if depth > 0 {
            match character {
                '{' => depth += 1,
                '}' => depth -= 1,
                '"' => {
                    // A string inside a hole.
                    let (_, end, nested) = string(chars, index, 0, false);
                    lines += nested;
                    index = end;
                    continue;
                }
                _ => {}
            }
            index += 1;
            continue;
        }
        if interpolated > 0 && character == '{' {
            if chars.get(index + 1) == Some(&'{') {
                value.push('{');
                index += 2;
                continue;
            }
            holes = true;
            depth = 1;
            index += 1;
            continue;
        }
        if interpolated > 0 && character == '}' && chars.get(index + 1) == Some(&'}') {
            value.push('}');
            index += 2;
            continue;
        }
        if verbatim {
            if character == '"' {
                if chars.get(index + 1) == Some(&'"') {
                    value.push('"');
                    index += 2;
                    continue;
                }
                return ((!holes).then_some(value), index + 1, lines);
            }
        } else {
            if character == '\\' {
                if let Some(next) = chars.get(index + 1) {
                    value.push(match next {
                        'n' => '\n',
                        't' => '\t',
                        'r' => '\r',
                        '0' => '\0',
                        other => *other,
                    });
                }
                index += 2;
                continue;
            }
            if character == '"' {
                return ((!holes).then_some(value), index + 1, lines);
            }
        }
        value.push(character);
        index += 1;
    }
    (None, chars.len(), lines)
}

/// A multi-line raw string's content without its first and last lines' layout.
fn raw_text(value: &str) -> String {
    if !value.contains('\n') {
        return value.to_owned();
    }
    let lines: Vec<&str> = value.split('\n').collect();
    let indent = lines.last().map_or(0, |last| last.len() - last.trim_start().len());
    let body = &lines[1..lines.len() - 1];
    body.iter()
        .map(|line| line.get(indent.min(line.len())..).unwrap_or(""))
        .collect::<Vec<_>>()
        .join("\n")
}
