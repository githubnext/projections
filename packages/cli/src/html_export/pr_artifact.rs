//! The `--pr-artifact` page: the `--html` page as a pull request's Artifacts tab shows it.

use serde_json::Value;

use super::{asset, html_text, license_comment, packed, title};
use crate::{artifact, render};

mod constants;
mod palette;

use constants::MARK;

/// Device pixels per CSS pixel of the stills the page shows (`PrArtifact::pictures`), sharp on high-density displays.
pub const STILL_SCALE: f64 = 2.0;
/// The stills' width, CSS px: the Artifacts tab's preview frame's, which the page's view spans.
pub const STILL_WIDTH: u32 = 1066;
/// The preview frame's height, CSS px, and what the view takes above its stage there: the toolbar, and a one-line
/// notice band. Routine provenance (which files were compared) is never a band, so the one band it can count on is a
/// custom renderer's when the page leaves it out (too large with it, or withheld), which it says.
const FRAME_HEIGHT: u32 = 817;
const TOOLBAR_HEIGHT: u32 = 41;
const NOTICE_BAND_HEIGHT: u32 = 39;

/// The stills' height, CSS px: the stage of the page's view in the preview frame, so they are drawn as the view will
/// draw them there, at the same fit. A notice that wraps, or one the page can't foresee, leaves the stage shorter,
/// and the still is shown smaller to fit it.
pub fn still_height(document: &Value, carried: bool) -> u32 {
    let bands = if crate::document_renderer::bundle(document).is_some() && !carried {
        NOTICE_BAND_HEIGHT
    } else {
        0
    };
    FRAME_HEIGHT - TOOLBAR_HEIGHT - bands
}

/// GitHub's canvas, light and dark (its `bgColor-default`), the page's first paint before its stylesheet loads.
const CANVAS_LIGHT: &str = "#ffffff";
const CANVAS_DARK: &str = "#0d1117";
/// How long the fallback (the stills and the summary) waits to show, in case the page's scripts never run.
const FALLBACK_DELAY: &str = "2s";
/// How long the view's own loading indicators ("Starting…", "Computing…") wait to show while a still is held over the
/// stage: longer than the still takes to be placed, so none flashes before it.
const INDICATOR_DELAY: &str = "600ms";
/// The still's fade into the drawing, as the Inspector's `stillFadeMs` times it.
const FADE: &str = "180ms ease-out";

/// A PNG's signature, where its first chunk's type is, and where that header chunk keeps the width and the height.
const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";
const PNG_CHUNK_TYPE: std::ops::Range<usize> = 12..16;
const PNG_WIDTH_AT: usize = 16;
const PNG_HEIGHT_AT: usize = 20;
const PNG_SIZE_END: usize = 24;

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
    /// Whether the page's opening comment starts with the Projections mark ([`MARK`]), drawn in text.
    pub mark: bool,
}

impl PrArtifact {
    /// The page for `document` with its still images: the comparison (or extraction) in words, as the CLI prints it,
    /// its opening comment starting with the Projections mark when `mark` is set.
    /// The stills become palette PNGs ([`palette::compact`]), a third of the browser's capture.
    pub fn of(document: &Value, pictures: Vec<(&'static str, Vec<u8>)>, mark: bool) -> Self {
        let summary = if document["format"] == "projections.comparison" {
            render::comparison(document, &[])
        } else {
            render::extraction(document)
        };
        let pictures = pictures.into_iter().map(|(theme, png)| (theme, palette::compact(&png))).collect();
        Self { pictures, summary, mark }
    }
}

/// GitHub's preview policy for `embedded_html` artifacts, so the page behaves the same opened from a file.
const PR_ARTIFACT_POLICY: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; img-src data: blob:; font-src data:; connect-src 'none'; worker-src 'none'; frame-src 'none'; media-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'";

/// What the opening comment tells a reader of GitHub's Code view, which shows a pull request artifact's source.
const PREVIEW: &str = "To explore it in the viewer, switch this artifact from Code to Preview.";

/// Where a pull request artifact's reader learns more about Projections.
const HOMEPAGE: &str = "https://github.com/githubnext/projections";

/// Inflates the page script and the viewer's stylesheet, gzipped in base64 in `#projections-page` and
/// `#projections-style`, adds the stylesheet and runs the script as an inline module, which GitHub's policy allows
/// (`script-src 'unsafe-inline'`). A classic script, so it runs where the loader copies it as well as where the page
/// opens from a file.
const PR_ARTIFACT_BOOT: &str = concat!(
    "(()=>{const t=i=>new Response(new Blob([Uint8Array.from(atob(document.getElementById(i).textContent),",
    "c=>c.charCodeAt(0))]).stream().pipeThrough(new DecompressionStream('gzip'))).text();",
    "Promise.all([t('projections-page'),t('projections-style')]).then(([p,c])=>{const s=document.createElement('style');",
    "s.textContent=c;document.head.append(s);const m=document.createElement('script');m.type='module';m.textContent=p;",
    "document.body.append(m)})})()",
);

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

/// The first thing GitHub's Code view shows of a pull request artifact, where a reader lands first: the Projections
/// mark, when `mark` is set, then what the file is, for someone deciding whether to trust it, the comparison in brief
/// ([`render::brief`]), and how to see the viewer.
fn comment(document: &Value, mark: bool) -> String {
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
    let mark = if mark { format!("{}\n\n", MARK.join("\n")) } else { String::new() };
    let brief = render::brief(document).join("\n");
    // `html_text` escapes `>`, so no text from the document can end the comment, and the mark has no `--`.
    format!(
        "<!--\n{mark}A Projections viewer, published as a pull request artifact: {name} (projection {id}){what}.\n\n{brief}\n\n{PREVIEW}\nMade with Projections {version}. It makes no network requests: everything it shows is in this file.\nMore: {HOMEPAGE}\n-->",
        name = html_text(name),
        id = html_text(id),
        what = html_text(&what),
        brief = html_text(&brief),
        version = html_text(crate::VERSION),
    )
}

/// What the page carries for its viewer, each as its element holds it: the export data (JSON), and the notices, the
/// page script and the viewer's stylesheet, each gzipped in base64.
struct Parts<'a> {
    data: &'a str,
    notices: &'a str,
    script: &'a str,
    style: &'a str,
}

/// The page for a pull request's Artifacts tab, with its export `data` and `notices`. The page script and the viewer's
/// stylesheet are gzipped too, which the page's boot script inflates and runs: a third of their size, which GitHub
/// must download whole before it shows the page.
pub(super) fn html(document: &Value, artifact: &PrArtifact, data: &str, notices: &str) -> anyhow::Result<String> {
    let parts = Parts {
        data,
        notices,
        script: &packed(&asset("export/page.js")?)?,
        style: &packed(&asset("mount.css")?)?,
    };
    Ok(page(document, artifact, &parts))
}

/// The page for a pull request's Artifacts tab: the comparison in words and still images first, which is all that
/// shows where its scripts never run, then the viewer.
fn page(document: &Value, artifact: &PrArtifact, parts: &Parts) -> String {
    let Parts {
        data,
        notices,
        script,
        style,
    } = parts;
    let picture = picture(&artifact.pictures);
    format!(
        r#"{comment}
<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="color-scheme" content="light dark">
<style>
:root, html, body {{ color-scheme: light dark !important; background: {CANVAS_LIGHT} !important; color: #1f2328; }}
@media (prefers-color-scheme: dark) {{ :root, html, body {{ background: {CANVAS_DARK} !important; color: #f0f6fc; }} }}
html, body {{ margin: 0; min-height: 100%; }}
.projections-still {{ display: flex; flex-direction: column; gap: 16px; margin: 0; padding: 16px; font: 14px/1.5 -apple-system, BlinkMacSystemFont, "Segoe UI", "Noto Sans", Helvetica, Arial, sans-serif; animation: projections-reveal 0s {FALLBACK_DELAY} both; }}
@keyframes projections-reveal {{ from {{ visibility: hidden; }} }}
body:has(> .projections-placeholder) .ph-loading {{ animation: projections-reveal 0s {INDICATOR_DELAY} both; }}
.projections-still picture {{ order: -1; }}
.projections-still img {{ display: block; max-width: 100%; height: auto; }}
.projections-still pre {{ margin: 0; white-space: pre-wrap; font: 12px/1.5 ui-monospace, SFMono-Regular, "SF Mono", Menlo, Consolas, "Liberation Mono", monospace; }}
.projections-placeholder {{ position: fixed; z-index: 2147483000; display: flex; align-items: center; justify-content: center; overflow: hidden; background: inherit; pointer-events: none; transition: opacity {FADE}; }}
.projections-placeholder:not([data-placed]) {{ visibility: hidden; }}
.projections-placeholder[data-leaving] {{ opacity: 0; }}
.projections-placeholder picture {{ display: contents; }}
.projections-placeholder img {{ display: block; max-width: 100%; max-height: 100%; width: auto; height: auto; object-fit: scale-down; }}
@media (prefers-color-scheme: dark) {{ .projections-placeholder {{ background: {CANVAS_DARK}; }} }}
@media (prefers-color-scheme: light) {{ .projections-placeholder {{ background: {CANVAS_LIGHT}; }} }}
@media (prefers-reduced-motion: reduce) {{ .projections-placeholder {{ transition: none; }} }}
</style>
<meta http-equiv="Content-Security-Policy" content="{PR_ARTIFACT_POLICY}">
<meta name="viewport" content="width=device-width, initial-scale=1">
<meta name="generator" content="Projections {version}">
<title>{title}</title>
</head>
<body>
<div id="root"><figure class="projections-still"><pre>{summary}</pre>{picture}</figure></div>
{license}
<script type="application/json" id="projections-export">{data}</script>
<script type="application/gzip" id="projections-notices">{notices}</script>
<script type="application/gzip" id="projections-style">{style}</script>
<script type="application/gzip" id="projections-page">{script}</script>
<script data-projections-boot>{PR_ARTIFACT_BOOT}</script>
<script>window.projectionsExport = true</script>
{PR_ARTIFACT_LOADER}
</body>
</html>
"#,
        comment = comment(document, artifact.mark),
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
    // Its CSS size, the renderer's own scale, so it sits where the view will draw it.
    let size = png_size(light)
        .map(|[width, height]| format!(r#" width="{}" height="{}""#, css_px(width), css_px(height)))
        .unwrap_or_default();
    format!(
        r#"<picture>{dark}<img alt="The comparison, drawn by its renderer"{size} src="{}"></picture>"#,
        source(light)
    )
}

/// A PNG's width and height in device pixels, from its header, if it is one.
fn png_size(png: &[u8]) -> Option<[u32; 2]> {
    let header = png.get(..PNG_SIZE_END)?;
    (header.starts_with(PNG_SIGNATURE) && &header[PNG_CHUNK_TYPE] == b"IHDR").then(|| {
        let at = |offset: usize| u32::from_be_bytes([header[offset], header[offset + 1], header[offset + 2], header[offset + 3]]);
        [at(PNG_WIDTH_AT), at(PNG_HEIGHT_AT)]
    })
}

/// Device pixels as CSS pixels, at the stills' scale.
fn css_px(device: u32) -> u32 {
    (f64::from(device) / STILL_SCALE).round() as u32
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
            mark: true,
        };
        let comment = comment(&document, true);
        assert!(
            comment.contains("(projection deps), comparing commit aaaaaaaaaaaa with commit bbbbbbbbbbbb."),
            "{comment}"
        );
        assert!(comment.contains("no network requests") && comment.ends_with("More: https://github.com/githubnext/projections\n-->"));
        // A title can't end the comment early.
        assert_eq!(comment.matches("-->").count(), 1, "{comment}");
        let parts = Parts {
            data: "{}",
            notices: "",
            script: "c2NyaXB0",
            style: "c3R5bGU=",
        };
        let html = page(&document, &artifact, &parts);
        // The comment comes first, before the doctype, which a comment may precede without changing how the page parses.
        assert!(html.starts_with(&format!("{comment}\n<!doctype html>\n")));
        // The summary comes before the long lines: the images, the viewer's style and every script.
        let summary = html.find("Added &lt;x&gt;").unwrap();
        for after in ["<picture>", "c3R5bGU=", "c2NyaXB0", "<script"] {
            assert!(summary < html.find(after).unwrap(), "{after}");
        }
    }

    #[test]
    fn the_opening_comment_says_what_changed_and_how_to_see_the_viewer() {
        // 11 packages added, after a relationship the comparator put first; one package's label is markup.
        let package = |n: usize| {
            let label = if n == 0 { "<b>".to_owned() } else { format!("pkg-{n}") };
            json!({"id": format!("p{n}"), "kind": "package", "label": label})
        };
        let entities: Vec<Value> = (0..11).map(package).collect();
        let extraction = |entities: Vec<Value>, relationships: Value| json!({"schema": "graph/v0", "entities": entities, "relationships": relationships});
        let side = |extraction: Value| json!({"projection": {"id": "deps"}, "extraction": extraction});
        let relationship = json!([{"id": "r", "from": "p1", "to": "p2", "kind": "uses"}]);
        let mut changes = vec![json!({"id": "c-r", "collection": "relationships", "status": "added", "after": ["r"]})];
        changes.extend(
            (0..11).map(|n| json!({"id": format!("c{n}"), "collection": "entities", "status": "added", "after": [format!("p{n}")]})),
        );
        let order: Vec<Value> = changes.iter().map(|change| change["id"].clone()).collect();
        let document = json!({
            "format": "projections.comparison",
            "before": side(extraction(vec![package(1), package(2)], json!([]))),
            "after": side(extraction(entities, relationship)),
            "comparison": {"changes": changes, "steps": [{"kind": "add", "changes": order}]},
        });
        let comment = comment(&document, false);
        let lines: Vec<&str> = comment.lines().collect();
        let counts = lines.iter().position(|line| *line == "12 changes: 12 added.").expect(&comment);
        // The first few by name and kind, the items before the relationship the comparator put first, then how many
        // more; the label is escaped.
        assert_eq!(lines[counts + 1], "  + &lt;b&gt; (package)");
        assert_eq!(lines[counts + 4], "  + pkg-3 (package)");
        assert_eq!(lines[counts + 5], "    …and 8 more added.");
        assert!(lines.contains(&PREVIEW), "{comment}");
        assert_eq!(comment.matches("-->").count(), 1, "{comment}");
    }

    #[test]
    fn the_opening_comment_starts_with_the_mark_unless_it_is_left_out() {
        for line in MARK {
            assert!(line.chars().count() <= constants::MARK_COLUMNS, "{line:?}");
            assert_eq!(line.trim_end(), *line, "trailing spaces: {line:?}");
            assert!(line.chars().all(|character| character == '#' || character == ' '), "{line:?}");
        }
        let document = json!({"projection": {"id": "deps"}, "provenance": {"revision": {"kind": "commit", "commit": "a".repeat(40)}}});
        let marked = comment(&document, true);
        let plain = comment(&document, false);
        let text = plain.strip_prefix("<!--\n").unwrap();
        assert!(text.starts_with("A Projections viewer"), "{plain}");
        assert_eq!(marked, format!("<!--\n{}\n\n{text}", MARK.join("\n")));
        // Only the comment's own delimiters: `--` anywhere else would end it.
        assert_eq!(marked.matches("--").count(), 2, "{marked}");
    }

    #[test]
    fn a_still_shows_at_its_css_size_from_its_png_header() {
        let mut png = PNG_SIGNATURE.to_vec();
        png.extend_from_slice(&[0, 0, 0, 13]);
        png.extend_from_slice(b"IHDR");
        png.extend_from_slice(&2132_u32.to_be_bytes());
        png.extend_from_slice(&1424_u32.to_be_bytes());
        assert_eq!(png_size(&png), Some([2132, 1424]));
        assert!(picture(&[("light", png)]).contains(r#" width="1066" height="712""#));
    }

    #[test]
    fn a_still_is_the_stage_under_the_toolbar_and_a_left_out_custom_renderers_notice() {
        let built_in = json!({"format": "projections.extraction", "provenance": {"definition": {"renderer": "graph"}}});
        assert_eq!(still_height(&built_in, false), 776);
        let custom =
            json!({"format": "projections.comparison", "after": {"provenance": {"definition": {"renderer": {"bundle": "r/dist"}}}}});
        assert_eq!(still_height(&custom, false), 737);
        // A page that carries its custom renderer has no notice.
        assert_eq!(still_height(&custom, true), 776);
        assert_eq!(png_size(b"not a png at all, though long enough"), None);
    }
}
