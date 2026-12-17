//! A declaration's arguments as written, with the values Projections never copies replaced.

use crate::expressions::literal_string;
use crate::urls;
use hcl::edit::expr::Expression;
use hcl::edit::structure::{Block, Body, Structure};
use std::collections::BTreeMap;

/// What a value Projections never copies reads.
pub const SENSITIVE: &str = "(sensitive value)";

/// Whether an argument, local or variable named so holds a secret, whose value written out in full is never copied:
/// [`sensitive_name`] by default.
pub type Secret = dyn Fn(&str) -> bool;

/// A body's arguments, one line each, keyed by their path: nested blocks by
/// type and labels, always numbered by their position among the blocks of that
/// type and labels (`ingress[0].from_port`, `dynamic.ingress[0].content[0].from_port`),
/// lone or not, so adding a block after the last one leaves the others' keys
/// alone. Inserting one before, removing one from the middle or reordering them
/// shifts the later ones' numbers, since nothing else names a block. Strings
/// written out in full under a secret-sounding name (`password`, `token`, …)
/// read `(sensitive value)`.
pub fn values(body: &Body, prefix: &str, out: &mut BTreeMap<String, String>, secret: &Secret) {
    let key = |block: &Block| {
        std::iter::once(block.ident.as_str())
            .chain(block.labels.iter().map(|label| label.as_str()))
            .collect::<Vec<_>>()
            .join(".")
    };
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for structure in body.iter() {
        match structure {
            Structure::Attribute(attribute) => {
                let name = attribute.key.as_str();
                out.insert(format!("{prefix}{name}"), written(name, &attribute.value, secret));
            }
            Structure::Block(block) => {
                let base = key(block);
                let index = seen.entry(base.clone()).or_default();
                let path = format!("{prefix}{base}[{index}]");
                *index += 1;
                if block.body.is_empty() {
                    out.insert(path, "{}".into());
                } else {
                    values(&block.body, &format!("{path}."), out, secret);
                }
            }
        }
    }
}

/// An argument's expression as written, or `(sensitive value)` for a string
/// written out in full under a `name` that holds a `secret`. A URL in it loses its
/// credentials (a module's `git::https://user:token@…` source), or the value reads
/// `(sensitive value)` when they can't be removed safely (see [`urls::without_credentials`]).
pub fn written(name: &str, value: &Expression, secret: &Secret) -> String {
    if literal_string(value) && secret(name) {
        SENSITIVE.to_owned()
    } else {
        urls::without_credentials(name, value).unwrap_or_else(|| SENSITIVE.to_owned())
    }
}

/// Whether an argument's name says it holds a secret (`password`, `client_secret`,
/// `auth_token`), but not one that only identifies or describes one (`kms_key_id`, `secret_name`).
pub fn sensitive_name(name: &str) -> bool {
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
