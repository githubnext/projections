use super::*;
use projections_extractor_sdk::{Diagnostic, Failed, Summaries};
use serde_json::json;

fn source(file: &str, text: &str) -> Source {
    Source {
        file: file.to_owned(),
        text: text.to_owned(),
    }
}

/// The extraction of `sources` by the built-in: its entities by ID, and its notes.
fn entities(sources: &[Source]) -> (Map<String, Value>, Vec<String>) {
    let (extraction, notes) = extract(sources, defaults(&Options::default())).unwrap();
    let entities = extraction["entities"]
        .as_array()
        .unwrap()
        .iter()
        .map(|entity| (entity["id"].as_str().unwrap().to_owned(), entity.clone()))
        .collect();
    (entities, notes)
}

#[test]
fn strings_read_their_escapes_and_block_strings_lose_their_indentation() {
    let tokens = lex("\"a\\\"b\\u00e9\\u{1F600}\\uD83D\\uDE00\" \"\"\"\n    First\n      second \\\"\"\"\n\n  \"\"\"").unwrap();
    assert_eq!(tokens[0].token, Token::String("a\"bé😀😀".into()));
    assert_eq!(tokens[1].token, Token::String("First\n  second \"\"\"".into()));
    assert_eq!(tokens[1].line, 1);
}

#[test]
fn comments_commas_and_line_endings_are_ignored_and_lines_counted() {
    let tokens = lex("# a comment\r\ntype A {\r  b: Int, c: [Float!]! # trailing\n}").unwrap();
    assert_eq!(
        tokens[0],
        Lexed {
            token: Token::Name("type".into()),
            line: 2
        }
    );
    assert_eq!(tokens.last().unwrap().line, 4);
    assert!(
        lex("type A { b: Int } ~")
            .unwrap_err()
            .to_string()
            .contains("line 1: unexpected character '~'")
    );
}

#[test]
fn every_kind_of_definition_reads_as_sdl_writes_it() {
    let sdl = r#"
        "The root."
        schema @link(url: "https://example.com/v1") { query: Root mutation: Changes }
        """
        A user.
        """
        type User implements & Node & Entity @key(fields: "id") {
          id: ID!
          "Their posts."
          posts(first: Int = 10, order: [Order!] = [NEWEST], where: Filter = {draft: false}): [Post!]!
          name: String @deprecated(reason: "Use fullName.")
          email(format: Format @deprecated): String @deprecated
        }
        interface Node { id: ID! }
        interface Entity implements Node { id: ID! }
        union Result = | User | Post
        enum Order { NEWEST OLDEST @deprecated(reason: "Unused.") }
        input Filter { draft: Boolean! = false author: ID! tags: [String] }
        scalar Date @specifiedBy(url: "https://example.com/date")
        directive @auth(requires: Role = ADMIN) repeatable on OBJECT | FIELD_DEFINITION
    "#;
    let (entities, notes) = entities(&[source("schema.graphql", sdl)]);
    assert!(notes.is_empty(), "{notes:?}");
    let signature = |id: &str| entities[id]["data"]["signature"].as_str().unwrap().to_owned();
    assert_eq!(signature("schema"), "schema { query: Root, mutation: Changes }");
    assert_eq!(signature("type:User"), "type User implements Node & Entity");
    assert_eq!(
        signature("type:User.posts"),
        "posts(first: Int = 10, order: [Order!] = [NEWEST], where: Filter = {draft: false}): [Post!]!"
    );
    assert_eq!(signature("type:Entity"), "interface Entity implements Node");
    assert_eq!(signature("type:Result"), "union Result = User | Post");
    assert_eq!(signature("type:Order.OLDEST"), "OLDEST");
    assert_eq!(signature("type:Filter.draft"), "draft: Boolean! = false");
    assert_eq!(signature("type:Date"), "scalar Date");
    assert_eq!(
        signature("directive:auth"),
        "@auth(requires: Role = ADMIN) repeatable on OBJECT | FIELD_DEFINITION"
    );
    assert_eq!(entities["directive:auth"]["label"], "@auth");
    assert_eq!(entities["type:User"]["data"]["description"], "A user.");
    assert_eq!(entities["type:User.posts"]["data"]["description"], "Their posts.");
    assert_eq!(entities["type:User"]["kind"], "object");
    assert_eq!(entities["type:Filter.draft"]["kind"], "field");
    assert_eq!(entities["type:Order.NEWEST"]["kind"], "value");
    assert_eq!(entities["type:User.posts"]["evidence"][0]["location"]["line"], 10);

    // Directives are attributes; `@deprecated` reads as its reason, the specification's when it names none.
    assert_eq!(
        entities["type:User"]["data"]["attributes"],
        json!([{"name": "@key", "value": "fields: \"id\""}])
    );
    assert_eq!(
        entities["type:User.email"]["data"]["attributes"],
        json!([
            {"name": "deprecated", "value": "No longer supported"},
            {"name": "format deprecated", "value": "No longer supported"},
        ])
    );

    // The contract facts the compatibility rules read.
    assert_eq!(
        entities["type:User.posts"]["data"]["contract"],
        json!({
            "declaration": "field", "term": "field", "visibility": "public", "type": {"text": "[Post!]!"},
            "signatures": [{"parameters": [
                {"name": "first", "type": {"text": "Int"}, "optional": true, "variadic": false, "passing": "value", "default": "10"},
                {"name": "order", "type": {"text": "[Order!]"}, "optional": true, "variadic": false, "passing": "value", "default": "[NEWEST]"},
                {"name": "where", "type": {"text": "Filter"}, "optional": true, "variadic": false, "passing": "value", "default": "{draft: false}"},
            ], "returns": {"text": "[Post!]!"}}],
        })
    );
    // Directives are only attributes, which the compatibility rules read there, so a change to one shows once.
    assert_eq!(
        entities["type:User.name"]["data"]["attributes"],
        json!([{"name": "deprecated", "value": "Use fullName."}])
    );
    assert!(entities["type:User.name"]["data"]["contract"].get("native").is_none());
    assert_eq!(
        entities["type:Filter.author"]["data"]["contract"],
        json!({"declaration": "field", "term": "input-field", "visibility": "public", "type": {"text": "ID!"}})
    );
    assert_eq!(
        entities["type:Filter.draft"]["data"]["contract"],
        json!({"declaration": "field", "term": "input-field", "visibility": "public", "type": {"text": "Boolean!"},
            "optional": true, "native": {"default": "false"}})
    );
    assert_eq!(
        entities["type:Result"]["data"]["contract"]["type"],
        json!({"text": "Post | User", "union": [{"text": "Post"}, {"text": "User"}]})
    );
    assert_eq!(
        entities["type:User"]["data"]["contract"]["supertypes"],
        json!([{"relation": "implements", "type": "Entity"}, {"relation": "implements", "type": "Node"}])
    );
    assert_eq!(
        entities["directive:auth"]["data"]["contract"]["native"],
        json!({"repeatable": true, "locations": ["FIELD_DEFINITION", "OBJECT"]})
    );
    assert_eq!(
        entities["schema"]["data"]["contract"]["native"]["roots"],
        json!({"query": "Root", "mutation": "Changes"})
    );
}

#[test]
fn files_make_one_schema_and_extensions_fold_into_what_they_extend() {
    let (entities, notes) = entities(&[
        source(
            "a/users.graphql",
            "type Query { me: User }\ntype User { id: ID! }\nenum Role { ADMIN }",
        ),
        source(
            "b/posts.graphql",
            "extend type Query { posts: [Post] }\nextend type User implements Node @key(fields: \"id\") { posts: [Post] }\n\
             type Post { id: ID! }\nextend enum Role { EDITOR }\nextend type Subscription { posted: Post }",
        ),
    ]);
    assert!(notes.is_empty(), "{notes:?}");
    assert_eq!(entities["type:User"]["data"]["signature"], "type User implements Node");
    assert_eq!(entities["type:User.posts"]["evidence"][0]["source"], "b/posts.graphql");
    assert!(entities.contains_key("type:Query.posts") && entities.contains_key("type:Role.EDITOR"));
    // A type that is only extended is read from its extensions; the roots are the types named for them.
    assert!(entities.contains_key("type:Subscription.posted"));
    assert_eq!(
        entities["schema"]["data"]["signature"],
        "schema { query: Query, subscription: Subscription }"
    );
}

#[test]
fn what_doesnt_fold_is_noted_and_operations_are_skipped() {
    let (entities, notes) = entities(&[
        source(
            "schema.graphql",
            "type User { id: ID! }\nextend interface User { name: String }\nextend type User { id: ID }",
        ),
        source("again.graphql", "type User { other: Int }"),
        source(
            "queries.graphql",
            "query Me($where: Filter = {a: {b: 1}}) @cached(ttl: 5) { me { ...Who } }\nfragment Who on User { id }\n{ me { id } }",
        ),
    ]);
    assert_eq!(
        notes,
        [
            "`User` is defined more than once (schema.graphql:1 and again.graphql:1); the first is read",
            "`extend interface User` at schema.graphql:2 extends a type of another kind (object), so it is left out",
            "`User.id` is declared again at schema.graphql:3; the first is read",
            "Skipped 1 file without schema definitions (only operations or fragments): queries.graphql",
        ]
    );
    assert!(!entities.contains_key("type:User.other") && !entities.contains_key("type:User.name"));
    assert!(!entities.contains_key("schema"));
}

#[test]
fn a_syntax_error_names_its_file_and_line() {
    let error = extract(
        &[source("schema.graphql", "type User {\n  id: ID!\n  name String\n}")],
        defaults(&Options::default()),
    )
    .unwrap_err();
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "A GraphQL file doesn't parse: fix its syntax, or leave it out with inputs.exclude"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("expected `:`, found `String`").at("schema.graphql", Some(3)))
    );
}

#[test]
fn a_schema_is_declared_by_any_type_system_definition() {
    assert!(declares_schema("a.graphql", "\u{feff}scalar Date"));
    assert!(declares_schema("a.graphql", "extend schema @link(url: \"x\")"));
    assert!(!declares_schema("a.graphql", "query { me { id } }"));
    assert!(!declares_schema("a.graphql", "type {"));
}

#[test]
fn the_extraction_declares_its_files_and_ecosystem() {
    let (extraction, _) = extract(
        &[source("schema.graphqls", "type Query { ok: Boolean }")],
        defaults(&Options::default()),
    )
    .unwrap();
    assert_eq!(extraction["metadata"]["files"], json!(["schema.graphqls"]));
    assert_eq!(extraction["metadata"]["ecosystem"], "graphql");
    assert_eq!(
        extraction["relationships"][0],
        projections_extractor_sdk::relationship("contains", "type:Query", "type:Query.ok")
    );
}

#[test]
fn nesting_past_the_limit_is_a_parse_error_not_a_crash() {
    let deep = |open: &str, close: &str| format!("{}{}", open.repeat(MAX_NESTING + 1), close.repeat(MAX_NESTING + 1));
    let list_type = format!("type A {{ b: {}Int{} }}", "[".repeat(MAX_NESTING + 1), "]".repeat(MAX_NESTING + 1));
    let list_value = format!("type A {{ b(c: Int = {}): Int }}", deep("[", "]"));
    let object_value = format!(
        "type A {{ b(c: In = {}1{}): Int }}",
        "{d: ".repeat(MAX_NESTING + 1),
        "}".repeat(MAX_NESTING + 1)
    );
    for source in [list_type, list_value, object_value] {
        let error = parse("deep.graphql", &source).unwrap_err().to_string();
        assert!(error.contains("nested more than 64 levels deep"), "{error}");
        assert!(!declares_schema("deep.graphql", &source));
    }
    let nested = format!("type A {{ b: {}Int{} }}", "[".repeat(MAX_NESTING), "]".repeat(MAX_NESTING));
    assert!(declares_schema("ok.graphql", &nested));
}

#[test]
fn a_repeated_directive_is_one_attribute_holding_every_application() {
    let (entities, _) = entities(&[source(
        "schema.graphql",
        "type Product @key(fields: \"id\") @shareable @key(fields: \"sku\") { id: ID! sku: String! }",
    )]);
    assert_eq!(
        entities["type:Product"]["data"]["attributes"],
        json!([
            {"name": "@key", "value": "(fields: \"id\") (fields: \"sku\")"},
            {"name": "@shareable", "value": ""},
        ])
    );
}

#[test]
fn argument_descriptions_are_kept_beside_the_signature() {
    let sdl = "type Query { search(\"What to look for.\" text: String!, limit: Int): String }\n\
               directive @cost(\"Its weight.\" weight: Int!) on FIELD_DEFINITION";
    let (entities, _) = entities(&[source("schema.graphql", sdl)]);
    assert_eq!(
        entities["type:Query.search"]["data"]["arguments"],
        json!({"text": {"description": "What to look for."}})
    );
    assert_eq!(
        entities["directive:cost"]["data"]["arguments"],
        json!({"weight": {"description": "Its weight."}})
    );
}

#[test]
fn extend_schema_adds_to_the_implicit_roots() {
    let (entities, _) = entities(&[
        source(
            "schema.graphql",
            "type Query { ok: Boolean }\ntype Mutation { a: Int }\ntype Changes { b: Int }",
        ),
        source(
            "more.graphql",
            "extend schema { mutation: Changes }\nextend schema @link(url: \"x\")",
        ),
    ]);
    assert_eq!(
        entities["schema"]["data"]["signature"],
        "schema { query: Query, mutation: Changes }"
    );
}

#[test]
fn a_block_string_of_many_blank_lines_is_trimmed_at_once() {
    let blank = "\n".repeat(200_000);
    let tokens = lex(&format!("\"\"\"{blank}  text{blank}\"\"\"")).unwrap();
    assert_eq!(tokens[0].token, Token::String("text".into()));
    assert_eq!(lex("\"\"\"\n  \n\"\"\"").unwrap()[0].token, Token::String(String::new()));
}

#[test]
fn a_directive_definition_keeps_its_description_for_stages() {
    let (extraction, _) = extract(
        &[source(
            "schema.graphql",
            "\"Who may read it.\"\ndirective @auth on FIELD_DEFINITION",
        )],
        defaults(&Options::default()).after(
            STAGE_DIRECTIVES,
            [Stage::new("check", |api| {
                let declaration = api.declaration("directive:auth").unwrap();
                anyhow::ensure!(declaration.description.as_deref() == Some("Who may read it."));
                Ok(())
            })],
        ),
    )
    .unwrap();
    assert_eq!(extraction["entities"][0]["data"]["description"], "Who may read it.");
}

#[test]
fn reordering_what_graphql_ignores_the_order_of_changes_only_the_signature() {
    let read = |sdl: &str| entities(&[source("schema.graphql", sdl)]).0;
    let before = read(
        "interface A { id: ID }\ninterface B { id: ID }\ntype T implements A & B { id: ID f(x: Int @a, y: Int @b): Int }\n\
         union U = T | V\ntype V { id: ID }\ndirective @d(p: Int, q: Int) on FIELD_DEFINITION | OBJECT",
    );
    let after = read(
        "interface A { id: ID }\ninterface B { id: ID }\ntype T implements B & A { id: ID f(y: Int @b, x: Int @a): Int }\n\
         union U = V | T\ntype V { id: ID }\ndirective @d(q: Int, p: Int) on OBJECT | FIELD_DEFINITION",
    );
    for id in ["type:T", "type:T.f", "type:U", "directive:d"] {
        assert_eq!(before[id]["data"]["attributes"], after[id]["data"]["attributes"], "{id}");
        assert_eq!(before[id]["data"]["contract"], after[id]["data"]["contract"], "{id}");
        assert_ne!(before[id]["data"]["signature"], after[id]["data"]["signature"], "{id}");
    }
}

#[test]
fn repeated_directives_keep_their_order_and_a_null_reason_is_no_reason() {
    let (arguments, _) = entities(&[source(
        "schema.graphql",
        "type Q { f(x: Int @step(n: 1) @other @step(n: 2), y: Int @foo): Int }",
    )]);
    assert_eq!(
        arguments["type:Q.f"]["data"]["arguments"],
        json!({"x": {"directives": ["@step(n: 1)", "@other", "@step(n: 2)"]}})
    );
    let (entities, _) = entities(&[source(
        "schema.graphql",
        "type Q { a: Int @step(n: 1) @other @step(n: 2)\n b: Int @deprecated(reason: null)\n c: Int @deprecated @other }",
    )]);
    assert_eq!(
        entities["type:Q.a"]["data"]["directives"],
        json!(["@step(n: 1)", "@other", "@step(n: 2)"])
    );
    assert!(entities["type:Q.c"]["data"].get("directives").is_none());
    assert_eq!(
        entities["type:Q.b"]["data"]["attributes"],
        json!([{"name": "deprecated", "value": ""}])
    );
}
