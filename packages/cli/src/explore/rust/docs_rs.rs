//! The configuration docs.rs documents a crate with, so that a proposal shows the API its readers see there: the
//! manifest's `[package.metadata.docs.rs]`, as `rust-public-api` inputs. Only what it states is followed: a crate whose
//! features exclude each other documents with the ones it names, never with every feature.

use serde_json::{Map, Value, json};

/// The `rust-public-api` inputs for the docs.rs configuration in manifest `text`: its `features`, `all-features` and
/// `no-default-features`, and the `--cfg` flags of its `rustc-args` (`rustflags`) and `rustdoc-args`
/// (`rustdocflags`), after the `--cfg docsrs` docs.rs always gives rustdoc. Other arguments (an HTML header, a theme)
/// change only how docs.rs draws the documentation. Empty without the table, or for a manifest that isn't TOML, which
/// Cargo can't read either.
pub(super) fn inputs(text: &str) -> Map<String, Value> {
    let mut inputs = Map::new();
    let Some(table) = table(text) else {
        return inputs;
    };
    let features = strings(&table, "features");
    if !features.is_empty() {
        inputs.insert("features".into(), json!(features));
    }
    for (key, input) in [("all-features", "allFeatures"), ("no-default-features", "noDefaultFeatures")] {
        if table.get(key).and_then(toml::Value::as_bool) == Some(true) {
            inputs.insert(input.into(), json!(true));
        }
    }
    let rustflags = cfgs(&strings(&table, "rustc-args"));
    if !rustflags.is_empty() {
        inputs.insert("rustflags".into(), json!(rustflags));
    }
    let mut rustdocflags = vec!["docsrs".to_owned()];
    for cfg in cfgs(&strings(&table, "rustdoc-args")).chunks(2).filter_map(|pair| pair.get(1)) {
        if !rustdocflags.contains(cfg) {
            rustdocflags.push(cfg.clone());
        }
    }
    let rustdocflags: Vec<&str> = rustdocflags.iter().flat_map(|cfg| ["--cfg", cfg.as_str()]).collect();
    inputs.insert("rustdocflags".into(), json!(rustdocflags));
    inputs
}

/// The manifest's `[package.metadata.docs.rs]`, else its `[package.metadata."docs.rs"]`, as docs.rs reads them.
fn table(text: &str) -> Option<toml::Value> {
    let manifest = toml::Value::Table(text.parse::<toml::Table>().ok()?);
    let metadata = manifest.get("package")?.get("metadata")?;
    metadata
        .get("docs")
        .and_then(|docs| docs.get("rs"))
        .or_else(|| metadata.get("docs.rs"))
        .filter(|table| table.is_table())
        .cloned()
}

/// The strings of the array at `key` of `table`.
fn strings(table: &toml::Value, key: &str) -> Vec<String> {
    table
        .get(key)
        .and_then(toml::Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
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
rustdoc-args = ["--cfg", "docsrs", "--html-in-header", "katex[1].html", "--cfg=acme_unstable", "--cfg", "mode=\"a#b\""]
[features]
all-features = true
"#;
        assert_eq!(
            Value::Object(inputs(manifest)),
            json!({
                "features": ["full", "tracing"],
                "noDefaultFeatures": true,
                "rustflags": ["--cfg", "acme_unstable"],
                "rustdocflags": ["--cfg", "docsrs", "--cfg", "acme_unstable", "--cfg", "mode=\"a#b\""]
            })
        );
        // Dotted and quoted keys name the same table, and strings are decoded; `all-features` is followed only when
        // the crate asks for it. docs.rs gives rustdoc `--cfg docsrs` whatever the table says.
        let docsrs = json!(["--cfg", "docsrs"]);
        let dotted = "[package.metadata]\ndocs.rs.all-features = true\ndocs.rs.rustdoc-args = [\"--theme\", \"x.css\"]\n";
        assert_eq!(Value::Object(inputs(dotted)), json!({"allFeatures": true, "rustdocflags": docsrs}));
        let quoted = "[package.metadata.\"docs\".'rs']\nrustc-args = [\"--cfg\", \"acme\\u005funstable\"]\n";
        assert_eq!(
            Value::Object(inputs(quoted)),
            json!({"rustflags": ["--cfg", "acme_unstable"], "rustdocflags": docsrs})
        );
        // docs.rs also reads a table whose key is `docs.rs`, when there is no `docs.rs` table.
        let dotted_key = "[package.metadata.\"docs.rs\"]\nfeatures = [\"full\"]\n";
        assert_eq!(
            Value::Object(inputs(dotted_key)),
            json!({"features": ["full"], "rustdocflags": docsrs})
        );
        // A table that sets nothing else still documents as docs.rs does.
        let targets = "[package.metadata.docs.rs]\ntargets = [\"x86_64-unknown-linux-gnu\"]\nall-features = false\n";
        assert_eq!(Value::Object(inputs(targets)), json!({"rustdocflags": docsrs}));
        // A crate without the table keeps the defaults.
        assert!(inputs("[package]\nname = \"plain\"\n").is_empty());
        assert!(inputs("[package.metadata.docs]\nrs = 1\n").is_empty());
        assert!(inputs("[package.metadata.docs.rs\nall-features = true\n").is_empty());
    }
}
