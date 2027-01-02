use super::*;

#[test]
fn raw_text_never_ends_its_element() {
    let script = r#"const a = "</script><!-- x"; const b = '</SCRIPT>'; a < b"#;
    let escaped = raw_text(script, "\\x3C");
    assert_eq!(escaped, r#"const a = "\x3C/script>\x3C!-- x"; const b = '\x3C/SCRIPT>'; a < b"#);
    assert_eq!(
        raw_text("a::after{content:'</style>'}", "\\3C "),
        "a::after{content:'\\3C /style>'}"
    );
}

#[test]
fn script_json_escapes_every_angle_bracket() {
    let text = script_json(&json!({"html": "</script><!--"})).unwrap();
    assert!(!text.contains('<'), "{text}");
    assert_eq!(serde_json::from_str::<Value>(&text).unwrap()["html"], "</script><!--");
}

#[test]
fn only_the_renderers_that_can_draw_the_document_are_kept() {
    let manifests = vec![
        json!({"name": "graph", "handles": ["graph", "dependencies"], "accepts": [{"schema": "graph/v0"}]}),
        json!({"name": "text-diff", "handles": ["text-diff"], "accepts": [{"schema": "graph/v0"}]}),
        json!({"name": "database", "handles": ["database"], "accepts": [{"schema": "database/v0"}]}),
        json!({"name": "gallery", "handles": ["gallery"], "accepts": [{"schema": "graph/v0"}]}),
    ];
    let side = |renderer: Value, schema: &str| json!({"projection": {"renderer": renderer}, "extraction": {"schema": schema}});
    let comparison = |renderer: Value, schema: &str| json!({"format": "projections.comparison", "before": side(renderer.clone(), schema), "after": side(renderer, schema)});
    let names = |document: &Value, custom: bool| {
        let nested = if custom { Nested::All } else { Nested::None };
        needed(&manifests, document, &nested).into_iter().collect::<Vec<_>>()
    };
    // Named by what it handles, with the schema's own renderer to fall back to.
    assert_eq!(names(&comparison(json!("dependencies"), "graph/v0"), false), ["graph"]);
    assert_eq!(names(&comparison(json!("text-diff"), "graph/v0"), false), ["graph", "text-diff"]);
    // A renderer that doesn't present the schema still comes, as the host says so and falls back.
    assert_eq!(names(&comparison(json!("database"), "graph/v0"), false), ["database", "graph"]);
    // A custom renderer may present any built-in one; one withheld falls back to the schema's.
    let custom = json!({"bundle": "r/dist"});
    assert_eq!(names(&comparison(custom.clone(), "graph/v0"), true).len(), 4);
    assert_eq!(names(&comparison(custom, "graph/v0"), false), ["graph"]);
    // The gallery draws the others.
    assert_eq!(names(&side(json!("gallery"), "graph/v0"), false).len(), 4);
}

#[test]
fn a_custom_renderer_that_declares_its_nests_brings_only_those() {
    let manifests = vec![
        json!({"name": "graph", "handles": ["graph", "dag"], "accepts": [{"schema": "graph/v0"}]}),
        json!({"name": "text-diff", "handles": ["text-diff"], "accepts": [{"schema": "graph/v0"}]}),
        json!({"name": "database", "handles": ["database"], "accepts": [{"schema": "database/v0"}]}),
        json!({"name": "api", "handles": ["api"], "accepts": [{"schema": "api/v0"}]}),
    ];
    let side = json!({"projection": {"renderer": {"bundle": "r/dist"}}, "extraction": {"schema": "graph/v0"}});
    let names = |declared: &[&str]| {
        let nested = Nested::Declared(declared.iter().map(|name| (*name).to_owned()).collect());
        needed(&manifests, &side, &nested).into_iter().collect::<Vec<_>>()
    };
    // The declared ones by name or a name one handles; the page holds the custom renderer, so no fallback comes.
    assert!(names(&[]).is_empty());
    assert_eq!(names(&["database"]), ["database"]);
    assert_eq!(names(&["dag", "api"]), ["api", "graph"]);
    // A name no built-in renderer answers to brings nothing.
    assert!(names(&["unknown"]).is_empty());
}

#[test]
fn a_page_holding_its_custom_renderer_carries_no_fallback_but_one_withholding_it_does() {
    let manifests = vec![
        json!({"name": "graph", "handles": ["graph"], "accepts": [{"schema": "graph/v0"}]}),
        json!({"name": "text-diff", "handles": ["text-diff"], "accepts": [{"schema": "graph/v0"}]}),
    ];
    let side = |renderer: Value| json!({"projection": {"renderer": renderer}, "extraction": {"schema": "graph/v0"}});
    let comparison =
        |before: Value, after: Value| json!({"format": "projections.comparison", "before": side(before), "after": side(after)});
    let custom = json!({"bundle": "r/dist"});
    let names = |document: &Value, nested: Nested| needed(&manifests, document, &nested).into_iter().collect::<Vec<_>>();
    // A pull request artifact page with its custom renderer: nothing to fall back to.
    assert!(names(&comparison(custom.clone(), custom.clone()), Nested::Declared(vec![])).is_empty());
    // The same page with the custom renderer withheld draws with the schema's renderer.
    assert_eq!(names(&comparison(custom.clone(), custom.clone()), Nested::None), ["graph"]);
    // A side that names a built-in renderer keeps it, and the one it falls back to.
    assert_eq!(
        names(&comparison(custom, json!("text-diff")), Nested::Declared(vec![])),
        ["graph", "text-diff"]
    );
}

#[test]
fn a_custom_renderers_manifest_declares_its_nests() {
    let manifest = |nests: Value| {
        serde_json::to_vec(
            &json!({"format": "projections.renderer", "version": 0, "name": "x", "title": "X", "handles": [], "nests": nests}),
        )
        .ok()
    };
    assert_eq!(declared_nests(manifest(json!(["graph", "api"]))).unwrap(), ["graph", "api"]);
    assert!(declared_nests(None).unwrap().is_empty());
    for invalid in [json!([]), json!(["graph", "graph"]), json!(["Graph"]), json!(["a/b"])] {
        assert!(declared_nests(manifest(invalid.clone())).is_err(), "{invalid}");
    }
}

#[test]
fn packed_bytes_are_gzip_in_base64() {
    let text = packed(b"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa").unwrap();
    // The gzip magic number, 1f 8b, in base64.
    assert!(text.starts_with("H4sI"), "{text}");
    assert!(text.len() < 40, "{text}");
}

#[test]
fn sizes_read_as_people_say_them() {
    assert_eq!(size(512), "512 B");
    assert_eq!(size(840_200), "840 KB");
    assert_eq!(size(1_234_567), "1.2 MB");
}

#[test]
fn the_title_names_the_projection_and_what_it_presents() {
    let comparison = json!({"format": "projections.comparison", "after": {"projection": {"id": "deps", "title": "A <b>"}}});
    assert_eq!(html_text(&title(&comparison)), "A &lt;b&gt; · Comparison");
    let extraction = json!({"format": "projections.extraction", "projection": {"id": "deps"}});
    assert_eq!(title(&extraction), "deps · Projection");
}
