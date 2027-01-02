//! Reading just enough of a renderer document's HTML and CSS to find the `@font-face` rules that load the page script's
//! fonts, and their `src` entries that do: past comments, strings, attributes and the elements HTML reads as text.

/// The elements whose content HTML reads as text (raw text and escapable raw text), so a `<style>` in them is none.
const TEXT_ELEMENTS: [&str; 8] = ["script", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "noscript"];

/// Where the text of each `<style>` element in `document` starts and ends, reading tags past their quoted attributes
/// and skipping HTML comments and the content of elements HTML reads as text ([`TEXT_ELEMENTS`]), so a `<style>` in a
/// script, a textarea, a comment or an attribute isn't taken for one, nor a `>` in a `<style>` tag's attribute for its
/// end. A tag is named only when a delimiter follows its name: `</script-not-a-tag>` closes nothing.
pub(super) fn style_bodies(document: &str) -> Vec<(usize, usize)> {
    let lower = document.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    // Where `needle` next occurs from `from`, or the document's end.
    let next = |from: usize, needle: &str| lower[from.min(lower.len())..].find(needle).map_or(lower.len(), |at| from + at);
    // Just past the `>` that ends the tag opening at `open`, read past its quoted attribute values.
    let tag_end = |open: usize| {
        let mut index = open + 1;
        while index < bytes.len() && bytes[index] != b'>' {
            if let quote @ (b'"' | b'\'') = bytes[index] {
                index = bytes[index + 1..]
                    .iter()
                    .position(|&byte| byte == quote)
                    .map_or(bytes.len(), |at| index + 1 + at);
            }
            index += 1;
        }
        (index + 1).min(bytes.len())
    };
    // Whether the name starting at `start` is `name`, a delimiter after it.
    let named = |start: usize, name: &str| {
        lower[start.min(lower.len())..].starts_with(name)
            && bytes
                .get(start + name.len())
                .is_none_or(|byte| byte.is_ascii_whitespace() || matches!(byte, b'>' | b'/'))
    };
    // Where the closing tag of `name` next starts from `from`, or the document's end.
    let closing = |mut from: usize, name: &str| {
        let needle = format!("</{name}");
        loop {
            let at = next(from, &needle);
            if at >= bytes.len() || named(at + 2, name) {
                return at;
            }
            from = at + needle.len();
        }
    };
    let mut bodies = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let open = next(index, "<");
        if open >= bytes.len() {
            break;
        } else if lower[open..].starts_with("<!--") {
            index = next(open + 4, "-->") + 3;
        } else if let Some(name) = TEXT_ELEMENTS.into_iter().find(|name| named(open + 1, name)) {
            index = tag_end(closing(tag_end(open), name));
        } else if named(open + 1, "style") {
            let body = tag_end(open);
            let close = closing(body, "style");
            if body < close {
                bodies.push((body, close));
            }
            index = tag_end(close);
        } else {
            index = tag_end(open);
        }
    }
    bodies
}

/// Where each `@font-face` rule in the stylesheet `css` starts and ends, its `}` included, reading past comments and
/// strings, so neither a comment that names the at-rule nor a brace inside one is taken for the rule's.
pub(super) fn font_face_rules(css: &str) -> Vec<(usize, usize)> {
    const RULE: &[u8] = b"@font-face";
    let bytes = css.as_bytes();
    let skipped = |at: usize| skipped(css, at);
    let mut rules = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if let Some(next) = skipped(index) {
            index = next;
        } else if bytes[index..].len() >= RULE.len() && bytes[index..index + RULE.len()].eq_ignore_ascii_case(RULE) {
            let start = index;
            let mut depth = 0usize;
            index += RULE.len();
            while index < bytes.len() {
                if let Some(next) = skipped(index) {
                    index = next;
                    continue;
                }
                match bytes[index] {
                    b'{' => depth += 1,
                    b'}' if depth <= 1 => {
                        if depth == 1 {
                            rules.push((start, index + 1));
                        }
                        index += 1;
                        break;
                    }
                    b'}' => depth -= 1,
                    b';' if depth == 0 => {
                        index += 1;
                        break;
                    }
                    _ => {}
                }
                index += 1;
            }
        } else {
            index += 1;
        }
    }
    rules
}

/// Where the comment or string starting at `at` in the CSS `text` ends, if one starts there.
fn skipped(text: &str, at: usize) -> Option<usize> {
    let bytes = text.as_bytes();
    match bytes[at] {
        b'/' if bytes.get(at + 1) == Some(&b'*') => Some(text[at + 2..].find("*/").map_or(bytes.len(), |end| at + 2 + end + 2)),
        quote @ (b'"' | b'\'') => {
            let mut index = at + 1;
            while index < bytes.len() && bytes[index] != quote && bytes[index] != b'\n' {
                index += if bytes[index] == b'\\' { 2 } else { 1 };
            }
            Some((index + 1).min(bytes.len()))
        }
        _ => None,
    }
}

/// Where each piece of the CSS `text` starts, split at `separator` outside comments, strings and parentheses.
fn split(text: &str, separator: u8) -> Vec<(usize, usize)> {
    let bytes = text.as_bytes();
    let mut pieces = Vec::new();
    let (mut start, mut depth, mut index) = (0, 0usize, 0);
    while index < bytes.len() {
        if let Some(next) = skipped(text, index) {
            index = next;
            continue;
        }
        match bytes[index] {
            b'(' => depth += 1,
            b')' => depth = depth.saturating_sub(1),
            byte if byte == separator && depth == 0 => {
                pieces.push((start, index));
                start = index + 1;
            }
            _ => {}
        }
        index += 1;
    }
    pieces.push((start, bytes.len()));
    pieces
}

/// Where `byte` first occurs in the CSS `text` outside comments and strings.
fn find(text: &str, byte: u8) -> Option<usize> {
    let mut index = 0;
    while index < text.len() {
        if let Some(next) = skipped(text, index) {
            index = next;
        } else if text.as_bytes()[index] == byte {
            return Some(index);
        } else {
            index += 1;
        }
    }
    None
}

/// The CSS `text` without its comments.
fn active(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut index = 0;
    while index < text.len() {
        match skipped(text, index) {
            Some(next) if text.as_bytes()[index] == b'/' => index = next,
            Some(next) => {
                out.push_str(&text[index..next]);
                index = next;
            }
            None => {
                let next = index + text[index..].chars().next().map_or(1, char::len_utf8);
                out.push_str(&text[index..next]);
                index = next;
            }
        }
    }
    out
}

/// The CSS `text` with its escapes decoded: `\` and one to six hex digits (and one whitespace after them) is that code
/// point, and `\` before any other character is that character.
fn unescaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut characters = text.chars().peekable();
    while let Some(character) = characters.next() {
        if character != '\\' {
            out.push(character);
            continue;
        }
        let mut hex = String::new();
        while hex.len() < 6 && characters.peek().is_some_and(char::is_ascii_hexdigit) {
            hex.extend(characters.next());
        }
        if hex.is_empty() {
            out.extend(characters.next());
        } else {
            out.push(
                u32::from_str_radix(&hex, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .unwrap_or(char::REPLACEMENT_CHARACTER),
            );
            if characters.peek().is_some_and(|next| next.is_ascii_whitespace()) {
                characters.next();
            }
        }
    }
    out
}

/// The URL a `src` entry loads, when it loads one: `url(…)`'s content, unquoted, comments aside and escapes decoded.
fn entry_url(entry: &str) -> Option<String> {
    let entry = unescaped(&active(entry));
    let start = entry.to_ascii_lowercase().find("url(")? + "url(".len();
    let end = start + entry[start..].find(')')?;
    Some(entry[start..end].trim().trim_matches(['"', '\'']).to_owned())
}

/// The `@font-face` `rule` without the `src` entries that load a font `ours` names, and without a `src` declaration left
/// with none: `None` when no `src` declaration is left, so the whole rule goes (a later `src` of its own, which overrides
/// an earlier one, keeps it), and the rule as it is when none of its active sources is ours (a mention in a comment is
/// no source).
pub(super) fn without_sources(rule: &str, ours: impl Fn(&str) -> bool) -> Option<String> {
    let (Some(open), Some(close)) = (find(rule, b'{'), rule.rfind('}')) else {
        return Some(rule.to_owned());
    };
    let body = &rule[open + 1..close];
    let mut declarations = Vec::new();
    let mut changed = false;
    let mut sources_left = false;
    for (start, end) in split(body, b';') {
        let declaration = &body[start..end];
        let colon = find(declaration, b':');
        let named_src = colon.is_some_and(|colon| unescaped(active(&declaration[..colon]).trim()).eq_ignore_ascii_case("src"));
        let (Some(colon), true) = (colon, named_src) else {
            declarations.push(declaration.to_owned());
            continue;
        };
        let value = &declaration[colon + 1..];
        let entries: Vec<&str> = split(value, b',').into_iter().map(|(start, end)| &value[start..end]).collect();
        let kept: Vec<&str> = entries
            .iter()
            .copied()
            .filter(|entry| entry_url(entry).is_none_or(|url| !ours(&url)))
            .collect();
        if kept.len() == entries.len() {
            sources_left = true;
            declarations.push(declaration.to_owned());
        } else if kept.iter().all(|entry| active(entry).trim().is_empty()) {
            changed = true;
        } else {
            changed = true;
            sources_left = true;
            declarations.push(format!("{}{}", &declaration[..=colon], kept.join(",")));
        }
    }
    if changed && !sources_left {
        None
    } else if changed {
        Some(format!("{}{{{}}}{}", &rule[..open], declarations.join(";"), &rule[close + 1..]))
    } else {
        Some(rule.to_owned())
    }
}
