//! Candidates an adopted projection already covers: a definition of the repository's own command (one composing several
//! tools, say) whose `execution.scope` holds every file a candidate reads already handles them, so explore lists that
//! candidate as not proposed, naming the projection, rather than proposing it again. Asked for by ID, as
//! `projections adopt <id>` asks, it is proposed anyway.

use serde_json::{Value, json};

/// `candidates` without those an authored definition covers, and those apart, as not proposed:
/// `{projection, extractor, project, reason}`. An adopted candidate, or one `ids` names, is never covered.
pub(super) fn split(candidates: Vec<Value>, authored: &[Value], ids: &[String]) -> (Vec<Value>, Vec<Value>) {
    let covering: Vec<(&str, Vec<String>)> = authored.iter().filter_map(covering).collect();
    if covering.is_empty() {
        return (candidates, Vec::new());
    }
    let mut proposed = Vec::new();
    let mut covered = Vec::new();
    for candidate in candidates {
        match covered_by(&candidate, &covering, ids) {
            Some(by) => covered.push(not_proposed(&candidate, by)),
            None => proposed.push(candidate),
        }
    }
    (proposed, covered)
}

/// The ID and repository-relative scope of a definition whose scope says which files its command handles: a custom
/// extractor's declared `execution.scope`, unless it names the whole project (`.`), which says nothing about which.
/// A built-in reads its own view of its files, so it never covers another built-in's candidate.
fn covering(definition: &Value) -> Option<(&str, Vec<String>)> {
    if definition["extractor"].is_string() {
        return None;
    }
    let declared = crate::runtime::definition_scope(definition)?;
    if declared.is_empty() || declared.iter().any(|path| path == ".") {
        return None;
    }
    Some((definition["id"].as_str()?, crate::runtime::effective_scope(definition)?))
}

/// The first of `covering` whose scope holds every file `candidate` reads, unless it is adopted or asked for.
fn covered_by<'a>(candidate: &Value, covering: &'a [(&'a str, Vec<String>)], ids: &[String]) -> Option<&'a (&'a str, Vec<String>)> {
    if !candidate["adopted"].is_null() || ids.iter().any(|id| candidate["id"] == id.as_str()) {
        return None;
    }
    let reads = reads(candidate)?;
    covering
        .iter()
        .find(|(_, scope)| reads.iter().all(|path| crate::runtime::scope::within(scope, path)))
}

/// What `candidate` reads, repository-relative: the project or file it was found in, else its definition's scope.
/// `None` when it reads the whole project (the root module, say), which no narrower scope covers.
fn reads(candidate: &Value) -> Option<Vec<String>> {
    let paths = match crate::sweep::sample::scope(candidate) {
        Some(path) => vec![crate::project::resolve(path).ok()?],
        None => crate::runtime::effective_scope(&candidate["definition"])?,
    };
    let narrower = |path: &String| !path.is_empty() && *path != crate::project::prefix();
    (!paths.is_empty() && paths.iter().all(narrower)).then_some(paths)
}

/// The not-proposed entry for `candidate`, covered by the definition `by` with its scope.
fn not_proposed(candidate: &Value, (by, scope): &(&str, Vec<String>)) -> Value {
    let id = candidate["id"].as_str().unwrap_or_default();
    let project = crate::sweep::sample::scope(candidate)
        .map(str::to_owned)
        .or_else(|| reads(candidate).and_then(|paths| paths.first().map(|path| super::project_relative(path))))
        .unwrap_or_default();
    let scope: Vec<String> = scope.iter().map(|path| super::project_relative(path)).collect();
    json!({
        "projection": id,
        "extractor": candidate["extractor"],
        "project": project,
        "reason": format!(
            "covered by {by}, whose execution.scope ({}) holds its files: `projections adopt {id}` adopts it anyway",
            scope.join(", ")
        ),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, basis: Value) -> Value {
        json!({"id": id, "extractor": "go-request-flows", "adopted": null, "basis": basis, "definition": {"id": id}})
    }

    fn composed(scope: Value) -> Value {
        json!({"id": "stack", "renderer": "graph", "extractor": {"command": ["node", "compose.mjs"]}, "execution": {"scope": scope}})
    }

    #[test]
    fn a_candidate_whose_files_a_composed_command_reads_is_covered() {
        let server = candidate("flows-server", json!({"project": "server", "file": "server/main.go"}));
        let worker = candidate("flows-worker", json!({"project": "worker", "file": "worker/main.go"}));
        let spec = candidate("spec", json!({"file": "api/openapi.yaml"}));
        let root = candidate("flows", json!({"project": "", "file": "main.go"}));
        let (proposed, covered) = split(
            vec![server, worker.clone(), spec, root.clone()],
            &[composed(json!(["server", "api/openapi.yaml"]))],
            &[],
        );
        assert_eq!(proposed, [worker, root]);
        assert_eq!(covered.len(), 2);
        assert_eq!(
            covered[0],
            json!({"projection": "flows-server", "extractor": "go-request-flows", "project": "server",
                "reason": "covered by stack, whose execution.scope (api/openapi.yaml, server) holds its files: `projections adopt flows-server` adopts it anyway"})
        );
        assert_eq!(covered[1]["project"], "api/openapi.yaml");
    }

    #[test]
    fn only_a_narrower_custom_scope_covers_and_never_an_adopted_or_requested_candidate() {
        let server = || candidate("flows-server", json!({"project": "server"}));
        let uncovered = |authored: &[Value], ids: &[String]| split(vec![server()], authored, ids).1.is_empty();
        // The whole project says nothing about which files its command handles.
        assert!(uncovered(&[composed(json!(["."]))], &[]));
        // No scope, or one that holds only some of its files.
        assert!(uncovered(
            &[json!({"id": "stack", "extractor": {"command": ["node", "x.mjs"]}})],
            &[]
        ));
        assert!(uncovered(&[composed(json!(["server/api"]))], &[]));
        // A built-in reads its own view of the files.
        assert!(uncovered(
            &[json!({"id": "api", "extractor": "go-public-api", "execution": {"scope": ["server"]}})],
            &[]
        ));
        // Asked for by ID, or adopted, it stays a candidate.
        assert!(uncovered(&[composed(json!(["server"]))], &["flows-server".to_owned()]));
        let mut adopted = server();
        adopted["adopted"] = json!("server-flows");
        assert!(split(vec![adopted], &[composed(json!(["server"]))], &[]).1.is_empty());
        // A glob holds it too.
        assert!(!uncovered(&[composed(json!(["serv*"]))], &[]));
    }

    #[test]
    fn explore_lists_a_go_server_a_composed_projection_reads_as_not_proposed() {
        let directory = tempfile::tempdir().unwrap();
        let root = std::fs::canonicalize(directory.path()).unwrap();
        // Projections reads definitions at the commit the working tree is based on, so the repository needs one.
        for args in [
            &["init", "-q", "--template="][..],
            &["commit", "-q", "--allow-empty", "-m", "Start"],
        ] {
            let output = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.com", "-c", "commit.gpgsign=false"])
                .args(args)
                .current_dir(&root)
                .env("GIT_CONFIG_GLOBAL", "/dev/null")
                .env("GIT_CONFIG_NOSYSTEM", "1")
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        }
        let definitions = crate::project::directories()[0].clone();
        for (file, text) in [
            ("server/go.mod", "module example.com/server\n\ngo 1.22\n".to_owned()),
            (
                "server/main.go",
                "package main\n\nimport \"net/http\"\n\nfunc main() { http.HandleFunc(\"/\", nil) }\n".to_owned(),
            ),
            (&format!("{definitions}/projection.json"), composed(json!(["server"])).to_string()),
        ] {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }
        let runner = crate::runtime::Runner::new(root.clone(), false);
        let found = crate::explore::explored(&runner, &root, &[]).unwrap();
        let flows = "go-request-flows-server";
        assert!(
            !found.candidates.iter().any(|candidate| candidate["id"] == flows),
            "{:?}",
            found.candidates
        );
        let entry = found
            .not_proposed
            .iter()
            .find(|entry| entry["projection"] == flows)
            .unwrap_or_else(|| panic!("{:?}", found.not_proposed));
        assert_eq!(entry["project"], "server");
        assert!(entry["reason"].as_str().unwrap().starts_with("covered by stack"), "{entry}");
        // Asked for by ID, as `projections adopt` asks, it is proposed.
        let asked = crate::explore::explored(&runner, &root, &[flows.to_owned()]).unwrap();
        assert!(asked.candidates.iter().any(|candidate| candidate["id"] == flows));
    }
}
