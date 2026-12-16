//! The `--pr-artifact` page: the `--html` page as a pull request's Artifacts tab shows it.

use serde_json::Value;

use super::{html_text, license_comment, title};
use crate::{artifact, render};

/// What a pull request artifact shows besides the viewer.
///
/// GitHub's preview runs the page's HTML in a frame that allows inline scripts but no WebAssembly, Workers, network
/// or `blob:` frames, and inserts it as the body's `innerHTML`, where `<script>` elements never run. So the page holds
/// the engine as JavaScript, loads renderer frames as `srcdoc`, takes GitHub's look, starts its scripts from one image's
/// `onload` (the only part that depends on how the preview inserts it), and shows the comparison as still images and
/// words first, which is what remains where scripts never run.
pub struct PrArtifact {
    /// The comparison drawn as still PNG images, by theme (`light`, `dark`).
    pub pictures: Vec<(&'static str, Vec<u8>)>,
    /// The comparison in words, as the CLI prints it.
    pub summary: String,
}

impl PrArtifact {
    /// The page for `document` with its still images: the comparison (or extraction) in words, as the CLI prints it.
    pub fn of(document: &Value, pictures: Vec<(&'static str, Vec<u8>)>) -> Self {
        let summary = if document["format"] == "projections.comparison" {
            render::comparison(document, &[])
        } else {
            render::extraction(document)
        };
        Self { pictures, summary }
    }
}

/// GitHub's preview policy for `embedded_html` artifacts, so the page behaves the same opened from a file.
const PR_ARTIFACT_POLICY: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; worker-src 'none'; frame-src 'none'; media-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";

/// Where a pull request artifact's reader learns more about Projections.
const HOMEPAGE: &str = "https://github.com/githubnext/projections";

/// Starts the page's scripts where GitHub's preview inserted them as `innerHTML`, where they never run: an image's
/// `onload` handler does, and replaces each `data-projections-boot` script with a copy, which runs. Where the scripts
/// already ran (a browser opening the file), the page's runtime is there and it does nothing.
const PR_ARTIFACT_LOADER: &str = r#"<img alt="" hidden src="data:image/gif;base64,R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==" onload="if(!window.projectionsExport)for(const s of document.querySelectorAll('script[data-projections-boot]')){const n=document.createElement('script');n.type=s.type;n.textContent=s.textContent;s.replaceWith(n)}">"#;

/// A revision as a reader recognizes it: a commit's first 12 characters, else its ref.
fn revision(extraction: &Value) -> Option<String> {
    let revision = &extraction["provenance"]["revision"];
    let name = match revision["commit"].as_str() {
        Some(commit) => format!("commit {}", &commit[..commit.len().min(12)]),
        None => revision["ref"].as_str()?.to_owned(),
    };
    Some(if revision["dirty"] == true {
        format!("{name} with uncommitted changes")
    } else {
        name
    })
}

/// The first thing GitHub's Code view shows of a pull request artifact: what the file is, for someone deciding
/// whether to trust it.
fn comment(document: &Value) -> String {
    let comparison = document["format"] == "projections.comparison";
    let projection = if comparison {
        &document["after"]["projection"]
    } else {
        &document["projection"]
    };
    let id = projection["id"].as_str().unwrap_or("projection");
    let name = projection["title"].as_str().filter(|title| !title.is_empty()).unwrap_or(id);
    let what = if comparison {
        match (revision(&document["before"]), revision(&document["after"])) {
            (Some(before), Some(after)) => format!(", comparing {before} with {after}"),
            _ => String::new(),
        }
    } else {
        revision(document).map(|revision| format!(", at {revision}")).unwrap_or_default()
    };
    // `html_text` escapes `>`, so no text from the document can end the comment.
    format!(
        "<!--\nA Projections viewer, published as a pull request artifact: {name} (projection {id}){what}.\nMade with Projections {version}. It makes no network requests: everything it shows is in this file.\nMore: {HOMEPAGE}\n-->",
        name = html_text(name),
        id = html_text(id),
        what = html_text(&what),
        version = html_text(crate::VERSION),
    )
}

/// The page for a pull request's Artifacts tab: the comparison in words and still images first, which is all that
/// shows where its scripts never run, then the viewer.
pub(super) fn html(document: &Value, artifact: &PrArtifact, data: &str, notices: &str, script: &str, style: &str) -> String {
    let picture = picture(&artifact.pictures);
    format!(
        r#"<!doctype html>
{comment}
<html lang="en">
<head>
<meta charset="utf-8">
<meta http-equiv="Content-Security-Policy" content="{PR_ARTIFACT_POLICY}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="generator" content="Projections {version}">
<title>{title}</title>
<style>
html, body {{ margin: 0; min-height: 100%; }}
.projections-still {{ display: flex; flex-direction: column; gap: 16px; margin: 0; padding: 16px; color-scheme: light dark; color: CanvasText; background: Canvas; font: 14px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif; }}
.projections-still picture {{ order: -1; }}
.projections-still img {{ display: block; max-width: 100%; height: auto; }}
.projections-still pre {{ margin: 0; white-space: pre-wrap; font: 12px/1.5 ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace; }}
</style>
</head>
<body>
<div id="root"><figure class="projections-still"><pre>{summary}</pre>{picture}</figure></div>
<style>{style}</style>
{license}
<script type="application/json" id="projections-export">{data}</script>
<script type="application/gzip" id="projections-notices">{notices}</script>
<script type="module" data-projections-boot>{script}</script>
<script>window.projectionsExport = true</script>
{PR_ARTIFACT_LOADER}
</body>
</html>
"#,
        comment = comment(document),
        version = html_text(crate::VERSION),
        title = html_text(&title(document)),
        summary = html_text(&artifact.summary),
        license = license_comment(),
    )
}

/// The comparison's still images as one `<picture>`, the dark one where the reader's system is dark.
fn picture(pictures: &[(&'static str, Vec<u8>)]) -> String {
    let source = |png: &[u8]| format!("data:image/png;base64,{}", artifact::base64(png));
    let light = pictures.iter().find(|(theme, _)| *theme == "light").or(pictures.first());
    let Some((_, light)) = light else {
        return String::new();
    };
    let dark = pictures
        .iter()
        .find(|(theme, _)| *theme == "dark")
        .map(|(_, png)| format!(r#"<source media="(prefers-color-scheme: dark)" srcset="{}">"#, source(png)))
        .unwrap_or_default();
    format!(
        r#"<picture>{dark}<img alt="The comparison, drawn by its renderer" src="{}"></picture>"#,
        source(light)
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_pull_request_artifact_opens_on_what_it_is_then_the_comparison_in_words() {
        let side = |commit: &str| json!({"projection": {"id": "deps", "title": "Deps -->"}, "provenance": {"revision": {"kind": "commit", "commit": commit}}});
        let document = json!({"format": "projections.comparison", "before": side("aaaaaaaaaaaaaaaa"), "after": side("bbbbbbbbbbbbbbbb")});
        let artifact = PrArtifact {
            pictures: vec![("light", vec![1]), ("dark", vec![2])],
            summary: "Added <x>".into(),
        };
        let comment = comment(&document);
        assert!(
            comment.contains("(projection deps), comparing commit aaaaaaaaaaaa with commit bbbbbbbbbbbb."),
            "{comment}"
        );
        assert!(comment.contains("no network requests") && comment.ends_with("More: https://github.com/githubnext/projections\n-->"));
        // A title can't end the comment early.
        assert_eq!(comment.matches("-->").count(), 1, "{comment}");
        let html = html(&document, &artifact, "{}", "", "run()", ".viewer{}");
        assert!(html.starts_with(&format!("<!doctype html>\n{comment}\n")));
        // The summary comes before the long lines: the images, the viewer's style and every script.
        let summary = html.find("Added &lt;x&gt;").unwrap();
        for after in ["<picture>", ".viewer{}", "<script"] {
            assert!(summary < html.find(after).unwrap(), "{after}");
        }
    }
}
