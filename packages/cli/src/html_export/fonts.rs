//! The bundled fonts an exported page's renderer documents share with its page script.
//!
//! The page script and every built-in renderer document hold the same fonts, as `data:` URLs (about 127 KB each), and
//! so does a custom renderer built with the renderer SDK. The page writes each renderer document, the custom
//! renderer's too, with every font the page script also holds named by a placeholder, `projections-font:<length>`, the
//! `data:` URL's length, and the page puts its own copy back before a frame loads the document (the Inspector's
//! `export/fonts.ts`). Only an exact copy of one of the page script's fonts is named: a font a custom renderer bundles
//! that differs from them stays in its document. Lengths name the fonts only when they tell the page script's apart;
//! when they don't, the documents keep their fonts.

use std::collections::HashMap;

/// What starts a bundled font's `data:` URL.
const FONT_URL: &str = "data:font/woff2;base64,";
/// What names a font in place of its `data:` URL.
const PLACEHOLDER: &str = "projections-font:";

/// The fonts `script` (the page script) holds, by their `data:` URL's length, when the lengths tell them apart.
pub(super) fn of_script(script: &str) -> HashMap<usize, String> {
    let urls: Vec<&str> = urls(script).map(|(_, url)| url).collect();
    let fonts: HashMap<usize, String> = urls.iter().map(|url| (url.len(), (*url).to_owned())).collect();
    let distinct: std::collections::HashSet<&str> = urls.into_iter().collect();
    if fonts.len() == distinct.len() { fonts } else { HashMap::new() }
}

/// `document` with each of `fonts` it holds named by its placeholder: a whole `data:` URL that is one of them, never
/// one that only starts with one (a font of its own, which stays).
pub(super) fn shared(document: &str, fonts: &HashMap<usize, String>) -> String {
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
pub(super) fn shared_custom(document: &str, fonts: &HashMap<usize, String>) -> Option<String> {
    if document.contains(PLACEHOLDER) {
        return None;
    }
    let shared = shared(document, fonts);
    (shared != document).then_some(shared)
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
    fn fonts_whose_lengths_dont_tell_them_apart_are_left_in_place() {
        let script = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}BBBB";"#);
        assert!(of_script(&script).is_empty());
        let same = format!(r#"const a="{FONT_URL}AAAA",b="{FONT_URL}AAAA";"#);
        assert_eq!(of_script(&same).len(), 1);
    }
}
