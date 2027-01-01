//! What a pull request artifact page's engine answers (the Inspector's `savedEngine`): the page runs no Engine, so the
//! CLI asks its own, as it writes the page, everything presenting the document asks, through the same requests the
//! page's engine would have sent ([`projections_engine::handle`]). The page holds the document as the Engine loads it,
//! so loading answers with what it is given, and the answers the document doesn't hold: the comparison's pairing,
//! attribution and review.

use anyhow::{Context, Result, bail, ensure};
use serde_json::{Map, Value, json};

/// The Engine's result for `operation` on `fields`, or an error saying what it rejected.
fn ask(operation: &str, fields: Value) -> Result<Value> {
    let mut request = Map::from_iter([("version".to_owned(), json!(0)), ("operation".to_owned(), json!(operation))]);
    request.extend(fields.as_object().cloned().unwrap_or_default());
    let mut response = projections_engine::handle(&serde_json::to_vec(&request)?);
    if response["ok"] == true {
        return Ok(response["result"].take());
    }
    let reasons: Vec<&str> = response["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|diagnostic| diagnostic["message"].as_str())
        .collect();
    bail!("The Engine rejected the document ({operation}): {}", reasons.join("; "))
}

/// `side`, an extraction document, as the Engine loads it: its revision checked and its extraction normalized, whose
/// digest must be the one it records.
fn loaded(side: &mut Value, name: &str) -> Result<()> {
    side["provenance"]["revision"] = ask("validate-revision", json!({"revision": side["provenance"]["revision"]}))?;
    let digested = ask("digest", json!({"extraction": side["extraction"]}))?;
    ensure!(
        digested["digest"] == side["digest"],
        "The {name} extraction's digest isn't the one it records"
    );
    side["extraction"] = digested["extraction"].clone();
    Ok(())
}

/// `document` as the Engine loads it, and what the page's engine answers besides: for a comparison, its `pairing`,
/// `attribution` and `review`; for an extraction, nothing.
pub(super) fn answers(document: &Value) -> Result<(Value, Value)> {
    let mut document = document.clone();
    if document["format"] != "projections.comparison" {
        loaded(&mut document, "saved")?;
        return Ok((document, json!({})));
    }
    loaded(&mut document["before"], "base")?;
    loaded(&mut document["after"], "head")?;
    let (before, after) = (&document["before"], &document["after"]);
    document["comparison"] = ask(
        "validate-comparison",
        json!({"before": before["extraction"], "after": after["extraction"], "comparison": document["comparison"]}),
    )?;
    let (before, after) = (&document["before"], &document["after"]);
    let answers = json!({
        "pairing": ask("pair", json!({"before": before, "after": after}))?,
        "attribution": ask("attribute", json!({"before": before, "after": after}))?,
        "review": ask("review", json!({"comparison": document["comparison"]})).context("reviewing the comparison")?,
    });
    Ok((document, answers))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SERVICES: &str = include_str!("../../../../examples/mermaid/test/fixtures/services.comparison.json");

    #[test]
    fn a_saved_comparison_is_held_as_the_engine_loads_it_with_its_answers() {
        let document: Value = serde_json::from_str(SERVICES).unwrap();
        let (loaded, answers) = answers(&document).unwrap();
        assert_eq!(loaded, document, "a saved comparison is already as the Engine loads it");
        assert_eq!(answers["pairing"]["pairing"], "same");
        assert_eq!(answers["review"]["status"], "changed");
        assert!(answers["attribution"]["status"].is_string(), "{answers}");
        let (loaded, answers) = super::answers(&document["before"]).unwrap();
        assert_eq!(loaded, document["before"]);
        assert_eq!(answers, json!({}), "an extraction's page asks nothing the document doesn't hold");
    }

    #[test]
    fn a_document_whose_digest_isnt_its_own_is_refused() {
        let mut document: Value = serde_json::from_str(SERVICES).unwrap();
        document["after"]["digest"] = document["before"]["digest"].clone();
        let error = answers(&document).unwrap_err().to_string();
        assert!(error.contains("head extraction's digest"), "{error}");
    }
}
