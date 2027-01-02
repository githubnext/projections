//! The bundled fonts an exported page's renderer documents share with its page script.
//!
//! The page script and every built-in renderer document hold the same fonts, as `data:` URLs (about 127 KB each), and
//! so does a custom renderer built with the renderer SDK. The page writes each renderer document, the custom
//! renderer's too, with every font the page script also holds named by a placeholder, `projections-font:<length>`, the
//! `data:` URL's length, and the page puts its own copy back before a frame loads the document (the Inspector's
//! `export/fonts.ts`). Only an exact copy of one of the page script's fonts is named: a font a custom renderer bundles
//! that differs from them stays in its document. Lengths name the fonts only when they tell the page script's apart;
//! when they don't, the documents keep their fonts.
//!
//! A pull request artifact page carries none of them (decision 0233): it is only viewed, never exported, so its text is
//! drawn in the viewer's system fonts. Its page script holds each font as an empty string ([`emptied`]), and its
//! renderer documents drop the `@font-face` rules that held them ([`dropped`]).

use std::collections::HashMap;

mod css;

/// What starts a bundled font's `data:` URL.
const FONT_URL: &str = "data:font/woff2;base64,";
/// What names a font in place of its `data:` URL.
const PLACEHOLDER: &str = "projections-font:";

/// The page script's fonts and how the page holds them: shared by placeholder, or, on a pull request artifact page,
/// not at all (decision 0233).
pub(super) struct Held {
    fonts: HashMap<usize, String>,
    viewers: bool,
}

impl Held {
    /// The fonts of the page `script`, which a pull request artifact page (`viewers`) carries none of.
    pub(super) fn on(script: &str, viewers: bool) -> Self {
        Self {
            fonts: of_script(script),
            viewers,
        }
    }

    /// A built-in renderer's `document`, as the page holds it.
    pub(super) fn document(&self, document: &str) -> String {
        if self.viewers {
            dropped(document, &self.fonts)
        } else {
            shared(document, &self.fonts)
        }
    }

    /// A custom renderer's `document`, as the page holds it, and whether it names fonts by placeholder for the page to
    /// put back (the export's `customFontsShared`).
    pub(super) fn custom(&self, document: &str) -> (String, bool) {
        if self.viewers {
            (dropped(document, &self.fonts), false)
        } else if let Some(shared) = shared_custom(document, &self.fonts) {
            (shared, true)
        } else {
            (document.to_owned(), false)
        }
    }

    /// The page `script`, as a pull request artifact page writes it: its fonts as empty strings.
    pub(super) fn script(&self, script: &str) -> String {
        emptied(script, &self.fonts)
    }
}

/// The fonts `script` (the page script) holds, by their `data:` URL's length, when the lengths tell them apart.
fn of_script(script: &str) -> HashMap<usize, String> {
    let urls: Vec<&str> = urls(script).map(|(_, url)| url).collect();
    let fonts: HashMap<usize, String> = urls.iter().map(|url| (url.len(), (*url).to_owned())).collect();
    let distinct: std::collections::HashSet<&str> = urls.into_iter().collect();
    if fonts.len() == distinct.len() { fonts } else { HashMap::new() }
}

/// `document` with each of `fonts` it holds named by its placeholder: a whole `data:` URL that is one of them, never
/// one that only starts with one (a font of its own, which stays).
fn shared(document: &str, fonts: &HashMap<usize, String>) -> String {
    let mut out = String::with_capacity(document.len());
    let mut copied = 0;
    for (start, url) in urls(document) {
        if fonts.get(&url.len()).is_some_and(|font| font == url) {
            out.push_str(&document[copied..start]);
            out.push_str(&format!("{PLACEHOLDER}{}", url.len()));
            copied = start + url.len();
        }
    }
    out.push_str(&document[copied..]);
    out
}

/// A custom renderer's `document` with each of `fonts` it holds named by its placeholder, when it holds any and nothing
/// of its own reads as a placeholder: the page puts fonts back only in a custom document the CLI rewrote (the export's
/// `customFontsShared`), and a token already in it would be read as one.
fn shared_custom(document: &str, fonts: &HashMap<usize, String>) -> Option<String> {
    if document.contains(PLACEHOLDER) {
        return None;
    }
    let shared = shared(document, fonts);
    (shared != document).then_some(shared)
}

/// The page `script` with each of `fonts` it holds as an empty string: the page adds no font it holds none of.
fn emptied(script: &str, fonts: &HashMap<usize, String>) -> String {
    let mut out = String::with_capacity(script.len());
    let mut copied = 0;
    for (start, url) in urls(script) {
        if fonts.get(&url.len()).is_some_and(|font| font == url) {
            out.push_str(&script[copied..start]);
            copied = start + url.len();
        }
    }
    out.push_str(&script[copied..]);
    out
}

/// `document` without the page script's `fonts` in the `@font-face` rules of its `<style>` elements: each `src` entry that
/// loads one goes, and a rule left with no source of its own goes whole, so its text is drawn in the fonts that follow in
/// its font stack. A source of its own stays, as does a font it holds anywhere else (a script's string, a comment).
fn dropped(document: &str, fonts: &HashMap<usize, String>) -> String {
    let ours = |url: &str| fonts.get(&url.len()).is_some_and(|font| font == url);
    let mut out = String::with_capacity(document.len());
    let mut copied = 0;
    for (style, end) in css::style_bodies(document) {
        for (start, stop) in css::font_face_rules(&document[style..end]) {
            let rule = &document[style + start..style + stop];
            let kept = css::without_sources(rule, ours);
            if kept.as_deref() == Some(rule) {
                continue;
            }
            out.push_str(&document[copied..style + start]);
            out.push_str(kept.as_deref().unwrap_or_default());
            copied = style + stop;
        }
    }
    out.push_str(&document[copied..]);
    out
}

/// Every font `data:` URL in `text`, whole, with where it starts, in order.
fn urls(text: &str) -> impl Iterator<Item = (usize, &str)> {
    let base64 = |character: char| character.is_ascii_alphanumeric() || matches!(character, '+' | '/' | '=');
    text.match_indices(FONT_URL).map(move |(start, _)| {
        let rest = &text[start + FONT_URL.len()..];
        let end = rest.find(|character: char| !base64(character)).unwrap_or(rest.len());
        (start, &text[start..start + FONT_URL.len() + end])
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renderer_document_names_the_page_scripts_fonts_and_keeps_its_own() {
        let script = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}BBBBBB==";"#);
        let fonts = of_script(&script);
        assert_eq!(fonts.len(), 2);
        let document =
            format!("@font-face{{src:url({FONT_URL}AAAA)}}@font-face{{src:url({FONT_URL}BBBBBB==)}}@font-face{{src:url({FONT_URL}CC)}}");
        let length = |base64: &str| FONT_URL.len() + base64.len();
        assert_eq!(
            shared(&document, &fonts),
            format!(
                "@font-face{{src:url({PLACEHOLDER}{})}}@font-face{{src:url({PLACEHOLDER}{})}}@font-face{{src:url({FONT_URL}CC)}}",
                length("AAAA"),
                length("BBBBBB==")
            )
        );
    }

    #[test]
    fn a_custom_renderer_document_is_rewritten_only_when_it_holds_a_font_and_no_placeholder_of_its_own() {
        let script = format!(r#"const a="{FONT_URL}AAAA";"#);
        let fonts = of_script(&script);
        let placeholder = format!("{PLACEHOLDER}{}", FONT_URL.len() + 4);
        let document = format!("@font-face{{src:url({FONT_URL}AAAA)}}");
        assert_eq!(
            shared_custom(&document, &fonts),
            Some(format!("@font-face{{src:url({placeholder})}}"))
        );
        // Its own text that reads as a placeholder would be taken for one, so the document keeps its fonts.
        assert_eq!(shared_custom(&format!("{document}<p>{placeholder}</p>"), &fonts), None);
        assert_eq!(shared_custom(&format!("@font-face{{src:url({FONT_URL}CC)}}"), &fonts), None);
        // A font of its own whose URL only starts with the page script's stays whole.
        let own = format!("@font-face{{src:url({FONT_URL}AAAA12BB)}}");
        assert_eq!(shared(&own, &fonts), own);
        assert_eq!(shared_custom(&own, &fonts), None);
    }

    #[test]
    fn a_pull_request_artifacts_documents_hold_none_of_the_page_scripts_fonts_and_keep_their_own() {
        let script = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}BBBBBB==";"#);
        let fonts = of_script(&script);
        assert_eq!(emptied(&script, &fonts), r#"const a="",b="";"#);
        let document = format!(
            "<style>a{{color:red}}@font-face{{font-family:A;src:url({FONT_URL}AAAA) format(\"woff2\")}}b{{}}@font-face{{font-family:B;src:url({FONT_URL}BBBBBB==)}}@font-face{{font-family:C;src:url({FONT_URL}CC)}}</style>"
        );
        assert_eq!(
            dropped(&document, &fonts),
            format!("<style>a{{color:red}}b{{}}@font-face{{font-family:C;src:url({FONT_URL}CC)}}</style>")
        );
        // A font of its own whose URL only starts with the page script's, or one held outside a stylesheet, stays.
        let own = format!("<style>@font-face{{src:url({FONT_URL}AAAA12BB)}}</style><img src=\"{FONT_URL}AAAA\">");
        assert_eq!(dropped(&own, &fonts), own);
    }

    #[test]
    fn a_rule_is_found_past_the_comments_and_strings_in_it() {
        let fonts = of_script(&format!(r#"const a="{FONT_URL}AAAA";"#));
        // A comment naming the at-rule, and braces in a comment and in a string, are the rule's text, not its bounds.
        let document = format!(
            "<STYLE media=\"all\">p{{}}/* @font-face{{ */@font-face{{/* @font-face from the SDK }} */font-family:\"A}}\";src:url({FONT_URL}AAAA)}}q{{}}</STYLE>"
        );
        assert_eq!(dropped(&document, &fonts), "<STYLE media=\"all\">p{}/* @font-face{ */q{}</STYLE>");
        // A `<style>` in a script's string or in a comment is no stylesheet: the one after it still loses its rule.
        let rule = format!("@font-face{{src:url({FONT_URL}AAAA)}}");
        let document = format!("<script>const tag=\"<style>\";</script><!-- <style> --><style>{rule}p{{}}</style>");
        assert_eq!(
            dropped(&document, &fonts),
            "<script>const tag=\"<style>\";</script><!-- <style> --><style>p{}</style>"
        );
        // Nor does a quoted attribute end a tag, or name one: a `>` in a `<style>` tag's media query, a `<script>` in a title.
        let document = format!("<div title=\"<script>\"></div><style media=\"(width > 0px)\">{rule}p{{}}</style>");
        assert_eq!(
            dropped(&document, &fonts),
            "<div title=\"<script>\"></div><style media=\"(width > 0px)\">p{}</style>"
        );
        // A `<style>` in a textarea is its text, and a closing tag is named only when a delimiter ends the name.
        let document = format!("<textarea><style>{rule}</style></textarea><script>\"</script-not-a-tag><style>{rule}</style>\"</script>");
        assert_eq!(dropped(&document, &fonts), document);
    }

    #[test]
    fn a_rule_keeps_its_own_sources_and_loses_only_ours() {
        let fonts = of_script(&format!(r#"const a="{FONT_URL}AAAA";"#));
        // Ours as a fallback after a source of its own: only ours goes.
        let mixed = format!(
            "<style>@font-face{{font-family:X;src:url(custom.woff2) format(\"woff2\"),url(\"{FONT_URL}AAAA\") format(\"woff2\")}}</style>"
        );
        assert_eq!(
            dropped(&mixed, &fonts),
            "<style>@font-face{font-family:X;src:url(custom.woff2) format(\"woff2\")}</style>"
        );
        // Ours only in a comment beside a source of its own is no source: the rule stays as it is.
        let mentioned = format!("<style>@font-face{{font-family:X;src:url(custom.woff2)/* url({FONT_URL}AAAA) */}}</style>");
        assert_eq!(dropped(&mentioned, &fonts), mentioned);
        // A `src` of ours overridden by a later `src` of its own: only ours goes, and the rule stays.
        let overridden = format!("<style>@font-face{{font-family:X;src:url({FONT_URL}AAAA);src:url(custom.woff2)}}</style>");
        assert_eq!(
            dropped(&overridden, &fonts),
            "<style>@font-face{font-family:X;src:url(custom.woff2)}</style>"
        );
        // A descriptor or function named with CSS escapes is the same one.
        let escaped = format!("<style>@font-face{{font-family:X;s\\72 c:u\\rl({FONT_URL}AAAA)}}</style>");
        assert_eq!(dropped(&escaped, &fonts), "<style></style>");
    }

    #[test]
    fn fonts_whose_lengths_dont_tell_them_apart_are_left_in_place() {
        let script = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}BBBB";"#);
        assert!(of_script(&script).is_empty());
        let same = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}AAAA";"#);
        assert_eq!(of_script(&same).len(), 1);
    }
}
