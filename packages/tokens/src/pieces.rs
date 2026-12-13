//! The pre-tokenizer: splits text the way modern byte-pair tokenizers do before
//! they look anything up (after OpenAI's o200k pattern), into words with their
//! leading space, identifier parts, digit runs, punctuation runs, whitespace
//! runs, CJK runs and emoji runs. Each piece is described by its [`Term`]s:
//! which cost table it reads and at what length.

use crate::classes::{CharClass, Script, classify};
use crate::weights::Lexicon;

/// A cost table of the weight table: what a piece costs by its length.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Table {
    /// Spaces and blanks on a line, by count.
    Spaces,
    /// A run of whitespace through its last line break, by count.
    Newlines,
    /// A lowercase word or identifier part (`word`, ` the`, `camel`), by its letters.
    Lower,
    /// A capitalized one (`Word`, `Case`), by its letters.
    Capitalized,
    /// An uppercase one (`HTTP`, `I`), by its letters.
    Upper,
    /// A word that is one token everywhere (`the`, `public`, `String`), from the weight table's `common` list: always 1.
    Common,
    /// The punctuation or blank character a word starts with (`.map`, `_case`, `(x`, a tab before `if`), always 1.
    Prefix,
    /// A run of digits, by count.
    Digits,
    /// A run of punctuation and symbols, by count.
    Punct,
    /// The line breaks that end a punctuation run (`;\n`, `{\n\n`), by count.
    Breaks,
    /// A run of CJK characters, by count.
    Cjk,
    /// A run of emoji code points, by count.
    Emoji,
    /// A word with letters of a script beyond ASCII (`École`, `привет`), by its letters: the table named for the
    /// script in the weight table's `scripts`.
    Script(Script),
}

impl Table {
    /// The tables every version has, in order; each script's table follows them, in the order of `scripts`.
    pub const FIXED: [Table; 12] = [
        Table::Spaces,
        Table::Newlines,
        Table::Lower,
        Table::Capitalized,
        Table::Upper,
        Table::Common,
        Table::Prefix,
        Table::Digits,
        Table::Punct,
        Table::Breaks,
        Table::Cjk,
        Table::Emoji,
    ];

    /// Its name in the weight table: a fixed table's own, or its script's.
    pub fn name(self, scripts: &[String]) -> &str {
        match self {
            Table::Spaces => "spaces",
            Table::Newlines => "newlines",
            Table::Lower => "lower",
            Table::Capitalized => "capitalized",
            Table::Upper => "upper",
            Table::Common => "common",
            Table::Prefix => "prefix",
            Table::Digits => "digits",
            Table::Punct => "punct",
            Table::Breaks => "breaks",
            Table::Cjk => "cjk",
            Table::Emoji => "emoji",
            Table::Script(Script(index)) => &scripts[index as usize],
        }
    }

    /// Its place among a family's costs.
    pub fn index(self) -> usize {
        match self {
            Table::Script(Script(index)) => Self::FIXED.len() + index as usize,
            fixed => Self::FIXED.iter().position(|t| *t == fixed).expect("every other table is fixed"),
        }
    }
}

/// One cost: a table read at a length.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Term {
    pub table: Table,
    pub length: usize,
}

/// The most terms a piece has: a word's prefix, its uppercase run and its capitalized part. (A punctuation run has
/// two: its characters and the line breaks after them.)
const MAX_TERMS: usize = 3;

/// What a piece costs, as up to [`MAX_TERMS`] terms.
#[derive(Clone, Copy, Debug)]
pub struct Terms {
    items: [Term; MAX_TERMS],
    len: usize,
}

impl Terms {
    fn new() -> Self {
        Terms {
            items: [Term {
                table: Table::Prefix,
                length: 0,
            }; MAX_TERMS],
            len: 0,
        }
    }

    fn one(table: Table, length: usize) -> Self {
        let mut terms = Terms::new();
        terms.push(table, length);
        terms
    }

    /// Adds a term; a zero length costs nothing and is left out.
    fn push(&mut self, table: Table, length: usize) {
        if length > 0 {
            self.items[self.len] = Term { table, length };
            self.len += 1;
        }
    }

    pub fn as_slice(&self) -> &[Term] {
        &self.items[..self.len]
    }
}

/// A piece of text and what it costs.
#[derive(Clone, Copy, Debug)]
pub struct Piece<'a> {
    pub text: &'a str,
    pub terms: Terms,
}

/// A character, where it starts and its class.
#[derive(Clone, Copy)]
struct Char {
    offset: usize,
    class: CharClass,
}

/// Splits text into pieces.
pub fn pieces<'a>(text: &'a str, lexicon: &Lexicon) -> Vec<Piece<'a>> {
    let chars: Vec<Char> = text
        .char_indices()
        .map(|(offset, c)| Char {
            offset,
            class: classify(c, &lexicon.ranges, lexicon.other),
        })
        .collect();
    let mut scanner = Scanner {
        text,
        chars: &chars,
        lexicon,
        pieces: Vec::new(),
    };
    scanner.scan();
    scanner.pieces
}

struct Scanner<'a, 'c> {
    text: &'a str,
    chars: &'c [Char],
    lexicon: &'c Lexicon,
    pieces: Vec<Piece<'a>>,
}

impl<'a> Scanner<'a, '_> {
    fn class(&self, index: usize) -> Option<CharClass> {
        self.chars.get(index).map(|c| c.class)
    }

    /// The end of the run of characters from `start` that `belongs` accepts.
    fn run(&self, start: usize, belongs: impl Fn(CharClass) -> bool) -> usize {
        let mut end = start;
        while self.class(end).is_some_and(&belongs) {
            end += 1;
        }
        end
    }

    fn offset(&self, index: usize) -> usize {
        self.chars.get(index).map_or(self.text.len(), |c| c.offset)
    }

    fn emit(&mut self, start: usize, end: usize, terms: Terms) {
        let text = &self.text[self.offset(start)..self.offset(end)];
        self.pieces.push(Piece { text, terms });
    }

    fn scan(&mut self) {
        let mut index = 0;
        while let Some(class) = self.class(index) {
            index = match class {
                CharClass::Space | CharClass::Blank | CharClass::Newline => self.whitespace(index),
                CharClass::Upper | CharClass::Lower | CharClass::Letter(_) => self.word(index, index, false),
                CharClass::Punct if self.class(index + 1).is_some_and(CharClass::is_letter) => self.word(index, index + 1, true),
                _ => self.run_piece(index, index),
            };
        }
    }

    /// A whitespace run. One with line breaks is a piece through its last one; the rest of it, or a run with none,
    /// is a piece of blanks, except that its last character may join the piece after it ([`joins`]).
    fn whitespace(&mut self, start: usize) -> usize {
        let end = self.run(start, CharClass::is_whitespace);
        if let Some(last) = (start..end).rev().find(|&i| self.class(i) == Some(CharClass::Newline)) {
            self.emit(start, last + 1, Terms::one(Table::Newlines, last + 1 - start));
            return last + 1;
        }
        let last = end - 1;
        let (Some(blank), Some(next)) = (self.class(last), self.class(end)) else {
            self.emit(start, end, Terms::one(Table::Spaces, end - start));
            return end;
        };
        if !joins(blank, next) {
            self.emit(start, end, Terms::one(Table::Spaces, end - start));
            return end;
        }
        if last > start {
            self.emit(start, last, Terms::one(Table::Spaces, last - start));
        }
        if next.is_letter() {
            self.word(last, end, blank == CharClass::Blank)
        } else {
            self.run_piece(last, end)
        }
    }

    /// A run of one class (digits, punctuation, CJK or emoji) from `start`, its piece starting at `from` to take a
    /// leading space. A punctuation run takes the line breaks after it too, as o200k's pattern does (`;\n`).
    fn run_piece(&mut self, from: usize, start: usize) -> usize {
        let Some(class) = self.class(start) else { return start };
        let end = self.run(start, |c| c == class);
        let mut terms = Terms::one(run_table(class), end - start);
        let breaks_end = match class {
            CharClass::Punct => self.run(end, |c| c == CharClass::Newline),
            _ => end,
        };
        terms.push(Table::Breaks, breaks_end - end);
        self.emit(from, breaks_end, terms);
        breaks_end
    }

    /// One word or identifier part, from `from` (its leading space or punctuation) with its letters from `start`:
    /// uppercase letters, then lowercase ones if any follow (`camel|Case`, `HTTPServer`, `snake|_case`). Any other
    /// letter counts as a lowercase one. A word on the `common` list costs one `common` term; a word with letters
    /// beyond ASCII costs all its letters by the table of their script, as a word of that language (of several
    /// scripts, the one `scripts` lists last, so a word with a Ukrainian letter costs as Ukrainian, not Russian);
    /// any other costs by its shape.
    fn word(&mut self, from: usize, start: usize, prefixed: bool) -> usize {
        let is_lower = |c: CharClass| matches!(c, CharClass::Lower | CharClass::Letter(_));
        let uppers_end = self.run(start, |c| c == CharClass::Upper);
        let end = if self.class(uppers_end).is_some_and(is_lower) {
            self.run(uppers_end, is_lower)
        } else {
            uppers_end
        };
        let mut terms = Terms::new();
        if prefixed {
            terms.push(Table::Prefix, 1);
        }
        let letters = &self.text[self.offset(start)..self.offset(end)];
        let script = (start..end)
            .filter_map(|i| match self.class(i) {
                Some(CharClass::Letter(script)) => Some(script),
                _ => None,
            })
            .max_by_key(|script| script.0);
        match script {
            _ if self.lexicon.common.contains(letters) => terms.push(Table::Common, 1),
            Some(script) => terms.push(Table::Script(script), end - start),
            None => word_terms(&mut terms, uppers_end - start, end - uppers_end),
        }
        self.emit(from, end, terms);
        end
    }
}

/// Whether the last character of a run of blanks joins the piece after it, as o200k's pattern joins it: a space joins
/// a word, punctuation, CJK or emoji (digits take none), and any other blank, such as a tab, joins a word as its prefix.
fn joins(blank: CharClass, next: CharClass) -> bool {
    match blank {
        CharClass::Space => {
            matches!(
                next,
                CharClass::Upper | CharClass::Lower | CharClass::Letter(_) | CharClass::Punct | CharClass::Cjk | CharClass::Emoji
            )
        }
        CharClass::Blank => next.is_letter(),
        _ => false,
    }
}

/// The table a run of one class reads.
fn run_table(class: CharClass) -> Table {
    match class {
        CharClass::Digit => Table::Digits,
        CharClass::Cjk => Table::Cjk,
        CharClass::Emoji => Table::Emoji,
        _ => Table::Punct,
    }
}

/// A word's ASCII letters, `uppers` then `lowers`, by its shape: all lowercase, all uppercase, capitalized, or an
/// uppercase run before a capitalized word (`HTTPServer` costs as `HTTP` and `Server`).
fn word_terms(terms: &mut Terms, uppers: usize, lowers: usize) {
    match (uppers, lowers) {
        (0, _) => terms.push(Table::Lower, lowers),
        (_, 0) => terms.push(Table::Upper, uppers),
        (1, _) => terms.push(Table::Capitalized, 1 + lowers),
        _ => {
            terms.push(Table::Upper, uppers - 1);
            terms.push(Table::Capitalized, 1 + lowers);
        }
    }
}

#[cfg(test)]
mod tests {
    type Split = Vec<(&'static str, Vec<(&'static str, usize)>)>;

    fn split(text: &'static str) -> Split {
        let weights = crate::estimator("1").unwrap();
        let name = |term: &crate::Term| (term.table.name(&weights.lexicon.scripts), term.length);
        weights
            .pieces(text)
            .into_iter()
            .map(|piece| (piece.text, piece.terms.as_slice().iter().map(name).collect()))
            .collect()
    }

    fn texts(text: &'static str) -> Vec<&'static str> {
        split(text).into_iter().map(|(text, _)| text).collect()
    }

    #[test]
    fn identifiers_split_where_their_case_and_underscores_do() {
        assert_eq!(
            texts("parseConfig snake_case HTTPServer"),
            ["parse", "Config", " snake", "_case", " HTTPServer"]
        );
        assert_eq!(split("HTTPServerX")[0].1, [("upper", 4), ("capitalized", 6)]);
        assert_eq!(split("_cxse")[0].1, [("prefix", 1), ("lower", 4)]);
    }

    #[test]
    fn a_space_joins_what_follows_it_except_digits() {
        assert_eq!(texts("a b (c 12 🚀 日本"), ["a", " b", " (", "c", " ", "12", " 🚀", " 日本"]);
        assert_eq!(texts("x    y"), ["x", "   ", " y"]);
    }

    #[test]
    fn a_tab_joins_a_word_as_its_prefix() {
        assert_eq!(
            split("\t\tqz"),
            [("\t", vec![("spaces", 1)]), ("\tqz", vec![("prefix", 1), ("lower", 2)])]
        );
    }

    #[test]
    fn line_breaks_end_a_whitespace_run_or_join_the_punctuation_before_them() {
        assert_eq!(texts("a  \n\n    b"), ["a", "  \n\n", "   ", " b"]);
        assert_eq!(split("x;\n\ny")[1], (";\n\n", vec![("punct", 1), ("breaks", 2)]));
    }

    #[test]
    fn a_word_with_other_letters_costs_by_their_script() {
        assert_eq!(split(" Écolx"), [(" Écolx", vec![("latin", 5)])]);
        assert_eq!(split("привет")[0].1, [("cyrillic", 6)]);
        assert_eq!(split("ሰላም")[0].1, [("ethiopic", 3)]);
        assert_eq!(split("ꓮꓯ")[0].1, [("other", 2)]);
    }

    #[test]
    fn a_common_word_costs_one_common_term_whatever_its_length() {
        assert!(crate::estimator("1").unwrap().lexicon.common.contains("public"));
        assert_eq!(split(" public")[0].1, [("common", 1)]);
        assert_eq!(split("(public")[0].1, [("prefix", 1), ("common", 1)]);
    }

    #[test]
    fn emoji_and_cjk_are_runs_of_their_own() {
        assert_eq!(split("👨‍👩‍👧"), [("👨‍👩‍👧", vec![("emoji", 5)])]);
        assert_eq!(split("日本語です")[0].1, [("cjk", 5)]);
    }
}
