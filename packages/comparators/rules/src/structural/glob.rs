//! Globs with two wildcards: `*` matches any characters except `/`, and `**`
//! any characters including `/`. With no character classes or alternations,
//! whether two globs can match one value, and whether one glob matches every
//! value another does, are decidable, which is what lets tables reject
//! overlapping and unreachable rows when a file loads.

use std::collections::{BTreeSet, HashSet, VecDeque};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Token {
    Literal(char),
    /// `*`: any characters but `/`.
    Star,
    /// `**`: any characters.
    Any,
}

/// A parsed glob.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Glob {
    pub text: String,
    tokens: Vec<Token>,
}

type States = BTreeSet<usize>;

impl Glob {
    /// Parses `text`; three or more `*` in a row are an error, since they
    /// could mean either wildcard.
    pub fn parse(text: &str) -> Result<Glob, String> {
        let mut tokens = Vec::new();
        let chars: Vec<char> = text.chars().collect();
        let mut index = 0;
        while index < chars.len() {
            if chars[index] == '*' {
                let run = chars[index..].iter().take_while(|&&c| c == '*').count();
                match run {
                    1 => tokens.push(Token::Star),
                    2 => tokens.push(Token::Any),
                    _ => return Err(format!("`{text}` has {run} `*` in a row; a glob has `*` and `**` only")),
                }
                index += run;
            } else {
                tokens.push(Token::Literal(chars[index]));
                index += 1;
            }
        }
        Ok(Glob {
            text: text.to_owned(),
            tokens,
        })
    }

    pub fn matches(&self, value: &str) -> bool {
        let mut states = self.start();
        for character in value.chars() {
            states = self.closure(self.step(&states, character));
            if states.is_empty() {
                return false;
            }
        }
        self.accepts(&states)
    }

    /// Whether some value matches both globs.
    pub fn overlaps(&self, other: &Glob) -> bool {
        let alphabet = alphabet(self, other);
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([(self.start(), other.start())]);
        while let Some((a, b)) = queue.pop_front() {
            if self.accepts(&a) && other.accepts(&b) {
                return true;
            }
            if !seen.insert((a.clone(), b.clone())) {
                continue;
            }
            for &character in &alphabet {
                let next = (self.closure(self.step(&a, character)), other.closure(other.step(&b, character)));
                if !next.0.is_empty() && !next.1.is_empty() {
                    queue.push_back(next);
                }
            }
        }
        false
    }

    /// Whether this glob matches every value `other` matches.
    pub fn covers(&self, other: &Glob) -> bool {
        let alphabet = alphabet(self, other);
        let mut seen = HashSet::new();
        let mut queue = VecDeque::from([(other.start(), self.start())]);
        while let Some((b, a)) = queue.pop_front() {
            if other.accepts(&b) && !self.accepts(&a) {
                return false;
            }
            if !seen.insert((b.clone(), a.clone())) {
                continue;
            }
            for &character in &alphabet {
                let next = other.closure(other.step(&b, character));
                if !next.is_empty() {
                    queue.push_back((next, self.closure(self.step(&a, character))));
                }
            }
        }
        true
    }

    fn start(&self) -> States {
        self.closure([0].into_iter().collect())
    }

    fn accepts(&self, states: &States) -> bool {
        states.contains(&self.tokens.len())
    }

    fn step(&self, states: &States, character: char) -> States {
        let mut next = BTreeSet::new();
        for &state in states {
            match self.tokens.get(state) {
                Some(Token::Literal(literal)) if *literal == character => {
                    next.insert(state + 1);
                }
                Some(Token::Star) if character != '/' => {
                    next.insert(state);
                }
                Some(Token::Any) => {
                    next.insert(state);
                }
                _ => {}
            }
        }
        next
    }

    /// The states reachable without reading a character: a wildcard may
    /// match nothing.
    fn closure(&self, mut states: States) -> States {
        let mut pending: Vec<usize> = states.iter().copied().collect();
        while let Some(state) = pending.pop() {
            if matches!(self.tokens.get(state), Some(Token::Star | Token::Any)) && states.insert(state + 1) {
                pending.push(state + 1);
            }
        }
        states
    }
}

/// The characters that can tell two globs apart: their literals, `/`, and
/// one character neither names.
fn alphabet(a: &Glob, b: &Glob) -> Vec<char> {
    let mut characters: BTreeSet<char> = ['/'].into_iter().collect();
    for token in a.tokens.iter().chain(&b.tokens) {
        if let Token::Literal(character) = token {
            characters.insert(*character);
        }
    }
    let other = ('\u{e000}'..='\u{f8ff}')
        .find(|character| !characters.contains(character))
        .unwrap_or('\u{10ffff}');
    characters.insert(other);
    characters.into_iter().collect()
}

#[cfg(test)]
mod tests {
    use super::Glob;

    fn glob(text: &str) -> Glob {
        Glob::parse(text).unwrap()
    }

    #[test]
    fn wildcards_match_within_and_across_segments() {
        assert!(glob("packages/renderers/*").matches("packages/renderers/graph"));
        assert!(!glob("packages/renderers/*").matches("packages/renderers/graph/src"));
        assert!(glob("packages/renderers/**").matches("packages/renderers/graph/src"));
        assert!(!glob("packages/renderers/**").matches("packages/renderer"));
        assert!(glob("@githubnext/projections-skin-*").matches("@githubnext/projections-skin-primer"));
        assert!(glob("lucide-react").matches("lucide-react"));
        assert!(!glob("lucide-react").matches("lucide"));
        assert!(glob("*").matches(""));
        assert!(Glob::parse("a/***").is_err());
    }

    #[test]
    fn overlap_and_cover_are_decided() {
        assert!(glob("packages/renderers/sdk").overlaps(&glob("packages/renderers/*")));
        assert!(!glob("packages/renderers/*").overlaps(&glob("packages/host/*")));
        assert!(glob("a/*").overlaps(&glob("*/b")));
        assert!(!glob("a/*").overlaps(&glob("b/**")));
        assert!(glob("packages/renderers/*").covers(&glob("packages/renderers/sdk")));
        assert!(!glob("packages/renderers/sdk").covers(&glob("packages/renderers/*")));
        assert!(glob("**").covers(&glob("a/*/b")));
        assert!(!glob("*").covers(&glob("a/b")));
        assert!(glob("projections-*").covers(&glob("projections-extractor-*")));
        assert!(!glob("projections-extractor-*").covers(&glob("projections-*")));
    }
}
