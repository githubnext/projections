//! The viewer's tool results and defaults as this version reads and reports them, whichever version started the
//! viewer.

use anyhow::{Result, ensure};

/// The viewer tool `tool`'s result, `structured`, as this version reports it: a screenshot's (unless it is a refusal,
/// `error`) is `projections.screenshot` version 1 (decision 0122), and a viewer an earlier version started also names
/// its color mode `theme`, or names it only that, which becomes `colorMode`.
pub(super) fn screenshot_result(tool: &str, error: bool, structured: &mut serde_json::Value) {
    if tool != "screenshot" || error {
        return;
    }
    if let Some(result) = structured.as_object_mut()
        && let Some(color_mode) = result.remove("theme")
    {
        result.entry("colorMode").or_insert(color_mode);
    }
}

/// The `format` and major `version` of the document the viewer tool `tool`'s result is printed as with `--json`: a
/// screenshot's is version 1 (decision 0122: its color mode is `colorMode` alone).
pub(super) fn tool_document(tool: &str) -> (&'static str, u32) {
    if tool == "screenshot" {
        ("projections.screenshot", 1)
    } else {
        ("projections.view", 0)
    }
}

/// The color mode the viewer's page shows, from its defaults (`light`, `dark`, or none yet): a failure for a viewer an
/// earlier version started, which names it `theme`, rather than taking it for light.
pub(super) fn shown_color_mode(defaults: &serde_json::Value) -> Result<Option<&str>> {
    ensure!(
        defaults.get("colorMode").is_some() || defaults.get("theme").is_none(),
        "The running viewer was started by an earlier version of Projections, which doesn't say which color mode its page shows: give --color-mode, or stop it with projections view stop and start this version's with projections view show"
    );
    Ok(defaults["colorMode"].as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_earlier_versions_color_mode_is_reported_as_colormode_or_refused() {
        // An earlier version's screenshot result names its color mode `theme` too, or only that: reported as `colorMode`.
        let mut both = serde_json::json!({"theme": "dark", "colorMode": "dark", "width": 1});
        screenshot_result("screenshot", false, &mut both);
        assert_eq!(both, serde_json::json!({"colorMode": "dark", "width": 1}));
        let mut only = serde_json::json!({"theme": "dark"});
        screenshot_result("screenshot", false, &mut only);
        assert_eq!(only, serde_json::json!({"colorMode": "dark"}));
        // A refusal, and another tool's result, are as they are.
        let mut refusal = serde_json::json!({"theme": "x"});
        screenshot_result("screenshot", true, &mut refusal);
        screenshot_result("current_view", false, &mut refusal);
        assert_eq!(refusal, serde_json::json!({"theme": "x"}));
        assert_eq!(tool_document("screenshot"), ("projections.screenshot", 1));
        assert_eq!(tool_document("current_view"), ("projections.view", 0));
        // Its page's defaults name the color mode `theme`: that fails rather than being taken for light.
        let earlier_defaults = serde_json::json!({"projection": "p", "theme": "dark"});
        let unsaid = format!("{:#}", shown_color_mode(&earlier_defaults).unwrap_err());
        assert!(
            unsaid.contains("--color-mode") && unsaid.contains("projections view stop"),
            "{unsaid}"
        );
        assert_eq!(shown_color_mode(&serde_json::json!({"colorMode": "dark"})).unwrap(), Some("dark"));
        assert_eq!(shown_color_mode(&serde_json::json!({"colorMode": null})).unwrap(), None);
    }
}
