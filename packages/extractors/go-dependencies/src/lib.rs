//! The modules a Go module requires: its `go.mod`, read from the revision's
//! files with no Go toolchain, no module downloads and no network.

mod gomod;

use anyhow::{Context as _, Result};
use gomod::{GoMod, Replace, Require};
use projections_extractor_sdk::{Context, Descriptor, Trust, extraction, input, key, repository_path};
use serde_json::{Value, json};
use std::collections::BTreeMap;

pub const ID: &str = "go-dependencies";

const ROOT: &str = "project-root";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Go dependencies",
        description: "The modules a go.mod requires, direct or indirect, with their versions, replacements and exclusions",
        schema: "graph/v0",
        renderer: "dependencies",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({"module": "Repository-relative directory of the go.mod; default \".\""}),
        template_inputs: None,
        template_execution: None,
        detects: &["go.mod", "**/go.mod"],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    under_input(inputs, "module", &["go.mod"])
}

pub fn collect(cx: &Context) -> Result<Value> {
    let module = repository_path(input(cx.definition(), "module", Some("."))?)?;
    let path = if module.is_empty() {
        "go.mod".to_owned()
    } else {
        format!("{module}/go.mod")
    };
    // The subject is the module: a revision without its go.mod (before it was added) has no requirements.
    if !cx.subject_exists(&path)? {
        return Ok(extraction("graph/v0", vec![], vec![], None));
    }
    let gomod = gomod::parse(&cx.read_source(&path)?).with_context(|| format!("Cannot read {path}"))?;
    Ok(graph(&gomod, &path, if module.is_empty() { "." } else { &module }))
}

/// The replacement that applies to `require`: one for its version, else one for every version.
fn replacement<'a>(replaces: &'a [Replace], require: &Require) -> Option<&'a Replace> {
    let matching = |versioned: bool| {
        replaces
            .iter()
            .rev()
            .find(|r| r.old == require.path && r.old_version.as_deref().map(|v| v == require.version) == versioned.then_some(true))
    };
    matching(true).or_else(|| matching(false))
}

fn graph(gomod: &GoMod, path: &str, directory: &str) -> Value {
    let evidence = |line: usize| json!([{"kind": "manifest", "source": path, "location": {"line": line}}]);
    let mut root = json!({"path": directory});
    for (field, value) in [("go", &gomod.go), ("toolchain", &gomod.toolchain)] {
        if let Some(value) = value {
            root[field] = json!(value);
        }
    }
    if !gomod.tools.is_empty() {
        let mut tools = gomod.tools.clone();
        tools.sort();
        root["tools"] = json!(tools);
    }
    if !gomod.excludes.is_empty() {
        let mut excludes = gomod.excludes.clone();
        excludes.sort();
        root["exclude"] = json!(excludes);
    }
    let mut entities = vec![json!({
        "id": ROOT, "kind": "project", "label": gomod.module.as_deref().unwrap_or(directory), "data": root,
        "confidence": "authoritative", "evidence": [{"kind": "manifest", "source": path}]
    })];
    // One requirement per module path; go.mod lists each once, and of a module listed twice the go command keeps one.
    let mut requires: BTreeMap<&str, Require> = BTreeMap::new();
    for require in &gomod.requires {
        requires
            .entry(&require.path)
            .and_modify(|kept| kept.indirect &= require.indirect)
            .or_insert_with(|| require.clone());
    }
    let mut relationships = vec![];
    for (module, require) in &requires {
        // The module path is the identity: it carries the major version from v2 on (`/v2`), so a new major version
        // is another module, as it is to Go, and an update within one is one modified package.
        let id = key(&["package", module]);
        let mut data = json!({"version": require.version});
        if let Some(replace) = replacement(&gomod.replaces, require) {
            data["replace"] = json!(match &replace.new_version {
                Some(version) => format!("{} {version}", replace.new),
                None => replace.new.clone(),
            });
        }
        entities.push(json!({"id": id, "kind": "package", "label": module, "data": data, "confidence": "authoritative", "evidence": evidence(require.line)}));
        let mut relationship = json!({"id": key(&["depends-on", ROOT, &id]), "kind": "depends-on", "from": ROOT, "to": id, "confidence": "authoritative", "evidence": evidence(require.line)});
        // The requirement carries the version it requires, as an npm dependency carries its range: a version bump
        // changes the requirement too, so the comparison says the module's requirements changed, indirect ones included.
        relationship["data"] = if require.indirect {
            json!({"version": require.version, "indirect": true})
        } else {
            json!({"version": require.version})
        };
        relationships.push(relationship);
    }
    entities.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    relationships.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let mut limitations = vec![
        "go.mod records which modules the main module requires, not which module requires which: requirements marked `// indirect` are drawn from the module and marked indirect.",
        "Versions are the ones go.mod requires, which the go command selects; go.sum, go.work and vendor/modules.txt aren't read.",
    ];
    if gomod.go.as_deref().is_none_or(older_than_1_17) {
        limitations.push("This go.mod predates Go 1.17, so it may leave out indirect requirements that the modules it requires bring in.");
    }
    extraction(
        "graph/v0",
        entities,
        relationships,
        Some(json!({"manifest": path, "module": gomod.module, "limitations": limitations})),
    )
}

/// Whether a `go` directive's version (`1.16`, `1.21.0`) is older than 1.17, from which go.mod lists every module the build needs.
fn older_than_1_17(go: &str) -> bool {
    let mut parts = go.split('.').map(|part| part.parse::<u64>().unwrap_or(0));
    let (major, minor) = (parts.next().unwrap_or(0), parts.next().unwrap_or(0));
    (major, minor) < (1, 17)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_versioned_replacement_wins_over_one_for_every_version() {
        let gomod = gomod::parse(
            "module m\nrequire (\n\texample.com/a v1.2.0\n\texample.com/b v1.0.0\n)\nreplace example.com/a => ../a\nreplace example.com/a v1.2.0 => example.com/fork v1.2.1\nreplace example.com/b v0.9.0 => ../b\n",
        )
        .unwrap();
        let a = replacement(&gomod.replaces, &gomod.requires[0]).unwrap();
        assert_eq!(a.new, "example.com/fork");
        // A replacement for another version doesn't apply.
        assert!(replacement(&gomod.replaces, &gomod.requires[1]).is_none());
        assert!(older_than_1_17("1.16"));
        assert!(!older_than_1_17("1.21.0"));
    }
}
