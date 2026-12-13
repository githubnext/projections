use serde_json::json;

use super::{naming_directory, percent_decoded};

fn names_directory(extraction: &serde_json::Value, root: &str, windows: bool) -> bool {
    naming_directory(extraction, root, windows).is_some()
}

#[test]
fn a_windows_directory_is_found_however_the_extraction_spells_it() {
    let root = r"C:\Users\me\my repo";
    for spelling in [
        r"C:\Users\me\my repo\src\Program.cs",
        r"c:\users\ME\my repo\src\Program.cs",
        "C:/Users/me/my repo/src/index.ts",
        r"C:\Users\me\my repo/src/index.ts",
        "file:///C:/Users/me/my%20repo/lib/common.jar",
        r#"Bundle at "C:\Users\me\my repo\messages.properties""#,
    ] {
        let evidence = json!({"entities":[{"id":"one","evidence":[{"source":spelling}]}]});
        assert!(names_directory(&evidence, root, true), "{spelling}");
        let key = json!({"entities":[{"id":"one","data":{(spelling):true}}]});
        assert!(names_directory(&key, root, true), "key {spelling}");
    }
    let relative = json!({"entities":[{"id":"one","evidence":[{"source":"src/Program.cs"}]}]});
    assert!(!names_directory(&relative, root, true));
    let elsewhere = json!({"entities":[{"id":"one","evidence":[{"source":r"C:\Users\me\other\Program.cs"}]}]});
    assert!(!names_directory(&elsewhere, root, true));
}

#[test]
fn a_unix_directory_is_found_percent_encoded_or_quoted_and_compared_by_case() {
    let root = "/tmp/my \"quoted\" repo";
    for spelling in [
        "/tmp/my \"quoted\" repo/src/main.rs",
        "URL [jar:file:/tmp/my%20%22quoted%22%20repo/build/common.jar!/messages.properties]",
    ] {
        let evidence = json!({"entities":[{"id":"one","evidence":[{"source":spelling}]}]});
        assert!(names_directory(&evidence, root, false), "{spelling}");
    }
    let other_case = json!({"entities":[{"id":"one","evidence":[{"source":"/TMP/my \"quoted\" repo/src/main.rs"}]}]});
    assert!(!names_directory(&other_case, root, false));
}

#[test]
fn a_malformed_percent_escape_is_left_as_written() {
    assert_eq!(percent_decoded("100%zz %+f %41%2"), "100%zz %+f A%2");
}

#[test]
fn a_windows_share_is_found_in_its_verbatim_spelling() {
    let root = r"\\server\share\repo";
    for spelling in [
        r"\\?\UNC\server\share\repo\src\Program.cs",
        r"\\?\unc\SERVER\share\repo",
        r"\\server\share\repo\src\Program.cs",
        "file://server/share/repo/lib/common.jar",
    ] {
        let evidence = json!({"entities":[{"id":"one","evidence":[{"source":spelling}]}]});
        assert!(names_directory(&evidence, root, true), "{spelling}");
    }
    let verbatim_drive = json!({"entities":[{"id":"one","evidence":[{"source":r"C:\repo\src\Program.cs"}]}]});
    assert!(names_directory(&verbatim_drive, r"\\?\C:\repo", true));
    let other_share = json!({"entities":[{"id":"one","evidence":[{"source":r"\\?\UNC\server\other\repo\Program.cs"}]}]});
    assert!(!names_directory(&other_share, root, true));
}

#[test]
fn a_sibling_whose_name_begins_with_the_roots_is_not_the_root() {
    let named = |source: &str, root: &str, windows: bool| {
        names_directory(&json!({"entities":[{"id":"one","evidence":[{"source":source}]}]}), root, windows)
    };
    for sibling in [
        "/tmp/repo2/src/main.rs",
        "/tmp/repository/src/main.rs",
        "/tmp/repo.git/HEAD",
        "/tmp/repo-old",
        "file:///tmp/repo_2/a.jar",
    ] {
        assert!(!named(sibling, "/tmp/repo", false), "{sibling}");
    }
    for spelling in [
        "/tmp/repo",
        "/tmp/repo/src/main.rs",
        r#"cwd "/tmp/repo""#,
        "cd /tmp/repo: exit 1",
        "built in /tmp/repo.",
        "file:///tmp/repo?raw",
        "jar:file:/tmp/repo!/messages.properties",
        "/tmp/repo2/a beside /tmp/repo/b",
    ] {
        assert!(named(spelling, "/tmp/repo", false), "{spelling}");
    }
    assert!(!named(r"C:\Users\me\my repo2\src\Program.cs", r"C:\Users\me\my repo", true));
    assert!(named(r"C:\Users\me\MY REPO", r"C:\Users\me\my repo", true));
}

#[test]
fn the_field_that_names_a_directory_is_reported_without_its_value() {
    let extraction = json!({
        "entities":[{"id":"one","data":{"path":"src/App.csproj"}}],
        "metadata":{"limitations":["Restored each project.", "Skipped src/Lib.csproj: /tmp/repo/shared/Common.props is missing."]}
    });
    assert_eq!(
        naming_directory(&extraction, "/tmp/repo", false).as_deref(),
        Some("metadata.limitations[1]")
    );
    let key = json!({"entities":[{"id":"one","data":{"by file":{"/tmp/repo/src/App.csproj":1}}}]});
    assert_eq!(
        naming_directory(&key, "/tmp/repo", false).as_deref(),
        Some(r#"a key of entities[0].data["by file"]"#)
    );
    assert_eq!(
        naming_directory(&json!("/tmp/repo"), "/tmp/repo", false).as_deref(),
        Some("the extraction")
    );
}
