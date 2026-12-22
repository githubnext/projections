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
