//! The launch page `view show --open` opens instead of the viewer's link, so the link's token is in no process's
//! arguments: owner-only in the per-user cache, it sends the browser on. It holds the token, so it is removed once it
//! has done its job: each launch has its own page, named by a random identity the link carries (`launch=ID`), which the
//! viewer removes once a page arrives from it ([`acknowledge`]); and every page for a token goes when the viewer stops
//! or `view stop --rotate` forgets the token ([`forget`]).

use std::path::{Path, PathBuf};

use anyhow::Result;

/// The launch pages' file name ending, in the cache's `views` directory.
const SUFFIX: &str = ".open.html";

/// The query parameter a launch's link carries its identity in, which the page reports when it arrives.
pub const LAUNCH_PARAMETER: &str = "launch";

/// Writes the page that sends a browser to `url`, owner-only in the per-user cache under `base`
/// (`views/<launch>.open.html`, a random identity of its own, so concurrent launches never share one), and returns its
/// path, which names no token. It sends the browser on at once (`<meta http-equiv="refresh">`), without a referrer, to
/// `url` with the launch's identity (`launch=ID`), and links there for a browser that doesn't.
pub fn write(base: &Path, url: &str) -> Result<PathBuf> {
    let launch = super::address::new_challenge();
    let file = page_path(base, &launch);
    let separator = if url.contains('?') { '&' } else { '?' };
    let href = html_attribute(&format!("{url}{separator}{LAUNCH_PARAMETER}={launch}"));
    let page = format!(
        "<!doctype html><html lang=\"en\"><head><meta charset=\"utf-8\"><meta name=\"referrer\" content=\"no-referrer\"><meta http-equiv=\"refresh\" content=\"0; url={href}\"><title>Projections</title></head><body><a href=\"{href}\">Open the Projections viewer</a></body></html>"
    );
    super::registry::write_private_bytes(&file, page.as_bytes())?;
    Ok(file)
}

/// `text` as an HTML attribute value between double quotes.
fn html_attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&#39;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Removes the launch pages under `base` that send a browser to a link with `token`, whichever viewer and query they
/// name; any other launch page (another repository's viewer) stays. A page that can't be read or removed is left.
pub fn forget(base: &Path, token: &str) {
    let Ok(entries) = std::fs::read_dir(base.join("views")) else {
        return;
    };
    let tokened = format!("/{token}/");
    for entry in entries.flatten() {
        let path = entry.path();
        let launch = path
            .file_name()
            .and_then(|name| name.to_str())
            .is_some_and(|name| name.ends_with(SUFFIX));
        if launch && std::fs::read_to_string(&path).is_ok_and(|html| html.contains(&tokened)) {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Where the page of the launch `launch` is.
fn page_path(base: &Path, launch: &str) -> PathBuf {
    base.join("views").join(format!("{launch}{SUFFIX}"))
}

/// Removes the page of the launch a page arrived from (`launch`, its link's `launch=ID`), when it sends a browser to a
/// link with `token`: it has done its job. An identity that isn't one this writes (hex) names no file.
pub fn acknowledge(base: &Path, launch: &str, token: &str) {
    if launch.is_empty() || !launch.bytes().all(|byte| byte.is_ascii_hexdigit()) {
        return;
    }
    let path = page_path(base, launch);
    if std::fs::read_to_string(&path).is_ok_and(|html| html.contains(&format!("/{token}/"))) {
        let _ = std::fs::remove_file(&path);
    }
}

/// [`acknowledge`] in the per-user cache, when there is one.
pub fn acknowledge_cached(launch: &str, token: &str) {
    if let Ok(base) = crate::cache::base() {
        acknowledge(&base, launch, token);
    }
}

/// [`forget`] in the per-user cache, when there is one.
pub fn forget_cached(token: &str) {
    if let Ok(base) = crate::cache::base() {
        forget(&base, token);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_launch_page_sends_the_browser_on_without_its_path_naming_the_token() {
        let base = std::env::temp_dir().join(format!("viewer-launch-{}", crate::view::address::new_token()));
        let token = "a".repeat(64);
        let url = format!("http://127.0.0.1:4100/{token}/?viewer=side&theme=%7B%22a%22%7D\"><script>");
        let page = write(&base, &url).unwrap();
        assert!(!page.to_string_lossy().contains(&token), "the path names no token");
        let launch = page.file_name().unwrap().to_string_lossy().trim_end_matches(SUFFIX).to_owned();
        let html = std::fs::read_to_string(&page).unwrap();
        let href =
            format!("http://127.0.0.1:4100/{token}/?viewer=side&amp;theme=%7B%22a%22%7D&quot;&gt;&lt;script&gt;&amp;launch={launch}");
        assert!(html.contains(&format!("content=\"0; url={href}\"")), "{html}");
        assert!(html.contains(&format!("<a href=\"{href}\">")), "{html}");
        assert!(!html.contains("<script>"), "{html}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&page).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // Each launch has its own page, even of the same link, so one arriving never removes another's.
        let again = write(&base, &url).unwrap();
        assert_ne!(again, page);
        let bare = write(&base, &format!("http://127.0.0.1:4100/{token}/")).unwrap();
        assert!(std::fs::read_to_string(&bare).unwrap().contains(&format!("/{token}/?launch=")));
        acknowledge(&base, &launch, &token);
        assert!(!page.exists() && again.exists(), "only the launch a page arrived from is removed");
        // An identity that isn't one, or a token it doesn't send to, removes nothing.
        acknowledge(&base, "../x", &token);
        acknowledge(
            &base,
            &again.file_name().unwrap().to_string_lossy().trim_end_matches(SUFFIX),
            "other",
        );
        assert!(again.exists());
        // Forgetting the token removes every launch page to it, and no other.
        let other = write(&base, &format!("http://127.0.0.1:4200/{}/", "b".repeat(64))).unwrap();
        forget(&base, &token);
        assert!(!again.exists() && !bare.exists(), "the token's launch pages are gone");
        assert!(other.exists(), "another viewer's stays");
        let _ = std::fs::remove_dir_all(base);
    }
}
