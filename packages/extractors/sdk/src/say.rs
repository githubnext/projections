//! The shared protocol messages ([`crate::contract::messages`]) with their `{placeholder}`s filled, so this SDK says
//! the same words as the others.

use serde_json::Value;

/// `template` with each `{name}` in `values` replaced by its value, in one pass over the template, so a value that
/// holds a placeholder is said as it is.
pub(crate) fn say(template: &str, values: &[(&str, &str)]) -> String {
    let mut said = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(open) = rest.find('{') {
        said.push_str(&rest[..open]);
        let after = &rest[open + 1..];
        let filled = after.find('}').and_then(|close| {
            let name = &after[..close];
            let value = values.iter().find(|(key, _)| *key == name)?.1;
            Some((value, close))
        });
        match filled {
            Some((value, close)) => {
                said.push_str(value);
                rest = &after[close + 1..];
            }
            None => {
                said.push('{');
                rest = after;
            }
        }
    }
    said.push_str(rest);
    said
}

/// `value` as JSON, as messages quote it.
pub(crate) fn quoted(value: &Value) -> String {
    value.to_string()
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_value_that_holds_a_placeholder_is_said_as_it_is() {
        let said = super::say("version {version} of {name}", &[("version", "{name}"), ("name", "x")]);
        assert_eq!(said, "version {name} of x");
        assert_eq!(super::say("{unknown} {", &[]), "{unknown} {");
    }
}
