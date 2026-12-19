//! `projections migrate`'s renderer step: a definition whose renderer is a committed bundle in its package's `dist`
//! (`{"bundle": "<dir>/dist"}`) names the package instead (`{"source": "<dir>"}`), and the package gains its own
//! `renderer.json`: the committed `dist/renderer.json`'s manifest, with `build` when the package has a `build` script
//! (so nobody need commit `dist/` again) and `output: "dist"` otherwise (the committed `dist/` stays the renderer).
//! It deletes nothing.

use std::path::Path;

use anyhow::Result;
use regex::Regex;
use serde_json::{Map, Value, json};

use super::read;
use crate::{fixtures, renderer_source::SOURCE_FILE};

/// One definition's renderer, named by its package from now on.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Renderer {
    pub id: String,
    /// The definition file, at its final path.
    pub definition: String,
    /// The renderer package, repository-relative.
    pub package: String,
    /// The package's `build` script builds it: `renderer.json` declares `build`, and `dist/` needn't be committed.
    pub built: bool,
    /// The package's new `renderer.json`, repository-relative.
    pub source: String,
}

impl Renderer {
    /// What it does, as text, in the past tense once `written`.
    pub fn text(&self, written: bool) -> String {
        let named = if written { "Named" } else { "Would name" };
        let output = if self.built {
            format!(
                "`npm run build` builds it into dist/, so the committed {}/dist can go (git rm -r --cached it, and ignore it)",
                self.package
            )
        } else {
            "its committed dist/ is its output (it has no build script)".to_owned()
        };
        format!(
            "{}: {named} its renderer by its package {}, with {}/{SOURCE_FILE}; {output}\n",
            self.id, self.package, self.package
        )
    }
}

/// A renderer step: its renderer, the definition's new contents, and its package's `renderer.json` (its path and
/// contents).
pub type Step = (Renderer, String, (String, String));

/// The renderer step for the definition `path` (repository-relative, at its final path) with `text`: its renderer, and
/// the new contents of its definition and of its package's `renderer.json`; `None` when its renderer isn't a committed
/// bundle in a package's `dist`, or its package already has a `renderer.json`.
pub fn plan(root: &Path, path: &str, text: &str) -> Result<Option<Step>> {
    let Ok(definition) = crate::artifact::parse(text) else {
        return Ok(None);
    };
    let Some(bundle) = definition["renderer"]["bundle"].as_str() else {
        return Ok(None);
    };
    let Some(written) = bundle.strip_suffix("/dist").or_else(|| (bundle == "dist").then_some(".")) else {
        return Ok(None);
    };
    let Ok(resolved) = crate::project::resolve(bundle) else {
        return Ok(None);
    };
    let package = resolved.strip_suffix("/dist").unwrap_or(".").to_owned();
    let source_file = crate::renderer_source::join(&package, SOURCE_FILE);
    // Nothing is written through a symlink, or over anything already there, a dangling link included.
    if std::fs::symlink_metadata(root.join(&source_file)).is_ok() || linked(root, &resolved) {
        return Ok(None);
    }
    let Ok(manifest) = read(root, &format!("{resolved}/renderer.json")) else {
        return Ok(None);
    };
    let Ok(manifest) = serde_json::from_str::<Value>(&manifest)
        .map_err(anyhow::Error::from)
        .and_then(|value| fixtures::renderer_manifest(&value))
    else {
        return Ok(None);
    };
    let scripts: Value = read(root, &crate::renderer_source::join(&package, "package.json"))
        .ok()
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or(Value::Null);
    let built = scripts["scripts"]["build"].is_string();
    let mut source: Map<String, Value> = manifest.as_object().cloned().unwrap_or_default();
    if built {
        source.insert("build".into(), json!({"command": ["npm", "run", "build"], "output": "dist"}));
    } else {
        source.insert("output".into(), json!("dist"));
    }
    let Some(rewritten) = rename_bundle(text, bundle, written) else {
        return Ok(None);
    };
    let renderer = Renderer {
        id: definition["id"].as_str().unwrap_or_default().to_owned(),
        definition: path.to_owned(),
        package,
        built,
        source: source_file.clone(),
    };
    let contents = format!("{}\n", serde_json::to_string_pretty(&Value::Object(source))?);
    Ok(Some((renderer, rewritten, (source_file, contents))))
}

/// Whether `path` (repository-relative) or a folder above it is a symlink, or isn't a folder.
fn linked(root: &Path, path: &str) -> bool {
    let mut ancestor = root.to_path_buf();
    path.split('/').any(|component| {
        ancestor.push(component);
        std::fs::symlink_metadata(&ancestor)
            .ok()
            .is_none_or(|metadata| metadata.is_symlink() || !metadata.is_dir())
    })
}

/// The definition's text with its `"bundle": "<bundle>"` written as `"source": "<package>"`, keeping the rest as it is
/// written; `None` unless exactly one such pair is there.
fn rename_bundle(text: &str, bundle: &str, package: &str) -> Option<String> {
    static BUNDLE: std::sync::LazyLock<Regex> =
        std::sync::LazyLock::new(|| Regex::new(r#""bundle"(\s*:\s*)"((?:[^"\\]|\\.)*)""#).expect("a valid pattern"));
    let matches: Vec<_> = BUNDLE
        .captures_iter(text)
        .filter(|captures| serde_json::from_str::<String>(&format!("\"{}\"", &captures[2])).is_ok_and(|value| value == bundle))
        .collect();
    let [captures] = matches.as_slice() else {
        return None;
    };
    let whole = captures.get(0)?;
    let replacement = format!("\"source\"{}{}", &captures[1], serde_json::to_string(package).ok()?);
    let rewritten = format!("{}{replacement}{}", &text[..whole.start()], &text[whole.end()..]);
    crate::artifact::parse(&rewritten).ok()?;
    Some(rewritten)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bundle_s_key_becomes_its_package_as_written() {
        let text = "{\n  \"id\": \"flags\",\n  \"extractor\": \"repository-map\",\n  \"renderer\": {\"bundle\" : \"./ui/dist\", \"sources\": [\"ui/src\"]}\n}\n";
        assert_eq!(
            rename_bundle(text, "./ui/dist", "./ui").unwrap(),
            "{\n  \"id\": \"flags\",\n  \"extractor\": \"repository-map\",\n  \"renderer\": {\"source\" : \"./ui\", \"sources\": [\"ui/src\"]}\n}\n"
        );
        assert_eq!(rename_bundle(text, "other/dist", "other"), None);
    }
}
