//! The relevance hints `explore` writes into the definitions it proposes.

use serde_json::{Value, json};

/// Writes each candidate's relevance hints into its definition: its built-in extractor's default for the inputs
/// discovery chose, the concrete files that likely change it, for a sweep to sample by and its author to tune. A
/// candidate scoped by `execution.scope` is sampled by that, and one whose extractor may read any file gets none.
pub(super) fn hint(candidates: &mut [Value]) {
    for candidate in candidates {
        let definition = &mut candidate["definition"];
        if definition.get("relevance").is_some() || crate::runtime::definition_scope(definition).is_some() {
            continue;
        }
        // Hints a definition can't hold (more than it takes, or a path that isn't a glob) are left to the default.
        let hints = json!(crate::extractors::relevance(definition));
        if crate::artifact::relevance_hints(&hints).is_ok() {
            definition["relevance"] = hints;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proposals_carry_their_extractors_relevance_hints_for_their_own_inputs() {
        let mut candidates = vec![
            json!({"definition": {"id": "go", "extractor": "go-dependencies", "inputs": {"module": "services/api"}}}),
            json!({"definition": {"id": "rails", "extractor": "rails-schema", "renderer": "database", "inputs": {"schema": "db/schema.rb"}}}),
            // Scoped, it is sampled by its scope; hinted already, it keeps its own; reading anything, it gets none.
            json!({"definition": {"id": "scoped", "extractor": "go-dependencies", "execution": {"scope": ["go.mod"]}}}),
            json!({"definition": {"id": "tuned", "extractor": "go-dependencies", "relevance": ["go.*"]}}),
            json!({"definition": {"id": "map", "extractor": "repository-map"}}),
        ];
        hint(&mut candidates);
        let relevance: Vec<&Value> = candidates.iter().map(|candidate| &candidate["definition"]["relevance"]).collect();
        assert_eq!(relevance[0], &json!(["services/api/go.mod"]));
        assert_eq!(
            relevance[1],
            &json!(["db/schema.rb", "config/application.rb", "config/initializers/inflections.rb"])
        );
        assert_eq!(relevance[2], &Value::Null);
        assert_eq!(relevance[3], &json!(["go.*"]));
        assert_eq!(relevance[4], &Value::Null);
        assert!(
            crate::artifact::validate_definition(&candidates[1]["definition"].clone())
                .is_ok_and(|valid| valid["relevance"] == *relevance[1])
        );
        // Globs relative to the project, leaving a nested one only by leading `../`.
        let valid = |hints: Value| crate::artifact::relevance_hints(&hints).is_ok();
        assert!(valid(json!(["../shared/**", "app/{models,views}/*.rb"])));
        for invalid in [
            json!([]),
            json!(["/etc"]),
            json!(["a/../b"]),
            json!(["./a"]),
            json!(["a//b"]),
            json!(["a", "a"]),
            json!(["a["]),
        ] {
            assert!(!valid(invalid.clone()), "{invalid}");
        }
    }
}
