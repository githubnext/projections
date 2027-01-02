//! A definition's `presentation`: the viewers' initial settings, which never change extractions.

use anyhow::{Result, ensure};
use serde_json::{Value, json};

use super::{fields, object, parse, values::safe_positive_integer};

/// Kinds and header metrics share the same vocabulary of bundled card icons.
fn card_icon(entry: &Value, label: &str) -> Result<()> {
    if let Some(icon) = entry.get("icon") {
        ensure!(
            icon.as_str().is_some_and(|name| {
                (1..=64).contains(&name.len()) && name.bytes().all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
            }),
            "{label}.icon must be a card icon name of 1 to 64 characters"
        );
    }
    Ok(())
}

/// A graph header's structured option, unlike the scalar controls beside it.
fn header_metrics(metrics: &[Value]) -> Result<()> {
    ensure!(
        (1..=4).contains(&metrics.len()),
        "presentation.rendererOptions.metrics needs 1 to 4 metrics"
    );
    for (index, metric) in metrics.iter().enumerate() {
        let label = format!("presentation.rendererOptions.metrics[{index}]");
        fields(metric, &["field", "unit", "icon"], &label)?;
        let pointer = metric["field"].as_str().unwrap_or_default();
        ensure!(
            pointer.chars().count() <= 64
                && pointer.strip_prefix("/data/").is_some_and(|key| {
                    !key.is_empty() && !key.contains('/') && key.split('~').skip(1).all(|escape| escape.starts_with(['0', '1']))
                }),
            "{label}.field must be a top-level /data/ pointer of at most 64 characters"
        );
        let unit = metric["unit"].as_str().unwrap_or_default();
        ensure!(
            !unit.trim().is_empty() && unit.chars().count() <= 24,
            "{label}.unit must be 1 to 24 characters"
        );
        card_icon(metric, &label)?;
    }
    Ok(())
}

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
            if id == "metrics"
                && let Some(metrics) = option.as_array()
            {
                header_metrics(metrics)?;
            } else {
                ensure!(
                    option.is_string() || option.is_number() || option.is_boolean(),
                    "presentation.rendererOptions.{id} must be a string, number or boolean"
                );
            }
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
/// `presentation.noun` (`extractors::noun`) when it names one and declares no noun of its own, and its default field
/// phrases (`extractors::field_phrases`) where it declares none, so every surface reads the same declared words from
/// the document. A saved document keeps the definition it recorded: one from before the
/// defaults reads the same in the CLI and the viewer. Presentation stays out of the definition digest, so the default
/// never changes it.
pub fn recorded_definition(definition: &Value) -> Value {
    let mut recorded = definition.clone();
    // A scripted built-in (`{builtin, script}`) reads with its built-in's words too.
    let Some(extractor) = crate::extractors::builtin(definition) else {
        return recorded;
    };
    if let Some((singular, plural)) = crate::extractors::noun(extractor)
        && recorded["presentation"].get("noun").is_none()
    {
        recorded["presentation"]["noun"] = json!({"singular": singular, "plural": plural});
    }
    for (kind, field, phrase) in crate::extractors::field_phrases(extractor) {
        record_field_phrase(&mut recorded, kind, field, phrase);
    }
    recorded
}

/// Records a built-in extractor's default phrase for a kind's field (`extractors::field_phrases`) in `recorded`'s
/// `presentation.kinds.<kind>.fields.<field>.phrase`, where the definition declares none for that field, and where it
/// leaves room: a kind past the 64 a definition may present, or a field past a kind's 16, isn't added.
fn record_field_phrase(recorded: &mut Value, kind: &str, field: &str, phrase: &str) {
    let kinds = &mut recorded["presentation"]["kinds"];
    if kinds.get(kind).is_none() && kinds.as_object().is_some_and(|kinds| kinds.len() >= 64) {
        return;
    }
    let presented = &mut kinds[kind]["fields"];
    if presented.get(field).is_some_and(|entry| entry.get("phrase").is_some()) {
        return;
    }
    if presented.get(field).is_none() && presented.as_object().is_some_and(|fields| fields.len() >= 16) {
        return;
    }
    presented[field]["phrase"] = json!(phrase);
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
        fields(entry, &["color", "icon", "noun", "fields"], &label)?;
        card_icon(entry, &label)?;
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
        if let Some(presented) = entry.get("fields") {
            field_presentation(presented, &format!("{label}.fields"))?;
        }
    }
    parse(&serde_json::to_string(kinds)?)
}

/// `presentation.kinds.<kind>.fields`: per data field (at most 16, named in 1 to 64 characters), an optional `phrase`
/// of 1 to 64 characters that joins a relationship's source to the field's change (`requires`).
fn field_presentation(value: &Value, label: &str) -> Result<()> {
    let presented = object(value, label)?;
    ensure!(presented.len() <= 16, "{label} may name at most 16 fields");
    for (field, entry) in presented {
        ensure!(
            !field.is_empty() && field.chars().count() <= 64,
            "{label} has an invalid field {field:?}"
        );
        let label = format!("{label}.{field}");
        fields(entry, &["phrase"], &label)?;
        if let Some(phrase) = entry.get("phrase") {
            ensure!(
                phrase
                    .as_str()
                    .is_some_and(|text| !text.trim().is_empty() && text.chars().count() <= 64),
                "{label}.phrase must be text of 1 to 64 characters"
            );
        }
    }
    Ok(())
}
