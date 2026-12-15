//! What a document's picture draws, as its renderer reports it (the renderer message `drawn`, the SDK's `DrawnSize`):
//! the cards, rows, groups and bands it lays out after its folds and the Changes scope, and how many of them it draws as
//! changes. The snapshot page, opened as `--png` opens it, marks `data-projections-snapshot-drawn` with the largest
//! pane's report once every pane has painted; [`measure_with`] reads that instead of capturing an image.

use std::time::Instant;

use anyhow::{Context, Result};
use serde_json::{Value, json};

use super::{Browser, Request, evaluate_string, navigate, open, prepare, wait_ready};
use crate::browser;

/// How much a picture draws, as its renderer reported it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Drawn {
    /// What it lays out to be read on its own: each card, row, group or band once, a fold counting as one.
    pub items: u64,
    /// Of those, the ones drawn as a change (or presenting changes folded into them).
    pub changes: u64,
}

impl Drawn {
    /// A report as the snapshot page marks it, `{"items", "changes"}`; `None` for anything else, such as more changes
    /// than items.
    pub fn from_json(value: &Value) -> Option<Self> {
        let object = value.as_object()?;
        // Besides the two counts, only whether the picture opened on the item the snapshot names (`focused`).
        let focused = match object.get("focused") {
            None => 0,
            Some(Value::Bool(_)) => 1,
            Some(_) => return None,
        };
        if object.len() != 2 + focused {
            return None;
        }
        let (items, changes) = (value["items"].as_u64()?, value["changes"].as_u64()?);
        (changes <= items).then_some(Self { items, changes })
    }

    pub fn json(self) -> Value {
        json!({"items": self.items, "changes": self.changes})
    }
}

/// The page's report of what its picture draws, read once it is ready.
const REPORT: &str = "document.documentElement.dataset.projectionsSnapshotDrawn ?? ''";

/// Whether the ready page's renderers opened on the item its `--entity` names, as they reported it with what they draw
/// (the SDK's `DrawnSize.focused`): `None` when they don't say.
pub(super) fn focused(browser: &mut Browser, session: &str, deadline: Instant) -> Result<Option<bool>> {
    let report = evaluate_string(browser, session, REPORT, deadline)?;
    Ok(serde_json::from_str::<Value>(&report)
        .ok()
        .and_then(|value| value["focused"].as_bool()))
}

/// What `request`'s document draws once its renderer has painted it, opened in a browser from `browsers` as
/// [`super::render_with`] opens it, and `None` when its renderer doesn't say (it sends no `drawn`). `None` too when the
/// document's custom renderer is withheld (untrusted, or not at the revision): the built-in renderer drawn in its place
/// says nothing about what the projection's own renderer draws, so it isn't drawn at all.
pub async fn measure_with(request: Request, browsers: &browser::Pool) -> Result<Option<Drawn>> {
    let prepared = prepare(request).await?;
    if prepared.withheld {
        prepared.host.close().await;
        return Ok(None);
    }
    let host = prepared.host;
    let options = prepared.capture;
    let browsers = browsers.clone();
    let measured = tokio::task::spawn_blocking(move || {
        let (mut browser, page) = open(&options, &browsers)?;
        let session = page.session.clone();
        let deadline = Instant::now() + options.timeout;
        let report = navigate(&mut browser, &session, &options.url, deadline)
            .and_then(|()| wait_ready(&mut browser, &session, &options, deadline))
            .and_then(|()| evaluate_string(&mut browser, &session, REPORT, deadline));
        browsers.give(browser, page)?;
        report
    })
    .await;
    host.close().await;
    let report = measured.context("Measuring task failed")??;
    Ok(serde_json::from_str(&report).ok().as_ref().and_then(Drawn::from_json))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_report_is_two_counts_with_no_more_changes_than_items() {
        assert_eq!(
            Drawn::from_json(&json!({"items": 40, "changes": 6})),
            Some(Drawn { items: 40, changes: 6 })
        );
        assert_eq!(
            Drawn::from_json(&json!({"items": 40, "changes": 6, "focused": false})),
            Some(Drawn { items: 40, changes: 6 })
        );
        for value in [
            json!({"items": 4, "changes": 6}),
            json!({"items": -1, "changes": 0}),
            json!({"items": 4}),
            json!({"items": 4, "changes": 1, "more": 1}),
            json!({"items": 4, "changes": 1, "focused": "yes"}),
            json!("4/1"),
            Value::Null,
        ] {
            assert_eq!(Drawn::from_json(&value), None, "{value}");
        }
    }
}
