//! Token estimates with the estimator version the definition names.

use super::Context;
use anyhow::{Context as _, Result};

impl Context {
    /// Estimates how many tokens a language model counts in `text`, with the estimator version and family the
    /// definition's `tokens` names (`family` overrides its family). A definition without `tokens` is an error: the
    /// version is never implicit, so an extraction's estimates are the same in every release.
    pub fn estimate_tokens(&self, text: &str, family: Option<&str>) -> Result<crate::TokenEstimate> {
        let settings = &self.definition()["tokens"];
        let version = settings["estimator"]
            .as_str()
            .context(r#"estimate_tokens needs the definition to name a token estimator: add "tokens": {"estimator": "1"} to it"#)?;
        Ok(crate::estimate_tokens(text, version, family.or(settings["family"].as_str()))?)
    }
}
