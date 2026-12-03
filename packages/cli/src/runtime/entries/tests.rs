use super::{listed_path, safe_path, unsafe_reason, write_entry};
use projections_extractor_sdk::windows_reason;

#[test]
fn unsafe_paths_are_refused_on_every_platform_and_named() {
    for path in [
        "",
        "a\0b",
        "/etc/passwd",
        "a//b",
        "./a",
        "a/./b",
        "..",
        "a/../../b",
        ".git/config",
        "sub/.GIT/hooks/x",
    ] {
        assert!(unsafe_reason(path).is_some(), "{path:?} was accepted");
        let error = listed_path(path).unwrap_err().to_string();
        assert!(error.contains(&format!("{path:?}")), "{error}");
    }
}

#[test]
fn windows_reasons_name_what_windows_cannot_write() {
    for (path, reason) in [
        ("weird:name.txt", "':'"),
        ("back\\slash.txt", "'\\\\'"),
        ("dir/what?.txt", "'?'"),
        ("trailing./file", "trailing dot or space"),
        ("space /file", "trailing dot or space"),
        ("nul.txt", "nul is a reserved device name"),
        ("docs/Com1", "Com1 is a reserved device name"),
        ("lpt²", "lpt² is a reserved device name"),
    ] {
        let found = windows_reason(path).unwrap_or_default();
        assert!(found.contains(reason), "{path:?}: {found}");
    }
    for path in ["file.txt", "console.log", "com10", "nested/aux-notes.md", "a.b/c"] {
        assert_eq!(windows_reason(path), None, "{path:?}");
    }
}

#[cfg(not(windows))]
#[test]
fn colons_and_backslashes_are_written_where_they_are_valid() {
    let root = tempfile::tempdir().unwrap();
    for path in ["weird:name.txt", "back\\slash.txt", "dir:x/inner\\name"] {
        assert_eq!(listed_path(path).unwrap(), None, "{path:?}");
        assert_eq!(write_entry(root.path(), path, b"bytes", "100644").unwrap(), None);
        assert_eq!(std::fs::read(root.path().join(path)).unwrap(), b"bytes");
    }
}

#[cfg(windows)]
#[test]
fn windows_skips_names_it_cannot_write_and_refuses_ones_that_leave_the_directory() {
    for path in ["weird:name.txt", "back\\slash.txt", "nul.txt", "trailing."] {
        assert!(listed_path(path).unwrap().is_some(), "{path:?}");
        assert!(safe_path(path).unwrap_err().to_string().contains(&format!("{path:?}")));
    }
    // A drive, a backslash traversal and NTFS's other names for .git leave the directory or reach Git's own.
    for path in [
        "c:outside.txt",
        "a\\..\\..\\outside.txt",
        ".git./config",
        ".git /config",
        "GIT~1/config",
        "a\\.git\\config",
    ] {
        let error = listed_path(path).unwrap_err().to_string();
        assert!(
            error.contains("Unsafe repository path") && error.contains(&format!("{path:?}")),
            "{error}"
        );
    }
}

#[test]
fn paths_that_collide_on_this_file_system_are_skipped_not_fatal() {
    let root = tempfile::tempdir().unwrap();
    assert_eq!(write_entry(root.path(), "Readme.md", b"one", "100644").unwrap(), None);
    let insensitive = root.path().join("README.md").exists();
    let second = write_entry(root.path(), "README.md", b"two", "100644").unwrap();
    assert_eq!(second.is_some(), insensitive, "{second:?}");
    // The first keeps its bytes either way.
    assert_eq!(std::fs::read(root.path().join("Readme.md")).unwrap(), b"one");
}

#[test]
fn errors_from_path_checks_name_the_path() {
    let root = tempfile::tempdir().unwrap();
    let error = safe_path("a/../b").unwrap_err().to_string();
    assert!(error.contains("\"a/../b\""), "{error}");
    let error = write_entry(root.path(), "link", b"/etc/passwd", "120000").unwrap_err().to_string();
    assert!(error.contains("link"), "{error}");
    let error = write_entry(root.path(), "deep/link", b"../../outside", "120000")
        .unwrap_err()
        .to_string();
    assert!(error.contains("deep/link"), "{error}");
}
