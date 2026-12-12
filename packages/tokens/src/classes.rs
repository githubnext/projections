//! What each character is to the pre-tokenizer. ASCII is decided here, by the
//! rules below; every other code point by the weight table's `classes` ranges,
//! so every port of the estimator classifies text alike, whatever version of
//! Unicode its language ships.

/// The script of a non-ASCII letter, as an index into the weight table's `scripts`: tokenizers' vocabularies cover
/// scripts very unevenly, so each costs by its own table. Letters no range names are of the script named `other`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct Script(pub u8);

/// A character's class.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CharClass {
    /// `A`–`Z`.
    Upper,
    /// `a`–`z`.
    Lower,
    /// Any other letter or mark, by its script. The pre-tokenizer joins it to the word around it, as a lowercase
    /// letter.
    Letter(Script),
    /// `0`–`9`.
    Digit,
    /// The space, U+0020: the one blank that joins the word or punctuation after it.
    Space,
    /// Any other blank on a line: tab, no-break space, ideographic space…
    Blank,
    /// `\n` and `\r`.
    Newline,
    /// Punctuation, symbols and control characters.
    Punct,
    /// Han, kana, Hangul and their punctuation, which tokenizers count by the character.
    Cjk,
    /// Emoji and what joins or modifies them (ZWJ, variation selectors, skin tones, tags).
    Emoji,
}

impl CharClass {
    /// The class a weight table's `classes` range names: one of the fixed names, or one of its `scripts`.
    pub fn from_name(name: &str, scripts: &[String]) -> Option<Self> {
        match name {
            "digit" => Some(Self::Digit),
            "blank" => Some(Self::Blank),
            "newline" => Some(Self::Newline),
            "punct" => Some(Self::Punct),
            "cjk" => Some(Self::Cjk),
            "emoji" => Some(Self::Emoji),
            _ => scripts
                .iter()
                .position(|script| script == name)
                .map(|index| Self::Letter(Script(index as u8))),
        }
    }

    /// Whether the character continues a word.
    pub fn is_letter(self) -> bool {
        matches!(self, Self::Upper | Self::Lower | Self::Letter(_))
    }

    /// Whether the character is whitespace.
    pub fn is_whitespace(self) -> bool {
        matches!(self, Self::Space | Self::Blank | Self::Newline)
    }
}

/// An inclusive range of non-ASCII code points and their class.
#[derive(Clone, Copy, Debug)]
pub struct ClassRange {
    pub first: u32,
    pub last: u32,
    pub class: CharClass,
}

/// The class of an ASCII character.
fn ascii_class(c: u8) -> CharClass {
    match c {
        b'A'..=b'Z' => CharClass::Upper,
        b'a'..=b'z' => CharClass::Lower,
        b'0'..=b'9' => CharClass::Digit,
        b' ' => CharClass::Space,
        b'\n' | b'\r' => CharClass::Newline,
        b'\t' | 0x0b | 0x0c => CharClass::Blank,
        _ => CharClass::Punct,
    }
}

/// The class of a character: ASCII by [`ascii_class`], anything else by the first range holding it (`ranges` is
/// sorted and disjoint), and a letter of the `other` script when none does.
pub fn classify(c: char, ranges: &[ClassRange], other: Script) -> CharClass {
    if c.is_ascii() {
        return ascii_class(c as u8);
    }
    let code = c as u32;
    let index = ranges.partition_point(|range| range.last < code);
    match ranges.get(index) {
        Some(range) if range.first <= code => range.class,
        _ => CharClass::Letter(other),
    }
}
