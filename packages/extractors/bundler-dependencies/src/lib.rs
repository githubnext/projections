//! The gems a Bundler project locks: `Gemfile.lock` (or `gems.locked`) read
//! from the revision's files, with no Ruby, no Bundler and no network.

mod gemspec;
mod lockfile;

use anyhow::{Context as _, Result};
use lockfile::{Lockfile, Requirement, SourceKind, Spec};
use projections_extractor_sdk::redaction::without_credentials;
use projections_extractor_sdk::{Context, Descriptor, Trust, extraction, input, key, parent, repository_path};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet, VecDeque};

pub const ID: &str = "bundler-dependencies";

pub(crate) const ROOT: &str = "project-root";

pub fn descriptor() -> Descriptor {
    Descriptor {
        id: ID,
        title: "Bundler dependencies",
        description: "The gems a Gemfile.lock locks, what each depends on and which the Gemfile declares; for a gem that tracks no lockfile, what its gemspec declares",
        schema: "graph/v0",
        renderer: "dependencies",
        trust: Trust::None,
        access: projections_extractor_sdk::Access::Files,
        determinism: projections_extractor_sdk::Determinism::Pure,
        inputs: json!({
            "lockfile": "Repository-relative Gemfile.lock or gems.locked; default Gemfile.lock, or gems.locked when only it exists, beside the gemspec when one is named",
            "gemspec": "Repository-relative .gemspec file, read when the lockfile isn't tracked; default the one .gemspec file beside the lockfile"
        }),
        template_inputs: None,
        template_execution: None,
        detects: &[
            "Gemfile.lock",
            "gems.locked",
            "**/Gemfile.lock",
            "**/gems.locked",
            "*.gemspec",
            "**/*.gemspec",
        ],
    }
}

pub fn requires_trust(_inputs: &Value) -> bool {
    false
}

/// The files whose changes may change what it shows, given `inputs`: its default relevance hints, globs relative to the
/// project ([`projections_extractor_sdk::relevance`]). Soft: they never limit what it reads.
pub fn relevance(inputs: &Value) -> Vec<String> {
    use projections_extractor_sdk::relevance::*;

    // What it reads once tracked, beside what an input names: a named gemspec's lockfiles, a named lockfile's gemspecs.
    let mut hints = named(inputs, &["lockfile", "gemspec"]);
    for input in ["lockfile", "gemspec"] {
        if let Some(named) = path(inputs, input) {
            hints.extend(under(&parent(&named), &["Gemfile.lock", "gems.locked", "*.gemspec"]));
        }
    }
    if hints.is_empty() {
        return under(".", &["Gemfile.lock", "gems.locked", "*.gemspec"]);
    }
    hints.sort();
    hints.dedup();
    hints
}

pub fn collect(cx: &Context) -> Result<Value> {
    let definition = cx.definition();
    let gemspec = match definition["inputs"].get("gemspec") {
        Some(_) => Some(repository_path(input(definition, "gemspec", None)?)?),
        None => None,
    };
    // A named gemspec's lockfile is the one beside it.
    let directory = gemspec.as_deref().map_or("", |path| match parent(path) {
        "." => "",
        directory => directory,
    });
    let beside = |name: &str| {
        if directory.is_empty() {
            name.to_owned()
        } else {
            format!("{directory}/{name}")
        }
    };
    let path = match definition["inputs"].get("lockfile") {
        Some(_) => repository_path(input(definition, "lockfile", None)?)?,
        None if !cx.exists(&beside("Gemfile.lock"))? && cx.exists(&beside("gems.locked"))? => beside("gems.locked"),
        None => beside("Gemfile.lock"),
    };
    // The subject is the lockfile; a gem that tracks none is its gemspec, whose declarations stand in for it.
    if !cx.exists(&path)?
        && let Some(gemspec) = gemspec.map_or_else(|| gemspec::beside(cx, &path), |path| Ok(Some(path)))?
        && cx.subject_exists(&gemspec)?
    {
        return Ok(gemspec::graph(&gemspec::parse(&cx.read_source(&gemspec)?), &gemspec));
    }
    // A revision without either (before the project was added, or before it was locked) has no gems.
    if !cx.subject_exists(&path)? {
        return Ok(extraction("graph/v0", vec![], vec![], None));
    }
    let lockfile = lockfile::parse(&cx.read_source(&path)?).with_context(|| format!("Cannot read {path}"))?;
    Ok(graph(&lockfile, &path))
}

/// The Gemfile a lockfile locks: `Gemfile` for `Gemfile.lock`, `gems.rb` for
/// `gems.locked`, and `x.gemfile` for any other `x.gemfile.lock`.
fn manifest(path: &str) -> String {
    let name = path.rsplit('/').next().unwrap_or(path);
    match name {
        "gems.locked" => "gems.rb".to_owned(),
        _ => name.strip_suffix(".lock").unwrap_or(name).to_owned(),
    }
}

/// Whether a `PATH` source's directory, relative to the lockfile's, stays inside the repository.
fn inside(directory: &str, path: &str) -> bool {
    if path.starts_with('/') || path.starts_with('~') || path.contains(':') {
        return false;
    }
    let mut depth = directory.split('/').filter(|part| !part.is_empty()).count() as isize;
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => depth -= 1,
            _ => depth += 1,
        }
        if depth < 0 {
            return false;
        }
    }
    true
}

/// One gem: a locked name with all the specs that lock it for different platforms.
struct Gem<'a> {
    id: String,
    first: &'a Spec,
    dependencies: Vec<&'a Requirement>,
}

fn graph(lockfile: &Lockfile, path: &str) -> Value {
    let directory = match parent(path) {
        "." => "",
        directory => directory,
    };
    let evidence = |line: usize| json!([{"kind": "lockfile", "source": path, "location": {"line": line}}]);

    // Specs of one name, version and source are one gem whatever platforms lock it, the `ruby` platform's first.
    let mut grouped: BTreeMap<(&str, &str, usize), Vec<&Spec>> = BTreeMap::new();
    for spec in &lockfile.specs {
        grouped.entry((&spec.name, &spec.version, spec.source)).or_default().push(spec);
    }
    let mut names: BTreeMap<&str, usize> = BTreeMap::new();
    for (name, ..) in grouped.keys() {
        *names.entry(name).or_default() += 1;
    }
    let mut gems: Vec<Gem> = vec![];
    for ((name, version, _), mut specs) in grouped {
        specs.sort_by(|a, b| a.platform.cmp(&b.platform).then(a.line.cmp(&b.line)));
        let mut seen = BTreeSet::new();
        let dependencies = specs
            .iter()
            .flat_map(|spec| &spec.dependencies)
            .filter(|dependency| seen.insert(dependency.name.as_str()))
            .collect();
        // Bundler locks one version of a gem, so the name is its identity and an upgrade is one modified package.
        let id = if names[name] > 1 {
            format!("{}@{}", key(&["package", name]), projections_extractor_sdk::percent(version))
        } else {
            key(&["package", name])
        };
        gems.push(Gem {
            id,
            first: specs[0],
            dependencies,
        });
    }
    let mut by_name: BTreeMap<&str, Vec<usize>> = BTreeMap::new();
    for (index, gem) in gems.iter().enumerate() {
        by_name.entry(&gem.first.name).or_default().push(index);
    }

    let mut root_data = json!({"path": if directory.is_empty() { "." } else { directory }, "platforms": lockfile.platforms});
    if let Some(ruby) = &lockfile.ruby {
        root_data["ruby"] = json!(ruby);
    }
    if let Some(bundler) = &lockfile.bundler {
        root_data["bundler"] = json!(bundler);
    }
    let mut entities = vec![json!({
        "id": ROOT, "kind": "project", "label": manifest(path), "data": root_data, "confidence": "authoritative",
        "evidence": [{"kind": "lockfile", "source": path}]
    })];
    let mut members = vec![];
    for (index, gem) in gems.iter().enumerate() {
        let spec = gem.first;
        let source = &lockfile.sources[spec.source];
        let remote = without_credentials(&source.remotes.join(" ")).into_owned();
        let mut data = json!({"version": spec.version});
        match source.kind {
            SourceKind::Gem => data["source"] = json!(remote),
            SourceKind::Git => {
                data["source"] = json!(format!("git+{remote}"));
                for option in ["revision", "branch", "tag", "ref", "glob"] {
                    if let Some(value) = source.options.get(option) {
                        data[option] = json!(value);
                    }
                }
            }
            SourceKind::Path => {
                data["source"] = json!(remote);
                if inside(directory, &remote) {
                    data["workspaceMember"] = json!(true);
                    members.push(index);
                }
            }
            SourceKind::Plugin => {
                data["source"] = json!(remote);
                if let Some(kind) = source.options.get("type") {
                    data["plugin"] = json!(kind);
                }
            }
        }
        entities.push(json!({"id": gem.id, "kind": "package", "label": spec.name, "data": data, "confidence": "authoritative", "evidence": evidence(spec.line)}));
    }

    let mut relationships: BTreeMap<String, Value> = BTreeMap::new();
    let mut relate = |from: &str, to: &str, requirement: Option<&Requirement>, indirect: bool, line: Option<usize>| {
        let id = key(&["depends-on", from, to]);
        let mut relationship = json!({"id": id, "kind": "depends-on", "from": from, "to": to, "confidence": "authoritative"});
        let mut data = json!({});
        if let Some(constraint) = requirement.and_then(|r| r.constraint.as_ref()) {
            relationship["label"] = json!(constraint);
            data["version"] = json!(constraint);
        }
        if indirect {
            data["indirect"] = json!(true);
        }
        relationship["data"] = data;
        relationship["evidence"] = match line {
            Some(line) => evidence(line),
            None => json!([{"kind": "lockfile", "source": path}]),
        };
        relationships.entry(id).or_insert(relationship);
    };
    let mut unresolved = vec![];
    let mut reached: BTreeSet<usize> = BTreeSet::new();
    let mut queue: VecDeque<usize> = VecDeque::new();
    for declared in &lockfile.dependencies {
        match by_name.get(declared.name.as_str()) {
            Some(targets) => {
                for target in targets {
                    relate(ROOT, &gems[*target].id, Some(declared), false, Some(declared.line));
                    queue.push_back(*target);
                }
            }
            None => {
                // Declared but locked for none of the lockfile's platforms (`tzinfo-data` for Windows, say): shown with
                // its requirement and no version.
                let id = key(&["package", &declared.name]);
                if !entities.iter().any(|entity| entity["id"] == id.as_str()) {
                    entities.push(json!({"id": id, "kind": "package", "label": declared.name, "data": {}, "confidence": "authoritative"}));
                }
                relate(ROOT, &id, Some(declared), false, Some(declared.line));
                unresolved.push(json!([ROOT, declared.name]));
            }
        }
    }
    queue.extend(members.iter().copied());
    while let Some(index) = queue.pop_front() {
        if !reached.insert(index) {
            continue;
        }
        let gem = &gems[index];
        for dependency in &gem.dependencies {
            match by_name.get(dependency.name.as_str()) {
                Some(targets) => {
                    for target in targets {
                        relate(&gem.id, &gems[*target].id, Some(dependency), false, Some(dependency.line));
                        queue.push_back(*target);
                    }
                }
                None if dependency.name == "bundler" => {}
                None => unresolved.push(json!([gem.id, dependency.name])),
            }
        }
    }
    // Locked but reached from nothing the Gemfile declares (a lockfile edited by hand, or out of date): kept, under the project.
    for (index, gem) in gems.iter().enumerate() {
        if !reached.contains(&index) {
            relate(ROOT, &gem.id, None, true, None);
            for dependency in &gem.dependencies {
                if let Some(targets) = by_name.get(dependency.name.as_str()) {
                    for target in targets {
                        relate(&gem.id, &gems[*target].id, Some(dependency), false, Some(dependency.line));
                    }
                }
            }
        }
    }

    entities.sort_by(|a, b| a["id"].as_str().cmp(&b["id"].as_str()));
    let limitations = [
        "Gemfile.lock records neither Gemfile groups (development, test) nor platform conditions, so every declared gem is drawn as a dependency of the project; the Gemfile itself, Ruby code, isn't read.",
        "A gem locked for several platforms (nokogiri for x86_64-linux and arm64-darwin) is one package, with the dependencies of every platform.",
    ];
    extraction(
        "graph/v0",
        entities,
        relationships.into_values().collect(),
        Some(json!({"lockfile": path, "unresolved": unresolved, "limitations": limitations})),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn path_sources_inside_the_repository_are_its_own_gems() {
        assert!(inside("", "."));
        assert!(inside("apps/web", "../../engines/billing"));
        assert!(!inside("apps/web", "../../../shared"));
        assert!(!inside("", "/opt/gems/thing"));
        assert_eq!(manifest("apps/web/Gemfile.lock"), "Gemfile");
        assert_eq!(manifest("gems.locked"), "gems.rb");
        assert_eq!(manifest("gemfiles/rails_7.gemfile.lock"), "rails_7.gemfile");
    }

    #[test]
    fn remotes_lose_their_credentials() {
        let text = "GIT\n  remote: https://ghp_canary@example.test/o/tool.git\n  revision: abc123\n  specs:\n    tool (0.1.0)\n\nGEM\n  remote: https://user:canary-gem@gems.example.test/\n  specs:\n    rack (3.0.0)\n\nPLATFORMS\n  ruby\n\nDEPENDENCIES\n  rack\n  tool!\n";
        let extraction = graph(&lockfile::parse(text).unwrap(), "Gemfile.lock");
        let written = extraction.to_string();
        assert!(!written.contains("canary"), "{written}");
        assert!(
            written.contains("git+https://example.test/o/tool.git") && written.contains("https://gems.example.test/"),
            "{written}"
        );
    }

    #[test]
    fn a_named_file_s_fallbacks_are_relevant_too() {
        let gemspec = relevance(&serde_json::json!({"gemspec": "examples/ext/ext.gemspec"}));
        assert!(
            gemspec.iter().any(|hint| hint.ends_with("examples/ext/Gemfile.lock")),
            "{gemspec:?}"
        );
        let lockfile = relevance(&serde_json::json!({"lockfile": "apps/web/Gemfile.lock"}));
        assert!(lockfile.iter().any(|hint| hint.ends_with("apps/web/*.gemspec")), "{lockfile:?}");
    }
}
