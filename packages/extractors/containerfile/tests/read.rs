//! The reader and the default composition over synthetic Containerfiles: what each recognizer finds, and what the
//! reader expands, joins and skips.

use projections_extractor_containerfile::{Options, defaults, extract, parse};
use serde_json::Value;

/// A two-stage build: a pinned base, a tool downloaded and checked, packages pinned and not, and a copy between stages.
const BUILD: &str = r#"# syntax=docker/dockerfile:1
ARG BASE_TAG=22-bookworm
FROM registry.example.com/library/node:${BASE_TAG}@sha256:1111111111111111111111111111111111111111111111111111111111111111 AS build
ARG TOOL_VERSION=1.4.2
ARG TOOL_SHA256=2222222222222222222222222222222222222222222222222222222222222222
ENV PATH=/opt/tool/bin:$PATH
RUN set -eux; \
    # the tool, checked
    curl -fsSLo tool.tar.gz "https://downloads.example.com/tool/v${TOOL_VERSION}/tool-${TOOL_VERSION}-linux-amd64.tar.gz" \
    && echo "${TOOL_SHA256}  tool.tar.gz" | sha256sum -c - \
    && tar -xzf tool.tar.gz -C /opt
RUN apt-get update && DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
      ca-certificates=20240203 git \
    && rm -rf /var/lib/apt/lists/*
ADD --checksum=sha256:3333333333333333333333333333333333333333333333333333333333333333 https://downloads.example.com/cli/cli-2.0.1.tar.gz /tmp/
ADD https://downloads.example.com/script/install.sh /tmp/install.sh

FROM alpine:3.20
RUN apk add --no-cache --virtual .deps curl=8.9.1-r0 jq
COPY --from=build /opt/tool /opt/tool
RUN <<EOF
wget -qO /usr/local/bin/helper https://downloads.example.com/helper/2.1.0/helper
EOF
"#;

fn extraction(text: &str) -> Value {
    let file = parse("Dockerfile", text).unwrap();
    extract(vec![file], defaults(&Options::default())).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> &'a Value {
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entity| entity["id"] == id)
        .unwrap_or_else(|| panic!("no {id} in {:#}", extraction["entities"]))
}

#[test]
fn the_model_has_stages_flags_and_commands() {
    let file = parse("Dockerfile", BUILD).unwrap();
    assert_eq!(file.global_args[0].name, "BASE_TAG");
    assert_eq!(file.stages.len(), 2);
    let build = &file.stages[0];
    assert_eq!(build.name.as_deref(), Some("build"));
    assert_eq!(build.from.image.tag.as_deref(), Some("22-bookworm"));
    assert_eq!(build.from.line, 3);
    let add = build.instructions.iter().find(|instruction| instruction.keyword == "ADD").unwrap();
    assert!(add.flag("checksum").unwrap().starts_with("sha256:3333"));
    let run = build.instructions.iter().find(|instruction| instruction.keyword == "RUN").unwrap();
    assert_eq!(run.line, 7);
    let programs: Vec<&str> = run
        .run
        .iter()
        .flat_map(|pipeline| &pipeline.commands)
        .filter_map(|command| command.program())
        .collect();
    assert_eq!(programs, ["set", "curl", "echo", "sha256sum", "tar"]);
    assert!(file.skipped.is_empty(), "{:?}", file.skipped);
}

#[test]
fn base_images_say_how_each_stage_pins_them() {
    let extraction = extraction(BUILD);
    let node = &entity(&extraction, "image:registry.example.com/library/node")["data"];
    assert_eq!(
        (node["registry"].clone(), node["repository"].clone()),
        ("registry.example.com".into(), "library/node".into())
    );
    let build = builds_on(&extraction, "stage:Dockerfile#build");
    assert_eq!(build["to"], "image:registry.example.com/library/node");
    assert_eq!(build["data"]["pin"], "digest");
    assert_eq!(build["data"]["tag"], "22-bookworm");
    let alpine = builds_on(&extraction, "stage:Dockerfile#final");
    assert_eq!(alpine["to"], "image:docker.io/library/alpine");
    assert_eq!(alpine["data"]["pin"], "tag");
}

#[test]
fn stages_on_one_image_share_its_entity() {
    let extraction = extraction("FROM node:22 AS a\nFROM docker.io/library/node:20@sha256:abc AS b\n");
    let images: Vec<&Value> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "image")
        .collect();
    assert_eq!(images.len(), 1, "{images:#?}");
    assert_eq!(builds_on(&extraction, "stage:Dockerfile#a")["data"]["tag"], "22");
    assert_eq!(builds_on(&extraction, "stage:Dockerfile#b")["data"]["pin"], "digest");
}

#[test]
fn every_way_of_writing_a_docker_hub_image_names_one_entity() {
    let text = "FROM alpine:3.20 AS a\nFROM docker.io/alpine:3.20 AS b\nFROM index.docker.io/alpine:3.20 AS c\n\
                FROM docker.io/library/alpine:3.20 AS d\nFROM docker.io/bitnami/redis:7 AS e\n\
                FROM registry.example.test/alpine:3.20 AS f\nFROM registry.example.test/team/alpine:3.20 AS g\n";
    let extraction = extraction(text);
    for stage in ["a", "b", "c", "d"] {
        assert_eq!(
            builds_on(&extraction, &format!("stage:Dockerfile#{stage}"))["to"],
            "image:docker.io/library/alpine",
            "stage {stage}"
        );
    }
    let hub = entity(&extraction, "image:docker.io/library/alpine");
    assert_eq!(hub["data"]["registry"], "docker.io");
    assert_eq!(hub["data"]["repository"], "library/alpine");
    assert_eq!(builds_on(&extraction, "stage:Dockerfile#e")["to"], "image:docker.io/bitnami/redis");
    // Another registry's repository of one part is its own: no `library/` is assumed.
    assert_eq!(
        builds_on(&extraction, "stage:Dockerfile#f")["to"],
        "image:registry.example.test/alpine"
    );
    assert_eq!(
        builds_on(&extraction, "stage:Dockerfile#g")["to"],
        "image:registry.example.test/team/alpine"
    );
    let images = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "image");
    assert_eq!(images.count(), 4);
}

/// The `builds-on` relationship from `stage`.
fn builds_on<'e>(extraction: &'e Value, stage: &str) -> &'e Value {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|edge| edge["kind"] == "builds-on" && edge["from"] == stage)
        .unwrap_or_else(|| panic!("no builds-on from {stage}"))
}

#[test]
fn downloads_say_whether_a_checksum_is_checked() {
    let extraction = extraction(BUILD);
    let tool = &entity(&extraction, "download:Dockerfile#build/tool-linux-amd64")["data"];
    assert_eq!(tool["version"], "1.4.2");
    assert_eq!(tool["checked"], true);
    assert_eq!(
        tool["checksum"],
        "sha256:2222222222222222222222222222222222222222222222222222222222222222"
    );
    let cli = &entity(&extraction, "download:Dockerfile#build/cli")["data"];
    assert_eq!((cli["checked"].clone(), cli["via"].clone()), (true.into(), "ADD --checksum".into()));
    let script = &entity(&extraction, "download:Dockerfile#build/install")["data"];
    assert_eq!(script["checked"], false);
    let helper = &entity(&extraction, "download:Dockerfile#final/helper")["data"];
    assert_eq!(
        (helper["checked"].clone(), helper["version"].clone()),
        (false.into(), "2.1.0".into())
    );
}

#[test]
fn packages_say_whether_they_are_pinned() {
    let extraction = extraction(BUILD);
    assert_eq!(
        entity(&extraction, "package:Dockerfile#build/apt/ca-certificates")["data"]["version"],
        "20240203"
    );
    assert_eq!(entity(&extraction, "package:Dockerfile#build/apt/git")["data"]["pinned"], false);
    assert_eq!(
        entity(&extraction, "package:Dockerfile#final/apk/curl")["data"]["version"],
        "8.9.1-r0"
    );
    assert_eq!(entity(&extraction, "package:Dockerfile#final/apk/jq")["data"]["pinned"], false);
    let ids: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entity| entity["id"].as_str())
        .collect();
    assert!(!ids.iter().any(|id| id.ends_with("/.deps")), "{ids:?}");
}

#[test]
fn stages_relate_to_what_they_build_on_copy_download_and_install() {
    let extraction = extraction(BUILD);
    let edges: Vec<String> = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            format!(
                "{} {} {}",
                edge["from"].as_str().unwrap(),
                edge["kind"].as_str().unwrap(),
                edge["to"].as_str().unwrap()
            )
        })
        .collect();
    assert!(
        edges.contains(&"stage:Dockerfile#final copies-from stage:Dockerfile#build".to_owned()),
        "{edges:#?}"
    );
    assert!(edges.contains(&"stage:Dockerfile#build builds-on image:registry.example.com/library/node".to_owned()));
    assert!(edges.contains(&"stage:Dockerfile#final installs package:Dockerfile#final/apk/jq".to_owned()));
}

#[test]
fn a_stage_built_on_an_earlier_one_has_no_base_image() {
    let extraction = extraction("FROM golang:1.23 AS build\nRUN go build\nFROM build AS test\nRUN go test\nFROM scratch\n");
    let edges = extraction["relationships"].as_array().unwrap();
    assert!(
        edges
            .iter()
            .any(|edge| edge["from"] == "stage:Dockerfile#test" && edge["to"] == "stage:Dockerfile#build")
    );
    let images = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entity| entity["kind"] == "image")
        .count();
    assert_eq!(images, 1, "scratch and an earlier stage aren't images");
}

#[test]
fn a_variable_without_a_default_stays_as_written() {
    let file = parse("Dockerfile", "ARG BASE\nFROM ${BASE}:latest\n").unwrap();
    assert_eq!(file.stages[0].from.image.name, "${BASE}");
    assert_eq!(file.stages[0].from.image.unresolved, ["${BASE}"]);
}

#[test]
fn invalid_syntax_names_its_line() {
    let error = parse("Dockerfile", "FROM alpine\nRUN echo ok\nFROM\n").unwrap_err();
    assert!(format!("{error:#}").contains("line 3"), "{error:#}");
}

#[test]
fn no_credential_or_signed_query_reaches_the_extraction() {
    let extraction = extraction(
        r#"FROM alpine:3.20
ARG TOKEN=ghp_secret
RUN curl -fsSLO "https://${TOKEN}@downloads.example.com/tool/1.0.0/tool.tgz" \
 && curl -fsSLO "https://user:secret@downloads.example.com/cli/2.0.0/cli.tgz" \
 && wget "https://downloads.example.com/blob/3.0.0/blob.tgz?X-Amz-Signature=secret&token=secret#secret"
ADD https://${UNSET}@downloads.example.com/add/4.0.0/add.tgz?sig=secret /tmp/
"#,
    );
    let text = extraction.to_string();
    assert!(!text.contains("secret"), "{text}");
    assert!(!text.contains("${UNSET}"), "{text}");
    let urls: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entity| entity["data"]["url"].as_str())
        .collect();
    assert_eq!(
        urls,
        [
            "https://downloads.example.com/add/4.0.0/add.tgz",
            "https://downloads.example.com/blob/3.0.0/blob.tgz",
            "https://downloads.example.com/cli/2.0.0/cli.tgz",
            "https://downloads.example.com/tool/1.0.0/tool.tgz",
        ]
    );
}

#[test]
fn a_skipped_run_is_named_by_its_line_never_its_text() {
    let deep = format!("RUN {}echo ghp_secret{}", "(".repeat(5000), ")".repeat(5000));
    let text = format!("FROM alpine:3.20\nRUN echo ghp_secret && && true\n{deep}\n");
    let file = parse("Dockerfile", &text).unwrap();
    assert_eq!(
        file.skipped,
        [
            "the RUN on line 2, which the shell parser can't read",
            "the RUN on line 3, whose brackets nest deeper than the shell parser reads",
        ]
    );
    let extraction = extract(vec![file], defaults(&Options::default())).unwrap();
    assert!(!extraction.to_string().contains("ghp_secret"));
}

#[test]
fn continuations_join_as_the_builder_joins_them() {
    let text = "FROM alpine:3.20\nENV TOOL_URL=https://downloads.example.com/tool/\\\n1.0.0/tool.tgz\nRUN apk add \\\n\n    jq \\\n    # a comment\n    git\nRUN curl -fsSLO ${TOOL_URL}\n";
    let file = parse("Dockerfile", text).unwrap();
    let env = &file.stages[0].instructions[0].variables[0];
    assert_eq!(env.value.as_deref(), Some("https://downloads.example.com/tool/1.0.0/tool.tgz"));
    let extraction = extract(vec![file], defaults(&Options::default())).unwrap();
    let download = entity(&extraction, "download:Dockerfile#final/tool");
    assert_eq!(download["data"]["url"], "https://downloads.example.com/tool/1.0.0/tool.tgz");
    entity(&extraction, "package:Dockerfile#final/apk/jq");
    entity(&extraction, "package:Dockerfile#final/apk/git");
}

#[test]
fn stage_ids_survive_a_stage_added_above_and_names_ignore_case() {
    let before = keys("FROM alpine:3.20\nFROM alpine:3.20\nFROM scratch\n");
    let after = keys("FROM golang:1.23 AS Build\nFROM alpine:3.20\nFROM alpine:3.20\nFROM scratch\n");
    assert_eq!(before, ["alpine", "alpine-2", "final"]);
    assert_eq!(after, ["build", "alpine", "alpine-2", "final"]);
    assert_eq!(keys("FROM node AS node\nFROM node\nFROM ${BASE}\n"), ["node", "node-2", "final"]);

    let extraction = extraction("FROM golang:1.23 AS Build\nFROM BUILD AS test\nFROM alpine:3.20\nCOPY --from=build /out /out\n");
    let edges: Vec<String> = extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .map(|edge| {
            format!(
                "{} {} {}",
                edge["from"].as_str().unwrap(),
                edge["kind"].as_str().unwrap(),
                edge["to"].as_str().unwrap()
            )
        })
        .collect();
    assert!(
        edges.contains(&"stage:Dockerfile#test builds-on stage:Dockerfile#build".to_owned()),
        "{edges:?}"
    );
    assert!(
        edges.contains(&"stage:Dockerfile#final copies-from stage:Dockerfile#build".to_owned()),
        "{edges:?}"
    );
}

#[test]
fn a_variable_of_several_packages_installs_each() {
    let extraction = extraction("FROM alpine:3.20\nARG DEPS=\"curl git\"\nARG LITERAL='$DEPS'\nRUN apk add --no-cache $DEPS\n");
    entity(&extraction, "package:Dockerfile#final/apk/curl");
    entity(&extraction, "package:Dockerfile#final/apk/git");
    let file = parse("Dockerfile", "FROM alpine:3.20\nARG DEPS=x\nARG LITERAL='$DEPS'\n").unwrap();
    assert_eq!(file.stages[0].instructions[1].variables[0].value.as_deref(), Some("$DEPS"));
}

#[test]
fn an_image_whose_registry_a_variable_decides_is_never_approved() {
    let text = "ARG REG\nARG BASE\nFROM ${REG}/team/base:1 AS a\nFROM ${BASE} AS b\nFROM node:22 AS c\n";
    let file = parse("Dockerfile", text).unwrap();
    let options = Options {
        approved_registries: vec!["docker.io".into()],
        ..Options::default()
    };
    let extraction = extract(vec![file], defaults(&options)).unwrap();
    let image = entity(&extraction, "image:${REG}/team/base");
    assert_eq!(image["data"]["approvedRegistry"], false);
    assert_eq!(image["data"]["unresolvedRegistry"], true);
    assert!(image["data"].get("registry").is_none());
    assert_eq!(entity(&extraction, "image:${BASE}")["data"]["approvedRegistry"], false);
    assert_eq!(
        entity(&extraction, "image:docker.io/library/node")["data"]["approvedRegistry"],
        true
    );
}

#[test]
fn a_second_download_with_the_same_id_is_noted_not_dropped_unsaid() {
    let text = "FROM alpine:3.20\nRUN curl -fsSLO https://a.example.com/tool/1.0.0/tool.tgz\nRUN curl -fsSLO https://b.example.com/tool/2.0.0/tool.tgz\nRUN apk add jq\nRUN apk add jq\n";
    let extraction = extraction(text);
    let limitations = extraction["metadata"]["limitations"].as_array().unwrap();
    let notes: Vec<&str> = limitations
        .iter()
        .filter_map(Value::as_str)
        .filter(|note| note.starts_with("Skipped"))
        .collect();
    assert_eq!(
        notes,
        ["Skipped the download on line 3, which another with its ID (download:Dockerfile#final/tool) was found before, in Dockerfile."]
    );
}

#[test]
fn exec_form_and_powershell_runs_are_a_limitation_not_a_download() {
    let text = "FROM mcr.microsoft.com/windows/servercore:ltsc2022\nSHELL [\"powershell\", \"-Command\"]\nRUN Invoke-WebRequest -Uri https://example.com/tool/1.0.0/tool.zip -OutFile tool.zip\nRUN [\"curl\", \"-fsSLO\", \"https://example.com/cli/2.0.0/cli.tgz\"]\n";
    let extraction = extraction(text);
    let kinds: Vec<&str> = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|entity| entity["kind"].as_str())
        .collect();
    assert!(!kinds.contains(&"download"), "{kinds:?}");
    let limitations = extraction["metadata"]["limitations"].to_string();
    assert!(limitations.contains("exec form"), "{limitations}");
}

/// The IDs of the packages in `extraction`.
fn packages(extraction: &Value) -> Vec<String> {
    let entities = extraction["entities"].as_array().unwrap().iter();
    entities
        .filter(|entity| entity["kind"] == "package")
        .map(|entity| entity["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_stage_built_on_an_earlier_one_starts_with_its_env_along_the_chain() {
    let text = "FROM alpine:3.20 AS base\nENV DEPS=\"curl jq\"\nENV TOOL=git\n\
                FROM base AS tools\nRUN apk add $DEPS\n\
                FROM tools AS final\nENV TOOL=make\nRUN apk add $DEPS $TOOL\n";
    let packages = packages(&extraction(text));
    for id in [
        "package:Dockerfile#tools/apk/curl",
        "package:Dockerfile#tools/apk/jq",
        "package:Dockerfile#final/apk/curl",
        "package:Dockerfile#final/apk/jq",
        "package:Dockerfile#final/apk/make",
    ] {
        assert!(packages.contains(&id.to_owned()), "no {id} in {packages:#?}");
    }
    assert!(!packages.iter().any(|id| id.ends_with("/git")), "{packages:#?}");
}

#[test]
fn a_stage_built_on_an_earlier_one_declares_its_own_args() {
    let text = "ARG GLOBAL=make\nFROM alpine:3.20 AS base\nARG TOOL=jq\nARG GLOBAL\n\
                FROM base AS plain\nRUN apk add $TOOL $GLOBAL\n\
                FROM base AS redeclared\nARG TOOL=curl\nARG GLOBAL\nRUN apk add $TOOL $GLOBAL\n";
    let packages = packages(&extraction(text));
    // Unexpanded, they stay as written.
    let plain: Vec<&String> = packages.iter().filter(|id| id.starts_with("package:Dockerfile#plain/")).collect();
    assert_eq!(
        plain,
        ["package:Dockerfile#plain/apk/$GLOBAL", "package:Dockerfile#plain/apk/$TOOL"]
    );
    assert!(
        packages.contains(&"package:Dockerfile#redeclared/apk/curl".to_owned()),
        "{packages:#?}"
    );
    assert!(
        packages.contains(&"package:Dockerfile#redeclared/apk/make".to_owned()),
        "{packages:#?}"
    );
    assert!(!packages.iter().any(|id| id.ends_with("/jq")), "{packages:#?}");
}

#[test]
fn env_wins_over_an_arg_of_its_name_and_only_a_stage_built_on_passes_it() {
    let text = "FROM alpine:3.20 AS base\nENV DEPS=\"curl jq\"\n\
                FROM base AS child\nARG DEPS=git\nRUN apk add $DEPS\n\
                FROM alpine:3.20 AS other\nCOPY --from=base /etc /etc\nRUN apk add $DEPS\n\
                FROM base:1 AS tagged\nRUN apk add $DEPS\n";
    let packages = packages(&extraction(text));
    assert!(packages.contains(&"package:Dockerfile#child/apk/curl".to_owned()), "{packages:#?}");
    assert!(!packages.iter().any(|id| id.ends_with("/git")), "{packages:#?}");
    assert!(
        packages.contains(&"package:Dockerfile#other/apk/$DEPS".to_owned())
            && packages.contains(&"package:Dockerfile#tagged/apk/$DEPS".to_owned()),
        "a copy or an image of the same name inherits nothing: {packages:#?}"
    );
}

/// The key of each stage of `text`, in order.
fn keys(text: &str) -> Vec<String> {
    parse("Dockerfile", text).unwrap().stages.iter().map(|stage| stage.key()).collect()
}

#[test]
fn an_unnamed_stage_keeps_its_id_when_its_base_image_changes() {
    let file = |base: &str| format!("ARG BASE={base}\nFROM ${{BASE}}\nRUN make\nFROM ${{BASE}}\nCOPY --from=0 /out /out\n");
    assert_eq!(keys(&file("alpine:3.20")), ["for-final", "final"]);
    assert_eq!(keys(&file("debian:12")), ["for-final", "final"]);
    let ids = |base: &str| -> Vec<String> {
        let extraction = extraction(&file(base));
        let entities = extraction["entities"].as_array().unwrap().iter();
        entities
            .filter(|entity| entity["kind"] == "stage")
            .map(|entity| entity["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(ids("alpine:3.20"), ids("debian:12"));
    assert_eq!(ids("alpine:3.20"), ["stage:Dockerfile#final", "stage:Dockerfile#for-final"]);
}

#[test]
fn an_unnamed_stage_keeps_its_id_when_a_stage_is_added_above() {
    let before = keys("FROM golang:1.23\nRUN make\nFROM alpine:3.20\nCOPY --from=0 /out /out\n");
    let after = keys("FROM node:22\nFROM golang:1.23\nRUN make\nFROM alpine:3.20\nCOPY --from=1 /out /out\n");
    assert_eq!(before, ["for-final", "final"]);
    assert_eq!(after, ["node", "for-final", "final"]);
}

#[test]
fn unnamed_stages_copied_by_different_stages_are_keyed_by_each() {
    let text = "FROM golang:1.23\nFROM node:22\nFROM alpine:3.20 AS App\nCOPY --from=0 /a /a\n\
                FROM scratch\nCOPY --from=1 /b /b\nCOPY --from=app / /\n";
    assert_eq!(keys(text), ["for-app", "for-final", "app", "final"]);
    // Two copied by the one stage are told apart from the last up; one copied by two stages is ambiguous, keyed by its
    // image; and so is one copied by a stage keyed by its image.
    assert_eq!(
        keys("FROM golang:1.23\nFROM node:22\nFROM scratch\nCOPY --from=0 /a /a\nCOPY --from=1 /b /b\n"),
        ["for-final-2", "for-final", "final"]
    );
    assert_eq!(
        keys("FROM golang:1.23\nFROM alpine:3.20 AS a\nCOPY --from=0 /a /a\nFROM scratch\nCOPY --from=0 /a /a\n"),
        ["golang", "a", "final"]
    );
    assert_eq!(
        keys("FROM golang:1.23\nFROM node:22\nCOPY --from=0 /a /a\nFROM scratch AS out\n"),
        ["golang", "node", "out"]
    );
}

#[test]
fn named_stages_keep_their_names_and_a_role_never_takes_one() {
    assert_eq!(keys("FROM golang:1.23 AS Build\nFROM scratch AS Final\n"), ["build", "final"]);
    assert_eq!(
        keys("FROM golang:1.23\nFROM alpine:3.20 AS final\nCOPY --from=0 /a /a\nFROM scratch\n"),
        ["for-final", "final", "final-2"]
    );
}
