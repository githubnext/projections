//! Keeping credentials out of what an extractor writes.

use std::borrow::Cow;

/// What ends a URL's authority (`user:password@host:port`) in running text: the delimiters that end it in a URL, and
/// characters a URL can't contain. A comma, an apostrophe or a bracket can be part of a password, so they don't end it.
const AUTHORITY_ENDS: &[char] = &['/', '?', '#', '"', '<', '>', '`', '\\', '{', '}', '|', '^'];

/// `text` with the credentials of every URL in it removed: a password (`https://user:password@host`) always, and a
/// user alone over HTTP(S), where a token often stands in for one (`https://ghp_…@github.com`). A user alone over
/// another scheme only names an account (`ssh://git@github.com`) and stays. Text without either is borrowed.
pub fn without_credentials(text: &str) -> Cow<'_, str> {
    let mut out = String::new();
    let mut copied = 0;
    let mut from = 0;
    while let Some(found) = text[from..].find("://") {
        let separator = from + found;
        let host = separator + "://".len();
        let end = text[host..]
            .find(|c: char| c.is_whitespace() || AUTHORITY_ENDS.contains(&c))
            .map_or(text.len(), |end| host + end);
        if let Some(at) = text[host..end].rfind('@') {
            let user = &text[host..host + at];
            let password = user.contains(':');
            if password || web_scheme(&text[..separator]) {
                out.push_str(&text[copied..host]);
                copied = host + at + 1;
            }
        }
        from = end.max(host);
    }
    if copied == 0 {
        return Cow::Borrowed(text);
    }
    out.push_str(&text[copied..]);
    Cow::Owned(out)
}

/// Whether the scheme that `before` ends with is HTTP or HTTPS, alone or after a `+` (`git+https`).
fn web_scheme(before: &str) -> bool {
    let start = before
        .char_indices()
        .rev()
        .find(|(_, c)| !(c.is_ascii_alphanumeric() || "+.-".contains(*c)))
        .map_or(0, |(at, c)| at + c.len_utf8());
    let scheme = before[start..].rsplit('+').next().unwrap_or_default().to_ascii_lowercase();
    scheme == "http" || scheme == "https"
}

#[cfg(test)]
mod tests {
    use super::without_credentials;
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
    }
}
