//! The extension conformance test (docs/design/built-ins-from-public-parts.md): a team's conventions composed on top of
//! the built-in's default composition, through the public library alone, without changing the built-in. Its stages are
//! the example the README's "Extending" section shows.

use projections_extractor_containerfile::{
    At, Download, Fact, Options, Pipeline, STAGE_CURL_DOWNLOADS, STAGE_REGISTRIES, Stage, defaults, extract, parse, recognizer, recognizers,
};
use serde_json::{Map, Value, json};

/// A stage that installs its tools with the team's own script, from a base image on the team's mirror and one not.
const CONTAINERFILE: &str = "\
FROM mirror.example.com/library/debian:12 AS tools
RUN ./tools/install.sh terraform 1.9.0 4444444444444444444444444444444444444444444444444444444444444444 \\
    && ./tools/install.sh kubectl 1.31.2 5555555555555555555555555555555555555555555555555555555555555555
FROM debian:12
COPY --from=tools /usr/local/bin /usr/local/bin
";

/// The team's install script: `./tools/install.sh <tool> <version> <sha256>` downloads a tool and checks it.
fn install_script() -> Stage {
    recognizer("install-script", |file| {
        let mut facts = vec![];
        for (stage, instruction) in recognizers::instructions(file) {
            for command in instruction.run.iter().flat_map(|pipeline| &pipeline.commands) {
                if let [script, tool, version, sum] = &command.words[..]
                    && script.ends_with("tools/install.sh")
                {
                    facts.push(Fact::Download(Download {
                        at: At::new(file, stage, instruction.line),
                        name: tool.clone(),
                        version: Some(version.clone()),
                        checked: true,
                        checksum: Some(format!("sha256:{sum}")),
                        via: "tools/install.sh".into(),
                        ..Download::default()
                    }));
                }
            }
        }
        facts
    })
}

/// The team's rule: a base image not on the mirror is flagged, in a field of the team's own.
fn mirror_rule() -> Stage {
    Stage::new("mirror-rule", |image| {
        for entity in image.of_kind("image") {
            let on_mirror = entity["data"]["approvedRegistry"] == true;
            entity["data"]["acme"] = json!({"offMirror": !on_mirror});
        }
        Ok(())
    })
}

/// The extraction `pipeline` makes: its entities by ID.
fn entities(pipeline: Pipeline) -> Map<String, Value> {
    let file = parse("Containerfile", CONTAINERFILE).unwrap();
    let extraction = extract(vec![file], pipeline).unwrap();
    extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect()
}

#[test]
fn a_team_adds_a_recognizer_and_a_rule_without_forking() {
    let options = Options {
        approved_registries: vec!["mirror.example.com".into()],
        ..Options::default()
    };
    let composed = defaults(&options)
        .after(STAGE_CURL_DOWNLOADS, [install_script()])
        .after(STAGE_REGISTRIES, [mirror_rule()]);
    let entities = entities(composed);
    let terraform = &entities["download:Containerfile#tools/terraform"]["data"];
    assert_eq!(terraform["version"], "1.9.0");
    assert_eq!(terraform["checked"], true);
    assert!(entities.contains_key("download:Containerfile#tools/kubectl"));
    assert_eq!(
        entities["image:mirror.example.com/library/debian"]["data"]["acme"]["offMirror"],
        false
    );
    assert_eq!(entities["image:docker.io/library/debian"]["data"]["acme"]["offMirror"], true);
}

#[test]
fn the_defaults_alone_know_nothing_of_the_team_s_script() {
    let entities = entities(defaults(&Options::default()));
    assert!(!entities.keys().any(|id| id.starts_with("download:")), "{:?}", entities.keys());
    assert!(entities["image:docker.io/library/debian"]["data"].get("approvedRegistry").is_none());
}

#[test]
fn a_stage_can_be_removed_or_replaced_by_name() {
    let without = entities(defaults(&Options::default()).without(STAGE_REGISTRIES));
    assert!(without.contains_key("image:docker.io/library/debian"));
    let unknown = extract(vec![], defaults(&Options::default()).without("nope")).unwrap_err();
    assert!(format!("{unknown:#}").contains("nope"), "{unknown:#}");
}
