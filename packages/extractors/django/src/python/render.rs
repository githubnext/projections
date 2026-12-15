//! An expression written back as Python.

use super::Expr;

/// An expression as Python source, for one shown as written.
pub fn render(expr: &Expr) -> String {
    let join = |items: &[Expr]| items.iter().map(render).collect::<Vec<_>>().join(", ");
    match expr {
        Expr::Str(text) => format!("{text:?}"),
        Expr::Number(text) => text.clone(),
        Expr::Bool(value) => if *value { "True" } else { "False" }.into(),
        Expr::None => "None".into(),
        Expr::Name(name) => name.clone(),
        Expr::Attribute(base, name) => format!("{}.{name}", render(base)),
        Expr::Call(call) => {
            let mut parts: Vec<String> = call.args.iter().map(render).collect();
            parts.extend(call.kwargs.iter().map(|(key, value)| format!("{key}={}", render(value))));
            format!("{}({})", render(&call.function), parts.join(", "))
        }
        Expr::List(items) => format!("[{}]", join(items)),
        Expr::Tuple(items) if items.len() == 1 => format!("({},)", join(items)),
        Expr::Tuple(items) => format!("({})", join(items)),
        Expr::Set(items) => format!("{{{}}}", join(items)),
        Expr::Dict(pairs) => format!(
            "{{{}}}",
            pairs
                .iter()
                .map(|(key, value)| format!("{}: {}", render(key), render(value)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
        Expr::Starred(item) => format!("*{}", render(item)),
        Expr::Sum(_, text) | Expr::Opaque(text) => text.clone(),
        Expr::Comprehension(comprehension) => comprehension.text.clone(),
    }
}
