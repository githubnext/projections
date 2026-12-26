//! TypeScript read syntax first: what didn't resolve is never taken for a
//! change of the API. A declaration marked as using types that didn't resolve
//! (`native.unresolved`) is unknown unless a finding is breaking; an export
//! whose target didn't resolve is unknown whatever changed; a member on one
//! side only, where its container's bases didn't resolve on the other
//! (`native.incomplete`), is unknown rather than removed or added; and the
//! evidence an older extraction didn't record (`native.incomplete`,
//! `native.origins`) says nothing on one side only.

use crate::testing::{api, classify_pair, entity, member, verdict};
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

const UNKNOWN_BASE: &str = "Its container's bases didn't resolve on the other side (`Base`), so whether it is there can't be told";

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
