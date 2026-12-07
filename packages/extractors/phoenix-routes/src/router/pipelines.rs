//! A pipeline's plugs, in order, with the conditions each is under.

use projections_extractor_elixir_support::{Arg, Expr};

/// The plugs a pipeline's statements add, each with the conditions it is under.
pub(super) fn collect_plugs(body: &[Expr], conditions: &[String], plugs: &mut Vec<String>) {
    let suffix = |text: String| {
        if conditions.is_empty() {
            text
        } else {
            format!("{text} ({})", conditions.join(", "))
        }
    };
    for statement in body {
        match statement.local_call() {
            Some(("plug", args, None)) if !args.is_empty() => {
                let text = statement.compact();
                let text = text.strip_prefix("plug").unwrap_or(&text).trim();
                let text = text.strip_prefix('(').and_then(|t| t.strip_suffix(')')).unwrap_or(text);
                plugs.push(suffix(text.to_owned()));
            }
            Some((name @ ("if" | "unless"), [Arg::Positional(test)], Some(block))) => {
                let mut inner = conditions.to_vec();
                inner.push(format!("{name} {}", test.compact()));
                collect_plugs(&block.body, &inner, plugs);
                if let Some(otherwise) = block.section("else") {
                    let mut inner = conditions.to_vec();
                    let negated = if name == "if" { "unless" } else { "if" };
                    inner.push(format!("{negated} {}", test.compact()));
                    collect_plugs(otherwise, &inner, plugs);
                }
            }
            _ => plugs.push(suffix(statement.compact())),
        }
    }
}
