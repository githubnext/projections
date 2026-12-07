//! The directives of a file, read line by line: `#if`, `#elif`, `#else` and `#endif` groups, and the `#define` and
//! `#undef` that set symbols for the rest of it.

use super::directives::{Condition, Symbols};

/// One `#if … #endif`: whether what encloses it is read at all, and its branches so far, each with its own condition.
struct Group {
    enclosing: bool,
    branches: Vec<Condition>,
}

impl Group {
    /// The current branch's condition: its own, and that no earlier branch's was taken.
    fn current(&self) -> Condition {
        let Some((own, earlier)) = self.branches.split_last() else {
            return Condition::True;
        };
        if !self.enclosing {
            return Condition::False;
        }
        Condition::and(earlier.iter().cloned().map(Condition::not).chain([own.clone()]).collect())
    }
}

/// The directives of a file, read line by line: which lines are skipped, and under which conditions the rest are.
pub(crate) struct Preprocessor {
    symbols: Symbols,
    groups: Vec<Group>,
}

impl Preprocessor {
    pub fn new(symbols: &Symbols) -> Self {
        Self {
            symbols: symbols.clone(),
            groups: Vec::new(),
        }
    }

    /// Whether the lines after the last directive are read.
    pub fn live(&self) -> bool {
        self.groups.last().is_none_or(|group| group.current() != Condition::False)
    }

    /// The conditions that the lines after the last directive are read under, outermost first, each an operand of
    /// `&&`.
    pub fn clauses(&self) -> Vec<String> {
        let mut clauses: Vec<String> = Vec::new();
        for group in &self.groups {
            if let Condition::Depends(node) = group.current() {
                for clause in node.clauses() {
                    if !clauses.contains(&clause) {
                        clauses.push(clause);
                    }
                }
            }
        }
        clauses
    }

    /// Reads a directive line (`#if X`); other directives (`#region`, `#pragma`, `#:project`) change nothing.
    pub fn directive(&mut self, line: &str) {
        let line = line.trim_start().trim_start_matches('#').trim_start();
        let word_end = line.find(|character: char| !character.is_ascii_alphabetic()).unwrap_or(line.len());
        let (word, rest) = line.split_at(word_end);
        let live = self.live();
        match word {
            "if" => self.groups.push(Group {
                enclosing: live,
                branches: vec![self.symbols.evaluate(rest)],
            }),
            "elif" | "else" => {
                let own = if word == "elif" {
                    self.symbols.evaluate(rest)
                } else {
                    Condition::True
                };
                if let Some(group) = self.groups.last_mut() {
                    group.branches.push(own);
                }
            }
            "endif" => {
                self.groups.pop();
            }
            "define" | "undef" if live => {
                let Some(symbol) = rest.split_whitespace().next().map(str::to_owned) else {
                    return;
                };
                if word == "define" {
                    self.symbols.undefined.remove(&symbol);
                    self.symbols.defined.insert(symbol);
                } else {
                    self.symbols.defined.remove(&symbol);
                    self.symbols.undefined.insert(symbol);
                }
            }
            _ => {}
        }
    }
}
