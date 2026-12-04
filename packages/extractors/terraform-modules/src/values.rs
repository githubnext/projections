//! A declaration's arguments as written, with the values Projections never copies replaced.

use crate::expressions::{literal_string, text};
use hcl::edit::expr::Expression;
use hcl::edit::structure::{Block, Body, Structure};
use std::collections::BTreeMap;

/// What a value Projections never copies reads.
pub(crate) const SENSITIVE: &str = "(sensitive value)";

/// A body's arguments, one line each, keyed by their path: nested blocks by
/// type and labels (`dynamic.ingress.content.from_port`), numbered when a type
/// repeats (`statement[1].actions`). Strings written out in full under a
/// secret-sounding name (`password`, `token`, …) read `(sensitive value)`.
pub(crate) fn values(body: &Body, prefix: &str, out: &mut BTreeMap<String, String>) {
    let key = |block: &Block| {
        std::iter::once(block.ident.as_str())
            .chain(block.labels.iter().map(|label| label.as_str()))
            .collect::<Vec<_>>()
            .join(".")
    };
    let mut repeats: BTreeMap<String, usize> = BTreeMap::new();
    for structure in body.iter() {
        if let Structure::Block(block) = structure {
            *repeats.entry(key(block)).or_default() += 1;
        }
    }
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for structure in body.iter() {
        match structure {
            Structure::Attribute(attribute) => {
                let name = attribute.key.as_str();
                out.insert(format!("{prefix}{name}"), written(name, &attribute.value));
            }
            Structure::Block(block) => {
                let base = key(block);
                let index = seen.entry(base.clone()).or_default();
                let path = if repeats[&base] > 1 {
                    format!("{prefix}{base}[{index}]")
                } else {
                    format!("{prefix}{base}")
                };
                *index += 1;
                if block.body.is_empty() {
                    out.insert(path, "{}".into());
                } else {
                    values(&block.body, &format!("{path}."), out);
                }
            }
        }
    }
}

/// An argument's expression as written, or `(sensitive value)` for a string
/// written out in full under a secret-sounding `name`.
pub(crate) fn written(name: &str, value: &Expression) -> String {
    if literal_string(value) && sensitive_name(name) {
        SENSITIVE.to_owned()
    } else {
        text(value)
    }
}

/// Whether an argument's name says it holds a secret (`password`, `client_secret`,
/// `auth_token`), but not one that only identifies or describes one (`kms_key_id`, `secret_name`).
pub(crate) fn sensitive_name(name: &str) -> bool {
    let key = name.to_lowercase().replace(['_', '-'], "");
    name != "key"
        && ["password", "secret", "token", "connectionstring", "sas", "credential", "key"]
            .iter()
            .any(|word| key.contains(word))
        && ![
            "id",
            "ids",
            "arn",
            "arns",
            "uri",
            "url",
            "name",
            "names",
            "source",
            "type",
            "version",
            "size",
            "length",
            "expiry",
            "vault",
            "policy",
            "policies",
            "permissions",
            "enabled",
            "count",
            "rotation",
            "usage",
            "spec",
            "algorithm",
        ]
        .iter()
        .any(|suffix| key.ends_with(suffix))
}
