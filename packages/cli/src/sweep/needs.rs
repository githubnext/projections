//! Candidates explore already knows can't run yet: one with an unmet need (see [`unmet`]) isn't swept, and its row is
//! `blocked` with what it needs, rather than extracted on every sampled change only to fail each time (cal.com's six
//! TypeScript packages that needed `yarn install` took minutes a change). It costs no extraction. Naming one with `-p`
//! sweeps it anyway, which is how a need reported wrongly is overridden. A candidate a definition already stands for
//! (adopted) is the person's, and is swept as defined.
//!
//! A candidate swept with needs explore reported (one that may still extract, such as the network or a configuration,
//! or one named with `-p`) carries them on its row ([`annotate`]), so a failure on every change is told beside what it
//! needed first ([`failed_text`]): eShopOnWeb's `dotnet-di-web`, which needs the network, read only as failed 15/15
//! when swept offline.

use super::blocked::STATUS;
use serde_json::{Value, json};

/// The need kinds that are unmet as long as explore reports them: a program or package this machine or repository
/// lacks (`install`), which every extraction needs. A `network` need is met wherever the sweep can download, and a
/// configuration, build or environment need may still extract without it, unless explore marks it `blocking`.
const UNMET_KINDS: &[&str] = &["install"];

/// The need kind met wherever the sweep can download: online, it can't be why an extraction failed.
const NETWORK_KIND: &str = "network";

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

/// Whether a row is one [`split`] left out: blocked before any extraction, so it has no tally (`failed`).
pub fn left_out(row: &Value) -> bool {
    row["status"] == STATUS && row["needs"].is_array() && row["failed"].is_null()
}

/// Of the `needs` explore reported for a candidate, those its failures may come from: offline, all of them; online, all
/// but the [`NETWORK_KIND`] ones, which a sweep that can download meets, so an online failure never blames `--offline`.
pub fn applying(needs: &[Value], offline: bool) -> Vec<Value> {
    needs
        .iter()
        .filter(|need| offline || need["kind"] != NETWORK_KIND)
        .cloned()
        .collect()
}

/// The candidates `blocked` names, each with only the needs explore reported for it that apply to the sweep that found
/// it blocked ([`applying`]): a kept sweep, offline when `kept_offline` says so for its ID, or adopt's own, `offline`.
pub fn told(
    candidates: &[Value],
    blocked: &[(String, String, super::blocked::Swept)],
    kept_offline: impl Fn(&str) -> bool,
    offline: bool,
) -> Vec<Value> {
    blocked
        .iter()
        .filter_map(|(id, _, swept)| {
            let candidate = candidates.iter().find(|candidate| candidate["id"] == id.as_str())?;
            let found_offline = match swept {
                super::blocked::Swept::Kept => kept_offline(id),
                super::blocked::Swept::Now => offline,
            };
            let needs = candidate["needs"].as_array().map(Vec::as_slice).unwrap_or_default();
            Some(json!({"id": id, "needs": applying(needs, found_offline)}))
        })
        .collect()
}

/// `row`, a swept candidate's (not adopted), with the needs explore reported for it that apply to a sweep `offline` or
/// not ([`applying`]) as `needs`, when it has any.
pub fn annotate(candidates: &[Value], mut row: Value, offline: bool) -> Value {
    let needs = candidates
        .iter()
        .find(|candidate| candidate["id"] == row["projection"] && candidate["adopted"].is_null())
        .and_then(|candidate| candidate["needs"].as_array())
        .map(|needs| applying(needs, offline))
        .filter(|needs| !needs.is_empty());
    if let (Some(needs), Some(fields)) = (needs, row.as_object_mut()) {
        fields.insert("needs".to_owned(), Value::Array(needs));
    }
    row
}

/// What a swept row that failed says of the needs explore reported for it, which may be why: none without them.
pub fn failed_text(row: &Value) -> Option<String> {
    let messages: Vec<&str> = row["needs"]
        .as_array()?
        .iter()
        .filter_map(|need| need["message"].as_str())
        .collect();
    (!messages.is_empty()).then(|| format!("explore reported it needs, which may be why: {}", messages.join("; ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn adopt_tells_a_blocked_candidates_needs_in_the_mode_it_failed_in() {
        use super::super::blocked::Swept;
        let network = json!({"kind": "network", "message": "downloads modules"});
        let candidates = [json!({"id": "kept", "needs": [network]}), json!({"id": "now", "needs": [network]})];
        let blocked = [
            ("kept".to_owned(), "failed".to_owned(), Swept::Kept),
            ("now".to_owned(), "failed".to_owned(), Swept::Now),
        ];
        let needs = |told: &[Value], id: &str| {
            let candidate = told.iter().find(|candidate| candidate["id"] == id).unwrap();
            candidate["needs"].as_array().unwrap().len()
        };
        // The kept sweep found it offline, while adopt runs online: its network need may still be why.
        let told = told(&candidates, &blocked, |id| id == "kept", false);
        assert_eq!((needs(&told, "kept"), needs(&told, "now")), (1, 0));
        // And the other way round.
        let told = super::told(&candidates, &blocked, |_| false, true);
        assert_eq!((needs(&told, "kept"), needs(&told, "now")), (0, 1));
    }

    #[test]
    fn an_online_sweep_never_blames_a_failure_on_a_network_need() {
        let network =
            json!({"kind": "network", "message": "Its extractor may download from NuGet feeds (dotnet build); --offline refuses it"});
        let configuration = json!({"kind": "configuration", "message": "set inputs.project"});
        let candidates = [
            json!({"id": "dotnet-public-api", "adopted": null, "needs": [network]}),
            json!({"id": "dotnet-di", "adopted": null, "needs": [network, configuration]}),
        ];
        let row = |id: &str| json!({"projection": id, "status": "ready"});
        // Online, a network need is met, so it isn't why every extraction failed; the others may still be.
        let online = annotate(&candidates, row("dotnet-public-api"), false);
        assert!(online.get("needs").is_none());
        assert_eq!(failed_text(&online), None);
        let online = annotate(&candidates, row("dotnet-di"), false);
        assert_eq!(
            failed_text(&online).as_deref(),
            Some("explore reported it needs, which may be why: set inputs.project")
        );
        // Offline, it may be.
        let offline = annotate(&candidates, row("dotnet-public-api"), true);
        assert!(failed_text(&offline).is_some_and(|text| text.ends_with("--offline refuses it")));
    }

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
        // One swept with needs carries them, so its failures are told beside them.
        let swept = annotate(&candidates, json!({"projection": "go-public-api", "status": "ready"}), true);
        assert_eq!(swept["needs"][0]["kind"], "network");
        assert_eq!(
            failed_text(&swept).as_deref(),
            Some("explore reported it needs, which may be why: downloads modules")
        );
        let mut tallied = swept.clone();
        tallied["status"] = json!("blocked");
        tallied["failed"] = json!(15);
        assert!(!left_out(&tallied));
        assert!(
            annotate(&candidates, json!({"projection": "custom", "status": "ready"}), true)
                .get("needs")
                .is_none()
        );
    }
}
