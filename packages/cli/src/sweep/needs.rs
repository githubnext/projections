//! Candidates explore already knows can't run yet: one with an unmet need (see [`unmet`]) isn't swept, and its row is
//! `blocked` with what it needs, rather than extracted on every sampled change only to fail each time (cal.com's six
//! TypeScript packages that needed `yarn install` took minutes a change). It costs no extraction. Naming one with `-p`
//! sweeps it anyway, which is how a need reported wrongly is overridden. A candidate a definition already stands for
//! (adopted) is the person's, and is swept as defined.

use super::blocked::STATUS;
use serde_json::{Value, json};

/// The need kinds that are unmet as long as explore reports them: a program or package this machine or repository
/// lacks (`install`), which every extraction needs. A `network` need is met wherever the sweep can download, and a
/// configuration, build or environment need may still extract without it, unless explore marks it `blocking`.
const UNMET_KINDS: &[&str] = &["install"];

/// Whether a candidate's need stops every extraction until it's met: one of [`UNMET_KINDS`], or one explore marks
/// `blocking`.
fn unmet(need: &Value) -> bool {
    need["blocking"] == true || need["kind"].as_str().is_some_and(|kind| UNMET_KINDS.contains(&kind))
}

/// Of `projections`, those a sweep extracts, and a `blocked` row for each one left out: a candidate (not adopted) with
/// an [`unmet`] need, whose `error` says what it needs, each need's message naming what meets it, and whose `needs`
/// lists them.
pub fn split(candidates: &[Value], projections: Vec<String>) -> (Vec<String>, Vec<Value>) {
    let mut blocked = Vec::new();
    let swept = projections
        .into_iter()
        .filter(|id| {
            let Some(needs) = candidates
                .iter()
                .find(|candidate| candidate["id"] == id.as_str() && candidate["adopted"].is_null())
                .map(unmet_needs)
                .filter(|needs| !needs.is_empty())
            else {
                return true;
            };
            blocked.push(row(id, &needs));
            false
        })
        .collect();
    (swept, blocked)
}

/// A candidate's [`unmet`] needs.
fn unmet_needs(candidate: &Value) -> Vec<Value> {
    candidate["needs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|need| unmet(need))
        .cloned()
        .collect()
}

/// A candidate's `blocked` row for its unmet `needs`.
fn row(id: &str, needs: &[Value]) -> Value {
    let messages: Vec<&str> = needs.iter().filter_map(|need| need["message"].as_str()).collect();
    json!({
        "projection": id, "status": STATUS, "needs": needs,
        "error": format!(
            "Not swept, as explore found it can't run yet: {}. Once that's done, or to sweep it anyway, name it: projections explore --sweep -p {id}",
            messages.join("; ")
        ),
    })
}

/// Whether a row is one [`split`] left out: blocked before any extraction.
pub fn left_out(row: &Value) -> bool {
    row["status"] == STATUS && row["needs"].is_array()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_candidate_with_an_unmet_need_is_blocked_not_swept() {
        let install = json!({"kind": "install", "message": "the repository's own TypeScript isn't installed: run yarn install"});
        let candidates = [
            json!({"id": "typescript-public-api-web", "adopted": null, "needs": [install]}),
            // Met wherever the sweep downloads, or extracting without it.
            json!({"id": "go-public-api", "adopted": null, "needs": [{"kind": "network", "message": "downloads modules"}]}),
            json!({"id": "nuget-dependencies", "adopted": null, "needs": [{"kind": "configuration", "message": "set a property"}]}),
            // Explore's own word that it can't extract as proposed.
            json!({"id": "django-schema", "adopted": null,
                   "needs": [{"kind": "configuration", "blocking": true, "message": "set DJANGO_SETTINGS_MODULE"}]}),
            // A definition already stands for it: the person's, swept as defined.
            json!({"id": "typescript-public-api-docs", "adopted": "docs-api", "needs": [install]}),
        ];
        let ids = |ids: &[&str]| ids.iter().map(|id| (*id).to_owned()).collect::<Vec<_>>();
        let (swept, blocked) = split(
            &candidates,
            ids(&[
                "typescript-public-api-web",
                "go-public-api",
                "nuget-dependencies",
                "django-schema",
                "docs-api",
                "custom",
            ]),
        );
        assert_eq!(swept, ids(&["go-public-api", "nuget-dependencies", "docs-api", "custom"]));
        let blocked_ids: Vec<&str> = blocked.iter().filter_map(|row| row["projection"].as_str()).collect();
        assert_eq!(blocked_ids, ["typescript-public-api-web", "django-schema"]);
        assert_eq!(blocked[0]["status"], "blocked");
        assert_eq!(
            blocked[0]["error"],
            "Not swept, as explore found it can't run yet: the repository's own TypeScript isn't installed: run yarn install. Once that's done, or to sweep it anyway, name it: projections explore --sweep -p typescript-public-api-web"
        );
        assert!(left_out(&blocked[0]));
        assert!(!left_out(
            &json!({"projection": "x", "status": "blocked", "error": "every extraction failed"})
        ));
    }
}
