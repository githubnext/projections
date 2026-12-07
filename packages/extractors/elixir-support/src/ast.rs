//! The syntax tree of the Elixir the readers understand. Every expression keeps
//! its line and source text, so a reader can quote what it can't evaluate.

#[derive(Clone, Debug, PartialEq)]
pub enum Kind {
    Nil,
    Bool(bool),
    /// `:name`, `:"quoted name"`, or a keyword key's atom.
    Atom(String),
    /// A string; an interpolated one (`"/#{name}"`) keeps its text undecoded.
    Str {
        value: String,
        interpolated: bool,
    },
    /// `'text'`.
    Charlist(String),
    /// A number as written, without `_` separators.
    Number(String),
    /// `~w(a b)a`: its letter or letters, its content and its modifiers.
    Sigil {
        letter: String,
        content: String,
        modifiers: String,
    },
    /// A module name, such as `MyAppWeb.PageController` or `__MODULE__`'s
    /// segments joined with `.` (an alias whose head is `__MODULE__` keeps it).
    Alias(String),
    /// A variable or a call without arguments or parentheses (`timestamps`).
    Var(String),
    /// `@name` or `@name value`.
    Attribute {
        name: String,
        value: Option<Box<Expr>>,
    },
    List(Vec<Arg>),
    Tuple(Vec<Arg>),
    /// `%{...}` or `%Struct{...}`: entries are `key: value` pairs or `key => value` operators.
    Map {
        r#struct: Option<Box<Expr>>,
        entries: Vec<Arg>,
    },
    Call(Call),
    /// A binary operator: `a |> b`, `a == b`, `default \\ nil`, `x -> y`.
    Binary {
        op: String,
        left: Box<Expr>,
        right: Box<Expr>,
    },
    /// A unary operator: `-1`, `not x`, `&fun/1`, `^pinned`.
    Unary {
        op: String,
        operand: Box<Expr>,
    },
    /// `fn ... end`, its clauses as statements.
    Fn(Vec<Expr>),
    /// Anything else (`<<...>>`, a parenthesized block), kept as text.
    Other,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Expr {
    pub kind: Kind,
    pub line: usize,
    /// The source text, as written.
    pub text: String,
}

/// An argument or a list, tuple or map item: positional, or a keyword pair (`only: [:index]`).
#[derive(Clone, Debug, PartialEq)]
pub enum Arg {
    Positional(Expr),
    Pair(String, Expr),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Call {
    /// The module or value it's called on: `Mix` in `Mix.env()`.
    pub receiver: Option<Box<Expr>>,
    pub name: String,
    pub args: Vec<Arg>,
    /// The `do`/`end` block, or the `do:` keyword's value as a one-statement block.
    pub block: Option<Block>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Block {
    pub body: Vec<Expr>,
    /// `else`, `rescue`, `catch` and `after`, with their statements.
    pub sections: Vec<(String, Vec<Expr>)>,
}

impl Block {
    /// The statements of a section such as `else`.
    pub fn section(&self, name: &str) -> Option<&[Expr]> {
        self.sections
            .iter()
            .find(|(section, _)| section == name)
            .map(|(_, body)| body.as_slice())
    }
}

/// A keyword list's value for `key`.
pub fn keyword<'a>(items: &'a [Arg], key: &str) -> Option<&'a Expr> {
    items.iter().find_map(|item| match item {
        Arg::Pair(name, value) if name == key => Some(value),
        _ => None,
    })
}

impl Expr {
    /// The name, arguments and block of a call, local or remote; a bare name (`timestamps`) is a call without them.
    pub fn call(&self) -> Option<(&str, &[Arg], Option<&Block>)> {
        match &self.kind {
            Kind::Call(call) => Some((&call.name, &call.args, call.block.as_ref())),
            Kind::Var(name) => Some((name, &[], None)),
            _ => None,
        }
    }

    /// A local call's name, arguments and block: one with no receiver.
    pub fn local_call(&self) -> Option<(&str, &[Arg], Option<&Block>)> {
        match &self.kind {
            Kind::Call(call) if call.receiver.is_some() => None,
            _ => self.call(),
        }
    }

    pub fn atom(&self) -> Option<&str> {
        match &self.kind {
            Kind::Atom(atom) => Some(atom),
            _ => None,
        }
    }

    /// A string without interpolation.
    pub fn string(&self) -> Option<&str> {
        match &self.kind {
            Kind::Str {
                value,
                interpolated: false,
            } => Some(value),
            _ => None,
        }
    }

    pub fn alias(&self) -> Option<&str> {
        match &self.kind {
            Kind::Alias(alias) => Some(alias),
            _ => None,
        }
    }

    pub fn bool(&self) -> Option<bool> {
        match &self.kind {
            Kind::Bool(value) => Some(*value),
            _ => None,
        }
    }

    /// The items of a list literal.
    pub fn list(&self) -> Option<&[Arg]> {
        match &self.kind {
            Kind::List(items) => Some(items),
            _ => None,
        }
    }

    /// The atoms a value names: one atom, a list of atoms, or a `~w(...)a` sigil. `None` if it holds anything else.
    pub fn atoms(&self) -> Option<Vec<String>> {
        match &self.kind {
            Kind::Atom(atom) => Some(vec![atom.clone()]),
            Kind::List(items) => items
                .iter()
                .map(|item| match item {
                    Arg::Positional(expr) => expr.atom().map(str::to_owned),
                    Arg::Pair(..) => None,
                })
                .collect(),
            Kind::Sigil {
                letter,
                content,
                modifiers,
            } if (letter == "w" || letter == "W") && modifiers == "a" && !content.contains("#{") => {
                Some(content.split_whitespace().map(str::to_owned).collect())
            }
            _ => None,
        }
    }

    /// The source text on one line, with runs of whitespace collapsed.
    pub fn compact(&self) -> String {
        compact(&self.text)
    }
}

/// The closing delimiter of a sigil opened with `open`.
fn sigil_close(open: char) -> Option<char> {
    Some(match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '<' => '>',
        '"' | '\'' | '|' | '/' => open,
        _ => return None,
    })
}

/// `text` on one line: runs of whitespace collapsed and comments removed outside strings, charlists and sigils,
/// which are kept as written.
pub fn compact(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let mut out = String::with_capacity(text.len());
    let mut space = false;
    let mut index = 0;
    // Copies a literal from `index` through its closing `close` (a heredoc's three), escapes included.
    let literal = |out: &mut String, index: &mut usize, close: char| {
        let triple = chars.get(*index..*index + 3) == Some(&[close, close, close][..]) && matches!(close, '"' | '\'');
        let opening = if triple { 3 } else { 1 };
        for c in &chars[*index..*index + opening] {
            out.push(*c);
        }
        *index += opening;
        while *index < chars.len() {
            let c = chars[*index];
            if c == '\\' && *index + 1 < chars.len() {
                out.push(c);
                out.push(chars[*index + 1]);
                *index += 2;
                continue;
            }
            if triple {
                if chars.get(*index..*index + 3) == Some(&[close, close, close][..]) {
                    out.extend([close, close, close]);
                    *index += 3;
                    return;
                }
            } else if c == close {
                out.push(c);
                *index += 1;
                return;
            }
            out.push(if c == '\n' && !triple { ' ' } else { c });
            *index += 1;
        }
    };
    while index < chars.len() {
        let c = chars[index];
        let previous = index.checked_sub(1).map(|i| chars[i]);
        if c.is_whitespace() {
            space = true;
            index += 1;
            continue;
        }
        // A comment starts at a `#` after whitespace, and runs to the end of its line.
        if c == '#' && previous.is_none_or(char::is_whitespace) {
            while index < chars.len() && chars[index] != '\n' {
                index += 1;
            }
            continue;
        }
        if space && !out.is_empty() && !matches!(c, ')' | ']' | '}' | ',') && !out.ends_with(['(', '[', '{']) {
            out.push(' ');
        }
        space = false;
        // `?"` and `?'` are characters, not the start of a string.
        if (c == '"' || c == '\'') && previous != Some('?') {
            literal(&mut out, &mut index, c);
            continue;
        }
        if c == '~' && chars.get(index + 1).is_some_and(char::is_ascii_alphabetic) {
            let mut end = index + 1;
            while chars.get(end).is_some_and(char::is_ascii_alphabetic) {
                end += 1;
            }
            if let Some(close) = chars.get(end).copied().and_then(sigil_close) {
                out.extend(&chars[index..end]);
                index = end;
                literal(&mut out, &mut index, close);
                continue;
            }
        }
        out.push(c);
        index += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    #[test]
    fn compacts_whitespace_outside_strings() {
        assert_eq!(super::compact("[\n  :a,\n  :b\n]"), "[:a, :b]");
        assert_eq!(super::compact("foo(\"a  b\",\n  1)"), "foo(\"a  b\", 1)");
        assert_eq!(super::compact("[:a, # first\n :b, \"#{x}\"]"), "[:a, :b, \"#{x}\"]");
        assert_eq!(super::compact("default: ~s(#fff)"), "default: ~s(#fff)");
        assert_eq!(
            super::compact("default: ~s(order #42), x: 'a #b'"),
            "default: ~s(order #42), x: 'a #b'"
        );
        assert_eq!(super::compact("[?\", # quote\n :a]"), "[?\", :a]");
    }
}
