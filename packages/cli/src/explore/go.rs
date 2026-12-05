//! `go-public-api` and `go-dependencies` proposals. A root `go.mod` gets the extractor's one proposal, which reads the
//! root module (its nested modules are its own business, as `go list` at the root sees them). Otherwise there is no
//! module at the root, so each module below it is proposed on its own, with `inputs.module` set to its directory.

use serde_json::{Value, json};

use super::{candidate, slug};

pub(super) const EXTRACTOR: &str = "go-public-api";

/// The extractors that read one Go module, named by `inputs.module`.
pub(super) const EXTRACTORS: [&str; 2] = [EXTRACTOR, "go-dependencies"];

/// The proposals for the detected `go.mod` files `matched` (pattern, file); `None` for another extractor, or when
/// the root has a `go.mod`, which the extractor's own proposal reads.
pub(super) fn candidates(descriptor: &Value, matched: &[(&str, &String)], authored: &[&Value]) -> Option<Vec<Value>> {
    let extractor = *EXTRACTORS.iter().find(|id| descriptor["id"] == **id)?;
    if matched.iter().any(|(_, file)| file.as_str() == "go.mod") {
        return None;
    }
    let mut seen = std::collections::BTreeSet::new();
    Some(
        matched
            .iter()
            .filter_map(|(pattern, file)| Some((*pattern, *file, file.strip_suffix("/go.mod")?)))
            .map(|(pattern, file, module)| {
                let name = module.rsplit('/').next().unwrap_or(module);
                // The directory's name, else its path, else its path numbered: never an ID already given.
                let id = [slug(name), slug(module)]
                    .into_iter()
                    .chain((2..).map(|number| format!("{}-{number}", slug(module))))
                    .map(|suffix| format!("{extractor}-{suffix}"))
                    .find(|id| seen.insert(id.clone()))
                    .unwrap_or_default();
                let mut definition = descriptor["template"].clone();
                definition["id"] = json!(id);
                definition["title"] = json!(format!("{}: {module}", descriptor["title"].as_str().unwrap_or(extractor)));
                definition["inputs"]["module"] = json!(module);
                let adopted = authored
                    .iter()
                    .find(|item| item["id"] == id.as_str() || (item["extractor"] == extractor && self::module(&item["inputs"]) == module))
                    .and_then(|item| item["id"].as_str());
                let basis = json!({"pattern": pattern, "count": 1, "examples": [file], "file": file, "project": module});
                candidate(descriptor, &id, basis, adopted, definition)
            })
            .collect(),
    )
}

/// The module directory a definition with `inputs` reads, spelled as the extractor resolves it (`services/./api/` is
/// `services/api`), and `.` for the root; an invalid `module` stays as written, matching only itself.
pub(super) fn module(inputs: &Value) -> String {
    let Some(module) = inputs.get("module").and_then(Value::as_str) else {
        return ".".into();
    };
    match projections_extractor_sdk::repository_path(module) {
        Ok(module) if module.is_empty() => ".".into(),
        Ok(module) => module,
        Err(_) => module.into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor() -> Value {
        crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone()
    }

    #[test]
    fn modules_below_the_root_are_each_proposed_with_their_directory() {
        // A polyglot monorepo with its Go module under samples/, as microsoft/aspire-samples has.
        let files: Vec<String> = ["samples/golang-api/go.mod", "services/api/go.mod", "tools/api/go.mod"]
            .map(str::to_owned)
            .into();
        let matched: Vec<(&str, &String)> = files.iter().map(|file| ("**/go.mod", file)).collect();
        let found = candidates(&descriptor(), &matched, &[]).unwrap();
        let ids: Vec<&str> = found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["go-public-api-golang-api", "go-public-api-api", "go-public-api-tools-api"]);
        let first = &found[0];
        assert_eq!(first["definition"]["inputs"], json!({"module": "samples/golang-api"}));
        assert_eq!(first["definition"]["id"], "go-public-api-golang-api");
        assert_eq!(first["definition"]["title"], "Go public API: samples/golang-api");
        // The template's grants and timeout carry over.
        assert_eq!(first["definition"]["execution"], descriptor()["template"]["execution"]);
        assert_eq!(first["basis"]["file"], "samples/golang-api/go.mod");
        assert_eq!(first["basis"]["project"], "samples/golang-api");
        assert!(first["adopted"].is_null());
        // A definition reading the same module, however it spells it, adopts it.
        let mine = json!({"id": "mine", "extractor": EXTRACTOR, "inputs": {"module": "./services/./api//"}});
        let found = candidates(&descriptor(), &matched, &[&mine]).unwrap();
        assert_eq!(found[1]["adopted"], "mine");
        assert!(found[0]["adopted"].is_null());
    }

    #[test]
    fn a_root_module_keeps_the_extractors_own_proposal() {
        let files: Vec<String> = ["go.mod", "tools/go.mod"].map(str::to_owned).into();
        let matched: Vec<(&str, &String)> = vec![("go.mod", &files[0]), ("**/go.mod", &files[1])];
        assert!(candidates(&descriptor(), &matched, &[]).is_none());
        let other = json!({"id": "rust-public-api"});
        assert!(candidates(&other, &matched[1..], &[]).is_none());
    }
}
