//! The launch page `view show --open` opens instead of the viewer's link, so the link's token is in no process's
//! arguments: owner-only in the per-user cache, it sends the browser on. It holds the token, so it is removed once it
//! has done its job ([`forget`]): when a page first connects to the viewer, when the viewer stops, and when
//! `view stop --rotate` forgets the token.

use std::path::{Path, PathBuf};

use anyhow::Result;

/// The launch pages' file name ending, in the cache's `views` directory.
const SUFFIX: &str = ".open.html";

/// Writes the page that sends a browser to `url`, owner-only in the per-user cache under `base`
/// (`views/<digest of the URL>.open.html`, one per URL, so they don't pile up), and returns its path, which names no
/// token. It sends the browser on at once (`<meta http-equiv="refresh">`), without a referrer, and links to `url` for
/// one that doesn't.
pub fn write(base: &Path, url: &str) -> Result<PathBuf> {
    use sha2::{Digest, Sha256};
    let digest = Sha256::digest(url.as_bytes());
    let name: String = digest[..16].iter().map(|byte| format!("{byte:02x}")).collect();
    let file = base.join("views").join(format!("{name}{SUFFIX}"));
    let href = html_attribute(url);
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
        let html = std::fs::read_to_string(&page).unwrap();
        let href = format!("http://127.0.0.1:4100/{token}/?viewer=side&amp;theme=%7B%22a%22%7D&quot;&gt;&lt;script&gt;");
        assert!(html.contains(&format!("content=\"0; url={href}\"")), "{html}");
        assert!(html.contains(&format!("<a href=\"{href}\">")), "{html}");
        assert!(!html.contains("<script>"), "{html}");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(std::fs::metadata(&page).unwrap().permissions().mode() & 0o777, 0o600);
        }
        // The same URL again replaces its page.
        assert_eq!(write(&base, &url).unwrap(), page);
        // Forgetting the token removes every launch page to it, whatever viewer or query it names, and no other.
        let named = write(&base, &format!("http://127.0.0.1:4100/{token}/?viewer=side")).unwrap();
        let other = write(&base, &format!("http://127.0.0.1:4200/{}/", "b".repeat(64))).unwrap();
        forget(&base, &token);
        assert!(!page.exists() && !named.exists(), "the token's launch pages are gone");
        assert!(other.exists(), "another viewer's stays");
        let _ = std::fs::remove_dir_all(base);
    }
}
