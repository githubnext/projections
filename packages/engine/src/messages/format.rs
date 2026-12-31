//! Formatting a parsed message in English: choosing its variant, saying each argument with its function, and drawing
//! `{#code}` markup as a prose code span.

use super::Arg;
use super::list::list;
use super::number::{bytes, integer};
use super::syntax::{Expression, Function, Part, Source, Variant};
use std::collections::BTreeMap;

/// Text as a prose code span: in backticks, with each backtick and backslash in it escaped.
pub(super) fn code_span(text: &str) -> String {
    let mut out = String::with_capacity(text.len() + 2);
    out.push('`');
    for character in text.chars() {
        if character == '`' || character == '\\' {
            out.push('\\');
        }
        out.push(character);
    }
    out.push('`');
    out
}

/// `source` in English with `args`.
pub(super) fn format(source: &Source, args: &BTreeMap<String, Arg>) -> Result<String, String> {
    let variant = select(source, args)?;
    let mut out = String::new();
    let mut code: Option<String> = None;
    for part in &variant.pattern {
        match part {
            Part::Text(text) => write(&mut out, &mut code, text),
            Part::Expression(expression) => write(&mut out, &mut code, &say(expression, function(source, expression), args)?),
            Part::Open(name) => {
                known_markup(name)?;
                if code.replace(String::new()).is_some() {
                    return Err(format!("`{{#{name}}}` is inside another `{{#{name}}}`"));
                }
            }
            Part::Close(name) => {
                known_markup(name)?;
                let inner = code.take().ok_or_else(|| format!("`{{/{name}}}` closes no `{{#{name}}}`"))?;
                out.push_str(&code_span(&inner));
            }
        }
    }
    match code {
        Some(_) => Err("`{#code}` isn't closed".to_owned()),
        None => Ok(out),
    }
}

/// Text written where the pattern is: inside the open code span, else after what is written.
fn write(out: &mut String, code: &mut Option<String>, text: &str) {
    match code {
        Some(inner) => inner.push_str(text),
        None => out.push_str(text),
    }
}

/// The only markup: `code`, an identifier a viewer reads as code.
fn known_markup(name: &str) -> Result<(), String> {
    if name == "code" {
        Ok(())
    } else {
        Err(format!("unknown markup `{name}`: only `code` is supported"))
    }
}

/// The function that formats `expression`: its own, or the one its variable's `.input` declares.
fn function<'a>(source: &'a Source, expression: &'a Expression) -> Option<&'a Function> {
    expression.function.as_ref().or_else(|| {
        source
            .inputs
            .iter()
            .find(|input| input.variable == expression.variable)
            .and_then(|input| input.function.as_ref())
    })
}

fn argument<'a>(args: &'a BTreeMap<String, Arg>, name: &str) -> Result<&'a Arg, String> {
    args.get(name).ok_or_else(|| format!("no argument `{name}` was given"))
}

/// A function that takes no options refuses any.
fn no_options(function: &Function) -> Result<(), String> {
    match function.options.first() {
        Some((option, _)) => Err(format!("`:{}` takes no option `{option}`", function.name)),
        None => Ok(()),
    }
}

/// An argument said by its function: a string as itself (`:string`, or none), a count with `:integer`, a byte count
/// with `:kit:bytes`, a list with `:kit:list`.
fn say(expression: &Expression, function: Option<&Function>, args: &BTreeMap<String, Arg>) -> Result<String, String> {
    let name = &expression.variable;
    let value = argument(args, name)?;
    match function {
        None => string(name, value),
        Some(function) if function.name == "string" => no_options(function).and_then(|()| string(name, value)),
        Some(function) if function.name == "integer" => integer(name, value, &function.options),
        Some(function) if function.name == "kit:bytes" => bytes(name, value, &function.options),
        Some(function) if function.name == "kit:list" => list(name, value, &function.options),
        Some(function) => Err(format!("unknown function `:{}`", function.name)),
    }
}

fn string(name: &str, value: &Arg) -> Result<String, String> {
    match value {
        Arg::Text(text) => Ok(text.clone()),
        _ => Err(format!(
            "the argument `{name}` isn't a string: format a count with `:integer`, a list with `:kit:list`"
        )),
    }
}

/// A selector's value: text for `:string`, a whole number for `:integer`.
enum Selected {
    Text(String),
    Integer(i64),
}

/// How a variant's key fits a selector's value, best first: as MF2 prefers an exact key, then (for `:integer`) the
/// value's plural category, then `*`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Fit {
    Exact,
    Category,
    Any,
}

/// The plural category of `number` in English, as `Intl.PluralRules` gives it: `one` for 1 and -1, `other` for every
/// other whole number.
fn plural_category(number: i64) -> &'static str {
    if number.unsigned_abs() == 1 { "one" } else { "other" }
}

/// How `key` (`None` for `*`) fits `value`, or `None` when it doesn't.
fn fit(key: Option<&String>, value: &Selected) -> Option<Fit> {
    let Some(key) = key else {
        return Some(Fit::Any);
    };
    match value {
        Selected::Text(text) => (key == text).then_some(Fit::Exact),
        Selected::Integer(number) if key.parse::<i64>().is_ok_and(|key| key == *number) => Some(Fit::Exact),
        Selected::Integer(number) => (key == plural_category(*number)).then_some(Fit::Category),
    }
}

/// The variant whose keys match the selectors' values, as MF2 selects: by `:string`, an exact key; by `:integer`, an
/// exact number, else its English plural category (`one`, `other`); else `*`, preferring better fits in selector
/// order.
fn select<'a>(source: &'a Source, args: &BTreeMap<String, Arg>) -> Result<&'a Variant, String> {
    let mut values = Vec::new();
    for selector in &source.selectors {
        let input = source.inputs.iter().find(|input| &input.variable == selector);
        let value = argument(args, selector)?;
        values.push(match input.and_then(|input| input.function.as_ref()) {
            Some(function) if function.name == "string" => {
                no_options(function)?;
                Selected::Text(string(selector, value)?)
            }
            Some(function) if function.name == "integer" => match (integer(selector, value, &function.options)?, value) {
                (_, Arg::Integer(number)) => Selected::Integer(*number),
                (said, _) => Selected::Text(said),
            },
            _ => return Err(format!("the selector `${selector}` must be declared `:string` or `:integer`")),
        });
    }
    let best = source
        .variants
        .iter()
        .filter_map(|variant| {
            let fits: Option<Vec<Fit>> = variant
                .keys
                .iter()
                .zip(&values)
                .map(|(key, value)| fit(key.as_ref(), value))
                .collect();
            fits.map(|fits| (variant, fits))
        })
        .min_by(|(_, a), (_, b)| a.cmp(b))
        .map(|(variant, _)| variant);
    Ok(best.expect("a message is read only with a variant of only `*` keys, which every value matches"))
}
