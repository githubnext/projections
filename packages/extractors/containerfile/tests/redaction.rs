//! No credential a Containerfile holds reaches the extraction: not its IDs, labels, data or limitations, whatever path
//! the text takes (a URL's file name, an `-o` file, an `echo` before a check, a package file named by URL).

use projections_extractor_containerfile::{Options, defaults, extract, parse};
use serde_json::Value;

fn extraction(text: &str) -> Value {
    extract(vec![parse("Dockerfile", text).unwrap()], defaults(&Options::default())).unwrap()
}

/// The download entities' IDs and names.
fn downloads(extraction: &Value) -> Vec<(String, String)> {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "download")
        .map(|entity| {
            let name = entity["data"]["name"].as_str().unwrap().to_owned();
            assert_eq!(entity["label"], name.as_str());
            (entity["id"].as_str().unwrap().to_owned(), name)
        })
        .collect()
}

#[test]
fn a_url_without_a_path_is_named_by_its_host_never_its_credentials() {
    let extraction = extraction(
        "FROM alpine:3.20\nRUN curl -fsSL 'https://reader:fixture-password@example.test'\n\
         RUN curl -fsSL https://reader:fixture-password@example.test/\n",
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture-password"), "{text}");
    assert!(!text.contains("reader:"), "{text}");
    assert_eq!(
        downloads(&extraction),
        [("download:Dockerfile#alpine/example-test".to_owned(), "example-test".to_owned())]
    );
}

#[test]
fn a_password_holding_a_query_or_fragment_mark_never_reaches_the_extraction() {
    let extraction = extraction(
        "FROM alpine:3.20\nRUN curl -fsSLO 'https://reader:fixture#password@example.test/tool/1.0.0/tool.tgz'\n\
         ADD https://reader:fixture?password@example.test/helper/2.0.0/helper.sh /opt/helper.sh\n\
         RUN curl -fsSLO 'https://${X:+reader:fixture-password@}example.test/cli/3.0.0/cli.tgz'\n",
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture"), "{text}");
    assert!(!text.contains("reader"), "{text}");
    let mut names: Vec<String> = downloads(&extraction).into_iter().map(|(_, name)| name).collect();
    names.sort();
    assert_eq!(names, ["cli", "helper", "tool"]);
}

#[test]
fn a_url_without_a_file_is_named_by_the_file_it_writes() {
    let extraction = extraction(
        "FROM alpine:3.20\nRUN curl -fsSL 'https://reader:fixture-password@example.test/' -o /tmp/tool-1.2.3.tgz\n\
         ADD https://reader:fixture-password@example.test/latest/ /opt/helper.sh\n",
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture-password"), "{text}");
    let mut names: Vec<String> = downloads(&extraction).into_iter().map(|(_, name)| name).collect();
    names.sort();
    assert_eq!(names, ["helper", "tool"]);
}

#[test]
fn what_an_echo_states_is_kept_only_when_it_is_a_checksum() {
    let extraction = extraction(
        "FROM alpine:3.20\nRUN curl -fsSLo tool.tgz https://example.test/tool/1.0.0/tool.tgz \\\n \
         && echo 'reader:fixture-password  tool.tgz' | sha256sum -c -\n\
         ADD --checksum=fixture-password https://example.test/add/1.0.0/add.tgz /tmp/add.tgz\n",
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture-password"), "{text}");
    let entities = extraction["entities"].as_array().unwrap();
    for download in entities.iter().filter(|entity| entity["kind"] == "download") {
        assert_eq!(download["data"]["checked"], true, "{download}");
        assert!(download["data"].get("checksum").is_none(), "{download}");
    }
}

#[test]
fn a_package_file_named_by_url_keeps_no_credentials() {
    let extraction = extraction(
        "FROM alpine:3.20\nRUN apk add --allow-untrusted 'https://reader:fixture-password@example.test/pkg/tool-1.0.apk?token=fixture-password'\n",
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture-password"), "{text}");
    assert!(text.contains("https://example.test/pkg/tool-1.0.apk"), "{text}");
}

#[test]
fn a_noted_collision_names_no_credentials() {
    let extraction = extraction(
        "FROM alpine:3.20\nRUN curl -fsSL https://reader:fixture-password@a.example.test/ -o /tmp/tool\n\
         RUN curl -fsSL https://reader:fixture-password@b.example.test/ -o /tmp/tool\n",
    );
    let text = extraction.to_string();
    assert!(!text.contains("fixture-password"), "{text}");
    let limitations = extraction["metadata"]["limitations"].to_string();
    assert!(limitations.contains("download:Dockerfile#alpine/tool"), "{limitations}");
}
