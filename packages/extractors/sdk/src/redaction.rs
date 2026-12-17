//! Keeping credentials out of what an extractor writes.

use std::borrow::Cow;

/// What ends a URL's authority (`user:password@host:port`) in any URL: the delimiters the WHATWG URL Standard and
/// RFC 3986 end it with. Anything else, a caret, a brace or a quote among them, can be part of a password, so the
/// user information runs to the authority's last `@`, as a URL parser reads it.
const AUTHORITY_ENDS: &[char] = &['/', '?', '#'];

/// The opening of a template interpolation or directive (`${var.user}`, `%{ if … }`), which a Terraform value or a
/// requirements file can write in a URL. It runs to its closing brace, whatever it holds, so it never ends an
/// authority.
const TEMPLATES: [&str; 2] = ["${", "%{"];

/// `text` with the credentials of every URL in it removed: a password (`https://user:password@host`) always, and a
/// user alone over HTTP(S), where a token often stands in for one (`https://ghp_…@github.com`). A user alone over
/// another scheme only names an account (`ssh://git@github.com`) and stays. In running text whitespace ends a URL;
/// for a value that is one URL, such as a lockfile's source, use [`url_without_credentials`]. Text without
/// credentials is borrowed.
pub fn without_credentials(text: &str) -> Cow<'_, str> {
    clean(text, true)
}

/// `url`, a value that is a single URL (a lockfile's source, a manifest's location), with its credentials removed as
/// [`without_credentials`] removes them. Its authority runs to its first `/`, `?` or `#` even across whitespace, as a
/// URL parser reads it, so a password with a space in it is removed whole. A value without credentials is borrowed.
pub fn url_without_credentials(url: &str) -> Cow<'_, str> {
    clean(url, false)
}

fn clean(text: &str, running: bool) -> Cow<'_, str> {
    let mut out = String::new();
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = text[from..].find("://") {
        let separator = from + found;
        let host = separator + "://".len();
        // The search resumes after this `://`, so a URL that follows with nothing between (`…@one.test,https://…`)
        // is cleaned too.
        from = host;
        if host < copied {
            continue;
        }
        let end = authority_end(text, host, running);
        if let Some(at) = text[host..end].rfind('@') {
            let user = &text[host..host + at];
            if user.contains(':') || web_scheme(&text[..separator]) {
                out.push_str(&text[copied..host]);
                copied = host + at + 1;
            }
        }
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// Where the authority that starts at `host` ends: at a `/`, `?` or `#`, at whitespace in running text, or where the
/// scheme of a URL that follows it directly starts. A template interpolation in it is skipped whole.
fn authority_end(text: &str, host: usize, running: bool) -> usize {
    let mut at = host;
    while let Some(c) = text[at..].chars().next() {
        if TEMPLATES.iter().any(|open| text[at..].starts_with(open)) {
            at = template_end(text, at);
            continue;
        }
        if AUTHORITY_ENDS.contains(&c) || (running && c.is_whitespace()) {
            break;
        }
        at += c.len_utf8();
    }
    if text[..at].ends_with(':') && text[at..].starts_with("//") {
        let scheme = scheme_start(&text[..at - 1]);
        if scheme > host && scheme < at - 1 {
            return scheme;
        }
    }
    at
}

/// The end of the template interpolation or directive that opens at `start`: just after its closing brace, or the
/// text's end when it never closes.
fn template_end(text: &str, start: usize) -> usize {
    let mut depth = 0usize;
    for (offset, c) in text[start..].char_indices() {
        match c {
            '{' => depth += 1,
            '}' => {
                depth -= 1;
                if depth == 0 {
                    return start + offset + 1;
                }
            }
            _ => {}
        }
    }
    text.len()
}

/// Where the scheme that `before` ends with starts: the run of letters, digits, `+`, `.` and `-` before its end.
fn scheme_start(before: &str) -> usize {
    before
        .char_indices()
        .rev()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || "+.-".contains(*c)))
        .map_or(0, |(at, c)| at + c.len_utf8())
}

/// Whether the scheme that `before` ends with is HTTP or HTTPS, alone or after a `+` (`git+https`).
fn web_scheme(before: &str) -> bool {
    let scheme = before[scheme_start(before)..]
        .rsplit('+')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    scheme == "http" || scheme == "https"
}

#[cfg(test)]
mod tests {
    use super::{url_without_credentials, without_credentials};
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
            assert_eq!(url_without_credentials(text), expected, "{text}");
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
            assert_eq!(without_credentials(text), expected, "{text}");
        }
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
