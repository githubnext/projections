//! A definition's `presentation`: the viewers' initial settings, which never change extractions.

use anyhow::{Result, ensure};
use serde_json::{Value, json};

use super::{fields, object, parse, values::safe_positive_integer};

/// A definition's `presentation`: initial viewer settings, which viewers can change.
pub(crate) fn presentation_defaults(value: &Value) -> Result<Value> {
    fields(
        value,
        &[
            "highlighting",
            "changesOnly",
            "mode",
            "durationMs",
            "rendererOptions",
            "noun",
            "kinds",
            "versionAttributes",
        ],
        "presentation",
    )?;
    let choice = |key: &str, allowed: &[&str]| -> Result<Option<Value>> {
        value
            .get(key)
            .map(|choice| {
                let choice = choice.as_str().unwrap_or_default();
                ensure!(
                    allowed.contains(&choice),
                    "presentation.{key} must be one of {}",
                    allowed.join(", ")
                );
                Ok(json!(choice))
            })
            .transpose()
    };
    let mut result = json!({});
    if let Some(highlighting) = choice("highlighting", &["animated", "on", "off"])? {
        result["highlighting"] = highlighting;
    }
    if let Some(mode) = choice("mode", &["animated", "side-by-side", "swipe", "diff"])? {
        result["mode"] = mode;
    }
    if let Some(changes_only) = value.get("changesOnly") {
        ensure!(changes_only.is_boolean(), "presentation.changesOnly must be boolean");
        result["changesOnly"] = changes_only.clone();
    }
    if let Some(duration) = value.get("durationMs") {
        let duration = safe_positive_integer(duration, 120_000.0, "presentation.durationMs")?;
        ensure!(duration >= 500.0, "presentation.durationMs must be an integer from 500 to 120000");
        result["durationMs"] = json!(duration as u64);
    }
    if let Some(options) = value.get("rendererOptions") {
        let options = object(options, "presentation.rendererOptions")?;
        ensure!(options.len() <= 32, "presentation.rendererOptions may set at most 32 controls");
        for (id, option) in options {
            let mut characters = id.chars();
            ensure!(
                id.len() <= 64
                    && characters.next().is_some_and(|c| c.is_ascii_alphanumeric())
                    && characters.all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c)),
                "presentation.rendererOptions has an invalid control ID {id:?}"
            );
            ensure!(
                option.is_string() || option.is_number() || option.is_boolean(),
                "presentation.rendererOptions.{id} must be a string, number or boolean"
            );
        }
        result["rendererOptions"] = parse(&serde_json::to_string(options)?)?;
    }
    if let Some(noun) = value.get("noun") {
        nouns(noun, "presentation.noun")?;
        result["noun"] = json!({"singular": noun["singular"], "plural": noun["plural"]});
    }
    if let Some(kinds) = value.get("kinds") {
        result["kinds"] = kind_presentation(kinds)?;
    }
    if let Some(attributes) = value.get("versionAttributes") {
        result["versionAttributes"] = version_attributes(attributes)?;
    }
    Ok(result)
}

/// The definition a new extraction records in its provenance: `definition`, with its built-in extractor's default
/// `presentation.noun` (`extractors::noun`) when it names one and declares no noun of its own, so every surface reads
/// the same declared words from the document. A saved document keeps the definition it recorded: one from before the
/// defaults reads the same in the CLI and the viewer. Presentation stays out of the definition digest, so the default
/// never changes it.
pub fn recorded_definition(definition: &Value) -> Value {
    let mut recorded = definition.clone();
    let Some((singular, plural)) = definition["extractor"].as_str().and_then(crate::extractors::noun) else {
        return recorded;
    };
    if recorded["presentation"].get("noun").is_none() {
        recorded["presentation"]["noun"] = json!({"singular": singular, "plural": plural});
    }
    recorded
}

/// `presentation.versionAttributes`: the data attributes that hold only versions, which `explore --sweep` reads to set
/// version bumps apart when it ranks projections. Viewers and comparisons ignore it.
fn version_attributes(value: &Value) -> Result<Value> {
    let attributes = value.as_array().filter(|attributes| (1..=16).contains(&attributes.len()));
    let names: Vec<&str> = attributes.into_iter().flatten().filter_map(Value::as_str).collect();
    ensure!(
        attributes.is_some_and(|attributes| names.len() == attributes.len())
            && names.iter().all(|name| !name.is_empty() && name.chars().count() <= 64)
            && names.iter().enumerate().all(|(index, name)| !names[..index].contains(name)),
        "presentation.versionAttributes must be 1 to 16 different attribute names of 1 to 64 characters"
    );
    Ok(json!(names))
}

/// A noun's words for one and for any other count, `{singular, plural}`: a projection's (`presentation.noun`) or a
/// kind's (`presentation.kinds.<kind>.noun`).
fn nouns(noun: &Value, label: &str) -> Result<()> {
    fields(noun, &["singular", "plural"], label)?;
    for form in ["singular", "plural"] {
        ensure!(
            noun.get(form)
                .and_then(Value::as_str)
                .is_some_and(|text| !text.trim().is_empty() && text.chars().count() <= 64),
            "{label}.{form} must be text of 1 to 64 characters"
        );
    }
    Ok(())
}

/// The colors a kind may take (`packages/schemas/src/constants.ts`, `kindColors`): meanings, then the categorical hues.
const KIND_COLORS: &[&str] = &[
    "danger", "warning", "success", "info", "neutral", "blue", "teal", "pink", "lime", "purple", "cyan", "indigo", "sky", "orange",
    "green", "red", "violet", "emerald", "rose", "amber", "citron",
];

/// `presentation.kinds`: per extraction kind, an optional color and summary noun.
fn kind_presentation(value: &Value) -> Result<Value> {
    let kinds = object(value, "presentation.kinds")?;
    ensure!(kinds.len() <= 64, "presentation.kinds may name at most 64 kinds");
    for (kind, entry) in kinds {
        ensure!(
            !kind.is_empty() && kind.chars().count() <= 256,
            "presentation.kinds has an invalid kind {kind:?}"
        );
        let label = format!("presentation.kinds.{kind}");
        fields(entry, &["color", "noun"], &label)?;
        if let Some(color) = entry.get("color") {
            ensure!(
                color.as_str().is_some_and(|color| KIND_COLORS.contains(&color)),
                "{label}.color must be one of {}",
                KIND_COLORS.join(", ")
            );
        }
        if let Some(noun) = entry.get("noun") {
            nouns(noun, &format!("{label}.noun"))?;
        }
    }
    parse(&serde_json::to_string(kinds)?)
}
