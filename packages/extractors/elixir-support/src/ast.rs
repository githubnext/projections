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

/// `text` on one line, its runs of whitespace collapsed and its comments removed outside strings.
pub fn compact(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut quote = None;
    let mut escaped = false;
    let mut space = false;
    let mut comment = false;
    let mut previous = ' ';
    for c in text.chars() {
        let before = std::mem::replace(&mut previous, c);
        if comment {
            if c == '\n' {
                comment = false;
                space = true;
            }
            continue;
        }
        if let Some(q) = quote {
            out.push(c);
            if escaped {
                escaped = false;
            } else if c == '\\' {
                escaped = true;
            } else if c == q {
                quote = None;
            }
            continue;
        }
        if c.is_whitespace() {
            space = true;
            continue;
        }
        // A comment starts at a `#` after whitespace; elsewhere (`~s(#fff)`, `?#`) it is text.
        if c == '#' && before.is_whitespace() {
            comment = true;
            continue;
        }
        if space && !out.is_empty() && !matches!(c, ')' | ']' | '}' | ',') && !out.ends_with(['(', '[', '{']) {
            out.push(' ');
        }
        space = false;
        if c == '"' {
            quote = Some(c);
        }
        out.push(c);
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
    }
}
