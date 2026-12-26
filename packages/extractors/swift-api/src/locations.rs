//! A symbol graph location's `file://` URI as the path it names, written as the package's directory is
//! ([`projections_extractor_sdk::slashed`]), so the two compare on every platform.

/// The path a `file://` URI names, `/`-separated: `/Users/dev/a.swift`, or, on Windows, `C:/dev/a.swift` (Swift writes
/// `file:///C:/dev/a.swift`, the drive's path after the URL's own `/`). `None` for another kind of URI.
pub(crate) fn uri_path(uri: &str) -> Option<&str> {
    let path = uri.strip_prefix("file://")?;
    let drive = path.as_bytes();
    if drive.len() > 2 && drive[0] == b'/' && drive[1].is_ascii_alphabetic() && drive[2] == b':' {
        Some(&path[1..])
    } else {
        Some(path)
    }
}

#[cfg(test)]
mod tests {
    use super::uri_path;

    #[test]
    fn a_file_uri_names_its_path_a_windows_drive_s_without_the_url_s_slash() {
        assert_eq!(uri_path("file:///Users/dev/a.swift"), Some("/Users/dev/a.swift"));
        assert_eq!(uri_path("file:///C:/dev/a.swift"), Some("C:/dev/a.swift"));
        assert_eq!(uri_path("https://example.com/a.swift"), None);
    }
}
