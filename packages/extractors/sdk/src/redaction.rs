//! Keeping credentials out of what an extractor writes.

use std::borrow::Cow;

mod templates;

use templates::{Piece, masked, piece};

/// What ends a URL's authority (`user:password@host:port`) in any URL: the delimiters the WHATWG URL Standard and
/// RFC 3986 end it with. Anything else, a caret, a brace or a quote among them, can be part of a password, so the
/// user information runs to the authority's last `@`, as a URL parser reads it.
const AUTHORITY_ENDS: &[char] = &['/', '?', '#'];

/// What also ends an HTTP(S) URL's authority, and what web URL parsers skip, any number of them, between its scheme and
/// its authority (`https:\\host`).
const WEB_SLASHES: &[char] = &['/', '\\'];

/// What web URL parsers remove from anywhere in a URL: tabs and line breaks.
const LINE_BREAKS: &[char] = &['\t', '\n', '\r'];

/// `text` with the credentials of every URL in it removed: a password (`https://user:password@host`) always, and a
/// user alone over HTTP(S), where a token often stands in for one (`https://ghp_…@github.com`). A user alone over
/// another scheme only names an account (`ssh://git@github.com`) and stays. An HTTP(S) URL, alone or carried by
/// another transport (`git+https:`, `git::https:`), is read as web URL parsers read it, with any slashes or
/// backslashes before its authority. In running text whitespace ends a URL; for a value that is one URL, such as a
/// lockfile's source, use [`url_without_credentials`]. `${` and `%{` are plain text here; for a template language's
/// text, use [`template_without_credentials`]. Text without credentials is borrowed.
pub fn without_credentials(text: &str) -> Cow<'_, str> {
    clean(
        text,
        Reading {
            running: true,
            templates: false,
        },
    )
}

/// `url`, a value that is a single URL (a lockfile's source, a manifest's location), with its credentials removed as
/// [`without_credentials`] removes them. Its authority runs to its first `/`, `?` or `#` (or `\` over HTTP(S)) even
/// across whitespace, as a URL parser reads it, so a password with a space in it is removed whole. A value without
/// credentials is borrowed.
pub fn url_without_credentials(url: &str) -> Cow<'_, str> {
    clean(
        url,
        Reading {
            running: false,
            templates: false,
        },
    )
}

/// [`without_credentials`] for the text of a template language such as HCL, where a URL can hold an interpolation or
/// directive (`https://${var.user}:${var.password}@host`): each is read whole, an `@` in it never ends user information,
/// and a URL's password after one is removed all the same. A `${` that never closes is plain text.
pub fn template_without_credentials(text: &str) -> Cow<'_, str> {
    clean(
        text,
        Reading {
            running: true,
            templates: true,
        },
    )
}

/// [`url_without_credentials`] for a template language's value that is a single URL, reading interpolations as
/// [`template_without_credentials`] does.
pub fn template_url_without_credentials(url: &str) -> Cow<'_, str> {
    clean(
        url,
        Reading {
            running: false,
            templates: true,
        },
    )
}

/// [`template_without_credentials`] for a template language's value that may be one URL, such as an HCL string: when it
/// reads as a single URL whose only whitespace outside template elements is in its password (after the user
/// information's `:`), the one place a URL parser reads past one, it is cleaned as one
/// ([`template_url_without_credentials`]), so the whole password goes. Otherwise it is running text, so text that only
/// starts with a link (`https://docs.example.test contact ops@example.test`) keeps its other words, unless they could
/// be that URL's password (after a `:` in its user information): then they go with it, so none of a password is left.
pub fn template_value_without_credentials(value: &str) -> Cow<'_, str> {
    if !one_url(value) {
        return template_without_credentials(value);
    }
    // Then any URL its query or fragment holds, which the URL's own cleaning leaves as data.
    match template_url_without_credentials(value) {
        Cow::Borrowed(_) => template_without_credentials(value),
        Cow::Owned(url) => Cow::Owned(template_without_credentials(&url).into_owned()),
    }
}

/// Whether `value` is one URL: it starts with a URL (after at most a transport, `git::`), and its first whitespace
/// outside a template element, if any, could be in that URL's password: after a `:` in its user information. Text
/// that could be either (`https://docs.example.test:443 contact ops@example.test`) is read as a URL, so a password
/// that starts with digits never passes for a port.
fn one_url(value: &str) -> bool {
    let value = value.trim();
    let reading = Reading {
        running: false,
        templates: true,
    };
    let first = value
        .char_indices()
        .filter(|(_, c)| *c == ':')
        .find_map(|(colon, _)| authority(value, colon, reading));
    let Some(Authority { scheme, host, .. }) = first else {
        return false;
    };
    let transport = value[..scheme].chars().all(|c| c.is_ascii_alphanumeric() || "+.-:".contains(c));
    let bare = masked(value, true);
    // Tabs and line breaks are no more a separator than they are part of a URL: URL parsers drop them.
    match bare.find(|c: char| c.is_whitespace() && !LINE_BREAKS.contains(&c)) {
        None => transport,
        Some(space) => {
            let user = bare[host..space.max(host)].split(AUTHORITY_ENDS).next().unwrap_or_default();
            transport && space > host && user.contains(':')
        }
    }
}

/// A URL found in a text: where its scheme starts, where its authority starts, and whether it is HTTP(S).
struct Authority {
    scheme: usize,
    host: usize,
    web: bool,
}

/// The URL whose scheme ends at the `:` at `colon`, if one does. Web URL parsers skip any slashes or backslashes before
/// an HTTP(S) authority, and in a value that is one URL they ignore tabs and line breaks, so these do too.
fn authority(text: &str, colon: usize, reading: Reading) -> Option<Authority> {
    let scheme = scheme(&text[..colon], !reading.running)?;
    let web = web_scheme(scheme);
    let ignored = |c: char| !reading.running && LINE_BREAKS.contains(&c);
    let after = &text[colon + 1..];
    let rest = if web {
        after.trim_start_matches(|c: char| WEB_SLASHES.contains(&c) || ignored(c))
    } else {
        after.trim_start_matches(ignored).strip_prefix("//")?
    };
    Some(Authority {
        scheme: colon - scheme.len(),
        host: text.len() - rest.len(),
        web,
    })
}

/// Where the template element (`${…}`, `%{…}`) that opens at `start` in a template language's text ends: just after
/// its closing brace, with any quoted strings, comments and elements it holds read whole. `None` when none opens there
/// (HCL's `$${` and `%%{` are literal text) or it never closes. For a caller that rewrites a template's literal text
/// and must keep its elements as written.
pub fn template_element_end(text: &str, start: usize) -> Option<usize> {
    match piece(text, start)? {
        Piece::Element(end) => Some(end),
        Piece::Literal(_) => None,
    }
}

/// How a text is read: whether whitespace ends a URL in it (running text), and whether `${…}` and `%{…}` in it are
/// template elements.
#[derive(Clone, Copy)]
struct Reading {
    running: bool,
    templates: bool,
}

fn clean(text: &str, reading: Reading) -> Cow<'_, str> {
    let mut out = String::new();
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = text[from..].find(':') {
        let colon = from + found;
        // The search resumes after this colon, so a URL that follows with nothing between (`…@one.test,https://…`)
        // is cleaned too.
        from = colon + 1;
        let Some(Authority { host, web, .. }) = authority(text, colon, reading) else {
            continue;
        };
        if host < copied {
            continue;
        }
        if let Some(at) = user_end(text, host, reading, web)
            && (web || masked(&text[host..at], reading.templates).contains(':'))
        {
            out.push_str(&text[copied..host]);
            copied = at + 1;
        }
        // A value that is one URL has one authority: a URL in its query or fragment (`?mirror=https://…`) is data.
        if !reading.running {
            break;
        }
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// Where the user information of the authority that starts at `host` ends: its last `@` outside a template, if it has
/// one. The authority ends at a `/`, `?` or `#`, at a `\` over HTTP(S) after a well-formed host and port, at
/// whitespace in running text, or where the scheme of a URL that follows it directly starts. A template in it is skipped
/// whole.
fn user_end(text: &str, host: usize, reading: Reading, web: bool) -> Option<usize> {
    let mut at = host;
    let mut user = None;
    while let Some(c) = text[at..].chars().next() {
        if reading.templates
            && let Some(Piece::Element(end) | Piece::Literal(end)) = piece(text, at)
        {
            at = end;
            continue;
        }
        let address = user.map_or(host, |user| user + 1);
        let web_end = web && WEB_SLASHES.contains(&c) && !malformed(&text[address..at]);
        if AUTHORITY_ENDS.contains(&c) || web_end || (reading.running && c.is_whitespace()) {
            // `…@one.test,https://…`: the authority ends before the next URL's scheme.
            if text[..at].ends_with(':')
                && let Some(next) = scheme(&text[..at - 1], !reading.running)
            {
                let next = at - 1 - next.len();
                return user.filter(|user| *user < next);
            }
            break;
        }
        if c == '@' {
            user = Some(at);
        }
        at += c.len_utf8();
    }
    user
}

/// Whether `authority`, read up to a backslash, can't be a host and port: its port isn't a number. Then the backslash
/// is more likely part of a password (`https://user:a\b@host`) than the start of a path, and the user information is
/// read on to the last `@`, which removes more rather than less.
fn malformed(authority: &str) -> bool {
    !authority.ends_with(']')
        && authority
            .rsplit_once(':')
            .is_some_and(|(_, port)| !port.chars().all(|c| c.is_ascii_digit()))
}

/// The scheme that `before` ends with: the run of letters, digits, `+`, `.` and `-` before its end, from its first
/// letter, as a scheme starts with one, and with any tabs and line breaks in it when they are `breaks` URL parsers
/// ignore (in a value that is one URL). `None` when there is none.
fn scheme(before: &str, breaks: bool) -> Option<&str> {
    let part = |c: char| c.is_ascii_alphanumeric() || "+.-".contains(c) || (breaks && LINE_BREAKS.contains(&c));
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| !part(*c))
        .map_or(0, |(at, c)| at + c.len_utf8());
    let run = &before[start..];
    let letter = run.find(|c: char| c.is_ascii_alphabetic())?;
    Some(&run[letter..])
}

/// Whether `scheme` is HTTP or HTTPS, alone or after a `+` (`git+https`), read without tabs and line breaks.
fn web_scheme(scheme: &str) -> bool {
    let scheme: String = scheme.chars().filter(|c| !LINE_BREAKS.contains(c)).collect();
    let scheme = scheme.rsplit('+').next().unwrap_or_default().to_ascii_lowercase();
    scheme == "http" || scheme == "https"
}

#[cfg(test)]
mod tests {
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
}
