//! The build's own tooling in a Gradle script, which declares no application dependency: its `buildscript { … }`
//! blocks and its `classpath` declarations in every form (`classpath 'g:a:v'`, `classpath("g:a:v")`,
//! `add("classpath", "g:a:v")`, `"classpath"("g:a:v")`), each whole and found outside quoted strings.

use std::ops::Range;

/// The block that configures the build itself, whose dependencies are its tooling.
const BUILDSCRIPT: &str = "buildscript";

/// The configuration of the build's own tooling.
const CLASSPATH: &str = "classpath";

/// The method that adds a dependency to a configuration it names.
const ADD: &str = "add";

/// How Groovy and Kotlin strings open and close, longest first: a triple-quoted string spans lines, and another ends
/// at its line's end at the latest.
const DELIMITERS: [&str; 4] = ["'''", "\"\"\"", "'", "\""];

/// `text` without the build's own tooling.
pub(super) fn without_tooling(text: &str) -> String {
    let script = Script::new(text);
    let mut spans: Vec<Range<usize>> = script.buildscripts().chain(script.classpaths()).collect();
    spans.sort_by_key(|span| span.start);
    let mut kept = String::with_capacity(text.len());
    let mut at = 0;
    for span in spans {
        if span.start >= at {
            kept.push_str(&text[at..span.start]);
            at = span.end;
        } else {
            at = at.max(span.end);
        }
    }
    kept.push_str(&text[at..]);
    kept
}

/// A Gradle script, its comments removed: its text, which of its bytes are in quoted strings, and where each string is
/// (its quotes included).
struct Script<'a> {
    text: &'a str,
    quoted: Vec<bool>,
    strings: Vec<Range<usize>>,
}

impl<'a> Script<'a> {
    fn new(text: &'a str) -> Self {
        let bytes = text.as_bytes();
        let mut quoted = vec![false; bytes.len()];
        let mut strings = Vec::new();
        let mut open: Option<(&str, usize)> = None;
        let mut at = 0;
        while at < bytes.len() {
            let (step, inside) = match open {
                None => match DELIMITERS.iter().find(|delimiter| bytes[at..].starts_with(delimiter.as_bytes())) {
                    Some(delimiter) => {
                        open = Some((delimiter, at));
                        (delimiter.len(), true)
                    }
                    None => (1, false),
                },
                Some(_) if bytes[at] == b'\\' => (2, true),
                Some((delimiter, start)) if bytes[at..].starts_with(delimiter.as_bytes()) => {
                    strings.push(start..at + delimiter.len());
                    open = None;
                    (delimiter.len(), true)
                }
                Some((delimiter, _)) if bytes[at] == b'\n' && delimiter.len() == 1 => {
                    open = None;
                    (1, false)
                }
                Some(_) => (1, true),
            };
            let end = (at + step).min(bytes.len());
            quoted[at..end].fill(inside);
            at = end;
        }
        Self { text, quoted, strings }
    }

    /// Each `buildscript { … }` block.
    fn buildscripts(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        self.words(BUILDSCRIPT).filter_map(|at| {
            let open = self
                .next_code(at + BUILDSCRIPT.len())
                .filter(|open| self.text.as_bytes()[*open] == b'{')?;
            Some(at..self.closing(open))
        })
    }

    /// Each `classpath` declaration: a call to its matching parenthesis, a command to the end of its last line
    /// (`classpath 'a:b:1',` continues on the next), and each call that names the configuration as a string.
    fn classpaths(&self) -> impl Iterator<Item = Range<usize>> + '_ {
        let words = self.words(CLASSPATH).map(|at| match self.call(at + CLASSPATH.len()) {
            Some(open) => at..self.closing(open),
            None => at..self.command_end(at),
        });
        let named = self
            .strings
            .iter()
            .filter(|string| self.text[(*string).clone()].trim_matches(['\'', '"']) == CLASSPATH)
            .filter_map(|string| self.named_call(string));
        words.chain(named)
    }

    /// The call that names the configuration with `string`: `add("classpath", …)`, or `"classpath"(…)`.
    fn named_call(&self, string: &Range<usize>) -> Option<Range<usize>> {
        let before = self.text[..string.start].trim_end();
        if let Some(open) = before.strip_suffix('(').map(str::len) {
            let method = before[..open].trim_end();
            let start = method.strip_suffix(ADD).map(str::len)?;
            let word = !method[..start].ends_with(|c: char| c.is_ascii_alphanumeric() || c == '_');
            return word.then(|| start..self.closing(open));
        }
        self.call(string.end).map(|open| string.start..self.closing(open))
    }

    /// Where each whole word `word` is outside quoted strings.
    fn words<'w>(&'w self, word: &'w str) -> impl Iterator<Item = usize> + 'w {
        let identifier = |c: char| c.is_ascii_alphanumeric() || c == '_';
        self.text.match_indices(word).map(|(at, _)| at).filter(move |&at| {
            !self.quoted[at] && !self.text[..at].ends_with(identifier) && !self.text[at + word.len()..].starts_with(identifier)
        })
    }

    /// The first byte from `from` on that isn't whitespace.
    fn next_code(&self, from: usize) -> Option<usize> {
        self.text[from..].find(|c: char| !c.is_whitespace()).map(|at| from + at)
    }

    /// The `(` a call's arguments open with after `from`, when they follow it.
    fn call(&self, from: usize) -> Option<usize> {
        self.next_code(from).filter(|open| self.text.as_bytes()[*open] == b'(')
    }

    /// Just after the bracket that closes the one at `open`, outside quoted strings, or the script's end.
    fn closing(&self, open: usize) -> usize {
        let bytes = self.text.as_bytes();
        let close = if bytes[open] == b'(' { b')' } else { b'}' };
        let mut depth = 1usize;
        for at in (open + 1..bytes.len()).filter(|at| !self.quoted[*at]) {
            if bytes[at] == bytes[open] {
                depth += 1;
            } else if bytes[at] == close {
                depth -= 1;
                if depth == 0 {
                    return at + 1;
                }
            }
        }
        bytes.len()
    }

    /// The end of the command that starts at `at`: its line's, or the next's while a line ends with `,`.
    fn command_end(&self, at: usize) -> usize {
        let mut end = at;
        loop {
            end = self.text[end..].find('\n').map_or(self.text.len(), |line| end + line);
            if end == self.text.len() || !self.text[at..end].trim_end().ends_with(',') {
                return end;
            }
            end += 1;
        }
    }
}
