//! A definition's `relevance`: soft hints naming the files whose changes may change what it shows, which a sweep samples
//! by and which never change extractions.

use anyhow::{Context, Result, ensure};
use serde_json::Value;

use super::text;

/// `relevance`: 1–100 distinct globs relative to the project, in their declared order, naming the files whose changes
/// may change what the projection shows. Leading `../` segments reach beyond a nested project; no other `.` or `..`
/// segments.
pub fn relevance_hints(value: &Value) -> Result<Value> {
    let globs = value.as_array().context("relevance must be an array of globs")?;
    ensure!((1..=100).contains(&globs.len()), "relevance lists 1-100 globs");
    let mut seen = std::collections::BTreeSet::new();
    for glob in globs {
        let glob = text(glob, "relevance[]")?;
        let mut parts = glob.split('/').skip_while(|part| *part == "..").peekable();
        ensure!(
            glob.len() <= 1024
                && !glob.starts_with('/')
                && !glob.contains(['\\', '\0'])
                && parts.peek().is_some()
                && parts.all(|part| !part.is_empty() && part != "." && part != ".."),
            "relevance holds globs relative to the project (leading `../` leaves it): {glob}"
        );
        globset::GlobBuilder::new(glob)
            .literal_separator(true)
            .build()
            .with_context(|| format!("relevance has an invalid glob {glob}"))?;
        ensure!(seen.insert(glob), "relevance lists {glob} twice");
    }
    Ok(value.clone())
}
