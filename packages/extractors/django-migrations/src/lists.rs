//! A migration's lists (its `operations` and `dependencies`), as Python
//! builds them from what its module writes: a list or tuple literal, and the
//! forms built from the module's own literals: a module-level list it names,
//! a concatenation (`A + B`), a starred item (`*A`, `*[… for …]`) and a list
//! comprehension over literal items, filtered by comparisons with literals.
//! Nothing is called: anything else (a function's result, a condition on
//! something other than literals) can't be read statically, and says why.

use crate::python::{Clause, Comparison, Comprehension, Condition, Expr, Module, render};
use std::collections::BTreeMap;

/// Nested names, concatenations and comprehensions a list is read through, at most.
const DEPTH: usize = 32;
/// Items a list is read to, at most.
const LIMIT: usize = 10_000;

type Bindings = BTreeMap<String, Expr>;

/// The items `value` lists, in a class defined at `line` of `module` (which
/// sees the module's assignments before it); else why they can't be read.
pub fn read(value: &Expr, module: &Module, line: usize) -> Result<Vec<Expr>, String> {
    let mut items = Vec::new();
    Reader { module }.sequence(value, &Bindings::new(), line, 0, &mut items)?;
    Ok(items)
}

struct Reader<'a> {
    module: &'a Module,
}

impl Reader<'_> {
    /// Appends the items `value` lists to `items`.
    fn sequence(&self, value: &Expr, bound: &Bindings, line: usize, depth: usize, items: &mut Vec<Expr>) -> Result<(), String> {
        if depth > DEPTH {
            return Err(format!("{} nests too deeply", render(value)));
        }
        match value {
            Expr::List(list) | Expr::Tuple(list) | Expr::Set(list) => {
                for item in list {
                    match item {
                        Expr::Starred(inner) => self.sequence(inner, bound, line, depth + 1, items)?,
                        other => push(items, substitute(other, bound))?,
                    }
                }
                Ok(())
            }
            Expr::Sum(operands, _) => {
                for operand in operands {
                    self.sequence(operand, bound, line, depth + 1, items)?;
                }
                Ok(())
            }
            Expr::Name(name) => match bound.get(name) {
                Some(value) => self.sequence(value, &Bindings::new(), line, depth + 1, items),
                None => match self.module.value(name, line) {
                    Some((value, at)) => self.sequence(value, &Bindings::new(), at, depth + 1, items),
                    None => Err(format!("{name} isn't a list the module assigns before using it")),
                },
            },
            Expr::Comprehension(comprehension) => {
                self.comprehension(comprehension, &comprehension.clauses, bound.clone(), line, depth + 1, items)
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
        line: usize,
        depth: usize,
        items: &mut Vec<Expr>,
    ) -> Result<(), String> {
        match clauses.split_first() {
            None => push(items, substitute(&comprehension.element, &bound)),
            Some((Clause::For(names, iterable), rest)) => {
                let mut values = Vec::new();
                self.sequence(iterable, &bound, line, depth + 1, &mut values)?;
                for value in values {
                    let mut inner = bound.clone();
                    match names.as_slice() {
                        [name] => {
                            inner.insert(name.clone(), value);
                        }
                        _ => match value.items() {
                            Some(parts) if parts.len() == names.len() => {
                                inner.extend(names.iter().cloned().zip(parts.iter().cloned()));
                            }
                            _ => return Err(format!("{} doesn't unpack into {}", render(&value), names.join(", "))),
                        },
                    }
                    self.comprehension(comprehension, rest, inner, line, depth, items)?;
                }
                Ok(())
            }
            Some((Clause::If(condition), rest)) => {
                if self.holds(condition, &bound, line, depth)? {
                    self.comprehension(comprehension, rest, bound, line, depth, items)?;
                }
                Ok(())
            }
        }
    }

    fn holds(&self, condition: &Condition, bound: &Bindings, line: usize, depth: usize) -> Result<bool, String> {
        let (left, comparison, right) = match condition {
            Condition::Compare(left, comparison, right) => (left, comparison, right),
            Condition::Opaque(text) => return Err(format!("the condition {text} isn't a comparison with a literal")),
        };
        let left = self.literal(left, bound, line)?;
        match comparison {
            Comparison::Equal | Comparison::NotEqual => {
                let right = self.literal(right, bound, line)?;
                Ok(equal(&left, &right) == (*comparison == Comparison::Equal))
            }
            Comparison::In | Comparison::NotIn => {
                let mut values = Vec::new();
                self.sequence(right, bound, line, depth + 1, &mut values)?;
                let found = values.iter().any(|value| equal(&left, value));
                Ok(found == (*comparison == Comparison::In))
            }
        }
    }

    /// A comparison's operand as the literal it is or names.
    fn literal(&self, expr: &Expr, bound: &Bindings, line: usize) -> Result<Expr, String> {
        let value = match expr {
            Expr::Name(name) => match bound.get(name) {
                Some(value) => value.clone(),
                None => self
                    .module
                    .value(name, line)
                    .map_or_else(|| expr.clone(), |(value, _)| value.clone()),
            },
            other => other.clone(),
        };
        match value {
            Expr::Str(_) | Expr::Number(_) | Expr::Bool(_) | Expr::None => Ok(value),
            _ => Err(format!("{} isn't a literal", render(expr))),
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

fn equal(left: &Expr, right: &Expr) -> bool {
    match (left, right) {
        (Expr::Number(a), Expr::Number(b)) => match (a.replace('_', "").parse::<f64>(), b.replace('_', "").parse::<f64>()) {
            (Ok(a), Ok(b)) => a == b,
            _ => a == b,
        },
        _ => left == right,
    }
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
                if let Clause::For(names, _) = clause {
                    for name in names {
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
}
