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
//! renderer documents drop the element the renderer SDK's build holds the fonts' rules in ([`dropped`]). The CLI reads
//! no CSS: a document built before the SDK set its fonts apart, or one whose author wrote font rules of their own, keeps
//! them.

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

/// The element the renderer SDK's build holds its fonts' `@font-face` rules in, apart from the rest of the stylesheet
/// (`fontsElement` in the SDK's `font-faces.ts`).
const FONTS_ELEMENT: &str = "<style data-projections-fonts>";
const STYLE_END: &str = "</style>";

/// What, before the fonts element, would make its marker text of something else: a comment or a script.
const NOT_MARKUP_BEFORE: [&str; 2] = ["<!--", "<script"];

/// `document` without the SDK's fonts element ([`FONTS_ELEMENT`]), when it has one as the SDK writes it (before any
/// comment or script, holding CSS and no markup) and it holds one of the page script's `fonts`; otherwise `document`
/// exactly as it is.
fn dropped(document: &str, fonts: &HashMap<usize, String>) -> String {
    let element = document.find(FONTS_ELEMENT).and_then(|start| {
        let body = start + FONTS_ELEMENT.len();
        let end = body + document[body..].find(STYLE_END)?;
        let before = document[..start].to_ascii_lowercase();
        let markup_first = NOT_MARKUP_BEFORE.iter().any(|markup| before.contains(markup));
        let css_only = !document[body..end].contains('<');
        let ours = urls(&document[body..end]).any(|(_, url)| fonts.get(&url.len()).is_some_and(|font| font == url));
        (!markup_first && css_only && ours).then_some((start, end + STYLE_END.len()))
    });
    match element {
        Some((start, end)) => {
            let end = if document[end..].starts_with('\n') { end + 1 } else { end };
            format!("{}{}", &document[..start], &document[end..])
        }
        None => document.to_owned(),
    }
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
    fn a_pull_request_artifacts_documents_drop_the_sdks_fonts_element_and_nothing_else() {
        let script = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}BBBBBB==";"#);
        let fonts = of_script(&script);
        assert_eq!(emptied(&script, &fonts), r#"const a="",b="";"#);
        let element = format!("{FONTS_ELEMENT}@font-face{{font-family:A;src:url({FONT_URL}AAAA)}}</style>\n");
        let document = format!("<head><title>T</title>{element}<style>\np{{}}</style>\n</head><body><script>x</script></body>");
        assert_eq!(
            dropped(&document, &fonts),
            "<head><title>T</title><style>\np{}</style>\n</head><body><script>x</script></body>"
        );
        // Rules an author wrote, in an element of their own, stay; so does a marked element after a script, or one that
        // holds none of the page script's fonts.
        let authored = format!("<style>@font-face{{font-family:A;src:url({FONT_URL}AAAA)}}</style>");
        assert_eq!(dropped(&authored, &fonts), authored);
        let late = format!("<script>x</script>{element}");
        assert_eq!(dropped(&late, &fonts), late);
        let foreign = format!("{FONTS_ELEMENT}@font-face{{src:url({FONT_URL}CC)}}</style>");
        assert_eq!(dropped(&foreign, &fonts), foreign);
        // A marker in a comment is text, even where an authored element after it holds one of the fonts.
        let commented = format!("<!-- {FONTS_ELEMENT} -->{authored}<p>x</p>");
        assert_eq!(dropped(&commented, &fonts), commented);
    }

    proptest::proptest! {
        /// Any document, however it mentions the fonts, styles, scripts or the marker, is written exactly as it is, or
        /// with only one whole fonts element taken out: from the marker to the first `</style>` after it.
        #[test]
        fn a_document_is_written_byte_for_byte_but_for_one_whole_fonts_element(
            pieces in proptest::collection::vec(
                proptest::prop_oneof![
                    proptest::strategy::Just(format!("{FONT_URL}AAAA")),
                    proptest::strategy::Just(FONTS_ELEMENT.to_owned()),
                    proptest::strategy::Just("<style>".to_owned()),
                    proptest::strategy::Just("</style>".to_owned()),
                    proptest::strategy::Just("<style data-projections-font>".to_owned()),
                    proptest::strategy::Just("data-projections-fonts".to_owned()),
                    proptest::strategy::Just("@font-face{src:url(".to_owned()),
                    proptest::strategy::Just(")}".to_owned()),
                    proptest::strategy::Just("<script>".to_owned()),
                    proptest::strategy::Just("<!--".to_owned()),
                    proptest::strategy::Just("-->".to_owned()),
                    "[ -~\\n]{0,12}",
                ],
                0..40,
            )
        ) {
            let fonts = of_script(&format!(r#"const a="{FONT_URL}AAAA";"#));
            let document = pieces.concat();
            let out = dropped(&document, &fonts);
            if out != document {
                let start = document.find(FONTS_ELEMENT).expect("only a fonts element is taken out");
                let removed = &document[start..start + document.len() - out.len()];
                proptest::prop_assert_eq!(&out[..start], &document[..start]);
                proptest::prop_assert_eq!(&out[start..], &document[start + removed.len()..]);
                proptest::prop_assert!(!document[..start].contains("<script") && !document[..start].contains("<!--"));
                proptest::prop_assert!(!removed[FONTS_ELEMENT.len()..].trim_end_matches('\n').trim_end_matches(STYLE_END).contains('<'));
                let element = removed.strip_suffix('\n').unwrap_or(removed);
                proptest::prop_assert!(element.ends_with(STYLE_END));
                proptest::prop_assert_eq!(element.matches(STYLE_END).count(), 1);
                let font = format!("{FONT_URL}AAAA");
                proptest::prop_assert!(element.contains(&font));
            }
        }
    }

    #[test]
    fn fonts_whose_lengths_dont_tell_them_apart_are_left_in_place() {
        let script = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}BBBB";"#);
        assert!(of_script(&script).is_empty());
        let same = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}AAAA";"#);
        assert_eq!(of_script(&same).len(), 1);
    }
}
