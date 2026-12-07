//! A migration's lists (its `operations` and `dependencies`), as Python
//! builds them from what its module writes: a list or tuple literal, and the
//! forms built from the module's own literals: a module-level list it names,
//! a concatenation (`A + B`), a starred item (`*A`, `*[… for …]`) and a list
//! comprehension over literal items, filtered by comparisons with literals.
//! Nothing is called: anything else (a function's result, a condition on
//! something other than literals) can't be read statically, and says why.

use crate::python::{Clause, Comparison, Comprehension, Condition, Expr, Module, Target, render};
use std::cell::Cell;
use std::collections::BTreeMap;

/// Nested names, concatenations and comprehensions a list is read through, at most.
const DEPTH: usize = 32;
/// Items a list is read to, at most.
const LIMIT: usize = 10_000;
/// Steps (items read, a comprehension's bindings tried) reading a list takes, at most.
const BUDGET: usize = 100_000;

type Bindings = BTreeMap<String, Expr>;

/// Where a name is read: the module's assignments before `line` give its
/// value, and the statements before `until` may have changed that value (a
/// list's alias sees what changes the list until the alias is used).
#[derive(Clone, Copy)]
struct At {
    line: usize,
    until: usize,
}

/// The items `value` lists, in a class defined at `line` of `module` (which
/// sees the module's assignments before it); else why they can't be read.
pub fn read(value: &Expr, module: &Module, line: usize) -> Result<Vec<Expr>, String> {
    let mut items = Vec::new();
    let reader = Reader {
        module,
        steps: Cell::new(0),
    };
    reader.sequence(value, &Bindings::new(), At { line, until: line }, 0, &mut items)?;
    Ok(items)
}

struct Reader<'a> {
    module: &'a Module,
    steps: Cell<usize>,
}

impl Reader<'_> {
    fn step(&self) -> Result<(), String> {
        self.steps.set(self.steps.get() + 1);
        if self.steps.get() > BUDGET {
            return Err(format!("reading it takes more than {BUDGET} steps"));
        }
        Ok(())
    }

    /// The value the module's top-level assignment gives `name`, and where
    /// what it names is read: through an alias (`ALIAS = OPS`), the same list,
    /// changed until `at.until`; through anything else, a new value.
    fn lookup(&self, name: &str, at: At) -> Result<Option<(&Expr, At)>, String> {
        let Some((value, assigned)) = self.module.value(name, at.line) else {
            return Ok(None);
        };
        if let Some(changed) = self.module.changed(name, assigned, at.until) {
            return Err(format!("{name} may be changed at line {changed}, after it is assigned"));
        }
        let until = if matches!(value, Expr::Name(_)) { at.until } else { assigned };
        Ok(Some((value, At { line: assigned, until })))
    }

    /// Appends the items `value` lists to `items`.
    fn sequence(&self, value: &Expr, bound: &Bindings, at: At, depth: usize, items: &mut Vec<Expr>) -> Result<(), String> {
        self.step()?;
        if depth > DEPTH {
            return Err(format!("{} nests too deeply", render(value)));
        }
        match value {
            Expr::List(list) | Expr::Tuple(list) | Expr::Set(list) => {
                for item in list {
                    self.step()?;
                    match item {
                        Expr::Starred(inner) => self.sequence(inner, bound, at, depth + 1, items)?,
                        other => push(items, substitute(other, bound))?,
                    }
                }
                Ok(())
            }
            Expr::Sum(operands, _) => {
                for operand in operands {
                    self.sequence(operand, bound, at, depth + 1, items)?;
                }
                Ok(())
            }
            Expr::Name(name) => match bound.get(name) {
                Some(value) => self.sequence(value, &Bindings::new(), at, depth + 1, items),
                None => match self.lookup(name, at)? {
                    Some((value, at)) => self.sequence(value, &Bindings::new(), at, depth + 1, items),
                    None => Err(format!("{name} isn't a list the module assigns before using it")),
                },
            },
            Expr::Comprehension(comprehension) => {
                self.comprehension(comprehension, &comprehension.clauses, bound.clone(), at, depth + 1, items)
            }
            other => Err(format!("{} isn't a list", render(other))),
        }
    }

    /// Appends the comprehension's elements for each binding its `clauses` make.
    fn comprehension(
        &self,
        comprehension: &Comprehension,
        clauses: &[Clause],
        bound: Bindings,
        at: At,
        depth: usize,
        items: &mut Vec<Expr>,
    ) -> Result<(), String> {
        self.step()?;
        match clauses.split_first() {
            None => push(items, substitute(&comprehension.element, &bound)),
            Some((Clause::For(target, iterable), rest)) => {
                let mut values = Vec::new();
                self.sequence(iterable, &bound, at, depth + 1, &mut values)?;
                for value in values {
                    // A name binds only what is known statically: literals, and containers of them.
                    if !fixed(&value) {
                        return Err(format!("{} isn't a literal", render(&value)));
                    }
                    let mut inner = bound.clone();
                    match target {
                        Target::Name(name) => {
                            inner.insert(name.clone(), value);
                        }
                        Target::Unpack(names) => match value.items() {
                            Some(parts) if parts.len() == names.len() => {
                                inner.extend(names.iter().cloned().zip(parts.iter().cloned()));
                            }
                            _ => return Err(format!("{} doesn't unpack into {}", render(&value), names.join(", "))),
                        },
                    }
                    self.comprehension(comprehension, rest, inner, at, depth, items)?;
                }
                Ok(())
            }
            Some((Clause::If(condition), rest)) => {
                if self.holds(condition, &bound, at, depth)? {
                    self.comprehension(comprehension, rest, bound, at, depth, items)?;
                }
                Ok(())
            }
        }
    }

    fn holds(&self, condition: &Condition, bound: &Bindings, at: At, depth: usize) -> Result<bool, String> {
        let (left, comparison, right) = match condition {
            Condition::Compare(left, comparison, right) => (left, comparison, right),
            Condition::Opaque(text) => return Err(format!("the condition {text} isn't a comparison with a literal")),
        };
        let left = self.literal(left, bound, at)?;
        match comparison {
            Comparison::Equal | Comparison::NotEqual => {
                let right = self.literal(right, bound, at)?;
                Ok(equal(&left, &right)? == (*comparison == Comparison::Equal))
            }
            Comparison::In | Comparison::NotIn => {
                let mut values = Vec::new();
                self.sequence(right, bound, at, depth + 1, &mut values)?;
                let mut found = false;
                for value in &values {
                    // Each member must be a literal where the list is built.
                    if Literal::of(value).is_none() {
                        return Err(format!("{} isn't a literal", render(value)));
                    }
                    found |= equal(&left, value)?;
                }
                Ok(found == (*comparison == Comparison::In))
            }
        }
    }

    /// A comparison's operand as the literal it is or names.
    fn literal(&self, expr: &Expr, bound: &Bindings, at: At) -> Result<Expr, String> {
        let value = match expr {
            Expr::Name(name) => match bound.get(name) {
                Some(value) => value.clone(),
                None => self.lookup(name, at)?.map_or_else(|| expr.clone(), |(value, _)| value.clone()),
            },
            other => other.clone(),
        };
        match Literal::of(&value) {
            Some(_) => Ok(value),
            None => Err(format!("{} isn't a literal", render(expr))),
        }
    }
}

fn push(items: &mut Vec<Expr>, item: Expr) -> Result<(), String> {
    if items.len() >= LIMIT {
        return Err(format!("it lists more than {LIMIT} items"));
    }
    items.push(item);
    Ok(())
}

/// A literal's value, as Python compares it: `True` and `False` are the integers 1 and 0.
#[derive(PartialEq)]
enum Literal<'a> {
    Str(&'a str),
    Int(i128),
    Float(f64),
    None,
}

impl<'a> Literal<'a> {
    /// The literal `expr` is; `None` for anything else, or a number it can't read exactly (a complex number).
    fn of(expr: &'a Expr) -> Option<Self> {
        Some(match expr {
            Expr::Str(text) => Literal::Str(text),
            Expr::Bool(value) => Literal::Int(i128::from(*value)),
            Expr::None => Literal::None,
            Expr::Number(text) => {
                let plain = text.replace('_', "").to_lowercase();
                let (sign, digits) = match plain.strip_prefix('-') {
                    Some(rest) => (-1, rest.to_owned()),
                    None => (1, plain.clone()),
                };
                let radix = |prefix: &str, radix: u32| digits.strip_prefix(prefix).map(|d| i128::from_str_radix(d, radix));
                if let Some(parsed) = radix("0x", 16).or_else(|| radix("0o", 8)).or_else(|| radix("0b", 2)) {
                    Literal::Int(sign * parsed.ok()?)
                } else if digits.contains(['.', 'e']) || digits.contains("inf") || digits.contains("nan") {
                    Literal::Float(plain.parse().ok()?)
                } else if digits.ends_with('j') {
                    return None;
                } else {
                    Literal::Int(sign * digits.parse::<i128>().ok()?)
                }
            }
            _ => return None,
        })
    }
}

/// Whether `expr` is known statically: a literal, or a container of them.
fn fixed(expr: &Expr) -> bool {
    match expr {
        Expr::List(items) | Expr::Tuple(items) | Expr::Set(items) => items.iter().all(fixed),
        Expr::Dict(pairs) => pairs.iter().all(|(key, value)| fixed(key) && fixed(value)),
        other => Literal::of(other).is_some(),
    }
}

/// Whether two literals are equal, as Python's `==` says; an error where that can't be established exactly.
fn equal(left: &Expr, right: &Expr) -> Result<bool, String> {
    let unreadable = |expr: &Expr| format!("{} can't be compared exactly", render(expr));
    let a = Literal::of(left).ok_or_else(|| unreadable(left))?;
    let b = Literal::of(right).ok_or_else(|| unreadable(right))?;
    Ok(match (&a, &b) {
        (Literal::Int(i), Literal::Float(f)) | (Literal::Float(f), Literal::Int(i)) => {
            // Integers beyond 2^53 don't convert to a float exactly.
            if i.unsigned_abs() > 1 << 53 {
                return Err(format!("{} and {} can't be compared exactly", render(left), render(right)));
            }
            *i as f64 == *f
        }
        _ => a == b,
    })
}

/// `expr` with the names a comprehension binds replaced by their values.
fn substitute(expr: &Expr, bound: &Bindings) -> Expr {
    if bound.is_empty() {
        return expr.clone();
    }
    let all = |items: &[Expr]| items.iter().map(|item| substitute(item, bound)).collect();
    match expr {
        Expr::Name(name) => bound.get(name).cloned().unwrap_or_else(|| expr.clone()),
        Expr::Attribute(base, name) => Expr::Attribute(Box::new(substitute(base, bound)), name.clone()),
        Expr::Call(call) => {
            let mut call = call.clone();
            call.function = Box::new(substitute(&call.function, bound));
            call.args = all(&call.args);
            call.kwargs = call
                .kwargs
                .iter()
                .map(|(key, value)| (key.clone(), substitute(value, bound)))
                .collect();
            Expr::Call(call)
        }
        Expr::List(items) => Expr::List(all(items)),
        Expr::Tuple(items) => Expr::Tuple(all(items)),
        Expr::Set(items) => Expr::Set(all(items)),
        Expr::Dict(pairs) => Expr::Dict(
            pairs
                .iter()
                .map(|(key, value)| (substitute(key, bound), substitute(value, bound)))
                .collect(),
        ),
        Expr::Starred(item) => Expr::Starred(Box::new(substitute(item, bound))),
        Expr::Sum(operands, text) => Expr::Sum(all(operands), text.clone()),
        // A nested comprehension's own names shadow the outer ones.
        Expr::Comprehension(comprehension) => {
            let mut inner = bound.clone();
            for clause in &comprehension.clauses {
                if let Clause::For(target, _) = clause {
                    for name in target.names() {
                        inner.remove(name);
                    }
                }
            }
            Expr::Comprehension(Box::new(Comprehension {
                element: substitute(&comprehension.element, &inner),
                clauses: comprehension.clauses.clone(),
                text: comprehension.text.clone(),
            }))
        }
        _ => expr.clone(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::python::parse;

    fn operations(source: &str) -> Result<Vec<String>, String> {
        let module = parse(source, "m.py", "app.migrations").unwrap();
        let class = module.classes.iter().find(|c| c.name == "Migration").unwrap();
        read(class.get("operations").unwrap(), &module, class.line).map(|items| items.iter().map(render).collect())
    }

    #[test]
    fn reads_concatenated_module_level_lists() {
        let source = "A = [op('a')]\nB = (op('b'),)\nC = [op('c')]\n\nclass Migration:\n    operations = (\n        A\n        + B\n        + C\n    )\n";
        assert_eq!(operations(source).unwrap(), [r#"op("a")"#, r#"op("b")"#, r#"op("c")"#]);
    }

    #[test]
    fn reads_starred_lists_and_comprehensions_over_literals() {
        let source = "MODELS = ('region', 'site', 'rack')\nFIELDS = ('lft', 'rght')\n\nclass Migration:\n    operations = [\n        first(),\n        *[add(model_name=m, name='path') for m in MODELS if m != 'site'],\n        *[remove(m, f) for m in MODELS for f in FIELDS if m in ('rack',)],\n        *[pair(a, b) for a, b in [('x', 1), ('y', 2)]],\n        *MODELS[:0],\n    ]\n";
        assert_eq!(
            operations(source).unwrap_err(),
            "MODELS[:0] isn't a list",
            "a subscript is never evaluated"
        );
        let source = source.replace("        *MODELS[:0],\n", "");
        assert_eq!(
            operations(&source).unwrap(),
            [
                "first()",
                r#"add(model_name="region", name="path")"#,
                r#"add(model_name="rack", name="path")"#,
                r#"remove("rack", "lft")"#,
                r#"remove("rack", "rght")"#,
                r#"pair("x", 1)"#,
                r#"pair("y", 2)"#,
            ]
        );
    }

    #[test]
    fn says_why_a_list_can_t_be_read() {
        let one = |value: &str| operations(&format!("class Migration:\n    operations = {value}\n")).unwrap_err();
        assert_eq!(one("build()"), "build() isn't a list");
        assert_eq!(one("OPS"), "OPS isn't a list the module assigns before using it");
        assert_eq!(
            one("[op(m) for m in ('a',) if m.startswith('a')]"),
            "the condition m.startswith('a') isn't a comparison with a literal"
        );
        assert_eq!(one("[op(m) for m in models()]"), "models() isn't a list");
        // A name assigned after the class isn't one the class can use.
        assert_eq!(
            operations("class Migration:\n    operations = OPS\n\nOPS = []\n").unwrap_err(),
            "OPS isn't a list the module assigns before using it"
        );
    }

    #[test]
    fn compares_literals_as_python_does_and_unpacks_as_the_target_is_written() {
        let one = |value: &str| operations(&format!("SKIP = 'site'\n\nclass Migration:\n    operations = {value}\n"));
        assert_eq!(one("[op(m) for m in (1, 2) if m == True]").unwrap(), ["op(1)"]);
        assert_eq!(
            one("[op(m) for m in (0x10, 1.5) if m in (16.0, 3/2)]").unwrap_err(),
            "3/2 isn't a literal"
        );
        assert_eq!(
            one("[op(m) for m in (0x10, 1.5) if m in (16.0, 1.5)]").unwrap(),
            ["op(0x10)", "op(1.5)"]
        );
        assert_eq!(
            one("[op(m) for m in (9007199254740993,) if m == 9007199254740992]").unwrap(),
            Vec::<String>::new()
        );
        assert_eq!(
            one("[op(m) for m in (9007199254740993,) if m == 9007199254740992.0]").unwrap_err(),
            "9007199254740993 and 9007199254740992.0 can't be compared exactly"
        );
        // A member must be a literal: a name isn't resolved where the list is built.
        assert_eq!(
            one("[op(m) for m in ('site',) if m not in (SKIP,)]").unwrap_err(),
            "SKIP isn't a literal"
        );
        assert_eq!(one("[op(m) for m in ('site', 'rack') if m != SKIP]").unwrap(), [r#"op("rack")"#]);
        assert_eq!(one("[op(m) for (m,) in [('Region',)]]").unwrap(), [r#"op("Region")"#]);
        assert_eq!(one("[op(m) for (m) in ['Region']]").unwrap(), [r#"op("Region")"#]);
        assert_eq!(one("[op(m) for m, in ['ab']]").unwrap_err(), r#""ab" doesn't unpack into m"#);
    }

    #[test]
    fn a_list_the_module_changes_after_assigning_it_isn_t_read() {
        let changed = |change: &str| operations(&format!("OPS = [op('a')]\n{change}\n\nclass Migration:\n    operations = OPS\n"));
        for (change, line) in [
            ("OPS += [op('b')]", 2),
            ("OPS.append(op('b'))", 2),
            ("OPS[0] = op('b')", 2),
            ("A = OPS = []", 2),
            ("del OPS", 2),
            ("if FLAG: OPS = []", 2),
            ("if FLAG:\n    pass\nelse:\n    OPS = []", 5),
            ("for OPS in ([],):\n    pass", 2),
        ] {
            assert_eq!(
                changed(change).unwrap_err(),
                format!("OPS may be changed at line {line}, after it is assigned"),
                "{change}"
            );
        }
        // A reassignment reads the value it is built from.
        assert_eq!(changed("OPS = OPS + [op('b')]").unwrap(), [r#"op("a")"#, r#"op("b")"#]);
    }

    #[test]
    fn a_comprehension_binds_only_literals_and_an_alias_sees_its_list_s_changes() {
        let one = |value: &str| operations(&format!("class Migration:\n    operations = {value}\n"));
        assert_eq!(one("[op(n) for n in [make_name()]]").unwrap_err(), "make_name() isn't a literal");
        assert_eq!(
            one("[op(n) for n, m in [('a', make())]]").unwrap_err(),
            r#"("a", make()) isn't a literal"#
        );
        let source = |change: &str| {
            operations(&format!(
                "OPS = [op('a')]\nALIAS = OPS\nCOPY = [*OPS]\n{change}\n\nclass Migration:\n    operations = ALIAS + COPY\n"
            ))
        };
        assert_eq!(
            source("OPS.append(op('b'))").unwrap_err(),
            "OPS may be changed at line 4, after it is assigned"
        );
        // Rebinding the name leaves the list the alias holds as it was.
        assert_eq!(source("OPS = []").unwrap(), [r#"op("a")"#, r#"op("a")"#]);
    }

    #[test]
    fn reading_a_list_takes_a_bounded_number_of_steps() {
        let models: Vec<String> = (0..100).map(|n| format!("'m{n}'")).collect();
        let source = format!(
            "N = ({},)\n\nclass Migration:\n    operations = [op(a) for a in N for b in N for c in N if a == 'absent']\n",
            models.join(", ")
        );
        assert_eq!(operations(&source).unwrap_err(), "reading it takes more than 100000 steps");
        // Empty lists concatenated: every list read is a step.
        let mut lines = vec!["A0 = []".to_owned()];
        for n in 1..8 {
            lines.push(format!("A{n} = {}", vec![format!("A{}", n - 1); 10].join(" + ")));
        }
        let source = format!("{}\n\nclass Migration:\n    operations = A7\n", lines.join("\n"));
        assert_eq!(operations(&source).unwrap_err(), "reading it takes more than 100000 steps");
    }
}
