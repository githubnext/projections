//! How large each projection's latest extraction was, against its limits, so
//! `projections doctor` can say which are close to one before they fail. Kept
//! per repository in the per-user cache (`extraction-sizes/`); a record that
//! can't be written or read is never a failure.

use std::{fs, path::PathBuf, sync::Mutex};

use serde_json::{Value, json};

use super::{Runner, limits};

/// The share of a limit from which an extraction is near it.
const NEAR: f64 = 0.8;

/// Serializes this process's updates, which read the file and write it back.
static WRITING: Mutex<()> = Mutex::new(());

/// The repository's record: `{"<project>\0<id>": {"bytes", "entities"}}`.
fn file(runner: &Runner) -> Option<PathBuf> {
    let base = runner.cache_base().ok()?;
    let common = runner.common_directory().ok()?;
    let name = crate::extraction_cache::repository_name(&common);
    Some(base.join("extraction-sizes").join(format!("{name}.json")))
}

fn key(id: &str) -> String {
    format!("{}\0{id}", crate::project::prefix())
}

/// Records that `definition`'s extractor just wrote `bytes` holding `entities` entities.
pub(super) fn record(runner: &Runner, definition: &Value, bytes: u64, entities: u64) {
    let (Some(path), Some(id)) = (file(runner), definition["id"].as_str()) else {
        return;
    };
    let _writing = WRITING.lock();
    let Some(directory) = path.parent() else { return };
    if crate::cache::private_directory(directory).is_err() {
        return;
    }
    let mut sizes = read(runner);
    sizes[key(id)] = json!({"bytes": bytes, "entities": entities});
    let staged = path.with_extension(format!("{}.staging", std::process::id()));
    if fs::write(&staged, sizes.to_string()).is_ok() {
        let _ = fs::rename(&staged, &path);
    }
}

/// The repository's record, or `{}`.
pub fn read(runner: &Runner) -> Value {
    file(runner)
        .and_then(|path| fs::read(path).ok())
        .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
        .filter(Value::is_object)
        .unwrap_or_else(|| json!({}))
}

/// What to say about `definition`'s latest extraction in `sizes` when it came
/// near (or over) one of its limits.
pub fn near(definition: &Value, sizes: &Value) -> Option<String> {
    let recorded = &sizes[key(definition["id"].as_str()?)];
    let checks = [
        (
            recorded["bytes"].as_u64()?,
            limits::output_bytes(definition),
            "maxOutputBytes",
            limits::MAX_OUTPUT_BYTES,
        ),
        (
            recorded["entities"].as_u64()?,
            limits::entities(definition),
            "maxEntities",
            limits::MAX_ENTITIES,
        ),
    ];
    let said: Vec<String> = checks
        .into_iter()
        .filter(|(used, limit, ..)| *used as f64 >= *limit as f64 * NEAR)
        .map(|(used, limit, setting, ceiling)| {
            let (what, used_text, limit_text) = if setting == "maxOutputBytes" {
                ("wrote", limits::size_text(used), limits::size_text(limit))
            } else {
                ("held", format!("{used} entities"), limit.to_string())
            };
            let raise = if limit < ceiling {
                format!("execution.{setting} raises it, up to {ceiling}")
            } else {
                "the most any definition may allow; narrow what it extracts".to_owned()
            };
            format!(
                "its latest extraction {what} {used_text}, {}% of its limit of {limit_text} ({raise})",
                used * 100 / limit.max(1)
            )
        })
        .collect();
    (!said.is_empty()).then(|| said.join("; "))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_extraction_near_a_limit_is_reported_with_the_setting_that_raises_it() {
        let definition = json!({"id": "api", "execution": {"maxEntities": 1000}});
        let sizes = |bytes: u64, entities: u64| json!({key("api"): {"bytes": bytes, "entities": entities}});
        assert_eq!(near(&definition, &sizes(1024, 10)), None);
        let said = near(&definition, &sizes(1024, 900)).unwrap();
        assert_eq!(
            said,
            "its latest extraction held 900 entities, 90% of its limit of 1000 (execution.maxEntities raises it, up to 250000)"
        );
        let said = near(&definition, &sizes(60 * 1024 * 1024, 10)).unwrap();
        assert!(
            said.starts_with("its latest extraction wrote 60 MiB, 93% of its limit of 64 MiB (execution.maxOutputBytes raises it"),
            "{said}"
        );
        let at_ceiling = json!({"id": "api", "execution": {"maxEntities": 250_000}});
        let said = near(&at_ceiling, &sizes(0, 240_000)).unwrap();
        assert!(
            said.ends_with("(the most any definition may allow; narrow what it extracts)"),
            "{said}"
        );
        assert_eq!(near(&json!({"id": "other"}), &sizes(0, 900)), None);
    }
}
