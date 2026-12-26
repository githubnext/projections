//! The URLs of downloads: which word of a `curl` or `wget` command is the URL, not an option's value, and the URL as
//! a download keeps it, without credentials or query.

use projections_extractor_sdk::redaction::template_url_without_credentials;

/// `url` after its scheme, up to its query or fragment.
fn without_scheme(url: &str) -> &str {
    let rest = url.split_once("://").map_or(url, |(_, rest)| rest);
    rest.split(['?', '#']).next().unwrap_or(rest)
}

/// The last part of `url`'s path, without its query: `None` when it has no path or its path ends with `/`, so the
/// authority (`user:password@host`) is never taken for a file name.
pub(super) fn file_name(url: &str) -> Option<&str> {
    let (_, path) = without_scheme(url).split_once('/')?;
    path.rsplit('/').next().filter(|last| !last.is_empty())
}

/// `url`'s host and port, without the credentials before an `@`.
pub(super) fn host(url: &str) -> &str {
    let authority = without_scheme(url).split('/').next().unwrap_or_default();
    authority.rsplit_once('@').map_or(authority, |(_, host)| host)
}

/// `url` as a download keeps it: without credentials (`https://${TOKEN}@host`, `https://user:password@host`), query or
/// fragment, where signed URLs and tokens go (`?token=…`, `?X-Amz-Signature=…`), so the extraction never holds one.
pub(super) fn shown_url(url: &str) -> String {
    let url = template_url_without_credentials(url);
    url.split(['?', '#']).next().unwrap_or(&url).to_owned()
}

pub(super) fn is_url(word: &str) -> bool {
    word.starts_with("https://") || word.starts_with("http://")
}

/// The short options of `curl` and of `wget` whose value is the next word (`-x http://proxy:3128`).
const CURL_SHORT: &str = "AbcCdDeEFHKmoPQrTuUwxXyYzt";
const WGET_SHORT: &str = "aABDeiIloOPQRtTUwX";

/// The long options of `curl` and `wget` whose value, when not after `=`, is the next word and isn't what they download.
const LONG: [&str; 22] = [
    "--proxy",
    "--preproxy",
    "--referer",
    "--header",
    "--proxy-header",
    "--output",
    "--output-document",
    "--user",
    "--proxy-user",
    "--data",
    "--data-raw",
    "--data-binary",
    "--form",
    "--user-agent",
    "--cacert",
    "--cookie",
    "--config",
    "--write-out",
    "--base",
    "--input-file",
    "--execute",
    "--directory-prefix",
];

/// Whether `word`, an argument of `program`, is an option whose value is the next word.
fn takes_value(program: &str, word: &str) -> bool {
    if word.starts_with("--") {
        return LONG.contains(&word);
    }
    let shorts = if program == "curl" { CURL_SHORT } else { WGET_SHORT };
    // In a cluster (`-fsSLx`), only the last option may take a value.
    word.strip_prefix('-')
        .and_then(|cluster| cluster.chars().last())
        .is_some_and(|last| shorts.contains(last))
}

/// The URL `program` downloads from `arguments`: the first that is one and isn't an option's value (a proxy, a
/// referer), or the value of `--url`.
pub(super) fn first_url(program: &str, arguments: &[String]) -> Option<String> {
    let mut words = arguments.iter();
    while let Some(word) = words.next() {
        if word == "--url" {
            return words.next().filter(|value| is_url(value)).cloned();
        }
        if takes_value(program, word) {
            words.next();
        } else if is_url(word) {
            return Some(word.clone());
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shown_urls_keep_no_credentials_query_or_fragment() {
        assert_eq!(
            shown_url("https://${GH_TOKEN}@example.com/v1.2/tool.tgz"),
            "https://example.com/v1.2/tool.tgz"
        );
        assert_eq!(
            shown_url("https://user:secret@example.com/tool.tgz"),
            "https://example.com/tool.tgz"
        );
        assert_eq!(
            shown_url("https://example.com/tool.tgz?token=secret&X-Amz-Signature=abc#part"),
            "https://example.com/tool.tgz"
        );
        assert_eq!(shown_url("https://example.com/tool.tgz"), "https://example.com/tool.tgz");
    }

    #[test]
    fn an_option_value_is_not_the_url() {
        let words = |text: &str| text.split(' ').map(String::from).collect::<Vec<_>>();
        let url = "https://example.com/tool.tgz";
        assert_eq!(
            first_url("curl", &words(&format!("-x http://proxy:3128 -fsSLO {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(
            first_url("curl", &words(&format!("-fsSLx http://proxy:3128 {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(
            first_url("curl", &words(&format!("--proxy http://proxy:3128 --url {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(
            first_url("wget", &words(&format!("--referer https://example.com/ -q {url}"))).as_deref(),
            Some(url)
        );
        assert_eq!(first_url("curl", &words("-x http://proxy:3128")), None);
    }
}
