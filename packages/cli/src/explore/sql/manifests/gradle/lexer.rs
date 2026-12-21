//! A Gradle script's pieces: code, quoted strings (Groovy's and Kotlin's, in either quote, triple-quoted ones spanning
//! lines, with backslash escapes except in Kotlin's raw `"""` strings) and comments, so that neither a `//` in a string
//! (`url 'https://repo.example'`) nor a quote in a comment changes what the rest of the script is.

use std::ops::Range;

/// What a piece of a script is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Kind {
    Code,
    String,
    Comment,
}

/// The language a Gradle script is written in.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Language {
    Groovy,
    Kotlin,
}

/// Kotlin's raw string delimiter, inside which a backslash escapes nothing.
const KOTLIN_RAW: &str = "\"\"\"";

/// How strings open and close, longest first: a triple-quoted string spans lines, and another ends at its line's end
/// at the latest.
const DELIMITERS: [&str; 4] = ["'''", "\"\"\"", "'", "\""];

/// How a line comment starts, and how a block comment starts and ends.
const LINE_COMMENT: &str = "//";
const BLOCK_COMMENT: (&str, &str) = ("/*", "*/");

/// The pieces of `text`, a script in `language`, in order, each a byte range and its kind.
pub(super) fn pieces(text: &str, language: Language) -> Vec<(Range<usize>, Kind)> {
    let bytes = text.as_bytes();
    let mut found: Vec<(Range<usize>, Kind)> = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &bytes[at..];
        let (end, kind) = if rest.starts_with(LINE_COMMENT.as_bytes()) {
            (line_end(bytes, at), Kind::Comment)
        } else if rest.starts_with(BLOCK_COMMENT.0.as_bytes()) {
            (after(bytes, at + BLOCK_COMMENT.0.len(), BLOCK_COMMENT.1), Kind::Comment)
        } else if let Some(delimiter) = DELIMITERS.iter().find(|delimiter| rest.starts_with(delimiter.as_bytes())) {
            let escapes = !(language == Language::Kotlin && *delimiter == KOTLIN_RAW);
            (string_end(bytes, at, delimiter, escapes), Kind::String)
        } else {
            (at + 1, Kind::Code)
        };
        match found.last_mut() {
            Some((range, Kind::Code)) if kind == Kind::Code => range.end = end,
            _ => found.push((at..end, kind)),
        }
        at = end;
    }
    found
}

/// `text`, a script in `language`, without its comments, each but for its line breaks, so lines stay lines.
pub(super) fn without_comments(text: &str, language: Language) -> String {
    pieces(text, language)
        .into_iter()
        .map(|(range, kind)| match kind {
            Kind::Comment => text[range].chars().filter(|c| *c == '\n').collect(),
            _ => text[range].to_owned(),
        })
        .collect()
}

/// Where the line that `at` is on ends: at its line break, or the text's end.
fn line_end(bytes: &[u8], at: usize) -> usize {
    bytes[at..]
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(bytes.len(), |end| at + end)
}

/// Just after the first `close` from `from` on, or the text's end.
fn after(bytes: &[u8], from: usize, close: &str) -> usize {
    bytes[from..]
        .windows(close.len())
        .position(|window| window == close.as_bytes())
        .map_or(bytes.len(), |end| from + end + close.len())
}

/// Just after the string that `delimiter` opens at `at`: its closing delimiter, past escapes when it has them, or the
/// end of its line when it is single-line.
fn string_end(bytes: &[u8], at: usize, delimiter: &str, escapes: bool) -> usize {
    let mut end = at + delimiter.len();
    while end < bytes.len() {
        if escapes && bytes[end] == b'\\' {
            end += 2;
        } else if bytes[end..].starts_with(delimiter.as_bytes()) {
            return end + delimiter.len();
        } else if bytes[end] == b'\n' && delimiter.len() == 1 {
            return end;
        } else {
            end += 1;
        }
    }
    bytes.len()
}
