use super::*;

/// Tags a catalog may be named by.
const LOCALES: &[&str] = &[
    "en",
    "pt-BR",
    "zh-Hant-TW",
    "es-419",
    "de-DE-1996",
    "sl-rozaj",
    "sl-rozaj-biske",
    "en-u-nu-latn",
    "en-US-u-ca-gregory-nu-arab",
    "en-u-abc",
    "en-u-nu",
    "en-u-1a-latn",
    "en-a-bcd",
    "de-1996-u-nu-latn",
    "en-x-a",
    "en-u-nu-latn-x-foo-bar",
    "en-x-foo-u-nu-latn",
];

/// Tags a catalog may not be named by, because they aren't locale tags or `Intl.Locale` refuses them.
const NOT_LOCALES: &[&str] = &[
    "",
    "e",
    "english",
    "pt_BR",
    "pt-",
    "pt-B",
    "en-US-x",
    "../fr",
    "fr.json",
    "en-1996-1996",
    "sl-rozaj-ROZAJ",
    "en-u",
    "en-u-n-latn",
    "en-u-a1-latn",
    "en-u-nu-latnlatnlatn",
    "en-u-nu-latn-u-ca-gregory",
    "en-u-nu-latn-U-ca-gregory",
    "en-x-abcdefghi",
];

#[test]
fn locales_are_bcp_47_tags() {
    for tag in LOCALES {
        assert!(is_locale(tag), "{tag}");
    }
    for tag in NOT_LOCALES {
        assert!(!is_locale(tag), "{tag}");
    }
}

#[test]
fn a_deprecated_code_names_the_tag_that_replaces_it() {
    assert_eq!(preferred_locale("iw").as_deref(), Some("he"));
    assert_eq!(preferred_locale("IW-IL").as_deref(), Some("he-IL"));
    assert_eq!(preferred_locale("art-lojban").as_deref(), Some("jbo"));
    for current in ["he", "id", "ind", "zh", "zh-Hant", "art"] {
        assert_eq!(preferred_locale(current), None, "{current}");
    }
}

/// What `Intl.Locale` makes of each of `tags`, in Node: its base name, or `null` where it refuses the tag.
fn intl_base_names(tags: &[&str]) -> Vec<Option<String>> {
    let script = "const tags = JSON.parse(process.argv[1]); console.log(JSON.stringify(tags.map(tag => { try { return new Intl.Locale(tag).baseName } catch { return null } })))";
    let output = std::process::Command::new("node")
        .args(["-e", script, &serde_json::to_string(tags).unwrap()])
        .output()
        .expect("node runs the CLI's tests");
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    serde_json::from_slice(&output.stdout).unwrap()
}

#[test]
fn locales_agree_with_intl() {
    let tags: Vec<&str> = LOCALES.iter().chain(NOT_LOCALES).copied().filter(|tag| !tag.is_empty()).collect();
    for (tag, base) in tags.iter().zip(intl_base_names(&tags)) {
        // A tag this check refuses for its shape alone (`en-US-x`, `fr.json`) may be one Intl repairs or rejects; one it
        // takes, Intl must take too.
        if is_locale(tag) {
            assert!(base.is_some(), "{tag} is taken here but refused by Intl.Locale");
        }
    }
    let deprecated: Vec<&str> = DEPRECATED_LOCALES.iter().map(|(tag, _)| *tag).collect();
    for ((tag, preferred), base) in DEPRECATED_LOCALES.iter().zip(intl_base_names(&deprecated)) {
        assert!(is_locale(tag), "{tag}");
        assert_eq!(base.as_deref(), Some(*preferred), "Intl.Locale({tag:?}).baseName");
    }
}
