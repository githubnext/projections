//! The configuration docs.rs documents a crate with, so that a proposal shows the API its readers see there: the
//! manifest's `[package.metadata.docs.rs]`, as `rust-public-api` inputs. Only what it states is followed: a crate whose
//! features exclude each other documents with the ones it names, never with every feature.

use serde_json::{Map, Value, json};

/// The table's path, as a dotted key from the top of the manifest.
const TABLE: &str = "package.metadata.docs.rs.";

/// The `rust-public-api` inputs for the docs.rs configuration in manifest `text`: its `features`, `all-features` and
/// `no-default-features`, and the `--cfg` flags of its `rustc-args` (`rustflags`) and `rustdoc-args`
/// (`rustdocflags`). Other arguments (an HTML header, a theme) change only how docs.rs draws the documentation. Empty
/// without the table.
pub(super) fn inputs(text: &str) -> Map<String, Value> {
    let mut inputs = Map::new();
    for (key, value) in settings(text) {
        match key.as_str() {
            "features" => {
                let features = strings(&value);
                if !features.is_empty() {
                    inputs.insert("features".into(), json!(features));
                }
            }
            "all-features" if value.trim() == "true" => {
                inputs.insert("allFeatures".into(), json!(true));
            }
            "no-default-features" if value.trim() == "true" => {
                inputs.insert("noDefaultFeatures".into(), json!(true));
            }
            "rustc-args" => insert_cfgs(&mut inputs, "rustflags", &value),
            "rustdoc-args" => insert_cfgs(&mut inputs, "rustdocflags", &value),
            _ => {}
        }
    }
    inputs
}

fn insert_cfgs(inputs: &mut Map<String, Value>, name: &str, value: &str) {
    let flags = cfgs(&strings(value));
    if !flags.is_empty() {
        inputs.insert(name.into(), json!(flags));
    }
}

/// The `--cfg` flags among `args`, as `--cfg <spec>` pairs: `--cfg x` and `--cfg=x` alike.
fn cfgs(args: &[String]) -> Vec<String> {
    let mut flags = Vec::new();
    let mut args = args.iter();
    while let Some(arg) = args.next() {
        let spec = match arg.strip_prefix("--cfg=") {
            Some(spec) => Some(spec.to_owned()),
            None if arg == "--cfg" => args.next().cloned(),
            None => None,
        };
        flags.extend(spec.into_iter().flat_map(|spec| ["--cfg".to_owned(), spec]));
    }
    flags
}

/// The table's keys and their values as written, however the manifest spells its path (`[package.metadata.docs.rs]`,
/// or dotted keys under `[package.metadata]` or `[package]`), an array's lines joined.
fn settings(text: &str) -> Vec<(String, String)> {
    let mut settings = Vec::new();
    let mut section = String::new();
    let mut pending: Option<(String, String)> = None;
    for line in text.lines() {
        let line = uncommented(line).trim();
        if let Some((key, mut value)) = pending.take() {
            value.push(' ');
            value.push_str(line);
            pending = Some((key, value));
        } else if let Some(header) = line.strip_prefix('[').and_then(|rest| rest.strip_suffix(']')) {
            section = header.trim_matches(['[', ']']).replace(' ', "");
            continue;
        } else if let Some((key, value)) = line.split_once('=') {
            let key = format!("{section}.{}", key.replace([' ', '"', '\''], ""));
            pending = key.strip_prefix(TABLE).map(|key| (key.to_owned(), value.trim().to_owned()));
        }
        // An array stays open until its brackets balance.
        if let Some((key, value)) = pending.take_if(|(_, value)| value.matches('[').count() <= value.matches(']').count()) {
            settings.push((key, value));
        }
    }
    settings.extend(pending);
    settings
}

/// `line` without a `#` comment that starts outside a string.
fn uncommented(line: &str) -> &str {
    let mut quote = None;
    for (index, character) in line.char_indices() {
        match (quote, character) {
            (None, '"' | '\'') => quote = Some(character),
            (Some(open), _) if character == open => quote = None,
            (None, '#') => return &line[..index],
            _ => {}
        }
    }
    line
}

/// The strings in a TOML array as written: `["a", 'b']`.
fn strings(value: &str) -> Vec<String> {
    let mut strings = Vec::new();
    let mut current: Option<(char, String)> = None;
    let mut escaped = false;
    for character in value.chars() {
        match current.as_mut() {
            None if character == '"' || character == '\'' => current = Some((character, String::new())),
            None => {}
            Some((quote, text)) if escaped || (character == '\\' && *quote == '"') => {
                if escaped {
                    text.push(character);
                }
                escaped = !escaped;
            }
            Some((quote, _)) if character == *quote => strings.extend(current.take().map(|(_, text)| text)),
            Some((_, text)) => text.push(character),
        }
    }
    strings
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_docs_rs_table_becomes_inputs() {
        let manifest = r#"
[package]
name = "acme" # the "core" crate
[dependencies]
features = ["not", "this"]
[package.metadata.docs.rs]
features = [
    "full",   # everything public
    'tracing',
]
no-default-features = true
rustc-args = ["--cfg", "acme_unstable"]
rustdoc-args = ["--cfg", "docsrs", "--html-in-header", "katex.html", "--cfg=acme_unstable"]
[features]
all-features = true
"#;
        assert_eq!(
            Value::Object(inputs(manifest)),
            json!({
                "features": ["full", "tracing"],
                "noDefaultFeatures": true,
                "rustflags": ["--cfg", "acme_unstable"],
                "rustdocflags": ["--cfg", "docsrs", "--cfg", "acme_unstable"]
            })
        );
        // Dotted keys name the same table; `all-features` is followed only when the crate asks for it.
        let dotted = "[package.metadata]\ndocs.rs.all-features = true\ndocs.rs.rustdoc-args = [\"--theme\", \"x.css\"]\n";
        assert_eq!(Value::Object(inputs(dotted)), json!({"allFeatures": true}));
        // A crate without the table, or whose table sets nothing it documents with, keeps the defaults.
        assert!(inputs("[package]\nname = \"plain\"\n").is_empty());
        assert!(inputs("[package.metadata.docs.rs]\ntargets = [\"x86_64-unknown-linux-gnu\"]\nall-features = false\n").is_empty());
    }

    #[test]
    fn strings_keep_escapes_and_commas() {
        assert_eq!(strings(r#"["a,b", 'c\d', "e\"f"]"#), ["a,b", "c\\d", "e\"f"].map(str::to_owned));
        assert_eq!(uncommented(r##"x = "#1" # note"##), r##"x = "#1" "##);
    }
}
