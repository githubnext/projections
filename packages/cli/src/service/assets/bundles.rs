//! Renderer bundles: custom ones from a projection's definition revision or
//! the fixtures, and the path and check probe rules every bundle follows.

use std::sync::Arc;

use anyhow::Context as _;
use axum::{http::StatusCode, response::Response};
use subtle::ConstantTimeEq;

use super::{RENDERER_CSP, files::static_response};
use crate::{
    fixtures,
    runtime::Runner,
    service::{
        http::{HttpError, projection_parameter},
        state::{FixturesState, ServiceState, blocking_runner},
    },
};

pub(super) fn renderer_path(path: &str) -> Result<(), HttpError> {
    if path.is_empty() || path.contains(['\\', '\0']) || path.split('/').any(|part| part.is_empty() || part == "." || part == "..") {
        return Err(HttpError::new(StatusCode::BAD_REQUEST, "Invalid renderer path"));
    }
    Ok(())
}

/// Serves a custom renderer bundle file from a projection's definition revision.
/// `/custom-renderers/<capability>/<commit|working-tree>/<projection>/<path>`
pub(super) async fn custom(state: &Arc<ServiceState>, rest: &str) -> Result<Response, HttpError> {
    let unknown = || HttpError::new(StatusCode::NOT_FOUND, "Unknown custom renderer");
    let (capability, rest) = rest.split_once('/').ok_or_else(unknown)?;
    if (state.document.is_some() && !state.custom_renderers && state.renderer_bundle.is_none())
        || !bool::from(capability.as_bytes().ct_eq(state.capability.as_bytes()))
    {
        return Err(unknown());
    }
    if let Some(fixtures) = &state.fixtures {
        return fixture_renderer(fixtures, rest).await;
    }
    if let (Some(directory), Some(document)) = (&state.renderer_bundle, &state.document) {
        return document_renderer(directory, document, rest).await;
    }
    // Relative subresource URLs keep the revision because it is a path segment.
    let (reference, rest) = rest.split_once('/').ok_or_else(unknown)?;
    if reference != "working-tree"
        && !([40, 64].contains(&reference.len()) && reference.bytes().all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte)))
    {
        return Err(HttpError::new(
            StatusCode::BAD_REQUEST,
            "Custom renderer revisions are a full commit or working-tree",
        ));
    }
    let reference = reference.to_owned();
    let (id, path) = rest.split_once('/').ok_or_else(unknown)?;
    let id = projection_parameter(Some(&format!("projection={id}")))?;
    renderer_path(path)?;
    // A renderer its package builds shows only a build that succeeded: never what an earlier one left behind.
    if reference == "working-tree"
        && let Some(why) = state.renderer_builds.as_ref().and_then(|builds| builds.unavailable(&id))
    {
        return Err(HttpError::new(StatusCode::CONFLICT, why));
    }
    let filename = path.to_owned();
    let trusted = state.trust;
    let bytes = blocking_runner(state, move |runner| {
        let definitions = runner.discover(&reference)?;
        let definition = definitions
            .iter()
            .find(|definition| definition["id"] == id.as_str())
            .with_context(|| format!("Projection {id} is not defined at {reference}"))?;
        if !trusted && Runner::renderer_requires_trust(definition) {
            return Ok(None);
        }
        runner.renderer_file(&id, &reference, &filename).map(Some)
    })
    .await
    .map_err(|error| HttpError::new(StatusCode::NOT_FOUND, error.1))?
    .ok_or_else(|| {
        HttpError::new(
            StatusCode::FORBIDDEN,
            "This custom renderer is repository code, so it runs only with --trust (in VS Code, a trusted workspace)",
        )
    })?;
    Ok(static_response(bytes, path, RENDERER_CSP))
}

/// Serves a file of a saved document's custom renderer from its built bundle:
/// `/custom-renderers/<capability>/<revision>/<projection>/<index.html|renderer.json>`, for the document's projection
/// only. The revision is the Inspector's own, and names nothing here.
async fn document_renderer(directory: &std::path::Path, document: &serde_json::Value, rest: &str) -> Result<Response, HttpError> {
    let unknown = || HttpError::new(StatusCode::NOT_FOUND, "Unknown custom renderer");
    let (_, rest) = rest.split_once('/').ok_or_else(unknown)?;
    let (id, filename) = rest.split_once('/').ok_or_else(unknown)?;
    if id != crate::document_renderer::projection(document) || !fixtures::RENDERER_FILES.contains(&filename) {
        return Err(unknown());
    }
    let (directory, name) = (directory.to_path_buf(), filename.to_owned());
    let bytes = tokio::task::spawn_blocking(move || fixtures::bundle_file(&directory, &name))
        .await
        .map_err(|error| HttpError::new(StatusCode::NOT_FOUND, error.to_string()))?
        .map_err(|error| HttpError::new(StatusCode::NOT_FOUND, format!("{error:#}")))?;
    Ok(static_response(bytes, filename, RENDERER_CSP))
}

/// Serves a fixture renderer bundle file:
/// `/custom-renderers/<capability>/fixtures/<key>/<index.html|renderer.json>`.
async fn fixture_renderer(fixtures: &FixturesState, rest: &str) -> Result<Response, HttpError> {
    let unknown = || HttpError::new(StatusCode::NOT_FOUND, "Unknown custom renderer");
    let (key, filename) = rest
        .strip_prefix("fixtures/")
        .and_then(|rest| rest.split_once('/'))
        .ok_or_else(unknown)?;
    if !fixtures::RENDERER_FILES.contains(&filename) {
        return Err(unknown());
    }
    let directory = fixtures.current.borrow().fixtures.bundles.get(key).cloned().ok_or_else(unknown)?;
    let name = filename.to_owned();
    let bytes = tokio::task::spawn_blocking(move || fixtures::bundle_file(&directory, &name))
        .await
        .map_err(|error| HttpError::new(StatusCode::NOT_FOUND, error.to_string()))?
        .map_err(|error| HttpError::new(StatusCode::NOT_FOUND, format!("{error:#}")))?;
    let bytes = if filename == "index.html" {
        inject_probe(bytes, &fixtures.probe)
    } else {
        bytes
    };
    Ok(static_response(bytes, filename, RENDERER_CSP))
}

/// Inserts the check probe before the document's first script, so it sees every listener the renderer adds (the
/// `still-controls` check), and before `</head>` where that comes first, so the head's `<meta charset>` stays at its
/// start; at the start of a document with neither (`probe_position`).
pub(super) fn inject_probe(html: Vec<u8>, probe: &str) -> Vec<u8> {
    let at = probe_position(&html);
    let mut result = Vec::with_capacity(html.len() + probe.len() + 17);
    result.extend_from_slice(&html[..at]);
    result.extend_from_slice(b"<script>");
    result.extend_from_slice(probe.as_bytes());
    result.extend_from_slice(b"</script>");
    result.extend_from_slice(&html[at..]);
    result
}

/// Elements whose content is text, not markup, so a `<script` inside one isn't a script: skipped whole.
const RAW_TEXT: [&[u8]; 4] = [b"style", b"title", b"textarea", b"noscript"];

/// Where the probe goes: the first `<script` start tag or `</head>`, outside comments, the attributes of other tags,
/// raw-text elements and (inert) templates; else after a leading doctype (`doctype_end`), so the page stays in
/// standards mode.
fn probe_position(html: &[u8]) -> usize {
    let mut index = 0;
    while index < html.len() {
        let rest = &html[index..];
        if rest.starts_with(b"<!--") {
            index += find(rest, b"-->").map_or(rest.len(), |end| end + 3);
        } else if is_tag(rest, b"<script") || is_tag(rest, b"</head") {
            return index;
        } else if is_tag(rest, b"<template") {
            index += template_end(rest);
        } else if let Some(length) = raw_text_end(rest) {
            index += length;
        } else if rest.len() > 1 && rest[0] == b'<' && rest[1].is_ascii_alphabetic() {
            index += tag_end(rest);
        } else {
            index += 1;
        }
    }
    doctype_end(html)
}

/// The length of the tag `rest` starts with, to just past its `>`, its attributes' quoted values skipped whole.
fn tag_end(rest: &[u8]) -> usize {
    let mut quote = None;
    for (offset, &byte) in rest.iter().enumerate() {
        match quote {
            Some(open) if byte == open => quote = None,
            Some(_) => {}
            None if byte == b'"' || byte == b'\'' => quote = Some(byte),
            None if byte == b'>' => return offset + 1,
            None => {}
        }
    }
    rest.len()
}

/// The length of the `<template>` element `rest` starts with, to just past its matching `</template>`.
fn template_end(rest: &[u8]) -> usize {
    let mut depth = 0usize;
    let mut index = 0;
    while index < rest.len() {
        let here = &rest[index..];
        if here.starts_with(b"<!--") {
            index += find(here, b"-->").map_or(here.len(), |end| end + 3);
        } else if let Some(length) = raw_text_end(here) {
            index += length;
        } else if is_tag(here, b"<template") {
            depth += 1;
            index += tag_end(here);
        } else if is_tag(here, b"</template") {
            depth -= 1;
            index += tag_end(here);
            if depth == 0 {
                return index;
            }
        } else if here[0] == b'<' && here.get(1).is_some_and(u8::is_ascii_alphabetic) {
            index += tag_end(here);
        } else {
            index += 1;
        }
    }
    rest.len()
}

/// The length of the script or raw-text element `rest` starts with, to just past its end tag, if it starts with one:
/// its body is text, whatever tags it holds.
fn raw_text_end(rest: &[u8]) -> Option<usize> {
    let name = std::iter::once(b"script".as_slice())
        .chain(RAW_TEXT)
        .find(|name| is_tag(rest, &[b"<", *name].concat()))?;
    let close = [b"</", name].concat();
    Some(find_ignoring_case(rest, &close).map_or(rest.len(), |end| end + close.len()))
}

/// Just past a doctype the document starts with (after any whitespace), or 0 without one.
fn doctype_end(html: &[u8]) -> usize {
    let start = html.iter().position(|byte| !byte.is_ascii_whitespace()).unwrap_or(html.len());
    let rest = &html[start..];
    if rest.len() >= 9 && rest[..9].eq_ignore_ascii_case(b"<!doctype") {
        start + tag_end(rest)
    } else {
        0
    }
}

/// Whether `rest` starts with the tag opening `tag` (any case), followed by the end of its name.
fn is_tag(rest: &[u8], tag: &[u8]) -> bool {
    rest.len() > tag.len()
        && rest[..tag.len()].eq_ignore_ascii_case(tag)
        && matches!(rest[tag.len()], b'>' | b'/' | b' ' | b'\t' | b'\n' | b'\r' | b'\x0c')
}

fn find(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack.windows(needle.len()).position(|window| window == needle)
}

fn find_ignoring_case(haystack: &[u8], needle: &[u8]) -> Option<usize> {
    haystack
        .windows(needle.len())
        .position(|window| window.eq_ignore_ascii_case(needle))
}

#[cfg(test)]
mod tests {
    use super::inject_probe;

    fn injected(html: &str) -> String {
        String::from_utf8(inject_probe(html.as_bytes().to_vec(), "probe()")).unwrap()
    }

    #[test]
    fn the_probe_runs_before_the_renderers_first_script_and_after_the_heads_charset() {
        assert_eq!(
            injected(
                r#"<html><head><meta charset="utf-8"><script>early()</script><script type="module" src="a.js"></script></head></html>"#
            ),
            r#"<html><head><meta charset="utf-8"><script>probe()</script><script>early()</script><script type="module" src="a.js"></script></head></html>"#,
        );
        // With no script in the head, at its end, before a body's scripts.
        assert_eq!(
            injected("<HEAD><title>t</title></HEAD><body><SCRIPT>late()</SCRIPT></body>"),
            "<HEAD><title>t</title><script>probe()</script></HEAD><body><SCRIPT>late()</SCRIPT></body>",
        );
        assert_eq!(injected("<body>x</body>"), "<script>probe()</script><body>x</body>");
    }

    #[test]
    fn a_script_in_a_comment_or_raw_text_is_not_one() {
        assert_eq!(
            injected(
                "<head><!-- <script>x</script> --><style>a::after{content:'<script>'}</style><title><script></title><script src=a.js></script></head>"
            ),
            "<head><!-- <script>x</script> --><style>a::after{content:'<script>'}</style><title><script></title><script>probe()</script><script src=a.js></script></head>",
        );
        // In a quoted attribute, or an inert template however nested.
        assert_eq!(
            injected(
                r#"<head><meta content="Use <script> here"><template><template><script>x()</script></template><script>y()</script></template><script>z()</script></head>"#
            ),
            r#"<head><meta content="Use <script> here"><template><template><script>x()</script></template><script>y()</script></template><script>probe()</script><script>z()</script></head>"#,
        );
        // A template's tag-like strings in CSS or a script are text, not markup.
        assert_eq!(
            injected(
                "<head><template><style>a::after{content:'</template>'}</style><script>let t = '<template>'</script></template><script>z()</script></head>"
            ),
            "<head><template><style>a::after{content:'</template>'}</style><script>let t = '<template>'</script></template><script>probe()</script><script>z()</script></head>",
        );
        // Nowhere to go but the start: after the doctype, so the page stays in standards mode.
        assert_eq!(
            injected("<!DOCTYPE html><template>"),
            "<!DOCTYPE html><script>probe()</script><template>"
        );
        // Not a script tag: a longer name.
        assert_eq!(
            injected("<head><scripts></scripts></head>"),
            "<head><scripts></scripts><script>probe()</script></head>"
        );
    }
}
