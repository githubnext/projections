//! The factories make the built-in's stages: a pipeline made by hand from them is the built-in.

use projections_extractor_graphql::{Options, Pipeline, Source, defaults, directives, extract, schema, types};

#[test]
fn the_factories_make_the_built_in() {
    let sources = vec![Source {
        file: "schema.graphql".into(),
        text: "directive @internal on FIELD_DEFINITION\nschema { query: Query }\ntype Query { me: String @internal }\n".into(),
    }];
    let by_hand = Pipeline::from(vec![schema(), types(), directives()]);
    let built_in = extract(&sources, defaults(&Options::default())).unwrap();
    assert_eq!(extract(&sources, by_hand).unwrap(), built_in);
    assert_eq!(built_in.0["entities"].as_array().unwrap().len(), 4, "{}", built_in.0);
}

#[test]
fn a_schema_glob_beside_the_project_reads_what_it_finds() {
    let root = std::env::temp_dir().join(format!("projections-graphql-sibling-{}", std::process::id()));
    for (file, text) in [
        ("packages/app/README.md", "app"),
        (
            "packages/shared/schema.graphql",
            "schema { query: Query }\ntype Query { me: String }\n",
        ),
    ] {
        std::fs::create_dir_all(root.join(file).parent().unwrap()).unwrap();
        std::fs::write(root.join(file), text).unwrap();
    }
    let extract = |inputs: serde_json::Value| {
        let request = serde_json::json!({
            "protocolVersion": 0,
            "projection": {"id": "api", "definition": {"id": "api", "extractor": "graphql-schema", "inputs": inputs}},
            "repository": {"mode": "materialized", "root": &root, "project": "packages/app",
                "revision": {"kind": "commit", "ref": "HEAD", "commit": "c", "dirty": false}},
            "capabilities": {"trusted": false, "network": false},
        });
        let cx = projections_extractor_sdk::Context::new("graphql-schema", request).unwrap();
        projections_extractor_sdk::testing::extract(&cx, |cx| projections_extractor_graphql::collect(cx, defaults))
    };
    let extraction = extract(serde_json::json!({"paths": ["../shared/*.graphql"]}));
    // An exclusion is resolved as the inclusion is: the same glob, however it climbs, leaves out what it selects.
    let glob = "../../packages/shared/*.graphql";
    let excluded = extract(serde_json::json!({"paths": [glob], "exclude": [glob]}));
    std::fs::remove_dir_all(&root).unwrap();
    let extraction = extraction.unwrap();
    // Present, and read: never a schema found but left unread.
    assert_eq!(extraction["presence"], "present", "{extraction}");
    assert_eq!(
        extraction["metadata"]["files"],
        serde_json::json!(["../shared/schema.graphql"]),
        "{extraction}"
    );
    let excluded = excluded.unwrap();
    assert_eq!(excluded["metadata"]["files"], serde_json::json!([]), "{excluded}");
}
