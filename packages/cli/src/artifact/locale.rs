//! The BCP 47 locale tags a definition's catalogs may be named by ([`is_locale`]), as `Intl.Locale` takes them, and the
//! deprecated language codes they may not be ([`preferred_locale`]).

/// Whether `tag` is a BCP 47 locale tag a catalog may be named by, one `Intl.Locale` takes: a language of two or three
/// letters, then optionally a four-letter script, a region (two letters or three digits), variants (`en`, `pt-BR`,
/// `zh-Hant-TW`, `de-DE-1996`), extensions other than `-t-` (`en-u-nu-latn`) and a private use (`-x-`), as the
/// definition catalog schema's `$defs/locale` says.
pub fn is_locale(tag: &str) -> bool {
    let mut parts = tag.split('-').peekable();
    if !parts
        .next()
        .is_some_and(|language| (2..=3).contains(&language.len()) && letters(language))
    {
        return false;
    }
    parts.next_if(|script| script.len() == 4 && letters(script));
    parts.next_if(|region| (region.len() == 2 && letters(region)) || (region.len() == 3 && digits(region)));
    // A variant said twice (`en-1996-1996`), in any case, isn't a tag `Intl.Locale` takes.
    let mut variants = std::collections::HashSet::new();
    while let Some(variant) = parts.next_if(|part| part.len() > 1) {
        let first_digit = variant.bytes().next().is_some_and(|byte| byte.is_ascii_digit());
        let shaped = alphanumeric(variant) && ((5..=8).contains(&variant.len()) || (variant.len() == 4 && first_digit));
        if !shaped || !variants.insert(variant.to_ascii_lowercase()) {
            return false;
        }
    }
    extensions_well_formed(parts)
}

/// Whether the rest of a tag, from its first singleton, is extensions (each singleton once) then a private use: a
/// `-u-` extension's two-character subtags are keys (a letter or digit, then a letter) and its others three to eight
/// characters; another's subtags two to eight; a private use's one to eight. A `-t-` extension, whose grammar names a
/// language of its own, isn't taken.
fn extensions_well_formed<'a>(mut parts: std::iter::Peekable<impl Iterator<Item = &'a str>>) -> bool {
    let mut singletons = std::collections::HashSet::new();
    while let Some(singleton) = parts.next() {
        let singleton = singleton.to_ascii_lowercase();
        if singleton.len() != 1 || !alphanumeric(&singleton) || singleton == "t" || !singletons.insert(singleton.clone()) {
            return false;
        }
        let private = singleton == "x";
        let mut subtags = 0;
        while let Some(subtag) = parts.next_if(|part| private || part.len() > 1) {
            if !extension_subtag(&singleton, subtag) {
                return false;
            }
            subtags += 1;
        }
        if subtags == 0 {
            return false;
        } else if private {
            return parts.next().is_none();
        }
    }
    true
}

/// Whether `subtag` is well formed in the extension `singleton` begins (`extensions_well_formed`).
fn extension_subtag(singleton: &str, subtag: &str) -> bool {
    let bytes = subtag.as_bytes();
    if !alphanumeric(subtag) {
        false
    } else if singleton == "x" {
        (1..=8).contains(&subtag.len())
    } else if singleton == "u" && subtag.len() == 2 {
        bytes[1].is_ascii_alphabetic()
    } else if singleton == "u" {
        (3..=8).contains(&subtag.len())
    } else {
        (2..=8).contains(&subtag.len())
    }
}

/// Whether `part` is ASCII letters only.
fn letters(part: &str) -> bool {
    part.bytes().all(|byte| byte.is_ascii_alphabetic())
}

/// Whether `part` is ASCII digits only.
fn digits(part: &str) -> bool {
    part.bytes().all(|byte| byte.is_ascii_digit())
}

/// Whether `part` is ASCII letters and digits only.
fn alphanumeric(part: &str) -> bool {
    part.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Deprecated language codes a catalog may not be named by, each with the tag that replaces it. This mirrors the
/// aliases `Intl.Locale` (and so the renderer SDK, which keys catalogs by `Intl.Locale(tag).baseName`) canonicalizes
/// these to: the withdrawn two-letter codes, and the grandfathered tags a locale tag's shape lets through. A test checks
/// each against `Intl`.
pub const DEPRECATED_LOCALES: &[(&str, &str)] = &[
    ("in", "id"),
    ("iw", "he"),
    ("ji", "yi"),
    ("jw", "jv"),
    ("mo", "ro"),
    ("art-lojban", "jbo"),
    ("cel-gaulish", "xtg"),
    ("zh-guoyu", "zh"),
    ("zh-hakka", "hak"),
    ("zh-xiang", "hsn"),
];

/// The tag to name a catalog by in place of `tag`, when `tag` is a deprecated code ([`DEPRECATED_LOCALES`]): its
/// replacement, with the rest of `tag` (`iw-IL` is `he-IL`); `None` when `tag` is current.
pub fn preferred_locale(tag: &str) -> Option<String> {
    let lower = tag.to_ascii_lowercase();
    DEPRECATED_LOCALES.iter().find_map(|(deprecated, preferred)| {
        let rest = lower.strip_prefix(deprecated)?;
        (rest.is_empty() || rest.starts_with('-')).then(|| format!("{preferred}{}", &tag[deprecated.len()..]))
    })
}

#[cfg(test)]
mod tests;
