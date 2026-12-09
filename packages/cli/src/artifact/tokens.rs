//! A definition's `tokens`: which token estimator version its extractor estimates with.

use super::{fields, text};
use anyhow::Result;
use serde_json::{Value, json};

/// Copies a definition's `tokens`, when it has them, into its normalized form `result`.
pub(super) fn normalize(definition: &Value, result: &mut Value) -> Result<()> {
    if let Some(tokens) = definition.get("tokens") {
        result["tokens"] = token_settings(tokens)?;
    }
    Ok(())
}

/// A definition's `tokens`: an estimator version this CLI ships, and optionally one of its families. A version the CLI
/// doesn't have is newer than it, so the advice is to upgrade, never to fall back to another version.
fn token_settings(value: &Value) -> Result<Value> {
    fields(value, &["estimator", "family"], "tokens")?;
    let version = text(&value["estimator"], "tokens.estimator")?;
    let estimator = projections_tokens::estimator(&version).map_err(|error| {
        anyhow::anyhow!("tokens.estimator: {error}. A newer Projections ships newer versions; upgrade it to use this one")
    })?;
    let mut result = json!({"estimator": version});
    if let Some(family) = value.get("family") {
        let family = text(family, "tokens.family")?;
        estimator
            .family(Some(&family))
            .map_err(|error| anyhow::anyhow!("tokens.family: {error}"))?;
        result["family"] = json!(family);
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_definition_names_a_shipped_estimator_and_one_of_its_families() {
        let definition = |tokens: Value| json!({"tokens": tokens});
        let mut result = json!({});
        normalize(&definition(json!({"estimator": "1", "family": "claude"})), &mut result).unwrap();
        assert_eq!(result["tokens"], json!({"estimator": "1", "family": "claude"}));
        let newer = normalize(&definition(json!({"estimator": "99"})), &mut json!({}))
            .unwrap_err()
            .to_string();
        assert!(newer.contains("upgrade"), "{newer}");
        let family = normalize(&definition(json!({"estimator": "1", "family": "gpt2"})), &mut json!({})).unwrap_err();
        assert!(family.to_string().starts_with("tokens.family: unknown token family"), "{family}");
        assert_eq!(super::super::error_pointer(&family).as_deref(), Some("/tokens/family"));
        let newer = normalize(&definition(json!({"estimator": "99"})), &mut json!({})).unwrap_err();
        assert_eq!(super::super::error_pointer(&newer).as_deref(), Some("/tokens/estimator"));
        assert!(normalize(&definition(json!({"version": "1"})), &mut json!({})).is_err());
    }
}
