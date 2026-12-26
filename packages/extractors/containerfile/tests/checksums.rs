//! A check marks a download checked only when it names the path the download wrote: compared after the `WORKDIR` and
//! each `cd`, not by file name.

use projections_extractor_containerfile::{Options, defaults, extract, parse};
use serde_json::Value;

const SUM: &str = "1111111111111111111111111111111111111111111111111111111111111111";

/// Whether the download named `name`, of the only stage (on `alpine`), is checked.
fn checked(text: &str, name: &str) -> bool {
    let extraction: Value = extract(vec![parse("Dockerfile", text).unwrap()], defaults(&Options::default())).unwrap();
    let id = format!("download:Dockerfile#alpine/{name}");
    let entity = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id.as_str())
        .unwrap_or_else(|| panic!("no {id} in {extraction}"));
    entity["data"]["checked"].as_bool().unwrap()
}

#[test]
fn a_check_of_another_file_with_the_same_name_checks_nothing() {
    let text = format!(
        "FROM alpine:3.20\nCOPY tool.tgz /opt/tool.tgz\n\
         RUN curl -fsSLo /tmp/tool.tgz https://example.test/tool/1.0.0/tool.tgz \\\n \
         && echo '{SUM}  /opt/tool.tgz' | sha256sum -c -\n"
    );
    assert!(!checked(&text, "tool"));
}

#[test]
fn a_check_of_the_same_path_checks_it_written_either_way() {
    let text = format!(
        "FROM alpine:3.20\nWORKDIR /tmp\n\
         RUN curl -fsSLo tool.tgz https://example.test/tool/1.0.0/tool.tgz \\\n \
         && echo '{SUM}  /tmp/tool.tgz' | sha256sum -c -\n"
    );
    assert!(checked(&text, "tool"));
    let text = format!(
        "FROM alpine:3.20\n\
         RUN cd /opt && curl -fsSLO https://example.test/tool/1.0.0/tool.tgz \\\n \
         && cd / && echo '{SUM}  opt/tool.tgz' | sha256sum -c -\n"
    );
    assert!(checked(&text, "tool"));
}

#[test]
fn a_cd_in_between_or_in_a_subshell_isnt_assumed() {
    let moved = format!(
        "FROM alpine:3.20\n\
         RUN curl -fsSLO https://example.test/tool/1.0.0/tool.tgz \\\n \
         && cd /opt && echo '{SUM}  tool.tgz' | sha256sum -c -\n"
    );
    assert!(!checked(&moved, "tool"));
    let subshell = format!(
        "FROM alpine:3.20\n\
         RUN (cd /opt && curl -fsSLO https://example.test/tool/1.0.0/tool.tgz) \\\n \
         && echo '{SUM}  tool.tgz' | sha256sum -c -\n"
    );
    assert!(!checked(&subshell, "tool"));
    let home = format!(
        "FROM alpine:3.20\nWORKDIR /opt\n\
         RUN curl -fsSLO https://example.test/tool/1.0.0/tool.tgz \\\n \
         && cd && echo '{SUM}  /opt/tool.tgz' | sha256sum -c -\n"
    );
    assert!(checked(&home, "tool"), "an absolute path needs no directory");
}

#[test]
fn a_download_to_standard_output_writes_no_file_a_check_can_name() {
    let text = format!(
        "FROM alpine:3.20\n\
         RUN curl -fsSL https://example.test/tool/1.0.0/tool.tgz | tar -xz \\\n \
         && echo '{SUM}  tool.tgz' | sha256sum -c -\n"
    );
    assert!(!checked(&text, "tool"));
}
