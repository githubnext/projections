//! `:kit:list` in English, as the renderer kit's `:kit:list` joins a list in `en` (`Intl.ListFormat`): `a and b`,
//! `a, b, and c`, or `a, b and c` with `serial=false`; `type=disjunction` says `or`. Two options the kit doesn't read
//! yet: `item=code` says each item as code, and `separator` joins the items with a literal instead of words (a path's
//! `| → |`).

use super::format::code_span;
use serde_json::Value;

/// How a list is said, from its options.
struct Style<'a> {
    word: &'static str,
    serial: bool,
    code: bool,
    separator: Option<&'a str>,
}

fn style(options: &[(String, String)]) -> Result<Style<'_>, String> {
    let mut style = Style {
        word: "and",
        serial: true,
        code: false,
        separator: None,
    };
    for (option, value) in options {
        match (option.as_str(), value.as_str()) {
            ("type", "conjunction") => style.word = "and",
            ("type", "disjunction") => style.word = "or",
            ("serial", "true") => style.serial = true,
            ("serial", "false") => style.serial = false,
            ("item", "code") => style.code = true,
            ("separator", separator) => style.separator = Some(separator),
            (option, value) => return Err(format!("`:kit:list` takes no `{option}={value}`")),
        }
    }
    Ok(style)
}

/// The list argument `name`, its items strings, joined as `options` say.
pub(super) fn list(name: &str, value: &Value, options: &[(String, String)]) -> Result<String, String> {
    let style = style(options)?;
    let items = value
        .as_array()
        .ok_or_else(|| format!("the argument `{name}` isn't a list"))?
        .iter()
        .map(|item| match item {
            Value::String(text) if style.code => Ok(code_span(text)),
            Value::String(text) => Ok(text.clone()),
            _ => Err(format!("an item of `{name}` isn't a string")),
        })
        .collect::<Result<Vec<String>, String>>()?;
    if let Some(separator) = style.separator {
        return Ok(items.join(separator));
    }
    let word = style.word;
    Ok(match items.as_slice() {
        [] => String::new(),
        [one] => one.clone(),
        [first, second] => format!("{first} {word} {second}"),
        [init @ .., last] if style.serial => format!("{}, {word} {last}", init.join(", ")),
        [init @ .., last] => format!("{} {word} {last}", init.join(", ")),
    })
}
