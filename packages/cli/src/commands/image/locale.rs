//! `--locale`: the language images and pages are worded and formatted in.

/// A `--locale` tag: a BCP 47 locale tag, a deprecated language code as the one that replaces it (`iw` is `he`).
pub(super) fn locale_argument(tag: &str) -> Result<String, String> {
    if !crate::artifact::is_locale(tag) {
        return Err(format!("{tag:?} isn't a BCP 47 locale tag, such as de or pt-BR"));
    }
    Ok(crate::artifact::preferred_locale(tag).unwrap_or_else(|| tag.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::locale_argument;

    #[test]
    fn a_locale_is_a_bcp_47_tag_and_a_deprecated_code_is_its_replacement() {
        assert_eq!(locale_argument("pt-BR").unwrap(), "pt-BR");
        assert_eq!(locale_argument("iw-IL").unwrap(), "he-IL");
        for refused in ["", "german", "de_DE", "en-t-de"] {
            assert!(
                locale_argument(refused).unwrap_err().contains("isn't a BCP 47 locale tag"),
                "{refused}"
            );
        }
    }
}
