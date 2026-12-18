//! What [`super`] removes from text, a URL and a template, and what it leaves.

use super::{
    template_url_without_credentials, template_value_without_credentials, template_without_credentials, url_without_credentials,
    without_credentials,
};
use std::borrow::Cow;

#[test]
fn a_password_is_removed_whatever_the_scheme() {
    for (text, expected) in [
        ("https://user:hunter2@example.test/repo.git", "https://example.test/repo.git"),
        ("git+https://x-access-token:abc@example.test/a/b", "git+https://example.test/a/b"),
        (
            "git::https://user:abc@example.test/modules.git?ref=v1",
            "git::https://example.test/modules.git?ref=v1",
        ),
        ("ssh://deploy:abc@example.test:22/repo", "ssh://example.test:22/repo"),
        (
            "postgres://app:p@ss@db.example.test:5432/shop",
            "postgres://db.example.test:5432/shop",
        ),
    ] {
        assert_eq!(without_credentials(text), expected, "{text}");
    }
}

#[test]
fn a_password_may_hold_what_running_text_ends_with() {
    for (case, password) in ["a,b", "it's", "a)b", "a]b", "a;b", "(a)"].into_iter().enumerate() {
        let url = format!("https://user:{password}@example.test/repo.git");
        assert_eq!(without_credentials(&url), "https://example.test/repo.git", "password case {case}");
    }
}

#[test]
fn a_password_may_hold_what_a_url_parser_accepts_in_one() {
    // A URL parser reads user information up to the authority's last `@`, whatever comes before it but `/`, `?`
    // and `#`.
    for (case, password) in ["a^b", "a{b}", "a|b", "a<b>", "a`b", "a\"b", "a\\b", "a[b", "a%40b"]
        .into_iter()
        .enumerate()
    {
        let url = format!("https://user:{password}@example.test/repo.git");
        assert_eq!(without_credentials(&url), "https://example.test/repo.git", "password case {case}");
        assert_eq!(
            url_without_credentials(&url),
            "https://example.test/repo.git",
            "password case {case}"
        );
    }
}

#[test]
fn a_user_alone_is_removed_over_the_web_only() {
    assert_eq!(
        without_credentials("https://ghp_abc@example.test/a.git"),
        "https://example.test/a.git"
    );
    assert_eq!(without_credentials("git+http://abc@example.test/a"), "git+http://example.test/a");
    assert_eq!(without_credentials("ssh://git@example.test/a.git"), "ssh://git@example.test/a.git");
    assert_eq!(without_credentials("git@example.test:a/b.git"), "git@example.test:a/b.git");
}

#[test]
fn a_user_alone_is_removed_from_a_url_that_coloured_output_starts() {
    let sequences = [
        "\x1b[31m",
        "\x1b[1;31m",
        "\x1b[m",
        "\x1b[38;5;196m",
        "\x1b[38:5:196m",
        // Private modes (`?`, `<`, `=`, `>`) and an intermediate byte (a space, `!`).
        "\x1b[?25l",
        "\x1b[?1049h",
        "\x1b[>4;2m",
        "\x1b[<1u",
        "\x1b[=5h",
        "\x1b[2 q",
        "\x1b[!p",
        // A final byte that is a scheme's own first letter still leaves it HTTPS.
        "\x1b[",
    ];
    for colour in sequences {
        let text = format!("{colour}https://ghp_canary@example.test/repo.git\x1b[0m");
        let expected = format!("{colour}https://example.test/repo.git\x1b[0m");
        assert_eq!(without_credentials(&text), expected, "{colour:?}");
        assert_eq!(url_without_credentials(&text), expected, "{colour:?}");
    }
    // A scheme that only looks like the end of a sequence is still read whole.
    assert_eq!(
        without_credentials("31mssh://git@example.test/a.git"),
        "31mssh://git@example.test/a.git"
    );
}

#[test]
fn every_url_in_a_text_is_cleaned_and_the_rest_left_alone() {
    assert_eq!(
        without_credentials("pkg @ https://u:p@example.test/pkg.whl ; python_version > '3'"),
        "pkg @ https://example.test/pkg.whl ; python_version > '3'"
    );
    assert_eq!(
        without_credentials("https://a:b@one.test https://c:d@two.test/x?mail=x@y.test"),
        "https://one.test https://two.test/x?mail=x@y.test"
    );
    assert!(matches!(without_credentials("https://example.test/a@b"), Cow::Borrowed(_)));
    assert_eq!(without_credentials("«https://canary@example.test/a»"), "«https://example.test/a»");
    assert!(matches!(without_credentials("^1.2.3"), Cow::Borrowed(_)));
    assert!(matches!(
        without_credentials("[\"https://example.test\", \"team@example.test\"]"),
        Cow::Borrowed(_)
    ));
}

#[test]
fn urls_a_comma_or_a_semicolon_separates_are_each_cleaned() {
    for separator in [",", ";", ", "] {
        for (text, expected) in [
            (
                format!("https://one.test{separator}https://user:secret@two.test/x"),
                format!("https://one.test{separator}https://two.test/x"),
            ),
            (
                format!("https://a:b@one.test{separator}https://c:d@two.test"),
                format!("https://one.test{separator}https://two.test"),
            ),
            (
                format!("https://one.test{separator}https://ghp_abc@two.test"),
                format!("https://one.test{separator}https://two.test"),
            ),
        ] {
            assert_eq!(without_credentials(&text), expected, "{text}");
        }
    }
}

#[test]
fn urls_written_one_after_another_are_each_cleaned() {
    for (text, expected) in [
        ("https://a:b@one.test,https://c:d@two.test/x", "https://one.test,https://two.test/x"),
        ("https://one.test,https://c:d@two.test", "https://one.test,https://two.test"),
        (
            "https://canary@one.test;git+https://canary@two.test",
            "https://one.test;git+https://two.test",
        ),
        ("https://a:b@one.test,ssh://git@two.test", "https://one.test,ssh://git@two.test"),
    ] {
        assert_eq!(without_credentials(text), expected, "{text}");
    }
}

#[test]
fn a_template_in_an_authority_is_read_whole() {
    for (text, expected) in [
        (
            "\"https://${var.service_user}:dummy-password@example.test/path\"",
            "\"https://example.test/path\"",
        ),
        ("\"https://${ var.user }:dummy-password@example.test\"", "\"https://example.test\""),
        ("https://${USER}:${TOKEN}@example.test/simple", "https://example.test/simple"),
        ("\"https://${join(\"/\", [a, b])}@example.test\"", "\"https://example.test\""),
        ("\"https://${var.host}/path\"", "\"https://${var.host}/path\""),
    ] {
        assert_eq!(template_without_credentials(text), expected, "{text}");
    }
}

#[test]
fn a_web_url_is_read_as_web_url_parsers_read_it() {
    for (text, expected) in [
        (r"https:////user:pw@example.test/x", r"https:////example.test/x"),
        (r"https:\\canary@example.test\x", r"https:\\example.test\x"),
        (r"git+https:/\canary@example.test/a", r"git+https:/\example.test/a"),
        ("https:canary@example.test/a", "https:example.test/a"),
    ] {
        assert_eq!(without_credentials(text), expected, "{text}");
        assert_eq!(url_without_credentials(text), expected, "{text}");
    }
    assert_eq!(
        without_credentials(r"https://a:b@one.test,https:\\c:d@two.test"),
        r"https://one.test,https:\\two.test"
    );
    // A backslash after a host starts the path, so what follows it isn't user information.
    assert!(matches!(without_credentials(r"https://example.test\a@b"), Cow::Borrowed(_)));
    assert!(matches!(without_credentials("ssh:canary@example.test"), Cow::Borrowed(_)));
}

#[test]
fn an_at_sign_in_a_template_never_ends_user_information() {
    for text in [
        r#""https://${replace(var.host, "@", "")}/x""#,
        r#""https://${var.host}${local.at == "@" ? "" : ""}""#,
    ] {
        assert!(matches!(template_without_credentials(text), Cow::Borrowed(_)), "{text}");
    }
    assert_eq!(
        template_without_credentials(r#""https://${replace(var.username, "} ", "")}:dummy-password@example.test/path""#),
        r#""https://example.test/path""#
    );
}

#[test]
fn an_unclosed_template_opening_is_plain_text() {
    for (case, password) in ["a${b", "a%{b", "a${b}c"].into_iter().enumerate() {
        let url = format!("https://user:{password}@example.test/x");
        assert_eq!(url_without_credentials(&url), "https://example.test/x", "password case {case}");
        assert_eq!(without_credentials(&url), "https://example.test/x", "password case {case}");
        assert_eq!(
            template_url_without_credentials(&url),
            "https://example.test/x",
            "password case {case}"
        );
        assert_eq!(template_without_credentials(&url), "https://example.test/x", "password case {case}");
    }
    // Outside a template language, `${` is no template, so an `@` after it still ends user information.
    assert_eq!(
        url_without_credentials("https://user:a${@example.test/x}"),
        "https://example.test/x}"
    );
}

#[test]
fn a_single_url_ignores_tabs_and_line_breaks_before_its_authority() {
    assert_eq!(
        url_without_credentials("https:\t//user:pw@example.test/x"),
        "https:\t//example.test/x"
    );
    assert_eq!(
        url_without_credentials("git+https:\n//canary@example.test/x"),
        "git+https:\n//example.test/x"
    );
    assert_eq!(url_without_credentials("ssh:\r//user:pw@example.test"), "ssh:\r//example.test");
}

#[test]
fn a_value_that_is_one_url_loses_a_password_with_a_space_in_it() {
    for (text, expected) in [
        ("https://user:dummy pass@example.test/repo", "https://example.test/repo"),
        ("git::https://user:dummy pass@example.test/m.git", "git::https://example.test/m.git"),
        ("https:user:dummy pass@example.test/x", "https:example.test/x"),
        (
            r#"https://${replace(var.u, "} ", "")}:dummy pass@example.test/x"#,
            "https://example.test/x",
        ),
        ("https://${ var.user }:dummy pass@example.test/x", "https://example.test/x"),
        ("https://user:dummy pass@example.test/a b", "https://example.test/a b"),
        ("https://user:123 canary@example.test/repo", "https://example.test/repo"),
    ] {
        assert_eq!(template_value_without_credentials(text), expected, "{text}");
    }
    for text in [
        "https://docs.example.test contact ops@example.test",
        "see https://user:dummy pass@example.test/x",
        "https://example.test/a b@c",
    ] {
        assert!(template_value_without_credentials(text).contains(' '), "{text}");
    }
}

#[test]
fn a_single_url_ignores_tabs_and_line_breaks_in_its_scheme() {
    assert_eq!(
        url_without_credentials("ht\ttps://fixture@registry.example.test/pkg"),
        "ht\ttps://registry.example.test/pkg"
    );
    assert_eq!(
        url_without_credentials("git+ht\ntp://fixture@registry.example.test/pkg"),
        "git+ht\ntp://registry.example.test/pkg"
    );
}

#[test]
fn what_a_template_element_holds_never_passes_for_a_url_s_own() {
    // A `/` in the user's interpolation doesn't end the authority before its password.
    assert_eq!(
        template_value_without_credentials(r#"https://${split("/", var.u)[0]}:dummy pass@example.test/x"#),
        "https://example.test/x"
    );
    // A `:` in it is no password, so a user alone over SSH stays.
    let ssh = r#"ssh://${lookup(var.users, "a:b")}@example.test/repo"#;
    assert!(matches!(template_without_credentials(ssh), Cow::Borrowed(_)));
    assert!(matches!(template_url_without_credentials(ssh), Cow::Borrowed(_)));
}

#[test]
fn a_password_that_reads_like_a_next_url_goes_whole() {
    // `,https:` could start a URL written right after this one or be part of its password: read as the password,
    // so none of it is left.
    assert_eq!(
        without_credentials("https://user:a,https:b@example.test/x"),
        "https://example.test/x"
    );
}

#[test]
fn a_single_url_s_query_is_data() {
    let url = "https://files.example.test/a.tgz?mirror=https://mirror.example.test&contact=ops@example.test";
    assert!(matches!(url_without_credentials(url), Cow::Borrowed(_)));
    assert_eq!(
        url_without_credentials("https://u:p@files.example.test/a.tgz?mirror=https://m.example.test"),
        "https://files.example.test/a.tgz?mirror=https://m.example.test"
    );
}

#[test]
fn a_password_s_colon_never_passes_for_a_port_before_a_backslash_path() {
    assert_eq!(
        url_without_credentials(r"https://user:pw@example.test\repo\a@b"),
        r"https://example.test\repo\a@b"
    );
}

#[test]
fn a_value_padded_with_whitespace_is_still_one_url() {
    assert_eq!(
        template_value_without_credentials("  https://user:dummy pass@example.test/x "),
        "  https://example.test/x "
    );
}

#[test]
fn tabs_and_line_breaks_never_make_a_url_prose() {
    assert_eq!(
        template_value_without_credentials("ht\ttps://user:dummy pass@example.test/x"),
        "ht\ttps://example.test/x"
    );
    assert_eq!(
        template_value_without_credentials("https://user:dummy\tpass x@example.test/x"),
        "https://example.test/x"
    );
}

#[test]
fn an_escaped_template_opener_in_user_information_is_literal() {
    assert_eq!(
        template_without_credentials("https://user:a$${b@example.test/x"),
        "https://example.test/x"
    );
    assert_eq!(
        template_url_without_credentials("https://user:a%%{b@example.test/x"),
        "https://example.test/x"
    );
}

#[test]
fn a_nested_element_s_string_never_ends_the_outer_one() {
    assert_eq!(
        template_value_without_credentials(r#"https://${f("${g("}")}/x")}:dummy pass@example.test/y"#),
        "https://example.test/y"
    );
}

#[test]
fn a_url_value_keeps_its_authority_across_whitespace() {
    assert_eq!(
        url_without_credentials("https://user:a b@example.test/x.tgz"),
        "https://example.test/x.tgz"
    );
    assert!(matches!(url_without_credentials("^1.0 || ^2.0"), Cow::Borrowed(_)));
}
