//! Reads a Swift mangled name's identifiers as Swift's demangler does.

use super::NOMINAL_KINDS;
use crate::punycode;

/// The most words a mangled name's word substitutions refer to, as Swift's demangler keeps them.
const MAX_WORDS: usize = 26;

/// Reads identifiers from a Swift mangled name as Swift's demangler does, with the words their substitutions refer to.
#[derive(Clone)]
pub(super) struct Mangled<'a> {
    pub(super) text: &'a [u8],
    pub(super) at: usize,
    words: Vec<String>,
    /// What substitutions (`AA`) refer to, in order: each identifier read, and each nominal type (`None`).
    substitutions: Vec<Option<String>>,
}

impl<'a> Mangled<'a> {
    pub(super) fn new(text: &'a str) -> Self {
        Mangled {
            text: text.as_bytes(),
            at: 0,
            words: Vec::new(),
            substitutions: Vec::new(),
        }
    }

    pub(super) fn peek(&self) -> Option<u8> {
        self.text.get(self.at).copied()
    }

    fn natural(&mut self) -> Option<usize> {
        let start = self.at;
        while self.peek().is_some_and(|byte| byte.is_ascii_digit()) {
            self.at += 1;
        }
        std::str::from_utf8(&self.text[start..self.at]).ok()?.parse().ok()
    }

    /// The identifier at the cursor ([`Self::literal`]), which later substitutions can refer to.
    pub(super) fn identifier(&mut self) -> Option<String> {
        let identifier = self.literal()?;
        self.substitutions.push(Some(identifier.clone()));
        Some(identifier)
    }

    /// Records the nominal type just read, which later substitutions can refer to.
    pub(super) fn nominal(&mut self) {
        self.substitutions.push(None);
    }

    /// What the substitution at the cursor (`A`, then `_` for the first, a number and `_` for a later one, or a capital
    /// letter, `AA` for the first) refers to: an identifier, or `None` for a nominal type. `None` outside where one can
    /// be read: one of several substitutions together (`AaB`), or one beyond those read.
    pub(super) fn substitution(&mut self) -> Option<Option<String>> {
        if self.peek()? != b'A' {
            return None;
        }
        self.at += 1;
        let index = match self.peek()? {
            b'_' => {
                self.at += 1;
                0
            }
            letter @ b'A'..=b'Z' => {
                self.at += 1;
                usize::from(letter - b'A')
            }
            byte if byte.is_ascii_digit() => {
                let index = self.natural()? + 1;
                (self.peek()? == b'_').then(|| self.at += 1)?;
                index
            }
            _ => return None,
        };
        self.substitutions.get(index).cloned()
    }

    /// An identifier's text: a run-length string, after `0` word substitutions and strings, or after `00` a Punycode
    /// one ([`punycode::decode`]). `None` for anything else.
    fn literal(&mut self) -> Option<String> {
        if !self.peek()?.is_ascii_digit() {
            return None;
        }
        let mut substitutions = self.peek() == Some(b'0');
        if substitutions {
            self.at += 1;
            if self.peek() == Some(b'0') {
                self.at += 1;
                return self.punycoded();
            }
        }
        let mut identifier = String::new();
        loop {
            while substitutions && self.peek().is_some_and(|byte| byte.is_ascii_alphabetic()) {
                let letter = self.peek()?;
                self.at += 1;
                let index = if letter.is_ascii_lowercase() {
                    usize::from(letter - b'a')
                } else {
                    substitutions = false;
                    usize::from(letter - b'A')
                };
                identifier.push_str(self.words.get(index)?);
            }
            if self.peek() == Some(b'0') {
                self.at += 1;
                break;
            }
            let length = self.natural().filter(|length| *length > 0)?;
            let literal = std::str::from_utf8(self.text.get(self.at..self.at + length)?).ok()?;
            self.at += length;
            identifier.push_str(literal);
            self.remember(literal);
            if !substitutions {
                break;
            }
        }
        (!identifier.is_empty()).then_some(identifier)
    }

    /// A Punycode identifier's length and text, a `_` after the length aside, decoded; its words aren't remembered.
    fn punycoded(&mut self) -> Option<String> {
        let length = self.natural().filter(|length| *length > 0)?;
        if self.peek() == Some(b'_') {
            self.at += 1;
        }
        let encoded = std::str::from_utf8(self.text.get(self.at..self.at + length)?).ok()?;
        self.at += length;
        punycode::decode(encoded)
    }

    /// After an identifier, where a constrained extension's generic signature ends (its `l`, then the extension's
    /// `E`), read past its identifiers whole, and whether the context goes on there (an identifier then a nominal
    /// type's kind or `E`, rather than a member's name). `None` where no signature ends, or one can't be read.
    pub(super) fn after_signature(&self) -> Option<(Self, bool)> {
        let mut probe = self.clone();
        while let Some(byte) = probe.peek() {
            if byte.is_ascii_digit() {
                probe.identifier()?;
            } else if byte == b'l' && probe.text.get(probe.at + 1) == Some(&b'E') {
                probe.at += 2;
                let mut next = probe.clone();
                let continues =
                    next.identifier().is_some() && next.peek().is_some_and(|kind| NOMINAL_KINDS.contains(&kind) || kind == b'E');
                return Some((probe, continues));
            } else if byte == b'S' {
                // A standard library type, two letters (`Si`), or three after `Sc`.
                probe.at += if probe.text.get(probe.at + 1) == Some(&b'c') { 3 } else { 2 };
            } else {
                probe.at += 1;
            }
        }
        None
    }

    /// Adds the words of a literal string to those substitutions refer to: runs of two characters or more, split at
    /// underscores and where an uppercase letter follows one that isn't.
    fn remember(&mut self, literal: &str) {
        let bytes = literal.as_bytes();
        let mut start: Option<usize> = None;
        for index in 0..=bytes.len() {
            let byte = bytes.get(index).copied();
            if let Some(from) = start
                && ends_word(byte, bytes[index - 1])
            {
                if index - from >= 2 && self.words.len() < MAX_WORDS {
                    self.words.push(literal[from..index].to_owned());
                }
                start = None;
            }
            if start.is_none() && byte.is_some_and(|byte| !byte.is_ascii_digit() && byte != b'_') {
                start = Some(index);
            }
        }
    }
}

/// Whether `byte` (`None` at the end) ends a word after `previous`.
fn ends_word(byte: Option<u8>, previous: u8) -> bool {
    match byte {
        None | Some(b'_') => true,
        Some(byte) => !previous.is_ascii_uppercase() && byte.is_ascii_uppercase(),
    }
}
