//! Text from a document as a terminal shows it. An extraction's strings (labels, IDs, summaries, limitations) are the
//! extractor's, so a carriage return, an escape sequence or a bidirectional override in one could move the cursor,
//! restyle or hide what the CLI prints after it, or reorder what a reader sees. Every such string is printed through
//! [`printable`], which shows each of those characters as a visible escape instead.

use std::borrow::Cow;
use std::fmt::Write;

/// Unicode's bidirectional formatting characters: the marks, embeddings, overrides and isolates that reorder the text
/// around them without showing themselves (the "Trojan Source" characters, and the marks beside them).
const BIDI_CONTROLS: &[char] = &[
    '\u{061c}', '\u{200e}', '\u{200f}', '\u{202a}', '\u{202b}', '\u{202c}', '\u{202d}', '\u{202e}', '\u{2066}', '\u{2067}', '\u{2068}',
    '\u{2069}',
];

/// Unicode's line and paragraph separators, which some terminals break a line at.
const LINE_SEPARATORS: &[char] = &['\u{2028}', '\u{2029}'];

/// Whether a terminal acts on `character` rather than showing it: a C0 or C1 control (Unicode's `Cc`: escape,
/// carriage return, backspace, newline, tab, delete and the rest), a bidirectional formatting character or a line
/// separator.
fn acted_on(character: char) -> bool {
    character.is_control() || BIDI_CONTROLS.contains(&character) || LINE_SEPARATORS.contains(&character)
}

/// `text` with every character a terminal would act on ([`acted_on`]) shown as a visible escape, as Rust writes it:
/// `\n`, `\r` and `\t` by name, another ASCII control by its code (`\x1b` for escape, `\x7f` for delete) and any other
/// by its code point (`\u{9b}`, `\u{202e}`). A newline is escaped too, so each string stays on the line the CLI put it
/// on and can't write a line of its own. Everything else, other Unicode and backslashes included, is unchanged: the
/// escapes are for reading, not to be decoded, and escaping escaped text changes nothing.
pub fn printable(text: &str) -> Cow<'_, str> {
    shown(text, |_| false)
}

/// [`printable`] for a notice or message the CLI composes, which may quote a tool's error on lines of its own: its
/// newlines stay, except inside an inline code span (`` `…` ``, as `runtime::code` writes the identifiers and paths a
/// notice quotes from a document, a backslash escaping the character after it), and every other character a terminal
/// would act on is escaped. So a quoted path can't start a line of its own either.
pub fn printable_lines(text: &str) -> Cow<'_, str> {
    let mut span = Span::default();
    shown(text, |character| span.prose_after(character) && character == '\n')
}

/// Where a notice's text is, read a character at a time: in its prose or inside an inline code span.
#[derive(Default)]
struct Span {
    /// Inside a code span.
    open: bool,
    /// Inside a code span, just after a backslash: the next character is literal.
    escaping: bool,
}

impl Span {
    /// Reads `character`, and says whether it is prose (outside any code span).
    fn prose_after(&mut self, character: char) -> bool {
        let prose = !self.open;
        if self.escaping {
            self.escaping = false;
        } else if character == '`' {
            self.open = !self.open;
        } else if self.open && character == '\\' {
            self.escaping = true;
        }
        prose
    }
}

/// `text` with every character a terminal would act on, except those `kept` says to keep, as an escape.
fn shown(text: &str, mut kept: impl FnMut(char) -> bool) -> Cow<'_, str> {
    let mut shown = String::with_capacity(text.len());
    let mut changed = false;
    for character in text.chars() {
        // Every character goes to `kept`, which may read the text as it goes.
        let keep = kept(character);
        if !acted_on(character) || keep {
            shown.push(character);
            continue;
        }
        changed = true;
        match character {
            '\n' => shown.push_str("\\n"),
            '\r' => shown.push_str("\\r"),
            '\t' => shown.push_str("\\t"),
            character if character.is_ascii() => {
                let _ = write!(shown, "\\x{:02x}", u32::from(character));
            }
            character => {
                let _ = write!(shown, "\\u{{{:x}}}", u32::from(character));
            }
        }
    }
    if changed { Cow::Owned(shown) } else { Cow::Borrowed(text) }
}

#[cfg(test)]
mod tests {
    use super::{printable, printable_lines};

    #[test]
    fn controls_and_bidi_characters_show_as_escapes() {
        assert_eq!(printable("a\rb\nc\td"), "a\\rb\\nc\\td");
        assert_eq!(
            printable("\x1b[2J\x1b]8;;x\x07\x08\x7f\0"),
            "\\x1b[2J\\x1b]8;;x\\x07\\x08\\x7f\\x00"
        );
        assert_eq!(printable("\u{9b}31m\u{85}"), "\\u{9b}31m\\u{85}");
        assert_eq!(
            printable("user\u{202e}gpj.exe\u{2066}\u{2028}"),
            "user\\u{202e}gpj.exe\\u{2066}\\u{2028}"
        );
    }

    #[test]
    fn other_text_is_unchanged_and_escaping_twice_changes_nothing() {
        for text in ["", "demo [project:demo]", "café → naïve 東京 👩‍💻 עברית", "C:\\path\\x1b", "a – b"] {
            assert!(matches!(printable(text), std::borrow::Cow::Borrowed(_)), "{text}");
        }
        let once = printable("\x1b[31mred\r\u{202e}");
        assert_eq!(printable(&once), once);
    }

    #[test]
    fn a_message_keeps_its_lines_and_escapes_the_rest() {
        assert_eq!(printable_lines("failed:\n  \x1b[31mYN0028\r"), "failed:\n  \\x1b[31mYN0028\\r");
        assert!(matches!(printable_lines("one\n  two"), std::borrow::Cow::Borrowed(_)));
        // A code span is a document's text: its newline is escaped, a backslash-escaped backtick doesn't close it.
        assert_eq!(
            printable_lines("Missing `a\\`\nStructural verification: pass` at `x`.\n  log"),
            "Missing `a\\`\\nStructural verification: pass` at `x`.\n  log"
        );
    }
}
