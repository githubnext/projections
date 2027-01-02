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

/// `document` without the `@font-face` rules of its `<style>` elements that hold one of `fonts`, whole: its text is drawn
/// in the fonts that follow those in its font stacks. A rule of its own, or a font it holds anywhere else (a script's
/// string, say), stays.
fn dropped(document: &str, fonts: &HashMap<usize, String>) -> String {
    let ours = |rule: &str| urls(rule).any(|(_, url)| fonts.get(&url.len()).is_some_and(|font| font == url));
    let mut out = String::with_capacity(document.len());
    let mut copied = 0;
    for (style, end) in style_bodies(document) {
        for (start, stop) in font_face_rules(&document[style..end]) {
            if ours(&document[style + start..style + stop]) {
                out.push_str(&document[copied..style + start]);
                copied = style + stop;
            }
        }
    }
    out.push_str(&document[copied..]);
    out
}

/// The elements whose content HTML reads as text (raw text and escapable raw text), so a `<style>` in them is none.
const TEXT_ELEMENTS: [&str; 8] = ["script", "textarea", "title", "xmp", "iframe", "noembed", "noframes", "noscript"];

/// Where the text of each `<style>` element in `document` starts and ends, reading tags past their quoted attributes
/// and skipping HTML comments and the content of elements HTML reads as text ([`TEXT_ELEMENTS`]), so a `<style>` in a
/// script, a textarea, a comment or an attribute isn't taken for one, nor a `>` in a `<style>` tag's attribute for its
/// end. A tag is named only when a delimiter follows its name: `</script-not-a-tag>` closes nothing.
fn style_bodies(document: &str) -> Vec<(usize, usize)> {
    let lower = document.to_ascii_lowercase();
    let bytes = lower.as_bytes();
    // Where `needle` next occurs from `from`, or the document's end.
    let next = |from: usize, needle: &str| lower[from.min(lower.len())..].find(needle).map_or(lower.len(), |at| from + at);
    // Just past the `>` that ends the tag opening at `open`, read past its quoted attribute values.
    let tag_end = |open: usize| {
        let mut index = open + 1;
        while index < bytes.len() && bytes[index] != b'>' {
            if let quote @ (b'"' | b'\'') = bytes[index] {
                index = bytes[index + 1..]
                    .iter()
                    .position(|&byte| byte == quote)
                    .map_or(bytes.len(), |at| index + 1 + at);
            }
            index += 1;
        }
        (index + 1).min(bytes.len())
    };
    // Whether the name starting at `start` is `name`, a delimiter after it.
    let named = |start: usize, name: &str| {
        lower[start.min(lower.len())..].starts_with(name)
            && bytes
                .get(start + name.len())
                .is_none_or(|byte| byte.is_ascii_whitespace() || matches!(byte, b'>' | b'/'))
    };
    // Where the closing tag of `name` next starts from `from`, or the document's end.
    let closing = |mut from: usize, name: &str| {
        let needle = format!("</{name}");
        loop {
            let at = next(from, &needle);
            if at >= bytes.len() || named(at + 2, name) {
                return at;
            }
            from = at + needle.len();
        }
    };
    let mut bodies = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        let open = next(index, "<");
        if open >= bytes.len() {
            break;
        } else if lower[open..].starts_with("<!--") {
            index = next(open + 4, "-->") + 3;
        } else if let Some(name) = TEXT_ELEMENTS.into_iter().find(|name| named(open + 1, name)) {
            index = tag_end(closing(tag_end(open), name));
        } else if named(open + 1, "style") {
            let body = tag_end(open);
            let close = closing(body, "style");
            if body < close {
                bodies.push((body, close));
            }
            index = tag_end(close);
        } else {
            index = tag_end(open);
        }
    }
    bodies
}

/// Where each `@font-face` rule in the stylesheet `css` starts and ends, its `}` included, reading past comments and
/// strings, so neither a comment that names the at-rule nor a brace inside one is taken for the rule's.
fn font_face_rules(css: &str) -> Vec<(usize, usize)> {
    const RULE: &[u8] = b"@font-face";
    let bytes = css.as_bytes();
    // Where the comment or string starting at `at` ends, if one starts there.
    let skipped = |at: usize| -> Option<usize> {
        match bytes[at] {
            b'/' if bytes.get(at + 1) == Some(&b'*') => Some(css[at + 2..].find("*/").map_or(bytes.len(), |end| at + 2 + end + 2)),
            quote @ (b'"' | b'\'') => {
                let mut index = at + 1;
                while index < bytes.len() && bytes[index] != quote && bytes[index] != b'\n' {
                    index += if bytes[index] == b'\\' { 2 } else { 1 };
                }
                Some((index + 1).min(bytes.len()))
            }
            _ => None,
        }
    };
    let mut rules = Vec::new();
    let mut index = 0;
    while index < bytes.len() {
        if let Some(next) = skipped(index) {
            index = next;
        } else if bytes[index..].len() >= RULE.len() && bytes[index..index + RULE.len()].eq_ignore_ascii_case(RULE) {
            let start = index;
            let mut depth = 0usize;
            index += RULE.len();
            while index < bytes.len() {
                if let Some(next) = skipped(index) {
                    index = next;
                    continue;
                }
                match bytes[index] {
                    b'{' => depth += 1,
                    b'}' if depth <= 1 => {
                        if depth == 1 {
                            rules.push((start, index + 1));
                        }
                        index += 1;
                        break;
                    }
                    b'}' => depth -= 1,
                    b';' if depth == 0 => {
                        index += 1;
                        break;
                    }
                    _ => {}
                }
                index += 1;
            }
        } else {
            index += 1;
        }
    }
    rules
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
    fn fonts_whose_lengths_dont_tell_them_apart_are_left_in_place() {
        let script = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}BBBB";"#);
        assert!(of_script(&script).is_empty());
        let same = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}AAAA";"#);
        assert_eq!(of_script(&same).len(), 1);
    }
}
