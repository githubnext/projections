//! Formatting a parsed message in English: choosing its variant, saying each argument with its function, and drawing
//! `{#code}` markup as a Markdown code span.

use super::Arg;
use super::list::list;
use super::syntax::{Expression, Function, Part, Source, Variant};
use std::collections::BTreeMap;

/// Text as a Markdown code span (CommonMark): fenced by one backtick more than its longest run of them, padded with a
/// space where it starts or ends with a backtick or is wrapped in spaces, and otherwise as written, backslashes too.
pub(super) fn code_span(text: &str) -> String {
    let longest = text.split(|character| character != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest + 1);
    let padding = if needs_padding(text) { " " } else { "" };
    format!("{fence}{padding}{text}{padding}{fence}")
}

/// Whether a code span of `text` needs a space inside each fence, which CommonMark strips: where `text` starts or ends
/// with a backtick, or starts and ends with a space and isn't only spaces.
fn needs_padding(text: &str) -> bool {
    let wrapped_in_spaces = text.starts_with(' ') && text.ends_with(' ') && !text.trim_matches(' ').is_empty();
    text.starts_with('`') || text.ends_with('`') || wrapped_in_spaces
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

/// An argument said by its function: a string as itself (`:string`, or none), a count with `:integer`, a list with
/// `:kit:list`.
fn say(expression: &Expression, function: Option<&Function>, args: &BTreeMap<String, Arg>) -> Result<String, String> {
    let name = &expression.variable;
    let value = argument(args, name)?;
    match function {
        None => string(name, value),
        Some(function) if function.name == "string" => no_options(function).and_then(|()| string(name, value)),
        Some(function) if function.name == "integer" => no_options(function).and_then(|()| integer(name, value)),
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

/// A whole number with English's thousands separators (`1,234`), as `:integer` formats it in `en`.
fn integer(name: &str, value: &Arg) -> Result<String, String> {
    let Arg::Integer(number) = value else {
        return Err(format!("the argument `{name}` isn't a whole number"));
    };
    let digits = number.unsigned_abs().to_string();
    let mut grouped = String::new();
    for (position, digit) in digits.chars().enumerate() {
        if position > 0 && (digits.len() - position) % 3 == 0 {
            grouped.push(',');
        }
        grouped.push(digit);
    }
    Ok(if *number < 0 { format!("-{grouped}") } else { grouped })
}

/// The variant whose keys match the selectors' values, exact keys preferred over `*` in selector order, as MF2
/// selects for `:string`.
fn select<'a>(source: &'a Source, args: &BTreeMap<String, Arg>) -> Result<&'a Variant, String> {
    let mut values = Vec::new();
    for selector in &source.selectors {
        let input = source.inputs.iter().find(|input| &input.variable == selector);
        match input.and_then(|input| input.function.as_ref()) {
            Some(function) if function.name == "string" => no_options(function)?,
            _ => return Err(format!("the selector `${selector}` must be declared `:string`")),
        }
        values.push(string(selector, argument(args, selector)?)?);
    }
    let best = source
        .variants
        .iter()
        .filter(|variant| {
            variant
                .keys
                .iter()
                .zip(&values)
                .all(|(key, value)| key.as_ref().is_none_or(|key| key == value))
        })
        .min_by_key(|variant| variant.keys.iter().map(Option::is_none).collect::<Vec<bool>>());
    Ok(best.expect("a message is read only with a variant of only `*` keys, which every value matches"))
}
