//! TypeScript read syntax first: what didn't resolve is never taken for a
//! change of the API. A declaration marked as using types that didn't resolve
//! (`native.unresolved`) is unknown unless a finding is breaking; an export
//! whose target didn't resolve is unknown whatever changed; a member on one
//! side only, where its container's bases didn't resolve on the other
//! (`native.incomplete`), is unknown rather than removed or added; and the
//! evidence an older extraction didn't record (`native.incomplete`,
//! `native.origins`) says nothing on one side only.

use crate::testing::{api, classify_pair, entity, function_value, member, verdict};
use serde_json::{Value, json};

fn pair(before: Vec<Value>, after: Vec<Value>) -> Value {
    classify_pair(&api("typescript", before), &api("typescript", after), json!({}))
}

/// `contract` with `native` facts.
fn with_native(mut contract: Value, native: Value) -> Value {
    contract["native"] = native;
    contract
}

fn interface(id: &str, native: Value) -> Value {
    entity(
        id,
        "type",
        &format!("interface {id}"),
        with_native(json!({"declaration": "interface", "term": "interface"}), native),
    )
}

fn property(id: &str, parent: &str, text: &str, native: Value) -> Value {
    let contract = json!({"declaration": "property", "term": "property", "type": {"text": text}});
    member(id, parent, "member", &format!("{id}: {text}"), with_native(contract, native))
}

fn function(id: &str, signature: &str, optional: bool, native: Value) -> Value {
    let parameter = json!({"name": "port", "type": {"text": "number", "union": [{"text": "number", "primitive": "number"}]},
        "optional": optional, "variadic": false});
    let contract = json!({"declaration": "function", "term": "function",
        "signatures": [{"parameters": [parameter], "returns": {"text": "void"}}]});
    entity(id, "export", signature, with_native(contract, native))
}

fn reexport(id: &str, native: Value) -> Value {
    let contract = json!({"declaration": "re-export", "term": "re-export", "type": {"text": "<unresolved>"}});
    entity(id, "export", &format!("{id}: <unresolved>"), with_native(contract, native))
}

fn class(id: &str) -> Value {
    entity(
        id,
        "export",
        &format!("class {id}"),
        json!({"declaration": "class", "term": "class"}),
    )
}

const UNKNOWN_BASE: &str = "What its container is made of didn't resolve on the other side (`Base`), so whether it is there can't be told";

#[test]
fn a_member_its_container_may_inherit_from_a_base_that_didnt_resolve_is_unknown() {
    let incomplete = json!({"unresolved": ["Base"], "incomplete": ["Base"]});
    let read = vec![
        interface("Box", json!({})),
        property("Box.id", "Box", "string", json!({})),
        property("Box.ok", "Box", "number", json!({})),
    ];
    let unread = vec![interface("Box", incomplete.clone()), property("Box.ok", "Box", "number", json!({}))];
    // The dependency that supplies `Base` went missing, or was installed.
    let lost = pair(read.clone(), unread.clone());
    assert_eq!(
        verdict(&lost, "Box.id"),
        ("unknown".into(), vec!["unresolved".into()], UNKNOWN_BASE.into())
    );
    let found = pair(unread, read.clone());
    assert_eq!(
        verdict(&found, "Box.id"),
        ("unknown".into(), vec!["unresolved".into()], UNKNOWN_BASE.into())
    );
    // A member its container lost where every base resolved is removed.
    let removed = pair(
        read,
        vec![interface("Box", json!({})), property("Box.ok", "Box", "number", json!({}))],
    );
    assert_eq!(verdict(&removed, "Box.id").0, "breaking");
}

#[test]
fn marked_declarations_keep_independent_breaks_and_are_otherwise_unknown() {
    let marked = |names: &[&str]| json!({"unresolved": names});
    let comparison = pair(
        vec![
            function("widened", "widened(port: number): void", false, marked(&["Hono"])),
            function("newlyMarked", "newlyMarked(port: number): void", false, json!({})),
            function("breaksMarked", "breaksMarked(port?: number): void", true, marked(&["Hono"])),
        ],
        vec![
            function("widened", "widened(port: Hono): void", false, marked(&["Hono"])),
            function("newlyMarked", "newlyMarked(port: Config): void", false, marked(&["Config"])),
            function("breaksMarked", "breaksMarked(port: number): void", false, marked(&["Hono"])),
        ],
    );
    let unknown = |names: &str| {
        (
            "unknown".to_owned(),
            vec!["unresolved".to_owned()],
            format!("Types it uses didn't resolve ({names}), so the rules can't tell what changed"),
        )
    };
    assert_eq!(verdict(&comparison, "widened"), unknown("`Hono`"));
    assert_eq!(verdict(&comparison, "newlyMarked"), unknown("`Config`"));
    assert_eq!(verdict(&comparison, "breaksMarked").2, "Parameter `port` is now required");
    // Beside a breaking finding, one that isn't (a narrower return) is left out: it can't be trusted.
    let number = json!({"text": "number", "union": [{"text": "number", "primitive": "number"}]});
    let connect = |optional: bool, returns: Value| {
        let parameter = json!({"name": "port", "type": number, "optional": optional, "variadic": false});
        let contract = json!({"declaration": "function", "term": "function",
            "signatures": [{"parameters": [parameter], "returns": returns}]});
        entity("connect", "export", "connect(…)", with_native(contract, marked(&["Hono"])))
    };
    let wide = json!({"text": "string | number", "union": [
        {"text": "string", "primitive": "string"}, {"text": "number", "primitive": "number"}]});
    let narrow = json!({"text": "string", "union": [{"text": "string", "primitive": "string"}]});
    let both = pair(vec![connect(true, wide)], vec![connect(false, narrow)]);
    let finding = &both["metadata"]["compatibility"]["changes"]["connect"]["findings"];
    assert!(
        finding.as_array().unwrap().iter().all(|item| item["level"] == "breaking"),
        "{finding}"
    );
}

#[test]
fn an_export_whose_target_didnt_resolve_is_unknown_whatever_changed() {
    let origin = |name: &str| json!([{"entry": "src/index.ts", "file": "src/index.ts", "module": "./generated.js", "name": name, "typeOnly": false}]);
    let mark = |name: &str| json!(format!("import(\"./generated.js\").{name}"));
    let unresolved = |name: &str| reexport("Client", json!({"unresolved": [mark(name)], "origins": origin(name)}));
    // Generated: what it is now isn't a change from what it was, nor is losing it again.
    let generated = pair(vec![unresolved("Client")], vec![class("Client")]);
    assert_eq!(verdict(&generated, "Client").0, "unknown");
    let lost = pair(vec![class("Client")], vec![unresolved("Client")]);
    assert_eq!(verdict(&lost, "Client").0, "unknown");
    // What it asks the module for changed, under the same public name.
    let renamed = pair(vec![unresolved("Original")], vec![unresolved("Other")]);
    assert_eq!(verdict(&renamed, "Client").1, ["unresolved"]);
}

#[test]
fn evidence_an_older_extraction_didnt_record_says_nothing() {
    let older = function("serve", "serve(port: number): void", false, json!({"unresolved": ["Hono"]}));
    let newer = function(
        "serve",
        "serve(port:  number): void",
        false,
        json!({"unresolved": ["Hono"], "incomplete": ["Hono"], "origins": []}),
    );
    let comparison = pair(vec![older], vec![newer]);
    assert_eq!(
        verdict(&comparison, "serve").2,
        "Types it uses didn't resolve (`Hono`), so the rules can't tell what changed"
    );
    // Unmarked, the change is the signature's presentation alone, not the evidence.
    let plain = |signature: &str, native: Value| function("serve", signature, false, native);
    let unmarked = pair(
        vec![plain("serve(port: number): void", json!({}))],
        vec![plain("serve(port:  number): void", json!({"incomplete": ["Base"]}))],
    );
    assert_eq!(verdict(&unmarked, "serve").2, "Only the presentation of the signature changed");
}

/// `extraction` with `metadata` fields beside its ecosystem.
fn with_metadata(mut extraction: Value, metadata: Value) -> Value {
    for (key, value) in metadata.as_object().unwrap() {
        extraction["metadata"][key] = value.clone();
    }
    extraction
}

fn read(entities: Vec<Value>, metadata: Value) -> Value {
    with_metadata(api("typescript", entities), metadata)
}

fn base_class(id: &str, extends: &str, native: Value) -> Value {
    let contract = json!({"declaration": "class", "term": "class", "supertypes": [{"relation": "extends", "type": extends}]});
    entity(
        id,
        "export",
        &format!("class {id} extends {extends}"),
        with_native(contract, native),
    )
}

const MIXED: &str = "The revisions were read by different analyses (checked and syntax first), which can write the same declaration differently, so the rules can't tell what changed";

#[test]
fn a_declaration_read_by_different_analyses_is_unknown_unless_every_finding_is_compatible() {
    let checked = json!({});
    let syntax_first = json!({"analysisMode": "syntax-first"});
    let before = vec![
        base_class("B", "A<B>", json!({})),
        function("serve", "serve(port: number): void", false, json!({})),
        function("spaced", "spaced(port: number): void", false, json!({})),
        interface("Box", json!({})),
        property("Box.id", "Box", "string", json!({})),
    ];
    let after = vec![
        base_class("B", "A", json!({})),
        function("serve", "serve(port?: number): void", true, json!({})),
        function("spaced", "spaced(port:  number): void", false, json!({})),
        interface("Box", json!({})),
    ];
    let mixed = classify_pair(
        &read(before.clone(), checked.clone()),
        &read(after.clone(), syntax_first.clone()),
        json!({}),
    );
    assert_eq!(verdict(&mixed, "B"), ("unknown".into(), vec!["analysis".into()], MIXED.into()));
    assert_eq!(verdict(&mixed, "serve").1, ["analysis"]);
    // Findings that are all compatible stand, and so does a removal: both analyses draw the same declarations.
    assert_eq!(verdict(&mixed, "spaced").0, "compatible");
    assert_eq!(verdict(&mixed, "Box.id").0, "breaking");
    let notices = &mixed["metadata"]["compatibility"]["notices"];
    assert!(notices.to_string().contains("read by different analyses"), "{notices}");
    // Read the same way, either way, the findings stand.
    let same = classify_pair(&read(before, syntax_first.clone()), &read(after, syntax_first), json!({}));
    assert_eq!(verdict(&same, "B").0, "breaking");
    assert_eq!(verdict(&same, "serve").0, "additive");
}

const AMBIENT: &str = "It reaches what ambient types or modules missing on one side only (`types \"node\"`) could add to, so the rules can't tell its change from theirs";

#[test]
fn a_declaration_reaching_what_an_ambient_declaration_missing_on_one_side_could_add_to_is_unknown() {
    let installed = json!({});
    let missing = json!({"missingAmbient": ["types \"node\""]});
    let reaches = json!({"ambient": ["Error"]});
    let inferred = json!({"ambient": ["<inferred>"]});
    // With `@types/node`, the class has its static; without it, the class records what it reaches, the static is gone,
    // and an inferred function's type differs.
    let with = vec![
        base_class("Failure", "Error", json!({})),
        property("Failure.captureStackTrace", "Failure", "(target: object) => void", json!({})),
        interface("Box", json!({})),
        property("Box.id", "Box", "string", json!({})),
        function("timer", "timer(port: number): void", false, json!({})),
    ];
    let without = vec![
        base_class("Failure", "Error", reaches.clone()),
        interface("Box", json!({})),
        function("timer", "timer(port?: number): void", true, inferred),
        // Added with its member, neither reaching anything: added.
        interface("Fresh", json!({})),
        property("Fresh.id", "Fresh", "string", json!({})),
    ];
    let lost = classify_pair(
        &read(with.clone(), installed.clone()),
        &read(without.clone(), missing.clone()),
        json!({}),
    );
    assert_eq!(
        verdict(&lost, "Failure.captureStackTrace"),
        ("unknown".into(), vec!["ambient".into()], AMBIENT.into())
    );
    assert_eq!(verdict(&lost, "timer").1, ["ambient"]);
    // What reaches nothing an ambient declaration could add to is compared as ever.
    assert_eq!(verdict(&lost, "Box.id").0, "breaking");
    assert_eq!(verdict(&lost, "Fresh").0, "additive");
    assert_eq!(verdict(&lost, "Fresh.id").0, "additive");
    let notices = &lost["metadata"]["compatibility"]["notices"];
    assert!(notices.to_string().contains("missing on one side only"), "{notices}");
    let found = classify_pair(&read(without, missing.clone()), &read(with, installed), json!({}));
    assert_eq!(verdict(&found, "Failure.captureStackTrace").1, ["ambient"]);
    // Missing on both sides, a member removed from the class may be what's missing declares: unknown. One whose class
    // reaches only an inferred type is removed.
    let both = classify_pair(
        &read(
            vec![
                base_class("Failure", "Error", reaches.clone()),
                property("Failure.code", "Failure", "string", json!({})),
                base_class("Plain", "Base", json!({"ambient": ["<inferred>"]})),
                property("Plain.code", "Plain", "string", json!({})),
                function("gone", "gone(port: number): void", false, json!({})),
            ],
            missing.clone(),
        ),
        &read(
            vec![
                base_class("Failure", "Error", reaches),
                base_class("Plain", "Base", json!({"ambient": ["<inferred>"]})),
            ],
            missing.clone(),
        ),
        json!({}),
    );
    assert_eq!(
        verdict(&both, "Failure.code"),
        (
            "unknown".into(),
            vec!["ambient".into()],
            "Its container reaches what ambient types or modules that aren't there (`types \"node\"`) could add to, which may declare it too, so whether the container has it can't be told".into()
        )
    );
    assert_eq!(verdict(&both, "Plain.code").0, "breaking");
    assert_eq!(verdict(&both, "gone").0, "breaking");
    // An optional peer only dependencies import for its names declares them rather than adding to others: missing, it
    // explains no member.
    let named = json!({"missingAmbient": ["peer \"sass\""]});
    let peer = classify_pair(
        &read(
            vec![
                base_class("Failure", "Error", json!({"ambient": ["Error"]})),
                property("Failure.code", "Failure", "string", json!({})),
            ],
            named.clone(),
        ),
        &read(vec![base_class("Failure", "Error", json!({"ambient": ["Error"]}))], named),
        json!({}),
    );
    assert_eq!(verdict(&peer, "Failure.code").0, "breaking");
    // What a declaration reaches is evidence, not its contract: a new base is the change.
    let rebased = classify_pair(
        &read(vec![base_class("Failure", "Error", json!({"ambient": ["Error"]}))], missing.clone()),
        &read(vec![base_class("Failure", "Base", json!({"ambient": ["Base"]}))], missing),
        json!({}),
    );
    assert_eq!(verdict(&rebased, "Failure").0, "breaking");
}

/// A declaration at `subpath` of the package, as typescript-public-api draws it.
fn at(mut item: Value, package: &str, subpath: &str) -> Value {
    item["data"]["package"] = json!(package);
    item["data"]["subpath"] = json!(subpath);
    item
}

/// An `export *` from `module` that didn't resolve, at `subpath` of the package.
fn star(module: &str, package: &str, subpath: &str) -> Value {
    let label = format!("* from \"{module}\"");
    let contract = json!({"declaration": "re-export", "term": "re-export", "type": {"text": "<unresolved>"},
        "native": {"unresolved": [format!("import(\"{module}\")")]}});
    let mut item = entity(&label, "export", &format!("export * from \"{module}\""), contract);
    item["label"] = json!(label);
    at(item, package, subpath)
}

#[test]
fn what_an_export_star_that_didnt_resolve_may_stand_for_is_unknown() {
    let client = |id: &str| at(class(id), "@fixture/app", ".");
    let method = |id: &str, parent: &str| at(property(id, parent, "() => void", json!({})), "@fixture/app", ".");
    let installed = vec![
        client("Client"),
        method("Client.connect", "Client"),
        at(interface("Client.connect.options", json!({})), "@fixture/app", "."),
        client("Other"),
        client("Elsewhere"),
    ];
    let mut nested = installed[2].clone();
    nested["parent"] = json!("Client.connect");
    let installed = vec![
        installed[0].clone(),
        installed[1].clone(),
        nested,
        installed[3].clone(),
        installed[4].clone(),
    ];
    // The dependency the star stands for goes missing: what it gave is drawn as the star, at the root.
    let missing = vec![
        star("@fixture/dep", "@fixture/app", "."),
        star("@fixture/other", "@fixture/other-package", "."),
        star("@fixture/sub", "@fixture/app", "./sub"),
        client("Other"),
    ];
    let differs = json!({"missingAmbient": ["import(\"@fixture/dep\")"]});
    let lost = classify_pair(
        &read(installed.clone(), json!({})),
        &read(missing.clone(), differs.clone()),
        json!({}),
    );
    let unknown =
        "It may come through `* from \"@fixture/dep\"`, which didn't resolve on the other side, so whether it is there can't be told";
    for id in ["Client", "Client.connect", "Client.connect.options", "Elsewhere"] {
        assert_eq!(
            verdict(&lost, id),
            ("unknown".into(), vec!["unresolved".into()], unknown.into()),
            "{id}"
        );
    }
    // The star is the environment's, as what it stands for is missing on one side only.
    assert_eq!(verdict(&lost, "* from \"@fixture/dep\"").1, ["unresolved"]);
    let found = classify_pair(&read(missing, differs), &read(installed, json!({})), json!({}));
    assert_eq!(verdict(&found, "Client").2, unknown);
    // Missing on both sides, a star the source removes is removed.
    let removed = pair(vec![star("@fixture/dep", "@fixture/app", ".")], vec![]);
    assert_eq!(verdict(&removed, "* from \"@fixture/dep\"").0, "breaking");
}

#[test]
fn a_member_of_an_export_whose_target_didnt_resolve_on_the_other_side_is_unknown() {
    let target = json!({"unresolved": ["import(\"@fixture/dep\").Client"]});
    let lost = pair(
        vec![class("Client"), property("Client.connect", "Client", "() => void", json!({}))],
        vec![reexport("Client", target)],
    );
    assert_eq!(
        verdict(&lost, "Client.connect"),
        (
            "unknown".into(),
            vec!["unresolved".into()],
            "What its container is made of didn't resolve on the other side (`import(\"@fixture/dep\").Client`), so whether it is there can't be told".into()
        )
    );
}

#[test]
fn a_base_spelled_by_a_name_that_didnt_resolve_is_no_evidence_of_a_lost_base() {
    let marked = |names: &[&str]| json!({"unresolved": names});
    let comparison = pair(
        vec![
            base_class("Spelled", "Options", json!({})),
            base_class("Generic", "Box<string>", json!({})),
            base_class("Kept", "Local", json!({})),
        ],
        vec![
            base_class("Spelled", "D.Options", marked(&["D.Options"])),
            base_class("Generic", "D.Box<string>", marked(&["D.Box"])),
            base_class("Kept", "Other", marked(&["Hono"])),
        ],
    );
    assert_eq!(verdict(&comparison, "Spelled").1, ["unresolved"]);
    assert_eq!(verdict(&comparison, "Generic").1, ["unresolved"]);
    // Beside a mark, any base is read through what didn't resolve: only the declaration's own syntax is evidence.
    assert_eq!(verdict(&comparison, "Kept").0, "unknown");
}

#[test]
fn a_break_that_what_didnt_resolve_may_explain_does_not_stand() {
    let marked = |names: &[&str]| json!({"unresolved": names});
    let returning = |returns: Value, native: Value| {
        let contract = json!({"declaration": "function", "term": "function", "signatures": [{"parameters": [], "returns": returns}]});
        entity("read", "export", "read(): …", with_native(contract, native))
    };
    let string = json!({"text": "string", "union": [{"text": "string", "primitive": "string"}]});
    let widened = json!({"text": "Hono | string", "union": [{"text": "Hono"}, {"text": "string", "primitive": "string"}]});
    let variable = |native: Value| {
        entity(
            "api",
            "export",
            "api: Handler",
            with_native(json!({"declaration": "variable", "term": "variable"}), native),
        )
    };
    let callable = entity(
        "api",
        "export",
        "api(s: string): void",
        json!({"declaration": "function", "term": "function", "signatures": [{"parameters": [], "returns": {"text": "void"}}]}),
    );
    let comparison = pair(
        vec![returning(string, json!({})), callable, base_class("C", "I<\"foo\">", json!({}))],
        vec![
            returning(widened, marked(&["Hono"])),
            variable(marked(&["Handler"])),
            base_class("C", "I<<unresolved>>", marked(&["typeof str"])),
        ],
    );
    for id in ["read", "api", "C"] {
        assert_eq!(verdict(&comparison, id).1, ["unresolved"], "{id}");
    }
}

#[test]
fn a_member_its_container_inherits_from_bases_that_didnt_resolve_is_unknown() {
    let inherited = json!({"incomplete": ["Base"]});
    let comparison = pair(
        vec![interface("Box", json!({})), property("Box.id", "Box", "string", json!({}))],
        vec![
            interface("Box", json!({"unresolved": ["Base"], "incomplete": ["Base"]})),
            property("Box.id", "Box", "number", inherited),
            // Read without its bases, the container may have invented it.
            property("Box.extra", "Box", "string", json!({})),
        ],
    );
    assert_eq!(
        verdict(&comparison, "Box.id").2,
        "It comes from bases that didn't resolve (`Base`), so the rules can't tell what changed"
    );
    assert_eq!(verdict(&comparison, "Box.extra").1, ["unresolved"]);
}

#[test]
fn an_export_whose_target_didnt_resolve_on_one_side_only_with_a_module_missing_there_is_unknown() {
    let differs = json!({"missingAmbient": ["import(\"./generated.js\")"]});
    let target = reexport("Client", json!({"unresolved": ["import(\"./generated.js\").Client"]}));
    let added = classify_pair(&read(vec![], json!({})), &read(vec![target], differs), json!({}));
    assert_eq!(verdict(&added, "Client").1, ["unresolved"]);
}

#[test]
fn the_same_text_with_other_constituents_is_another_type() {
    let assignable = |source: &str, target: &str| function_value(&format!("typescriptAssignable({source}, {target})"));
    let id = |primitive: &str| format!("{{'text': 'Id', 'union': [{{'text': '{primitive}', 'primitive': '{primitive}'}}]}}");
    assert_eq!(assignable(&id("string"), &id("string")), json!("yes"));
    assert_eq!(assignable(&id("string"), &id("number")), json!("no"));
    // A side written by hand that lists no constituents decides nothing: the same name is the same type.
    assert_eq!(assignable("{'text': 'Id'}", &id("number")), json!("yes"));
    assert_eq!(assignable(&id("number"), "{'text': 'Id'}"), json!("yes"));
}

#[test]
fn a_break_naming_what_didnt_resolve_does_not_stand() {
    let typed = |union: Value, native: Value| {
        let contract = json!({"declaration": "property", "term": "property", "type": union});
        member("Box.o", "Box", "member", "o: …", with_native(contract, native))
    };
    let comparison = pair(
        vec![
            interface("Box", json!({})),
            typed(
                json!({"text": "number", "union": [{"text": "number", "primitive": "number"}]}),
                json!({}),
            ),
        ],
        vec![
            interface("Box", json!({})),
            typed(
                json!({"text": "Hono", "union": [{"text": "Hono", "primitive": "string"}]}),
                json!({"unresolved": ["Hono"]}),
            ),
        ],
    );
    assert_eq!(verdict(&comparison, "Box.o").1, ["unresolved"]);
}

#[test]
fn a_name_moving_between_an_export_star_and_a_named_re_export_of_the_same_unread_module_is_unknown() {
    let named = |id: &str, module: &str, package: &str| {
        let origins = json!([{"entry": "src/index.ts", "file": "src/index.ts", "module": module, "name": id, "typeOnly": false}]);
        at(
            reexport(
                id,
                json!({"unresolved": [format!("import(\"{module}\").{id}")], "origins": origins}),
            ),
            package,
            ".",
        )
    };
    // Missing on both sides: `export * from "dep"` becomes `export {f} from "dep"`.
    let moved = pair(
        vec![star("dep", "@fixture/app", "."), named("g", "other", "@fixture/app")],
        vec![
            named("f", "dep", "@fixture/app"),
            named("g", "other", "@fixture/app"),
            named("h", "dep", "@fixture/elsewhere"),
        ],
    );
    let unread = "What it stands for is read from a module that didn't resolve on the other side too, so whether it is there can't be told";
    assert_eq!(verdict(&moved, "* from \"dep\"").2, unread);
    assert_eq!(verdict(&moved, "f").2, unread);
    // Another module's name, or the same module in another package, is no evidence.
    assert_eq!(verdict(&moved, "h").0, "additive");
    let apart = pair(vec![star("dep", "@fixture/app", ".")], vec![named("k", "other", "@fixture/app")]);
    assert_eq!(verdict(&apart, "* from \"dep\"").0, "breaking");
    // `k` may have come through the star it lost, not through `other`.
    assert_ne!(verdict(&apart, "k").2, unread);
}

#[test]
fn a_return_type_that_names_void_through_an_alias_is_no_returned_value_to_break() {
    let returned = function_value("typescriptReturn({'text': 'Id', 'union': [{'text': 'void'}]}, {'text': 'number'}, {})");
    assert_eq!(returned, json!([]));
}

#[test]
fn no_break_in_a_computed_type_that_didnt_resolve_stands() {
    let marked = |names: &[&str]| json!({"unresolved": names});
    let comparison = pair(
        vec![function("api", "api(port: number): void", false, marked(&["Id", "<computed>"]))],
        vec![function("api", "api(port?: number): void", true, marked(&["Id", "<computed>"]))],
    );
    assert_eq!(verdict(&comparison, "api").1, ["unresolved"]);
}

#[test]
fn an_export_whose_origin_names_no_module_compares_without_one() {
    // `export {Missing}`, which nothing declares: its origin has a name and a file, no module.
    let origins = json!([{"entry": "src/index.ts", "file": "src/index.ts", "name": "Missing", "typeOnly": false}]);
    let local = at(
        reexport("Missing", json!({"unresolved": ["Missing"], "origins": origins})),
        "@fixture/app",
        ".",
    );
    let added = pair(vec![], vec![local]);
    assert_eq!(verdict(&added, "Missing").0, "additive");
}
